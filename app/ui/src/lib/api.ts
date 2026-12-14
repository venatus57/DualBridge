// Talks to the Rust side. When the UI runs in a plain browser (`npm run dev`
// without Tauri), a small simulated backend is used instead so the interface
// can be developed and tested without the app or a controller.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { hsv, lerp, scale, toHex } from "./color";
import { defaultSettings, SLOT_COLORS, TEAM_COLORS } from "./defaults";
import type {
  BtDevice,
  ControllerView,
  CounterView,
  GamesView,
  GameView,
  HapticEffect,
  HapticsCatalog,
  HapticStyle,
  LightingConfig,
  HistoryView,
  Notice,
  Overview,
  Party,
  PhonesView,
  PhoneView,
  PreferencesPatch,
  UpdateInfo,
  Profile,
  Settings,
} from "./types";

export interface Api {
  getOverview(): Promise<Overview>;
  onControllers(cb: (list: ControllerView[]) => void): Promise<() => void>;
  onConflicts(cb: (programs: string[]) => void): Promise<() => void>;
  /** Battery alerts and disconnections (the controllers flash on their own). */
  onNotice(cb: (notice: Notice) => void): Promise<() => void>;
  saveProfile(profile: Profile, previousName: string | null): Promise<Settings>;
  deleteProfile(name: string): Promise<Settings>;
  assignProfile(identity: string, profile: string): Promise<Settings>;
  renameController(identity: string, name: string): Promise<Settings>;
  setControllerLighting(identity: string, lighting: LightingConfig | null): Promise<Settings>;
  setPreferences(patch: PreferencesPatch): Promise<Settings>;
  /** Party mode: teams, members, scores, on or off. */
  setParty(party: Party): Promise<Settings>;
  setPartyTeamCount(count: number): Promise<Settings>;
  resetPartyScores(): Promise<Settings>;
  /** Draws the teams among the connected players; controllers flash their team. */
  partyShuffle(): Promise<Settings>;
  /** Each controller flashes its team's color. */
  partyReveal(): Promise<void>;
  /** One more win for a team; its controllers celebrate. */
  partyWin(team: number): Promise<Settings>;
  swapSlots(a: number, b: number): Promise<boolean>;
  hideControllersNow(): Promise<void>;
  identify(slot: number): Promise<boolean>;
  /** Rejects with a `PowerOffError` when the controller can't be switched off. */
  powerOff(slot: number): Promise<void>;
  powerOffAll(): Promise<number>;
  /** A newer release, or null when up to date. */
  checkUpdate(): Promise<UpdateInfo | null>;
  /** Downloads and starts the installer; the app then quits. */
  installUpdate(update: UpdateInfo): Promise<void>;
  onUpdateProgress(cb: (percent: number) => void): Promise<() => void>;
  resetLatency(slot: number): Promise<void>;
  /** A controller's last inputs, for the fighting-game input display. */
  inputHistory(identity: string): Promise<HistoryView | null>;
  /** Makes a controller's touchpad move the mouse, or be a button again. */
  setTouchMouse(identity: string, on: boolean): Promise<Settings>;
  /** Counts presses of a button (by name) from zero; null stops counting. */
  counterSet(identity: string, button: string | null): Promise<void>;
  /** Counts the next button pressed on the controller, from zero. */
  counterCapture(identity: string): Promise<void>;
  counterReset(identity: string): Promise<void>;
  /** The ready-made vibration styles. */
  hapticsCatalog(): Promise<HapticsCatalog>;
  /** The game being played changed, or what DualBridge knows of it (null: none). */
  onGame(cb: (game: GameView | null) => void): Promise<() => void>;
  /** The game being played, and every game played. */
  listGames(): Promise<GamesView>;
  /** The style a game follows: a ready-made one, "off", or null for its genre's. */
  setGameStyle(key: string, style: HapticStyle | null): Promise<GamesView>;
  /** Learns how a game is played from scratch. */
  relearnGame(key: string): Promise<GamesView>;
  forgetGame(key: string): Promise<GamesView>;
  previewLighting(lighting: LightingConfig, slot: number, batteryPercent: number, durationMs: number, fps: number): Promise<string[]>;
  installDriver(driver: "vigembus" | "hidhide"): Promise<void>;
  /** Controllers in pairing mode nearby, and paired ones (takes ~6 s). Rejects with a `PairError`. */
  bluetoothScan(): Promise<BtDevice[]>;
  bluetoothPaired(): Promise<BtDevice[]>;
  bluetoothPair(address: string): Promise<void>;
  bluetoothForget(address: string): Promise<void>;
  openBluetoothSettings(): Promise<void>;
  /** Phones as controllers: whether they can join, the link and who plays. */
  phonesView(): Promise<PhonesView>;
  /** Lets phones join over the local network. Rejects when no port is free. */
  phonesStart(): Promise<PhonesView>;
  /** Stops accepting phones; those playing are let go. */
  phonesStop(): Promise<PhonesView>;
  phoneKick(id: string): Promise<boolean>;
  /** A phone joined or left. */
  onPhones(cb: (view: PhonesView) => void): Promise<() => void>;
  getAutostart(): Promise<boolean>;
  setAutostart(on: boolean): Promise<void>;
  openUrl(url: string): Promise<void>;
  /** Live updates are only sent while the page can be seen. */
  setUiVisible(visible: boolean): Promise<void>;
  /** Translates the tray menu. */
  setTrayLabels(labels: { show: string; powerOff: string; quit: string }): Promise<void>;
}

export const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

const tauriApi: Api = {
  getOverview: () => invoke("get_overview"),
  onControllers: (cb) => listen<ControllerView[]>("controllers", (e) => cb(e.payload)),
  onConflicts: (cb) => listen<string[]>("conflicts", (e) => cb(e.payload)),
  onNotice: (cb) => listen<Notice>("notice", (e) => cb(e.payload)),
  saveProfile: (profile, previousName) => invoke("save_profile", { profile, previousName }),
  deleteProfile: (name) => invoke("delete_profile", { name }),
  assignProfile: (identity, profile) => invoke("assign_profile", { identity, profile }),
  renameController: (identity, name) => invoke("rename_controller", { identity, name }),
  setControllerLighting: (identity, lighting) => invoke("set_controller_lighting", { identity, lighting }),
  setPreferences: (patch) => invoke("set_preferences", { patch }),
  setParty: (party) => invoke("set_party", { party }),
  setPartyTeamCount: (count) => invoke("set_party_team_count", { count }),
  resetPartyScores: () => invoke("reset_party_scores"),
  partyShuffle: () => invoke("party_shuffle"),
  partyReveal: () => invoke("party_reveal"),
  partyWin: (team) => invoke("party_win", { team }),
  swapSlots: (a, b) => invoke("swap_slots", { a, b }),
  hideControllersNow: () => invoke("hide_controllers_now"),
  identify: (slot) => invoke("identify_controller", { slot }),
  powerOff: (slot) => invoke("power_off_controller", { slot }),
  powerOffAll: () => invoke("power_off_all"),
  checkUpdate: () => invoke("check_update"),
  installUpdate: (update) => invoke("install_update", { update }),
  onUpdateProgress: (cb) => listen<number>("update-progress", (e) => cb(e.payload)),
  resetLatency: (slot) => invoke("reset_latency", { slot }),
  inputHistory: (identity) => invoke("input_history", { identity }),
  setTouchMouse: (identity, on) => invoke("set_touch_mouse", { identity, on }),
  counterSet: (identity, button) => invoke("counter_set", { identity, button }),
  counterCapture: (identity) => invoke("counter_capture", { identity }),
  counterReset: (identity) => invoke("counter_reset", { identity }),
  hapticsCatalog: () => invoke("haptics_catalog"),
  onGame: (cb) => listen<GameView | null>("game", (e) => cb(e.payload)),
  listGames: () => invoke("list_games"),
  setGameStyle: (key, style) => invoke("set_game_style", { key, style }),
  relearnGame: (key) => invoke("relearn_game", { key }),
  forgetGame: (key) => invoke("forget_game", { key }),
  previewLighting: (lighting, slot, batteryPercent, durationMs, fps) =>
    invoke("preview_lighting", { lighting, slot, batteryPercent, durationMs, fps }),
  installDriver: (driver) => invoke("install_driver", { driver }),
  bluetoothScan: () => invoke("bluetooth_scan"),
  bluetoothPaired: () => invoke("bluetooth_paired"),
  bluetoothPair: (address) => invoke("bluetooth_pair", { address }),
  bluetoothForget: (address) => invoke("bluetooth_forget", { address }),
  openBluetoothSettings: () => invoke("open_bluetooth_settings"),
  phonesView: () => invoke("phones_view"),
  phonesStart: () => invoke("phones_start"),
  phonesStop: () => invoke("phones_stop"),
  phoneKick: (id) => invoke("phone_kick", { id }),
  onPhones: (cb) => listen<PhonesView>("phones", (e) => cb(e.payload)),
  async getAutostart() {
    const { isEnabled } = await import("@tauri-apps/plugin-autostart");
    return isEnabled();
  },
  async setAutostart(on) {
    const { enable, disable } = await import("@tauri-apps/plugin-autostart");
    await (on ? enable() : disable());
  },
  async openUrl(url) {
    const { openUrl } = await import("@tauri-apps/plugin-opener");
    await openUrl(url);
  },
  setUiVisible: (visible) => invoke("set_ui_visible", { visible }),
  setTrayLabels: (labels) => invoke("set_tray_labels", labels),
};

// ---------------------------------------------------------------------------
// Browser demo backend

/** A QR-code-looking picture for the demo (it encodes nothing). */
function demoQr(): string {
  const n = 25;
  let seed = 7;
  const random = () => (seed = (seed * 1103515245 + 12345) & 0x7fffffff) / 0x7fffffff;
  // The three corner squares: dark border, light ring, dark center.
  const finder = (x: number, y: number, i: number, j: number) => {
    const dx = i - x;
    const dy = j - y;
    if (dx < 0 || dy < 0 || dx > 6 || dy > 6) return null;
    return Math.max(Math.abs(dx - 3), Math.abs(dy - 3)) !== 2;
  };
  let d = "";
  for (let j = 0; j < n; j++) {
    for (let i = 0; i < n; i++) {
      const corner = (i < 8 && j < 8) || (i >= n - 8 && j < 8) || (i < 8 && j >= n - 8);
      const f = finder(0, 0, i, j) ?? finder(n - 7, 0, i, j) ?? finder(0, n - 7, i, j);
      if (f ?? (!corner && random() < 0.5)) d += `M${i + 4} ${j + 4}h1v1h-1z`;
    }
  }
  const size = n + 8;
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${size} ${size}" shape-rendering="crispEdges"><rect width="${size}" height="${size}" fill="#f2efe6"/><path d="${d}" fill="#0f0f13"/></svg>`;
}

/** Approximation of `LightingConfig::render`, for the browser demo only. */
function demoRender(l: LightingConfig, t: number, slot: number, battery: number): string {
  const phase = (period: number) => (t % Math.max(1, period)) / Math.max(1, period);
  const wave = (p: number) => 0.5 - 0.5 * Math.cos(p * Math.PI * 2);
  if (l.low_battery.enabled && battery <= l.low_battery.threshold) {
    return toHex(scale(scale(l.low_battery.color, 0.15 + 0.85 * wave(phase(l.low_battery.period_ms))), l.brightness));
  }
  const e = l.effect;
  let c;
  switch (e.type) {
    case "off":
      c = { r: 0, g: 0, b: 0 };
      break;
    case "slot_color":
      c = SLOT_COLORS[(Math.max(1, slot) - 1) % 8];
      break;
    case "static":
      c = e.color;
      break;
    case "breathing":
      c = scale(e.color, e.min_level + (1 - e.min_level) * wave(phase(e.period_ms)));
      break;
    case "rainbow":
      c = hsv(phase(e.period_ms) * 360, e.saturation, 1);
      break;
    case "color_cycle": {
      if (!e.colors.length) {
        c = { r: 0, g: 0, b: 0 };
        break;
      }
      const step = Math.max(1, e.step_ms);
      const i = Math.floor(t / step) % e.colors.length;
      c = e.smooth ? lerp(e.colors[i], e.colors[(i + 1) % e.colors.length], (t % step) / step) : e.colors[i];
      break;
    }
    case "strobe":
      c = t % Math.max(1, e.on_ms + e.off_ms) < e.on_ms ? e.color : { r: 0, g: 0, b: 0 };
      break;
    case "battery_level":
      c = lerp(e.empty, e.full, battery / 100);
      break;
  }
  return toHex(scale(c, l.brightness));
}

/** As `haptics::HapticStyle::preset`, for the demo only. */
const DEMO_HAPTICS: HapticsCatalog = {
  presets: [
    {
      style: "fighting",
      effects: [["cross", "tap"], ["square", "punch"], ["circle", "charge"], ["triangle", "double"], ["l1", "tap"], ["r1", "tap"], ["l2", "double"], ["r2", "double"], ["flick", "tap"]],
    },
    {
      style: "shooter",
      effects: [["r2", "burst"], ["l2", "tap"], ["r1", "punch"], ["l1", "tap"], ["cross", "tap"], ["square", "double"], ["triangle", "tap"], ["r3", "heavy"]],
    },
    {
      style: "racing",
      effects: [["r2", "engine"], ["l2", "engine"], ["cross", "tap"], ["square", "tap"], ["circle", "tap"], ["l1", "tap"], ["r1", "tap"]],
    },
    {
      style: "light",
      effects: ["cross", "circle", "square", "triangle", "l1", "r1", "l2", "r2"].map((b) => [b, "tap"]),
    },
  ],
};

/** The demo's games: what they are, and how the player plays them. */
type DemoGame = Omit<GameView, "effects" | "adapted" | "current"> & {
  /** What learning changed, when the game is known well enough. */
  fitted: Record<string, HapticEffect>;
};

const DEMO_GAMES: DemoGame[] = [
  {
    key: "c:\\program files (x86)\\steam\\steamapps\\common\\brawlhalla\\brawlhalla.exe",
    name: "Brawlhalla",
    exe: "Brawlhalla.exe",
    detected: "fighting",
    source: "known",
    chosen: null,
    learned: 64,
    fitted: { triangle: "punch" },
    saved: true,
  },
  {
    key: "d:\\steamlibrary\\steamapps\\common\\turbo kart racers\\tkr.exe",
    name: "Turbo Kart Racers",
    exe: "TKR.exe",
    detected: "racing",
    source: "steam",
    chosen: null,
    learned: 100,
    fitted: { square: "charge" },
    saved: true,
  },
  {
    key: "c:\\xboxgames\\helldivers 2\\content\\bin\\helldivers2.exe",
    name: "Helldivers 2",
    exe: "helldivers2.exe",
    detected: "shooter",
    source: "known",
    chosen: null,
    learned: 31,
    fitted: {},
    saved: true,
  },
  {
    key: "c:\\users\\me\\games\\cozy farm\\cozyfarm.exe",
    name: "Cozy Farm",
    exe: "CozyFarm.exe",
    detected: null,
    source: "unknown",
    chosen: "off",
    learned: 12,
    fitted: {},
    saved: true,
  },
];

/** As `games::GameView::new`, for the demo only. */
function demoGameView(g: DemoGame, current: boolean): GameView {
  const style = g.chosen ?? g.detected ?? "light";
  const effects: Record<string, HapticEffect> = {};
  for (const [input, e] of DEMO_HAPTICS.presets.find((p) => p.style === style)?.effects ?? []) effects[input] = e;
  const adapted: string[] = [];
  for (const [input, e] of Object.entries(g.fitted)) {
    if (input in effects && effects[input] !== e) {
      effects[input] = e;
      adapted.push(input);
    }
  }
  const { key, name, exe, detected, source, chosen, learned, saved } = g;
  return { key, name, exe, detected, source, chosen, learned, effects, adapted, current, saved };
}

function createDemoApi(): Api {
  const settings: Settings = defaultSettings();
  const start = performance.now();
  let progressCb: ((p: number) => void) | null = null;
  const identities = ["DEMO-DUALSENSE", "DEMO-DS4", "DEMO-SWITCH"];
  const kinds = [
    { model: "dual_sense", name: "DualSense", transport: "usb", battery: 76, charging: "charging" },
    { model: "dual_shock4", name: "DualShock 4", transport: "bluetooth", battery: 14, charging: "discharging" },
    { model: "switch_pro", name: "Pro Controller", transport: "bluetooth", battery: 70, charging: "discharging" },
  ] as const;
  // Add "?empty" to the URL to start with no controller.
  const order = location.search.includes("empty") ? [] : [0, 1, 2];

  // The games played; add "?nogame" to the URL to have none in front.
  const games = DEMO_GAMES.map((g) => ({ ...g, fitted: { ...g.fitted } }));
  let currentGame: string | null = location.search.includes("nogame") ? null : games[0].key;
  let gameCb: ((g: GameView | null) => void) | null = null;
  function demoGame(key: string) {
    const g = games.find((x) => x.key === key);
    if (!g) throw "unknown game";
    return g;
  }
  function gamesView(): GamesView {
    const current = games.find((g) => g.key === currentGame);
    return {
      current: current ? demoGameView(current, true) : null,
      games: [...games]
        .sort((a, b) => Number(b.key === currentGame) - Number(a.key === currentGame))
        .map((g) => demoGameView(g, g.key === currentGame)),
    };
  }
  function gameChanged(): GamesView {
    const view = gamesView();
    gameCb?.(view.current);
    return view;
  }

  // Press counters, fed by the simulated inputs like the backend's.
  type DemoCounter = { target: string | null; count: number; best: number; times: number[]; held: string[] };
  const counters = new Map<string, DemoCounter>();
  function countPresses(identity: string, t: number, buttons: string[]) {
    const c = counters.get(identity);
    if (!c) return;
    const pressed = buttons.filter((b) => !c.held.includes(b));
    c.held = buttons;
    if (!pressed.length) return;
    if (c.target === null) {
      c.target = pressed[0];
      return;
    }
    if (!pressed.includes(c.target)) return;
    c.count++;
    c.times = [...c.times.filter((x) => x > t - 1000), t];
    c.best = Math.max(c.best, c.times.length);
  }
  function counterView(identity: string, t: number): CounterView | null {
    const c = counters.get(identity);
    if (!c) return null;
    return { button: c.target, count: c.count, speed: c.times.filter((x) => x > t - 1000).length, best: c.best };
  }

  // Input history, recorded from the simulated inputs like the backend does.
  const histories = new Map<string, HistoryView["entries"]>();
  const counts = new Map<string, number>();
  function record(identity: string, t: number, buttons: string[], lx: number, ly: number) {
    const push = (v: number, lo: boolean) => (lo ? v <= 64 : v >= 192);
    const dpad = (d: string) => buttons.includes(`dpad_${d}`);
    const right = push(lx, false) || (lx > 64 && lx < 192 && dpad("right"));
    const left = push(lx, true) || (lx > 64 && lx < 192 && dpad("left"));
    const up = push(ly, true) || (ly > 64 && ly < 192 && dpad("up"));
    const down = push(ly, false) || (ly > 64 && ly < 192 && dpad("down"));
    const dir = 1 + (left && !right ? 0 : right && !left ? 2 : 1) + 3 * (up && !down ? 2 : down && !up ? 0 : 1);
    const held = buttons.filter((b) => !b.startsWith("dpad_"));
    const list = histories.get(identity) ?? [];
    const last = list[list.length - 1];
    if (last && last.dir === dir && last.buttons.join() === held.join()) return;
    list.push({ t: Math.round(t), dir, buttons: held });
    if (list.length > 64) list.shift();
    histories.set(identity, list);
    counts.set(identity, (counts.get(identity) ?? 0) + 1);
  }

  const controllers = (): ControllerView[] => {
    const t = performance.now() - start;
    const s = t / 1000;
    return order.map((i, idx) => {
      const identity = identities[i];
      const slot = idx + 1;
      const profileName = settings.assignments[identity] ?? settings.profiles[0].name;
      const profile = settings.profiles.find((p) => p.name === profileName) ?? settings.profiles[0];
      const k = kinds[i];
      const battery = k.battery;
      const ax = (v: number) => Math.round(128 + Math.max(-1, Math.min(1, v)) * 127);
      const names = ["cross", "circle", "square", "triangle", "l1", "r1", "dpad_up", "dpad_right"];
      const pressed = (s + i * 0.37) % 1.1 < 0.3 ? [names[Math.floor(s / 1.1 + i * 3) % names.length]] : [];
      record(identity, t, pressed, ax(Math.cos(s * 1.2 + i)), ax(Math.sin(s * 1.2 + i)));
      countPresses(identity, t, pressed);
      return {
        slot,
        identity,
        name: settings.controller_names[identity] ?? k.name,
        model: k.model,
        model_name: k.name,
        transport: k.transport,
        battery: { percent: battery, charging: k.charging, cable: k.transport === "usb" },
        lightbar: demoLight(identity, settings.controller_lighting[identity] ?? profile.lighting, t, slot, battery),
        profile: profile.name,
        input: {
          buttons: pressed,
          lx: ax(Math.cos(s * 1.2 + i)),
          ly: ax(Math.sin(s * 1.2 + i)),
          rx: ax(Math.sin(s * 0.8)),
          ry: ax(Math.sin(s * 1.6) * 0.6),
          l2: Math.round(127.5 + 127.5 * Math.sin(s * Math.PI * 0.5)),
          r2: s % 3 < 0.6 ? 255 : 0,
          touch: [
            { active: s % 4 < 2.5, id: 1, x: 960 + 800 * Math.sin(s * 0.7), y: 470 + 300 * Math.cos(s * 1.3) },
            { active: false, id: 0, x: 0, y: 0 },
          ],
          motion: { gyro: [Math.sin(s) * 20, 0, 0], accel: [0, 0, 1] },
          full: true,
        },
        latency: { last_ns: 21000 + ((t * 7) % 9000), avg_ns: 24000, max_ns: 61000, reports: Math.floor(t / 4), errors: 0 },
        has_virtual: true,
        virtual_error: null,
        mic_muted: false,
        custom_lighting: identity in settings.controller_lighting,
        inputs: counts.get(identity) ?? 0,
        touch_mouse: k.model === "switch_pro" ? null : settings.touch_mouse.includes(identity),
        counter: counterView(identity, t),
      } satisfies ControllerView;
    });
  };

  // Party mode: the team color, even with the battery saver on.
  function demoLight(identity: string, l: LightingConfig, t: number, slot: number, battery: number): string {
    const team = settings.party.enabled ? settings.party.members[identity] : undefined;
    if (team !== undefined && settings.party.teams[team]) {
      const teamLight: LightingConfig = { ...l, effect: { type: "static", color: settings.party.teams[team].color } };
      // No low-battery pulse over a team color, as in the backend.
      return demoRender({ ...teamLight, low_battery: { ...l.low_battery, enabled: false } }, t, slot, battery);
    }
    return settings.battery_saver ? "#000000" : demoRender(l, t, slot, battery);
  }

  // Bluetooth: one controller waiting in pairing mode, two already paired.
  const demoNearby: BtDevice = { address: "D0BCC1000003", name: "DualSense Wireless Controller", model: "dual_sense", paired: false, connected: false };
  const demoPaired: BtDevice[] = [
    { address: "A4AE12000001", name: "Wireless Controller", model: "dual_shock4", paired: true, connected: true },
    { address: "98B6E9000002", name: "Pro Controller", model: "switch_pro", paired: true, connected: true },
  ];

  // Phones: a friend joins a moment after the QR code shows up.
  let phonesOn = false;
  let phonesCb: ((v: PhonesView) => void) | null = null;
  let phoneTimer: ReturnType<typeof setTimeout> | undefined;
  const demoPhones: Omit<PhoneView, "number">[] = [];
  const phonesView = (): PhonesView => ({
    running: phonesOn,
    url: phonesOn ? "http://192.168.1.20:47820/?k=demo7k2m9q" : null,
    qr: phonesOn ? demoQr() : null,
    phones: demoPhones.map((p, i) => ({ ...p, number: i + 1 })),
    max: 4,
  });
  const phonesChanged = () => phonesCb?.(phonesView());

  // Callers get copies, like they would from the real backend.
  const clone = (): Settings => JSON.parse(JSON.stringify(settings));

  return {
    async getOverview() {
      return {
        settings: clone(),
        controllers: controllers(),
        virtual_status: "ready",
        hidhide_installed: false,
        hidhide_error: null,
        platform: "windows",
        version: "0.6.0",
        demo: true,
        active_game_profile: null,
        game: gamesView().current,
        conflicts: [],
      };
    },
    async onConflicts() {
      return () => {};
    },
    async onNotice() {
      return () => {};
    },
    async onControllers(cb) {
      // 60 times a second while visible, like the real backend.
      const id = setInterval(() => {
        if (!document.hidden) cb(controllers());
      }, 16);
      return () => clearInterval(id);
    },
    async saveProfile(profile, previousName) {
      const old = previousName ?? profile.name;
      const i = settings.profiles.findIndex((p) => p.name === old);
      if (settings.profiles.some((p) => p.name === profile.name && p.name !== old)) {
        throw new Error(`a profile named "${profile.name}" already exists`);
      }
      if (i >= 0) settings.profiles[i] = structuredClone(profile);
      else settings.profiles.push(structuredClone(profile));
      for (const k of Object.keys(settings.assignments)) {
        if (settings.assignments[k] === old) settings.assignments[k] = profile.name;
      }
      return clone();
    },
    async deleteProfile(name) {
      if (settings.profiles.length <= 1) throw new Error("the last profile cannot be deleted");
      settings.profiles = settings.profiles.filter((p) => p.name !== name);
      for (const k of Object.keys(settings.assignments)) {
        if (settings.assignments[k] === name) delete settings.assignments[k];
      }
      return clone();
    },
    async assignProfile(identity, profile) {
      settings.assignments[identity] = profile;
      return clone();
    },
    async setControllerLighting(identity, lighting) {
      if (lighting) settings.controller_lighting[identity] = JSON.parse(JSON.stringify(lighting));
      else delete settings.controller_lighting[identity];
      return clone();
    },
    async renameController(identity, name) {
      if (name.trim()) settings.controller_names[identity] = name.trim();
      else delete settings.controller_names[identity];
      return clone();
    },
    async setPreferences(patch) {
      Object.assign(settings, patch);
      return clone();
    },
    async setParty(party) {
      settings.party = JSON.parse(JSON.stringify(party));
      return clone();
    },
    async setPartyTeamCount(count) {
      const teams = settings.party.teams;
      const n = Math.max(2, Math.min(4, count));
      while (teams.length < n) {
        const used = teams.map((t) => toHex(t.color));
        const color = TEAM_COLORS.find((c) => !used.includes(toHex(c))) ?? TEAM_COLORS[teams.length % 4];
        teams.push({ name: "", color: { ...color }, wins: 0 });
      }
      teams.length = n;
      for (const [id, team] of Object.entries(settings.party.members)) if (team >= n) delete settings.party.members[id];
      return clone();
    },
    async resetPartyScores() {
      for (const t of settings.party.teams) t.wins = 0;
      return clone();
    },
    async partyShuffle() {
      const players = [...order.map((i) => identities[i]), ...demoPhones.map((p) => p.id)].sort(
        () => Math.random() - 0.5,
      );
      const n = settings.party.teams.length;
      const first = Math.floor(Math.random() * n);
      players.forEach((id, i) => (settings.party.members[id] = (first + i) % n));
      settings.party.enabled = true;
      return clone();
    },
    async partyReveal() {},
    async partyWin(team) {
      if (!settings.party.teams[team]) throw new Error("unknown team");
      settings.party.teams[team].wins++;
      return clone();
    },
    async swapSlots(a, b) {
      [order[a - 1], order[b - 1]] = [order[b - 1], order[a - 1]];
      return true;
    },
    async identify() {
      return true;
    },
    // Add "?update" to the URL to see the update banner in the demo.
    async checkUpdate() {
      if (!location.search.includes("update")) return null;
      return {
        version: "0.7.0",
        page: "https://github.com/venatus57/DualBridge/releases",
        asset: { name: "DualBridge_0.7.0_x64-setup.exe", url: "", size: 1, sha256: null },
      };
    },
    async installUpdate() {
      for (let p = 0; p <= 100; p += 5) {
        progressCb?.(p);
        await new Promise((r) => setTimeout(r, 60));
      }
      throw new Error("demo mode");
    },
    async onUpdateProgress(cb) {
      progressCb = cb;
      return () => (progressCb = null);
    },
    async powerOff(slot) {
      const i = order[slot - 1];
      if (i === undefined) throw { kind: "not_found" };
      if (kinds[i].transport === "usb") throw { kind: "usb" };
      order.splice(slot - 1, 1);
    },
    async powerOffAll() {
      const before = order.length;
      for (let k = order.length - 1; k >= 0; k--) if (kinds[order[k]].transport !== "usb") order.splice(k, 1);
      return before - order.length;
    },
    async hideControllersNow() {},
    async resetLatency() {},
    async setTouchMouse(identity, on) {
      settings.touch_mouse = settings.touch_mouse.filter((id) => id !== identity);
      if (on) settings.touch_mouse.push(identity);
      return clone();
    },
    async counterSet(identity, button) {
      if (button === null) counters.delete(identity);
      else counters.set(identity, { target: button, count: 0, best: 0, times: [], held: [] });
    },
    async counterCapture(identity) {
      counters.set(identity, { target: null, count: 0, best: 0, times: [], held: [] });
    },
    async counterReset(identity) {
      const c = counters.get(identity);
      if (c) Object.assign(c, { count: 0, best: 0, times: [] });
    },
    async hapticsCatalog() {
      return DEMO_HAPTICS;
    },
    async onGame(cb) {
      gameCb = cb;
      return () => {
        gameCb = null;
      };
    },
    async listGames() {
      return gamesView();
    },
    async setGameStyle(key, style) {
      demoGame(key).chosen = style;
      return gameChanged();
    },
    async relearnGame(key) {
      Object.assign(demoGame(key), { learned: 0, fitted: {} });
      return gameChanged();
    },
    async forgetGame(key) {
      games.splice(games.indexOf(demoGame(key)), 1);
      if (currentGame === key) currentGame = null;
      return gameChanged();
    },
    async inputHistory(identity) {
      const entries = histories.get(identity);
      return entries ? { now: Math.round(performance.now() - start), entries: entries.map((e) => ({ ...e })) } : null;
    },
    async previewLighting(lighting, slot, battery, durationMs, fps) {
      const frames = Math.max(1, Math.floor((durationMs * fps) / 1000));
      return Array.from({ length: frames }, (_, i) => demoRender(lighting, (i * 1000) / fps, slot, battery));
    },
    async installDriver() {},
    async bluetoothScan() {
      await new Promise((r) => setTimeout(r, 1500));
      return [...(demoNearby.paired ? [] : [demoNearby]), ...demoPaired].map((d) => ({ ...d }));
    },
    async bluetoothPaired() {
      return demoPaired.map((d) => ({ ...d }));
    },
    async bluetoothPair(address) {
      await new Promise((r) => setTimeout(r, 1200));
      if (address === demoNearby.address && !demoNearby.paired) {
        demoNearby.paired = true;
        demoPaired.unshift(demoNearby);
      }
    },
    async bluetoothForget(address) {
      const i = demoPaired.findIndex((d) => d.address === address);
      if (i < 0) throw { kind: "not_found" };
      demoPaired[i].paired = false;
      demoPaired.splice(i, 1);
    },
    async openBluetoothSettings() {},
    async phonesView() {
      return phonesView();
    },
    async phonesStart() {
      if (!phonesOn) {
        phonesOn = true;
        clearTimeout(phoneTimer);
        phoneTimer = setTimeout(() => {
          if (!phonesOn || demoPhones.length) return;
          demoPhones.push({ id: "phone-demo1", name: "Léa", address: "192.168.1.34", has_virtual: true, virtual_error: null });
          phonesChanged();
        }, 2500);
      }
      return phonesView();
    },
    async phonesStop() {
      phonesOn = false;
      clearTimeout(phoneTimer);
      demoPhones.length = 0;
      return phonesView();
    },
    async phoneKick(id) {
      const i = demoPhones.findIndex((p) => p.id === id);
      if (i < 0) return false;
      demoPhones.splice(i, 1);
      setTimeout(phonesChanged, 100);
      return true;
    },
    async onPhones(cb) {
      phonesCb = cb;
      return () => (phonesCb = null);
    },
    async getAutostart() {
      return false;
    },
    async setAutostart() {},
    async openUrl(url) {
      window.open(url, "_blank");
    },
    async setUiVisible() {},
    async setTrayLabels() {},
  };
}

export const api: Api = isTauri ? tauriApi : createDemoApi();
