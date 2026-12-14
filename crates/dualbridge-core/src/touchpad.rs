//! The touchpad as a mouse.
//!
//! [`TouchMouse`] turns the touchpad contacts and clicks of each report into
//! pointer movement, scrolling and mouse buttons, like a laptop touchpad:
//!
//! - one finger moves the pointer;
//! - two fingers scroll, and the page follows the fingers (like on a phone);
//! - clicking the touchpad is a left click, or a right click with two fingers
//!   on it. Holding the click while moving drags.
//!
//! It only does arithmetic on its own fields, so it can run on the input
//! thread. The caller sends the [`MouseReport`] to the system.

use std::time::{Duration, Instant};

use crate::state::{Buttons, ControllerState};

/// Left mouse button, in [`MouseReport::pressed`] and [`MouseReport::released`].
pub const LEFT: u8 = 1;
/// Right mouse button.
pub const RIGHT: u8 = 2;

/// Pointer movement, in mouse counts, per unit of finger travel at speed 1.
/// The touchpad is 1920 units wide: with Windows' default pointer settings a
/// slow swipe across it moves the pointer most of the way across a 1080p
/// screen.
pub const POINTER_GAIN: f32 = 0.6;
/// Wheel movement (120 is one notch) per unit of two-finger travel at speed 1.
pub const SCROLL_GAIN: f32 = 0.5;
/// After the click goes down or up, the pointer stays still this long:
/// pressing the touchpad shifts the finger a little.
pub const CLICK_STILL: Duration = Duration::from_millis(60);
/// Slowest and fastest pointer speed.
pub const MIN_SPEED: f32 = 0.2;
pub const MAX_SPEED: f32 = 4.0;

/// What to do with the system mouse after one report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MouseReport {
    /// Pointer movement in mouse counts, right and down positive.
    pub dx: i32,
    pub dy: i32,
    /// Vertical wheel movement, 120 per notch, positive scrolls up.
    pub wheel: i32,
    /// Buttons that went down ([`LEFT`], [`RIGHT`]).
    pub pressed: u8,
    /// Buttons that went up.
    pub released: u8,
}

impl MouseReport {
    pub fn is_empty(&self) -> bool {
        *self == MouseReport::default()
    }
}

/// Touchpad-to-mouse state of one controller.
#[derive(Debug, Clone, Copy, Default)]
pub struct TouchMouse {
    /// The finger moving the pointer: its tracking ID and last position.
    pointer: Option<(u8, u16, u16)>,
    /// Two fingers scrolling: their tracking IDs and last mean height.
    scroll: Option<(u8, u8, f32)>,
    /// Movement not sent yet because it is under one count (x, y, wheel).
    rest: [f32; 3],
    /// Mouse buttons held down by the touchpad click.
    held: u8,
    /// The touchpad was clicked in the previous report.
    click: bool,
    /// The pointer stays still until then (just after a click).
    still_until: Option<Instant>,
}

impl TouchMouse {
    /// Turns one report into mouse input. `speed` scales the movement (1 is
    /// normal, clamped to [`MIN_SPEED`]..=[`MAX_SPEED`]).
    pub fn update(&mut self, s: &ControllerState, speed: f32, now: Instant) -> MouseReport {
        let mut out = MouseReport::default();
        let [a, b] = s.touch;
        let click = s.buttons.contains(Buttons::TOUCHPAD);
        if click != self.click {
            if click {
                let button = if a.active && b.active { RIGHT } else { LEFT };
                self.held |= button;
                out.pressed = button;
            } else {
                out.released = self.held;
                self.held = 0;
            }
            self.click = click;
            self.still_until = Some(now + CLICK_STILL);
        }
        // Positions are still followed while the pointer stays still, so it
        // doesn't jump afterwards.
        let moving = self.still_until.is_none_or(|t| now >= t);
        let speed = speed.clamp(MIN_SPEED, MAX_SPEED);
        match (a.active, b.active) {
            (false, false) => {
                self.pointer = None;
                self.scroll = None;
            }
            (true, true) => {
                self.pointer = None;
                let y = (a.y as f32 + b.y as f32) / 2.0;
                if let Some((ia, ib, last)) = self.scroll {
                    if (ia, ib) == (a.id, b.id) && moving {
                        out.wheel = self.take(2, (y - last) * SCROLL_GAIN * speed);
                    }
                }
                self.scroll = Some((a.id, b.id, y));
            }
            _ => {
                self.scroll = None;
                let t = if a.active { a } else { b };
                if let Some((id, x, y)) = self.pointer {
                    // A new finger (another tracking ID) starts from where
                    // it lands: no jump.
                    if id == t.id && moving {
                        let k = POINTER_GAIN * speed;
                        out.dx = self.take(0, (t.x as f32 - x as f32) * k);
                        out.dy = self.take(1, (t.y as f32 - y as f32) * k);
                    }
                }
                self.pointer = Some((t.id, t.x, t.y));
            }
        }
        out
    }

    /// Adds `v` to what is left over on an axis and returns the whole counts,
    /// keeping the difference for later: slow movements still add up.
    #[inline]
    fn take(&mut self, axis: usize, v: f32) -> i32 {
        let total = self.rest[axis] + v;
        let whole = total.round();
        self.rest[axis] = total - whole;
        whole as i32
    }

    /// Mouse buttons held down by the touchpad click.
    pub fn held(&self) -> u8 {
        self.held
    }

    /// Lets go of everything, for when the touchpad stops being a mouse.
    /// Returns the buttons to release.
    pub fn release(&mut self) -> MouseReport {
        let out = MouseReport {
            released: self.held,
            ..MouseReport::default()
        };
        *self = TouchMouse::default();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Touch;

    fn finger(id: u8, x: u16, y: u16) -> Touch {
        Touch {
            active: true,
            id,
            x,
            y,
        }
    }

    fn report(touch: [Touch; 2], click: bool) -> ControllerState {
        let mut s = ControllerState {
            touch,
            ..ControllerState::default()
        };
        s.buttons.set(Buttons::TOUCHPAD, click);
        s
    }

    const NONE: Touch = Touch {
        active: false,
        id: 0,
        x: 0,
        y: 0,
    };

    #[test]
    fn one_finger_moves_the_pointer() {
        let mut m = TouchMouse::default();
        let t0 = Instant::now();
        // Touching down doesn't move anything.
        let r = m.update(&report([finger(1, 100, 100), NONE], false), 1.0, t0);
        assert!(r.is_empty());
        let r = m.update(&report([finger(1, 110, 95), NONE], false), 1.0, t0);
        assert_eq!((r.dx, r.dy), (6, -3));
        // Twice the speed, twice the movement.
        let r = m.update(&report([finger(1, 120, 95), NONE], false), 2.0, t0);
        assert_eq!((r.dx, r.dy), (12, 0));
        // Lifted, then a new finger lands far away: no jump.
        assert!(m.update(&report([NONE, NONE], false), 1.0, t0).is_empty());
        let r = m.update(&report([finger(2, 1800, 900), NONE], false), 1.0, t0);
        assert!(r.is_empty());
        // The finger may sit in the second slot.
        m.update(&report([NONE, finger(3, 500, 500)], false), 1.0, t0);
        let r = m.update(&report([NONE, finger(3, 490, 500)], false), 1.0, t0);
        assert_eq!((r.dx, r.dy), (-6, 0));
    }

    #[test]
    fn slow_movements_add_up() {
        let mut m = TouchMouse::default();
        let t0 = Instant::now();
        m.update(&report([finger(1, 100, 100), NONE], false), 1.0, t0);
        // 1 unit per report is 0.6 count: nothing is lost over time.
        let total: i32 = (1..=10)
            .map(|i| {
                m.update(&report([finger(1, 100 + i, 100), NONE], false), 1.0, t0)
                    .dx
            })
            .sum();
        assert_eq!(total, 6);
    }

    #[test]
    fn clicks_and_right_clicks() {
        let mut m = TouchMouse::default();
        let t0 = Instant::now();
        let one = [finger(1, 100, 100), NONE];
        let two = [finger(1, 100, 100), finger(2, 900, 100)];
        let r = m.update(&report(one, true), 1.0, t0);
        assert_eq!((r.pressed, r.released), (LEFT, 0));
        assert_eq!(m.held(), LEFT);
        // Held: nothing new.
        assert!(m.update(&report(one, true), 1.0, t0).is_empty());
        let r = m.update(&report(one, false), 1.0, t0);
        assert_eq!((r.pressed, r.released), (0, LEFT));
        // Two fingers on the pad: right click.
        let r = m.update(&report(two, true), 1.0, t0);
        assert_eq!(r.pressed, RIGHT);
        // Lifting a finger before letting go releases the right button.
        let r = m.update(&report(one, false), 1.0, t0);
        assert_eq!(r.released, RIGHT);
        // A click without any finger reported is a left click.
        assert_eq!(m.update(&report([NONE, NONE], true), 1.0, t0).pressed, LEFT);
    }

    #[test]
    fn pointer_stays_still_just_after_a_click() {
        let mut m = TouchMouse::default();
        let t0 = Instant::now();
        m.update(&report([finger(1, 100, 100), NONE], false), 1.0, t0);
        m.update(&report([finger(1, 100, 100), NONE], true), 1.0, t0);
        // Pressing shifted the finger: ignored.
        let soon = t0 + CLICK_STILL / 2;
        let r = m.update(&report([finger(1, 104, 110), NONE], true), 1.0, soon);
        assert_eq!((r.dx, r.dy), (0, 0));
        // Then dragging moves from where the finger is now, without a jump.
        let later = t0 + CLICK_STILL;
        let r = m.update(&report([finger(1, 114, 110), NONE], true), 1.0, later);
        assert_eq!((r.dx, r.dy), (6, 0));
        assert_eq!(m.held(), LEFT);
    }

    #[test]
    fn two_fingers_scroll() {
        let mut m = TouchMouse::default();
        let t0 = Instant::now();
        let at = |y: u16| [finger(1, 600, y), finger(2, 1200, y + 20)];
        assert!(m.update(&report(at(500), false), 1.0, t0).is_empty());
        // Fingers going down: the page follows them, which is scrolling up.
        let r = m.update(&report(at(540), false), 1.0, t0);
        assert_eq!((r.wheel, r.dx, r.dy), (20, 0, 0));
        let r = m.update(&report(at(500), false), 1.0, t0);
        assert_eq!(r.wheel, -20);
        // Back to one finger: the pointer starts from there, no jump.
        let r = m.update(&report([finger(1, 600, 300), NONE], false), 1.0, t0);
        assert!(r.is_empty());
    }

    #[test]
    fn release_lets_go_and_starts_over() {
        let mut m = TouchMouse::default();
        let t0 = Instant::now();
        m.update(&report([finger(1, 100, 100), NONE], true), 1.0, t0);
        assert_eq!(m.release().released, LEFT);
        assert_eq!(m.held(), 0);
        assert!(m.release().is_empty());
    }

    #[test]
    fn speed_is_clamped() {
        let mut m = TouchMouse::default();
        let t0 = Instant::now();
        m.update(&report([finger(1, 0, 0), NONE], false), 100.0, t0);
        let r = m.update(&report([finger(1, 100, 0), NONE], false), 100.0, t0);
        assert_eq!(r.dx, (100.0 * POINTER_GAIN * MAX_SPEED).round() as i32);
    }
}
