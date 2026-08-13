//! SSH server bootstrap: host key management, russh configuration and the
//! accept loop.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use russh::keys::ssh_key::LineEnding;
use russh::keys::{Algorithm, PrivateKey};
use russh::server::Server as _;
use russh::{MethodKind, MethodSet};
use tokio::sync::Semaphore;
use tracing::{info, warn};

use crate::config::ServerConfig;
use crate::error::{Error, Result};
use crate::profile::Profile;
use crate::ssh::auth::{self, Authenticator};
use crate::ssh::session::ClientHandler;

struct PortfolioServer {
    authenticator: Arc<Authenticator>,
    profile: Arc<Profile>,
    session_slots: Arc<Semaphore>,
}

impl russh::server::Server for PortfolioServer {
    type Handler = ClientHandler;

    fn new_client(&mut self, peer: Option<std::net::SocketAddr>) -> ClientHandler {
        ClientHandler::new(
            peer,
            Arc::clone(&self.authenticator),
            Arc::clone(&self.profile),
            Arc::clone(&self.session_slots),
        )
    }

    fn handle_session_error(&mut self, error: russh::Error) {
        // Disconnects mid-handshake are routine; keep them at debug level.
        tracing::debug!(%error, "session ended with error");
    }
}

/// Run the SSH server until it fails or Ctrl+C is received.
pub async fn run(config: ServerConfig, profile: Profile) -> Result<()> {
    let host_key = load_or_generate_host_key(&config.host_key_path)?;

    let authorized_keys = match &config.authorized_keys_path {
        Some(path) => {
            let keys = auth::load_authorized_keys(path)?;
            if keys.is_none() {
                warn!(path = %path.display(), "authorized keys file contains no keys");
            }
            keys
        }
        None => None,
    };
    let authenticator = Arc::new(Authenticator::new(config.username.clone(), authorized_keys));

    let mut methods = MethodSet::empty();
    methods.push(MethodKind::PublicKey);
    if !authenticator.requires_publickey() {
        methods.push(MethodKind::None);
    }

    let russh_config = Arc::new(russh::server::Config {
        methods,
        keys: vec![host_key],
        inactivity_timeout: Some(Duration::from_secs(1800)),
        auth_rejection_time: Duration::from_secs(3),
        auth_rejection_time_initial: Some(Duration::from_secs(0)),
        nodelay: true,
        ..Default::default()
    });

    let mut server = PortfolioServer {
        authenticator,
        profile: Arc::new(profile),
        session_slots: Arc::new(Semaphore::new(config.max_sessions)),
    };

    info!(addr = %config.addr, "ssh server listening");
    if let Some(user) = &config.username {
        info!(user, "restricting logins to configured username");
    }

    tokio::select! {
        result = server.run_on_address(russh_config, config.addr) => {
            result.map_err(Error::Io)
        }
        _ = tokio::signal::ctrl_c() => {
            info!("shutdown signal received, stopping ssh server");
            Ok(())
        }
    }
}

/// Load the host key, or generate and persist a new Ed25519 key on first run.
fn load_or_generate_host_key(path: &Path) -> Result<PrivateKey> {
    if path.exists() {
        let key = PrivateKey::read_openssh_file(path)?;
        info!(path = %path.display(), "loaded ssh host key");
        return Ok(key);
    }

    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }

    let key = PrivateKey::random(&mut rand::rng(), Algorithm::Ed25519)?;
    key.write_openssh_file(path, LineEnding::LF)?;
    info!(path = %path.display(), "generated new ed25519 ssh host key");
    Ok(key)
}
