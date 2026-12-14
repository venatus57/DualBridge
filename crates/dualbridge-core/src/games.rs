//! Which game is being played and what kind of game it is, from its
//! executable: the `auto` vibration style follows its genre.
//!
//! [`guess`] looks, in this order, at:
//!
//! 1. DualBridge's own list of games ([`known`]);
//! 2. the game's Steam store tags ("FPS", "Racing", "Fighting"...), when it
//!    was started from a Steam library ([`crate::steam`]);
//! 3. the words of its names: the Steam name, the product name written in
//!    the executable, its folders and its file name ("Turbo Kart Racers",
//!    "Ninja Brawl"...).
//!
//! Programs that are not games (Windows itself, browsers, launchers, chat
//! and media apps, work tools) are left out ([`is_game`]), and so are web
//! apps (Electron) that neither the list nor Steam call a game.

use serde::{Deserialize, Serialize};

use crate::haptics::HapticStyle;
use crate::steam::AppInfo;

/// Where the genre of a game comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// DualBridge's own list of games.
    Known,
    /// Its Steam store tags.
    Steam,
    /// The words of its name.
    Name,
    /// Nothing told it.
    #[default]
    Unknown,
}

/// What DualBridge makes of a game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guess {
    /// Its name, as shown to the player.
    pub name: String,
    /// The style that suits its genre; `None` when the genre is unknown.
    pub style: Option<HapticStyle>,
    pub source: Source,
}

/// What is known about an executable (the app gathers it).
#[derive(Debug, Clone, Default)]
pub struct ExeFacts {
    /// Its full path.
    pub path: String,
    /// The product name and description written in it (Windows version
    /// information).
    pub product: Option<String>,
    pub description: Option<String>,
    /// Its name in the manifest of the Steam library it comes from.
    pub steam_name: Option<String>,
    /// What the Steam store says about it.
    pub steam: Option<AppInfo>,
    /// The files next to it make it a web app (Electron: Discord, Notion,
    /// VS Code...).
    pub web_app: bool,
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
    ("eldenring.exe", "Elden Ring", HapticStyle::Fighting),
    ("sekiro.exe", "Sekiro", HapticStyle::Fighting),
    ("deadcells.exe", "Dead Cells", HapticStyle::Fighting),
    ("hades.exe", "Hades", HapticStyle::Fighting),
    ("hades2.exe", "Hades II", HapticStyle::Fighting),
    (
        "fortniteclient-win64-shipping.exe",
        "Fortnite",
        HapticStyle::Shooter,
    ),
    ("r5apex.exe", "Apex Legends", HapticStyle::Shooter),
    ("overwatch.exe", "Overwatch 2", HapticStyle::Shooter),
    ("destiny2.exe", "Destiny 2", HapticStyle::Shooter),
    ("haloinfinite.exe", "Halo Infinite", HapticStyle::Shooter),
    ("cs2.exe", "Counter-Strike 2", HapticStyle::Shooter),
    (
        "valorant-win64-shipping.exe",
        "Valorant",
        HapticStyle::Shooter,
    ),
    ("cod.exe", "Call of Duty", HapticStyle::Shooter),
    ("tslgame.exe", "PUBG: Battlegrounds", HapticStyle::Shooter),
    ("helldivers2.exe", "Helldivers 2", HapticStyle::Shooter),
    ("forzahorizon5.exe", "Forza Horizon 5", HapticStyle::Racing),
    ("forzahorizon4.exe", "Forza Horizon 4", HapticStyle::Racing),
    ("trackmania.exe", "Trackmania", HapticStyle::Racing),
    ("rocketleague.exe", "Rocket League", HapticStyle::Racing),
    (
        "eurotrucks2.exe",
        "Euro Truck Simulator 2",
        HapticStyle::Racing,
    ),
];

/// The game an executable (a file name or a full path) belongs to, if
/// DualBridge knows it: its name and the style that suits it.
pub fn known(exe: &str) -> Option<(&'static str, HapticStyle)> {
    let file = file_name(exe);
    KNOWN_GAMES
        .iter()
        .find(|(e, _, _)| e.eq_ignore_ascii_case(file))
        .map(|&(_, name, style)| (name, style))
}

/// A game DualBridge knows, by its name ("Brawlhalla").
fn known_by_name(name: &str) -> Option<(&'static str, HapticStyle)> {
    let name = words(name);
    KNOWN_GAMES
        .iter()
        .find(|(_, n, _)| words(n) == name)
        .map(|&(_, name, style)| (name, style))
}

/// Programs that are not games, by executable name (lowercase).
const NOT_GAMES: &[&str] = &[
    // Windows.
    "explorer.exe",
    "applicationframehost.exe",
    "searchhost.exe",
    "searchapp.exe",
    "shellexperiencehost.exe",
    "startmenuexperiencehost.exe",
    "lockapp.exe",
    "textinputhost.exe",
    "systemsettings.exe",
    "taskmgr.exe",
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "windowsterminal.exe",
    "wt.exe",
    "conhost.exe",
    "notepad.exe",
    "mspaint.exe",
    "snippingtool.exe",
    "calculatorapp.exe",
    "photos.exe",
    "microsoft.photos.exe",
    "mmc.exe",
    "regedit.exe",
    "control.exe",
    "rundll32.exe",
    "dllhost.exe",
    "msiexec.exe",
    "openwith.exe",
    "werfault.exe",
    "sndvol.exe",
    "osk.exe",
    "magnify.exe",
    "screenclippinghost.exe",
    "widgets.exe",
    "phoneexperiencehost.exe",
    "onedrive.exe",
    "winstore.app.exe",
    "msedgewebview2.exe",
    // Browsers.
    "chrome.exe",
    "msedge.exe",
    "firefox.exe",
    "opera.exe",
    "brave.exe",
    "vivaldi.exe",
    "iexplore.exe",
    "arc.exe",
    "zen.exe",
    "librewolf.exe",
    // Stores and launchers.
    "steam.exe",
    "steamwebhelper.exe",
    "epicgameslauncher.exe",
    "eadesktop.exe",
    "origin.exe",
    "upc.exe",
    "ubisoftconnect.exe",
    "battle.net.exe",
    "galaxyclient.exe",
    "riotclientservices.exe",
    "riotclientux.exe",
    "leagueclient.exe",
    "leagueclientux.exe",
    "xboxpcapp.exe",
    "gamebar.exe",
    "playnite.desktopapp.exe",
    "playnite.fullscreenapp.exe",
    "amazon games ui.exe",
    "itch.exe",
    "heroic.exe",
    "socialclubhelper.exe",
    "vrmonitor.exe",
    "vrserver.exe",
    "oculusclient.exe",
    // Chat, media and streaming.
    "discord.exe",
    "discordptb.exe",
    "discordcanary.exe",
    "teams.exe",
    "ms-teams.exe",
    "slack.exe",
    "zoom.exe",
    "skype.exe",
    "whatsapp.exe",
    "telegram.exe",
    "signal.exe",
    "spotify.exe",
    "vlc.exe",
    "wmplayer.exe",
    "obs64.exe",
    "obs32.exe",
    "streamlabs obs.exe",
    "parsecd.exe",
    "moonlight.exe",
    "teamspeak.exe",
    "ts3client_win64.exe",
    "mumble.exe",
    "element.exe",
    "guilded.exe",
    "viber.exe",
    "messenger.exe",
    "wechat.exe",
    "line.exe",
    "deezer.exe",
    "tidal.exe",
    "applemusic.exe",
    "itunes.exe",
    "foobar2000.exe",
    "aimp.exe",
    "musicbee.exe",
    "mpc-hc64.exe",
    "mpc-be64.exe",
    "potplayermini64.exe",
    "audacity.exe",
    "reaper.exe",
    "fl64.exe",
    "handbrake.exe",
    "resolve.exe",
    "kdenlive.exe",
    "shotcut.exe",
    "nvidia share.exe",
    // Images and 3D.
    "gimp.exe",
    "gimp-2.10.exe",
    "gimp-3.0.exe",
    "krita.exe",
    "inkscape.exe",
    "paintdotnet.exe",
    "photoshop.exe",
    "illustrator.exe",
    "afterfx.exe",
    "adobe premiere pro.exe",
    "lightroom.exe",
    "blender.exe",
    "figma.exe",
    // Work.
    "code.exe",
    "devenv.exe",
    "notepad++.exe",
    "sublime_text.exe",
    "winword.exe",
    "excel.exe",
    "powerpnt.exe",
    "outlook.exe",
    "onenote.exe",
    "acrobat.exe",
    "acrord32.exe",
    "notion.exe",
    "obsidian.exe",
    "7zfm.exe",
    "winrar.exe",
    "soffice.exe",
    "soffice.bin",
    "thunderbird.exe",
    "olk.exe",
    "evernote.exe",
    "idea64.exe",
    "pycharm64.exe",
    "rider64.exe",
    "clion64.exe",
    "webstorm64.exe",
    "studio64.exe",
    "cursor.exe",
    "zed.exe",
    "unity hub.exe",
    "unity.exe",
    "unrealeditor.exe",
    "ue4editor.exe",
    "githubdesktop.exe",
    "postman.exe",
    "docker desktop.exe",
    // System tools.
    "keepass.exe",
    "keepassxc.exe",
    "1password.exe",
    "bitwarden.exe",
    "qbittorrent.exe",
    "utorrent.exe",
    "everything.exe",
    "sharex.exe",
    "greenshot.exe",
    "lightshot.exe",
    "teamviewer.exe",
    "anydesk.exe",
    "rustdesk.exe",
    "putty.exe",
    "filezilla.exe",
    "winscp.exe",
    "vmware.exe",
    "vmplayer.exe",
    "virtualbox.exe",
    "virtualboxvm.exe",
    "wireshark.exe",
    "procexp.exe",
    "procexp64.exe",
    "hwinfo64.exe",
    "cpuz.exe",
    "gpu-z.exe",
    // Controller, overlay and wallpaper tools.
    "ds4windows.exe",
    "x360ce.exe",
    "steelseriesgg.exe",
    "icue.exe",
    "nvidia app.exe",
    "nvcontainer.exe",
    "msiafterburner.exe",
    "rtss.exe",
    "wallpaper32.exe",
    "wallpaper64.exe",
    "lively.exe",
    "lghub.exe",
    "razer synapse.exe",
    "razercentral.exe",
    "armourycrate.exe",
    "msi center.exe",
    "nvidia broadcast.exe",
    "voicemeeter.exe",
    "voicemeeterpro.exe",
    "voicemeeter8.exe",
    "streamdeck.exe",
    "dualbridge.exe",
];

/// Whether a program may be a game: not part of Windows, nor a browser, a
/// store, a launcher, an installer, a chat, media or work app, nor a
/// controller tool.
pub fn is_game(exe: &str) -> bool {
    let parts: Vec<&str> = exe.split(['/', '\\']).filter(|p| !p.is_empty()).collect();
    let Some(file) = parts.last() else {
        return false;
    };
    // X:\Windows\...
    if parts.len() > 2 && parts[0].ends_with(':') && parts[1].eq_ignore_ascii_case("windows") {
        return false;
    }
    let file = file.to_ascii_lowercase();
    let stem = file.strip_suffix(".exe").unwrap_or(&file);
    let tool = [
        "launcher",
        "updater",
        "setup",
        "installer",
        "crashreporter",
        "crashhandler",
    ]
    .iter()
    .any(|end| stem.ends_with(end))
        || stem.starts_with("unins");
    !tool && !NOT_GAMES.contains(&file.as_str())
}

/// Steam store tags that tell a genre.
const STEAM_TAGS: &[(u32, HapticStyle)] = &[
    (1663, HapticStyle::Shooter),   // FPS
    (1774, HapticStyle::Shooter),   // Shooter
    (3814, HapticStyle::Shooter),   // Third-Person Shooter
    (699, HapticStyle::Racing),     // Racing
    (1644, HapticStyle::Racing),    // Driving
    (1743, HapticStyle::Fighting),  // Fighting
    (4736, HapticStyle::Fighting),  // 2D Fighter
    (4158, HapticStyle::Fighting),  // Beat 'em up
    (1646, HapticStyle::Fighting),  // Hack and Slash
    (1625, HapticStyle::Fighting),  // Platformer
    (29482, HapticStyle::Fighting), // Souls-like
    (1628, HapticStyle::Fighting),  // Metroidvania
];
/// The Steam store's "Racing" genre.
const STEAM_RACING_GENRE: u32 = 9;
/// Tags looked at: they come most voted first.
const STEAM_TAGS_READ: usize = 20;

/// The style the Steam store tags of a game suggest. Tags count less and
/// less down the list.
fn steam_style(info: &AppInfo) -> Option<HapticStyle> {
    const STYLES: [HapticStyle; 3] = [
        HapticStyle::Fighting,
        HapticStyle::Shooter,
        HapticStyle::Racing,
    ];
    let mut score = [0.0f32; 3];
    let mut add = |style: HapticStyle, w: f32| {
        if let Some(i) = STYLES.iter().position(|s| *s == style) {
            score[i] += w;
        }
    };
    for (pos, tag) in info.tags.iter().take(STEAM_TAGS_READ).enumerate() {
        if let Some((_, style)) = STEAM_TAGS.iter().find(|(t, _)| t == tag) {
            add(*style, 1.0 / (1.0 + pos as f32 / 4.0));
        }
    }
    if info.genres.contains(&STEAM_RACING_GENRE) {
        add(HapticStyle::Racing, 0.8);
    }
    let (best, top) = score.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1))?;
    (*top > 0.0).then_some(STYLES[best])
}

/// Words that tell a game's genre.
const WORDS: &[(HapticStyle, &[&str])] = &[
    (
        HapticStyle::Racing,
        &[
            "racing",
            "racer",
            "racers",
            "race",
            "races",
            "rally",
            "rallycross",
            "kart",
            "karts",
            "karting",
            "drift",
            "drifting",
            "motorsport",
            "motorsports",
            "nascar",
            "motogp",
            "formula",
            "f1",
            "grand prix",
            "need for speed",
            "nfs",
            "forza",
            "dirt",
            "assetto corsa",
            "trackmania",
            "wreckfest",
            "burnout",
            "beamng",
            "carx",
            "the crew",
            "truck",
            "trucks",
            "trucking",
            "driving",
            "driver",
            "motocross",
            "speedway",
            "dragster",
            "rocket league",
        ],
    ),
    (
        HapticStyle::Shooter,
        &[
            "shooter",
            "shooters",
            "shoot",
            "shooting",
            "shootout",
            "fps",
            "gun",
            "guns",
            "gunfire",
            "gunner",
            "bullet",
            "bullets",
            "sniper",
            "warfare",
            "battlefield",
            "battlefront",
            "call of duty",
            "cod",
            "black ops",
            "counter strike",
            "cs2",
            "csgo",
            "valorant",
            "apex",
            "overwatch",
            "halo",
            "destiny",
            "doom",
            "quake",
            "wolfenstein",
            "borderlands",
            "far cry",
            "farcry",
            "titanfall",
            "rainbow six",
            "pubg",
            "battlegrounds",
            "tarkov",
            "splitgate",
            "the finals",
            "fortnite",
            "warframe",
            "gears",
            "payday",
            "left 4 dead",
            "deep rock",
            "helldivers",
            "bioshock",
            "crysis",
            "stalker",
            "metro exodus",
            "insurgency",
            "arma",
            "ready or not",
            "xdefiant",
            "delta force",
            "marvel rivals",
            "paladins",
            "team fortress",
            "hunt showdown",
            "ghost recon",
            "the division",
            "superhot",
            "ultrakill",
            "serious sam",
            "hotline miami",
            "gungeon",
            "risk of rain",
            "contra",
            "metal slug",
        ],
    ),
    (
        HapticStyle::Fighting,
        &[
            // Fighting games.
            "fighter",
            "fighters",
            "fighting",
            "fight",
            "brawl",
            "brawler",
            "brawlers",
            "brawlhalla",
            "tekken",
            "kombat",
            "soulcalibur",
            "soul calibur",
            "guilty gear",
            "blazblue",
            "skullgirls",
            "multiversus",
            "rivals of aether",
            "king of fighters",
            "samurai shodown",
            "dragon ball",
            "naruto",
            "melty blood",
            "granblue",
            "dead or alive",
            "boxing",
            "wrestling",
            "wwe",
            "ufc",
            "karate",
            "kung fu",
            "martial",
            // Action and platform games: jumps, hits, dodges and dashes.
            "ninja",
            "samurai",
            "sword",
            "swords",
            "blade",
            "knight",
            "knights",
            "souls",
            "elden ring",
            "sekiro",
            "nioh",
            "lies of p",
            "devil may cry",
            "bayonetta",
            "god of war",
            "hades",
            "dead cells",
            "celeste",
            "cuphead",
            "platformer",
            "metroidvania",
            "fall guys",
            "stumble guys",
            "sonic",
            "rayman",
            "crash bandicoot",
            "spyro",
            "beat em up",
            "streets of rage",
            "hack and slash",
            "warriors",
            "smash",
            "jump",
        ],
    ),
];

/// The style the words of a name suggest: the genre with the most words in
/// it.
fn word_style(name: &str) -> Option<HapticStyle> {
    let text = words(name);
    let hits = |list: &[&str]| list.iter().filter(|w| text.contains(&words(w))).count();
    WORDS
        .iter()
        .map(|(style, list)| (*style, hits(list)))
        .filter(|(_, n)| *n > 0)
        .max_by_key(|(_, n)| *n)
        .map(|(style, _)| style)
}

/// The words of a name, lowercase, with a space before and after each:
/// "StreetFighter6" and "street_fighter_6" both give " street fighter 6 ".
pub(crate) fn words(name: &str) -> String {
    let mut out = String::from(" ");
    let mut prev: Option<char> = None;
    for c in name.chars() {
        if !c.is_alphanumeric() {
            if !out.ends_with(' ') {
                out.push(' ');
            }
            prev = None;
            continue;
        }
        if let Some(p) = prev {
            let boundary = (p.is_lowercase() && c.is_uppercase())
                || (p.is_alphabetic() && c.is_numeric())
                || (p.is_numeric() && c.is_alphabetic());
            if boundary {
                out.push(' ');
            }
        }
        out.extend(c.to_lowercase());
        prev = Some(c);
    }
    if !out.ends_with(' ') {
        out.push(' ');
    }
    out
}

/// What DualBridge makes of an executable: `None` when it is not a game.
pub fn guess(facts: &ExeFacts) -> Option<Guess> {
    if !is_game(&facts.path) || facts.steam.as_ref().is_some_and(AppInfo::is_not_a_game) {
        return None;
    }
    let names = facts.names();
    let known = known(&facts.path).or_else(|| names.iter().find_map(|n| known_by_name(n)));
    if let Some((name, style)) = known {
        return Some(Guess {
            name: name.to_string(),
            style: Some(style),
            source: Source::Known,
        });
    }
    if facts.web_app && facts.steam.is_none() {
        // Almost always an app: only Steam is believed to say otherwise.
        return None;
    }
    let name = facts.display_name();
    let (style, source) = if let Some(s) = facts.steam.as_ref().and_then(steam_style) {
        (Some(s), Source::Steam)
    } else if let Some(s) = names.iter().find_map(|n| word_style(n)) {
        // The most precise name (the Steam one, then the product...) wins.
        (Some(s), Source::Name)
    } else {
        (None, Source::Unknown)
    };
    Some(Guess {
        name,
        style,
        source,
    })
}

/// Product names that say nothing about the game (engines, runtimes...).
const GENERIC_NAMES: &[&str] = &[
    "bootstrappackagedgame",
    "unreal engine",
    "ue4game",
    "ue5game",
    "unrealgame",
    "unity",
    "unity player",
    "unityplayer",
    "game",
    "launcher",
    "application",
    "app",
    "client",
    "main",
    "start",
    "player",
    "electron",
    "nw.js",
    "java(tm) platform se binary",
    "openjdk platform binary",
    "java platform se binary",
    "python",
    "godot engine",
    "love",
    "mono",
];

/// Folders that say nothing about the game they hold.
const GENERIC_FOLDERS: &[&str] = &[
    "bin",
    "bin64",
    "bin32",
    "binaries",
    "win64",
    "win32",
    "wingdk",
    "x64",
    "x86",
    "x86_64",
    "amd64",
    "game",
    "games",
    "jeux",
    "common",
    "steamapps",
    "steam",
    "steamlibrary",
    "program files",
    "program files (x86)",
    "epic games",
    "xboxgames",
    "gog games",
    "release",
    "retail",
    "_retail_",
    "shipping",
    "client",
    "content",
    "data",
    "windows",
    "windowsnoeditor",
    "app",
    "current",
    "live",
    "build",
    "engine",
    "programs",
    "local",
    "appdata",
    "roaming",
    "users",
    "desktop",
    "downloads",
];

/// Endings of executable names that say nothing about the game.
const EXE_ENDINGS: &[&str] = &[
    "-win64-shipping",
    "-wingdk-shipping",
    "-shipping",
    "_x64",
    "-x64",
    ".x64",
    "_win64",
    "-win64",
];

impl ExeFacts {
    /// Every name that tells something about the game, the most precise
    /// first.
    fn names(&self) -> Vec<&str> {
        let mut names: Vec<&str> = Vec::new();
        let steam = self.steam.as_ref().and_then(|s| s.name.as_deref());
        let written = [
            steam,
            self.steam_name.as_deref(),
            self.product.as_deref(),
            self.description.as_deref(),
        ];
        names.extend(written.into_iter().flatten().filter(|n| meaningful(n)));
        names.extend(self.folders());
        names.push(self.stem());
        names
    }

    /// The name shown to the player.
    fn display_name(&self) -> String {
        let steam = self.steam.as_ref().and_then(|s| s.name.as_deref());
        let written = [
            steam,
            self.steam_name.as_deref(),
            self.product.as_deref(),
            self.description.as_deref(),
        ];
        if let Some(n) = written.into_iter().flatten().find(|n| meaningful(n)) {
            return n.trim().to_string();
        }
        // A folder named like the executable is usually spelled better
        // ("Cozy Farm" for "CozyFarm.exe").
        let stem = self.stem();
        let folder = self.folders().into_iter().find(|f| related(f, stem));
        if let Some(folder) = folder {
            // Unreal games keep their files in "<Name>Game".
            let folder = match folder.strip_suffix("Game") {
                Some(base) if base.len() >= 3 && !base.contains(' ') => base,
                _ => folder,
            };
            return pretty(folder);
        }
        pretty(stem)
    }

    /// The executable's name without its extension and engine endings.
    fn stem(&self) -> &str {
        let file = file_name(&self.path);
        let mut stem = match file.rsplit_once('.') {
            Some((s, ext)) if ext.eq_ignore_ascii_case("exe") => s,
            _ => file,
        };
        for end in EXE_ENDINGS {
            let cut = stem.len().checked_sub(end.len()).filter(|&i| i > 0);
            if let Some(i) = cut {
                if stem
                    .get(i..)
                    .is_some_and(|tail| tail.eq_ignore_ascii_case(end))
                {
                    stem = &stem[..i];
                }
            }
        }
        stem
    }

    /// The folders above the executable that may be named after the game
    /// (closest first, a few levels up). User folders (`C:\Users\<name>`)
    /// are not.
    fn folders(&self) -> Vec<&str> {
        let mut parts: Vec<&str> = self
            .path
            .split(['/', '\\'])
            .filter(|p| !p.is_empty())
            .collect();
        parts.pop();
        let parent_is_users = |i: usize| {
            i > 0 && matches!(parts[i - 1].to_ascii_lowercase().as_str(), "users" | "home")
        };
        (0..parts.len())
            .rev()
            .take(5)
            .filter(|&i| !parts[i].ends_with(':') && !parent_is_users(i))
            .map(|i| parts[i])
            .filter(|f| !GENERIC_FOLDERS.contains(&f.to_ascii_lowercase().as_str()))
            .take(2)
            .collect()
    }
}

/// Whether a folder and an executable seem named after the same thing: one
/// holds the other, they start alike ("MyFarmGame", "MyFarmClient"), or
/// the executable is named after the folder's initials ("TKR" for "Turbo
/// Kart Racers", "GTA5" for "Grand Theft Auto V").
fn related(folder: &str, stem: &str) -> bool {
    let squash = |s: &str| -> Vec<char> {
        s.chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect()
    };
    let (f, s) = (squash(folder), squash(stem));
    if f.is_empty() || s.is_empty() {
        return false;
    }
    let common = f.iter().zip(&s).take_while(|(a, b)| a == b).count();
    let holds = |a: &[char], b: &[char]| b.len() >= 3 && a.windows(b.len()).any(|w| w == b);
    let initials: Vec<char> = words(folder)
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .collect();
    let letters: Vec<char> = s
        .iter()
        .copied()
        .take_while(|c| c.is_alphabetic())
        .collect();
    let abbreviated = letters.len() >= 2 && initials.starts_with(&letters);
    common >= 4 || holds(&f, &s) || holds(&s, &f) || abbreviated
}

/// A product name that is not empty nor generic.
fn meaningful(name: &str) -> bool {
    let n = name.trim().to_ascii_lowercase();
    !n.is_empty() && !GENERIC_NAMES.contains(&n.as_str()) && n.chars().any(char::is_alphabetic)
}

/// A file or folder name made readable: "hollow_knight" gives "Hollow
/// Knight", "SuperKartRacers" gives "Super Kart Racers".
fn pretty(raw: &str) -> String {
    let spaced = raw.contains(' ');
    let mut out = String::new();
    let mut prev: Option<char> = None;
    for c in raw.chars() {
        let c = if c == '_' { ' ' } else { c };
        if c == ' ' {
            if !out.is_empty() && !out.ends_with(' ') {
                out.push(' ');
            }
            prev = None;
            continue;
        }
        if let Some(p) = prev {
            if !spaced && p.is_lowercase() && c.is_uppercase() {
                out.push(' ');
            }
        }
        out.push(c);
        prev = Some(c);
    }
    let out = out.trim().to_string();
    if out.chars().any(char::is_uppercase) {
        return out;
    }
    // All lowercase: capitalize each word.
    out.split(' ')
        .map(|w| {
            let mut cs = w.chars();
            cs.next()
                .map(|f| f.to_uppercase().chain(cs).collect::<String>())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exe(path: &str) -> ExeFacts {
        ExeFacts {
            path: path.to_string(),
            ..ExeFacts::default()
        }
    }

    fn style(facts: &ExeFacts) -> (Option<HapticStyle>, Source) {
        let g = guess(facts).unwrap();
        (g.style, g.source)
    }

    #[test]
    fn words_split_names() {
        assert_eq!(words("StreetFighter6"), " street fighter 6 ");
        assert_eq!(words("street_fighter_6.exe"), " street fighter 6 exe ");
        assert_eq!(words("  Beat 'em up!"), " beat em up ");
        assert_eq!(words("PUBG"), " pubg ");
        assert_eq!(words("F1_24"), " f 1 24 ");
        assert_eq!(words(""), " ");
        // Every word of the lists means something, once.
        for (_, list) in WORDS {
            for (i, w) in list.iter().enumerate() {
                assert!(!words(w).trim().is_empty(), "{w}");
                assert!(!list[..i].contains(w), "{w} twice");
            }
        }
    }

    #[test]
    fn programs_that_are_not_games() {
        for path in [
            r"C:\Windows\explorer.exe",
            r"C:\WINDOWS\System32\notepad.exe",
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            r"C:\Program Files (x86)\Steam\steam.exe",
            r"C:\Program Files (x86)\Steam\bin\cef\cef.win7x64\steamwebhelper.exe",
            r"C:\Users\me\AppData\Local\Discord\app-1.0.9\Discord.exe",
            r"C:\Games\Something\SomethingLauncher.exe",
            r"C:\Games\Something\unins000.exe",
            r"C:\Users\me\Downloads\DualBridge_0.5.0_x64-setup.exe",
            "",
        ] {
            assert!(!is_game(path), "{path}");
            assert_eq!(guess(&exe(path)), None, "{path}");
        }
        assert!(is_game(r"D:\Games\Windows Racer\WinRacer.exe"));
        assert!(is_game(
            r"C:\Program Files (x86)\Steam\steamapps\common\Brawlhalla\Brawlhalla.exe"
        ));
        // An application on Steam (Wallpaper Engine...).
        let app = ExeFacts {
            steam: Some(AppInfo {
                kind: Some("application".into()),
                ..AppInfo::default()
            }),
            ..exe(r"D:\SteamLibrary\steamapps\common\wallpaper_engine\ui32.exe")
        };
        assert_eq!(guess(&app), None);
        // A web app is not a game, unless the list or Steam says so.
        let web = |path: &str| ExeFacts {
            web_app: true,
            ..exe(path)
        };
        let timer = r"C:\Users\me\AppData\Local\Programs\Race Timer\Race Timer.exe";
        assert_eq!(guess(&web(timer)), None);
        assert!(guess(&web(r"C:\Games\Brawlhalla\Brawlhalla.exe")).is_some());
        let on_steam = ExeFacts {
            steam: Some(AppInfo {
                kind: Some("game".into()),
                ..AppInfo::default()
            }),
            ..web(r"D:\SteamLibrary\steamapps\common\Idle Racer\Idle Racer.exe")
        };
        assert_eq!(style(&on_steam), (Some(HapticStyle::Racing), Source::Name));
        // The list is lowercase, each program once.
        for (i, name) in NOT_GAMES.iter().enumerate() {
            assert_eq!(*name, name.to_lowercase(), "{name}");
            assert!(!NOT_GAMES[..i].contains(name), "{name} twice");
        }
    }

    #[test]
    fn known_games_by_executable_or_name() {
        let b = guess(&exe(
            r"C:\Program Files (x86)\Steam\steamapps\common\Brawlhalla\Brawlhalla.exe",
        ))
        .unwrap();
        assert_eq!(b.name, "Brawlhalla");
        assert_eq!(
            (b.style, b.source),
            (Some(HapticStyle::Fighting), Source::Known)
        );
        assert_eq!(
            known("R5Apex.exe"),
            Some(("Apex Legends", HapticStyle::Shooter))
        );
        assert_eq!(known("notepad.exe"), None);
        // Another executable, but Steam names the game.
        let rl = ExeFacts {
            steam_name: Some("Rocket League".into()),
            ..exe(r"D:\SteamLibrary\steamapps\common\rocketleague\Binaries\Win64\RL.exe")
        };
        assert_eq!(style(&rl), (Some(HapticStyle::Racing), Source::Known));
    }

    #[test]
    fn steam_tags_tell_the_genre() {
        let with_tags = |tags: &[u32], genres: &[u32]| ExeFacts {
            steam_name: Some("Something".into()),
            steam: Some(AppInfo {
                name: Some("Something Deluxe".into()),
                kind: Some("game".into()),
                tags: tags.to_vec(),
                genres: genres.to_vec(),
            }),
            ..exe(r"D:\SteamLibrary\steamapps\common\Something\Something.exe")
        };
        // FPS, Multiplayer, Shooter.
        let g = guess(&with_tags(&[1663, 3859, 1774], &[1])).unwrap();
        assert_eq!(g.name, "Something Deluxe");
        assert_eq!(
            (g.style, g.source),
            (Some(HapticStyle::Shooter), Source::Steam)
        );
        // Souls-like and Open World.
        assert_eq!(
            style(&with_tags(&[29482, 1695], &[])).0,
            Some(HapticStyle::Fighting)
        );
        // The Racing genre, without tags.
        assert_eq!(style(&with_tags(&[], &[9])).0, Some(HapticStyle::Racing));
        // Open World, Shooter far down, Racing and Driving: the most voted
        // tags weigh more.
        assert_eq!(
            style(&with_tags(
                &[1695, 19, 699, 1644, 3859, 4182, 1662, 1774],
                &[]
            ))
            .0,
            Some(HapticStyle::Racing)
        );
        // Tags that tell nothing: the words of the name are tried next.
        let puzzle = ExeFacts {
            steam_name: Some("Puzzle Kart".into()),
            ..with_tags(&[1664], &[])
        };
        assert_eq!(style(&puzzle), (Some(HapticStyle::Racing), Source::Name));
    }

    #[test]
    fn names_tell_the_genre() {
        assert_eq!(
            style(&exe(r"C:\Games\TurboKartRacers\TKR.exe")),
            (Some(HapticStyle::Racing), Source::Name)
        );
        assert_eq!(
            style(&exe(
                r"E:\Jeux\Ninja Brawl\Binaries\Win64\NB-Win64-Shipping.exe"
            ))
            .0,
            Some(HapticStyle::Fighting)
        );
        let product = ExeFacts {
            product: Some("Bullet Storm Arena".into()),
            ..exe(r"C:\Games\bsa\bsa.exe")
        };
        let g = guess(&product).unwrap();
        assert_eq!(g.name, "Bullet Storm Arena");
        assert_eq!(g.style, Some(HapticStyle::Shooter));
        // Whole words only: "embrace" has no "race" in it.
        let unknown = guess(&exe(r"C:\Games\Embrace\Embrace.exe")).unwrap();
        assert_eq!((unknown.style, unknown.source), (None, Source::Unknown));
        assert_eq!(unknown.name, "Embrace");
    }

    #[test]
    fn readable_names() {
        let name = |path: &str| guess(&exe(path)).unwrap().name;
        assert_eq!(
            name(r"C:\Games\Cozy Farm\Binaries\Win64\CozyFarm-Win64-Shipping.exe"),
            "Cozy Farm"
        );
        assert_eq!(name(r"C:\Games\Win64\cozy_farm.exe"), "Cozy Farm");
        assert_eq!(
            name(
                r"C:\Program Files\Epic Games\MyFarm\MyFarmGame\Binaries\Win64\MyFarmClient-Win64-Shipping.exe"
            ),
            "My Farm"
        );
        assert_eq!(name("/opt/cozyfarm"), "Cozyfarm");
        // Executables named after initials.
        assert_eq!(
            name(r"C:\Games\Turbo Kart Racers\TKR.exe"),
            "Turbo Kart Racers"
        );
        assert_eq!(
            name(r"D:\Jeux\Grand Theft Auto V\GTA5.exe"),
            "Grand Theft Auto V"
        );
        assert_eq!(name(r"C:\Games\Big Folder\x.exe"), "X");
        // Not the player's own folder.
        assert_eq!(
            name(r"C:\Users\Kim\Desktop\SuperKartRacers.exe"),
            "Super Kart Racers"
        );
        assert_eq!(name(r"C:\Users\Kim\jeu_été_x64.exe"), "Jeu Été");
        // Engine names are not the game's.
        let unity = ExeFacts {
            product: Some("Unity Player".into()),
            ..exe(r"C:\Games\Cozy Farm\CozyFarm.exe")
        };
        assert_eq!(guess(&unity).unwrap().name, "Cozy Farm");
        assert_eq!(pretty("ELDEN RING"), "ELDEN RING");
    }
}
