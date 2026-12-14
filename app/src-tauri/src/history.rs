//! Input history, fighting-game style: every change of buttons or direction
//! with when it happened, so the UI can show how many frames each input
//! lasted.
//!
//! The input thread records into a fixed ring of atomics: no allocation, no
//! lock, a few nanoseconds per report (see the latency rules in the
//! roadmap). Only changes are recorded, so 64 entries cover the last few
//! seconds of play.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::Instant;

use dualbridge_core::state::{Buttons, Stick};
use dualbridge_core::ControllerState;
use serde::Serialize;

/// Entries kept.
pub const HISTORY_LEN: usize = 64;

/// Bits 0-22: buttons (they all fit: the highest is bit 22).
const BUTTONS_MASK: u64 = (1 << 23) - 1;
/// Bits 23-26: left stick direction, numpad notation (0 when unknown).
const DIR_SHIFT: u32 = 23;
/// Bits 27-63: milliseconds since the history started (years of range).
const TIME_SHIFT: u32 = 27;

/// D-pad directions are shown as the direction, not as buttons.
const DPAD: u32 =
    Buttons::DPAD_UP.0 | Buttons::DPAD_DOWN.0 | Buttons::DPAD_LEFT.0 | Buttons::DPAD_RIGHT.0;

/// A stick pushed this far from the center (of 128) points somewhere.
const STICK_PUSHED: i32 = 64;

/// Direction in numpad notation, as fighting games write it:
///
/// ```text
/// 7 8 9
/// 4 5 6
/// 1 2 3
/// ```
///
/// 5 is neutral.
pub fn numpad(right: bool, left: bool, up: bool, down: bool) -> u8 {
    let x = match (left, right) {
        (true, false) => 0,
        (false, true) => 2,
        _ => 1,
    };
    let y = match (up, down) {
        (true, false) => 2,
        (false, true) => 0,
        _ => 1,
    };
    1 + x + 3 * y
}

fn stick_direction(s: Stick) -> u8 {
    let dx = s.x as i32 - 128;
    let dy = s.y as i32 - 128;
    // Raw Y grows downwards.
    numpad(
        dx >= STICK_PUSHED,
        dx <= -STICK_PUSHED,
        dy <= -STICK_PUSHED,
        dy >= STICK_PUSHED,
    )
}

/// Buttons and left-stick direction, without the time.
pub fn pack_input(s: &ControllerState) -> u64 {
    (s.buttons.0 as u64 & BUTTONS_MASK) | (stick_direction(s.left_stick) as u64) << DIR_SHIFT
}

/// Inputs recorded by one controller's input thread (the only writer).
pub struct InputHistory {
    origin: Instant,
    /// Entries written so far; the next one goes to `written % HISTORY_LEN`.
    written: AtomicU32,
    entries: [AtomicU64; HISTORY_LEN],
}

impl Default for InputHistory {
    fn default() -> Self {
        InputHistory {
            origin: Instant::now(),
            written: AtomicU32::new(0),
            entries: std::array::from_fn(|_| AtomicU64::new(0)),
        }
    }
}

impl InputHistory {
    /// Milliseconds since the history started.
    pub fn now_ms(&self, now: Instant) -> u64 {
        now.saturating_duration_since(self.origin).as_millis() as u64
    }

    /// Records an input (from [`pack_input`]) that started at `now`. Called
    /// on the input thread: only atomic stores.
    pub fn push(&self, input: u64, now: Instant) {
        let n = self.written.load(Ordering::Relaxed);
        let entry = input | self.now_ms(now) << TIME_SHIFT;
        self.entries[n as usize % HISTORY_LEN].store(entry, Ordering::Relaxed);
        self.written.store(n.wrapping_add(1), Ordering::Release);
    }

    /// How many inputs were recorded (to tell when there is something new).
    pub fn written(&self) -> u32 {
        self.written.load(Ordering::Acquire)
    }

    /// The recorded inputs, oldest first.
    pub fn entries(&self) -> Vec<HistoryEntry> {
        let end = self.written();
        let count = end.min(HISTORY_LEN as u32);
        let raw: Vec<u64> = (end - count..end)
            .map(|i| self.entries[i as usize % HISTORY_LEN].load(Ordering::Relaxed))
            .collect();
        // The writer may have gone round the ring while we read: the oldest
        // entries could then be newer ones. Drop as many as it wrote.
        let overrun = self.written().wrapping_sub(end).min(count) as usize;
        raw[overrun..]
            .iter()
            .map(|&e| HistoryEntry::unpack(e))
            .collect()
    }
}

/// One input, as the UI shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HistoryEntry {
    /// When it started, in milliseconds since the history started.
    pub t: u64,
    /// Direction in numpad notation (5 neutral), from the left stick or, when
    /// the stick rests, the D-pad.
    pub dir: u8,
    /// Buttons held (D-pad excluded), by name.
    pub buttons: Vec<&'static str>,
}

impl HistoryEntry {
    fn unpack(e: u64) -> HistoryEntry {
        let bits = (e & BUTTONS_MASK) as u32;
        let mut dir = ((e >> DIR_SHIFT) & 0xF) as u8;
        if dir == 5 || dir == 0 {
            let b = Buttons(bits);
            dir = numpad(
                b.contains(Buttons::DPAD_RIGHT),
                b.contains(Buttons::DPAD_LEFT),
                b.contains(Buttons::DPAD_UP),
                b.contains(Buttons::DPAD_DOWN),
            );
        }
        let held = Buttons(bits & !DPAD);
        HistoryEntry {
            t: e >> TIME_SHIFT,
            dir,
            buttons: Buttons::ALL
                .iter()
                .filter(|(b, _)| held.contains(*b))
                .map(|(_, n)| *n)
                .collect(),
        }
    }
}

/// What the UI gets: the inputs and the time now, to know how long the last
/// one has lasted so far.
#[derive(Debug, Clone, Serialize)]
pub struct HistoryView {
    pub now: u64,
    pub entries: Vec<HistoryEntry>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn state(buttons: Buttons, x: u8, y: u8) -> ControllerState {
        ControllerState {
            buttons,
            left_stick: Stick { x, y },
            right_stick: Stick { x: 128, y: 128 },
            ..Default::default()
        }
    }

    #[test]
    fn numpad_directions() {
        assert_eq!(numpad(false, false, false, false), 5);
        assert_eq!(numpad(true, false, false, false), 6);
        assert_eq!(numpad(false, true, false, false), 4);
        assert_eq!(numpad(false, false, true, false), 8);
        assert_eq!(numpad(false, false, false, true), 2);
        assert_eq!(numpad(true, false, true, false), 9);
        assert_eq!(numpad(false, true, false, true), 1);
        // Both ways at once cancel out.
        assert_eq!(numpad(true, true, false, true), 2);
    }

    #[test]
    fn records_changes_with_their_time() {
        let h = InputHistory::default();
        let t0 = h.origin;
        assert!(h.entries().is_empty());
        // Down-forward + cross, then cross only (stick back), then nothing.
        h.push(
            pack_input(&state(Buttons::CROSS, 230, 230)),
            t0 + Duration::from_millis(100),
        );
        h.push(
            pack_input(&state(Buttons::CROSS, 140, 120)),
            t0 + Duration::from_millis(150),
        );
        h.push(
            pack_input(&state(Buttons::NONE, 128, 128)),
            t0 + Duration::from_millis(400),
        );
        let e = h.entries();
        assert_eq!(h.written(), 3);
        assert_eq!(
            e,
            [
                HistoryEntry {
                    t: 100,
                    dir: 3,
                    buttons: vec!["cross"]
                },
                HistoryEntry {
                    t: 150,
                    dir: 5,
                    buttons: vec!["cross"]
                },
                HistoryEntry {
                    t: 400,
                    dir: 5,
                    buttons: vec![]
                },
            ]
        );
    }

    #[test]
    fn dpad_shows_as_direction() {
        let h = InputHistory::default();
        h.push(
            pack_input(&state(
                Buttons(Buttons::DPAD_UP.0 | Buttons::DPAD_LEFT.0 | Buttons::L1.0),
                128,
                128,
            )),
            h.origin,
        );
        // The stick wins over the D-pad when both are used.
        h.push(pack_input(&state(Buttons::DPAD_UP, 255, 128)), h.origin);
        let e = h.entries();
        assert_eq!((e[0].dir, e[0].buttons.clone()), (7, vec!["l1"]));
        assert_eq!((e[1].dir, e[1].buttons.clone()), (6, vec![]));
    }

    #[test]
    fn keeps_the_last_entries() {
        let h = InputHistory::default();
        for i in 0..200u64 {
            let b = if i % 2 == 0 {
                Buttons::CROSS
            } else {
                Buttons::NONE
            };
            h.push(
                pack_input(&state(b, 128, 128)),
                h.origin + Duration::from_millis(i),
            );
        }
        let e = h.entries();
        assert_eq!(e.len(), HISTORY_LEN);
        assert_eq!(e.first().unwrap().t, 200 - HISTORY_LEN as u64);
        assert_eq!(e.last().unwrap().t, 199);
    }
}
