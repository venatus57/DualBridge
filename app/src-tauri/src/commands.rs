//! Commands the UI can invoke.
//!
//! Every command runs off the main thread (`async`): some wait for the
//! engine, and the window must stay responsive meanwhile.

use std::sync::Arc;

use dualbridge_core::haptics::{HapticEffect, HapticStyle};
use dualbridge_core::lighting::{LightingConfig, LightingContext};
use dualbridge_core::profile::Profile;
use dualbridge_core::state::{Battery, Charging};
use dualbridge_hid::pairing::{self, BtDevice, PairError};
use dualbridge_virtual::{hidhide, BackendStatus};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::engine::{ControllerView, Engine};
use crate::games::GameView;
use crate::party::Party;
use crate::settings::{Notifications, Settings};
use crate::update::{self, UpdateInfo};

type EngineState<'a> = State<'a, Arc<Engine>>;

#[derive(Serialize)]
pub struct Overview {
    pub settings: Settings,
    pub controllers: Vec<ControllerView>,
    pub virtual_status: BackendStatus,
    pub hidhide_installed: bool,
    pub hidhide_error: Option<String>,
    pub platform: &'static str,
    pub version: &'static str,
    pub demo: bool,
    pub active_game_profile: Option<String>,
    /// The game being played (the "auto" vibration style follows it).
    pub game: Option<GameView>,
    /// Other controller programs running (DS4Windows...), which cause
    /// duplicates in games.
    pub conflicts: Vec<&'static str>,
}

fn platform() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    }
}

#[tauri::command(async)]
pub fn get_overview(engine: EngineState) -> Overview {
    Overview {
        settings: engine.settings(),
        controllers: engine.controllers(),
        virtual_status: engine.virtual_status(),
        hidhide_installed: hidhide::is_installed(),
        hidhide_error: engine.hidhide_error(),
        platform: platform(),
        version: env!("CARGO_PKG_VERSION"),
        demo: engine.demo,
        active_game_profile: engine.active_game_profile(),
        game: engine.game(),
        conflicts: engine.conflicts(),
    }
}

/// A ready-made vibration style and its effects, by input name.
#[derive(Serialize)]
pub struct HapticPreset {
    pub style: HapticStyle,
    pub effects: &'static [(&'static str, HapticEffect)],
}

/// What the vibration settings offer: the ready-made styles.
#[derive(Serialize)]
pub struct HapticsCatalog {
    pub presets: Vec<HapticPreset>,
}

#[tauri::command(async)]
pub fn haptics_catalog() -> HapticsCatalog {
    HapticsCatalog {
        presets: HapticStyle::PRESETS
            .iter()
            .map(|&style| HapticPreset {
                style,
                effects: style.preset(),
            })
            .collect(),
    }
}

/// The game being played, and every game played (that one first).
#[derive(Serialize)]
pub struct GamesView {
    pub current: Option<GameView>,
    pub games: Vec<GameView>,
}

fn games_view(engine: &Engine) -> GamesView {
    GamesView {
        current: engine.game(),
        games: engine.games(),
    }
}

#[tauri::command(async)]
pub fn list_games(engine: EngineState) -> GamesView {
    games_view(&engine)
}

/// The style a game's vibrations follow: a ready-made one, `off`, or none
/// for its genre's.
#[tauri::command(async)]
pub fn set_game_style(
    engine: EngineState,
    key: String,
    style: Option<HapticStyle>,
) -> Result<GamesView, String> {
    engine.set_game_style(&key, style)?;
    Ok(games_view(&engine))
}

/// Learns how a game is played from scratch.
#[tauri::command(async)]
pub fn relearn_game(engine: EngineState, key: String) -> Result<GamesView, String> {
    engine.relearn_game(&key)?;
    Ok(games_view(&engine))
}

#[tauri::command(async)]
pub fn forget_game(engine: EngineState, key: String) -> Result<GamesView, String> {
    engine.forget_game(&key)?;
    Ok(games_view(&engine))
}

#[tauri::command(async)]
pub fn save_profile(
    engine: EngineState,
    profile: Profile,
    previous_name: Option<String>,
) -> Result<Settings, String> {
    engine.update_settings(|s| s.upsert_profile(profile, previous_name.as_deref()))?;
    Ok(engine.settings())
}

#[tauri::command(async)]
pub fn delete_profile(engine: EngineState, name: String) -> Result<Settings, String> {
    engine.update_settings(|s| s.delete_profile(&name))?;
    Ok(engine.settings())
}

#[tauri::command(async)]
pub fn assign_profile(
    engine: EngineState,
    identity: String,
    profile: String,
) -> Result<Settings, String> {
    engine.update_settings(|s| {
        if s.profile(&profile).is_none() {
            return Err(format!("unknown profile \"{profile}\""));
        }
        s.assignments.insert(identity, profile);
        Ok(())
    })?;
    Ok(engine.settings())
}

#[tauri::command(async)]
pub fn rename_controller(
    engine: EngineState,
    identity: String,
    name: String,
) -> Result<Settings, String> {
    engine.update_settings(|s| {
        let name = name.trim();
        if name.is_empty() {
            s.controller_names.remove(&identity);
        } else {
            s.controller_names.insert(identity, name.to_string());
        }
        Ok(())
    })?;
    Ok(engine.settings())
}

/// Gives one controller its own lighting, or (with `None`) makes it follow
/// its profile's lighting again.
#[tauri::command(async)]
pub fn set_controller_lighting(
    engine: EngineState,
    identity: String,
    lighting: Option<LightingConfig>,
) -> Result<Settings, String> {
    engine.update_settings(|s| {
        match lighting {
            Some(l) => s.controller_lighting.insert(identity, l),
            None => s.controller_lighting.remove(&identity),
        };
        Ok(())
    })?;
    Ok(engine.settings())
}

/// Makes a controller's touchpad move the mouse (`on`), or be a button again.
#[tauri::command(async)]
pub fn set_touch_mouse(
    engine: EngineState,
    identity: String,
    on: bool,
) -> Result<Settings, String> {
    engine.set_touch_mouse(&identity, on)?;
    Ok(engine.settings())
}

/// Counts presses of a button (by name) on a controller, from zero; `null`
/// stops counting.
#[tauri::command(async)]
pub fn counter_set(
    engine: EngineState,
    identity: String,
    button: Option<String>,
) -> Result<(), String> {
    engine.counter_set(&identity, button.as_deref())
}

/// Counts the next button pressed on a controller, from zero.
#[tauri::command(async)]
pub fn counter_capture(engine: EngineState, identity: String) {
    engine.counter_capture(&identity);
}

/// Starts a controller's count over.
#[tauri::command(async)]
pub fn counter_reset(engine: EngineState, identity: String) {
    engine.counter_reset(&identity);
}

/// Party mode: replaces the teams, their members and scores, and whether
/// party mode is on.
#[tauri::command(async)]
pub fn set_party(engine: EngineState, party: Party) -> Result<Settings, String> {
    engine.update_settings(|s| {
        s.party = party;
        Ok(())
    })?;
    Ok(engine.settings())
}

/// Changes the number of teams (2 to 4).
#[tauri::command(async)]
pub fn set_party_team_count(engine: EngineState, count: usize) -> Result<Settings, String> {
    engine.update_settings(|s| {
        s.party.set_team_count(count);
        Ok(())
    })?;
    Ok(engine.settings())
}

/// Sets every team's score back to zero.
#[tauri::command(async)]
pub fn reset_party_scores(engine: EngineState) -> Result<Settings, String> {
    engine.update_settings(|s| {
        s.party.reset_scores();
        Ok(())
    })?;
    Ok(engine.settings())
}

/// Draws the teams at random among the connected players and shows each
/// player their team on their controller.
#[tauri::command(async)]
pub fn party_shuffle(engine: EngineState) -> Result<Settings, String> {
    engine.party_shuffle()?;
    Ok(engine.settings())
}

/// Flashes every player's controller in their team's color.
#[tauri::command(async)]
pub fn party_reveal(engine: EngineState) {
    engine.party_reveal();
}

/// One more win for a team; its players' controllers celebrate.
#[tauri::command(async)]
pub fn party_win(engine: EngineState, team: usize) -> Result<Settings, String> {
    engine.party_win(team)?;
    Ok(engine.settings())
}

/// For fields where `null` is a value: a missing field stays `None` (leave
/// unchanged) and an explicit `null` becomes `Some(None)`.
fn nullable<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

/// Plain app preferences. Omitted fields are left unchanged.
#[derive(Debug, Default, Deserialize)]
pub struct PreferencesPatch {
    /// `null` follows the system language.
    #[serde(default, deserialize_with = "nullable")]
    pub language: Option<Option<String>>,
    pub first_run_done: Option<bool>,
    pub minimize_to_tray: Option<bool>,
    pub start_minimized: Option<bool>,
    pub exclusive_mode: Option<bool>,
    pub auto_profile_switch: Option<bool>,
    pub battery_saver: Option<bool>,
    pub idle_off_minutes: Option<u32>,
    pub check_updates: Option<bool>,
    pub notifications: Option<Notifications>,
    pub touch_mouse_speed: Option<f32>,
}

#[tauri::command(async)]
pub fn set_preferences(engine: EngineState, patch: PreferencesPatch) -> Result<Settings, String> {
    engine.update_settings(|s| {
        if let Some(v) = patch.language {
            s.language = v;
        }
        if let Some(v) = patch.first_run_done {
            s.first_run_done = v;
        }
        if let Some(v) = patch.minimize_to_tray {
            s.minimize_to_tray = v;
        }
        if let Some(v) = patch.start_minimized {
            s.start_minimized = v;
        }
        if let Some(v) = patch.exclusive_mode {
            s.exclusive_mode = v;
        }
        if let Some(v) = patch.auto_profile_switch {
            s.auto_profile_switch = v;
        }
        if let Some(v) = patch.battery_saver {
            s.battery_saver = v;
        }
        if let Some(v) = patch.idle_off_minutes {
            s.idle_off_minutes = v;
        }
        if let Some(v) = patch.check_updates {
            s.check_updates = v;
        }
        if let Some(v) = patch.notifications {
            s.notifications = v;
        }
        if let Some(v) = patch.touch_mouse_speed {
            s.touch_mouse_speed = v;
        }
        Ok(())
    })?;
    Ok(engine.settings())
}

/// Hides the connected controllers from games now (asks for administrator
/// permission if needed).
#[tauri::command(async)]
pub fn hide_controllers_now(engine: EngineState) {
    engine.hide_connected(true);
}

/// The page became visible or hidden (minimized, covered, in the tray).
/// Live snapshots are only sent while someone can see them.
#[tauri::command(async)]
pub fn set_ui_visible(engine: EngineState, visible: bool) {
    engine.set_page_visible(visible);
}

/// Translates the tray menu (the UI knows the language).
#[tauri::command(async)]
pub fn set_tray_labels(
    tray: State<crate::TrayItems>,
    show: String,
    power_off: String,
    quit: String,
) {
    tray.set_labels(&show, &power_off, &quit);
}

#[tauri::command(async)]
pub fn swap_slots(engine: EngineState, a: u8, b: u8) -> bool {
    engine.swap_slots(a, b)
}

#[tauri::command(async)]
pub fn identify_controller(engine: EngineState, slot: u8) -> bool {
    engine.identify(slot)
}

/// Switches a wireless controller off.
#[tauri::command(async)]
pub fn power_off_controller(
    engine: EngineState,
    slot: u8,
) -> Result<(), crate::engine::PowerOffError> {
    engine.power_off(slot)
}

/// Looks for a newer release on GitHub (`None` when up to date). Never in
/// demo mode.
#[tauri::command]
pub async fn check_update(engine: EngineState<'_>) -> Result<Option<UpdateInfo>, String> {
    if engine.demo {
        return Ok(None);
    }
    tauri::async_runtime::spawn_blocking(update::check)
        .await
        .map_err(|e| e.to_string())?
}

/// Downloads the new version's installer (sending `update-progress` events
/// with the percentage), starts it and quits so it can replace the app.
#[tauri::command]
pub async fn install_update(app: AppHandle, update: UpdateInfo) -> Result<(), String> {
    let asset = update
        .asset
        .ok_or("no installer for this computer in this release")?;
    let emitter = app.clone();
    let path = tauri::async_runtime::spawn_blocking(move || {
        update::download(&asset, |pct| {
            let _ = emitter.emit("update-progress", pct);
        })
    })
    .await
    .map_err(|e| e.to_string())??;
    update::launch(&path)?;
    if let Some(engine) = app.try_state::<Arc<Engine>>() {
        engine.shutdown();
    }
    app.exit(0);
    Ok(())
}

/// Switches every wireless controller off; returns how many.
#[tauri::command(async)]
pub fn power_off_all(engine: EngineState) -> usize {
    engine.power_off_all()
}

#[tauri::command(async)]
pub fn reset_latency(engine: EngineState, slot: u8) {
    engine.reset_latency(slot)
}

/// A controller's last inputs with their times, for the input display.
#[tauri::command(async)]
pub fn input_history(engine: EngineState, identity: String) -> Option<crate::history::HistoryView> {
    engine.input_history(&identity)
}

/// Renders a lighting configuration over time, for the live preview.
/// Returns one `#RRGGBB` color per frame.
#[tauri::command(async)]
pub fn preview_lighting(
    lighting: LightingConfig,
    slot: u8,
    battery_percent: u8,
    duration_ms: u32,
    fps: u32,
) -> Vec<String> {
    let fps = fps.clamp(1, 60);
    let frames = (duration_ms.min(20_000) as u64 * fps as u64 / 1000).max(1);
    (0..frames)
        .map(|i| {
            let ctx = LightingContext {
                time_ms: i * 1000 / fps as u64,
                slot: slot.max(1),
                battery: Battery {
                    percent: battery_percent.min(100),
                    charging: Charging::Discharging,
                    cable: false,
                },
                mic_muted: false,
                team: None,
            };
            lighting.render(&ctx).lightbar.to_hex()
        })
        .collect()
}

/// Looks for controllers in pairing mode nearby (about 6 seconds), and
/// lists the paired ones.
#[tauri::command(async)]
pub fn bluetooth_scan(engine: EngineState) -> Result<Vec<BtDevice>, PairError> {
    if engine.demo {
        std::thread::sleep(std::time::Duration::from_millis(1500));
        return Ok(crate::demo::bluetooth_devices(true));
    }
    pairing::scan()
}

/// The controllers paired with this computer.
#[tauri::command(async)]
pub fn bluetooth_paired(engine: EngineState) -> Result<Vec<BtDevice>, PairError> {
    if engine.demo {
        return Ok(crate::demo::bluetooth_devices(false));
    }
    pairing::paired()
}

/// Pairs a controller found by `bluetooth_scan`; it then connects by itself.
#[tauri::command(async)]
pub fn bluetooth_pair(engine: EngineState, address: String) -> Result<(), PairError> {
    if engine.demo {
        std::thread::sleep(std::time::Duration::from_millis(1200));
        return Ok(());
    }
    pairing::pair(&address)
}

/// Removes a controller's pairing (it then has to be paired again).
#[tauri::command(async)]
pub fn bluetooth_forget(engine: EngineState, address: String) -> Result<(), PairError> {
    if engine.demo {
        return Ok(());
    }
    pairing::forget(&address)
}

/// Phones as controllers: whether they can join, the link, who plays.
#[tauri::command(async)]
pub fn phones_view(engine: EngineState) -> crate::engine::PhonesView {
    engine.phones_view()
}

/// Lets phones join over the local network.
#[tauri::command(async)]
pub fn phones_start(engine: EngineState) -> Result<crate::engine::PhonesView, String> {
    engine.phones_start()
}

/// Stops accepting phones; those playing are let go.
#[tauri::command(async)]
pub fn phones_stop(engine: EngineState) -> crate::engine::PhonesView {
    engine.phones_stop()
}

/// Sends a phone away.
#[tauri::command(async)]
pub fn phone_kick(engine: EngineState, id: String) -> bool {
    engine.phone_kick(&id)
}

/// Opens the system's Bluetooth settings.
#[tauri::command(async)]
pub fn open_bluetooth_settings(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let url = if cfg!(target_os = "windows") {
        "ms-settings:bluetooth"
    } else if cfg!(target_os = "macos") {
        "x-apple.systempreferences:com.apple.BluetoothSettings"
    } else {
        return Err("no Bluetooth settings page known on this system".into());
    };
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}

#[derive(Serialize)]
pub struct DriverStatus {
    pub virtual_status: BackendStatus,
    pub hidhide_installed: bool,
}

#[tauri::command(async)]
pub fn driver_status(engine: EngineState) -> DriverStatus {
    DriverStatus {
        virtual_status: engine.virtual_status(),
        hidhide_installed: hidhide::is_installed(),
    }
}

/// Starts a bundled driver installer (`vigembus` or `hidhide`) if present,
/// otherwise opens its download page.
#[tauri::command(async)]
pub fn install_driver(app: AppHandle, driver: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let (file, url) = match driver.as_str() {
        "vigembus" => (
            "ViGEmBus_Setup.exe",
            "https://github.com/nefarius/ViGEmBus/releases/latest",
        ),
        "hidhide" => (
            "HidHide_Setup.exe",
            "https://github.com/nefarius/HidHide/releases/latest",
        ),
        _ => return Err(format!("unknown driver \"{driver}\"")),
    };
    if let Ok(dir) = app.path().resource_dir() {
        let path = dir.join("drivers").join(file);
        if path.exists() {
            // Opening through the shell lets Windows show the UAC prompt.
            return app
                .opener()
                .open_path(path.to_string_lossy(), None::<&str>)
                .map_err(|e| e.to_string());
        }
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use dualbridge_core::lighting::Effect;
    use dualbridge_core::Rgb;

    #[test]
    fn language_can_be_set_back_to_automatic() {
        let patch = |json: &str| serde_json::from_str::<PreferencesPatch>(json).unwrap();
        // Not mentioned: left unchanged.
        assert_eq!(patch("{}").language, None);
        assert_eq!(patch(r#"{"battery_saver":true}"#).language, None);
        // `null` is "follow the system", not "unchanged".
        assert_eq!(patch(r#"{"language":null}"#).language, Some(None));
        assert_eq!(
            patch(r#"{"language":"fr"}"#).language,
            Some(Some("fr".into()))
        );
    }

    #[test]
    fn preview_frames() {
        let cfg = LightingConfig {
            effect: Effect::Strobe {
                color: Rgb::WHITE,
                on_ms: 500,
                off_ms: 500,
            },
            ..LightingConfig::default()
        };
        let frames = preview_lighting(cfg, 1, 80, 2000, 2);
        assert_eq!(frames, vec!["#FFFFFF", "#000000", "#FFFFFF", "#000000"]);
    }
}
