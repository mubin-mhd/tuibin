//! Application state and keyboard-driven state transitions.
//!
//! This module knows nothing about rendering or transports: the same `App`
//! drives the local terminal and every SSH session.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::profile::Profile;

/// The screens of the portfolio, in navigation order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Home,
    About,
    Experience,
    Projects,
    Skills,
    Contact,
}

impl Screen {
    pub const ALL: [Screen; 6] = [
        Screen::Home,
        Screen::About,
        Screen::Experience,
        Screen::Projects,
        Screen::Skills,
        Screen::Contact,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Screen::Home => "Home",
            Screen::About => "About",
            Screen::Experience => "Experience",
            Screen::Projects => "Projects",
            Screen::Skills => "Skills",
            Screen::Contact => "Contact",
        }
    }

    fn index(self) -> usize {
        Screen::ALL
            .iter()
            .position(|s| *s == self)
            .unwrap_or_default()
    }

    fn next(self) -> Screen {
        Screen::ALL[(self.index() + 1) % Screen::ALL.len()]
    }

    fn prev(self) -> Screen {
        Screen::ALL[(self.index() + Screen::ALL.len() - 1) % Screen::ALL.len()]
    }
}

/// Entries of the home-screen navigation menu, in display order.
pub const MENU: [Screen; 5] = [
    Screen::About,
    Screen::Experience,
    Screen::Projects,
    Screen::Skills,
    Screen::Contact,
];

/// Full portfolio application state.
pub struct App {
    pub profile: Profile,
    pub running: bool,
    pub screen: Screen,
    /// Selected entry in the home navigation menu.
    pub menu_index: usize,
    /// Selected project in the projects list.
    pub project_index: usize,
    /// Whether the project detail view is open.
    pub project_open: bool,
    /// Vertical scroll offset of the current screen's content.
    pub scroll: u16,
    /// Upper bound for `scroll`, updated by the renderer each frame.
    pub max_scroll: u16,
}

impl App {
    pub fn new(profile: Profile) -> Self {
        Self {
            profile,
            running: true,
            screen: Screen::Home,
            menu_index: 0,
            project_index: 0,
            project_open: false,
            scroll: 0,
            max_scroll: 0,
        }
    }

    /// Apply a key press to the state. Returns `true` if the state changed
    /// and the UI should be redrawn.
    pub fn handle_key(&mut self, key: KeyEvent) -> bool {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.running = false;
            return true;
        }

        match key.code {
            KeyCode::Char('q') => {
                self.running = false;
                true
            }
            KeyCode::Char('1') => self.go_to(Screen::About),
            KeyCode::Char('2') => self.go_to(Screen::Experience),
            KeyCode::Char('3') => self.go_to(Screen::Projects),
            KeyCode::Char('4') => self.go_to(Screen::Skills),
            KeyCode::Char('5') => self.go_to(Screen::Contact),
            KeyCode::Char('h') | KeyCode::Left => self.go_to(self.screen.prev()),
            KeyCode::Char('l') | KeyCode::Right => self.go_to(self.screen.next()),
            KeyCode::Char('j') | KeyCode::Down => self.move_down(),
            KeyCode::Char('k') | KeyCode::Up => self.move_up(),
            KeyCode::Enter => self.select(),
            KeyCode::Esc => self.back(),
            _ => false,
        }
    }

    fn go_to(&mut self, screen: Screen) -> bool {
        if self.screen == screen {
            return false;
        }
        self.screen = screen;
        self.scroll = 0;
        self.max_scroll = 0;
        self.project_open = false;
        true
    }

    fn move_down(&mut self) -> bool {
        match self.screen {
            Screen::Home => {
                self.menu_index = (self.menu_index + 1) % MENU.len();
                true
            }
            Screen::Projects if !self.project_open => {
                let count = self.profile.projects.len();
                if count == 0 {
                    return false;
                }
                self.project_index = (self.project_index + 1) % count;
                true
            }
            _ => {
                if self.scroll < self.max_scroll {
                    self.scroll += 1;
                    true
                } else {
                    false
                }
            }
        }
    }

    fn move_up(&mut self) -> bool {
        match self.screen {
            Screen::Home => {
                self.menu_index = (self.menu_index + MENU.len() - 1) % MENU.len();
                true
            }
            Screen::Projects if !self.project_open => {
                let count = self.profile.projects.len();
                if count == 0 {
                    return false;
                }
                self.project_index = (self.project_index + count - 1) % count;
                true
            }
            _ => {
                if self.scroll > 0 {
                    self.scroll -= 1;
                    true
                } else {
                    false
                }
            }
        }
    }

    fn select(&mut self) -> bool {
        match self.screen {
            Screen::Home => self.go_to(MENU[self.menu_index]),
            Screen::Projects if !self.project_open && !self.profile.projects.is_empty() => {
                self.project_open = true;
                self.scroll = 0;
                self.max_scroll = 0;
                true
            }
            _ => false,
        }
    }

    fn back(&mut self) -> bool {
        if self.project_open {
            self.project_open = false;
            self.scroll = 0;
            true
        } else if self.screen != Screen::Home {
            self.go_to(Screen::Home)
        } else {
            false
        }
    }
}
