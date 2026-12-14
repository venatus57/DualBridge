//! Learns how the player plays each game, so the `auto` vibration style
//! answers each input the way it is used in that game.
//!
//! [`UsageRecorder`] watches a controller on the input thread and counts,
//! for each input, how it is pressed: tapped, mashed, held for a moment (a
//! charge), kept down (aiming, sprinting, accelerating), fired while aiming,
//! or for a trigger, pressed part-way (an accelerator). [`AutoEffects`]
//! starts from the effects of the game's genre ([`HapticStyle::preset`])
//! and changes the kind of each one to fit how its input is used: the genre
//! decides which inputs vibrate, the player's way of playing decides how.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::haptics::{input_index, input_name, HapticEffect, HapticStyle, BUTTON_MASK, INPUTS};
use crate::state::{Buttons, ControllerState};

/// A third quick press in a row (each closer than this to the one before)
/// is mashing.
const MASH_GAP: Duration = Duration::from_millis(300);
/// Held this long, a press is a charge...
const HOLD_MIN: Duration = Duration::from_millis(280);
/// ...and this long, the input is kept down (aiming, sprinting...).
const HOLD_LONG: Duration = Duration::from_millis(1500);
/// A trigger counts as pressed past this...
const TRIGGER_DOWN: u8 = 20;
/// ...and as pressed part-way within this (15 to 85 %).
const PARTIAL: RangeInclusive<u8> = 38..=217;
/// Longest time counted between two reports (the controller may pause).
const MAX_STEP: Duration = Duration::from_millis(50);

/// Presses of an input before its use is judged.
const MIN_PRESSES: u32 = 8;
/// Share of the presses that makes a way of pressing the usual one.
const KEPT_SHARE: f32 = 0.4;
const HELD_SHARE: f32 = 0.35;
const MASHED_SHARE: f32 = 0.3;
const AIMED_SHARE: f32 = 0.4;
/// A trigger used as an accelerator: pressed for this long in all...
const MODULATED_MIN_MS: u32 = 8000;
/// ...and part-way for this share of that time.
const MODULATED_SHARE: f32 = 0.3;
/// Past this many presses in all, the counts are halved: recent play
/// counts more, and the numbers stay small.
const DECAY_AT: u32 = 4000;
/// Play it takes to know the player's way: presses, or time on the
/// triggers (a racing game has few presses).
const LEARNED_PRESSES: f32 = 150.0;
const LEARNED_TRIGGER_MS: f32 = 120_000.0;

const R1: usize = Buttons::R1.0.trailing_zeros() as usize;
const L2: usize = Buttons::L2.0.trailing_zeros() as usize;
const R2: usize = Buttons::R2.0.trailing_zeros() as usize;
/// The inputs whose effect adapts to the player: the face buttons, the
/// shoulders, the triggers and the stick clicks. The d-pad (often menus)
/// and the stick flick keep their genre's effect.
const LEARNED: [Buttons; 10] = [
    Buttons::CROSS,
    Buttons::CIRCLE,
    Buttons::SQUARE,
    Buttons::TRIANGLE,
    Buttons::L1,
    Buttons::R1,
    Buttons::L2,
    Buttons::R2,
    Buttons::L3,
    Buttons::R3,
];

/// How the player used one input in a game.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct InputUsage {
    /// Times it was pressed.
    pub presses: u32,
    /// Presses that were the third (or more) of a quick run: mashing.
    pub mashed: u32,
    /// Presses held for a moment ([`HOLD_MIN`] to [`HOLD_LONG`]): a charge.
    pub held: u32,
    /// Presses kept down longer than that (aiming, sprinting...).
    pub kept: u32,
    /// Presses (of R1 or R2) while L1 or L2 was held: firing while aiming.
    pub aimed: u32,
    /// Triggers: time pressed, and time pressed part-way, in milliseconds.
    pub down_ms: u32,
    pub partial_ms: u32,
}

impl InputUsage {
    fn add(&mut self, o: &InputUsage) {
        self.presses = self.presses.saturating_add(o.presses);
        self.mashed = self.mashed.saturating_add(o.mashed);
        self.held = self.held.saturating_add(o.held);
        self.kept = self.kept.saturating_add(o.kept);
        self.aimed = self.aimed.saturating_add(o.aimed);
        self.down_ms = self.down_ms.saturating_add(o.down_ms);
        self.partial_ms = self.partial_ms.saturating_add(o.partial_ms);
    }

    fn halve(&mut self) {
        for v in [
            &mut self.presses,
            &mut self.mashed,
            &mut self.held,
            &mut self.kept,
            &mut self.aimed,
            &mut self.down_ms,
            &mut self.partial_ms,
        ] {
            *v /= 2;
        }
    }

    fn is_empty(&self) -> bool {
        *self == InputUsage::default()
    }
}

/// How the player used every input in a game. Saved by input name, so it
/// survives changes to the inputs' order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    from = "BTreeMap<String, InputUsage>",
    into = "BTreeMap<String, InputUsage>"
)]
pub struct UsageStats {
    inputs: [InputUsage; INPUTS],
}

impl Default for UsageStats {
    fn default() -> Self {
        UsageStats {
            inputs: [InputUsage::default(); INPUTS],
        }
    }
}

impl From<BTreeMap<String, InputUsage>> for UsageStats {
    fn from(map: BTreeMap<String, InputUsage>) -> Self {
        let mut stats = UsageStats::default();
        for (name, usage) in map {
            if let Some(i) = input_index(&name) {
                stats.inputs[i] = usage;
            }
        }
        stats
    }
}

impl From<UsageStats> for BTreeMap<String, InputUsage> {
    fn from(stats: UsageStats) -> Self {
        (0..INPUTS)
            .filter(|&i| !stats.inputs[i].is_empty())
            .filter_map(|i| Some((input_name(i)?.to_string(), stats.inputs[i])))
            .collect()
    }
}

impl UsageStats {
    /// Adds more play. Past [`DECAY_AT`] presses in all, everything is
    /// halved: what the player does now counts more than long ago.
    pub fn add(&mut self, more: &UsageStats) {
        for (a, b) in self.inputs.iter_mut().zip(&more.inputs) {
            a.add(b);
        }
        if self.presses() > DECAY_AT {
            for u in &mut self.inputs {
                u.halve();
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.inputs.iter().all(InputUsage::is_empty)
    }

    /// How an input (a button name) was used.
    pub fn input(&self, name: &str) -> InputUsage {
        input_index(name).map_or_else(InputUsage::default, |i| self.inputs[i])
    }

    /// Presses of every input together.
    pub fn presses(&self) -> u32 {
        self.inputs
            .iter()
            .fold(0u32, |n, u| n.saturating_add(u.presses))
    }

    /// How well the player's way of playing is known, 0 to 1.
    pub fn progress(&self) -> f32 {
        let triggers = self.inputs[L2].down_ms as f32 + self.inputs[R2].down_ms as f32;
        (self.presses() as f32 / LEARNED_PRESSES + triggers / LEARNED_TRIGGER_MS).min(1.0)
    }
}

/// Counts how one controller's inputs are used. Feed it every input report:
/// it only does arithmetic on its own fixed-size state, so it can run on
/// the input thread.
#[derive(Debug, Clone, Default)]
pub struct UsageRecorder {
    /// Buttons at the previous report.
    prev: u32,
    last: Option<Instant>,
    /// When each input went down, and was last pressed.
    down_at: [Option<Instant>; INPUTS],
    last_press: [Option<Instant>; INPUTS],
    /// Quick presses in a row, per input.
    run: [u8; INPUTS],
    /// Trigger time (L2, R2) not counted yet in whole milliseconds.
    down: [Duration; 2],
    partial: [Duration; 2],
    stats: UsageStats,
}

impl UsageRecorder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update(&mut self, state: &ControllerState, now: Instant) {
        let dt = self.last.map_or(Duration::ZERO, |t| {
            now.saturating_duration_since(t).min(MAX_STEP)
        });
        self.last = Some(now);
        let buttons = state.buttons.0 & BUTTON_MASK;
        let mut changed = buttons ^ self.prev;
        self.prev = buttons;
        let aiming = buttons & (Buttons::L1.0 | Buttons::L2.0) != 0;
        while changed != 0 {
            let i = changed.trailing_zeros() as usize;
            changed &= changed - 1;
            let u = &mut self.stats.inputs[i];
            if buttons & (1 << i) != 0 {
                u.presses = u.presses.saturating_add(1);
                let quick = self.last_press[i]
                    .is_some_and(|t| now.saturating_duration_since(t) <= MASH_GAP);
                self.run[i] = if quick {
                    self.run[i].saturating_add(1)
                } else {
                    0
                };
                if self.run[i] >= 2 {
                    u.mashed = u.mashed.saturating_add(1);
                }
                if (i == R1 || i == R2) && aiming {
                    u.aimed = u.aimed.saturating_add(1);
                }
                self.last_press[i] = Some(now);
                self.down_at[i] = Some(now);
            } else if let Some(t) = self.down_at[i].take() {
                let held = now.saturating_duration_since(t);
                if held >= HOLD_LONG {
                    u.kept = u.kept.saturating_add(1);
                } else if held >= HOLD_MIN {
                    u.held = u.held.saturating_add(1);
                }
            }
        }
        for (k, value) in [state.l2, state.r2].into_iter().enumerate() {
            if value > TRIGGER_DOWN {
                self.down[k] += dt;
                if PARTIAL.contains(&value) {
                    self.partial[k] += dt;
                }
            }
        }
    }

    /// What was counted since the last call; counting starts over.
    pub fn take(&mut self) -> UsageStats {
        for (k, i) in [L2, R2].into_iter().enumerate() {
            let u = &mut self.stats.inputs[i];
            for (pending, total) in [
                (&mut self.down[k], &mut u.down_ms),
                (&mut self.partial[k], &mut u.partial_ms),
            ] {
                let ms = pending.as_millis().min(u32::MAX as u128) as u32;
                *pending = pending.saturating_sub(Duration::from_millis(ms as u64));
                *total = total.saturating_add(ms);
            }
        }
        std::mem::take(&mut self.stats)
    }
}

/// How an input is mostly used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Use {
    /// Not enough play yet.
    Unknown,
    Taps,
    Mashed,
    /// Held for a moment, then released.
    Charged,
    /// Kept down for long.
    Kept,
    /// A trigger pressed part-way, like an accelerator.
    Modulated,
    /// Fired while aiming.
    AimedFire,
}

fn usage_of(i: usize, u: &InputUsage) -> Use {
    let trigger = i == L2 || i == R2;
    if trigger
        && u.down_ms >= MODULATED_MIN_MS
        && u.partial_ms as f32 >= u.down_ms as f32 * MODULATED_SHARE
    {
        return Use::Modulated;
    }
    if u.presses < MIN_PRESSES {
        return Use::Unknown;
    }
    let share = |n: u32| n as f32 / u.presses as f32;
    if (i == R1 || i == R2) && share(u.aimed) >= AIMED_SHARE {
        Use::AimedFire
    } else if share(u.kept) >= KEPT_SHARE {
        Use::Kept
    } else if share(u.held) >= HELD_SHARE {
        Use::Charged
    } else if share(u.mashed) >= MASHED_SHARE {
        Use::Mashed
    } else {
        Use::Taps
    }
}

/// The genre's effect for an input, fitted to how it is used.
fn fit(genre: HapticEffect, how: Use) -> HapticEffect {
    use HapticEffect::*;
    if genre == None {
        // The genre decides which inputs vibrate.
        return None;
    }
    match how {
        Use::Unknown | Use::Taps => genre,
        Use::Modulated => Engine,
        Use::AimedFire => Burst,
        // A tick when it goes down, not a hum for as long as it is held.
        Use::Kept if matches!(genre, Burst | Engine) => genre,
        Use::Kept => Tap,
        Use::Charged if matches!(genre, Charge | Burst | Engine) => genre,
        Use::Charged => Charge,
        Use::Mashed if matches!(genre, Punch | Heavy) => genre,
        Use::Mashed => Punch,
    }
}

/// The effects of the `auto` style for one game: those of its genre, each
/// fitted to how the player uses its input there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AutoEffects {
    pub(crate) effects: [HapticEffect; INPUTS],
}

impl AutoEffects {
    /// No action vibrations at all.
    pub const OFF: AutoEffects = AutoEffects {
        effects: [HapticEffect::None; INPUTS],
    };

    /// `style` is the game's genre (`None` when unknown: a light tap on the
    /// main buttons), or [`HapticStyle::Off`] for nothing at all.
    pub fn new(style: Option<HapticStyle>, usage: &UsageStats) -> AutoEffects {
        let genre = match style {
            Some(HapticStyle::Off) => return AutoEffects::OFF,
            Some(s) if HapticStyle::PRESETS.contains(&s) => s,
            _ => HapticStyle::Light,
        };
        let mut effects = [HapticEffect::None; INPUTS];
        for (name, effect) in genre.preset() {
            if let Some(i) = input_index(name) {
                effects[i] = *effect;
            }
        }
        for b in LEARNED {
            let i = b.0.trailing_zeros() as usize;
            effects[i] = fit(effects[i], usage_of(i, &usage.inputs[i]));
        }
        AutoEffects { effects }
    }

    /// The effect of an input (a button name or [`crate::haptics::FLICK`]).
    pub fn effect(&self, input: &str) -> HapticEffect {
        input_index(input).map_or(HapticEffect::None, |i| self.effects[i])
    }

    /// Every input with an effect, by name.
    pub fn named(&self) -> impl Iterator<Item = (&'static str, HapticEffect)> + '_ {
        self.effects
            .iter()
            .enumerate()
            .filter(|(_, e)| **e != HapticEffect::None)
            .filter_map(|(i, e)| Some((input_name(i)?, *e)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::haptics::FLICK;

    fn ms(t0: Instant, ms: u64) -> Instant {
        t0 + Duration::from_millis(ms)
    }

    fn with(buttons: Buttons) -> ControllerState {
        ControllerState {
            buttons,
            ..ControllerState::default()
        }
    }

    /// Presses `button` at each of `starts` (ms), holding it `hold` ms.
    fn press(rec: &mut UsageRecorder, t0: Instant, button: Buttons, starts: &[u64], hold: u64) {
        for &s in starts {
            rec.update(&with(button), ms(t0, s));
            rec.update(&with(Buttons::NONE), ms(t0, s + hold));
        }
    }

    #[test]
    fn counts_how_each_input_is_pressed() {
        let mut rec = UsageRecorder::new();
        let t0 = Instant::now();
        // Three taps far apart, a run of four quick ones, a charge, a long
        // hold.
        press(&mut rec, t0, Buttons::SQUARE, &[0, 1000, 2000], 80);
        press(&mut rec, t0, Buttons::SQUARE, &[3000, 3200, 3400, 3600], 80);
        press(&mut rec, t0, Buttons::SQUARE, &[5000], 600);
        press(&mut rec, t0, Buttons::SQUARE, &[7000], 2000);
        let u = rec.take().input("square");
        assert_eq!(u.presses, 9);
        assert_eq!(u.mashed, 2, "the third and fourth of the run");
        assert_eq!(u.held, 1);
        assert_eq!(u.kept, 1);
        // Counting starts over.
        assert!(rec.take().is_empty());

        // Firing while aiming.
        let t1 = ms(t0, 20_000);
        rec.update(&with(Buttons::L2), t1);
        rec.update(&with(Buttons::L2 | Buttons::R2), ms(t1, 100));
        rec.update(&with(Buttons::L2), ms(t1, 200));
        rec.update(&with(Buttons::R2), ms(t1, 300));
        let s = rec.take();
        assert_eq!(s.input("r2").presses, 2);
        assert_eq!(s.input("r2").aimed, 1);
        assert_eq!(s.input("l2").presses, 1);
    }

    #[test]
    fn times_the_triggers() {
        let mut rec = UsageRecorder::new();
        let t0 = Instant::now();
        let gas = |v: u8| ControllerState {
            r2: v,
            ..ControllerState::default()
        };
        // 1 s part-way, then 1 s fully, in 4 ms reports.
        for k in 0..=250u64 {
            rec.update(&gas(128), ms(t0, k * 4));
        }
        for k in 251..=500u64 {
            rec.update(&gas(255), ms(t0, k * 4));
        }
        // A long pause between two reports counts for little.
        rec.update(&gas(255), ms(t0, 60_000));
        let u = rec.take().input("r2");
        assert!((1990..=2060).contains(&u.down_ms), "{}", u.down_ms);
        assert!((990..=1010).contains(&u.partial_ms), "{}", u.partial_ms);
        // Leftover fractions of a millisecond are kept for later.
        assert!(rec.take().input("r2").down_ms <= 1);
    }

    #[test]
    fn saved_by_name_and_halved_as_play_grows() {
        let mut s = UsageStats::default();
        s.inputs[R2].presses = 12;
        s.inputs[R2].down_ms = 3000;
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(
            json,
            r#"{"r2":{"presses":12,"mashed":0,"held":0,"kept":0,"aimed":0,"down_ms":3000,"partial_ms":0}}"#
        );
        assert_eq!(serde_json::from_str::<UsageStats>(&json).unwrap(), s);
        let old: UsageStats =
            serde_json::from_str(r#"{"cross":{"presses":3},"nope":{"presses":9}}"#).unwrap();
        assert_eq!(old.presses(), 3);

        let mut big = UsageStats::default();
        big.inputs[0].presses = DECAY_AT;
        big.inputs[0].mashed = 900;
        s.add(&big);
        assert_eq!(s.input("cross").presses, DECAY_AT / 2);
        assert_eq!(s.input("cross").mashed, 450);
        assert_eq!(s.input("r2").presses, 6);
    }

    #[test]
    fn progress_counts_presses_and_trigger_time() {
        let mut s = UsageStats::default();
        assert_eq!(s.progress(), 0.0);
        s.inputs[0].presses = 75;
        assert!((s.progress() - 0.5).abs() < 1e-6);
        s.inputs[R2].down_ms = 60_000;
        assert_eq!(s.progress(), 1.0);
    }

    /// Usage where `input` was pressed `n` times, the given way.
    fn used(input: &str, n: u32, f: impl Fn(&mut InputUsage)) -> UsageStats {
        let mut s = UsageStats::default();
        let i = input_index(input).unwrap();
        s.inputs[i].presses = n;
        f(&mut s.inputs[i]);
        s
    }

    #[test]
    fn the_genre_comes_first() {
        let none = UsageStats::default();
        let fighting = AutoEffects::new(Some(HapticStyle::Fighting), &none);
        assert_eq!(fighting.effect("circle"), HapticEffect::Charge);
        assert_eq!(fighting.effect(FLICK), HapticEffect::Tap);
        // An unknown genre: light taps on the main buttons.
        let unknown = AutoEffects::new(None, &none);
        assert_eq!(unknown.effect("cross"), HapticEffect::Tap);
        assert_eq!(unknown.effect("dpad_up"), HapticEffect::None);
        assert_eq!(unknown.effect(FLICK), HapticEffect::None);
        assert_eq!(
            unknown.named().collect::<Vec<_>>().len(),
            HapticStyle::Light.preset().len()
        );
        assert_eq!(
            AutoEffects::new(Some(HapticStyle::Off), &none),
            AutoEffects::OFF
        );
        assert_eq!(AutoEffects::new(Some(HapticStyle::Custom), &none), unknown);
    }

    #[test]
    fn effects_fit_how_inputs_are_used() {
        let fit = |style: Option<HapticStyle>, s: &UsageStats, input: &str| {
            AutoEffects::new(style, s).effect(input)
        };
        // An accelerator.
        let gas = used("r2", 3, |u| {
            u.down_ms = 60_000;
            u.partial_ms = 30_000;
        });
        assert_eq!(fit(None, &gas, "r2"), HapticEffect::Engine);
        // Fully pressed most of the time: not an accelerator.
        let full = used("r2", 3, |u| {
            u.down_ms = 60_000;
            u.partial_ms = 5_000;
        });
        assert_eq!(fit(None, &full, "r2"), HapticEffect::Tap);
        // Firing while aiming.
        let fire = used("r2", 40, |u| u.aimed = 30);
        assert_eq!(fit(None, &fire, "r2"), HapticEffect::Burst);
        // A charged attack.
        let charge = used("square", 20, |u| u.held = 10);
        assert_eq!(fit(None, &charge, "square"), HapticEffect::Charge);
        // Mashing: a punch that builds a combo.
        let mash = used("square", 30, |u| u.mashed = 15);
        assert_eq!(fit(None, &mash, "square"), HapticEffect::Punch);
        // A heavy hit mashed stays a heavy hit.
        let melee = used("r3", 30, |u| u.mashed = 15);
        assert_eq!(
            fit(Some(HapticStyle::Shooter), &melee, "r3"),
            HapticEffect::Heavy
        );
        // Kept down (sprinting, blocking): a tick, not a charge.
        let kept = used("circle", 20, |u| u.kept = 15);
        assert_eq!(
            fit(Some(HapticStyle::Fighting), &kept, "circle"),
            HapticEffect::Tap
        );
        // Quick taps keep the genre's effect; so does too little play.
        let taps = used("triangle", 50, |_| {});
        assert_eq!(
            fit(Some(HapticStyle::Fighting), &taps, "triangle"),
            HapticEffect::Double
        );
        let few = used("square", 5, |u| u.held = 5);
        assert_eq!(fit(None, &few, "square"), HapticEffect::Tap);
        // The genre decides which inputs vibrate at all.
        let crouch = used("circle", 50, |u| u.held = 40);
        assert_eq!(
            fit(Some(HapticStyle::Shooter), &crouch, "circle"),
            HapticEffect::None
        );
        // The d-pad is not learned (menus).
        let menus = used("dpad_down", 90, |u| u.mashed = 80);
        assert_eq!(
            fit(Some(HapticStyle::Fighting), &menus, "dpad_down"),
            HapticEffect::None
        );
    }

    #[test]
    fn learns_from_real_play() {
        // A racing game DualBridge knows nothing about: the accelerator is
        // dosed, the brake tapped.
        let mut rec = UsageRecorder::new();
        let mut stats = UsageStats::default();
        let t0 = Instant::now();
        let mut t = 0;
        for lap in 0..20u64 {
            for k in 0..500u64 {
                let r2 = if k % 100 < 60 { 140 } else { 255 };
                let s = ControllerState {
                    r2,
                    buttons: Buttons::R2,
                    ..ControllerState::default()
                };
                rec.update(&s, ms(t0, t));
                t += 4;
            }
            rec.update(&with(Buttons::L2), ms(t0, t));
            rec.update(&with(Buttons::NONE), ms(t0, t + 100));
            t += 200 + lap;
            stats.add(&rec.take());
        }
        let auto = AutoEffects::new(None, &stats);
        assert_eq!(auto.effect("r2"), HapticEffect::Engine);
        assert_eq!(auto.effect("l2"), HapticEffect::Tap);
        assert!(stats.progress() > 0.3, "{}", stats.progress());
    }
}
