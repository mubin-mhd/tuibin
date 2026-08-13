//! Input handling.
//!
//! Local mode reads [`crossterm::event`] directly. SSH sessions receive raw
//! bytes from the channel, which [`decode_bytes`] turns into the same
//! [`KeyEvent`] values so both transports share one code path through
//! [`crate::tui::app::App::handle_key`].

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// Decode a chunk of raw terminal input bytes into key events.
///
/// Supports the sequences a portfolio TUI actually needs: printable
/// characters (UTF-8), Enter, Tab, Backspace, Esc, Ctrl+C, arrow keys,
/// Home/End and PageUp/PageDown. Unrecognized escape sequences are dropped
/// rather than misinterpreted.
pub fn decode_bytes(bytes: &[u8]) -> Vec<KeyEvent> {
    let mut events = Vec::new();
    let mut i = 0;

    while i < bytes.len() {
        let b = bytes[i];
        match b {
            0x1b => {
                let (event, consumed) = decode_escape(&bytes[i..]);
                if let Some(code) = event {
                    events.push(KeyEvent::new(code, KeyModifiers::NONE));
                }
                i += consumed;
            }
            0x03 => {
                events.push(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
                i += 1;
            }
            b'\r' | b'\n' => {
                events.push(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
                i += 1;
            }
            b'\t' => {
                events.push(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
                i += 1;
            }
            0x7f | 0x08 => {
                events.push(KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE));
                i += 1;
            }
            // Other C0 control bytes: ignore.
            0x00..=0x1f => {
                i += 1;
            }
            _ => {
                let len = utf8_len(b);
                if i + len <= bytes.len()
                    && let Ok(s) = std::str::from_utf8(&bytes[i..i + len])
                    && let Some(c) = s.chars().next()
                {
                    events.push(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
                }
                i += len;
            }
        }
    }

    events
}

/// Decode one escape sequence starting at `bytes[0] == 0x1b`.
/// Returns the decoded key (if any) and the number of bytes consumed.
fn decode_escape(bytes: &[u8]) -> (Option<KeyCode>, usize) {
    // Lone ESC (or ESC at end of packet).
    if bytes.len() == 1 {
        return (Some(KeyCode::Esc), 1);
    }

    match bytes[1] {
        // CSI sequences: ESC [ ...
        b'[' => {
            if bytes.len() == 2 {
                return (None, 2);
            }
            match bytes[2] {
                b'A' => (Some(KeyCode::Up), 3),
                b'B' => (Some(KeyCode::Down), 3),
                b'C' => (Some(KeyCode::Right), 3),
                b'D' => (Some(KeyCode::Left), 3),
                b'H' => (Some(KeyCode::Home), 3),
                b'F' => (Some(KeyCode::End), 3),
                b'5' if bytes.get(3) == Some(&b'~') => (Some(KeyCode::PageUp), 4),
                b'6' if bytes.get(3) == Some(&b'~') => (Some(KeyCode::PageDown), 4),
                _ => {
                    // Skip the remainder of an unknown CSI sequence.
                    let mut consumed = 2;
                    for &byte in &bytes[2..] {
                        consumed += 1;
                        if (0x40..=0x7e).contains(&byte) {
                            break;
                        }
                    }
                    (None, consumed)
                }
            }
        }
        // SS3 sequences (application cursor mode): ESC O ...
        b'O' => {
            if bytes.len() == 2 {
                return (None, 2);
            }
            match bytes[2] {
                b'A' => (Some(KeyCode::Up), 3),
                b'B' => (Some(KeyCode::Down), 3),
                b'C' => (Some(KeyCode::Right), 3),
                b'D' => (Some(KeyCode::Left), 3),
                b'H' => (Some(KeyCode::Home), 3),
                b'F' => (Some(KeyCode::End), 3),
                _ => (None, 3),
            }
        }
        // ESC followed by anything else: treat as Esc, reprocess the rest.
        _ => (Some(KeyCode::Esc), 1),
    }
}

fn utf8_len(first: u8) -> usize {
    match first {
        0x00..=0x7f => 1,
        0xc0..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf7 => 4,
        _ => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(bytes: &[u8]) -> Vec<KeyCode> {
        decode_bytes(bytes).into_iter().map(|e| e.code).collect()
    }

    #[test]
    fn decodes_plain_characters() {
        assert_eq!(
            codes(b"qj1"),
            vec![KeyCode::Char('q'), KeyCode::Char('j'), KeyCode::Char('1')]
        );
    }

    #[test]
    fn decodes_arrow_keys() {
        assert_eq!(codes(b"\x1b[A"), vec![KeyCode::Up]);
        assert_eq!(codes(b"\x1b[B"), vec![KeyCode::Down]);
        assert_eq!(codes(b"\x1b[C"), vec![KeyCode::Right]);
        assert_eq!(codes(b"\x1b[D"), vec![KeyCode::Left]);
        assert_eq!(codes(b"\x1bOA"), vec![KeyCode::Up]);
    }

    #[test]
    fn decodes_control_keys() {
        assert_eq!(codes(b"\r"), vec![KeyCode::Enter]);
        assert_eq!(codes(b"\x1b"), vec![KeyCode::Esc]);
        let ctrl_c = decode_bytes(b"\x03");
        assert_eq!(ctrl_c[0].code, KeyCode::Char('c'));
        assert!(ctrl_c[0].modifiers.contains(KeyModifiers::CONTROL));
    }

    #[test]
    fn decodes_utf8_characters() {
        assert_eq!(codes("é".as_bytes()), vec![KeyCode::Char('é')]);
    }

    #[test]
    fn skips_unknown_csi_sequences() {
        // Mouse or other unknown reports must not leak as characters.
        assert_eq!(codes(b"\x1b[10;20R"), Vec::<KeyCode>::new());
        assert_eq!(codes(b"\x1b[2~q"), vec![KeyCode::Char('q')]);
    }

    #[test]
    fn decodes_mixed_input() {
        assert_eq!(
            codes(b"j\x1b[Bq"),
            vec![KeyCode::Char('j'), KeyCode::Down, KeyCode::Char('q')]
        );
    }
}
