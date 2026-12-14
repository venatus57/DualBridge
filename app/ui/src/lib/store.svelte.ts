import { api } from "./api";
import { defaultSettings } from "./defaults";
import { locale, setLanguage, t } from "./i18n.svelte";
import type { ControllerView, GamesView, GameView, HapticsCatalog, HapticStyle, LightingConfig, Notice, Overview, PhonesView, Profile, Settings, UpdateInfo } from "./types";

export type Page = "controllers" | "party" | "lighting" | "profiles" | "settings";

export const app = $state({
  ready: false,
  overview: null as Overview | null,
  settings: defaultSettings() as Settings,
  controllers: [] as ControllerView[],
  /** Phones as controllers (off until turned on, every time the app starts). */
  phones: { running: false, url: null, qr: null, phones: [], max: 4 } as PhonesView,
  page: "controllers" as Page,
  /** Profile being edited on the Lighting and Profiles pages. */
  editing: "Default",
  /** Controller (identity) whose own lighting is edited; null = the profile. */
  lightingTarget: null as string | null,
  /** Controller (identity) to scroll to and highlight on the Controllers page. */
  spotlight: null as string | null,
  wizard: false,
  toast: null as { text: string; error: boolean } | null,
  /** Newer release found, until installed or dismissed. */
  update: null as UpdateInfo | null,
  /** Download progress (0-100) while installing an update, else null. */
  updateProgress: null as number | null,
  /** The installer could not be started: offer the download page instead. */
  updateFailed: false,
  /** Ready-made vibration styles. */
  haptics: { presets: [] } as HapticsCatalog,
  /** Every game played, the one being played first (loaded with the vibration settings). */
  games: [] as GameView[],
});

const UPDATE_EVERY_MS = 6 * 60 * 60 * 1000;

/** Looks for a new version. `manual` reports "up to date" and errors. */
export async function checkForUpdate(manual = false) {
  try {
    const u = await api.checkUpdate();
    if (u?.version !== app.update?.version) app.updateFailed = false;
    app.update = u;
    if (manual && !u) toast(t("update.upToDate"));
  } catch (e) {
    if (manual) toast(t("update.checkFailed", { msg: String(e) }), true);
  }
}

export async function installUpdate() {
  if (!app.update || app.updateProgress !== null) return;
  app.updateProgress = 0;
  try {
    await api.installUpdate(app.update);
  } catch (e) {
    app.updateProgress = null;
    // "No" to the Windows permission prompt: nothing is wrong, just ask again.
    if (String(e) === "declined") {
      toast(t("update.declined"), true);
      return;
    }
    // The download page always works: the banner offers it from now on.
    app.updateFailed = true;
    toast(t("update.failed", { msg: String(e) }), true);
  }
}

let toastTimer: ReturnType<typeof setTimeout> | undefined;

/** Shows a short message; errors stay longer. A click dismisses it. */
export function toast(text: string, error = false) {
  app.toast = { text, error };
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (app.toast = null), error ? 6000 : 1800);
}

export function dismissToast() {
  clearTimeout(toastTimer);
  app.toast = null;
}

const NOTICE_TEXT = {
  low_battery: "notice.lowBattery",
  critical_battery: "notice.criticalBattery",
  charged: "notice.charged",
  disconnected: "notice.disconnected",
} as const;

/** A controller alert, also shown in the app. Warnings stay longer. */
function showNotice(n: Notice) {
  toast(t(NOTICE_TEXT[n.kind], { slot: n.slot, name: n.name, p: n.percent }), n.kind !== "charged");
}

let trayLanguage = "";

function useSettings(s: Settings) {
  app.settings = s;
  setLanguage(s.language);
  if (!s.profiles.some((p) => p.name === app.editing)) app.editing = s.profiles[0].name;
  // The tray menu is translated from here: the backend has no dictionary.
  if (trayLanguage !== locale.lang) {
    trayLanguage = locale.lang;
    api.setTrayLabels({ show: t("tray.show"), powerOff: t("tray.powerOff"), quit: t("tray.quit") }).catch(() => {});
  }
}

type Json = Record<string, unknown>;

/**
 * Copies `src` into the reactive object `dst`, assigning only what differs.
 * Live snapshots arrive 60 times a second and mostly repeat the previous
 * one: this way only the values that really changed update the page.
 */
function patch(dst: Json, src: Json) {
  for (const key in src) {
    const from = src[key];
    const to = dst[key];
    if (from === null || typeof from !== "object") {
      if (to !== from) dst[key] = from;
    } else if (to === null || typeof to !== "object" || Array.isArray(to) !== Array.isArray(from)) {
      dst[key] = from;
    } else if (Array.isArray(from)) {
      const list = to as unknown[];
      if (list.length !== from.length) {
        dst[key] = from;
        continue;
      }
      for (let i = 0; i < from.length; i++) {
        const item = from[i];
        if (item !== null && typeof item === "object" && list[i] !== null && typeof list[i] === "object") {
          patch(list[i] as Json, item as Json);
        } else if (list[i] !== item) {
          list[i] = item;
        }
      }
    } else {
      patch(to as Json, from as Json);
    }
  }
}

/** Applies a live snapshot of the controllers. */
export function useControllers(list: ControllerView[]) {
  const current = app.controllers;
  const same = current.length === list.length && current.every((c, i) => c.identity === list[i].identity);
  if (!same) {
    // Someone joined, left or changed place.
    app.controllers = list;
    return;
  }
  for (let i = 0; i < list.length; i++) patch(current[i] as unknown as Json, list[i] as unknown as Json);
}

/** Runs a settings-changing call, updating the UI or showing the error. */
export async function change(call: Promise<Settings>, quiet = true): Promise<boolean> {
  try {
    useSettings(await call);
    if (!quiet) toast(t("common.saved"));
    return true;
  } catch (e) {
    toast(t("common.error", { msg: String(e) }), true);
    return false;
  }
}

export async function refreshOverview() {
  const o = await api.getOverview();
  app.overview = o;
  useControllers(o.controllers);
  useSettings(o.settings);
}

/**
 * Tells the backend when the page can be seen. Hidden (minimized, in the
 * tray, covered by a game), it gets no live updates at all, so DualBridge
 * costs nothing while playing; coming back, it catches up at once.
 */
function watchVisibility() {
  const report = () => {
    const visible = !document.hidden;
    api.setUiVisible(visible).catch(() => {});
    if (visible) refreshOverview().catch(() => {});
  };
  document.addEventListener("visibilitychange", report);
  api.setUiVisible(!document.hidden).catch(() => {});
}

export async function init() {
  await refreshOverview();
  app.editing = app.settings.profiles[0].name;
  app.wizard = !app.settings.first_run_done;
  await api.onControllers(useControllers);
  watchVisibility();
  await api.onUpdateProgress((p) => (app.updateProgress = p));
  const autoCheck = () => {
    if (app.settings.check_updates) checkForUpdate();
  };
  setTimeout(autoCheck, 4000);
  setInterval(autoCheck, UPDATE_EVERY_MS);
  await api.onConflicts((programs) => {
    if (app.overview) app.overview.conflicts = programs;
  });
  await api.onNotice(showNotice);
  app.phones = await api.phonesView();
  await api.onPhones((v) => (app.phones = v));
  await api.onGame(useGame);
  app.haptics = await api.hapticsCatalog();
  app.ready = true;
}

let gamesLoaded = false;

/** The game being played changed, or what DualBridge knows of it. */
function useGame(g: GameView | null) {
  if (app.overview) app.overview.game = g;
  if (!gamesLoaded) return;
  // The list starts with the game being played.
  if (g && app.games[0]?.key === g.key) app.games[0] = g;
  else loadGames();
}

function useGames(v: GamesView) {
  if (app.overview) app.overview.game = v.current;
  app.games = v.games;
}

export async function loadGames() {
  try {
    useGames(await api.listGames());
    gamesLoaded = true;
  } catch {
    // Kept as it was.
  }
}

/** Runs a call that changes a game; whether it worked (else the error shows). */
async function gameChange(call: Promise<GamesView>): Promise<boolean> {
  try {
    useGames(await call);
    return true;
  } catch (e) {
    toast(t("common.error", { msg: String(e) }), true);
    return false;
  }
}

/** The style a game follows: a ready-made one, "off", or null for its genre's. */
export const setGameStyle = (key: string, style: HapticStyle | null) => gameChange(api.setGameStyle(key, style));
export const relearnGame = (key: string) => gameChange(api.relearnGame(key));
export const forgetGame = (key: string) => gameChange(api.forgetGame(key));

export function editedProfile(): Profile {
  return app.settings.profiles.find((p) => p.name === app.editing) ?? app.settings.profiles[0];
}

// Profile edits are saved shortly after the last change, so dragging a
// slider doesn't send hundreds of saves.
let saveTimer: ReturnType<typeof setTimeout> | undefined;
let pending: { profile: Profile; previous: string } | null = null;

export function saveProfileSoon(profile: Profile, previousName = profile.name, delay = 150) {
  pending = { profile: $state.snapshot(profile) as Profile, previous: pending?.previous ?? previousName };
  clearTimeout(saveTimer);
  saveTimer = setTimeout(flushProfile, delay);
}

export async function flushProfile() {
  clearTimeout(saveTimer);
  const p = pending;
  pending = null;
  if (!p) return;
  await change(api.saveProfile(p.profile, p.previous));
  if (p.previous === app.editing) app.editing = p.profile.name;
}

// Same debounce for a controller's own lighting.
let lightTimer: ReturnType<typeof setTimeout> | undefined;
let pendingLight: { identity: string; lighting: LightingConfig } | null = null;

export function saveControllerLightingSoon(identity: string, lighting: LightingConfig) {
  pendingLight = { identity, lighting: $state.snapshot(lighting) as LightingConfig };
  clearTimeout(lightTimer);
  lightTimer = setTimeout(flushControllerLighting, 150);
}

export async function flushControllerLighting() {
  clearTimeout(lightTimer);
  const p = pendingLight;
  pendingLight = null;
  if (p) await change(api.setControllerLighting(p.identity, p.lighting));
}
