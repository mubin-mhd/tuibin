//! Runtime configuration, read from environment variables.
//!
//! A minimal `.env` loader is included so no extra dependency is needed:
//! if a `.env` file exists in the working directory it is parsed and any
//! variables not already set in the environment are applied.

use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

/// Configuration for the SSH server mode.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    /// Address the SSH server binds to.
    pub addr: SocketAddr,
    /// If set, only this SSH username is accepted.
    pub username: Option<String>,
    /// Path to the OpenSSH-format host private key. Generated if missing.
    pub host_key_path: PathBuf,
    /// Optional `authorized_keys` file. When present and non-empty the server
    /// requires public-key authentication; otherwise anyone may connect
    /// (public portfolio mode).
    pub authorized_keys_path: Option<PathBuf>,
    /// Path to the profile TOML file.
    pub profile_path: PathBuf,
    /// Maximum number of concurrent SSH sessions.
    pub max_sessions: usize,
}

impl ServerConfig {
    /// Build configuration from environment variables, falling back to
    /// sensible defaults for local development.
    pub fn from_env() -> Result<Self> {
        let host: IpAddr = env_or("SSH_HOST", "127.0.0.1")
            .parse()
            .map_err(|e| Error::Config(format!("invalid SSH_HOST: {e}")))?;
        let port: u16 = env_or("SSH_PORT", "2222")
            .parse()
            .map_err(|e| Error::Config(format!("invalid SSH_PORT: {e}")))?;
        let max_sessions: usize = env_or("SSH_MAX_SESSIONS", "32")
            .parse()
            .map_err(|e| Error::Config(format!("invalid SSH_MAX_SESSIONS: {e}")))?;

        Ok(Self {
            addr: SocketAddr::new(host, port),
            username: std::env::var("SSH_USERNAME").ok().filter(|s| !s.is_empty()),
            host_key_path: PathBuf::from(env_or("SSH_HOST_KEY_PATH", "./keys/host_key")),
            authorized_keys_path: std::env::var("AUTHORIZED_KEYS_PATH")
                .ok()
                .filter(|s| !s.is_empty())
                .map(PathBuf::from),
            profile_path: profile_path_from_env(),
            max_sessions,
        })
    }
}

/// Path to the profile TOML file (`PROFILE_PATH`, default `./data/profile.toml`).
pub fn profile_path_from_env() -> PathBuf {
    PathBuf::from(env_or("PROFILE_PATH", "./data/profile.toml"))
}

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key)
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| default.to_string())
}

/// Load `KEY=VALUE` pairs from a dotenv-style file without overriding
/// variables that are already set. Lines starting with `#` are ignored.
pub fn load_dotenv(path: &Path) {
    let Ok(contents) = std::fs::read_to_string(path) else {
        return;
    };
    for line in contents.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim().trim_matches('"').trim_matches('\'');
        if !key.is_empty() && std::env::var_os(key).is_none() {
            // SAFETY: called once at startup before any threads are spawned.
            unsafe { std::env::set_var(key, value) };
        }
    }
}
