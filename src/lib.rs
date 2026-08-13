//! ssh-portfolio — an interactive developer portfolio served over SSH.
//!
//! The crate is split into four areas:
//! - [`profile`]: the data model loaded from `data/profile.toml`
//! - [`tui`]: application state, event handling and rendering (ratatui)
//! - [`ssh`]: the russh server that runs the TUI inside SSH sessions
//! - [`config`]: environment-driven runtime configuration

pub mod config;
pub mod error;
pub mod profile;
pub mod ssh;
pub mod tui;

pub use error::{Error, Result};
