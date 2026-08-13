//! Centralized visual theme.
//!
//! Every style used by the renderer lives here so the look stays consistent
//! and can be tuned in one place. Colors use the 256-color palette, which is
//! reliable across SSH clients (truecolor support cannot be assumed).

use ratatui::style::{Color, Modifier, Style};

/// Primary accent — headings, selection markers, key labels.
pub const ACCENT: Color = Color::Indexed(75);
/// Dimmer variant of the accent, used for structure close to accent content.
pub const ACCENT_DIM: Color = Color::Indexed(67);
/// Secondary accent — dates, technology tags, subtle emphasis.
pub const SECONDARY: Color = Color::Indexed(180);
/// Default body text.
pub const TEXT: Color = Color::Indexed(252);
/// De-emphasized text: hints, captions, separators.
pub const MUTED: Color = Color::Indexed(245);
/// Faint structural elements: borders, rules, empty bar segments.
pub const FAINT: Color = Color::Indexed(240);
/// Background of the selected row.
pub const SELECTED_BG: Color = Color::Indexed(236);
/// Positive states.
pub const SUCCESS: Color = Color::Indexed(108);
/// Errors and warnings.
pub const ERROR: Color = Color::Indexed(174);

pub fn title() -> Style {
    Style::new().fg(ACCENT).add_modifier(Modifier::BOLD)
}

pub fn heading() -> Style {
    Style::new().fg(TEXT).add_modifier(Modifier::BOLD)
}

pub fn text() -> Style {
    Style::new().fg(TEXT)
}

pub fn muted() -> Style {
    Style::new().fg(MUTED)
}

pub fn faint() -> Style {
    Style::new().fg(FAINT)
}

pub fn accent() -> Style {
    Style::new().fg(ACCENT)
}

pub fn secondary() -> Style {
    Style::new().fg(SECONDARY)
}

pub fn border() -> Style {
    Style::new().fg(FAINT)
}

pub fn border_focused() -> Style {
    Style::new().fg(ACCENT_DIM)
}

pub fn selected() -> Style {
    Style::new()
        .fg(ACCENT)
        .bg(SELECTED_BG)
        .add_modifier(Modifier::BOLD)
}

pub fn key_hint() -> Style {
    Style::new().fg(ACCENT_DIM).add_modifier(Modifier::BOLD)
}

pub fn tagline() -> Style {
    Style::new().fg(MUTED).add_modifier(Modifier::ITALIC)
}

pub fn error() -> Style {
    Style::new().fg(ERROR).add_modifier(Modifier::BOLD)
}
