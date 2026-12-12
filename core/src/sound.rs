//! Short sounds: a few notes, one after the other.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Note {
    pub hz: u16,
    pub ms: u16,
}

pub struct Sound {
    /// Shown in settings.
    pub name: &'static str,
    notes: &'static [(u16, u16)], // Hz, ms
}

/// Add a sound here and it shows up in settings by itself. The first one is the default.
pub const SOUNDS: &[Sound] = &[
    Sound { name: "click", notes: &[(1500, 25)] },
    Sound { name: "beep", notes: &[(880, 100)] },
    Sound { name: "chime", notes: &[(523, 120), (659, 120), (784, 120), (1047, 240)] },
    Sound { name: "alarm", notes: &[(880, 120), (660, 120), (880, 120), (660, 120), (880, 120), (660, 120)] },
    Sound { name: "happy", notes: &[(659, 90), (880, 90), (1319, 200)] },
    Sound { name: "error", notes: &[(330, 160), (196, 320)] },
    Sound { name: "meow", notes: &[(500, 40), (600, 40), (750, 40), (900, 60), (800, 40), (650, 40), (520, 40), (420, 60)] },
];

/// Says when to play which note, so a sound plays in the background of the main loop.
#[derive(Default)]
pub struct Player {
    rest: &'static [(u16, u16)], // the notes still to play
    next_at: u32,
}

impl Player {
    /// Starts a sound, cutting off one that is still playing.
    pub fn play(&mut self, sound: u8, now_ms: u32) {
        self.rest = SOUNDS.get(sound as usize).map_or(&[], |sound| sound.notes);
        self.next_at = now_ms;
    }

    pub fn stop(&mut self) {
        self.rest = &[];
    }

    /// In how many ms `update` has the next note. None when there is nothing left to play.
    pub fn next_update(&self, now_ms: u32) -> Option<u32> {
        (!self.rest.is_empty()).then(|| (self.next_at.wrapping_sub(now_ms) as i32).max(0) as u32)
    }

    /// Returns a note when it is time to start it.
    pub fn update(&mut self, now_ms: u32) -> Option<Note> {
        let (&(hz, ms), rest) = self.rest.split_first()?;
        if (now_ms.wrapping_sub(self.next_at) as i32) < 0 {
            return None;
        }
        self.rest = rest;
        self.next_at = now_ms.wrapping_add(ms.into());
        Some(Note { hz, ms })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plays_the_notes_in_turn() {
        let mut player = Player::default();
        assert_eq!(player.update(0), None);
        let start = u32::MAX - 50; // the millisecond counter wraps round while it plays
        player.play(5, start);
        assert_eq!(player.update(start), Some(Note { hz: 330, ms: 160 }));
        assert_eq!(player.update(start.wrapping_add(100)), None);
        assert_eq!(player.next_update(start.wrapping_add(100)), Some(60));
        assert_eq!(player.update(start.wrapping_add(160)), Some(Note { hz: 196, ms: 320 }));
        assert_eq!(player.next_update(start.wrapping_add(9000)), None);
        assert_eq!(player.update(start.wrapping_add(9000)), None);
    }
}
