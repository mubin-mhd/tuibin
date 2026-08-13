use serde::Deserialize;

use crate::error::{Error, Result};

/// Root of the portfolio content, deserialized from `data/profile.toml`.
#[derive(Debug, Clone, Deserialize)]
pub struct Profile {
    pub name: String,
    pub title: String,
    #[serde(default)]
    pub tagline: String,
    #[serde(default)]
    pub location: String,
    #[serde(default)]
    pub experience_years: u32,
    pub about: About,
    pub contact: Contact,
    #[serde(default)]
    pub skills: Vec<SkillGroup>,
    #[serde(default)]
    pub experience: Vec<Experience>,
    #[serde(default)]
    pub projects: Vec<Project>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct About {
    pub description: String,
    /// Current areas of focus, rendered as a bullet list.
    #[serde(default)]
    pub focus: Vec<String>,
    #[serde(default)]
    pub philosophy: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Contact {
    pub email: String,
    #[serde(default)]
    pub github: Option<String>,
    #[serde(default)]
    pub linkedin: Option<String>,
    #[serde(default)]
    pub website: Option<String>,
    /// e.g. "Remote positions", "International opportunities".
    #[serde(default)]
    pub availability: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SkillGroup {
    pub category: String,
    pub items: Vec<Skill>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Skill {
    pub name: String,
    /// Proficiency from 1 to 10, used for the skill bar width.
    #[serde(default = "default_skill_level")]
    pub level: u8,
}

fn default_skill_level() -> u8 {
    7
}

#[derive(Debug, Clone, Deserialize)]
pub struct Experience {
    pub company: String,
    pub role: String,
    pub start: String,
    pub end: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub highlights: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Project {
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub technologies: Vec<String>,
    #[serde(default)]
    pub highlights: Vec<String>,
    #[serde(default)]
    pub github: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
}

impl Profile {
    /// Sanity-check the loaded content so configuration mistakes surface at
    /// startup instead of at render time.
    pub fn validate(&self) -> Result<()> {
        if self.name.trim().is_empty() {
            return Err(Error::ProfileInvalid("`name` must not be empty".into()));
        }
        if self.title.trim().is_empty() {
            return Err(Error::ProfileInvalid("`title` must not be empty".into()));
        }
        if self.contact.email.trim().is_empty() {
            return Err(Error::ProfileInvalid(
                "`contact.email` must not be empty".into(),
            ));
        }
        for group in &self.skills {
            for skill in &group.items {
                if skill.level == 0 || skill.level > 10 {
                    return Err(Error::ProfileInvalid(format!(
                        "skill `{}` has level {}, expected 1..=10",
                        skill.name, skill.level
                    )));
                }
            }
        }
        Ok(())
    }
}
