use cardputer_core::keyboard::{
    KEY_BACKSPACE, KEY_ENTER, KEY_FN, KEY_LEFT_ALT, KEY_LEFT_CTRL, KEY_LEFT_SHIFT, KEY_OPT, KEY_TAB, KEY_VALUE_MAP, Point2D,
};

/// Something the user did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Key(Key),
    /// BtnGO, on the side of the device.
    Button,
}

/// A key that was just pressed, with shift, caps lock and fn already worked out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Enter,
    Backspace,
    /// fn + backspace
    Delete,
    Tab,
    Opt,
    /// fn + `
    Esc,
    /// fn + ;
    Up,
    /// fn + .
    Down,
    /// fn + ,
    Left,
    /// fn + /
    Right,
    /// fn + shift switched caps lock on or off.
    CapsLock,
}

impl Key {
    /// For screens without typing, where the arrow and ESC keys work without holding fn.
    pub fn nav(self) -> Key {
        match self {
            Key::Char(';') => Key::Up,
            Key::Char('.') => Key::Down,
            Key::Char(',') => Key::Left,
            Key::Char('/') => Key::Right,
            Key::Char('`') => Key::Esc,
            Key::Delete => Key::Backspace,
            key => key,
        }
    }

    /// The keys that go back: Backspace and ESC.
    pub fn is_back(self) -> bool {
        matches!(self.nav(), Key::Backspace | Key::Esc)
    }
}

/// Turns the list of keys that are down into key presses. A key that is still held is not repeated, so typing fast
/// (the next key down before the last one is up) works.
#[derive(Default)]
pub struct KeyTracker {
    held: Vec<Point2D>,
    caps: bool,
}

impl KeyTracker {
    pub fn caps(&self) -> bool {
        self.caps
    }

    /// Call on every loop with the keys that are down. Returns the new presses.
    pub fn update(&mut self, down: &[Point2D]) -> Vec<Key> {
        let mut pressed = Vec::new();
        if down == self.held {
            return pressed;
        }

        let is_down = |key: u8| down.iter().any(|&at| key_value(at).0 == key);
        let fn_down = is_down(KEY_FN);
        let shift = is_down(KEY_LEFT_SHIFT);
        let upper = shift || is_down(KEY_LEFT_CTRL);

        for &at in down.iter().filter(|at| !self.held.contains(at)) {
            let (first, second) = key_value(at);
            let key = match first {
                KEY_FN | KEY_LEFT_SHIFT => {
                    // Just these two together switch caps lock
                    if fn_down && shift && down.len() == 2 {
                        self.caps = !self.caps;
                        pressed.push(Key::CapsLock);
                        break; // both may be new at once: switch only once
                    }
                    continue;
                }
                KEY_LEFT_CTRL | KEY_LEFT_ALT => continue,
                KEY_OPT => Key::Opt,
                KEY_TAB => Key::Tab,
                KEY_ENTER => Key::Enter,
                KEY_BACKSPACE if fn_down => Key::Delete,
                KEY_BACKSPACE => Key::Backspace,
                _ if fn_down => match first {
                    b';' => Key::Up,
                    b'.' => Key::Down,
                    b',' => Key::Left,
                    b'/' => Key::Right,
                    b'`' => Key::Esc,
                    _ => continue,
                },
                // Caps lock is for letters only, and shift turns it round
                letter if letter.is_ascii_lowercase() && self.caps => Key::Char(if upper { first } else { second } as char),
                _ => Key::Char(if upper { second } else { first } as char),
            };
            pressed.push(key);
        }

        self.held.clear();
        self.held.extend_from_slice(down);
        pressed
    }
}

/// The key's plain and shifted value.
fn key_value(at: Point2D) -> (u8, u8) {
    let value = KEY_VALUE_MAP[at.y as usize][at.x as usize];
    (value.value_first, value.value_second)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where the key with this plain value is.
    fn at(key: u8) -> Point2D {
        for (y, row) in KEY_VALUE_MAP.iter().enumerate() {
            for (x, value) in row.iter().enumerate() {
                if value.value_first == key {
                    return Point2D { x: x as _, y: y as _ };
                }
            }
        }
        panic!("no such key: {key}");
    }

    #[test]
    fn a_held_key_is_reported_once() {
        let mut keys = KeyTracker::default();
        assert_eq!(keys.update(&[at(b'a')]), [Key::Char('a')]);
        assert_eq!(keys.update(&[at(b'a')]), []);
        assert_eq!(keys.update(&[at(b'a'), at(b'b')]), [Key::Char('b')]);
        assert_eq!(keys.update(&[]), []);
        assert_eq!(keys.update(&[at(b'a')]), [Key::Char('a')]);
    }

    #[test]
    fn swapping_one_key_for_another_is_seen() {
        let mut keys = KeyTracker::default();
        keys.update(&[at(b'a')]);
        assert_eq!(keys.update(&[at(b'b')]), [Key::Char('b')]);
    }

    #[test]
    fn shift_and_fn_layers() {
        let mut keys = KeyTracker::default();
        assert_eq!(keys.update(&[at(KEY_LEFT_SHIFT), at(b'1')]), [Key::Char('!')]);
        keys.update(&[]);
        assert_eq!(keys.update(&[at(KEY_FN), at(b';')]), [Key::Up]);
        keys.update(&[]);
        assert_eq!(keys.update(&[at(KEY_FN), at(b'`')]), [Key::Esc]);
        keys.update(&[]);
        assert_eq!(keys.update(&[at(KEY_FN), at(KEY_BACKSPACE)]), [Key::Delete]);
        keys.update(&[]);
        assert_eq!(keys.update(&[at(KEY_FN), at(b'a')]), [], "nothing else types with fn");
    }

    #[test]
    fn caps_lock_is_for_letters_and_shift_turns_it_round() {
        let mut keys = KeyTracker::default();
        assert_eq!(keys.update(&[at(KEY_FN), at(KEY_LEFT_SHIFT)]), [Key::CapsLock]);
        assert!(keys.caps());
        keys.update(&[]);
        assert_eq!(keys.update(&[at(b'a')]), [Key::Char('A')]);
        assert_eq!(keys.update(&[at(b'1')]), [Key::Char('1')]);
        keys.update(&[]);
        assert_eq!(keys.update(&[at(KEY_LEFT_SHIFT), at(b'a')]), [Key::Char('a')]);
        keys.update(&[at(KEY_FN)]);
        assert_eq!(keys.update(&[at(KEY_FN), at(KEY_LEFT_SHIFT)]), [Key::CapsLock]);
        assert!(!keys.caps());
    }
}
