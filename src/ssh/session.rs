//! Per-connection SSH handling: authentication callbacks, PTY negotiation
//! and the bridge between the SSH channel and the ratatui application.

use std::net::SocketAddr;
use std::sync::Arc;

use crossterm::cursor::{Hide, Show};
use crossterm::terminal::{Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen};
use ratatui::backend::CrosstermBackend;
use ratatui::layout::Rect;
use ratatui::{Terminal, TerminalOptions, Viewport};
use russh::keys::PublicKey;
use russh::server::{Auth, ChannelOpenHandle, Handler, Msg, Session};
use russh::{Channel, ChannelId, MethodKind, MethodSet, Pty};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tracing::{debug, info, warn};

use crate::profile::Profile;
use crate::ssh::auth::Authenticator;
use crate::tui::app::App;
use crate::tui::{event, ui};

type SshTerminal = Terminal<CrosstermBackend<TerminalHandle>>;

/// Some clients (and piped `ssh -tt` invocations) report a 0x0 PTY; fall
/// back to a classic terminal size instead of rendering nothing.
fn pty_rect(col_width: u32, row_height: u32) -> Rect {
    let width = if col_width == 0 { 80 } else { col_width as u16 };
    let height = if row_height == 0 {
        24
    } else {
        row_height as u16
    };
    Rect::new(0, 0, width, height)
}

/// An `io::Write` that forwards rendered bytes to the SSH channel.
///
/// Writes are buffered in `sink`; `flush` hands the buffer to a dedicated
/// forwarding task so the synchronous ratatui backend never blocks on the
/// async channel.
pub struct TerminalHandle {
    sender: UnboundedSender<Vec<u8>>,
    sink: Vec<u8>,
}

impl TerminalHandle {
    fn start(handle: russh::server::Handle, channel_id: ChannelId) -> Self {
        let (sender, mut receiver) = unbounded_channel::<Vec<u8>>();
        tokio::spawn(async move {
            while let Some(data) = receiver.recv().await {
                if handle.data(channel_id, data).await.is_err() {
                    debug!("ssh channel closed while sending terminal output");
                    break;
                }
            }
        });
        Self {
            sender,
            sink: Vec::new(),
        }
    }
}

impl std::io::Write for TerminalHandle {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.sink.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        if self.sink.is_empty() {
            return Ok(());
        }
        self.sender
            .send(std::mem::take(&mut self.sink))
            .map_err(|_| std::io::Error::new(std::io::ErrorKind::BrokenPipe, "session closed"))
    }
}

/// State that exists once the client has opened a session channel.
struct ClientState {
    channel_id: ChannelId,
    terminal: SshTerminal,
    app: App,
    /// True after `shell_request`, i.e. the TUI is live.
    tui_started: bool,
    /// Released on drop, freeing a session slot.
    _permit: OwnedSemaphorePermit,
}

/// One handler per SSH connection.
pub struct ClientHandler {
    peer: Option<SocketAddr>,
    authenticator: Arc<Authenticator>,
    profile: Arc<Profile>,
    session_slots: Arc<Semaphore>,
    state: Option<ClientState>,
}

impl ClientHandler {
    pub fn new(
        peer: Option<SocketAddr>,
        authenticator: Arc<Authenticator>,
        profile: Arc<Profile>,
        session_slots: Arc<Semaphore>,
    ) -> Self {
        info!(?peer, "ssh connection accepted");
        Self {
            peer,
            authenticator,
            profile,
            session_slots,
            state: None,
        }
    }

    fn reject(&self) -> Auth {
        let mut methods = MethodSet::empty();
        methods.push(MethodKind::PublicKey);
        Auth::Reject {
            proceed_with_methods: Some(methods),
            partial_success: false,
        }
    }

    /// Restore the client's terminal and close the channel. Safe to call
    /// multiple times; only the first call has an effect.
    async fn end_session(&mut self, session: &mut Session) -> Result<(), russh::Error> {
        let Some(mut state) = self.state.take() else {
            return Ok(());
        };
        if state.tui_started {
            let backend = state.terminal.backend_mut();
            let _ = crossterm::execute!(backend, LeaveAlternateScreen, Show);
            info!(peer = ?self.peer, "tui session ended");
        }
        let _ = session.exit_status_request(state.channel_id, 0);
        let _ = session.eof(state.channel_id);
        let _ = session.close(state.channel_id);
        Ok(())
    }
}

impl Handler for ClientHandler {
    type Error = russh::Error;

    async fn auth_none(&mut self, user: &str) -> Result<Auth, Self::Error> {
        if self.authenticator.requires_publickey() {
            return Ok(self.reject());
        }
        if self.authenticator.user_allowed(user) {
            info!(peer = ?self.peer, user, method = "none", "authentication successful");
            Ok(Auth::Accept)
        } else {
            warn!(peer = ?self.peer, user, "authentication failed: user not allowed");
            Ok(self.reject())
        }
    }

    async fn auth_publickey(&mut self, user: &str, key: &PublicKey) -> Result<Auth, Self::Error> {
        if self.authenticator.user_allowed(user) && self.authenticator.key_allowed(key) {
            info!(peer = ?self.peer, user, method = "publickey", "authentication successful");
            Ok(Auth::Accept)
        } else {
            warn!(
                peer = ?self.peer,
                user,
                fingerprint = %key.fingerprint(Default::default()),
                "authentication failed: key not authorized"
            );
            Ok(self.reject())
        }
    }

    async fn channel_open_session(
        &mut self,
        channel: Channel<Msg>,
        reply: ChannelOpenHandle,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        if self.state.is_some() {
            debug!(peer = ?self.peer, "rejecting extra session channel");
            drop(reply);
            return Ok(());
        }
        let Ok(permit) = Arc::clone(&self.session_slots).try_acquire_owned() else {
            warn!(peer = ?self.peer, "rejecting connection: session limit reached");
            drop(reply);
            return Ok(());
        };

        let handle = TerminalHandle::start(session.handle(), channel.id());
        let backend = CrosstermBackend::new(handle);
        let terminal = Terminal::with_options(
            backend,
            TerminalOptions {
                // Real dimensions arrive with the PTY request.
                viewport: Viewport::Fixed(Rect::default()),
            },
        )
        .map_err(russh::Error::IO)?;

        self.state = Some(ClientState {
            channel_id: channel.id(),
            terminal,
            app: App::new(Profile::clone(&self.profile)),
            tui_started: false,
            _permit: permit,
        });

        reply.accept().await;
        Ok(())
    }

    async fn pty_request(
        &mut self,
        channel: ChannelId,
        term: &str,
        col_width: u32,
        row_height: u32,
        _pix_width: u32,
        _pix_height: u32,
        _modes: &[(Pty, u32)],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        info!(peer = ?self.peer, term, col_width, row_height, "pty requested");
        if let Some(state) = &mut self.state {
            state
                .terminal
                .resize(pty_rect(col_width, row_height))
                .map_err(russh::Error::IO)?;
            session.channel_success(channel)?;
        } else {
            session.channel_failure(channel)?;
        }
        Ok(())
    }

    async fn shell_request(
        &mut self,
        channel: ChannelId,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        let Some(state) = &mut self.state else {
            session.channel_failure(channel)?;
            return Ok(());
        };

        let backend = state.terminal.backend_mut();
        crossterm::execute!(backend, EnterAlternateScreen, Hide, Clear(ClearType::All))
            .map_err(russh::Error::IO)?;
        state
            .terminal
            .draw(|frame| ui::draw(frame, &mut state.app))
            .map_err(russh::Error::IO)?;
        state.tui_started = true;

        info!(peer = ?self.peer, "tui session started");
        session.channel_success(channel)?;
        Ok(())
    }

    async fn data(
        &mut self,
        _channel: ChannelId,
        data: &[u8],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        let Some(state) = &mut self.state else {
            return Ok(());
        };
        if !state.tui_started {
            return Ok(());
        }

        let mut changed = false;
        for key in event::decode_bytes(data) {
            changed |= state.app.handle_key(key);
            if !state.app.running {
                break;
            }
        }

        if !state.app.running {
            self.end_session(session).await?;
            return Ok(());
        }

        if changed {
            state
                .terminal
                .draw(|frame| ui::draw(frame, &mut state.app))
                .map_err(russh::Error::IO)?;
        }
        Ok(())
    }

    async fn window_change_request(
        &mut self,
        _channel: ChannelId,
        col_width: u32,
        row_height: u32,
        _pix_width: u32,
        _pix_height: u32,
        _session: &mut Session,
    ) -> Result<(), Self::Error> {
        if let Some(state) = &mut self.state {
            state
                .terminal
                .resize(pty_rect(col_width, row_height))
                .map_err(russh::Error::IO)?;
            state
                .terminal
                .draw(|frame| ui::draw(frame, &mut state.app))
                .map_err(russh::Error::IO)?;
        }
        Ok(())
    }

    async fn channel_eof(
        &mut self,
        _channel: ChannelId,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        self.end_session(session).await
    }

    async fn channel_close(
        &mut self,
        _channel: ChannelId,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        self.end_session(session).await
    }
}

impl Drop for ClientHandler {
    fn drop(&mut self) {
        info!(peer = ?self.peer, "ssh connection closed");
    }
}
