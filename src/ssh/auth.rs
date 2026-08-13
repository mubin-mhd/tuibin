//! Authentication policy.
//!
//! Two modes, decided by configuration:
//! - **Restricted** (an `authorized_keys` file is configured and non-empty):
//!   only listed public keys may log in.
//! - **Open portfolio** (no authorized keys configured): any client is
//!   accepted without credentials, which is the typical setup for a public
//!   `ssh portfolio@host` showcase. A warning is logged at startup.
//!
//! In both modes an optional username restriction applies.

use std::path::Path;

use russh::keys::PublicKey;
use tracing::warn;

use crate::error::{Error, Result};

/// Immutable authentication policy shared by all sessions.
#[derive(Debug)]
pub struct Authenticator {
    /// If set, only this SSH username is allowed.
    username: Option<String>,
    /// If set, public-key authentication against these keys is required.
    authorized_keys: Option<Vec<PublicKey>>,
}

impl Authenticator {
    pub fn new(username: Option<String>, authorized_keys: Option<Vec<PublicKey>>) -> Self {
        if authorized_keys.is_none() {
            warn!("no authorized_keys configured: running in open portfolio mode");
        }
        Self {
            username,
            authorized_keys,
        }
    }

    /// Whether clients must present a public key.
    pub fn requires_publickey(&self) -> bool {
        self.authorized_keys.is_some()
    }

    pub fn user_allowed(&self, user: &str) -> bool {
        match &self.username {
            Some(expected) => expected == user,
            None => true,
        }
    }

    /// Verify an offered public key (russh has already checked the
    /// signature by the time this is consulted for the final decision).
    pub fn key_allowed(&self, key: &PublicKey) -> bool {
        match &self.authorized_keys {
            Some(keys) => keys.iter().any(|k| k.key_data() == key.key_data()),
            // Open mode: key-based logins are fine too.
            None => true,
        }
    }
}

/// Parse an OpenSSH `authorized_keys` file. Returns `Ok(None)` when the file
/// contains no keys, so the caller can fall back to open mode explicitly.
pub fn load_authorized_keys(path: &Path) -> Result<Option<Vec<PublicKey>>> {
    let contents = std::fs::read_to_string(path).map_err(|e| {
        Error::Config(format!(
            "cannot read authorized keys file {}: {e}",
            path.display()
        ))
    })?;

    let mut keys = Vec::new();
    for (line_no, line) in contents.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let key = PublicKey::from_openssh(line).map_err(|e| {
            Error::Config(format!(
                "invalid public key on line {} of {}: {e}",
                line_no + 1,
                path.display()
            ))
        })?;
        keys.push(key);
    }

    Ok(if keys.is_empty() { None } else { Some(keys) })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_KEY: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIApZT6G2eDUsN6uk44YX3LnOdCrGiXi5NIO6M0IoqJu+ test@example";

    fn test_key() -> PublicKey {
        PublicKey::from_openssh(TEST_KEY).expect("valid test key")
    }

    #[test]
    fn open_mode_accepts_any_user_and_key() {
        let auth = Authenticator::new(None, None);
        assert!(!auth.requires_publickey());
        assert!(auth.user_allowed("anyone"));
        assert!(auth.key_allowed(&test_key()));
    }

    #[test]
    fn username_restriction_is_enforced() {
        let auth = Authenticator::new(Some("profile".into()), None);
        assert!(auth.user_allowed("profile"));
        assert!(!auth.user_allowed("root"));
    }

    #[test]
    fn restricted_mode_only_accepts_listed_keys() {
        let auth = Authenticator::new(None, Some(vec![test_key()]));
        assert!(auth.requires_publickey());
        assert!(auth.key_allowed(&test_key()));

        let other = PublicKey::from_openssh(
            "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAICf5dcNM55X4eJgqf/FwcsvCe9UqkvRnmAg/ln9571Ix other@example",
        )
        .expect("valid other key");
        assert!(!auth.key_allowed(&other));
    }
}
