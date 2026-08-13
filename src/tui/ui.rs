//! Rendering. Pure: reads [`App`] state, draws a frame, and reports content
//! height back to the app so scrolling can be clamped. No input handling.

use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, BorderType, Borders, List, ListItem, ListState, Padding, Paragraph, Scrollbar,
    ScrollbarOrientation, ScrollbarState,
};

use crate::profile::Profile;
use crate::tui::app::{App, MENU, Screen};
use crate::tui::theme;

/// Minimum terminal size before the friendly resize message is shown.
pub const MIN_WIDTH: u16 = 70;
pub const MIN_HEIGHT: u16 = 18;

/// Render one frame of the application.
pub fn draw(frame: &mut Frame, app: &mut App) {
    let area = frame.area();

    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        render_too_small(frame, area);
        return;
    }

    match app.screen {
        Screen::Home => render_home(frame, area, app),
        _ => render_content_screen(frame, area, app),
    }
}

fn render_too_small(frame: &mut Frame, area: Rect) {
    let lines = vec![
        Line::styled("Terminal window is too small.", theme::heading()),
        Line::raw(""),
        Line::styled("Please resize your terminal to at least", theme::muted()),
        Line::styled(
            format!("{MIN_WIDTH}x{MIN_HEIGHT} for the best experience."),
            theme::muted(),
        ),
    ];
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(theme::border());
    let height = lines.len() as u16;
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let centered = center_vertically(inner, height);
    frame.render_widget(Paragraph::new(lines).alignment(Alignment::Center), centered);
}

// ---------------------------------------------------------------------------
// Home
// ---------------------------------------------------------------------------

fn render_home(frame: &mut Frame, area: Rect, app: &mut App) {
    let outer = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(theme::border());
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    let [hero, menu, footer] = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(MENU.len() as u16 + 3),
        Constraint::Length(1),
    ])
    .areas(inner);

    render_hero(frame, hero, &app.profile);
    render_home_menu(frame, menu, app);
    render_hints(
        frame,
        footer,
        &[
            ("↑↓", "navigate"),
            ("⏎", "select"),
            ("1-5", "jump"),
            ("q", "quit"),
        ],
    );
}

fn render_hero(frame: &mut Frame, area: Rect, profile: &Profile) {
    let spaced_name: String = {
        let upper = profile.name.to_uppercase();
        let mut out = String::new();
        for (i, c) in upper.chars().enumerate() {
            if i > 0 {
                out.push(' ');
            }
            out.push(c);
        }
        out
    };

    let focus_line = if profile.about.focus.is_empty() {
        profile.title.clone()
    } else {
        profile.about.focus.join("  •  ")
    };

    let mut lines = vec![
        Line::styled("◆ ◆ ◆", Style::new().fg(theme::ACCENT_DIM)),
        Line::raw(""),
        Line::styled(spaced_name, theme::title().add_modifier(Modifier::BOLD)),
        Line::raw(""),
        Line::styled(profile.title.to_uppercase(), theme::heading()),
    ];
    if !profile.tagline.is_empty() {
        lines.push(Line::raw(""));
        lines.push(Line::styled(profile.tagline.clone(), theme::tagline()));
    }
    lines.push(Line::raw(""));
    lines.push(Line::styled(focus_line, theme::secondary()));

    let height = lines.len() as u16;
    let centered = center_vertically(area, height);
    frame.render_widget(Paragraph::new(lines).alignment(Alignment::Center), centered);
}

fn render_home_menu(frame: &mut Frame, area: Rect, app: &mut App) {
    let width = (area.width.saturating_sub(6)).min(52);
    let x = area.x + (area.width.saturating_sub(width)) / 2;
    let menu_area = Rect::new(x, area.y, width, area.height);

    let descriptions = [
        "Who I am and what I care about",
        "Where I have worked",
        "Things I have built",
        "Technologies I work with",
        "How to reach me",
    ];

    let items: Vec<ListItem> = MENU
        .iter()
        .zip(descriptions)
        .enumerate()
        .map(|(i, (screen, desc))| {
            let label = format!("[{}] {:<12}", i + 1, screen.title());
            ListItem::new(Line::from(vec![
                Span::styled(label, theme::accent()),
                Span::styled(desc, theme::muted()),
            ]))
        })
        .collect();

    let list = List::new(items)
        .block(
            Block::new()
                .borders(Borders::TOP)
                .border_style(theme::border())
                .title(Line::styled(" NAVIGATION ", theme::muted()))
                .padding(Padding::new(1, 1, 1, 0)),
        )
        .highlight_style(theme::selected())
        .highlight_symbol("❯ ");

    let mut state = ListState::default().with_selected(Some(app.menu_index));
    frame.render_stateful_widget(list, menu_area, &mut state);
}

// ---------------------------------------------------------------------------
// Content screens (About / Experience / Projects / Skills / Contact)
// ---------------------------------------------------------------------------

fn render_content_screen(frame: &mut Frame, area: Rect, app: &mut App) {
    let [header, body, footer] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Fill(1),
        Constraint::Length(1),
    ])
    .areas(area);

    render_header(frame, header, app);

    match app.screen {
        Screen::Projects if !app.project_open => render_project_list(frame, body, app),
        _ => render_scrollable_body(frame, body, app),
    }

    let hints: &[(&str, &str)] = match app.screen {
        Screen::Projects if !app.project_open => &[
            ("↑↓", "select"),
            ("⏎", "open"),
            ("←→", "switch"),
            ("esc", "home"),
            ("q", "quit"),
        ],
        Screen::Projects => &[
            ("↑↓", "scroll"),
            ("esc", "back"),
            ("←→", "switch"),
            ("q", "quit"),
        ],
        _ => &[
            ("↑↓", "scroll"),
            ("←→", "switch"),
            ("esc", "home"),
            ("q", "quit"),
        ],
    };
    render_hints(frame, footer, hints);
}

fn render_header(frame: &mut Frame, area: Rect, app: &App) {
    let mut spans = vec![
        Span::styled("◆ ", theme::accent()),
        Span::styled(app.profile.name.clone(), theme::heading()),
        Span::styled("  ·  ", theme::faint()),
    ];
    for (i, screen) in Screen::ALL.iter().enumerate().skip(1) {
        if i > 1 {
            spans.push(Span::styled("  ", theme::faint()));
        }
        let style = if *screen == app.screen {
            theme::title().add_modifier(Modifier::UNDERLINED)
        } else {
            theme::muted()
        };
        spans.push(Span::styled(screen.title(), style));
    }

    let block = Block::new()
        .borders(Borders::BOTTOM)
        .border_style(theme::border());
    let inner = block.inner(area);
    frame.render_widget(block, area);
    frame.render_widget(Paragraph::new(Line::from(spans)), inner);
}

/// Render the current screen's content as scrollable lines inside a rounded
/// panel, with a scrollbar when the content overflows.
fn render_scrollable_body(frame: &mut Frame, area: Rect, app: &mut App) {
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(theme::border_focused())
        .title(Line::styled(
            format!(" {} ", app.screen.title().to_uppercase()),
            theme::title(),
        ))
        .padding(Padding::new(2, 2, 1, 1));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let width = inner.width as usize;
    let lines = match app.screen {
        Screen::About => about_lines(&app.profile, width),
        Screen::Experience => experience_lines(&app.profile, width),
        Screen::Projects => project_detail_lines(&app.profile, app.project_index, width),
        Screen::Skills => skills_lines(&app.profile, width),
        Screen::Contact => contact_lines(&app.profile, width),
        Screen::Home => Vec::new(),
    };

    let total = lines.len() as u16;
    let max_scroll = total.saturating_sub(inner.height);
    let scroll = app.scroll.min(max_scroll);

    frame.render_widget(Paragraph::new(lines).scroll((scroll, 0)), inner);

    if max_scroll > 0 {
        let mut state = ScrollbarState::new(max_scroll as usize).position(scroll as usize);
        let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
            .style(theme::faint())
            .thumb_style(theme::muted());
        frame.render_stateful_widget(scrollbar, area, &mut state);
    }

    app.scroll = scroll;
    app.max_scroll = max_scroll;
}

fn about_lines(profile: &Profile, width: usize) -> Vec<Line<'static>> {
    let mut lines = Vec::new();

    lines.push(Line::from(vec![
        Span::styled(profile.name.clone(), theme::heading()),
        Span::styled("  —  ", theme::faint()),
        Span::styled(profile.title.clone(), theme::accent()),
    ]));

    let mut meta = Vec::new();
    if !profile.location.is_empty() {
        meta.push(profile.location.clone());
    }
    if profile.experience_years > 0 {
        meta.push(format!("{}+ years of experience", profile.experience_years));
    }
    if !meta.is_empty() {
        lines.push(Line::styled(meta.join("   ·   "), theme::muted()));
    }

    lines.push(Line::raw(""));
    push_wrapped(&mut lines, &profile.about.description, width, theme::text());

    if !profile.about.focus.is_empty() {
        lines.push(Line::raw(""));
        lines.push(section_rule("CURRENT FOCUS", width));
        lines.push(Line::raw(""));
        for item in &profile.about.focus {
            lines.push(Line::from(vec![
                Span::styled("• ", theme::accent()),
                Span::styled(item.clone(), theme::text()),
            ]));
        }
    }

    if let Some(philosophy) = &profile.about.philosophy {
        lines.push(Line::raw(""));
        lines.push(section_rule("PHILOSOPHY", width));
        lines.push(Line::raw(""));
        for wrapped in wrap_text(philosophy, width.saturating_sub(2)) {
            lines.push(Line::styled(format!("“{wrapped}”"), theme::tagline()));
        }
    }

    lines
}

fn experience_lines(profile: &Profile, width: usize) -> Vec<Line<'static>> {
    let mut lines = Vec::new();

    for (i, exp) in profile.experience.iter().enumerate() {
        if i > 0 {
            lines.push(Line::raw(""));
            lines.push(Line::raw(""));
        }

        let dates = format!("{} ", exp.start);
        let end = format!(" {}", exp.end);
        let rule_len = width
            .saturating_sub(dates.chars().count() + end.chars().count())
            .min(48);
        lines.push(Line::from(vec![
            Span::styled(dates, theme::secondary().add_modifier(Modifier::BOLD)),
            Span::styled("─".repeat(rule_len), theme::faint()),
            Span::styled(end, theme::secondary().add_modifier(Modifier::BOLD)),
        ]));
        lines.push(Line::raw(""));
        lines.push(Line::from(vec![
            Span::raw("      "),
            Span::styled(exp.role.clone(), theme::heading()),
        ]));
        lines.push(Line::from(vec![
            Span::raw("      "),
            Span::styled(exp.company.clone(), theme::accent()),
        ]));

        if !exp.description.is_empty() {
            lines.push(Line::raw(""));
            for wrapped in wrap_text(&exp.description, width.saturating_sub(6)) {
                lines.push(Line::from(vec![
                    Span::raw("      "),
                    Span::styled(wrapped, theme::muted()),
                ]));
            }
        }

        if !exp.highlights.is_empty() {
            lines.push(Line::raw(""));
            for highlight in &exp.highlights {
                let mut first = true;
                for wrapped in wrap_text(highlight, width.saturating_sub(8)) {
                    let bullet = if first { "• " } else { "  " };
                    first = false;
                    lines.push(Line::from(vec![
                        Span::raw("      "),
                        Span::styled(bullet, theme::accent()),
                        Span::styled(wrapped, theme::text()),
                    ]));
                }
            }
        }
    }

    if lines.is_empty() {
        lines.push(Line::styled("No experience entries yet.", theme::muted()));
    }

    lines
}

fn render_project_list(frame: &mut Frame, area: Rect, app: &mut App) {
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(theme::border_focused())
        .title(Line::styled(" PROJECTS ", theme::title()))
        .padding(Padding::new(2, 2, 1, 1));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if app.profile.projects.is_empty() {
        frame.render_widget(
            Paragraph::new(Line::styled("No projects yet.", theme::muted())),
            inner,
        );
        return;
    }

    let items: Vec<ListItem> = app
        .profile
        .projects
        .iter()
        .map(|project| {
            let tech = project.technologies.join(" + ");
            let mut text = vec![
                Line::styled(project.name.clone(), theme::heading()),
                Line::styled(format!("  {tech}"), theme::secondary()),
                Line::styled(
                    format!("  {}", first_sentence(&project.description)),
                    theme::muted(),
                ),
                Line::raw(""),
            ];
            if tech.is_empty() {
                text.remove(1);
            }
            ListItem::new(text)
        })
        .collect();

    let list = List::new(items)
        .highlight_style(Style::new().add_modifier(Modifier::BOLD))
        .highlight_symbol(Span::styled("❯ ", theme::accent()));

    let mut state = ListState::default().with_selected(Some(app.project_index));
    frame.render_stateful_widget(list, inner, &mut state);
}

fn project_detail_lines(profile: &Profile, index: usize, width: usize) -> Vec<Line<'static>> {
    let Some(project) = profile.projects.get(index) else {
        return vec![Line::styled("Project not found.", theme::error())];
    };

    let mut lines = vec![
        Line::styled(project.name.clone(), theme::title()),
        Line::raw(""),
    ];

    push_wrapped(&mut lines, &project.description, width, theme::text());

    if !project.technologies.is_empty() {
        lines.push(Line::raw(""));
        lines.push(section_rule("TECHNOLOGIES", width));
        lines.push(Line::raw(""));
        let chips = project
            .technologies
            .iter()
            .map(|t| format!("[{t}]"))
            .collect::<Vec<_>>()
            .join("  ");
        push_wrapped(&mut lines, &chips, width, theme::secondary());
    }

    if !project.highlights.is_empty() {
        lines.push(Line::raw(""));
        lines.push(section_rule("HIGHLIGHTS", width));
        lines.push(Line::raw(""));
        for highlight in &project.highlights {
            let mut first = true;
            for wrapped in wrap_text(highlight, width.saturating_sub(2)) {
                let bullet = if first { "• " } else { "  " };
                first = false;
                lines.push(Line::from(vec![
                    Span::styled(bullet, theme::accent()),
                    Span::styled(wrapped, theme::text()),
                ]));
            }
        }
    }

    if project.github.is_some() || project.url.is_some() {
        lines.push(Line::raw(""));
        lines.push(section_rule("LINKS", width));
        lines.push(Line::raw(""));
        if let Some(github) = &project.github {
            lines.push(link_line("GitHub", github));
        }
        if let Some(url) = &project.url {
            lines.push(link_line("Live", url));
        }
        lines.push(Line::raw(""));
        lines.push(Line::styled(
            "Select a URL with your mouse to copy it.",
            theme::faint(),
        ));
    }

    lines
}

fn skills_lines(profile: &Profile, width: usize) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    let name_width = profile
        .skills
        .iter()
        .flat_map(|g| g.items.iter())
        .map(|s| s.name.chars().count())
        .max()
        .unwrap_or(10)
        .max(8);
    let bar_width = width.saturating_sub(name_width + 4).clamp(10, 30);

    for (i, group) in profile.skills.iter().enumerate() {
        if i > 0 {
            lines.push(Line::raw(""));
        }
        lines.push(Line::styled(
            group.category.to_uppercase(),
            theme::heading(),
        ));
        lines.push(Line::styled(
            "━".repeat((name_width + bar_width + 2).min(width)),
            theme::faint(),
        ));
        lines.push(Line::raw(""));

        for skill in &group.items {
            let filled = (usize::from(skill.level) * bar_width) / 10;
            lines.push(Line::from(vec![
                Span::styled(format!("{:<name_width$}", skill.name), theme::text()),
                Span::raw("  "),
                Span::styled("█".repeat(filled), theme::accent()),
                Span::styled("░".repeat(bar_width - filled), theme::faint()),
            ]));
        }
    }

    if lines.is_empty() {
        lines.push(Line::styled("No skills listed yet.", theme::muted()));
    }

    lines
}

fn contact_lines(profile: &Profile, width: usize) -> Vec<Line<'static>> {
    let contact = &profile.contact;
    let mut lines = vec![
        Line::styled("Let's build something together.", theme::heading()),
        Line::raw(""),
    ];

    lines.push(link_line("Email", &contact.email));
    if let Some(github) = &contact.github {
        lines.push(link_line("GitHub", github));
    }
    if let Some(linkedin) = &contact.linkedin {
        lines.push(link_line("LinkedIn", linkedin));
    }
    if let Some(website) = &contact.website {
        lines.push(link_line("Website", website));
    }

    if !contact.availability.is_empty() {
        lines.push(Line::raw(""));
        lines.push(section_rule("AVAILABLE FOR", width));
        lines.push(Line::raw(""));
        for item in &contact.availability {
            lines.push(Line::from(vec![
                Span::styled("• ", theme::accent()),
                Span::styled(item.clone(), theme::text()),
            ]));
        }
    }

    lines.push(Line::raw(""));
    lines.push(Line::styled(
        "Select a URL with your mouse to copy it.",
        theme::faint(),
    ));

    lines
}

// ---------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------

fn render_hints(frame: &mut Frame, area: Rect, hints: &[(&str, &str)]) {
    let mut spans = Vec::with_capacity(hints.len() * 3);
    for (i, (key, action)) in hints.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled("   ", theme::faint()));
        }
        spans.push(Span::styled(format!(" {key} "), theme::key_hint()));
        spans.push(Span::styled(format!(" {action}"), theme::muted()));
    }
    frame.render_widget(
        Paragraph::new(Line::from(spans)).alignment(Alignment::Center),
        area,
    );
}

fn section_rule(title: &str, width: usize) -> Line<'static> {
    let label = format!("{title} ");
    let rest = width.saturating_sub(label.chars().count()).min(40);
    Line::from(vec![
        Span::styled(label, theme::muted().add_modifier(Modifier::BOLD)),
        Span::styled("─".repeat(rest), theme::faint()),
    ])
}

fn link_line(label: &str, value: &str) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("{label:<10}"), theme::muted()),
        Span::styled(
            value.to_string(),
            theme::accent().add_modifier(Modifier::UNDERLINED),
        ),
    ])
}

fn push_wrapped(lines: &mut Vec<Line<'static>>, text: &str, width: usize, style: Style) {
    for wrapped in wrap_text(text, width) {
        lines.push(Line::styled(wrapped, style));
    }
}

/// Greedy word-wrap that keeps line counts exact so scrolling stays correct.
fn wrap_text(text: &str, width: usize) -> Vec<String> {
    let width = width.max(16);
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut current = String::new();
        for word in paragraph.split_whitespace() {
            if current.is_empty() {
                current = word.to_string();
            } else if current.chars().count() + 1 + word.chars().count() <= width {
                current.push(' ');
                current.push_str(word);
            } else {
                lines.push(std::mem::take(&mut current));
                current = word.to_string();
            }
        }
        lines.push(current);
    }
    // Drop a single trailing empty line produced by trailing newlines.
    while lines.last().is_some_and(|l| l.is_empty()) && lines.len() > 1 {
        lines.pop();
    }
    lines
}

fn first_sentence(text: &str) -> String {
    let first_line = text.lines().next().unwrap_or_default();
    match first_line.find(". ") {
        Some(i) => first_line[..=i].to_string(),
        None => first_line.to_string(),
    }
}

fn center_vertically(area: Rect, content_height: u16) -> Rect {
    let top = area.height.saturating_sub(content_height) / 2;
    Rect {
        x: area.x,
        y: area.y + top,
        width: area.width,
        height: content_height.min(area.height),
    }
}
