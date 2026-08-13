//! Tests for profile TOML parsing and validation.

use ssh_portfolio::profile::Profile;

const FULL_PROFILE: &str = r#"
name = "Ada Lovelace"
title = "Frontend Engineer"
tagline = "Building fast web experiences"
location = "London"
experience_years = 5

[about]
description = "An engineer."
focus = ["React", "Rust"]
philosophy = "Simple beats clever."

[contact]
email = "ada@example.com"
github = "https://github.com/ada"
availability = ["Remote positions"]

[[skills]]
category = "Frontend"
items = [{ name = "React", level = 9 }, { name = "TypeScript" }]

[[experience]]
company = "Analytical Engines Ltd"
role = "Engineer"
start = "2021"
end = "Present"
description = "Programs."
highlights = ["Wrote the first one"]

[[projects]]
name = "Notes"
description = "Annotated translation."
technologies = ["Rust"]
github = "https://github.com/ada/notes"
"#;

#[test]
fn parses_full_profile() {
    let profile: Profile = toml::from_str(FULL_PROFILE).expect("profile should parse");
    profile.validate().expect("profile should be valid");

    assert_eq!(profile.name, "Ada Lovelace");
    assert_eq!(profile.experience_years, 5);
    assert_eq!(profile.about.focus.len(), 2);
    assert_eq!(profile.skills[0].items.len(), 2);
    // Missing level falls back to the default.
    assert_eq!(profile.skills[0].items[1].level, 7);
    assert_eq!(profile.experience[0].end, "Present");
    assert_eq!(profile.projects[0].technologies, vec!["Rust"]);
    assert!(profile.projects[0].url.is_none());
    assert_eq!(profile.contact.email, "ada@example.com");
}

#[test]
fn parses_minimal_profile() {
    let minimal = r#"
name = "Ada"
title = "Engineer"

[about]
description = "Hi."

[contact]
email = "a@b.c"
"#;
    let profile: Profile = toml::from_str(minimal).expect("minimal profile should parse");
    profile.validate().expect("minimal profile should be valid");
    assert!(profile.skills.is_empty());
    assert!(profile.projects.is_empty());
    assert!(profile.experience.is_empty());
}

#[test]
fn rejects_empty_name() {
    let profile: Profile = toml::from_str(
        r#"
name = "  "
title = "Engineer"

[about]
description = "Hi."

[contact]
email = "a@b.c"
"#,
    )
    .expect("should parse");
    assert!(profile.validate().is_err());
}

#[test]
fn rejects_out_of_range_skill_level() {
    let profile: Profile = toml::from_str(
        r#"
name = "Ada"
title = "Engineer"

[about]
description = "Hi."

[contact]
email = "a@b.c"

[[skills]]
category = "Frontend"
items = [{ name = "React", level = 11 }]
"#,
    )
    .expect("should parse");
    assert!(profile.validate().is_err());
}

#[test]
fn missing_required_field_fails_to_parse() {
    let result: Result<Profile, _> = toml::from_str(
        r#"
name = "Ada"
title = "Engineer"

[about]
description = "Hi."
"#,
    );
    assert!(result.is_err(), "missing [contact] must be a parse error");
}

#[test]
fn ships_with_a_valid_default_profile() {
    let profile = ssh_portfolio::profile::load(std::path::Path::new("data/profile.toml"))
        .expect("bundled data/profile.toml must load");
    assert!(!profile.projects.is_empty());
    assert!(!profile.skills.is_empty());
}
