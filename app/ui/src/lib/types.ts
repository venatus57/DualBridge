// Mirrors the serde types of the Rust side (dualbridge-core and the app).

export interface Rgb {
  r: number;
  g: number;
  b: number;
}

export type Effect =
  | { type: "off" }
  | { type: "slot_color" }
  | { type: "static"; color: Rgb }
  | { type: "breathing"; color: Rgb; period_ms: number; min_level: number }
  | { type: "rainbow"; period_ms: number; saturation: number }
  | { type: "color_cycle"; colors: Rgb[]; step_ms: number; smooth: boolean }
  | { type: "strobe"; color: Rgb; on_ms: number; off_ms: number }
  | { type: "battery_level"; empty: Rgb; full: Rgb };

export type EffectType = Effect["type"];

export type PlayerLedMode =
  | { type: "off" }
  | { type: "slot_number" }
  | { type: "battery" }
  | { type: "custom"; pattern: number };

export type Brightness = "high" | "medium" | "low";
export type MicLedMode = "off" | "on" | "pulse" | "show_mute";

export interface LightingConfig {
  effect: Effect;
  brightness: number;
  low_battery: { enabled: boolean; threshold: number; color: Rgb; period_ms: number };
  charging_indicator: boolean;
  offset_by_slot: boolean;
  player_leds: PlayerLedMode;
  player_led_brightness: Brightness;
  mic_led: MicLedMode;
}

export interface StickConfig {
  deadzone: number;
  outer: number;
  anti_deadzone: number;
  curve: number;
  invert_x: boolean;
  invert_y: boolean;
  /** Keyboard precision: full presses in 8 (or 4) directions only. */
  digital: boolean;
  digital_threshold: number;
  /** Degrees, 0 = 4 directions. */
  diagonal_width: number;
  /** Digital mode: press/release on movement, like rapid-trigger keyboards. */
  rapid: boolean;
  rapid_sensitivity: number;
}

export interface TriggerConfig {
  deadzone: number;
  max: number;
  curve: number;
}

export type ButtonTarget =
  | "none"
  | "a"
  | "b"
  | "x"
  | "y"
  | "left_shoulder"
  | "right_shoulder"
  | "left_trigger"
  | "right_trigger"
  | "back"
  | "start"
  | "guide"
  | "left_thumb"
  | "right_thumb"
  | "dpad_up"
  | "dpad_down"
  | "dpad_left"
  | "dpad_right";

export interface MappingConfig {
  left_stick: StickConfig;
  right_stick: StickConfig;
  l2: TriggerConfig;
  r2: TriggerConfig;
  buttons: [string, ButtonTarget][];
  swap_sticks: boolean;
}

export type TriggerEffect =
  | { mode: "off" }
  | { mode: "feedback"; position: number; strength: number }
  | { mode: "weapon"; start: number; end: number; strength: number }
  | { mode: "vibration"; position: number; amplitude: number; frequency: number }
  | { mode: "raw"; bytes: number[] };

/** What answers one input (`haptics::HapticEffect`). */
export type HapticEffect = "none" | "tap" | "punch" | "heavy" | "double" | "charge" | "burst" | "engine";

/** A set of effects for every input (`haptics::HapticStyle`). */
export type HapticStyle = "off" | "auto" | "fighting" | "shooter" | "racing" | "light" | "custom";

/** Smart vibrations: the controller answers the player's own actions (`haptics::HapticsConfig`). */
export interface HapticsConfig {
  style: HapticStyle;
  /** 0 to 1. */
  strength: number;
  /** Makes weak game vibrations strong enough to be felt. */
  boost_game: boolean;
  /** Effects of the custom style, by input name (button names and "flick"). */
  custom: Record<string, HapticEffect>;
}

/** A ready-made style and its effects (`commands::HapticPreset`). */
export interface HapticPreset {
  style: HapticStyle;
  effects: [string, HapticEffect][];
}

/** What the vibration settings offer (`commands::HapticsCatalog`). */
export interface HapticsCatalog {
  presets: HapticPreset[];
}

/** Where a game's genre comes from (`games::Source`). */
export type GameSource = "known" | "steam" | "name" | "unknown";

/** A game, as DualBridge knows it (`games::GameView`). */
export interface GameView {
  key: string;
  name: string;
  /** The executable's file name. */
  exe: string;
  /** The style its genre calls for; null when the genre is unknown. */
  detected: HapticStyle | null;
  source: GameSource;
  /** The style the player chose for it, over the detected one. */
  chosen: HapticStyle | null;
  /** How well the player's way of playing it is known, 0 to 100. */
  learned: number;
  /** The effects the "auto" style plays for it, by input name. */
  effects: Record<string, HapticEffect>;
  /** Inputs whose effect was fitted to how the player uses them. */
  adapted: string[];
  /** It is the game being played. */
  current: boolean;
  /** Played with a controller, so remembered. */
  saved: boolean;
}

/** The game being played, and every game played (`commands::GamesView`). */
export interface GamesView {
  current: GameView | null;
  games: GameView[];
}

export interface Profile {
  version: number;
  name: string;
  lighting: LightingConfig;
  mapping: MappingConfig;
  virtual_kind: "xbox360" | "none";
  rumble: boolean;
  rumble_strength: number;
  haptics: HapticsConfig;
  left_trigger: TriggerEffect;
  right_trigger: TriggerEffect;
  games: string[];
}

/** A party-mode team (`party::Team`). */
export interface Team {
  /** Empty: a default name is shown. */
  name: string;
  color: Rgb;
  wins: number;
}

/** Party mode (`party::Party`). */
export interface Party {
  enabled: boolean;
  teams: Team[];
  /** Team index of each player, by identity. */
  members: Record<string, number>;
}

/** Alerts shown on the controllers (`settings::Notifications`). */
export interface Notifications {
  low_battery: boolean;
  disconnect: boolean;
  charged: boolean;
  vibrate: boolean;
}

/** Something that happened to a controller, from the `notice` event. */
export interface Notice {
  kind: "low_battery" | "critical_battery" | "charged" | "disconnected";
  slot: number;
  name: string;
  percent: number;
}

export interface Settings {
  version: number;
  language: string | null;
  first_run_done: boolean;
  minimize_to_tray: boolean;
  start_minimized: boolean;
  autostart_configured: boolean;
  exclusive_mode: boolean;
  hidden_devices: string[];
  auto_profile_switch: boolean;
  check_updates: boolean;
  battery_saver: boolean;
  /** 0 = never. */
  idle_off_minutes: number;
  profiles: Profile[];
  assignments: Record<string, string>;
  controller_names: Record<string, string>;
  controller_lighting: Record<string, LightingConfig>;
  party: Party;
  notifications: Notifications;
  /** Controllers (identities) whose touchpad moves the mouse. */
  touch_mouse: string[];
  /** 1 is normal. */
  touch_mouse_speed: number;
}

/** Why a controller could not be switched off (from `power_off_controller`). */
export type PowerOffError =
  | { kind: "not_found" | "usb" | "unsupported" }
  | { kind: "failed"; message: string };

export type Model = "dual_shock4" | "dual_sense" | "dual_sense_edge" | "switch_pro";
export type Transport = "usb" | "bluetooth";

export interface Battery {
  percent: number;
  charging: "discharging" | "charging" | "full" | "error";
  cable: boolean;
}

export interface Touch {
  active: boolean;
  id: number;
  x: number;
  y: number;
}

export interface InputView {
  buttons: string[];
  lx: number;
  ly: number;
  rx: number;
  ry: number;
  l2: number;
  r2: number;
  touch: [Touch, Touch];
  motion: { gyro: [number, number, number]; accel: [number, number, number] };
  full: boolean;
}

export interface LatencyStats {
  last_ns: number;
  avg_ns: number;
  max_ns: number;
  reports: number;
  errors: number;
}

export interface ControllerView {
  slot: number;
  identity: string;
  name: string;
  model: Model;
  model_name: string;
  transport: Transport;
  battery: Battery;
  lightbar: string;
  profile: string;
  input: InputView;
  latency: LatencyStats;
  has_virtual: boolean;
  virtual_error: string | null;
  mic_muted: boolean;
  custom_lighting: boolean;
  /** Inputs recorded so far; grows when the history has something new. */
  inputs: number;
  /** Whether the touchpad moves the mouse; null when it can't (no touchpad, or not on this system). */
  touch_mouse: boolean | null;
  /** The press counter, when something is counted. */
  counter: CounterView | null;
}

/** A controller's press counter (`counter::CounterView`). */
export interface CounterView {
  /** The button counted; null while waiting for the player to press it. */
  button: string | null;
  count: number;
  /** Presses in the last second. */
  speed: number;
  /** Best presses per second so far. */
  best: number;
}

/** A Bluetooth controller (`pairing::BtDevice`). */
export interface BtDevice {
  address: string;
  name: string;
  model: Model | null;
  paired: boolean;
  connected: boolean;
}

/** Why pairing failed (`pairing::PairError`). */
export type PairError =
  | { kind: "unsupported" | "no_radio" | "bad_address" | "not_found" | "cancelled" }
  | { kind: "failed"; code: number };

/** One input of the history (`history::HistoryEntry`). */
export interface HistoryEntry {
  /** Start, in ms. */
  t: number;
  /** Numpad notation: 5 neutral, 6 right, 2 down... */
  dir: number;
  buttons: string[];
}

export interface HistoryView {
  /** Time now, in the same ms as the entries. */
  now: number;
  /** Oldest first. */
  entries: HistoryEntry[];
}

/** A phone playing as a controller (`phones::PhoneView`). */
export interface PhoneView {
  /** "phone-…", the same every time that phone joins: its identity in party mode. */
  id: string;
  name: string;
  /** 1-based, in order of arrival. */
  number: number;
  address: string;
  has_virtual: boolean;
  virtual_error: string | null;
}

/** Phones as controllers (`engine::PhonesView`). */
export interface PhonesView {
  /** Phones can join. */
  running: boolean;
  /** The link a phone opens. */
  url: string | null;
  /** An SVG QR code of that link. */
  qr: string | null;
  phones: PhoneView[];
  max: number;
}

export type BackendStatus = "ready" | "driver_missing" | "unsupported";
export type Platform = "windows" | "macos" | "linux";

export interface Overview {
  settings: Settings;
  controllers: ControllerView[];
  virtual_status: BackendStatus;
  hidhide_installed: boolean;
  hidhide_error: string | null;
  platform: Platform;
  version: string;
  demo: boolean;
  active_game_profile: string | null;
  /** The game being played (the "auto" vibrations follow it). */
  game: GameView | null;
  /** Other controller programs running (DS4Windows...). */
  conflicts: string[];
}

export interface PreferencesPatch {
  language?: string | null;
  first_run_done?: boolean;
  minimize_to_tray?: boolean;
  start_minimized?: boolean;
  exclusive_mode?: boolean;
  auto_profile_switch?: boolean;
  check_updates?: boolean;
  battery_saver?: boolean;
  idle_off_minutes?: number;
  notifications?: Notifications;
  touch_mouse_speed?: number;
}

/** A newer release found on GitHub. */
export interface UpdateInfo {
  version: string;
  page: string;
  asset: { name: string; url: string; size: number; sha256: string | null } | null;
}
