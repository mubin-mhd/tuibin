use std::path::PathBuf;

/// Project-level error type. Every fallible public function in this crate
/// returns [`Result`].
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("configuration error: {0}")]
    Config(String),

    #[error("failed to read profile file {path}: {source}")]
    ProfileRead {
        path: PathBuf,
        source: std::io::Error,
    },

    #[error("failed to parse profile TOML: {0}")]
    ProfileParse(#[from] toml::de::Error),

    #[error("invalid profile: {0}")]
    ProfileInvalid(String),

    #[error("ssh key error: {0}")]
    Key(#[from] russh::keys::ssh_key::Error),

    #[error("ssh error: {0}")]
    Ssh(#[from] russh::Error),

    #[error(transparent)]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;
