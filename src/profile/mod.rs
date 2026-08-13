//! Profile data: the content rendered by the TUI, loaded from TOML.

mod model;

pub use model::{About, Contact, Experience, Profile, Project, Skill, SkillGroup};

use std::path::Path;

use crate::error::{Error, Result};

/// Load and validate a profile from a TOML file.
pub fn load(path: &Path) -> Result<Profile> {
    let raw = std::fs::read_to_string(path).map_err(|source| Error::ProfileRead {
        path: path.to_path_buf(),
        source,
    })?;
    let profile: Profile = toml::from_str(&raw)?;
    profile.validate()?;
    Ok(profile)
}
