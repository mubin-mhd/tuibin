//! Tests for application state transitions and keyboard navigation.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ssh_portfolio::profile::Profile;
use ssh_portfolio::tui::app::{App, MENU, Screen};

fn test_app() -> App {
    let profile: Profile = toml::from_str(
        r#"
name = "Ada"
title = "Engineer"

[about]
description = "Hi."

[contact]
email = "a@b.c"

[[projects]]
name = "One"
description = "First."

[[projects]]
name = "Two"
description = "Second."
"#,
    )
    .expect("test profile parses");
    App::new(profile)
}

fn press(app: &mut App, code: KeyCode) -> bool {
    app.handle_key(KeyEvent::new(code, KeyModifiers::NONE))
}

#[test]
fn starts_on_home_and_running() {
    let app = test_app();
    assert!(app.running);
    assert_eq!(app.screen, Screen::Home);
}

#[test]
fn digit_keys_jump_to_screens() {
    let mut app = test_app();
    let expectations = [
        ('1', Screen::About),
        ('2', Screen::Experience),
        ('3', Screen::Projects),
        ('4', Screen::Skills),
        ('5', Screen::Contact),
    ];
    for (digit, screen) in expectations {
        press(&mut app, KeyCode::Char(digit));
        assert_eq!(app.screen, screen);
    }
}

#[test]
fn left_right_cycle_through_screens() {
    let mut app = test_app();
    press(&mut app, KeyCode::Right);
    assert_eq!(app.screen, Screen::About);
    press(&mut app, KeyCode::Char('l'));
    assert_eq!(app.screen, Screen::Experience);
    press(&mut app, KeyCode::Char('h'));
    assert_eq!(app.screen, Screen::About);
    // Cycling left from Home wraps around to Contact.
    press(&mut app, KeyCode::Left);
    assert_eq!(app.screen, Screen::Home);
    press(&mut app, KeyCode::Left);
    assert_eq!(app.screen, Screen::Contact);
}

#[test]
fn home_menu_selection_wraps_and_opens() {
    let mut app = test_app();
    press(&mut app, KeyCode::Up);
    assert_eq!(app.menu_index, MENU.len() - 1);
    press(&mut app, KeyCode::Down);
    assert_eq!(app.menu_index, 0);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.screen, MENU[1]);
}

#[test]
fn project_selection_and_detail() {
    let mut app = test_app();
    press(&mut app, KeyCode::Char('3'));
    assert_eq!(app.project_index, 0);
    assert!(!app.project_open);

    press(&mut app, KeyCode::Char('j'));
    assert_eq!(app.project_index, 1);
    press(&mut app, KeyCode::Char('j'));
    assert_eq!(app.project_index, 0, "selection wraps");

    press(&mut app, KeyCode::Enter);
    assert!(app.project_open);

    press(&mut app, KeyCode::Esc);
    assert!(!app.project_open);
    assert_eq!(app.screen, Screen::Projects, "esc closes detail first");

    press(&mut app, KeyCode::Esc);
    assert_eq!(app.screen, Screen::Home);
}

#[test]
fn scrolling_is_clamped_to_content() {
    let mut app = test_app();
    press(&mut app, KeyCode::Char('1'));
    // Renderer reports content height; simulate a 3-line overflow.
    app.max_scroll = 3;
    for _ in 0..10 {
        press(&mut app, KeyCode::Char('j'));
    }
    assert_eq!(app.scroll, 3);
    press(&mut app, KeyCode::Char('k'));
    assert_eq!(app.scroll, 2);
}

#[test]
fn quit_keys_stop_the_app() {
    let mut app = test_app();
    press(&mut app, KeyCode::Char('q'));
    assert!(!app.running);

    let mut app = test_app();
    app.handle_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
    assert!(!app.running);
}

#[test]
fn switching_screens_resets_scroll_and_detail() {
    let mut app = test_app();
    press(&mut app, KeyCode::Char('3'));
    press(&mut app, KeyCode::Enter);
    assert!(app.project_open);
    press(&mut app, KeyCode::Char('4'));
    assert!(!app.project_open);
    assert_eq!(app.scroll, 0);
}
