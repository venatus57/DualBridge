//! The games played: what each one is (its name and genre) and how the
//! player plays it, remembered in `games.json` so the `auto` vibrations fit
//! a game from the moment it starts again.
//!
//! [`Games`] follows the program in front. A program never seen before is
//! looked at once ([`identify`], on a thread of its own: it reads files),
//! then kept in memory; it is saved once it has really been played with a
//! controller, so the list holds games, not every window brought to front.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use dualbridge_core::games::{self, ExeFacts, Guess, Source};
use dualbridge_core::haptics::{AutoEffects, HapticEffect, HapticStyle};
use dualbridge_core::learn::UsageStats;
use dualbridge_core::steam;
use serde::{Deserialize, Serialize};

/// Games remembered at most: past it, those played longest ago are
/// forgotten.
const MAX_GAMES: usize = 60;
/// Programs kept in memory at most (seen, or found not to be games).
const MAX_SEEN: usize = 200;
/// Presses that make a program seen in front a game played (saved).
const PLAYED_PRESSES: u32 = 5;
/// The `auto` effects are fitted to how the game is played this often.
pub const FIT_EVERY: Duration = Duration::from_secs(15);

/// What DualBridge remembers about one game.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GameRecord {
    pub name: String,
    /// Its executable, as Windows gave it.
    pub exe: String,
    /// The style its genre calls for (`None`: unknown genre), and where
    /// that comes from.
    pub detected: Option<HapticStyle>,
    pub source: Source,
    /// The style the player chose for it, over the detected one.
    pub chosen: Option<HapticStyle>,
    /// How the player plays it.
    pub usage: UsageStats,
    /// When it was last played, in seconds since 1970.
    pub played: u64,
}

impl GameRecord {
    pub fn new(exe: &str, guess: Guess) -> GameRecord {
        GameRecord {
            name: guess.name,
            exe: exe.to_string(),
            detected: guess.style,
            source: guess.source,
            played: unix_now(),
            ..GameRecord::default()
        }
    }

    /// The style its vibrations follow: the player's choice, else its
    /// genre's.
    pub fn style(&self) -> Option<HapticStyle> {
        self.chosen.or(self.detected)
    }

    /// The effects of the `auto` style for it.
    pub fn effects(&self) -> AutoEffects {
        AutoEffects::new(self.style(), &self.usage)
    }
}

/// Every game played, by executable (see [`key`]).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GameLibrary {
    pub games: BTreeMap<String, GameRecord>,
}

impl GameLibrary {
    /// Loads the library; a missing or broken file gives an empty one (a
    /// broken file is kept aside as `games.json.bak`).
    pub fn load(path: &Path) -> GameLibrary {
        match std::fs::read_to_string(path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_else(|_| {
                let _ = std::fs::copy(path, path.with_extension("json.bak"));
                GameLibrary::default()
            }),
            Err(_) => GameLibrary::default(),
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("games serialize")
    }

    /// Remembers a game, forgetting the one played longest ago if there
    /// are too many.
    pub fn insert(&mut self, key: String, record: GameRecord) {
        self.games.insert(key.clone(), record);
        while self.games.len() > MAX_GAMES {
            let oldest = self
                .games
                .iter()
                .filter(|(k, _)| **k != key)
                .min_by_key(|(_, r)| r.played)
                .map(|(k, _)| k.clone());
            match oldest {
                Some(k) => self.games.remove(&k),
                None => break,
            };
        }
    }
}

/// Writes a file atomically (temp file + rename).
pub fn write(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(tmp, path)
}

/// How the library knows an executable: its full path, lowercase.
pub fn key(exe: &str) -> String {
    exe.to_lowercase()
}

pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// The game being played, as the engine follows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Current {
    pub key: String,
    /// The `auto` effects for it.
    pub effects: AutoEffects,
    /// It is in front (not DualBridge, being set up): what the controllers
    /// do is how it is played.
    pub in_front: bool,
}

/// What following the program in front gave.
#[derive(Debug, Default, PartialEq)]
pub struct Followed {
    /// The game being played (or its effects) changed.
    pub changed: bool,
    /// A program never seen: look at it with [`identify`] (on another
    /// thread), then hand the answer to [`Games::identified`].
    pub identify: Option<String>,
}

/// One game, as the UI shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GameView {
    pub key: String,
    pub name: String,
    /// The executable's file name.
    pub exe: String,
    pub detected: Option<HapticStyle>,
    pub source: Source,
    pub chosen: Option<HapticStyle>,
    /// How well DualBridge knows the player's way of playing it, 0 to 100.
    pub learned: u8,
    /// The effects the `auto` style plays for it, by input name...
    pub effects: BTreeMap<&'static str, HapticEffect>,
    /// ...and the inputs whose effect was fitted to how they are used.
    pub adapted: Vec<&'static str>,
    /// It is the game being played.
    pub current: bool,
    /// Played with a controller, so remembered; otherwise only seen.
    pub saved: bool,
}

impl GameView {
    fn new(key: &str, r: &GameRecord, current: bool, saved: bool) -> GameView {
        let effects = r.effects();
        let genre = AutoEffects::new(r.style(), &UsageStats::default());
        let adapted = effects
            .named()
            .filter(|(input, e)| genre.effect(input) != *e)
            .map(|(input, _)| input)
            .collect();
        GameView {
            key: key.to_string(),
            name: r.name.clone(),
            exe: r
                .exe
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or(&r.exe)
                .to_string(),
            detected: r.detected,
            source: r.source,
            chosen: r.chosen,
            learned: (r.usage.progress() * 100.0).round() as u8,
            effects: effects.named().collect(),
            adapted,
            current,
            saved,
        }
    }
}

/// What the engine knows of games: those played (saved), those only seen,
/// and the one being played.
#[derive(Debug, Default)]
pub struct Games {
    pub library: GameLibrary,
    /// Programs seen in front but not played yet: in memory only.
    seen: HashMap<String, GameRecord>,
    /// Programs found not to be games, not looked at again.
    not_games: HashSet<String>,
    /// The program being looked at (one at a time).
    looking: Option<String>,
    pub current: Option<Current>,
    /// The library changed since it was saved.
    pub dirty: bool,
    /// When the effects were last fitted to how the game is played.
    fitted: Option<Instant>,
}

impl Games {
    pub fn new(library: GameLibrary) -> Games {
        Games {
            library,
            ..Games::default()
        }
    }

    fn record(&self, key: &str) -> Option<&GameRecord> {
        self.library.games.get(key).or_else(|| self.seen.get(key))
    }

    /// A game the player cares about (they played it, or chose something
    /// for it): saved from now on.
    fn keep(&mut self, key: &str) -> Option<&mut GameRecord> {
        if let Some(r) = self.seen.remove(key) {
            self.library.insert(key.to_string(), r);
        }
        let r = self.library.games.get_mut(key)?;
        self.dirty = true;
        Some(r)
    }

    /// Follows the program in front (`None`: nothing, or not known).
    /// `now` is in seconds since 1970.
    pub fn follow(&mut self, exe: Option<&str>, now: u64) -> Followed {
        let mut out = Followed::default();
        let next = match exe {
            None => None,
            Some(exe) => {
                let key = key(exe);
                match self.current.as_ref() {
                    Some(c) if c.key == key => Some(Current {
                        in_front: true,
                        ..c.clone()
                    }),
                    _ if self.not_games.contains(&key) => None,
                    _ => {
                        if let Some(r) = self.library.games.get_mut(&key) {
                            r.played = now;
                            self.dirty = true;
                        }
                        match self.record(&key) {
                            Some(r) => Some(Current {
                                effects: r.effects(),
                                key,
                                in_front: true,
                            }),
                            None => {
                                // Not a game until it is known to be one.
                                if self.looking.is_none() {
                                    self.looking = Some(key);
                                    out.identify = Some(exe.to_string());
                                }
                                None
                            }
                        }
                    }
                }
            }
        };
        let id = |c: &Option<Current>| c.as_ref().map(|c| (c.key.clone(), c.effects));
        out.changed = id(&self.current) != id(&next);
        self.current = next;
        out
    }

    /// DualBridge itself is in front (being set up): the game stays the
    /// one just played, so its vibrations can be tried right away, but what
    /// the controllers do now is not how it is played.
    pub fn step_aside(&mut self) {
        if let Some(c) = self.current.as_mut() {
            c.in_front = false;
        }
    }

    /// The answer of [`identify`] about a program [`Games::follow`] asked
    /// about (`None`: not a game, or it could not be looked at).
    pub fn identified(&mut self, exe: &str, guess: Option<Guess>) {
        let key = key(exe);
        if self.looking.as_deref() == Some(key.as_str()) {
            self.looking = None;
        }
        match guess {
            Some(g) => {
                if self.seen.len() >= MAX_SEEN {
                    self.seen.clear();
                }
                self.seen.insert(key, GameRecord::new(exe, g));
            }
            None => {
                if self.not_games.len() >= MAX_SEEN {
                    self.not_games.clear();
                }
                self.not_games.insert(key);
            }
        }
    }

    /// Adds play to the game in front. A program only seen becomes a game
    /// played (saved) once it has had a few presses.
    pub fn add_play(&mut self, play: &UsageStats) {
        let Some(key) = self
            .current
            .as_ref()
            .filter(|c| c.in_front)
            .map(|c| c.key.clone())
        else {
            return;
        };
        if play.is_empty() {
            return;
        }
        if let Some(r) = self.library.games.get_mut(&key) {
            r.usage.add(play);
            self.dirty = true;
        } else if let Some(r) = self.seen.get_mut(&key) {
            r.usage.add(play);
            if r.usage.presses() >= PLAYED_PRESSES {
                self.keep(&key);
            }
        }
    }

    /// Fits the effects of the game being played to how it is played, at
    /// most every [`FIT_EVERY`]. Returns whether they changed.
    pub fn fit(&mut self, now: Instant) -> bool {
        if self
            .fitted
            .is_some_and(|t| now.saturating_duration_since(t) < FIT_EVERY)
        {
            return false;
        }
        self.fitted = Some(now);
        self.refit()
    }

    /// Fits the effects of the game being played now; whether they changed.
    fn refit(&mut self) -> bool {
        let Some(key) = self.current.as_ref().map(|c| c.key.clone()) else {
            return false;
        };
        let Some(effects) = self.record(&key).map(GameRecord::effects) else {
            return false;
        };
        let c = self.current.as_mut().expect("current game");
        let changed = c.effects != effects;
        c.effects = effects;
        changed
    }

    /// The player's choice of style for a game (`None`: its genre's).
    /// Returns whether the effects of the game being played changed.
    pub fn choose(&mut self, key: &str, style: Option<HapticStyle>) -> Result<bool, String> {
        if style.is_some_and(|s| s != HapticStyle::Off && !HapticStyle::PRESETS.contains(&s)) {
            return Err("a game takes a ready-made style or none".into());
        }
        self.keep(key).ok_or("unknown game")?.chosen = style;
        Ok(self.refit())
    }

    /// Forgets how a game is played: learning starts over.
    pub fn relearn(&mut self, key: &str) -> Result<bool, String> {
        self.keep(key).ok_or("unknown game")?.usage = UsageStats::default();
        Ok(self.refit())
    }

    /// Forgets a game; if it is still in front it is looked at again.
    pub fn forget(&mut self, key: &str) -> Result<bool, String> {
        let found = self.library.games.remove(key).is_some() | self.seen.remove(key).is_some();
        if !found {
            return Err("unknown game".into());
        }
        self.dirty = true;
        let current = self.current.as_ref().is_some_and(|c| c.key == key);
        if current {
            self.current = None;
        }
        Ok(current)
    }

    /// The game being played.
    pub fn current_view(&self) -> Option<GameView> {
        let c = self.current.as_ref()?;
        let saved = self.library.games.contains_key(&c.key);
        Some(GameView::new(&c.key, self.record(&c.key)?, true, saved))
    }

    /// Every game played, and the one being played, most recent first.
    pub fn list(&self) -> Vec<GameView> {
        let current = self.current.as_ref().map(|c| c.key.as_str());
        let mut list: Vec<(u64, GameView)> = self
            .library
            .games
            .iter()
            .map(|(k, r)| {
                (
                    r.played,
                    GameView::new(k, r, Some(k.as_str()) == current, true),
                )
            })
            .collect();
        if let Some((k, r)) = current.and_then(|k| Some((k, self.seen.get(k)?))) {
            list.push((r.played, GameView::new(k, r, true, false)));
        }
        list.sort_by(|a, b| b.1.current.cmp(&a.1.current).then(b.0.cmp(&a.0)));
        list.into_iter().map(|(_, v)| v).collect()
    }
}

/// Looks at an executable: which game it is, or `None` when it is not a
/// game. It reads files (the executable's version information, the files
/// next to it, the Steam library it comes from), so it runs on a thread of
/// its own.
pub fn identify(exe: &str) -> Option<Guess> {
    if !games::is_game(exe) {
        return None;
    }
    let (product, description) = version_strings(exe);
    let (steam_name, steam) = match steam::lookup(exe, &steam_dirs()) {
        Some((manifest, info)) => (Some(manifest.name), info),
        None => (None, None),
    };
    games::guess(&ExeFacts {
        path: exe.to_string(),
        product,
        description,
        steam_name,
        steam,
        web_app: is_web_app(exe),
    })
}

/// The executable is an Electron app: its page and scripts sit next to it.
fn is_web_app(exe: &str) -> bool {
    let Some(dir) = Path::new(exe)
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
    else {
        return false;
    };
    let res = dir.join("resources");
    res.join("app.asar").is_file()
        || res.join("electron.asar").is_file()
        || res.join("app").join("package.json").is_file()
}

/// Steam's own folders, where it keeps the store data of its games.
fn steam_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    #[cfg(windows)]
    dirs.extend(windows::steam_path());
    if let Some(p) = std::env::var_os("ProgramFiles(x86)") {
        dirs.push(PathBuf::from(p).join("Steam"));
    }
    dirs
}

/// The product name and description written in an executable.
fn version_strings(exe: &str) -> (Option<String>, Option<String>) {
    #[cfg(windows)]
    {
        windows::version_strings(exe)
    }
    #[cfg(not(windows))]
    {
        let _ = exe;
        (None, None)
    }
}

#[cfg(windows)]
mod windows {
    use std::path::PathBuf;

    use windows_sys::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
    };
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// The product name and file description of an executable's version
    /// information, in the first language it has them in.
    pub fn version_strings(exe: &str) -> (Option<String>, Option<String>) {
        let path = wide(exe);
        // SAFETY: the strings are null-terminated, `data` is as big as
        // Windows asked, and every pointer Windows returns points into
        // `data` with the length it gives.
        unsafe {
            let mut handle = 0;
            let size = GetFileVersionInfoSizeW(path.as_ptr(), &mut handle);
            if size == 0 || size > 4 << 20 {
                return (None, None);
            }
            let mut data = vec![0u8; size as usize];
            if GetFileVersionInfoW(path.as_ptr(), 0, size, data.as_mut_ptr().cast()) == 0 {
                return (None, None);
            }
            let block = data.as_ptr().cast();
            let mut langs: Vec<(u16, u16)> = Vec::new();
            let mut ptr = std::ptr::null_mut();
            let mut len = 0u32;
            let translation = wide("\\VarFileInfo\\Translation");
            if VerQueryValueW(block, translation.as_ptr(), &mut ptr, &mut len) != 0
                && !ptr.is_null()
            {
                // Pairs of language and code page, `len` bytes in all.
                let words = std::slice::from_raw_parts(ptr as *const u16, len as usize / 4 * 2);
                let (pairs, _) = words.as_chunks::<2>();
                langs.extend(pairs.iter().map(|&[lang, page]| (lang, page)));
            }
            // The usual ones, in case the list is missing.
            langs.extend([(0x0409, 0x04b0), (0x0409, 0x04e4), (0x0000, 0x04b0)]);
            let query = |name: &str| {
                langs.iter().find_map(|(lang, page)| {
                    let sub = wide(&format!("\\StringFileInfo\\{lang:04x}{page:04x}\\{name}"));
                    let mut ptr = std::ptr::null_mut();
                    let mut len = 0u32;
                    if VerQueryValueW(block, sub.as_ptr(), &mut ptr, &mut len) == 0
                        || ptr.is_null()
                        || len == 0
                    {
                        return None;
                    }
                    let chars = std::slice::from_raw_parts(ptr as *const u16, len as usize);
                    let end = chars.iter().position(|&c| c == 0).unwrap_or(chars.len());
                    let s = String::from_utf16_lossy(&chars[..end]).trim().to_string();
                    (!s.is_empty()).then_some(s)
                })
            };
            (query("ProductName"), query("FileDescription"))
        }
    }

    /// Where Steam is installed, as the registry says.
    pub fn steam_path() -> Option<PathBuf> {
        let key = wide("Software\\Valve\\Steam");
        let value = wide("SteamPath");
        let mut buf = [0u16; 1024];
        let mut size = (buf.len() * 2) as u32;
        // SAFETY: null-terminated strings, and a buffer of `size` bytes.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                buf.as_mut_ptr().cast(),
                &mut size,
            )
        };
        if status != 0 {
            return None;
        }
        let len = (size as usize / 2).min(buf.len());
        let end = buf[..len].iter().position(|&c| c == 0).unwrap_or(len);
        let path = String::from_utf16_lossy(&buf[..end]);
        (!path.is_empty()).then(|| PathBuf::from(path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dualbridge_core::state::{Buttons, ControllerState};

    const KART: &str = r"C:\Games\Turbo Kart Racers\TKR.exe";

    fn temp_dir(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("dualbridge-{name}-{}", std::process::id()))
    }

    /// `n` quick presses of `b`, as recorded.
    fn mashing(b: Buttons, n: u32) -> UsageStats {
        let mut rec = dualbridge_core::learn::UsageRecorder::new();
        let t0 = Instant::now();
        for i in 0..n as u64 {
            let at = |ms: u64| t0 + Duration::from_millis(i * 150 + ms);
            let down = ControllerState {
                buttons: b,
                ..ControllerState::default()
            };
            rec.update(&down, at(0));
            rec.update(&ControllerState::default(), at(40));
        }
        rec.take()
    }

    /// Follows `exe` and answers the look as [`identify`] would.
    fn follow_new(g: &mut Games, exe: &str) -> Followed {
        let out = g.follow(Some(exe), 100);
        assert_eq!(out.identify.as_deref(), Some(exe));
        g.identified(exe, identify(exe));
        g.follow(Some(exe), 100)
    }

    #[test]
    fn identifies_games_and_leaves_other_programs_out() {
        let g = identify(KART).unwrap();
        assert_eq!(g.name, "Turbo Kart Racers");
        assert_eq!(g.style, Some(HapticStyle::Racing));
        assert_eq!(g.source, Source::Name);
        assert_eq!(
            identify(r"C:\Program Files\Mozilla Firefox\firefox.exe"),
            None
        );
        // An Electron app, found by the files next to it.
        let dir = temp_dir("webapp");
        std::fs::create_dir_all(dir.join("resources")).unwrap();
        let exe = dir.join("Race Planner.exe");
        let exe = exe.to_str().unwrap();
        assert!(identify(exe).is_some());
        std::fs::write(dir.join("resources").join("app.asar"), b"").unwrap();
        assert_eq!(identify(exe), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn follows_the_game_in_front() {
        let mut g = Games::default();
        // A new program: no game until it is looked at, and one look at a
        // time.
        let out = g.follow(Some(KART), 100);
        assert_eq!(out.identify.as_deref(), Some(KART));
        assert!(!out.changed);
        assert_eq!(g.follow(Some("C:\\Other\\Other.exe"), 100).identify, None);
        assert_eq!(g.follow(Some(KART), 100).identify, None);
        g.identified(KART, identify(KART));
        let out = g.follow(Some(KART), 100);
        assert!(out.changed);
        let view = g.current_view().unwrap();
        assert_eq!(view.name, "Turbo Kart Racers");
        assert_eq!(view.effects.get("r2"), Some(&HapticEffect::Engine));
        assert!(!view.saved);
        assert_eq!(g.follow(Some(KART), 100), Followed::default());

        // DualBridge in front: the game stays, but is not being played.
        g.step_aside();
        g.add_play(&mashing(Buttons::CROSS, 20));
        assert_eq!(g.current_view().unwrap().learned, 0);

        // Not a game: nothing, and no second look.
        let fox = r"C:\Program Files\Mozilla Firefox\firefox.exe";
        let out = g.follow(Some(fox), 100);
        assert!(out.changed);
        g.identified(fox, identify(fox));
        assert_eq!(g.follow(Some(fox), 100), Followed::default());
        assert!(g.current.is_none());
        // Only seen, never played: not saved.
        assert!(g.library.games.is_empty() && !g.dirty);
        assert!(g.list().is_empty());
    }

    #[test]
    fn learns_saves_and_takes_the_players_choice() {
        let mut g = Games::default();
        let out = follow_new(&mut g, r"E:\Jeux\Ninja Brawl\NinjaBrawl.exe");
        assert!(out.changed);
        let key = g.current.as_ref().unwrap().key.clone();
        assert_eq!(
            g.current_view().unwrap().effects.get("cross"),
            Some(&HapticEffect::Tap)
        );

        // Played: saved. Cross is mashed, so it knocks instead of ticking,
        // once the effects are fitted again.
        g.add_play(&mashing(Buttons::CROSS, 12));
        assert!(g.dirty && g.library.games.contains_key(&key));
        let t0 = Instant::now();
        assert!(g.fit(t0));
        let view = g.current_view().unwrap();
        assert_eq!(view.effects.get("cross"), Some(&HapticEffect::Punch));
        assert_eq!(view.adapted, ["cross"]);
        assert!(view.saved && view.learned > 0);
        g.add_play(&mashing(Buttons::SQUARE, 12));
        assert!(!g.fit(t0 + Duration::from_secs(1)), "not again so soon");

        // The player's choice wins, and learning can start over.
        assert!(g.choose(&key, Some(HapticStyle::Auto)).is_err());
        assert!(g.choose(&key, Some(HapticStyle::Off)).unwrap());
        assert!(g.current_view().unwrap().effects.is_empty());
        assert!(g.choose(&key, None).unwrap());
        assert!(g.relearn(&key).unwrap());
        let view = g.current_view().unwrap();
        assert_eq!((view.learned, view.adapted.len()), (0, 0));
        assert!(g.choose("nothing", None).is_err());

        // Remembered across restarts, most recent first.
        let dir = temp_dir("library");
        let path = dir.join("games.json");
        write(&path, &g.library.to_json()).unwrap();
        let mut again = Games::new(GameLibrary::load(&path));
        let out = again.follow(Some(r"e:\jeux\ninja brawl\ninjabrawl.exe"), 200);
        assert!(out.changed && out.identify.is_none());
        assert_eq!(again.current_view().unwrap().name, "Ninja Brawl");
        assert_eq!(again.list()[0].key, key);
        std::fs::write(&path, "{broken").unwrap();
        assert_eq!(GameLibrary::load(&path), GameLibrary::default());
        assert!(path.with_extension("json.bak").exists());
        let _ = std::fs::remove_dir_all(dir);

        // Forgotten: looked at again.
        assert!(again.forget(&key).unwrap());
        assert!(again.current.is_none());
        assert!(again
            .follow(Some(r"E:\Jeux\Ninja Brawl\NinjaBrawl.exe"), 300)
            .identify
            .is_some());
    }

    #[test]
    fn remembers_the_games_played_last() {
        let mut lib = GameLibrary::default();
        for i in 0..MAX_GAMES + 3 {
            let mut r = GameRecord::new(
                "x.exe",
                Guess {
                    name: format!("Game {i}"),
                    style: None,
                    source: Source::Unknown,
                },
            );
            r.played = 1000 + i as u64;
            lib.insert(format!("game{i}.exe"), r);
        }
        assert_eq!(lib.games.len(), MAX_GAMES);
        assert!(!lib.games.contains_key("game0.exe"));
        assert!(lib
            .games
            .contains_key(&format!("game{}.exe", MAX_GAMES + 2)));
        // A game just added stays, even if its clock says otherwise.
        let mut old = lib.games["game5.exe"].clone();
        old.played = 0;
        lib.insert("new.exe".into(), old);
        assert!(lib.games.contains_key("new.exe"));
    }
}
