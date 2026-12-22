//! Glue between the controllers, the virtual pads, the lighting engine and
//! the UI.
//!
//! Two background threads do the work that is not latency critical:
//!
//! - **Hotplug** (once a second): looks for connected and disconnected
//!   controllers, opens the new ones, detects the foreground game and
//!   conflicting programs. Listing and opening devices can take a while (a
//!   Switch Pro Controller needs a whole setup conversation), so nothing else
//!   waits for it.
//! - **Tick**: renders lighting (~30 Hz) and, while the window is on screen,
//!   emits a `controllers` event with a snapshot for the UI (~60 Hz). It
//!   never touches the manager: it reads the [`Roster`] published after each
//!   poll. With the window hidden it sends nothing, and with no controller it
//!   barely wakes up.
//!
//! The per-controller input threads never touch any of this: they only see
//! their own [`PadSink`].

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use dualbridge_core::calibration::CalibratedMotion;
use dualbridge_core::haptics::{self, ActionHaptics, HapticMap, HapticStyle};
use dualbridge_core::learn::{UsageRecorder, UsageStats};
use dualbridge_core::lighting::{slot_color, LightingContext};
use dualbridge_core::mapping::{Mapper, XInputState};
use dualbridge_core::output::{OutputState, PlayerLedBrightness, PlayerLeds, TriggerEffect};
use dualbridge_core::profile::{Profile, VirtualKind};
use dualbridge_core::state::{Battery, Buttons, Charging, Touch};
use dualbridge_core::touchpad::TouchMouse;
use dualbridge_core::{ControllerState, Model, Rgb, Transport};
use dualbridge_hid::bluetooth;
use dualbridge_hid::latency::LatencyStats;
use dualbridge_hid::manager::{ControllerManager, ManagerEvent};
use dualbridge_hid::runtime::{ControllerShared, InputSink};
use dualbridge_hid::{DeviceInfo, HidBackend};
use dualbridge_virtual::{hidhide, BackendStatus, VirtualBackend, VirtualMouse, VirtualPad};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::counter::{CounterInput, CounterView, PressCounter};
use crate::games::{GameLibrary, GameView, Games};
use crate::history::{self, HistoryView, InputHistory};
use crate::party;
use crate::phones::{self, PhoneHost, PhoneServer, PhoneStyle, PhoneView};
use crate::settings::Settings;

/// How often the UI gets a snapshot while its window is on screen (~60 Hz).
const UI_FRAME: Duration = Duration::from_micros(16_667);
/// How often lighting is rendered (~30 Hz).
const LIGHT_FRAME: Duration = Duration::from_millis(33);
/// Lighting runs on every other UI frame; this absorbs the timer jitter.
const LIGHT_SLACK: Duration = Duration::from_millis(4);
/// Tick interval while no controller is connected.
const IDLE_FRAME: Duration = Duration::from_millis(250);
const POLL_EVERY: Duration = Duration::from_secs(1);
/// How often to look for conflicting programs (DS4Windows...).
const CONFLICTS_EVERY: Duration = Duration::from_secs(5);
/// How often an input thread hands over how its controller is used.
const USAGE_HANDOFF: Duration = Duration::from_millis(500);
/// How often the games played are saved while playing.
const SAVE_GAMES_EVERY: Duration = Duration::from_secs(120);

/// Connected controllers with their 1-based slots.
type Roster = Arc<Vec<(u8, Arc<ControllerShared>)>>;

/// What an input thread needs from its profile (the mapping and the action
/// vibrations), swappable without blocking it.
#[derive(Default)]
pub struct MapperCell {
    version: AtomicU64,
    config: Mutex<(Mapper, HapticMap)>,
}

impl MapperCell {
    fn set(&self, m: Mapper, h: HapticMap) {
        *self.config.lock().unwrap() = (m, h);
        self.version.fetch_add(1, Ordering::Release);
    }
}

/// Both motors in one value: strong << 8 | weak.
fn pack_motors(strong: u8, weak: u8) -> u32 {
    (strong as u32) << 8 | weak as u32
}

fn unpack_motors(v: u32) -> (u8, u8) {
    ((v >> 8) as u8, v as u8)
}

/// Personal build with every vibration switched off: the game's, the smart
/// ones, the signals' and the triggers'. The tests keep them on, to go on
/// checking the rest of the engine around them.
const NO_VIBRATION: bool = !cfg!(test);

/// A trigger's effect, unless it is a vibration this build switches off.
fn allowed_trigger(effect: TriggerEffect) -> TriggerEffect {
    match effect {
        TriggerEffect::Vibration { .. } if NO_VIBRATION => TriggerEffect::Off,
        e => e,
    }
}

/// Everything that makes a controller vibrate, mixed: the game (through its
/// virtual pad), the player's own actions (smart vibrations) and the app's
/// signals. Each source only stores its latest value; whoever changes one
/// sends the mix.
#[derive(Default)]
struct RumbleLink {
    controller: OnceLock<Arc<ControllerShared>>,
    enabled: AtomicBool,
    /// Game rumble strength in thousandths.
    strength: AtomicU32,
    /// Weak game rumble is made strong enough to be felt.
    boost: AtomicBool,
    /// Latest value of each source, as [`pack_motors`].
    game: AtomicU32,
    action: AtomicU32,
    signal: AtomicU32,
}

impl RumbleLink {
    fn set_profile(&self, p: &Profile) {
        self.enabled.store(p.rumble, Ordering::Relaxed);
        let s = (p.rumble_strength.clamp(0.0, 1.0) * 1000.0) as u32;
        self.strength.store(s, Ordering::Relaxed);
        self.boost.store(p.haptics.boost_game, Ordering::Relaxed);
        // The game may be vibrating right now.
        self.flush();
    }

    /// Game rumble, from the virtual pad's thread.
    fn rumble(&self, large: u8, small: u8) {
        self.game
            .store(pack_motors(large, small), Ordering::Relaxed);
        self.flush();
    }

    /// A signal's rumble (identify, alerts...), 0 to stop.
    fn set_signal(&self, strong: u8, weak: u8) {
        self.signal
            .store(pack_motors(strong, weak), Ordering::Relaxed);
        self.flush();
    }

    /// The player's actions' rumble, from the input thread: it never waits.
    /// Returns `false` if the output was busy; try again at the next report.
    fn set_action(&self, motors: u32) -> bool {
        self.action.store(motors, Ordering::Relaxed);
        match self.controller.get() {
            Some(c) => c.try_update_output(|o| self.mix_into(o)),
            None => true,
        }
    }

    fn flush(&self) {
        if let Some(c) = self.controller.get() {
            c.update_output(|o| self.mix_into(o));
        }
    }

    /// The game's rumble as the profile wants it, the actions' over it so
    /// both are felt, and the signals on top.
    fn mix_into(&self, o: &mut OutputState) {
        // Personal build: every vibration is off (game, smart, signals).
        if NO_VIBRATION {
            o.rumble_strong = 0;
            o.rumble_weak = 0;
            return;
        }
        let (game_strong, game_weak) = unpack_motors(self.game.load(Ordering::Relaxed));
        let (action_strong, action_weak) = unpack_motors(self.action.load(Ordering::Relaxed));
        let (signal_strong, signal_weak) = unpack_motors(self.signal.load(Ordering::Relaxed));
        o.rumble_strong =
            haptics::mix(self.game_motor(game_strong), action_strong).max(signal_strong);
        o.rumble_weak = haptics::mix(self.game_motor(game_weak), action_weak).max(signal_weak);
    }

    fn game_motor(&self, v: u8) -> u8 {
        if !self.enabled.load(Ordering::Relaxed) {
            return 0;
        }
        let v = (v as u32 * self.strength.load(Ordering::Relaxed) / 1000) as u8;
        if self.boost.load(Ordering::Relaxed) {
            haptics::boost(v)
        } else {
            v
        }
    }
}

/// Only lets short presses of the PS button through.
///
/// Holding PS for ~10 s switches a controller off. Forwarding that as a held
/// Guide button makes Windows open the Xbox Game Bar (and disturbs apps like
/// animated wallpapers), so PS is held back while pressed and sent as a short
/// tap when released quickly.
#[derive(Default)]
struct PsTap {
    down_since: Option<Instant>,
    send_until: Option<Instant>,
    /// PS was part of a shortcut: it is not sent when released.
    used: bool,
}

impl PsTap {
    const MAX_TAP: Duration = Duration::from_millis(800);
    const TAP_LENGTH: Duration = Duration::from_millis(80);

    /// Returns whether PS should look pressed to games right now.
    fn filter(&mut self, pressed: bool, now: Instant) -> bool {
        match (pressed, self.down_since) {
            (true, None) => self.down_since = Some(now),
            (false, Some(since)) => {
                if !self.used && now.duration_since(since) < Self::MAX_TAP {
                    self.send_until = Some(now + Self::TAP_LENGTH);
                }
                self.down_since = None;
                self.used = false;
            }
            _ => {}
        }
        self.send_until.is_some_and(|until| now < until)
    }

    /// PS (held now) is part of a shortcut: games won't get it.
    fn cancel(&mut self) {
        self.used = true;
    }
}

/// Touchpad-as-mouse switches of one controller, shared with its input
/// thread.
#[derive(Default)]
struct MouseLink {
    on: AtomicBool,
    /// Pointer speed, as `f32` bits.
    speed: AtomicU32,
    /// Times the controller shortcut (PS + touchpad click) switched it.
    toggles: AtomicU32,
}

impl MouseLink {
    fn set(&self, on: bool, speed: f32) {
        self.on.store(on, Ordering::Relaxed);
        self.speed.store(speed.to_bits(), Ordering::Relaxed);
    }
}

/// A short pattern of light and rumble played over a controller's usual
/// lighting, so players notice it without looking at the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignalKind {
    /// Teams were drawn: three flashes of the player's team color.
    Reveal,
    /// The player's team won a round: a fast rainbow.
    Victory,
    /// The battery reached 15 %: two flashes.
    LowBattery,
    /// The battery reached 5 %: three flashes.
    CriticalBattery,
    /// Done charging: a green glow.
    Charged,
    /// Another player's controller disconnected: two quick flashes in that
    /// player's color.
    Disconnected,
    /// The touchpad now moves the mouse: two quick white flashes.
    MouseOn,
    /// The touchpad is a button again: one longer flash.
    MouseOff,
}

/// Low-battery alerts: a first one at this level, a last one at the next.
const LOW_BATTERY: u8 = 15;
const CRITICAL_BATTERY: u8 = 5;
/// Alerts start again once the battery is back above this (or charging).
const BATTERY_RESET: u8 = 25;

impl SignalKind {
    fn length(self) -> Duration {
        Duration::from_millis(match self {
            SignalKind::Reveal => 1500,
            SignalKind::Victory => 2600,
            SignalKind::LowBattery => 1200,
            SignalKind::CriticalBattery => 1700,
            SignalKind::Charged => 1600,
            SignalKind::Disconnected => 800,
            SignalKind::MouseOn => 450,
            SignalKind::MouseOff => 400,
        })
    }

    /// The lightbar `ms` into the signal; `None` shows the usual lighting.
    fn light(self, color: Rgb, ms: u64) -> Option<Rgb> {
        match self {
            SignalKind::Reveal => Some(if matches!(ms, 300..500 | 800..1000) {
                Rgb::BLACK
            } else {
                color
            }),
            SignalKind::Victory => Some(Rgb::from_hsv((ms % 600) as f32 * 0.6, 1.0, 1.0)),
            SignalKind::LowBattery => Some(if matches!(ms, 0..250 | 450..700) {
                color
            } else {
                Rgb::BLACK
            }),
            SignalKind::CriticalBattery => Some(if matches!(ms, 0..250 | 450..700 | 900..1150) {
                color
            } else {
                Rgb::BLACK
            }),
            // Rises, then fades out.
            SignalKind::Charged => {
                let x = ms as f32 / 1600.0;
                Some(color.scale(1.0 - (2.0 * x - 1.0).abs()))
            }
            SignalKind::Disconnected => Some(if matches!(ms, 0..180 | 300..480) {
                color
            } else {
                Rgb::BLACK
            }),
            SignalKind::MouseOn => Some(if matches!(ms, 0..120 | 220..340) {
                color
            } else {
                Rgb::BLACK
            }),
            SignalKind::MouseOff => Some(if ms < 280 { color } else { Rgb::BLACK }),
        }
    }

    /// Rumble strength `ms` into the signal.
    fn rumble(self, ms: u64) -> u8 {
        match self {
            SignalKind::Reveal if ms < 150 => 90,
            SignalKind::Victory if matches!(ms, 0..180 | 300..480) => 150,
            SignalKind::LowBattery if matches!(ms, 0..130 | 450..580) => 110,
            SignalKind::CriticalBattery if matches!(ms, 0..130 | 450..580 | 900..1030) => 140,
            SignalKind::Disconnected if ms < 120 => 80,
            SignalKind::MouseOn if matches!(ms, 0..70 | 220..290) => 70,
            SignalKind::MouseOff if ms < 140 => 70,
            _ => 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Signal {
    kind: SignalKind,
    color: Rgb,
    started: Instant,
    rumble: bool,
}

/// What the input thread tells the engine besides the state snapshot. The
/// engine only samples the state ~30 times a second, so a short press could
/// fall between two samples; presses are counted here instead.
#[derive(Default)]
struct InputEvents {
    /// Times the microphone mute button went down.
    mute_presses: AtomicU32,
}

/// Runs on the input thread: maps the state and updates the virtual pad.
struct PadSink {
    cell: Arc<MapperCell>,
    version: u64,
    mapper: Mapper,
    pad: Option<Box<dyn VirtualPad>>,
    last: Option<XInputState>,
    ps: PsTap,
    events: Arc<InputEvents>,
    mute_down: bool,
    history: Arc<InputHistory>,
    /// Last input recorded in the history (buttons and direction).
    last_input: u64,
    counter: Arc<PressCounter>,
    counter_input: CounterInput,
    /// The system mouse, when the touchpad can drive it.
    mouse: Option<Box<dyn VirtualMouse>>,
    mouse_link: Arc<MouseLink>,
    touch: TouchMouse,
    /// The touchpad was clicked at the previous report.
    pad_click: bool,
    /// The current touchpad click went down with PS held: it switched the
    /// mouse, so it is not a click.
    shortcut_click: bool,
    /// Smart vibrations: the effects of this profile, and those playing.
    haptic_map: HapticMap,
    haptics: ActionHaptics,
    rumble: Arc<RumbleLink>,
    /// Action vibration last handed to the rumble mix.
    action_sent: u32,
    /// The output was busy then: hand it again at the next report.
    action_pending: bool,
    /// How the player uses each input (for the `auto` vibrations), handed
    /// to the engine every [`USAGE_HANDOFF`].
    recorder: UsageRecorder,
    usage: Arc<Mutex<UsageStats>>,
    usage_handed: Instant,
}

impl InputSink for PadSink {
    fn on_input(&mut self, state: &ControllerState) {
        let v = self.cell.version.load(Ordering::Acquire);
        if v != self.version {
            if let Ok(c) = self.cell.config.try_lock() {
                (self.mapper, self.haptic_map) = *c;
                self.version = v;
            }
        }
        let now = Instant::now();
        // Smart vibrations follow what the player really presses.
        let (strong, weak) = self.haptics.update(&self.haptic_map, state, now);
        // Fighting-game input history: only changes, into a ring of atomics.
        let input = history::pack_input(state);
        if input != self.last_input {
            self.last_input = input;
            self.history.push(input, now);
        }
        let mute = state.buttons.contains(Buttons::MUTE);
        if mute && !self.mute_down {
            self.events.mute_presses.fetch_add(1, Ordering::Relaxed);
        }
        self.mute_down = mute;
        self.counter
            .record(&mut self.counter_input, state.buttons, now);
        // How the player plays: counted here, handed over now and then,
        // never waiting for the engine (it is taken only once handed).
        self.recorder.update(state, now);
        if now.saturating_duration_since(self.usage_handed) >= USAGE_HANDOFF {
            if let Ok(mut usage) = self.usage.try_lock() {
                usage.add(&self.recorder.take());
                self.usage_handed = now;
            }
        }
        let mut state = *state;
        if let Some(mouse) = self.mouse.as_mut() {
            let click = state.buttons.contains(Buttons::TOUCHPAD);
            // PS + touchpad click switches the touchpad mouse on or off.
            if click && !self.pad_click && state.buttons.contains(Buttons::PS) {
                let on = !self.mouse_link.on.load(Ordering::Relaxed);
                self.mouse_link.on.store(on, Ordering::Relaxed);
                self.mouse_link.toggles.fetch_add(1, Ordering::Relaxed);
                self.shortcut_click = true;
                self.ps.cancel();
            }
            self.pad_click = click;
            if self.shortcut_click {
                if click {
                    state.buttons.set(Buttons::TOUCHPAD, false);
                } else {
                    self.shortcut_click = false;
                }
            }
            let report = if self.mouse_link.on.load(Ordering::Relaxed) {
                let speed = f32::from_bits(self.mouse_link.speed.load(Ordering::Relaxed));
                let report = self.touch.update(&state, speed, now);
                // The click belongs to the mouse now, not to games.
                state.buttons.set(Buttons::TOUCHPAD, false);
                report
            } else {
                self.touch.release()
            };
            if !report.is_empty() {
                let _ = mouse.send(&report);
            }
        }
        if let Some(pad) = self.pad.as_mut() {
            let ps = self.ps.filter(state.buttons.contains(Buttons::PS), now);
            state.buttons.set(Buttons::PS, ps);
            let x = self.mapper.map(&state);
            if self.last != Some(x) {
                let _ = pad.update(&x);
                self.last = Some(x);
            }
        }
        // Last: the game must not wait for a vibration.
        let action = pack_motors(strong, weak);
        if action != self.action_sent || self.action_pending {
            self.action_sent = action;
            self.action_pending = !self.rumble.set_action(action);
        }
    }
}

/// Per-controller state owned by the engine thread.
struct PadLinks {
    mapper: Arc<MapperCell>,
    rumble: Arc<RumbleLink>,
    virtual_error: Option<String>,
    has_virtual: bool,
    mic_muted: bool,
    events: Arc<InputEvents>,
    /// Mute presses already taken into account.
    mute_seen: u32,
    identify_until: Option<Instant>,
    /// Light and rumble pattern playing now, if any.
    signal: Option<Signal>,
    /// Rumble strength last sent for a signal.
    signal_rumble: u8,
    /// Battery alerts already given while discharging: 0 none, 1 low, 2
    /// critical.
    battery_alerts: u8,
    /// Charging state at the last tick (known once a full report came).
    last_charging: Option<Charging>,
    /// Inputs recorded by the input thread.
    history: Arc<InputHistory>,
    /// Last time the controller was touched (for automatic switch-off).
    last_active: Instant,
    mouse: Arc<MouseLink>,
    /// The touchpad can drive the system mouse.
    has_mouse: bool,
    /// Mouse shortcut presses already taken into account.
    mouse_toggles_seen: u32,
    counter: Arc<PressCounter>,
    /// How the controller was used since the hotplug thread last looked.
    usage: Arc<Mutex<UsageStats>>,
}

struct EngineShared {
    settings: Mutex<Settings>,
    /// Held for a whole settings change (edit a copy, write it to disk,
    /// publish it), so changes never interleave. Readers only take
    /// `settings`, which is never held during disk I/O.
    saving: Mutex<()>,
    pads: Mutex<HashMap<String, PadLinks>>,
    virtual_backend: Mutex<Box<dyn VirtualBackend>>,
    virtual_status: Mutex<BackendStatus>,
    /// Profile name selected by the foreground game.
    game_profile: Mutex<Option<String>>,
    /// Last HidHide failure, shown in the settings.
    hidhide_error: Mutex<Option<String>>,
    hiding: Mutex<HidingState>,
    /// Other controller programs running (DS4Windows...).
    conflicts: Mutex<Vec<&'static str>>,
    /// Connected controllers, republished whenever the manager changes. The
    /// tick thread and the UI commands read this instead of the manager,
    /// which stays locked for as long as a hotplug poll takes.
    roster: Mutex<Roster>,
    /// Other connections (hidapi paths) of controllers already in use.
    duplicates: Mutex<Vec<String>>,
    /// The window is on screen (not hidden in the tray or minimized).
    window_shown: AtomicBool,
    /// The page says it is visible.
    page_visible: AtomicBool,
    /// Send the UI a snapshot on the next tick, even an empty one.
    ui_refresh: AtomicBool,
    /// Set by [`Engine::shutdown`]: the threads stop and nothing reconnects.
    stopping: AtomicBool,
    /// Controllers switched off on purpose, by identity, with when: their
    /// disconnection is not announced.
    switched_off: Mutex<HashMap<String, Instant>>,
    /// Phones as controllers, while the app accepts them.
    phones: Mutex<Option<Arc<PhoneServer>>>,
    /// The phones changed: the UI gets the new list on the next tick.
    phones_changed: AtomicBool,
    /// Press counters, by controller identity. They outlive connections, so
    /// a count survives a controller reconnecting.
    counters: Mutex<HashMap<String, Arc<PressCounter>>>,
    /// The games played, and the one in front: the "auto" vibration style
    /// follows it. Taken after `settings` and `game_profile`, before
    /// `pads`.
    games: Mutex<Games>,
    /// Held while `games.json` is written, so writes never interleave.
    games_saving: Mutex<()>,
}

/// Phones (as seen by the UI): whether they can join, the link and its QR
/// code, and who is playing.
#[derive(Debug, Clone, Serialize)]
pub struct PhonesView {
    pub running: bool,
    pub url: Option<String>,
    /// An SVG QR code of `url`.
    pub qr: Option<String>,
    pub phones: Vec<PhoneView>,
    pub max: usize,
}

/// What the phone server needs from the engine: virtual controllers and
/// the players' colors.
struct PhoneLink(Arc<EngineShared>);

impl PhoneHost for PhoneLink {
    fn create_pad(
        &self,
        rumble: dualbridge_virtual::RumbleCallback,
    ) -> Result<Box<dyn VirtualPad>, dualbridge_virtual::VirtualError> {
        self.0
            .virtual_backend
            .lock()
            .unwrap()
            .create_xbox360(rumble)
    }

    fn style(&self, id: &str, index: usize) -> PhoneStyle {
        let settings = self.0.settings.lock().unwrap();
        let party = &settings.party;
        match party.enabled.then(|| party.team_of(id)).flatten() {
            Some(t) => PhoneStyle {
                color: party.teams[t].color.to_hex(),
                team: Some(party.teams[t].name.trim().to_string()).filter(|n| !n.is_empty()),
                team_color: party.color_word(t),
                team_number: Some(t as u8 + 1),
            },
            // Phones take the slot colors from the end, away from the
            // controllers' (P1 blue, P2 red...).
            None => PhoneStyle {
                color: slot_color(8 - (index % 8) as u8).to_hex(),
                team: None,
                team_color: None,
                team_number: None,
            },
        }
    }

    fn changed(&self) {
        self.0.phones_changed.store(true, Ordering::Release);
    }
}

/// Progress of HidHide changes, which need an elevated helper (UAC prompt).
#[derive(Default)]
struct HidingState {
    /// An elevated helper is running.
    busy: bool,
    /// The user declined, or HidHide refused: don't prompt again on our own
    /// until the user asks (toggle or "hide now" button).
    blocked: bool,
    /// Check again for connected controllers that still need hiding (some
    /// may have connected while the helper was running).
    recheck: bool,
}

/// Something worth telling the user about a controller, shown in the app
/// (the controllers flash on their own).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Notice {
    pub kind: NoticeKind,
    pub slot: u8,
    pub name: String,
    pub percent: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NoticeKind {
    LowBattery,
    CriticalBattery,
    Charged,
    Disconnected,
}

/// What a lighting tick found.
#[derive(Debug, Default)]
struct LightTick {
    /// Wireless controllers idle for longer than the automatic switch-off
    /// delay.
    idle: Vec<u8>,
    notices: Vec<Notice>,
    /// Touchpad mice switched with the controller shortcut, to save: by
    /// identity, with whether they are on now.
    mouse_changes: Vec<(String, bool)>,
}

/// Why a controller could not be switched off (shown in the UI).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "message", rename_all = "snake_case")]
pub enum PowerOffError {
    NotFound,
    /// Connected with a cable, which powers it.
    Usb,
    /// Not supported on this platform yet.
    Unsupported,
    Failed(String),
}

pub struct Engine {
    manager: Mutex<ControllerManager<Box<dyn HidBackend>>>,
    shared: Arc<EngineShared>,
    settings_path: PathBuf,
    started: Instant,
    pub demo: bool,
}

/// Live view of one controller, sent to the UI.
#[derive(Debug, Clone, Serialize)]
pub struct ControllerView {
    pub slot: u8,
    pub identity: String,
    pub name: String,
    pub model: Model,
    pub model_name: &'static str,
    pub transport: Transport,
    pub battery: Battery,
    pub lightbar: String,
    pub profile: String,
    pub input: InputView,
    pub latency: LatencyStats,
    pub has_virtual: bool,
    pub virtual_error: Option<String>,
    pub mic_muted: bool,
    /// The controller has its own lighting instead of its profile's.
    pub custom_lighting: bool,
    /// Inputs recorded so far: the history has something new when it grows.
    pub inputs: u32,
    /// Whether the touchpad moves the mouse; `None` when it can't (no
    /// touchpad, or not on this system).
    pub touch_mouse: Option<bool>,
    /// The press counter, when one is on.
    pub counter: Option<CounterView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct InputView {
    pub buttons: Vec<&'static str>,
    pub lx: u8,
    pub ly: u8,
    pub rx: u8,
    pub ry: u8,
    pub l2: u8,
    pub r2: u8,
    pub touch: [Touch; 2],
    pub motion: CalibratedMotion,
    pub full: bool,
}

impl InputView {
    fn new(s: &ControllerState, motion: CalibratedMotion) -> InputView {
        InputView {
            buttons: Buttons::ALL
                .iter()
                .filter(|(b, _)| s.buttons.contains(*b))
                .map(|(_, n)| *n)
                .collect(),
            lx: s.left_stick.x,
            ly: s.left_stick.y,
            rx: s.right_stick.x,
            ry: s.right_stick.y,
            l2: s.l2,
            r2: s.r2,
            touch: s.touch,
            motion,
            full: s.full,
        }
    }
}

/// `exe` (a path or a file name) is DualBridge itself.
fn is_own_executable(exe: &str) -> bool {
    static OWN: OnceLock<Option<String>> = OnceLock::new();
    let own = OWN.get_or_init(|| {
        let path = std::env::current_exe().ok()?;
        Some(path.file_name()?.to_string_lossy().into_owned())
    });
    let file = exe.rsplit(['/', '\\']).next().unwrap_or(exe);
    own.as_deref()
        .is_some_and(|own| own.eq_ignore_ascii_case(file))
}

/// Where the games played are saved: next to the settings.
fn games_path(settings_path: &Path) -> PathBuf {
    settings_path.with_file_name("games.json")
}

/// Is someone touching the controller? Any button, a stick pushed away from
/// the center, or a trigger pressed (small resting noise is ignored).
fn is_touched(s: &ControllerState) -> bool {
    const STICK: i32 = 40;
    const TRIGGER: u8 = 30;
    let off = |v: u8| (v as i32 - 128).abs() > STICK;
    s.buttons.0 != 0
        || off(s.left_stick.x)
        || off(s.left_stick.y)
        || off(s.right_stick.x)
        || off(s.right_stick.y)
        || s.l2 > TRIGGER
        || s.r2 > TRIGGER
}

/// Starts a battery alert on a controller when its battery crosses a level:
/// low, then critical while discharging, and "charged" when charging ends.
/// Returns the notice for the app (without the name), if any.
fn battery_alert(
    links: &mut PadLinks,
    battery: &Battery,
    settings: &Settings,
    slot: u8,
    now: Instant,
) -> Option<Notice> {
    let n = settings.notifications;
    let before = links.last_charging.replace(battery.charging);
    let discharging = battery.charging == Charging::Discharging;
    if !discharging || battery.percent >= BATTERY_RESET {
        links.battery_alerts = 0;
    }
    let (kind, notice, color) = if discharging && n.low_battery {
        if battery.percent <= CRITICAL_BATTERY && links.battery_alerts < 2 {
            links.battery_alerts = 2;
            (
                SignalKind::CriticalBattery,
                NoticeKind::CriticalBattery,
                Rgb::RED,
            )
        } else if battery.percent <= LOW_BATTERY && links.battery_alerts < 1 {
            links.battery_alerts = 1;
            (
                SignalKind::LowBattery,
                NoticeKind::LowBattery,
                Rgb::new(255, 120, 0),
            )
        } else {
            return None;
        }
    } else if n.charged && battery.charging == Charging::Full && before == Some(Charging::Charging)
    {
        (
            SignalKind::Charged,
            NoticeKind::Charged,
            Rgb::new(0, 220, 60),
        )
    } else {
        return None;
    };
    links.signal = Some(Signal {
        kind,
        color,
        started: now,
        // A charging controller sits on its cable: no need to vibrate.
        rumble: n.vibrate && kind != SignalKind::Charged,
    });
    Some(Notice {
        kind: notice,
        slot,
        name: String::new(),
        percent: battery.percent,
    })
}

fn output_for(profile: &Profile, model: Model) -> OutputState {
    let (left, right) = if model.is_dualsense() {
        (
            allowed_trigger(profile.left_trigger),
            allowed_trigger(profile.right_trigger),
        )
    } else {
        (TriggerEffect::Off, TriggerEffect::Off)
    };
    OutputState {
        left_trigger: left,
        right_trigger: right,
        release_startup_light: true,
        ..OutputState::default()
    }
}

impl Engine {
    pub fn new(
        backend: Box<dyn HidBackend>,
        virtual_backend: Box<dyn VirtualBackend>,
        settings_path: PathBuf,
        demo: bool,
    ) -> Arc<Engine> {
        let settings = Settings::load(&settings_path);
        let library = GameLibrary::load(&games_path(&settings_path));
        let shared = Arc::new(EngineShared {
            settings: Mutex::new(settings),
            saving: Mutex::new(()),
            pads: Mutex::new(HashMap::new()),
            virtual_backend: Mutex::new(virtual_backend),
            virtual_status: Mutex::new(BackendStatus::Unsupported),
            game_profile: Mutex::new(None),
            conflicts: Mutex::new(Vec::new()),
            hidhide_error: Mutex::new(None),
            hiding: Mutex::new(HidingState::default()),
            roster: Mutex::new(Roster::default()),
            duplicates: Mutex::new(Vec::new()),
            window_shown: AtomicBool::new(false),
            page_visible: AtomicBool::new(true),
            ui_refresh: AtomicBool::new(true),
            stopping: AtomicBool::new(false),
            switched_off: Mutex::new(HashMap::new()),
            phones: Mutex::new(None),
            phones_changed: AtomicBool::new(false),
            counters: Mutex::new(HashMap::new()),
            games: Mutex::new(Games::new(library)),
            games_saving: Mutex::new(()),
        });
        let status = shared.virtual_backend.lock().unwrap().status();
        *shared.virtual_status.lock().unwrap() = status;

        let factory_shared = shared.clone();
        let factory = move |info: &DeviceInfo, _slot: u8| {
            let (sink, output) = factory_shared.create_controller(info);
            (sink, output)
        };
        Arc::new(Engine {
            manager: Mutex::new(ControllerManager::new(backend, factory)),
            shared,
            settings_path,
            started: Instant::now(),
            demo,
        })
    }

    /// Starts the hotplug and tick threads.
    pub fn spawn(self: &Arc<Self>, app: AppHandle) {
        let (engine, handle) = (self.clone(), app.clone());
        std::thread::Builder::new()
            .name("dualbridge-hotplug".into())
            .spawn(move || engine.run_hotplug(&handle))
            .expect("spawn hotplug thread");
        let engine = self.clone();
        std::thread::Builder::new()
            .name("dualbridge-tick".into())
            .spawn(move || engine.run_ticks(&app))
            .expect("spawn tick thread");
    }

    fn stopping(&self) -> bool {
        self.shared.stopping.load(Ordering::Acquire)
    }

    fn run_hotplug(&self, app: &AppHandle) {
        let mut last_conflicts: Option<Instant> = None;
        let mut last_game: Option<GameView> = None;
        let mut games_saved = Instant::now();
        while !self.stopping() {
            let now = Instant::now();
            let (events, notices) = self.poll_with_notices();
            if !events.is_empty() {
                let _ = app.emit("device-events", &events);
            }
            for n in notices {
                let _ = app.emit("notice", n);
            }
            // What the controllers did goes to the game they played, before
            // following the one in front now.
            self.learn(now);
            let switched = self.check_foreground();
            let game = self.game();
            if game != last_game {
                let _ = app.emit("game", &game);
                last_game = game;
            }
            if switched || now.saturating_duration_since(games_saved) >= SAVE_GAMES_EVERY {
                games_saved = now;
                self.save_games();
            }
            if last_conflicts.is_none_or(|t| now - t >= CONFLICTS_EVERY) {
                last_conflicts = Some(now);
                if self.check_conflicts() {
                    let _ = app.emit("conflicts", self.conflicts());
                }
            }
            // Backstop for the window events: asked with no lock held, as
            // the answer comes from the main thread.
            if let Some(w) = app.get_webview_window("main") {
                let shown = w.is_visible().unwrap_or(true) && !w.is_minimized().unwrap_or(false);
                self.set_window_shown(shown);
            }
            std::thread::sleep(POLL_EVERY.saturating_sub(now.elapsed()));
        }
    }

    fn run_ticks(&self, app: &AppHandle) {
        let mut last_light: Option<Instant> = None;
        // The UI's list is not empty: it needs one last (empty) snapshot
        // when every controller is gone.
        let mut ui_has_list = false;
        let mut next = Instant::now();
        while !self.stopping() {
            let now = Instant::now();
            let connected = !self.roster().is_empty();
            if connected && last_light.is_none_or(|t| now - t + LIGHT_SLACK >= LIGHT_FRAME) {
                last_light = Some(now);
                let tick = self.render_lighting(now);
                for slot in tick.idle {
                    // Idle for too long: switch it off (best effort).
                    let _ = self.power_off(slot);
                }
                for n in tick.notices {
                    let _ = app.emit("notice", n);
                }
                if !tick.mouse_changes.is_empty() {
                    // Rare (a player pressed the shortcut), and quick.
                    let _ = self.save_touch_mice(tick.mouse_changes);
                }
            }
            let ui = self.ui_active();
            if ui && self.shared.phones_changed.swap(false, Ordering::AcqRel) {
                let _ = app.emit("phones", self.phones_view());
            }
            if ui {
                let refresh = self.shared.ui_refresh.swap(false, Ordering::AcqRel);
                if connected || ui_has_list || refresh {
                    let _ = app.emit("controllers", self.controllers());
                    ui_has_list = connected;
                }
            }
            let frame = match (connected, ui) {
                (false, _) => IDLE_FRAME,
                (true, true) => UI_FRAME,
                (true, false) => LIGHT_FRAME,
            };
            // Steady pacing; start over from now after a long stall.
            next = (next + frame).max(now);
            std::thread::sleep(next.saturating_duration_since(Instant::now()));
        }
    }

    /// The UI is being looked at: the window is on screen and the page is
    /// visible. Otherwise no snapshot is sent at all.
    fn ui_active(&self) -> bool {
        self.shared.window_shown.load(Ordering::Acquire)
            && self.shared.page_visible.load(Ordering::Acquire)
    }

    /// Tells the engine whether the window is on screen (not hidden in the
    /// tray or minimized).
    pub fn set_window_shown(&self, shown: bool) {
        if !self.shared.window_shown.swap(shown, Ordering::AcqRel) && shown {
            self.shared.ui_refresh.store(true, Ordering::Release);
        }
    }

    /// Tells the engine whether the page is visible (reported by the UI).
    pub fn set_page_visible(&self, visible: bool) {
        if !self.shared.page_visible.swap(visible, Ordering::AcqRel) && visible {
            self.shared.ui_refresh.store(true, Ordering::Release);
        }
    }

    fn roster(&self) -> Roster {
        self.shared.roster.lock().unwrap().clone()
    }

    /// The controller in a 1-based slot.
    fn controller(&self, slot: u8) -> Option<Arc<ControllerShared>> {
        self.roster()
            .iter()
            .find(|(s, _)| *s == slot)
            .map(|(_, c)| c.clone())
    }

    /// Publishes the manager's controllers for the tick thread and the UI.
    fn publish_roster(&self, manager: &ControllerManager<Box<dyn HidBackend>>) {
        let list: Vec<_> = manager
            .controllers()
            .map(|(slot, c)| (slot, c.clone()))
            .collect();
        *self.shared.roster.lock().unwrap() = Arc::new(list);
        *self.shared.duplicates.lock().unwrap() = manager.duplicate_paths().cloned().collect();
        self.shared.ui_refresh.store(true, Ordering::Release);
    }

    #[cfg(test)]
    fn poll_once(&self) -> Vec<ManagerEvent> {
        self.poll_with_notices().0
    }

    /// Looks for connected and disconnected controllers, starts and stops
    /// them, and returns what changed, with the disconnections to announce.
    /// Slow when a controller connects: only the hotplug thread calls it.
    fn poll_with_notices(&self) -> (Vec<ManagerEvent>, Vec<Notice>) {
        let recheck = std::mem::take(&mut self.shared.hiding.lock().unwrap().recheck);
        if recheck {
            self.hide_connected(false);
        }
        let exclusive = self.shared.settings.lock().unwrap().exclusive_mode;
        let mut to_hide = Vec::new();
        // Controllers that left for good in this poll: (slot, identity).
        let mut gone = Vec::new();
        // The roster before the poll still knows how they looked.
        let before = self.roster();
        let events = {
            let mut manager = self.manager.lock().unwrap();
            // Checked with the lock held: after a shutdown nothing reconnects.
            if self.stopping() {
                return Default::default();
            }
            let events = match manager.poll() {
                Ok(e) => e,
                Err(_) => return Default::default(),
            };
            if events.is_empty() {
                return Default::default();
            }
            for event in &events {
                match event {
                    ManagerEvent::Connected { slot, info } => {
                        if let (Some(c), Some(links)) = (
                            manager.get(*slot),
                            self.shared.pads.lock().unwrap().get(info.identity()),
                        ) {
                            let _ = links.rumble.controller.set(c.clone());
                        }
                        if exclusive {
                            to_hide.push(info.path.clone());
                        }
                    }
                    ManagerEvent::Disconnected { slot, info } => {
                        // The same controller may be back in this very poll
                        // (a quick replug, or Windows restarting the device
                        // once HidHide hid it). Its new links replaced the
                        // old ones already and must stay.
                        let back = events.iter().any(|e| {
                            matches!(e, ManagerEvent::Connected { info: i, .. }
                                if i.identity() == info.identity())
                        });
                        if !back {
                            self.shared.pads.lock().unwrap().remove(info.identity());
                            gone.push((*slot, info.identity().to_string()));
                        }
                    }
                    // A controller's other connection (cable + Bluetooth):
                    // games must not see it either.
                    ManagerEvent::Duplicate { info } if exclusive => {
                        to_hide.push(info.path.clone());
                    }
                    _ => {}
                }
            }
            self.publish_roster(&manager);
            events
        };
        self.change_hiding(to_hide, true, false);
        let notices = self.announce_disconnections(&gone, &before);
        (events, notices)
    }

    /// The other players' controllers flash in the color of each player whose
    /// controller dropped, unless it was switched off on purpose.
    fn announce_disconnections(&self, gone: &[(u8, String)], before: &Roster) -> Vec<Notice> {
        let mut notices = Vec::new();
        if gone.is_empty() {
            return notices;
        }
        let now = Instant::now();
        let mut switched_off = self.shared.switched_off.lock().unwrap();
        switched_off.retain(|_, t| now.duration_since(*t) < Duration::from_secs(20));
        let settings = self.shared.settings.lock().unwrap();
        if !settings.notifications.disconnect {
            return notices;
        }
        let mut pads = self.shared.pads.lock().unwrap();
        for (slot, identity) in gone {
            if switched_off.remove(identity).is_some() {
                continue;
            }
            let old = before.iter().find(|(_, c)| c.info.identity() == identity);
            let name = settings
                .controller_names
                .get(identity)
                .cloned()
                .or_else(|| old.map(|(_, c)| c.info.model.display_name().to_string()))
                .unwrap_or_default();
            // Its light just before, if it was on; else its slot's color.
            let lit = old
                .map(|(_, c)| c.output().lightbar)
                .filter(|c| *c != Rgb::BLACK);
            let color = lit.unwrap_or_else(|| slot_color(*slot));
            for links in pads.values_mut() {
                links.signal = Some(Signal {
                    kind: SignalKind::Disconnected,
                    color,
                    started: now,
                    rumble: settings.notifications.vibrate,
                });
            }
            notices.push(Notice {
                kind: NoticeKind::Disconnected,
                slot: *slot,
                name,
                percent: old.map(|(_, c)| c.snapshot().battery.percent).unwrap_or(0),
            });
        }
        notices
    }

    /// Hides every connected controller that isn't hidden yet. `force`
    /// prompts even after the user declined earlier (explicit request).
    pub fn hide_connected(&self, force: bool) {
        let paths: Vec<String> = self
            .roster()
            .iter()
            .map(|(_, c)| c.info.path.clone())
            .chain(self.shared.duplicates.lock().unwrap().iter().cloned())
            .collect();
        self.change_hiding(paths, true, force);
    }

    /// Hides controllers from games with HidHide (or shows them again), so
    /// games don't see both the PlayStation controller and the virtual Xbox
    /// one. HidHide needs administrator rights, so this runs an elevated
    /// helper (UAC prompt) in the background, and only for controllers whose
    /// state actually changes: HidHide remembers hidden devices.
    fn change_hiding(&self, paths: Vec<String>, hide: bool, force: bool) {
        if self.demo || !hidhide::is_installed() {
            return;
        }
        // An explicit request applies again even to devices we think are
        // hidden: HidHide's configuration may have been changed elsewhere.
        let paths: Vec<String> = {
            let settings = self.shared.settings.lock().unwrap();
            paths
                .into_iter()
                .filter(|p| force || settings.hidden_devices.contains(p) != hide)
                .collect()
        };
        if paths.is_empty() {
            return;
        }
        {
            let mut h = self.shared.hiding.lock().unwrap();
            if h.busy || (h.blocked && !force) {
                return;
            }
            h.busy = true;
            h.blocked = false;
        }
        let shared = self.shared.clone();
        let settings_path = self.settings_path.clone();
        std::thread::spawn(move || {
            let exe = std::env::current_exe()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
            let cmds = if hide {
                hidhide::hide_commands(&exe, &paths)
            } else {
                hidhide::unhide_commands(&paths)
            };
            let result = crate::elevate::run_hidhide_elevated(&cmds);
            if result.is_ok() {
                let _saving = shared.saving.lock().unwrap();
                let mut next = shared.settings.lock().unwrap().clone();
                for p in &paths {
                    if hide {
                        next.hidden_devices.insert(p.clone());
                    } else {
                        next.hidden_devices.remove(p);
                    }
                }
                // HidHide did change, whether or not the file can be saved.
                let _ = next.save(&settings_path);
                *shared.settings.lock().unwrap() = next;
            }
            let mut h = shared.hiding.lock().unwrap();
            h.busy = false;
            h.blocked = result.is_err();
            h.recheck = result.is_ok() && hide;
            *shared.hidhide_error.lock().unwrap() = result.err().map(|e| e.to_string());
        });
    }

    pub fn hidhide_error(&self) -> Option<String> {
        self.shared.hidhide_error.lock().unwrap().clone()
    }

    /// Follows the program in the foreground: the profile of its game (with
    /// automatic switching on) and the game itself, which the `auto`
    /// vibrations follow. Returns whether the game changed.
    fn check_foreground(&self) -> bool {
        let exe = crate::foreground::foreground_executable();
        let matched = exe.as_deref().and_then(|exe| {
            let settings = self.shared.settings.lock().unwrap();
            if !settings.auto_profile_switch {
                return None;
            }
            dualbridge_core::profile::profile_for_game(&settings.profiles, exe)
                .map(|p| p.name.clone())
        });
        let profile_changed = {
            let mut game = self.shared.game_profile.lock().unwrap();
            let changed = *game != matched;
            *game = matched;
            changed
        };
        let game_changed = self.follow_game(exe.as_deref());
        if profile_changed && !game_changed {
            self.apply_profiles();
        }
        game_changed
    }

    /// Follows the game in front (the `auto` vibrations follow it). A
    /// program never seen is looked at on a thread of its own, and followed
    /// once known (a second later). Applies the profiles and returns `true`
    /// when the game changed.
    fn follow_game(&self, exe: Option<&str>) -> bool {
        let followed = {
            let mut games = self.shared.games.lock().unwrap();
            match exe {
                // DualBridge itself, being set up: the game stays the one
                // just played, so its vibrations can be tried right away.
                Some(exe) if is_own_executable(exe) => {
                    games.step_aside();
                    crate::games::Followed::default()
                }
                exe => games.follow(exe, crate::games::unix_now()),
            }
        };
        if let Some(exe) = followed.identify {
            self.identify_later(exe);
        }
        if followed.changed {
            self.apply_profiles();
        }
        followed.changed
    }

    /// Looks at a program never seen, on a thread of its own: it reads
    /// files (its version information, the Steam library it comes from).
    fn identify_later(&self, exe: String) {
        let shared = self.shared.clone();
        let looked = exe.clone();
        let spawned = std::thread::Builder::new()
            .name("dualbridge-games".into())
            .spawn(move || {
                // A file that breaks the parser makes it "not a game", it
                // does not stop the looking.
                let guess = std::panic::catch_unwind(|| crate::games::identify(&exe))
                    .ok()
                    .flatten();
                shared.games.lock().unwrap().identified(&exe, guess);
            });
        if spawned.is_err() {
            // Not looked at: not a game for now, rather than asked again
            // every second.
            self.shared.games.lock().unwrap().identified(&looked, None);
        }
    }

    /// Hands what the controllers did since the last call to the game in
    /// front, and fits its `auto` vibrations to it now and then (applied
    /// at once). Returns whether they changed.
    fn learn(&self, now: Instant) -> bool {
        let mut play = UsageStats::default();
        for links in self.shared.pads.lock().unwrap().values() {
            play.add(&std::mem::take(&mut *links.usage.lock().unwrap()));
        }
        // Learning only serves the smart vibrations.
        if NO_VIBRATION {
            return false;
        }
        let changed = {
            let mut games = self.shared.games.lock().unwrap();
            games.add_play(&play);
            games.fit(now)
        };
        if changed {
            self.apply_profiles();
        }
        changed
    }

    /// Saves the games played, if they changed (a small file).
    fn save_games(&self) {
        let _saving = self.shared.games_saving.lock().unwrap();
        let json = {
            let mut games = self.shared.games.lock().unwrap();
            if !std::mem::take(&mut games.dirty) {
                return;
            }
            games.library.to_json()
        };
        if crate::games::write(&games_path(&self.settings_path), &json).is_err() {
            // Tried again later.
            self.shared.games.lock().unwrap().dirty = true;
        }
    }

    /// The game being played, as the UI shows it.
    pub fn game(&self) -> Option<GameView> {
        self.shared.games.lock().unwrap().current_view()
    }

    /// Every game played, the one being played first.
    pub fn games(&self) -> Vec<GameView> {
        self.shared.games.lock().unwrap().list()
    }

    /// Changes a game (the player's choice of style, learning over, or
    /// forgotten), then applies and saves it.
    fn change_game(
        &self,
        f: impl FnOnce(&mut Games) -> Result<bool, String>,
    ) -> Result<(), String> {
        let changed = f(&mut self.shared.games.lock().unwrap())?;
        if changed {
            self.apply_profiles();
        }
        self.save_games();
        Ok(())
    }

    /// The style a game's vibrations follow: a ready-made one, off, or
    /// `None` for its genre's.
    pub fn set_game_style(&self, key: &str, style: Option<HapticStyle>) -> Result<(), String> {
        self.change_game(|g| g.choose(key, style))
    }

    /// Learns how a game is played from scratch.
    pub fn relearn_game(&self, key: &str) -> Result<(), String> {
        self.change_game(|g| g.relearn(key))
    }

    /// Forgets a game (looked at again if it is still in front).
    pub fn forget_game(&self, key: &str) -> Result<(), String> {
        self.change_game(|g| g.forget(key))
    }

    /// Updates the list of conflicting programs; `true` if it changed.
    fn check_conflicts(&self) -> bool {
        if self.demo {
            return false;
        }
        let found = dualbridge_virtual::conflicts::running();
        let mut current = self.shared.conflicts.lock().unwrap();
        let changed = *current != found;
        *current = found;
        changed
    }

    pub fn conflicts(&self) -> Vec<&'static str> {
        self.shared.conflicts.lock().unwrap().clone()
    }

    /// Renders and sends every controller's lighting, and starts battery
    /// alerts. Also finds wireless controllers idle for longer than the
    /// automatic switch-off delay.
    fn render_lighting(&self, now: Instant) -> LightTick {
        let mut tick = LightTick::default();
        let time_ms = now.saturating_duration_since(self.started).as_millis() as u64;
        let roster = self.roster();
        let settings = self.shared.settings.lock().unwrap();
        let game = self.shared.game_profile.lock().unwrap().clone();
        let mut pads = self.shared.pads.lock().unwrap();
        for (slot, c) in roster.iter() {
            let slot = *slot;
            let snapshot = c.snapshot();
            let Some(links) = pads.get_mut(c.info.identity()) else {
                continue;
            };
            // Each press of the mute button toggles the mic LED state. The
            // presses are counted by the input thread, so none is missed.
            let presses = links.events.mute_presses.load(Ordering::Relaxed);
            if presses.wrapping_sub(links.mute_seen) % 2 == 1 {
                links.mic_muted = !links.mic_muted;
            }
            links.mute_seen = presses;

            // The player switched the touchpad mouse with PS + touchpad
            // click: confirm on the controller, and remember it.
            let toggles = links.mouse.toggles.load(Ordering::Relaxed);
            if toggles != links.mouse_toggles_seen {
                links.mouse_toggles_seen = toggles;
                let on = links.mouse.on.load(Ordering::Relaxed);
                links.signal = Some(Signal {
                    kind: if on {
                        SignalKind::MouseOn
                    } else {
                        SignalKind::MouseOff
                    },
                    color: Rgb::WHITE,
                    started: now,
                    rumble: settings.notifications.vibrate,
                });
                tick.mouse_changes.push((c.info.identity().to_string(), on));
            }

            if is_touched(&snapshot) {
                links.last_active = now;
            }
            let idle_off = Duration::from_secs(settings.idle_off_minutes as u64 * 60);
            if settings.idle_off_minutes > 0
                && c.info.transport == Transport::Bluetooth
                && now - links.last_active >= idle_off
            {
                tick.idle.push(slot);
                // Don't retry every tick if it can't be switched off.
                links.last_active = now;
            }

            if snapshot.full {
                if let Some(n) = battery_alert(links, &snapshot.battery, &settings, slot, now) {
                    let name = settings
                        .controller_names
                        .get(c.info.identity())
                        .cloned()
                        .unwrap_or_else(|| c.info.model.display_name().to_string());
                    tick.notices.push(Notice { name, ..n });
                }
            }

            let profile = settings.profile_for(c.info.identity(), game.as_deref());
            // Until the first full report the battery level is unknown:
            // don't show a low-battery warning for it.
            let battery = if snapshot.full {
                snapshot.battery
            } else {
                Battery {
                    percent: 100,
                    ..snapshot.battery
                }
            };
            // In party mode the controller shows its team's color, even with
            // the battery saver on: telling teams apart is the point.
            let team = settings.party.color_of(c.info.identity());
            let ctx = LightingContext {
                time_ms,
                slot,
                battery,
                mic_muted: links.mic_muted,
                team,
            };
            let lighting = settings.lighting_for(c.info.identity(), game.as_deref());
            let mut frame = lighting.render(&ctx);
            if settings.battery_saver {
                if team.is_none() {
                    frame.lightbar = Rgb::BLACK;
                }
                frame.player_led_brightness = PlayerLedBrightness::Low;
            }
            // A signal (team reveal, victory...) plays over the lighting.
            // Controllers without a lightbar (Switch Pro) flash their player
            // LEDs instead.
            let mut signal_rumble = 0;
            if let Some(sig) = links.signal {
                let t = now.saturating_duration_since(sig.started);
                if t < sig.kind.length() {
                    let ms = t.as_millis() as u64;
                    if let Some(light) = sig.kind.light(sig.color, ms) {
                        frame.lightbar = light;
                        frame.player_leds = if light == Rgb::BLACK {
                            PlayerLeds::OFF
                        } else {
                            PlayerLeds::ALL
                        };
                    }
                    if sig.rumble {
                        signal_rumble = sig.kind.rumble(ms);
                    }
                } else {
                    links.signal = None;
                }
            }
            if signal_rumble != links.signal_rumble {
                links.signal_rumble = signal_rumble;
                links.rumble.set_signal(signal_rumble, signal_rumble);
            }
            let identifying = links.identify_until.is_some_and(|t| now < t);
            if identifying {
                frame.lightbar = if (time_ms / 120).is_multiple_of(2) {
                    Rgb::WHITE
                } else {
                    Rgb::BLACK
                };
                // Controllers without a lightbar (Switch Pro) blink their
                // player LEDs instead; slower, as each change is a command.
                frame.player_leds = if (time_ms / 250).is_multiple_of(2) {
                    PlayerLeds::ALL
                } else {
                    PlayerLeds::OFF
                };
            } else if links.identify_until.take().is_some() {
                links
                    .rumble
                    .set_signal(links.signal_rumble, links.signal_rumble);
            }
            let dualsense = c.info.model.is_dualsense();
            c.update_output(|o| {
                o.lightbar = frame.lightbar;
                o.player_leds = frame.player_leds;
                o.player_led_brightness = frame.player_led_brightness;
                o.mic_led = frame.mic_led;
                if dualsense {
                    o.left_trigger = allowed_trigger(profile.left_trigger);
                    o.right_trigger = allowed_trigger(profile.right_trigger);
                }
            });
        }
        tick
    }

    /// Pushes the current profiles to every connected controller.
    pub fn apply_profiles(&self) {
        let settings = self.shared.settings.lock().unwrap();
        let game = self.shared.game_profile.lock().unwrap().clone();
        let effects = self.shared.current_effects();
        let pads = self.shared.pads.lock().unwrap();
        for (identity, links) in pads.iter() {
            let p = settings.profile_for(identity, game.as_deref());
            links
                .mapper
                .set(p.mapping.compile(), p.haptics.compile(effects.as_ref()));
            links.rumble.set_profile(p);
            links.mouse.set(
                settings.touch_mouse.contains(identity),
                settings.touch_mouse_speed,
            );
        }
    }

    /// Makes a controller's touchpad move the mouse, or be a button again.
    pub fn set_touch_mouse(&self, identity: &str, on: bool) -> Result<(), String> {
        self.save_touch_mice(vec![(identity.to_string(), on)])
    }

    fn save_touch_mice(&self, changes: Vec<(String, bool)>) -> Result<(), String> {
        self.update_settings(|s| {
            for (identity, on) in changes {
                if on {
                    s.touch_mouse.insert(identity);
                } else {
                    s.touch_mouse.remove(&identity);
                }
            }
            Ok(())
        })
    }

    /// A controller's press counter (created on first use).
    fn counter(&self, identity: &str) -> Arc<PressCounter> {
        self.shared
            .counters
            .lock()
            .unwrap()
            .entry(identity.to_string())
            .or_default()
            .clone()
    }

    /// Counts presses of `button` (by name) on a controller, from zero;
    /// `None` stops counting.
    pub fn counter_set(&self, identity: &str, button: Option<&str>) -> Result<(), String> {
        let button = match button {
            Some(name) => {
                Some(Buttons::from_name(name).ok_or_else(|| format!("unknown button \"{name}\""))?)
            }
            None => None,
        };
        self.counter(identity).set_target(button);
        Ok(())
    }

    /// Counts the next button pressed on a controller, from zero.
    pub fn counter_capture(&self, identity: &str) {
        self.counter(identity).capture();
    }

    /// Starts a controller's count over.
    pub fn counter_reset(&self, identity: &str) {
        self.counter(identity).reset();
    }

    pub fn controllers(&self) -> Vec<ControllerView> {
        let now = Instant::now();
        let roster = self.roster();
        let settings = self.shared.settings.lock().unwrap();
        let game = self.shared.game_profile.lock().unwrap().clone();
        let pads = self.shared.pads.lock().unwrap();
        roster
            .iter()
            .map(|(slot, c)| {
                let s = c.snapshot();
                let id = c.info.identity().to_string();
                let links = pads.get(&id);
                ControllerView {
                    slot: *slot,
                    name: settings
                        .controller_names
                        .get(&id)
                        .cloned()
                        .unwrap_or_else(|| c.info.model.display_name().to_string()),
                    model: c.info.model,
                    model_name: c.info.model.display_name(),
                    transport: c.info.transport,
                    battery: s.battery,
                    lightbar: c.output().lightbar.to_hex(),
                    profile: settings.profile_for(&id, game.as_deref()).name.clone(),
                    input: InputView::new(&s, c.calibration.apply(&s.motion)),
                    latency: c.latency.stats(),
                    has_virtual: links.is_some_and(|l| l.has_virtual),
                    virtual_error: links.and_then(|l| l.virtual_error.clone()),
                    mic_muted: links.is_some_and(|l| l.mic_muted),
                    custom_lighting: settings.controller_lighting.contains_key(&id),
                    inputs: links.map_or(0, |l| l.history.written()),
                    touch_mouse: links
                        .filter(|l| l.has_mouse)
                        .map(|l| l.mouse.on.load(Ordering::Relaxed)),
                    counter: links.and_then(|l| l.counter.view(now)),
                    identity: id,
                }
            })
            .collect()
    }

    pub fn settings(&self) -> Settings {
        self.shared.settings.lock().unwrap().clone()
    }

    /// Edits the settings, saves them, and applies the result. The edit is
    /// made on a copy that is published once it is on disk: the tick thread
    /// never waits for the disk, and a failed save changes nothing.
    pub fn update_settings<T>(
        &self,
        f: impl FnOnce(&mut Settings) -> Result<T, String>,
    ) -> Result<T, String> {
        let (result, exclusive_changed, exclusive) = {
            let _saving = self.shared.saving.lock().unwrap();
            let mut next = self.shared.settings.lock().unwrap().clone();
            let before = next.exclusive_mode;
            let r = f(&mut next)?;
            next.normalize();
            next.save(&self.settings_path)
                .map_err(|e| format!("could not save settings: {e}"))?;
            let exclusive = next.exclusive_mode;
            *self.shared.settings.lock().unwrap() = next;
            (r, before != exclusive, exclusive)
        };
        self.apply_profiles();
        if exclusive_changed {
            if exclusive {
                self.hide_connected(true);
            } else {
                let hidden: Vec<String> = self
                    .shared
                    .settings
                    .lock()
                    .unwrap()
                    .hidden_devices
                    .iter()
                    .cloned()
                    .collect();
                self.change_hiding(hidden, false, true);
            }
        }
        Ok(result)
    }

    pub fn active_game_profile(&self) -> Option<String> {
        self.shared.game_profile.lock().unwrap().clone()
    }

    pub fn virtual_status(&self) -> BackendStatus {
        let status = self.shared.virtual_backend.lock().unwrap().status();
        *self.shared.virtual_status.lock().unwrap() = status;
        status
    }

    pub fn swap_slots(&self, a: u8, b: u8) -> bool {
        let mut manager = self.manager.lock().unwrap();
        let ok = manager.swap_slots(a, b);
        self.publish_roster(&manager);
        ok
    }

    /// Blinks the lightbar and rumbles briefly so the user can tell which
    /// physical controller is in a slot.
    pub fn identify(&self, slot: u8) -> bool {
        let Some(c) = self.controller(slot) else {
            return false;
        };
        if let Some(links) = self.shared.pads.lock().unwrap().get_mut(c.info.identity()) {
            links.rumble.set_signal(120, 120);
            links.identify_until = Some(Instant::now() + Duration::from_millis(1200));
        }
        true
    }

    /// Switches a controller off. PlayStation controllers turn off when their
    /// Bluetooth link is dropped; the Switch Pro Controller gets its own
    /// "power off" command. A controller on a USB cable is powered by it and
    /// can't be switched off. It then disappears like any disconnected one.
    pub fn power_off(&self, slot: u8) -> Result<(), PowerOffError> {
        let c = self.controller(slot).ok_or(PowerOffError::NotFound)?;
        if c.info.transport == Transport::Usb {
            return Err(PowerOffError::Usb);
        }
        if c.info.model.is_switch() {
            c.update_output(|o| o.power_off = true);
        } else {
            let mac = c.info.serial.as_deref().unwrap_or_default();
            bluetooth::disconnect(mac).map_err(|e| match e {
                bluetooth::PowerOffError::Unsupported => PowerOffError::Unsupported,
                e => PowerOffError::Failed(e.to_string()),
            })?;
        }
        // Switched off on purpose: its disconnection is not announced.
        self.shared
            .switched_off
            .lock()
            .unwrap()
            .insert(c.info.identity().to_string(), Instant::now());
        Ok(())
    }

    /// Switches every wireless controller off; returns how many.
    pub fn power_off_all(&self) -> usize {
        self.roster()
            .iter()
            .filter(|(slot, _)| self.power_off(*slot).is_ok())
            .count()
    }

    /// A controller's last inputs, for the fighting-game input display.
    pub fn input_history(&self, identity: &str) -> Option<HistoryView> {
        let pads = self.shared.pads.lock().unwrap();
        let h = &pads.get(identity)?.history;
        Some(HistoryView {
            now: h.now_ms(Instant::now()),
            entries: h.entries(),
        })
    }

    pub fn reset_latency(&self, slot: u8) {
        if let Some(c) = self.controller(slot) {
            c.latency.reset_max();
        }
    }

    /// Plays a signal on the connected controllers of the players `color`
    /// picks (it returns the signal's color for them).
    fn signal(&self, kind: SignalKind, color: impl Fn(&Settings, &str) -> Option<Rgb>) {
        let server = self.shared.phones.lock().unwrap().clone();
        let phone_ids = server.as_ref().map(|s| s.ids()).unwrap_or_default();
        let now = Instant::now();
        let phone_colors: Vec<(String, Rgb)> = {
            let settings = self.shared.settings.lock().unwrap();
            let mut pads = self.shared.pads.lock().unwrap();
            for (identity, links) in pads.iter_mut() {
                if let Some(color) = color(&settings, identity) {
                    links.signal = Some(Signal {
                        kind,
                        color,
                        started: now,
                        rumble: true,
                    });
                }
            }
            phone_ids
                .into_iter()
                .filter_map(|id| color(&settings, &id).map(|c| (id, c)))
                .collect()
        };
        // Phones flash their screen and vibrate.
        let page_kind = match kind {
            SignalKind::Reveal => "reveal",
            SignalKind::Victory => "victory",
            _ => return,
        };
        if let Some(server) = server {
            for (id, c) in phone_colors {
                server.signal(&id, page_kind, c.to_hex());
            }
        }
    }

    /// Every player connected now, by identity: controllers, then phones.
    fn players(&self) -> Vec<String> {
        let mut players: Vec<String> = self
            .roster()
            .iter()
            .map(|(_, c)| c.info.identity().to_string())
            .collect();
        if let Some(server) = self.shared.phones.lock().unwrap().as_ref() {
            players.extend(server.ids());
        }
        players
    }

    /// Lets phones join (a web page on the local network).
    pub fn phones_start(&self) -> Result<PhonesView, String> {
        {
            let mut phones = self.shared.phones.lock().unwrap();
            if phones.is_none() {
                let host = Arc::new(PhoneLink(self.shared.clone()));
                let server = PhoneServer::start(host)
                    .map_err(|e| format!("could not listen on the network: {e}"))?;
                *phones = Some(Arc::new(server));
            }
        }
        self.shared.phones_changed.store(true, Ordering::Release);
        Ok(self.phones_view())
    }

    /// Stops accepting phones; those playing are let go.
    pub fn phones_stop(&self) -> PhonesView {
        if let Some(server) = self.shared.phones.lock().unwrap().take() {
            server.stop();
        }
        self.shared.phones_changed.store(true, Ordering::Release);
        self.phones_view()
    }

    pub fn phones_view(&self) -> PhonesView {
        let server = self.shared.phones.lock().unwrap().clone();
        match server {
            Some(s) => PhonesView {
                running: true,
                qr: phones::qr_svg(&s.url),
                url: Some(s.url.clone()),
                phones: s.phones(),
                max: phones::MAX_PHONES,
            },
            None => PhonesView {
                running: false,
                url: None,
                qr: None,
                phones: Vec::new(),
                max: phones::MAX_PHONES,
            },
        }
    }

    /// Sends a phone away.
    pub fn phone_kick(&self, id: &str) -> bool {
        let server = self.shared.phones.lock().unwrap().clone();
        server.is_some_and(|s| s.kick(id))
    }

    /// Splits the connected players into teams at random, turns party mode
    /// on and shows everyone their team on their controller.
    pub fn party_shuffle(&self) -> Result<(), String> {
        let players = self.players();
        let seed = party::random_seed();
        self.update_settings(|s| {
            s.party.shuffle(&players, seed);
            s.party.enabled = true;
            Ok(())
        })?;
        self.party_reveal();
        Ok(())
    }

    /// Flashes every player's controller in their team's color.
    pub fn party_reveal(&self) {
        self.signal(SignalKind::Reveal, |s, id| {
            s.party.team_of(id).map(|t| s.party.teams[t].color)
        });
    }

    /// One more win for a team: its players' controllers celebrate.
    pub fn party_win(&self, team: usize) -> Result<(), String> {
        self.update_settings(|s| {
            let t = s.party.teams.get_mut(team).ok_or("unknown team")?;
            t.wins = t.wins.saturating_add(1);
            Ok(())
        })?;
        self.signal(SignalKind::Victory, |s, id| {
            (s.party.team_of(id) == Some(team)).then_some(s.party.teams[team].color)
        });
        Ok(())
    }

    /// Stops every controller (unplugging the virtual pads) and the engine
    /// threads; nothing reconnects afterwards. Hidden controllers stay
    /// hidden: showing them again would need another UAC prompt every time
    /// DualBridge closes. Turning exclusive mode off makes them visible
    /// again.
    pub fn shutdown(&self) {
        self.shared.stopping.store(true, Ordering::Release);
        if let Some(server) = self.shared.phones.lock().unwrap().take() {
            server.stop();
        }
        let mut manager = self.manager.lock().unwrap();
        manager.shutdown();
        self.publish_roster(&manager);
        drop(manager);
        self.save_games();
    }
}

impl EngineShared {
    /// The `auto` effects of the game being played.
    fn current_effects(&self) -> Option<haptics::AutoEffects> {
        let games = self.games.lock().unwrap();
        games.current.as_ref().map(|g| g.effects)
    }

    /// Called by the manager (engine thread) when a controller connects.
    fn create_controller(&self, info: &DeviceInfo) -> (Box<dyn InputSink>, OutputState) {
        let identity = info.identity().to_string();
        let mouse_link = Arc::new(MouseLink::default());
        let (profile, output) = {
            let settings = self.settings.lock().unwrap();
            let game = self.game_profile.lock().unwrap().clone();
            let p = settings.profile_for(&identity, game.as_deref()).clone();
            let out = output_for(&p, info.model);
            mouse_link.set(
                settings.touch_mouse.contains(&identity),
                settings.touch_mouse_speed,
            );
            (p, out)
        };
        let haptic_map = profile.haptics.compile(self.current_effects().as_ref());
        let usage = Arc::new(Mutex::new(UsageStats::default()));
        let cell = Arc::new(MapperCell::default());
        cell.set(profile.mapping.compile(), haptic_map);
        let rumble = Arc::new(RumbleLink::default());
        rumble.set_profile(&profile);
        let events = Arc::new(InputEvents::default());
        let history = Arc::new(InputHistory::default());
        let counter = self
            .counters
            .lock()
            .unwrap()
            .entry(identity.clone())
            .or_default()
            .clone();
        let mouse = if info.model.has_touchpad() {
            self.virtual_backend.lock().unwrap().create_mouse().ok()
        } else {
            None
        };

        let (pad, virtual_error) = match profile.virtual_kind {
            VirtualKind::None => (None, None),
            VirtualKind::Xbox360 => {
                let r = rumble.clone();
                let result = self
                    .virtual_backend
                    .lock()
                    .unwrap()
                    .create_xbox360(Box::new(move |l, s| r.rumble(l, s)));
                match result {
                    Ok(pad) => (Some(pad), None),
                    Err(e) => (None, Some(e.to_string())),
                }
            }
        };
        self.pads.lock().unwrap().insert(
            identity,
            PadLinks {
                mapper: cell.clone(),
                rumble: rumble.clone(),
                virtual_error,
                has_virtual: pad.is_some(),
                mic_muted: false,
                events: events.clone(),
                mute_seen: 0,
                identify_until: None,
                signal: None,
                signal_rumble: 0,
                battery_alerts: 0,
                last_charging: None,
                history: history.clone(),
                last_active: Instant::now(),
                mouse: mouse_link.clone(),
                has_mouse: mouse.is_some(),
                mouse_toggles_seen: 0,
                counter: counter.clone(),
                usage: usage.clone(),
            },
        );
        let sink = PadSink {
            version: cell.version.load(Ordering::Acquire),
            mapper: profile.mapping.compile(),
            cell,
            pad,
            last: None,
            ps: PsTap::default(),
            events,
            mute_down: false,
            history,
            last_input: u64::MAX,
            counter_input: counter.input(),
            counter,
            mouse,
            mouse_link,
            touch: TouchMouse::default(),
            pad_click: false,
            shortcut_click: false,
            haptic_map,
            haptics: ActionHaptics::new(),
            rumble,
            action_sent: 0,
            action_pending: false,
            recorder: UsageRecorder::new(),
            usage,
            usage_handed: Instant::now(),
        };
        (Box::new(sink), output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dualbridge_hid::mock::MockBackend;
    use dualbridge_virtual::mock::MockVirtualBackend;

    fn engine() -> (Arc<Engine>, MockBackend, MockVirtualBackend, PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "dualbridge-engine-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let hid = MockBackend::default();
        let virt = MockVirtualBackend::default();
        let e = Engine::new(
            Box::new(hid.clone()),
            Box::new(virt.clone()),
            dir.join("settings.json"),
            false,
        );
        (e, hid, virt, dir)
    }

    fn wait_until(mut f: impl FnMut() -> bool) {
        let start = Instant::now();
        while !f() {
            assert!(start.elapsed() < Duration::from_secs(5), "timed out");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Brings a game to the front, and waits until it is known.
    fn play(e: &Engine, exe: &str) {
        wait_until(|| {
            e.follow_game(Some(exe));
            e.game().is_some()
        });
    }

    #[test]
    fn battery_saver_and_idle_switch_off() {
        let (e, hid, _virt, dir) = engine();
        hid.add(Model::DualShock4, Transport::Bluetooth, "bt");
        hid.add(Model::DualSense, Transport::Usb, "usb");
        e.poll_once();
        let start = Instant::now();

        // Battery saver turns the lightbars off.
        e.update_settings(|s| {
            s.battery_saver = true;
            Ok(())
        })
        .unwrap();
        assert!(e.render_lighting(start).idle.is_empty());
        let usb = e.controller(2).unwrap();
        assert_eq!(usb.output().lightbar, Rgb::BLACK);

        // Idle switch-off: only wireless controllers, only once the delay
        // has passed, and not again on the next tick.
        e.update_settings(|s| {
            s.idle_off_minutes = 10;
            Ok(())
        })
        .unwrap();
        assert!(e
            .render_lighting(start + Duration::from_secs(9 * 60))
            .idle
            .is_empty());
        let later = start + Duration::from_secs(10 * 60 + 1);
        assert_eq!(e.render_lighting(later).idle, vec![1]);
        assert!(e.render_lighting(later).idle.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn touched_detection() {
        let mut s = ControllerState::default();
        assert!(!is_touched(&s));
        s.left_stick.x = 140; // resting noise
        s.r2 = 10;
        assert!(!is_touched(&s));
        s.right_stick.y = 30;
        assert!(is_touched(&s));
        s = ControllerState::default();
        s.buttons = Buttons::CROSS;
        assert!(is_touched(&s));
    }

    #[test]
    fn power_off() {
        let (e, hid, _virt, dir) = engine();
        hid.add(Model::DualSense, Transport::Usb, "usb");
        let pro = hid.add(Model::SwitchPro, Transport::Bluetooth, "pro");
        e.poll_once();
        // A cable powers the controller: it can't be switched off.
        assert_eq!(e.power_off(1), Err(PowerOffError::Usb));
        assert_eq!(e.power_off(9), Err(PowerOffError::NotFound));
        // The Pro Controller gets its "power off" subcommand.
        assert_eq!(e.power_off(2), Ok(()));
        wait_until(|| {
            pro.written()
                .iter()
                .any(|w| w[0] == 0x01 && w[10] == 0x06 && w[11] == 0x00)
        });
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn controller_drives_virtual_pad_and_rumble() {
        let (e, hid, virt, dir) = engine();
        let pad = hid.add(Model::DualSense, Transport::Usb, "p1");
        // Poll without a Tauri app: call the hotplug step directly.
        let events = e.poll_once();
        assert_eq!(events.len(), 1);

        let mut r = [0u8; 64];
        r[0] = 0x01;
        r[1 + 7] = 0x20 | 0x08; // cross, D-pad neutral
        r[1 + 52] = 8; // battery ~85 %
        pad.push_report(&r);
        let vpads = virt.pads();
        assert_eq!(vpads.len(), 1);
        wait_until(|| vpads[0].last().is_some());
        assert_eq!(vpads[0].last().unwrap().buttons, 0x1000);

        // Game rumble reaches the controller's output reports.
        vpads[0].game_rumble(200, 100);
        let written = pad.wait_written(2, Duration::from_secs(5));
        let last = written.last().unwrap();
        assert_eq!((last[1 + 3], last[1 + 2]), (200, 100));

        // Lighting: the default profile shows slot 1's color.
        e.render_lighting(Instant::now());
        let views = e.controllers();
        assert_eq!(views[0].lightbar, "#0040FF");
        assert_eq!(views[0].profile, "Default");
        assert!(views[0].has_virtual);
        assert!(!views[0].custom_lighting);

        // A controller's own lighting wins over its profile's.
        e.update_settings(|s| {
            s.controller_lighting.insert(
                "p1".into(),
                dualbridge_core::lighting::LightingConfig {
                    effect: dualbridge_core::lighting::Effect::Static {
                        color: Rgb::new(10, 20, 30),
                    },
                    ..Default::default()
                },
            );
            Ok(())
        })
        .unwrap();
        e.render_lighting(Instant::now());
        let views = e.controllers();
        assert_eq!(views[0].lightbar, "#0A141E");
        assert!(views[0].custom_lighting);

        // Remapping takes effect without reconnecting.
        e.update_settings(|s| {
            s.profiles[0]
                .mapping
                .buttons
                .push(("cross".into(), dualbridge_core::mapping::ButtonTarget::B));
            Ok(())
        })
        .unwrap();
        r[1 + 7] = 0x08;
        pad.push_report(&r);
        r[1 + 7] = 0x20 | 0x08;
        pad.push_report(&r);
        wait_until(|| vpads[0].last().unwrap().buttons == 0x2000);
        e.shutdown();
        assert!(vpads[0].is_unplugged());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn ps_long_press_is_not_forwarded() {
        let mut tap = PsTap::default();
        let t0 = Instant::now();
        let ms = |n| t0 + Duration::from_millis(n);
        // Short press: nothing while held, a short tap on release.
        assert!(!tap.filter(true, ms(0)));
        assert!(!tap.filter(true, ms(100)));
        assert!(tap.filter(false, ms(150)));
        assert!(tap.filter(false, ms(200)));
        assert!(!tap.filter(false, ms(300)));
        // Long press (switching the controller off): never forwarded.
        assert!(!tap.filter(true, ms(1000)));
        assert!(!tap.filter(true, ms(5000)));
        assert!(!tap.filter(false, ms(11000)));
        assert!(!tap.filter(false, ms(11050)));
    }

    /// A DualSense USB report with nothing pressed, or just the mute button.
    fn dualsense_report(mute: bool) -> [u8; 64] {
        let mut r = [0u8; 64];
        r[0] = 0x01;
        r[1 + 7] = 0x08; // D-pad neutral
        r[1 + 9] = if mute { 0x04 } else { 0 };
        r
    }

    #[test]
    fn quick_mute_tap_is_not_missed() {
        let (e, hid, _virt, dir) = engine();
        let pad = hid.add(Model::DualSense, Transport::Usb, "p1");
        e.poll_once();
        let c = e.controller(1).unwrap();
        let reports = || c.latency.stats().reports;

        // Pressed and released between two engine ticks.
        pad.push_report(&dualsense_report(true));
        pad.push_report(&dualsense_report(false));
        wait_until(|| reports() >= 2);
        e.render_lighting(Instant::now());
        assert!(e.controllers()[0].mic_muted);
        // Rendering again without a new press changes nothing.
        e.render_lighting(Instant::now());
        assert!(e.controllers()[0].mic_muted);

        // A second tap switches it back; a held button counts once.
        pad.push_report(&dualsense_report(true));
        pad.push_report(&dualsense_report(true));
        pad.push_report(&dualsense_report(false));
        wait_until(|| reports() >= 5);
        e.render_lighting(Instant::now());
        assert!(!e.controllers()[0].mic_muted);
        e.shutdown();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn roster_follows_hotplug_and_swaps() {
        let (e, hid, _virt, dir) = engine();
        assert!(e.controllers().is_empty());
        let a = hid.add(Model::DualSense, Transport::Usb, "a");
        hid.add(Model::DualShock4, Transport::Bluetooth, "b");
        assert_eq!(e.poll_once().len(), 2);
        let ids = |e: &Engine| -> Vec<(u8, String)> {
            e.controllers()
                .into_iter()
                .map(|c| (c.slot, c.identity))
                .collect()
        };
        assert_eq!(ids(&e), [(1, "a".to_string()), (2, "b".to_string())]);

        // A swap shows at once, without waiting for the next poll.
        assert!(e.swap_slots(1, 2));
        assert_eq!(ids(&e), [(1, "b".to_string()), (2, "a".to_string())]);
        assert!(e.identify(2));
        assert!(!e.identify(3));

        // Nothing changed: no events, same list.
        assert!(e.poll_once().is_empty());
        assert_eq!(ids(&e).len(), 2);

        a.disconnect();
        assert_eq!(e.poll_once().len(), 1);
        assert_eq!(ids(&e), [(1, "b".to_string())]);
        e.shutdown();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn reconnecting_within_one_poll_keeps_the_controller_whole() {
        let (e, hid, virt, dir) = engine();
        let pad = hid.add(Model::DualSense, Transport::Usb, "p1");
        e.poll_once();
        let first = e.controller(1).unwrap();

        // The device drops and is back before the next poll: a quick replug,
        // or Windows restarting it after HidHide hid it.
        pad.disconnect();
        wait_until(|| !first.is_connected());
        pad.reconnect();
        let events = e.poll_once();
        assert!(matches!(
            events.as_slice(),
            [
                ManagerEvent::Disconnected { .. },
                ManagerEvent::Connected { .. }
            ]
        ));

        // The new connection has everything: status, lighting and rumble.
        let c = e.controller(1).unwrap();
        assert!(!Arc::ptr_eq(&first, &c));
        let views = e.controllers();
        assert_eq!(views.len(), 1);
        assert!(views[0].has_virtual);
        e.render_lighting(Instant::now());
        assert_eq!(e.controllers()[0].lightbar, "#0040FF");
        let vpads = virt.pads();
        vpads.last().unwrap().game_rumble(90, 30);
        wait_until(|| c.output().rumble_strong == 90);
        e.shutdown();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn unusable_controller_gets_no_virtual_pad() {
        let (e, hid, virt, dir) = engine();
        let pad = hid.add(Model::DualSense, Transport::Usb, "p1");
        // Listed by the system but impossible to open (not ready, or
        // switched off and not gone yet).
        pad.set_max_opens(0);
        for _ in 0..6 {
            e.poll_once();
        }
        // No virtual controller came and went for it, tries included.
        assert!(virt.pads().is_empty());
        assert!(e.controllers().is_empty());
        assert!(e.shared.pads.lock().unwrap().is_empty());

        // Once it opens, it gets its virtual controller, plugged in once.
        pad.set_max_opens(usize::MAX);
        for _ in 0..6 {
            e.poll_once();
        }
        assert_eq!(virt.pads().len(), 1);
        assert_eq!(e.controllers().len(), 1);
        assert!(e.controllers()[0].has_virtual);
        e.shutdown();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn shutdown_is_final() {
        let (e, hid, virt, dir) = engine();
        hid.add(Model::DualSense, Transport::Usb, "p1");
        e.poll_once();
        assert_eq!(e.controllers().len(), 1);
        e.shutdown();
        assert!(e.controllers().is_empty());
        assert!(virt.pads()[0].is_unplugged());
        // The controller is still plugged in, but nothing reconnects it.
        assert!(e.poll_once().is_empty());
        assert!(e.controllers().is_empty());
        assert_eq!(virt.pads().len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn ui_snapshots_only_while_visible() {
        let (e, _hid, _virt, dir) = engine();
        // Started hidden (in the tray): nothing is sent.
        assert!(!e.ui_active());
        e.set_window_shown(true);
        assert!(e.ui_active());
        // Minimized or covered: the page reports itself hidden.
        e.set_page_visible(false);
        assert!(!e.ui_active());
        e.shared.ui_refresh.store(false, Ordering::Release);
        // Coming back asks for a fresh snapshot, even an empty one.
        e.set_page_visible(true);
        assert!(e.ui_active());
        assert!(e.shared.ui_refresh.load(Ordering::Acquire));
        e.set_window_shown(false);
        assert!(!e.ui_active());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn failed_save_changes_nothing() {
        let dir = std::env::temp_dir().join(format!("dualbridge-nosave-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // The settings folder cannot be created: a file is in the way.
        let blocker = dir.join("blocker");
        std::fs::write(&blocker, "x").unwrap();
        let e = Engine::new(
            Box::new(MockBackend::default()),
            Box::new(MockVirtualBackend::default()),
            blocker.join("settings.json"),
            false,
        );
        let before = e.settings();
        let result = e.update_settings(|s| {
            s.battery_saver = true;
            Ok(())
        });
        assert!(result.is_err());
        assert_eq!(e.settings(), before);
        // An edit that reports an error is not saved either.
        let result: Result<(), String> = e.update_settings(|s| {
            s.battery_saver = true;
            Err("nope".into())
        });
        assert_eq!(result, Err("nope".into()));
        assert_eq!(e.settings(), before);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn party_mode_lights_teams_and_celebrates() {
        let (e, hid, _virt, dir) = engine();
        hid.add(Model::DualSense, Transport::Usb, "a");
        hid.add(Model::DualShock4, Transport::Bluetooth, "b");
        hid.add(Model::SwitchPro, Transport::Bluetooth, "c");
        e.poll_once();
        let start = Instant::now();
        // Battery saver on: lights off outside party mode.
        e.update_settings(|s| {
            s.battery_saver = true;
            Ok(())
        })
        .unwrap();

        e.party_shuffle().unwrap();
        let settings = e.settings();
        assert!(settings.party.enabled);
        let team_of = |id: &str| settings.party.team_of(id).unwrap();
        let mut sizes = [0, 0];
        for id in ["a", "b", "c"] {
            sizes[team_of(id)] += 1;
        }
        sizes.sort();
        assert_eq!(sizes, [1, 2]);

        // The draw is revealed: three flashes of the team color, with a
        // short rumble.
        let a = e.controller(1).unwrap();
        let red_or_blue = settings.party.teams[team_of("a")].color;
        e.render_lighting(start + Duration::from_millis(50));
        assert_eq!(a.output().lightbar, red_or_blue);
        assert!(a.output().rumble_strong > 0);
        e.render_lighting(start + Duration::from_millis(400));
        assert_eq!(a.output().lightbar, Rgb::BLACK);
        assert_eq!(a.output().rumble_strong, 0);

        // Afterwards the team color stays, even with the battery saver on.
        let later = start + Duration::from_secs(3);
        e.render_lighting(later);
        assert_eq!(a.output().lightbar, red_or_blue);
        e.update_settings(|s| {
            s.party.enabled = false;
            Ok(())
        })
        .unwrap();
        e.render_lighting(later);
        assert_eq!(a.output().lightbar, Rgb::BLACK);

        // A win: the score goes up and the winners' controllers celebrate.
        let winners = team_of("a");
        e.party_win(winners).unwrap();
        assert_eq!(e.settings().party.teams[winners].wins, 1);
        assert!(e.party_win(9).is_err());
        let celebrating = |id: &str| {
            e.shared
                .pads
                .lock()
                .unwrap()
                .get(id)
                .and_then(|l| l.signal)
                .is_some_and(|s| s.kind == SignalKind::Victory)
        };
        for id in ["a", "b", "c"] {
            assert_eq!(celebrating(id), team_of(id) == winners, "{id}");
        }
        e.shutdown();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn phones_play_and_join_the_party() {
        use tungstenite::Message;
        let (e, hid, virt, dir) = engine();
        hid.add(Model::DualSense, Transport::Usb, "a");
        e.poll_once();
        assert!(!e.phones_view().running);
        let view = e.phones_start().unwrap();
        assert!(view.running && view.qr.is_some());
        let url = view.url.unwrap();
        let (port, token) = {
            let rest = url.rsplit_once(':').unwrap().1;
            let (port, query) = rest.split_once("/?k=").unwrap();
            (port.to_string(), query.to_string())
        };
        let (mut ws, _) =
            tungstenite::connect(format!("ws://127.0.0.1:{port}/ws?k={token}&id=t1&name=Tom"))
                .unwrap();
        crate::phones::tests::fail_instead_of_hanging(&ws);
        let mut next = || loop {
            if let Message::Text(t) = ws.read().unwrap() {
                break serde_json::from_str::<serde_json::Value>(&t).unwrap();
            }
        };

        // Its own virtual controller, and a color of its own.
        let hello = next();
        assert_eq!(hello["t"], "hello");
        assert_eq!(hello["virtual"], true);
        assert_eq!(hello["color"], slot_color(8).to_hex());
        assert_eq!(virt.pads().len(), 2);
        let phones = e.phones_view().phones;
        assert_eq!(
            (phones[0].id.as_str(), phones[0].name.as_str()),
            ("phone-t1", "Tom")
        );

        // The draw puts it in a team: its screen flashes the team color.
        e.party_shuffle().unwrap();
        let settings = e.settings();
        let team = settings.party.team_of("phone-t1").expect("the phone plays");
        let color = settings.party.teams[team].color.to_hex();
        let mut saw = (false, false);
        while saw != (true, true) {
            let m = next();
            match m["t"].as_str() {
                Some("signal") => {
                    assert_eq!(
                        (m["kind"].as_str(), m["color"].as_str()),
                        (Some("reveal"), Some(color.as_str()))
                    );
                    saw.0 = true;
                }
                Some("style") => {
                    assert_eq!(m["color"].as_str(), Some(color.as_str()));
                    // Unnamed teams are called after their color.
                    assert_eq!(m["team"], serde_json::Value::Null);
                    assert_eq!(m["teamColor"].as_str(), settings.party.color_word(team));
                    assert_eq!(m["teamNumber"].as_u64(), Some(team as u64 + 1));
                    saw.1 = true;
                }
                _ => {}
            }
        }

        // No more phones: it is told, and its controller is unplugged.
        assert!(!e.phones_stop().running);
        assert_eq!(next()["t"], "bye");
        wait_until(|| virt.pads()[1].is_unplugged());
        e.shutdown();
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A DualSense USB report with this battery status byte (level in the
    /// low nibble, charging state in the high one).
    fn dualsense_battery(status: u8) -> [u8; 64] {
        let mut r = dualsense_report(false);
        r[1 + 52] = status;
        r
    }

    #[test]
    fn battery_alerts_flash_once_per_level() {
        let (e, hid, _virt, dir) = engine();
        let pad = hid.add(Model::DualSense, Transport::Usb, "a");
        e.poll_once();
        let c = e.controller(1).unwrap();
        let mut now = Instant::now();
        let mut tick = |status: u8, percent: u8| {
            pad.push_report(&dualsense_battery(status));
            wait_until(|| c.snapshot().battery.percent == percent);
            now += Duration::from_secs(1);
            e.render_lighting(now).notices
        };
        let kinds = |n: Vec<Notice>| n.into_iter().map(|n| n.kind).collect::<Vec<_>>();

        assert!(tick(0x02, 25).is_empty());
        // 15 %: one alert, not one per tick.
        let n = tick(0x01, 15);
        assert_eq!(kinds(n.clone()), [NoticeKind::LowBattery]);
        assert_eq!(
            (n[0].slot, n[0].percent, n[0].name.as_str()),
            (1, 15, "DualSense")
        );
        assert!(tick(0x01, 15).is_empty());
        // It flashes and vibrates.
        let sig = e.shared.pads.lock().unwrap()["a"].signal.unwrap();
        assert_eq!(sig.kind, SignalKind::LowBattery);
        e.render_lighting(sig.started + Duration::from_millis(50));
        assert!(c.output().rumble_strong > 0);
        assert_ne!(c.output().lightbar, Rgb::BLACK);
        e.render_lighting(sig.started + Duration::from_millis(300));
        assert_eq!(c.output().lightbar, Rgb::BLACK);
        assert_eq!(c.output().rumble_strong, 0);

        // 5 %: the last alert.
        assert_eq!(kinds(tick(0x00, 5)), [NoticeKind::CriticalBattery]);
        assert!(tick(0x00, 5).is_empty());
        // Charging resets the alerts; done charging is announced once.
        assert!(tick(0x13, 35).is_empty());
        assert_eq!(kinds(tick(0x20, 100)), [NoticeKind::Charged]);
        assert!(tick(0x20, 100).is_empty());
        // Unplugged and low again: alerted again.
        assert_eq!(kinds(tick(0x01, 15)), [NoticeKind::LowBattery]);

        // Turned off in the settings: nothing.
        e.update_settings(|s| {
            s.notifications.low_battery = false;
            Ok(())
        })
        .unwrap();
        assert!(tick(0x13, 35).is_empty());
        assert!(tick(0x00, 5).is_empty());
        e.shutdown();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn disconnections_are_announced_unless_on_purpose() {
        let (e, hid, _virt, dir) = engine();
        hid.add(Model::DualSense, Transport::Usb, "a");
        let b = hid.add(Model::DualShock4, Transport::Bluetooth, "b");
        let pro = hid.add(Model::SwitchPro, Transport::Bluetooth, "c");
        e.poll_once();
        e.update_settings(|s| {
            s.controller_names.insert("b".into(), "Léo".into());
            Ok(())
        })
        .unwrap();
        // P2's light is on: the others will flash in its color.
        e.render_lighting(Instant::now());
        let p2_color = e.controller(2).unwrap().output().lightbar;

        b.disconnect();
        let (_, notices) = e.poll_with_notices();
        assert_eq!(notices.len(), 1);
        assert_eq!(
            (notices[0].kind, notices[0].slot, notices[0].name.as_str()),
            (NoticeKind::Disconnected, 2, "Léo")
        );
        let sig = e.shared.pads.lock().unwrap()["a"].signal.unwrap();
        assert_eq!((sig.kind, sig.color), (SignalKind::Disconnected, p2_color));

        // Switched off from the app: no announcement.
        assert_eq!(e.power_off(2), Ok(()));
        pro.disconnect();
        let (events, notices) = e.poll_with_notices();
        assert_eq!(events.len(), 1);
        assert!(notices.is_empty());
        e.shutdown();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn input_history_follows_the_controller() {
        let (e, hid, _virt, dir) = engine();
        let pad = hid.add(Model::DualSense, Transport::Usb, "a");
        e.poll_once();
        let mut r = dualsense_report(false);
        r[1..5].fill(128); // sticks centered
        pad.push_report(&r);
        r[1 + 7] = 0x20 | 0x08; // cross
        pad.push_report(&r);
        pad.push_report(&r); // same again: not a new input
        r[1 + 7] = 0x08;
        r[1] = 255; // stick right
        pad.push_report(&r);
        wait_until(|| e.controllers()[0].inputs == 3);
        let h = e.input_history("a").unwrap();
        let summary: Vec<(u8, Vec<&str>)> = h
            .entries
            .iter()
            .map(|x| (x.dir, x.buttons.clone()))
            .collect();
        assert_eq!(summary, [(5, vec![]), (5, vec!["cross"]), (6, vec![])]);
        assert!(h.now >= h.entries[2].t);
        assert!(e.input_history("nobody").is_none());
        e.shutdown();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn missing_driver_is_reported() {
        let (e, hid, virt, dir) = engine();
        virt.set_status(BackendStatus::DriverMissing);
        hid.add(Model::DualShock4, Transport::Bluetooth, "p1");
        e.poll_once();
        let views = e.controllers();
        assert!(!views[0].has_virtual);
        assert!(views[0].virtual_error.is_some());
        assert_eq!(e.virtual_status(), BackendStatus::DriverMissing);
        e.shutdown();
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A DualSense USB input report: face buttons (square 0x10, cross 0x20,
    /// circle 0x40), the PS / touchpad click byte (PS 0x01, click 0x02) and
    /// one touchpad contact.
    fn ds_report(face: u8, misc: u8, touch: Option<(u16, u16)>) -> [u8; 64] {
        let mut r = [0u8; 64];
        r[0] = 0x01;
        r[1..5].copy_from_slice(&[0x80; 4]); // sticks centered
        r[1 + 7] = face | 0x08; // D-pad neutral
        r[1 + 9] = misc;
        r[1 + 52] = 8; // battery ~85 %
        match touch {
            Some((x, y)) => {
                r[1 + 32] = 1; // contact 1, touching
                r[1 + 33] = x as u8;
                r[1 + 34] = (x >> 8) as u8 & 0x0F | (y as u8 & 0x0F) << 4;
                r[1 + 35] = (y >> 4) as u8;
            }
            None => r[1 + 32] = 0x80,
        }
        r[1 + 36] = 0x80; // no second contact
        r
    }

    #[test]
    fn smart_vibrations_answer_presses_over_the_game() {
        const SQUARE: u8 = 0x10;
        const CIRCLE: u8 = 0x40;
        let (e, hid, virt, dir) = engine();
        let pad = hid.add(Model::DualSense, Transport::Usb, "p1");
        e.poll_once();
        let c = e.controller(1).unwrap();
        let vpads = virt.pads();
        // Reports keep coming, as from a real controller, until `f` holds.
        let until = |face: u8, f: &dyn Fn(&OutputState) -> bool| {
            wait_until(|| {
                pad.push_report(&ds_report(face, 0, None));
                f(&c.output())
            })
        };

        // By default the style follows the game, and no game is recognized:
        // presses don't vibrate.
        pad.push_report(&ds_report(SQUARE, 0, None));
        wait_until(|| vpads[0].last().is_some_and(|x| x.buttons & 0x4000 != 0));
        until(0, &|_| vpads[0].last().is_some_and(|x| x.buttons == 0));
        assert_eq!(c.output().rumble_strong, 0);

        // Brawlhalla: holding the heavy attack charges it with a growing
        // hum, releasing it hits, then it stops.
        play(&e, r"C:\Games\Brawlhalla\Brawlhalla.exe");
        assert_eq!(e.game().unwrap().name, "Brawlhalla");
        until(CIRCLE, &|o| o.rumble_strong > 0);
        until(CIRCLE, &|o| o.rumble_strong > 60);
        until(0, &|o| o.rumble_strong > 130);
        until(0, &|o| o.rumble_strong == 0 && o.rumble_weak == 0);

        // Over the game's own vibration, an attack is still felt, and the
        // game's comes back after it.
        vpads[0].game_rumble(100, 0);
        until(0, &|o| o.rumble_strong == 100);
        until(SQUARE, &|o| o.rumble_strong > 170);
        until(0, &|o| o.rumble_strong == 100);

        // Weak game vibrations can be made strong enough to feel.
        e.update_settings(|s| {
            s.profiles[0].haptics.boost_game = true;
            Ok(())
        })
        .unwrap();
        until(0, &|o| o.rumble_strong > 140);
        // And action vibrations can be switched off.
        e.update_settings(|s| {
            s.profiles[0].haptics.boost_game = false;
            s.profiles[0].haptics.style = dualbridge_core::haptics::HapticStyle::Off;
            Ok(())
        })
        .unwrap();
        until(0, &|o| o.rumble_strong == 100);
        for _ in 0..20 {
            pad.push_report(&ds_report(SQUARE, 0, None));
            std::thread::sleep(Duration::from_millis(2));
            assert_eq!(c.output().rumble_strong, 100);
        }
        e.shutdown();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn learns_how_each_game_is_played() {
        use crate::games::FIT_EVERY;
        use dualbridge_core::haptics::HapticEffect;
        const CROSS: u8 = 0x20;
        const SQUARE: u8 = 0x10;
        let (e, hid, _virt, dir) = engine();
        let pad = hid.add(Model::DualSense, Transport::Usb, "p1");
        e.poll_once();
        let c = e.controller(1).unwrap();
        let neutral = ds_report(0, 0, None);
        // Reports keep coming, as from a real controller, while the engine
        // learns, until `f` holds.
        let mut later = Instant::now();
        let mut learn_until = |f: &dyn Fn() -> bool| {
            wait_until(|| {
                pad.push_report(&neutral);
                later += FIT_EVERY;
                e.learn(later);
                f()
            })
        };

        // A game never seen: its name tells its genre.
        let ninja = r"E:\Jeux\Ninja Brawl\NinjaBrawl.exe";
        play(&e, ninja);
        let game = e.game().unwrap();
        assert_eq!(game.name, "Ninja Brawl");
        assert_eq!(game.detected, Some(HapticStyle::Fighting));
        assert_eq!(game.effects.get("cross"), Some(&HapticEffect::Tap));
        assert!(!game.saved);

        // The player mashes cross: it knocks instead of ticking, and the
        // game is saved with how it is played.
        for _ in 0..12 {
            pad.push_report(&ds_report(CROSS, 0, None));
            pad.push_report(&neutral);
        }
        learn_until(&|| e.game().unwrap().effects.get("cross") == Some(&HapticEffect::Punch));
        let game = e.game().unwrap();
        assert_eq!(game.adapted, ["cross"]);
        assert!(game.saved && game.learned > 0);
        e.save_games();
        let saved = GameLibrary::load(&games_path(&e.settings_path));
        assert_eq!(saved.games[&game.key].usage.input("cross").presses, 12);

        // The player's choice: no vibrations in this game.
        e.set_game_style(&game.key, Some(HapticStyle::Off)).unwrap();
        assert!(e.game().unwrap().effects.is_empty());
        wait_until(|| {
            pad.push_report(&neutral);
            c.output().rumble_strong == 0 && c.output().rumble_weak == 0
        });
        for _ in 0..10 {
            pad.push_report(&ds_report(CROSS, 0, None));
            std::thread::sleep(Duration::from_millis(2));
            pad.push_report(&neutral);
            assert_eq!(c.output().rumble_strong, 0);
        }
        e.set_game_style(&game.key, None).unwrap();
        let learned = e.game().unwrap().learned;

        // DualBridge in front: the game stays, but what the controllers do
        // there is not how it is played.
        let own = std::env::current_exe().unwrap();
        assert!(!e.follow_game(own.to_str()));
        assert_eq!(e.game().unwrap().key, game.key);
        for _ in 0..12 {
            pad.push_report(&ds_report(SQUARE, 0, None));
            pad.push_report(&neutral);
        }
        let start = Instant::now();
        learn_until(&|| start.elapsed() > USAGE_HANDOFF * 2);
        assert_eq!(e.game().unwrap().learned, learned);

        // Not a game: nothing follows it.
        assert!(e.follow_game(Some(r"C:\Program Files\Mozilla Firefox\firefox.exe")));
        assert!(e.game().is_none());
        e.shutdown();

        // Known at once after a restart.
        let again = Engine::new(
            Box::new(MockBackend::default()),
            Box::new(MockVirtualBackend::default()),
            e.settings_path.clone(),
            false,
        );
        assert!(again.follow_game(Some(ninja)));
        assert_eq!(again.game().unwrap().learned, learned);
        assert_eq!(again.games()[0].name, "Ninja Brawl");
        again.shutdown();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_touchpad_moves_the_mouse() {
        use dualbridge_core::mapping::xbutton::{BACK, GUIDE};
        use dualbridge_core::touchpad::LEFT;
        let (e, hid, virt, dir) = engine();
        let pad = hid.add(Model::DualSense, Transport::Usb, "p1");
        e.poll_once();
        let mouse = virt.mouse();
        let vpads = virt.pads();

        // Off by default: the touchpad click is a button for games.
        assert_eq!(e.controllers()[0].touch_mouse, Some(false));
        pad.push_report(&ds_report(0, 0x02, None));
        wait_until(|| vpads[0].last().is_some_and(|x| x.buttons & BACK != 0));
        pad.push_report(&ds_report(0, 0, None));
        wait_until(|| vpads[0].last().is_some_and(|x| x.buttons == 0));

        // On: a finger moves the pointer and the click is a mouse click,
        // which games don't see.
        e.set_touch_mouse("p1", true).unwrap();
        assert!(e.settings().touch_mouse.contains("p1"));
        assert_eq!(e.controllers()[0].touch_mouse, Some(true));
        let mut x = 500;
        wait_until(|| {
            x += 10;
            pad.push_report(&ds_report(0, 0, Some((x, 400))));
            mouse.moved().0 > 0
        });
        pad.push_report(&ds_report(0, 0x02, Some((x, 400))));
        wait_until(|| mouse.reports().iter().any(|r| r.pressed & LEFT != 0));
        pad.push_report(&ds_report(0, 0, None));
        wait_until(|| mouse.reports().iter().any(|r| r.released & LEFT != 0));
        assert!(
            vpads[0]
                .updates()
                .iter()
                .rev()
                .take_while(|x| x.buttons == 0)
                .count()
                > 0
        );
        assert_eq!(vpads[0].last().unwrap().buttons & BACK, 0);

        // PS + touchpad click switches it back off from the controller; the
        // PS press is not sent to the game.
        let updates = vpads[0].updates().len();
        pad.push_report(&ds_report(0, 0x01 | 0x02, None));
        pad.push_report(&ds_report(0, 0x01, None));
        pad.push_report(&ds_report(0, 0, None));
        wait_until(|| e.controllers()[0].touch_mouse == Some(false));
        // The tick thread saves the change.
        let tick = e.render_lighting(Instant::now());
        assert_eq!(tick.mouse_changes, [("p1".to_string(), false)]);
        e.save_touch_mice(tick.mouse_changes).unwrap();
        assert!(!e.settings().touch_mouse.contains("p1"));
        assert_eq!(e.controllers()[0].touch_mouse, Some(false));
        std::thread::sleep(Duration::from_millis(150));
        assert!(vpads[0].updates()[updates..]
            .iter()
            .all(|x| x.buttons & (GUIDE | BACK) == 0));
        e.shutdown();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn counts_presses_of_one_button() {
        const CROSS: u8 = 0x20;
        const SQUARE: u8 = 0x10;
        let (e, hid, _virt, dir) = engine();
        let pad = hid.add(Model::DualSense, Transport::Usb, "p1");
        let other = hid.add(Model::DualShock4, Transport::Usb, "p2");
        e.poll_once();
        let counter = |slot: usize| e.controllers()[slot].counter.clone();
        assert!(counter(0).is_none());

        e.counter_set("p1", Some("cross")).unwrap();
        assert!(e.counter_set("p1", Some("jump")).is_err());
        // Other buttons don't count.
        pad.push_report(&ds_report(SQUARE, 0, None));
        pad.push_report(&ds_report(0, 0, None));
        for _ in 0..3 {
            pad.push_report(&ds_report(CROSS, 0, None));
            pad.push_report(&ds_report(0, 0, None));
        }
        wait_until(|| counter(0).is_some_and(|v| v.count == 3));
        let v = counter(0).unwrap();
        assert_eq!(v.button, Some("cross"));
        assert!(v.speed >= 1 && v.best >= v.speed);
        // Each controller has its own count.
        assert!(counter(1).is_none());
        let _ = other;

        // Capture: the next button pressed is the one counted, from zero.
        e.counter_capture("p1");
        assert_eq!(counter(0).unwrap().button, None);
        pad.push_report(&ds_report(0, 0, None));
        pad.push_report(&ds_report(SQUARE, 0, None));
        wait_until(|| counter(0).is_some_and(|v| v.button == Some("square")));
        assert_eq!(counter(0).unwrap().count, 0);
        pad.push_report(&ds_report(0, 0, None));
        pad.push_report(&ds_report(SQUARE, 0, None));
        wait_until(|| counter(0).is_some_and(|v| v.count == 1));
        e.counter_reset("p1");
        pad.push_report(&ds_report(0, 0, None));
        wait_until(|| counter(0).is_some_and(|v| v.count == 0 && v.button == Some("square")));
        e.counter_set("p1", None).unwrap();
        assert!(counter(0).is_none());
        e.shutdown();
        let _ = std::fs::remove_dir_all(dir);
    }
}
