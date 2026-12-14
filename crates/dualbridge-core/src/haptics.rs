//! Smart vibrations: the controller answers the player's own actions.
//!
//! Games only vibrate for what happens on screen, and many PC games barely
//! vibrate at all. [`ActionHaptics`] adds short effects when the player acts:
//! a light tick for a jump, a knock for an attack, a hum that builds up while
//! a heavy attack is charged, kicks while a trigger fires... Each input gets
//! a [`HapticEffect`]. A [`HapticStyle`] picks them all at once, and the
//! `auto` style follows the game being played ([`known_game`]).
//!
//! The effects adapt to how the player plays:
//!
//! - hits chained quickly get stronger and stronger (a combo), up to
//!   [`COMBO_MAX`] times the first one;
//! - a quick flick of the left stick (a dash) gives a light tick, pushing it
//!   slowly does nothing;
//! - the engine effect follows the accelerator: pressing it surges, holding
//!   it steady settles to a faint hum.
//!
//! [`mix`] puts these effects over the game's own vibration so both can be
//! felt, and [`boost`] makes weak game vibrations strong enough to feel.
//!
//! [`ActionHaptics::update`] runs on the input thread: it only does
//! arithmetic on its own fixed-size state.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::state::{Buttons, ControllerState};

/// What answers one input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HapticEffect {
    #[default]
    None,
    /// A short, light tick (a jump, a menu choice).
    Tap,
    /// A firm knock (a light attack).
    Punch,
    /// A heavy blow that fades out (a strong attack).
    Heavy,
    /// Two quick ticks (a dodge, a reload).
    Double,
    /// Hums more and more while held, then a blow as strong as the charge
    /// when released (a charged attack). A quick press is just the blow.
    Charge,
    /// Kicks again and again while held (automatic fire).
    Burst,
    /// Follows how far the trigger is pressed: a surge when it goes down,
    /// a faint hum while it is held (an engine).
    Engine,
}

impl HapticEffect {
    /// Plays once per press (the stick flick only takes these).
    pub fn is_one_shot(self) -> bool {
        matches!(
            self,
            HapticEffect::Tap | HapticEffect::Punch | HapticEffect::Heavy | HapticEffect::Double
        )
    }
}

/// A set of effects for every input at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HapticStyle {
    /// Only the game's vibrations.
    Off,
    /// The style of the game being played when DualBridge recognizes it
    /// ([`known_game`]), nothing otherwise.
    #[default]
    Auto,
    /// Fighting and platform games: jumps, attacks, charged attacks, dodges
    /// and dashes.
    Fighting,
    /// Shooters: the trigger fires in bursts.
    Shooter,
    /// Racing games: the engine follows the accelerator.
    Racing,
    /// A light tick on every main button, in any game.
    Light,
    /// The effects chosen one by one ([`HapticsConfig::custom`]).
    Custom,
}

impl HapticStyle {
    /// Effects of a ready-made style, by input name. Empty for `off`, `auto`
    /// and `custom`.
    pub fn preset(self) -> &'static [(&'static str, HapticEffect)] {
        use HapticEffect::*;
        match self {
            HapticStyle::Fighting => &[
                ("cross", Tap),       // jump
                ("square", Punch),    // light attack
                ("circle", Charge),   // heavy attack, charged by holding it
                ("triangle", Double), // throw, pick up
                ("l1", Tap),
                ("r1", Tap),
                ("l2", Double), // dodge
                ("r2", Double),
                (FLICK, Tap), // dash
            ],
            HapticStyle::Shooter => &[
                ("r2", Burst), // fire
                ("l2", Tap),   // aim
                ("r1", Punch), // grenade, ability
                ("l1", Tap),
                ("cross", Tap),     // jump
                ("square", Double), // reload
                ("triangle", Tap),  // switch weapons
                ("r3", Heavy),      // melee
            ],
            HapticStyle::Racing => &[
                ("r2", Engine), // accelerator
                ("l2", Engine), // brake
                ("cross", Tap),
                ("square", Tap),
                ("circle", Tap),
                ("l1", Tap), // gear down
                ("r1", Tap), // gear up
            ],
            HapticStyle::Light => &[
                ("cross", Tap),
                ("circle", Tap),
                ("square", Tap),
                ("triangle", Tap),
                ("l1", Tap),
                ("r1", Tap),
                ("l2", Tap),
                ("r2", Tap),
            ],
            HapticStyle::Off | HapticStyle::Auto | HapticStyle::Custom => &[],
        }
    }

    /// The ready-made styles, which [`HapticStyle::preset`] describes.
    pub const PRESETS: [HapticStyle; 4] = [
        HapticStyle::Fighting,
        HapticStyle::Shooter,
        HapticStyle::Racing,
        HapticStyle::Light,
    ];
}

/// Name of the left stick flick in [`HapticsConfig::custom`]. The other
/// inputs use the button names of [`Buttons::ALL`].
pub const FLICK: &str = "flick";

/// Hits closer together than this chain into a combo.
pub const COMBO_WINDOW: Duration = Duration::from_millis(450);
/// Each hit of a combo is this much stronger than the one before...
const COMBO_STEP: f32 = 0.1;
/// ...up to this many times the first one.
pub const COMBO_MAX: f32 = 1.4;
/// A charge starts humming after this long, so quick presses stay quiet...
const CHARGE_DELAY: Duration = Duration::from_millis(150);
/// ...and is full this long after that.
const CHARGE_TIME: Duration = Duration::from_millis(850);
/// A charge held this long stops humming; the blow still comes on release.
const CHARGE_HUM_MAX: Duration = Duration::from_secs(3);
/// The left stick must go from its center to its edge this fast to count as
/// a flick.
const FLICK_TIME: Duration = Duration::from_millis(80);
/// A flick is lighter than the same effect on a button.
const FLICK_GAIN: f32 = 0.7;
/// The stick is centered within 30 % of its travel and at its edge past
/// 85 % (squared distances from the center, which is 128).
const FLICK_INNER2: i32 = 38 * 38;
const FLICK_OUTER2: i32 = 108 * 108;
/// How long the engine takes to settle after the accelerator moves, in
/// seconds.
const ENGINE_LAG: f32 = 0.3;
/// Effects playing at once; a new one replaces the oldest.
const VOICES: usize = 6;
/// Weakest motor value that is clearly felt: weaker ones barely spin the
/// motors.
pub const FELT: u8 = 40;

/// Inputs with an effect: every button by bit position, then the flick.
const INPUTS: usize = 24;
const FLICK_INPUT: usize = INPUTS - 1;
const BUTTON_MASK: u32 = (1 << FLICK_INPUT) - 1;

fn input_index(name: &str) -> Option<usize> {
    if name == FLICK {
        return Some(FLICK_INPUT);
    }
    let b = Buttons::from_name(name)?;
    let i = b.0.trailing_zeros() as usize;
    (i < FLICK_INPUT).then_some(i)
}

/// Settings of the smart vibrations, saved in each profile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HapticsConfig {
    /// Which effects answer the player's actions.
    pub style: HapticStyle,
    /// Strength of those effects, 0 to 1.
    pub strength: f32,
    /// Makes weak game vibrations strong enough to be felt ([`boost`]).
    pub boost_game: bool,
    /// The effects of the custom style, by input name (button names and
    /// [`FLICK`]).
    pub custom: BTreeMap<String, HapticEffect>,
}

impl Default for HapticsConfig {
    fn default() -> Self {
        HapticsConfig {
            style: HapticStyle::Auto,
            strength: 0.8,
            boost_game: false,
            custom: BTreeMap::new(),
        }
    }
}

impl HapticsConfig {
    /// The style in force while a game of style `game` is played: `auto`
    /// becomes the game's style, or `off` for a game DualBridge doesn't know.
    pub fn style_for(&self, game: Option<HapticStyle>) -> HapticStyle {
        match self.style {
            HapticStyle::Auto => game
                .filter(|s| HapticStyle::PRESETS.contains(s))
                .unwrap_or(HapticStyle::Off),
            style => style,
        }
    }

    /// The effect of every input, ready for [`ActionHaptics`].
    pub fn compile(&self, game: Option<HapticStyle>) -> HapticMap {
        let mut effects = [HapticEffect::None; INPUTS];
        let mut set = |name: &str, effect: HapticEffect| {
            if let Some(i) = input_index(name) {
                // The flick has no "held" to follow.
                if i != FLICK_INPUT || effect.is_one_shot() {
                    effects[i] = effect;
                }
            }
        };
        match self.style_for(game) {
            HapticStyle::Custom => {
                for (name, effect) in &self.custom {
                    set(name, *effect);
                }
            }
            style => {
                for (name, effect) in style.preset() {
                    set(name, *effect);
                }
            }
        }
        let strength = if self.strength.is_finite() {
            self.strength.clamp(0.0, 1.0)
        } else {
            1.0
        };
        HapticMap { effects, strength }
    }
}

/// Effects of every input, compiled from a [`HapticsConfig`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HapticMap {
    effects: [HapticEffect; INPUTS],
    strength: f32,
}

impl Default for HapticMap {
    fn default() -> Self {
        HapticMap::OFF
    }
}

impl HapticMap {
    /// No action vibrations at all.
    pub const OFF: HapticMap = HapticMap {
        effects: [HapticEffect::None; INPUTS],
        strength: 0.0,
    };

    pub fn is_off(&self) -> bool {
        self.strength <= 0.0 || self.effects.iter().all(|e| *e == HapticEffect::None)
    }

    /// The effect of an input (a button name or [`FLICK`]).
    pub fn effect(&self, input: &str) -> HapticEffect {
        input_index(input).map_or(HapticEffect::None, |i| self.effects[i])
    }
}

/// A game DualBridge recognizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct KnownGame {
    pub name: &'static str,
    pub style: HapticStyle,
}

/// Games DualBridge recognizes, by executable name (lowercase), with the
/// style that suits them.
const KNOWN_GAMES: &[(&str, &str, HapticStyle)] = &[
    ("brawlhalla.exe", "Brawlhalla", HapticStyle::Fighting),
    (
        "streetfighter6.exe",
        "Street Fighter 6",
        HapticStyle::Fighting,
    ),
    ("cuphead.exe", "Cuphead", HapticStyle::Fighting),
    ("hollow_knight.exe", "Hollow Knight", HapticStyle::Fighting),
    ("celeste.exe", "Celeste", HapticStyle::Fighting),
    (
        "fallguys_client_game.exe",
        "Fall Guys",
        HapticStyle::Fighting,
    ),
    (
        "fortniteclient-win64-shipping.exe",
        "Fortnite",
        HapticStyle::Shooter,
    ),
    ("r5apex.exe", "Apex Legends", HapticStyle::Shooter),
    ("overwatch.exe", "Overwatch 2", HapticStyle::Shooter),
    ("destiny2.exe", "Destiny 2", HapticStyle::Shooter),
    ("haloinfinite.exe", "Halo Infinite", HapticStyle::Shooter),
    ("forzahorizon5.exe", "Forza Horizon 5", HapticStyle::Racing),
    ("forzahorizon4.exe", "Forza Horizon 4", HapticStyle::Racing),
    ("trackmania.exe", "Trackmania", HapticStyle::Racing),
];

/// The game an executable (a file name or a full path) belongs to, if
/// DualBridge recognizes it.
pub fn known_game(exe: &str) -> Option<KnownGame> {
    let file = exe.rsplit(['/', '\\']).next().unwrap_or(exe);
    KNOWN_GAMES
        .iter()
        .find(|(e, _, _)| e.eq_ignore_ascii_case(file))
        .map(|&(_, name, style)| KnownGame { name, style })
}

/// Names of the games DualBridge recognizes.
pub fn known_game_names() -> impl Iterator<Item = &'static str> {
    KNOWN_GAMES.iter().map(|(_, name, _)| *name)
}

/// Puts an action's vibration over the game's so both can be felt: a tick
/// still shows while the game vibrates ("screen" blending, as with light).
pub fn mix(game: u8, action: u8) -> u8 {
    let (g, a) = (255 - game as u32, 255 - action as u32);
    (255 - g * a / 255) as u8
}

/// Makes a weak game vibration strong enough to be felt; strong ones stay
/// about the same.
pub fn boost(v: u8) -> u8 {
    if v == 0 {
        return 0;
    }
    let x = (v as f32 / 255.0).powf(0.7);
    (FELT as f32 + (255.0 - FELT as f32) * x).round() as u8
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Tap,
    Punch,
    Heavy,
    Double,
    /// A charge being held.
    Charging,
    /// A charge released, `charge` 0 to 1.
    Blow {
        charge: f32,
    },
    Burst,
}

/// One effect playing.
#[derive(Debug, Clone, Copy)]
struct Voice {
    kind: Kind,
    input: u8,
    start: Instant,
    gain: f32,
}

impl Voice {
    /// Strong and weak motor `t` into the effect, or `None` once it is over.
    /// Effects of held inputs only end when released.
    fn render(&self, t: Duration) -> Option<(f32, f32)> {
        let ms = t.as_secs_f32() * 1000.0;
        let (strong, weak) = match self.kind {
            Kind::Tap if ms < 40.0 => (0.0, 150.0),
            Kind::Punch if ms < 70.0 => (170.0, 110.0),
            Kind::Heavy if ms < 170.0 => {
                let k = 1.0 - ms / 170.0;
                (60.0 + 190.0 * k, 150.0 * k)
            }
            Kind::Double if ms < 130.0 => {
                if !(40.0..90.0).contains(&ms) {
                    (60.0, 180.0)
                } else {
                    (0.0, 0.0)
                }
            }
            Kind::Charging => {
                if t < CHARGE_DELAY || t >= CHARGE_HUM_MAX {
                    (0.0, 0.0)
                } else {
                    let c = ((t - CHARGE_DELAY).as_secs_f32() / CHARGE_TIME.as_secs_f32()).min(1.0);
                    // A slight tremble that grows with the charge.
                    let tremble = if ((ms / 50.0) as u32).is_multiple_of(2) {
                        25.0 * c
                    } else {
                        0.0
                    };
                    (30.0 + 110.0 * c, 20.0 + 60.0 * c + tremble)
                }
            }
            Kind::Blow { charge } if ms < 140.0 => {
                let k = 1.0 - 0.6 * ms / 140.0;
                ((110.0 + 145.0 * charge) * k, (80.0 + 100.0 * charge) * k)
            }
            Kind::Burst => {
                if (ms as u32) % 100 < 40 {
                    (190.0, 120.0)
                } else {
                    (0.0, 0.0)
                }
            }
            _ => return None,
        };
        Some((strong * self.gain, weak * self.gain))
    }
}

/// Plays the effects of one controller's inputs. Feed it every input report.
#[derive(Debug, Clone)]
pub struct ActionHaptics {
    /// Buttons at the previous report.
    prev: u32,
    voices: [Option<Voice>; VOICES],
    /// Hits in the current combo, after the first one.
    combo: u8,
    last_hit: Option<Instant>,
    /// Smoothed pressure of each input with the engine effect.
    engine: [f32; INPUTS],
    last: Option<Instant>,
    /// Last time the left stick was centered.
    centered: Option<Instant>,
    /// The left stick came back to its center since the last flick.
    flick_armed: bool,
}

impl Default for ActionHaptics {
    fn default() -> Self {
        ActionHaptics {
            prev: 0,
            voices: [None; VOICES],
            combo: 0,
            last_hit: None,
            engine: [0.0; INPUTS],
            last: None,
            centered: None,
            flick_armed: false,
        }
    }
}

impl ActionHaptics {
    pub fn new() -> Self {
        Self::default()
    }

    /// Vibration for this report: strong (left, low) and weak (right, high)
    /// motor.
    pub fn update(&mut self, map: &HapticMap, state: &ControllerState, now: Instant) -> (u8, u8) {
        let dt = self.last.map_or(0.0, |t| {
            now.saturating_duration_since(t).as_secs_f32().min(0.05)
        });
        self.last = Some(now);
        let buttons = state.buttons.0 & BUTTON_MASK;
        let mut changed = buttons ^ self.prev;
        self.prev = buttons;
        let flicked = self.flicked(state, now);
        if map.is_off() {
            self.voices = [None; VOICES];
            self.engine = [0.0; INPUTS];
            return (0, 0);
        }

        while changed != 0 {
            let i = changed.trailing_zeros() as usize;
            changed &= changed - 1;
            if buttons & (1 << i) != 0 {
                self.press(map.effects[i], i, now);
            } else {
                self.release(i, now);
            }
        }
        if flicked {
            if let Some(kind) = one_shot(map.effects[FLICK_INPUT]) {
                self.start(kind, FLICK_INPUT, FLICK_GAIN, now);
            }
        }

        let (mut strong, mut weak) = (0.0f32, 0.0f32);
        for slot in &mut self.voices {
            if let Some(v) = slot {
                match v.render(now.saturating_duration_since(v.start)) {
                    Some((s, w)) => {
                        strong = strong.max(s);
                        weak = weak.max(w);
                    }
                    None => *slot = None,
                }
            }
        }
        let engines = map.effects.iter().zip(self.engine.iter_mut());
        for (i, (effect, slow)) in engines.enumerate() {
            if *effect != HapticEffect::Engine {
                *slow = 0.0;
                continue;
            }
            let p = pressure(state, i);
            *slow += (p - *slow) * dt / (ENGINE_LAG + dt);
            let surge = (p - *slow).max(0.0);
            strong = strong.max(p * 0.2 + surge * 0.9);
            weak = weak.max(surge * 0.45);
        }

        let motor = |v: f32| (v * map.strength).round().clamp(0.0, 255.0) as u8;
        (motor(strong), motor(weak))
    }

    /// Stops every effect (the controller left, or its profile changed).
    pub fn reset(&mut self) {
        let prev = self.prev;
        *self = ActionHaptics {
            prev,
            ..ActionHaptics::default()
        };
    }

    fn press(&mut self, effect: HapticEffect, input: usize, now: Instant) {
        let kind = match effect {
            HapticEffect::Charge => Kind::Charging,
            HapticEffect::Burst => Kind::Burst,
            e => match one_shot(e) {
                Some(kind) => kind,
                None => return,
            },
        };
        let gain = match kind {
            // The hit comes when a charge is released.
            Kind::Charging | Kind::Burst => 1.0,
            _ => self.combo_hit(now),
        };
        self.start(kind, input, gain, now);
    }

    fn release(&mut self, input: usize, now: Instant) {
        // An input has at most one held effect (see `start`).
        let held = self.voices.iter().position(|v| {
            v.is_some_and(|v| {
                v.input as usize == input && matches!(v.kind, Kind::Charging | Kind::Burst)
            })
        });
        let Some(j) = held else { return };
        let Some(v) = self.voices[j] else { return };
        self.voices[j] = if v.kind == Kind::Charging {
            let held = now.saturating_duration_since(v.start);
            let charge = (held.saturating_sub(CHARGE_DELAY).as_secs_f32()
                / CHARGE_TIME.as_secs_f32())
            .min(1.0);
            Some(Voice {
                kind: Kind::Blow { charge },
                start: now,
                gain: self.combo_hit(now),
                ..v
            })
        } else {
            None
        };
    }

    fn start(&mut self, kind: Kind, input: usize, gain: f32, now: Instant) {
        // A new press of an input restarts its effect, except a blow, which
        // plays out.
        let same = self.voices.iter().position(|v| {
            v.is_some_and(|v| v.input as usize == input && !matches!(v.kind, Kind::Blow { .. }))
        });
        let slot = same
            .or_else(|| self.voices.iter().position(Option::is_none))
            .unwrap_or_else(|| {
                (0..VOICES)
                    .min_by_key(|&j| self.voices[j].map(|v| v.start))
                    .unwrap_or(0)
            });
        self.voices[slot] = Some(Voice {
            kind,
            input: input as u8,
            start: now,
            gain,
        });
    }

    /// Counts a hit and returns how strong it is: hits chained within
    /// [`COMBO_WINDOW`] get stronger.
    fn combo_hit(&mut self, now: Instant) -> f32 {
        let chained = self
            .last_hit
            .is_some_and(|t| now.saturating_duration_since(t) <= COMBO_WINDOW);
        self.combo = if chained {
            self.combo.saturating_add(1)
        } else {
            0
        };
        self.last_hit = Some(now);
        (1.0 + COMBO_STEP * self.combo as f32).min(COMBO_MAX)
    }

    /// Whether the left stick just reached its edge in one quick move from
    /// its center.
    fn flicked(&mut self, state: &ControllerState, now: Instant) -> bool {
        let dx = state.left_stick.x as i32 - 128;
        let dy = state.left_stick.y as i32 - 128;
        let d2 = dx * dx + dy * dy;
        if d2 < FLICK_INNER2 {
            self.centered = Some(now);
            self.flick_armed = true;
            false
        } else if d2 >= FLICK_OUTER2 && self.flick_armed {
            self.flick_armed = false;
            self.centered
                .is_some_and(|t| now.saturating_duration_since(t) <= FLICK_TIME)
        } else {
            false
        }
    }
}

fn one_shot(effect: HapticEffect) -> Option<Kind> {
    match effect {
        HapticEffect::Tap => Some(Kind::Tap),
        HapticEffect::Punch => Some(Kind::Punch),
        HapticEffect::Heavy => Some(Kind::Heavy),
        HapticEffect::Double => Some(Kind::Double),
        _ => None,
    }
}

/// How far an input is pressed, 0 to 255: the analog value of the triggers,
/// all or nothing for the buttons.
fn pressure(state: &ControllerState, input: usize) -> f32 {
    let bit = 1u32 << input;
    if bit == Buttons::L2.0 {
        state.l2 as f32
    } else if bit == Buttons::R2.0 {
        state.r2 as f32
    } else if input < FLICK_INPUT && state.buttons.0 & bit != 0 {
        255.0
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Stick;

    fn custom(effects: &[(&str, HapticEffect)]) -> HapticMap {
        HapticsConfig {
            style: HapticStyle::Custom,
            strength: 1.0,
            custom: effects.iter().map(|(n, e)| (n.to_string(), *e)).collect(),
            ..HapticsConfig::default()
        }
        .compile(None)
    }

    fn with(buttons: Buttons) -> ControllerState {
        ControllerState {
            buttons,
            ..ControllerState::default()
        }
    }

    fn ms(t0: Instant, ms: u64) -> Instant {
        t0 + Duration::from_millis(ms)
    }

    #[test]
    fn every_named_button_has_an_input() {
        for (b, name) in Buttons::ALL {
            let i = input_index(name).unwrap();
            assert_eq!(1u32 << i, b.0, "{name}");
        }
        assert_eq!(input_index(FLICK), Some(FLICK_INPUT));
        assert_eq!(input_index("nope"), None);
    }

    #[test]
    fn a_tap_is_short_and_light() {
        let map = custom(&[("cross", HapticEffect::Tap)]);
        let mut h = ActionHaptics::new();
        let t0 = Instant::now();
        assert_eq!(h.update(&map, &with(Buttons::NONE), t0), (0, 0));
        let (strong, weak) = h.update(&map, &with(Buttons::CROSS), ms(t0, 4));
        assert_eq!(strong, 0);
        assert!(weak >= FELT, "{weak}");
        assert!(h.update(&map, &with(Buttons::CROSS), ms(t0, 30)).1 > 0);
        // Over, though still held; other buttons do nothing.
        assert_eq!(h.update(&map, &with(Buttons::CROSS), ms(t0, 60)), (0, 0));
        assert_eq!(
            h.update(&map, &with(Buttons::CROSS | Buttons::SQUARE), ms(t0, 80)),
            (0, 0)
        );
    }

    #[test]
    fn chained_hits_build_a_combo() {
        let map = custom(&[("square", HapticEffect::Punch)]);
        let mut h = ActionHaptics::new();
        let t0 = Instant::now();
        let mut hits = Vec::new();
        // Seven hits 200 ms apart, then one after a pause.
        for k in [0, 200, 400, 600, 800, 1000, 1200, 2000] {
            hits.push(h.update(&map, &with(Buttons::SQUARE), ms(t0, k)).0);
            h.update(&map, &with(Buttons::NONE), ms(t0, k + 100));
        }
        assert!(hits[1] > hits[0] && hits[2] > hits[1], "{hits:?}");
        assert!((hits[4] as f32) <= hits[0] as f32 * COMBO_MAX + 1.0);
        assert_eq!(hits[5], hits[4], "{hits:?}");
        assert_eq!(hits[7], hits[0], "a pause starts over: {hits:?}");
    }

    #[test]
    fn a_charge_hums_then_hits_as_hard_as_it_was_charged() {
        let map = custom(&[("circle", HapticEffect::Charge)]);
        let mut h = ActionHaptics::new();
        let t0 = Instant::now();
        let held = with(Buttons::CIRCLE);
        h.update(&map, &held, t0);
        // Quiet at first, so a quick press doesn't hum.
        assert_eq!(h.update(&map, &held, ms(t0, 100)), (0, 0));
        let half = h.update(&map, &held, ms(t0, 550)).0;
        let full = h.update(&map, &held, ms(t0, 1200)).0;
        assert!(half > 0 && full > half, "{half} {full}");
        let blow = h.update(&map, &with(Buttons::NONE), ms(t0, 1210)).0;
        assert!(blow > full, "{blow} {full}");
        assert_eq!(h.update(&map, &with(Buttons::NONE), ms(t0, 1400)), (0, 0));

        // A quick press is a lighter blow (a quick hit after a pause).
        let t1 = ms(t0, 3000);
        h.update(&map, &held, t1);
        let quick = h.update(&map, &with(Buttons::NONE), ms(t1, 80)).0;
        assert!(quick > 0 && quick < blow, "{quick} {blow}");
    }

    #[test]
    fn a_burst_kicks_while_held() {
        let map = custom(&[("r2", HapticEffect::Burst)]);
        let mut h = ActionHaptics::new();
        let t0 = Instant::now();
        let mut kicks = 0;
        let mut on = false;
        for k in (0..450).step_by(5) {
            let now_on = h.update(&map, &with(Buttons::R2), ms(t0, k)).0 > 0;
            if now_on && !on {
                kicks += 1;
            }
            on = now_on;
        }
        assert_eq!(kicks, 5);
        assert_eq!(h.update(&map, &with(Buttons::NONE), ms(t0, 451)), (0, 0));
        assert_eq!(h.update(&map, &with(Buttons::NONE), ms(t0, 520)), (0, 0));
    }

    #[test]
    fn the_engine_surges_then_settles() {
        let map = custom(&[("r2", HapticEffect::Engine)]);
        let mut h = ActionHaptics::new();
        let t0 = Instant::now();
        let gas = |v: u8| ControllerState {
            r2: v,
            buttons: if v > 0 { Buttons::R2 } else { Buttons::NONE },
            ..ControllerState::default()
        };
        assert_eq!(h.update(&map, &gas(0), t0), (0, 0));
        let surge = h.update(&map, &gas(255), ms(t0, 4)).0;
        let mut steady = 0;
        for k in (8..2000).step_by(4) {
            steady = h.update(&map, &gas(255), ms(t0, k)).0;
        }
        assert!(surge > 200, "{surge}");
        assert!((45..=60).contains(&steady), "{steady}");
        // Half throttle hums more quietly.
        let mut half = 0;
        for k in (2000..5000).step_by(4) {
            half = h.update(&map, &gas(128), ms(t0, k)).0;
        }
        assert!(half < steady, "{half} {steady}");
        assert_eq!(h.update(&map, &gas(0), ms(t0, 5004)), (0, 0));
    }

    #[test]
    fn a_quick_flick_of_the_stick_ticks() {
        let map = custom(&[(FLICK, HapticEffect::Tap)]);
        let mut h = ActionHaptics::new();
        let t0 = Instant::now();
        let stick = |x: u8| ControllerState {
            left_stick: Stick { x, y: 128 },
            ..ControllerState::default()
        };
        h.update(&map, &stick(128), t0);
        h.update(&map, &stick(200), ms(t0, 15));
        assert!(h.update(&map, &stick(255), ms(t0, 30)).1 > 0);
        // Holding it there, or coming back, does nothing more.
        assert_eq!(h.update(&map, &stick(255), ms(t0, 200)), (0, 0));
        assert_eq!(h.update(&map, &stick(128), ms(t0, 300)), (0, 0));

        // Pushing it slowly is walking, not a flick.
        let mut any = false;
        for k in 0..=40u64 {
            let x = 128 + (127 * k / 40) as u8;
            any |= h.update(&map, &stick(x), ms(t0, 400 + k * 10)) != (0, 0);
        }
        assert!(!any);
    }

    #[test]
    fn strength_and_off() {
        let mut config = HapticsConfig {
            style: HapticStyle::Custom,
            strength: 1.0,
            custom: [("square".to_string(), HapticEffect::Punch)].into(),
            ..HapticsConfig::default()
        };
        let t0 = Instant::now();
        let full = ActionHaptics::new()
            .update(&config.compile(None), &with(Buttons::SQUARE), t0)
            .0;
        config.strength = 0.5;
        let half = ActionHaptics::new()
            .update(&config.compile(None), &with(Buttons::SQUARE), t0)
            .0;
        assert_eq!(half, (full as f32 / 2.0).round() as u8);

        // Turning it off stops everything, and turning it on while a button
        // is held doesn't count as a press.
        let map = config.compile(None);
        let mut h = ActionHaptics::new();
        h.update(&map, &with(Buttons::SQUARE), t0);
        assert_eq!(
            h.update(&HapticMap::OFF, &with(Buttons::SQUARE), ms(t0, 5)),
            (0, 0)
        );
        assert_eq!(h.update(&map, &with(Buttons::SQUARE), ms(t0, 10)), (0, 0));
        assert_eq!(h.update(&map, &with(Buttons::NONE), ms(t0, 20)), (0, 0));
        assert!(h.update(&map, &with(Buttons::SQUARE), ms(t0, 30)).0 > 0);
    }

    #[test]
    fn styles_follow_the_game() {
        let auto = HapticsConfig::default();
        assert_eq!(auto.style, HapticStyle::Auto);
        let brawlhalla =
            known_game(r"C:\Program Files (x86)\Steam\steamapps\common\Brawlhalla\Brawlhalla.exe")
                .unwrap();
        assert_eq!(brawlhalla.name, "Brawlhalla");
        assert_eq!(brawlhalla.style, HapticStyle::Fighting);
        assert!(known_game("notepad.exe").is_none());

        let map = auto.compile(Some(brawlhalla.style));
        assert_eq!(map.effect("circle"), HapticEffect::Charge);
        assert_eq!(map.effect(FLICK), HapticEffect::Tap);
        // An unknown game gets nothing more than its own vibrations.
        assert!(auto.compile(None).is_off());
        assert!(HapticsConfig {
            style: HapticStyle::Off,
            ..HapticsConfig::default()
        }
        .compile(Some(HapticStyle::Fighting))
        .is_off());
        // A fixed style ignores the game.
        let shooter = HapticsConfig {
            style: HapticStyle::Shooter,
            ..HapticsConfig::default()
        };
        assert_eq!(
            shooter.compile(Some(HapticStyle::Racing)).effect("r2"),
            HapticEffect::Burst
        );
        // Unknown inputs are ignored, and the flick only takes one-shot
        // effects.
        let map = custom(&[
            ("nope", HapticEffect::Tap),
            (FLICK, HapticEffect::Burst),
            ("l1", HapticEffect::Heavy),
        ]);
        assert_eq!(map.effect(FLICK), HapticEffect::None);
        assert_eq!(map.effect("l1"), HapticEffect::Heavy);
        // Every preset names real inputs.
        for style in HapticStyle::PRESETS {
            assert!(!style.preset().is_empty());
            for (name, _) in style.preset() {
                assert!(input_index(name).is_some(), "{name}");
            }
        }
    }

    #[test]
    fn mixing_keeps_both_and_boost_lifts_weak_rumble() {
        assert_eq!(mix(0, 0), 0);
        assert_eq!(mix(0, 120), 120);
        assert_eq!(mix(200, 0), 200);
        assert_eq!(mix(255, 255), 255);
        assert!(mix(200, 110) > 220);

        assert_eq!(boost(0), 0);
        assert!(boost(1) >= FELT);
        assert_eq!(boost(255), 255);
        let mut last = 0;
        for v in 1..=255u8 {
            let b = boost(v);
            assert!(b >= last && b >= v, "{v} -> {b}");
            last = b;
        }
    }

    #[test]
    fn config_round_trip_and_old_files() {
        let c = HapticsConfig {
            style: HapticStyle::Custom,
            strength: 0.6,
            boost_game: true,
            custom: [("r2".to_string(), HapticEffect::Engine)].into(),
        };
        let json = serde_json::to_string(&c).unwrap();
        assert_eq!(serde_json::from_str::<HapticsConfig>(&json).unwrap(), c);
        let old: HapticsConfig = serde_json::from_str(r#"{"style":"fighting"}"#).unwrap();
        assert_eq!(old.style, HapticStyle::Fighting);
        assert_eq!(old.strength, HapticsConfig::default().strength);
        // A broken strength doesn't silence or overdrive anything.
        let map = HapticsConfig {
            strength: f32::NAN,
            style: HapticStyle::Light,
            ..HapticsConfig::default()
        }
        .compile(None);
        assert_eq!(map.strength, 1.0);
    }
}
