//! Rendering smoke tests: every screen must render without panicking at the
//! supported terminal sizes, and key content must be present.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ssh_portfolio::tui::app::App;
use ssh_portfolio::tui::ui;

fn test_app() -> App {
    let profile = ssh_portfolio::profile::load(std::path::Path::new("data/profile.toml"))
        .expect("bundled profile loads");
    App::new(profile)
}

fn render(app: &mut App, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("terminal");
    terminal
        .draw(|frame| ui::draw(frame, app))
        .expect("draw succeeds");
    let buffer = terminal.backend().buffer().clone();
    let mut out = String::new();
    for y in 0..height {
        for x in 0..width {
            out.push_str(buffer[(x, y)].symbol());
        }
        out.push('\n');
    }
    out
}

fn press(app: &mut App, code: KeyCode) {
    app.handle_key(KeyEvent::new(code, KeyModifiers::NONE));
}

#[test]
fn all_screens_render_at_supported_sizes() {
    for (width, height) in [(80, 24), (100, 30), (120, 40), (160, 50)] {
        let mut app = test_app();
        // Home
        let home = render(&mut app, width, height);
        assert!(home.contains("NAVIGATION"), "{width}x{height} home");

        for (key, marker) in [
            ('1', "ABOUT"),
            ('2', "EXPERIENCE"),
            ('3', "PROJECTS"),
            ('4', "SKILLS"),
            ('5', "CONTACT"),
        ] {
            press(&mut app, KeyCode::Char(key));
            let screen = render(&mut app, width, height);
            assert!(screen.contains(marker), "{width}x{height} {marker}");
        }
    }
}

#[test]
fn project_detail_renders() {
    let mut app = test_app();
    press(&mut app, KeyCode::Char('3'));
    press(&mut app, KeyCode::Enter);
    let detail = render(&mut app, 100, 30);
    assert!(detail.contains("TECHNOLOGIES"));
    assert!(detail.contains("github.com"));
}

#[test]
fn tiny_terminal_shows_resize_message_without_panicking() {
    let mut app = test_app();
    let out = render(&mut app, 40, 10);
    assert!(out.contains("too small"));
    // Even 1x1 must not panic.
    render(&mut app, 1, 1);
}

#[test]
fn scrolling_never_panics() {
    let mut app = test_app();
    press(&mut app, KeyCode::Char('2'));
    render(&mut app, 80, 24);
    for _ in 0..100 {
        press(&mut app, KeyCode::Char('j'));
        render(&mut app, 80, 24);
    }
}
