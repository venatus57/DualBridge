//! Press counter: counts how many times one button of a controller is
//! pressed, and how fast (presses in the last second, and the best second so
//! far).
//!
//! The input thread is the only writer of the counts and only uses atomics
//! (see the latency rules in the roadmap). The engine asks for changes (which
//! button to count, start over) through `target` and `epoch`; the input
//! thread applies them on its next report.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::Instant;

use dualbridge_core::state::Buttons;
use serde::Serialize;

/// Presses remembered to measure the speed: more than anyone can do in a
/// second.
const RECENT: usize = 32;
/// The speed is the number of presses in this window.
const WINDOW_MS: u64 = 1000;
/// `target`: count the next button the player presses.
const CAPTURE: u32 = u32::MAX;

/// One controller's counter. It outlives the controller's connection, so a
/// count survives a reconnection.
pub struct PressCounter {
    origin: Instant,
    /// The [`Buttons`] bit counted, 0 for none, or [`CAPTURE`].
    target: AtomicU32,
    /// Bumped by the engine to start over.
    epoch: AtomicU32,
    /// The last epoch the input thread applied.
    applied: AtomicU32,
    count: AtomicU32,
    best: AtomicU32,
    /// When the last presses happened, in milliseconds since `origin`; press
    /// `n` is at `n % RECENT`.
    recent: [AtomicU64; RECENT],
}

impl Default for PressCounter {
    fn default() -> Self {
        PressCounter {
            origin: Instant::now(),
            target: AtomicU32::new(0),
            epoch: AtomicU32::new(0),
            applied: AtomicU32::new(0),
            count: AtomicU32::new(0),
            best: AtomicU32::new(0),
            recent: std::array::from_fn(|_| AtomicU64::new(0)),
        }
    }
}

/// The input thread's side of a counter.
pub struct CounterInput {
    /// The epoch the counts belong to.
    epoch: u32,
    /// Buttons held at the previous report.
    held: u32,
}

/// What the UI shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CounterView {
    /// The button counted, by name ([`Buttons::ALL`]); `None` while waiting
    /// for the player to press the one to count.
    pub button: Option<&'static str>,
    pub count: u32,
    /// Presses in the last second.
    pub speed: u32,
    /// Best presses per second so far.
    pub best: u32,
}

impl PressCounter {
    fn ms(&self, now: Instant) -> u64 {
        now.saturating_duration_since(self.origin).as_millis() as u64
    }

    /// Counts `button` (`None` stops counting), from zero.
    pub fn set_target(&self, button: Option<Buttons>) {
        self.target
            .store(button.map_or(0, |b| b.0), Ordering::Release);
        self.reset();
    }

    /// Counts the next button the player presses, from zero.
    pub fn capture(&self) {
        self.target.store(CAPTURE, Ordering::Release);
        self.reset();
    }

    /// Starts over from zero.
    pub fn reset(&self) {
        self.epoch.fetch_add(1, Ordering::AcqRel);
    }

    /// The input thread's state for a newly connected controller.
    pub fn input(&self) -> CounterInput {
        CounterInput {
            epoch: self.applied.load(Ordering::Acquire),
            held: 0,
        }
    }

    /// Records one report. Called on the input thread: atomics only.
    pub fn record(&self, input: &mut CounterInput, buttons: Buttons, now: Instant) {
        let pressed = buttons.0 & !input.held;
        input.held = buttons.0;
        let epoch = self.epoch.load(Ordering::Acquire);
        if epoch != input.epoch {
            input.epoch = epoch;
            self.count.store(0, Ordering::Relaxed);
            self.best.store(0, Ordering::Relaxed);
            self.applied.store(epoch, Ordering::Release);
        }
        if pressed == 0 {
            return;
        }
        let target = self.target.load(Ordering::Acquire);
        if target == CAPTURE {
            // The press that picks the button is not counted.
            let first = pressed & pressed.wrapping_neg();
            let _ =
                self.target
                    .compare_exchange(CAPTURE, first, Ordering::AcqRel, Ordering::Acquire);
            return;
        }
        if target == 0 || pressed & target == 0 {
            return;
        }
        let n = self.count.load(Ordering::Relaxed);
        let t = self.ms(now);
        self.recent[n as usize % RECENT].store(t, Ordering::Relaxed);
        let count = n.wrapping_add(1);
        self.count.store(count, Ordering::Release);
        self.best.fetch_max(self.speed(count, t), Ordering::Relaxed);
    }

    /// Presses among the first `count` in the second up to `t`.
    fn speed(&self, count: u32, t: u64) -> u32 {
        let first = count.saturating_sub(RECENT as u32);
        (first..count)
            .filter(|&i| self.recent[i as usize % RECENT].load(Ordering::Relaxed) + WINDOW_MS > t)
            .count() as u32
    }

    /// What the UI shows, or `None` when nothing is counted.
    pub fn view(&self, now: Instant) -> Option<CounterView> {
        let target = self.target.load(Ordering::Acquire);
        if target == 0 {
            return None;
        }
        let button = Buttons::ALL
            .iter()
            .find(|(b, _)| b.0 == target)
            .map(|(_, name)| *name);
        // Until the input thread starts over, the old counts are stale.
        let fresh = self.applied.load(Ordering::Acquire) == self.epoch.load(Ordering::Acquire);
        if !fresh {
            return Some(CounterView {
                button,
                count: 0,
                speed: 0,
                best: 0,
            });
        }
        let count = self.count.load(Ordering::Acquire);
        Some(CounterView {
            button,
            count,
            speed: self.speed(count, self.ms(now)),
            best: self.best.load(Ordering::Relaxed),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// Taps `button` `n` times, `gap` apart, starting at `t`.
    fn tap(
        c: &PressCounter,
        input: &mut CounterInput,
        button: Buttons,
        n: u32,
        t: &mut Instant,
        gap: Duration,
    ) {
        for _ in 0..n {
            c.record(input, button, *t);
            *t += gap / 2;
            c.record(input, Buttons::NONE, *t);
            *t += gap / 2;
        }
    }

    #[test]
    fn counts_one_button() {
        let c = PressCounter::default();
        let mut input = c.input();
        let mut t = c.origin;
        assert_eq!(c.view(t), None);
        c.set_target(Some(Buttons::CROSS));
        tap(
            &c,
            &mut input,
            Buttons::CROSS,
            3,
            &mut t,
            Duration::from_millis(200),
        );
        // Holding counts once; other buttons don't count.
        c.record(&mut input, Buttons::CROSS | Buttons::CIRCLE, t);
        c.record(&mut input, Buttons::CROSS | Buttons::CIRCLE, t);
        tap(
            &c,
            &mut input,
            Buttons::CIRCLE,
            5,
            &mut t,
            Duration::from_millis(50),
        );
        let v = c.view(t).unwrap();
        assert_eq!((v.button, v.count), (Some("cross"), 4));
    }

    #[test]
    fn measures_presses_per_second() {
        let c = PressCounter::default();
        let mut input = c.input();
        let mut t = c.origin;
        c.set_target(Some(Buttons::SQUARE));
        // Slowly, then 10 presses in half a second.
        tap(
            &c,
            &mut input,
            Buttons::SQUARE,
            3,
            &mut t,
            Duration::from_millis(600),
        );
        tap(
            &c,
            &mut input,
            Buttons::SQUARE,
            10,
            &mut t,
            Duration::from_millis(50),
        );
        let v = c.view(t).unwrap();
        assert_eq!(v.count, 13);
        assert_eq!(v.best, 10);
        assert_eq!(v.speed, 10);
        // Two seconds later the speed is back to zero; the best stays.
        let v = c.view(t + Duration::from_secs(2)).unwrap();
        assert_eq!((v.speed, v.best), (0, 10));
        // More presses than the ring holds in a second still count.
        tap(
            &c,
            &mut input,
            Buttons::SQUARE,
            40,
            &mut t,
            Duration::from_millis(10),
        );
        let v = c.view(t).unwrap();
        assert_eq!(v.count, 53);
        assert_eq!(v.best, RECENT as u32);
    }

    #[test]
    fn picks_the_next_button_pressed() {
        let c = PressCounter::default();
        let mut input = c.input();
        let mut t = c.origin;
        // L1 is held before: only a new press picks a button.
        c.record(&mut input, Buttons::L1, t);
        c.capture();
        assert_eq!(c.view(t).unwrap().button, None);
        c.record(&mut input, Buttons::L1, t);
        assert_eq!(c.view(t).unwrap().button, None);
        // The press that picks it doesn't count.
        c.record(&mut input, Buttons::L1 | Buttons::TRIANGLE, t);
        let v = c.view(t).unwrap();
        assert_eq!((v.button, v.count), (Some("triangle"), 0));
        c.record(&mut input, Buttons::L1, t);
        tap(
            &c,
            &mut input,
            Buttons::TRIANGLE,
            2,
            &mut t,
            Duration::from_millis(100),
        );
        assert_eq!(c.view(t).unwrap().count, 2);
    }

    #[test]
    fn starts_over_and_survives_reconnections() {
        let c = PressCounter::default();
        let mut input = c.input();
        let mut t = c.origin;
        c.set_target(Some(Buttons::R2));
        tap(
            &c,
            &mut input,
            Buttons::R2,
            4,
            &mut t,
            Duration::from_millis(100),
        );
        c.reset();
        // Shown as zero right away, before the input thread catches up.
        assert_eq!(c.view(t).unwrap().count, 0);
        tap(
            &c,
            &mut input,
            Buttons::R2,
            2,
            &mut t,
            Duration::from_millis(100),
        );
        assert_eq!(c.view(t).unwrap().count, 2);
        // The controller reconnects: a new input side keeps the count.
        let mut again = c.input();
        tap(
            &c,
            &mut again,
            Buttons::R2,
            1,
            &mut t,
            Duration::from_millis(100),
        );
        assert_eq!(c.view(t).unwrap().count, 3);
        c.set_target(None);
        assert_eq!(c.view(t), None);
    }
}
