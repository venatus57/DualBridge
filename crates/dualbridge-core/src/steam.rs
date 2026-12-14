//! What Steam knows about an installed game: its name, its type (a game or
//! an application) and its store tags ("FPS", "Racing", "Fighting"...),
//! from which [`crate::games`] tells its genre.
//!
//! Everything comes from files already on the player's computer:
//!
//! - each Steam library has an app manifest for every installed game,
//!   `steamapps/appmanifest_<id>.acf` (text), with its id, name and folder;
//! - Steam keeps the store data of the apps it knows in
//!   `appcache/appinfo.vdf` (binary), store tags included.
//!
//! These formats are Steam's own and may change: every reader here checks
//! its bounds and gives up on anything unexpected.

use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// An installed game, as its app manifest describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub id: u32,
    pub name: String,
    /// Its folder in `steamapps/common`.
    pub installdir: String,
}

/// What the Steam store says about an app.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppInfo {
    pub name: Option<String>,
    /// "game", "application", "tool", "demo"... (lowercase).
    pub kind: Option<String>,
    /// Store tag ids, most voted first.
    pub tags: Vec<u32>,
    /// Store genre ids.
    pub genres: Vec<u32>,
}

impl AppInfo {
    /// The store says it is something else than a game (an application, a
    /// tool, a soundtrack...).
    pub fn is_not_a_game(&self) -> bool {
        self.kind
            .as_deref()
            .is_some_and(|k| !matches!(k, "game" | "demo" | "beta" | "mod"))
    }
}

/// Manifests looked at in one library, at most.
const MAX_MANIFESTS: usize = 5000;

/// Looks up a game started from a Steam library: its manifest, and its
/// store data from the first Steam folder that has it (the library itself,
/// often Steam's own folder, then `steam_dirs`). `None` when the game is not
/// in a Steam library.
pub fn lookup(exe: &str, steam_dirs: &[PathBuf]) -> Option<(Manifest, Option<AppInfo>)> {
    let (steamapps, installdir) = library_of(exe)?;
    let steamapps = PathBuf::from(steamapps);
    let manifest = find_manifest(&steamapps, &installdir)?;
    let library = steamapps.parent().map(Path::to_path_buf);
    let info = library
        .into_iter()
        .chain(steam_dirs.iter().cloned())
        .find_map(|dir| {
            let file = File::open(dir.join("appcache").join("appinfo.vdf")).ok()?;
            find_app(&mut BufReader::with_capacity(64 << 10, file), manifest.id)
                .ok()
                .flatten()
        });
    Some((manifest, info))
}

/// The manifest of the game installed in `installdir`.
fn find_manifest(steamapps: &Path, installdir: &str) -> Option<Manifest> {
    let entries = std::fs::read_dir(steamapps).ok()?;
    entries.flatten().take(MAX_MANIFESTS).find_map(|entry| {
        let name = entry.file_name();
        let name = name.to_str()?.to_ascii_lowercase();
        if !(name.starts_with("appmanifest_") && name.ends_with(".acf")) {
            return None;
        }
        if entry.metadata().ok()?.len() > 1 << 20 {
            return None;
        }
        let m = parse_manifest(&std::fs::read_to_string(entry.path()).ok()?)?;
        m.installdir.eq_ignore_ascii_case(installdir).then_some(m)
    })
}

/// Where a game from a Steam library lives: the library's `steamapps`
/// folder and the game's folder in `steamapps/common`.
pub fn library_of(exe: &str) -> Option<(String, String)> {
    let sep = if exe.contains('\\') { "\\" } else { "/" };
    let parts: Vec<&str> = exe.split(['/', '\\']).collect();
    let i = parts.windows(3).position(|w| {
        w[0].eq_ignore_ascii_case("steamapps")
            && w[1].eq_ignore_ascii_case("common")
            && !w[2].is_empty()
    })?;
    // The game's folder holds the executable: something comes after it.
    if i + 3 >= parts.len() || i == 0 {
        return None;
    }
    Some((parts[..=i].join(sep), parts[i + 2].to_string()))
}

/// Reads an app manifest (`appmanifest_<id>.acf`).
pub fn parse_manifest(text: &str) -> Option<Manifest> {
    let mut tokens = Tokens { s: text.as_bytes() };
    let mut depth = 0u32;
    let mut key: Option<String> = None;
    let (mut id, mut name, mut dir) = (None, None, None);
    while let Some(tok) = tokens.next() {
        match tok {
            Token::Open => {
                depth += 1;
                key = None;
            }
            Token::Close => {
                depth = depth.checked_sub(1)?;
                key = None;
                if depth == 0 {
                    break;
                }
            }
            Token::Text(s) => match key.take() {
                None => key = Some(s),
                Some(k) if depth == 1 => match k.to_ascii_lowercase().as_str() {
                    "appid" => id = s.trim().parse().ok(),
                    "name" => name = Some(s),
                    "installdir" => dir = Some(s),
                    _ => {}
                },
                Some(_) => {}
            },
        }
    }
    Some(Manifest {
        id: id?,
        name: name.unwrap_or_default(),
        installdir: dir.filter(|d: &String| !d.is_empty())?,
    })
}

enum Token {
    Open,
    Close,
    Text(String),
}

/// The tokens of a text KeyValues file: braces and (mostly quoted)
/// strings.
struct Tokens<'a> {
    s: &'a [u8],
}

impl Tokens<'_> {
    fn next(&mut self) -> Option<Token> {
        loop {
            let (&c, rest) = self.s.split_first()?;
            match c {
                b'{' => {
                    self.s = rest;
                    return Some(Token::Open);
                }
                b'}' => {
                    self.s = rest;
                    return Some(Token::Close);
                }
                b'"' => {
                    self.s = rest;
                    return Some(Token::Text(self.quoted()));
                }
                b'/' if rest.first() == Some(&b'/') => {
                    // A comment, to the end of the line.
                    let end = self.s.iter().position(|&c| c == b'\n');
                    self.s = &self.s[end.map_or(self.s.len(), |e| e + 1)..];
                }
                c if c.is_ascii_whitespace() => self.s = rest,
                _ => {
                    let end = self
                        .s
                        .iter()
                        .position(|&c| c.is_ascii_whitespace() || matches!(c, b'{' | b'}' | b'"'))
                        .unwrap_or(self.s.len());
                    let word = String::from_utf8_lossy(&self.s[..end]).into_owned();
                    self.s = &self.s[end..];
                    return Some(Token::Text(word));
                }
            }
        }
    }

    /// A quoted string, after its opening quote.
    fn quoted(&mut self) -> String {
        let mut out = Vec::new();
        while let Some((&c, rest)) = self.s.split_first() {
            self.s = rest;
            match c {
                b'"' => break,
                b'\\' => {
                    let Some((&e, rest)) = self.s.split_first() else {
                        break;
                    };
                    self.s = rest;
                    out.push(match e {
                        b'n' => b'\n',
                        b't' => b'\t',
                        e => e,
                    });
                }
                c => out.push(c),
            }
        }
        String::from_utf8_lossy(&out).into_owned()
    }
}

const MAGIC_27: u32 = 0x0756_4427;
const MAGIC_28: u32 = 0x0756_4428;
const MAGIC_29: u32 = 0x0756_4429;
/// No app's data is this big: past it the file is broken.
const MAX_APP: u32 = 32 << 20;
/// More keys than this in the key table: the file is broken.
const MAX_KEYS: u32 = 16 << 20;
/// Tags and genres kept per app.
const MAX_IDS: usize = 64;

/// Finds an app in Steam's `appinfo.vdf`. `None` when it isn't there, or
/// when the file is in a format this doesn't know.
///
/// It skips the other apps without reading them, which is why it takes a
/// [`BufReader`]: a skip within its buffer costs nothing.
pub fn find_app<R: Read + Seek>(r: &mut BufReader<R>, appid: u32) -> io::Result<Option<AppInfo>> {
    let version = match read_u32(r)? {
        MAGIC_27 => 27,
        MAGIC_28 => 28,
        MAGIC_29 => 29,
        _ => return Ok(None),
    };
    let _universe = read_u32(r)?;
    // Since version 29, keys are numbers: indexes in a table at the end.
    let keys = if version >= 29 {
        let at = read_u64(r)?;
        let back = r.stream_position()?;
        r.seek(SeekFrom::Start(at))?;
        let keys = match KeyTable::read(r)? {
            Some(k) => k,
            None => return Ok(None),
        };
        r.seek(SeekFrom::Start(back))?;
        Some(keys)
    } else {
        None
    };
    // Before each app's data: its state, last update, access token, two
    // hashes (one before version 28) and change number.
    let header: u32 = if version >= 28 { 60 } else { 40 };
    loop {
        let id = read_u32(r)?;
        if id == 0 {
            return Ok(None);
        }
        let size = read_u32(r)?;
        if !(header..=MAX_APP).contains(&size) {
            return Ok(None);
        }
        if id != appid {
            r.seek_relative(size as i64)?;
            continue;
        }
        let mut data = vec![0; size as usize];
        r.read_exact(&mut data)?;
        return Ok(parse_app(&data[header as usize..], keys.as_ref()));
    }
}

fn read_u32(r: &mut impl Read) -> io::Result<u32> {
    let mut b = [0; 4];
    r.read_exact(&mut b)?;
    Ok(u32::from_le_bytes(b))
}

fn read_u64(r: &mut impl Read) -> io::Result<u64> {
    let mut b = [0; 8];
    r.read_exact(&mut b)?;
    Ok(u64::from_le_bytes(b))
}

/// The keys this reader looks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Key {
    Common,
    Name,
    Type,
    Tags,
    Genres,
    Other,
}

impl Key {
    fn of(name: &[u8]) -> Key {
        match name {
            b"common" => Key::Common,
            b"name" => Key::Name,
            b"type" => Key::Type,
            b"store_tags" => Key::Tags,
            b"genres" => Key::Genres,
            _ => Key::Other,
        }
    }
}

/// Where the wanted keys are in the key table of `appinfo.vdf` version 29.
#[derive(Debug, Default)]
struct KeyTable {
    wanted: Vec<(u32, Key)>,
}

impl KeyTable {
    fn read<R: Read>(r: &mut BufReader<R>) -> io::Result<Option<KeyTable>> {
        let count = read_u32(r)?;
        if count > MAX_KEYS {
            return Ok(None);
        }
        let mut table = KeyTable::default();
        let mut name = Vec::new();
        for i in 0..count {
            name.clear();
            r.read_until(0, &mut name)?;
            if name.pop() != Some(0) {
                return Ok(None);
            }
            let key = Key::of(&name);
            if key != Key::Other {
                table.wanted.push((i, key));
            }
        }
        Ok(Some(table))
    }

    fn get(&self, index: u32) -> Key {
        self.wanted
            .iter()
            .find(|(i, _)| *i == index)
            .map_or(Key::Other, |(_, k)| *k)
    }
}

/// Where the reader is in an app's data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Root,
    /// In the app's own object ("appinfo").
    App,
    Common,
    Tags,
    Genres,
    Other,
}

/// Binary KeyValues: a type byte, a key, then the value.
mod kv {
    pub const OBJECT: u8 = 0;
    pub const STRING: u8 = 1;
    pub const INT32: u8 = 2;
    pub const FLOAT32: u8 = 3;
    pub const POINTER: u8 = 4;
    pub const WIDE_STRING: u8 = 5;
    pub const COLOR: u8 = 6;
    pub const UINT64: u8 = 7;
    pub const END: u8 = 8;
    pub const INT64: u8 = 10;
    pub const ALT_END: u8 = 11;
}

fn parse_app(data: &[u8], keys: Option<&KeyTable>) -> Option<AppInfo> {
    let mut p = Parser { data, keys };
    let mut info = AppInfo::default();
    p.object(0, Place::Root, &mut info)?;
    Some(info)
}

struct Parser<'a> {
    data: &'a [u8],
    keys: Option<&'a KeyTable>,
}

impl<'a> Parser<'a> {
    fn object(&mut self, depth: u32, place: Place, info: &mut AppInfo) -> Option<()> {
        if depth > 32 {
            return None;
        }
        loop {
            let Some(ty) = self.u8() else {
                // The app's data may end without closing the root.
                return (depth == 0).then_some(());
            };
            if ty == kv::END || ty == kv::ALT_END {
                return Some(());
            }
            let key = self.key()?;
            match ty {
                kv::OBJECT => {
                    let inner = match (place, key) {
                        (Place::Root | Place::App, Key::Common) => Place::Common,
                        (Place::Root, _) => Place::App,
                        (Place::Common, Key::Tags) => Place::Tags,
                        (Place::Common, Key::Genres) => Place::Genres,
                        _ => Place::Other,
                    };
                    self.object(depth + 1, inner, info)?;
                }
                kv::STRING => {
                    let s = self.cstr()?;
                    match (place, key) {
                        (Place::Common, Key::Name) => {
                            info.name = Some(String::from_utf8_lossy(s).trim().to_string());
                        }
                        (Place::Common, Key::Type) => {
                            info.kind =
                                Some(String::from_utf8_lossy(s).trim().to_ascii_lowercase());
                        }
                        (Place::Tags | Place::Genres, _) => {
                            if let Some(n) = std::str::from_utf8(s)
                                .ok()
                                .and_then(|s| s.trim().parse().ok())
                            {
                                push_id(info, place, n);
                            }
                        }
                        _ => {}
                    }
                }
                kv::INT32 => {
                    let v = u32::from_le_bytes(self.take(4)?.try_into().ok()?);
                    push_id(info, place, v);
                }
                kv::FLOAT32 | kv::POINTER | kv::COLOR => {
                    self.take(4)?;
                }
                kv::UINT64 | kv::INT64 => {
                    self.take(8)?;
                }
                kv::WIDE_STRING => while self.take(2)? != [0, 0] {},
                _ => return None,
            }
        }
    }

    fn key(&mut self) -> Option<Key> {
        match self.keys {
            Some(table) => Some(table.get(u32::from_le_bytes(self.take(4)?.try_into().ok()?))),
            None => self.cstr().map(Key::of),
        }
    }

    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }

    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.data.len() < n {
            return None;
        }
        let (head, rest) = self.data.split_at(n);
        self.data = rest;
        Some(head)
    }

    /// A string ended by a zero byte.
    fn cstr(&mut self) -> Option<&'a [u8]> {
        let end = self.data.iter().position(|&b| b == 0)?;
        let s = &self.data[..end];
        self.data = &self.data[end + 1..];
        Some(s)
    }
}

fn push_id(info: &mut AppInfo, place: Place, id: u32) {
    let list = match place {
        Place::Tags => &mut info.tags,
        Place::Genres => &mut info.genres,
        _ => return,
    };
    if list.len() < MAX_IDS {
        list.push(id);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Cursor;

    /// Builds binary KeyValues, with keys inline (`keys` is `None`) or as
    /// indexes in a key table, as `appinfo.vdf` version 29 does.
    pub struct Kv<'a> {
        pub out: Vec<u8>,
        pub keys: Option<&'a mut Vec<String>>,
    }

    impl Kv<'_> {
        fn key(&mut self, k: &str) {
            match self.keys.as_mut() {
                Some(table) => {
                    let i = table.iter().position(|t| t == k).unwrap_or_else(|| {
                        table.push(k.to_string());
                        table.len() - 1
                    });
                    self.out.extend((i as u32).to_le_bytes());
                }
                None => {
                    self.out.extend(k.as_bytes());
                    self.out.push(0);
                }
            }
        }
        pub fn open(&mut self, k: &str) -> &mut Self {
            self.out.push(kv::OBJECT);
            self.key(k);
            self
        }
        pub fn close(&mut self) -> &mut Self {
            self.out.push(kv::END);
            self
        }
        pub fn string(&mut self, k: &str, v: &str) -> &mut Self {
            self.out.push(kv::STRING);
            self.key(k);
            self.out.extend(v.as_bytes());
            self.out.push(0);
            self
        }
        pub fn int(&mut self, k: &str, v: u32) -> &mut Self {
            self.out.push(kv::INT32);
            self.key(k);
            self.out.extend(v.to_le_bytes());
            self
        }
        pub fn uint64(&mut self, k: &str, v: u64) -> &mut Self {
            self.out.push(kv::UINT64);
            self.key(k);
            self.out.extend(v.to_le_bytes());
            self
        }
    }

    /// One app's data: its name, type and tags (as strings, the way Steam
    /// writes them, or as numbers), plus a few other keys to skip.
    pub fn app_data(
        keys: Option<&mut Vec<String>>,
        appid: u32,
        name: &str,
        kind: &str,
        tags: &[u32],
        tags_as_numbers: bool,
    ) -> Vec<u8> {
        let mut kv = Kv {
            out: Vec::new(),
            keys,
        };
        kv.open("appinfo").int("appid", appid);
        kv.open("common")
            .string("name", name)
            .string("type", kind)
            .uint64("size", 123)
            .open("genres")
            .string("0", "1")
            .close();
        kv.open("store_tags");
        for (i, t) in tags.iter().enumerate() {
            if tags_as_numbers {
                kv.int(&i.to_string(), *t);
            } else {
                kv.string(&i.to_string(), &t.to_string());
            }
        }
        kv.close();
        // "name" again, elsewhere: only the one in "common" counts.
        kv.open("category").string("name", "nope").close();
        kv.close(); // common
        kv.open("config").string("type", "nope").close();
        kv.close(); // appinfo
        kv.close(); // root
        kv.out
    }

    /// A whole `appinfo.vdf` of the given version with these apps.
    pub fn appinfo_file(version: u32, apps: &[(u32, &str, &str, &[u32])]) -> Vec<u8> {
        let mut table = Vec::new();
        let mut body = Vec::new();
        for (id, name, kind, tags) in apps {
            let keys = (version >= 29).then_some(&mut table);
            let data = app_data(keys, *id, name, kind, tags, *id % 2 == 0);
            let header = if version >= 28 { 60 } else { 40 };
            body.extend(id.to_le_bytes());
            body.extend(((header + data.len()) as u32).to_le_bytes());
            body.extend(vec![7u8; header]);
            body.extend(data);
        }
        body.extend(0u32.to_le_bytes());
        let magic = match version {
            27 => MAGIC_27,
            28 => MAGIC_28,
            _ => MAGIC_29,
        };
        let mut file = Vec::new();
        file.extend(magic.to_le_bytes());
        file.extend(1u32.to_le_bytes());
        if version >= 29 {
            let at = 16 + body.len() as u64;
            file.extend(at.to_le_bytes());
            file.extend(body);
            file.extend((table.len() as u32).to_le_bytes());
            for k in &table {
                file.extend(k.as_bytes());
                file.push(0);
            }
        } else {
            file.extend(body);
        }
        file
    }

    fn find(file: &[u8], appid: u32) -> io::Result<Option<AppInfo>> {
        // A small buffer, so skips also go past it.
        let mut r = BufReader::with_capacity(64, Cursor::new(file));
        find_app(&mut r, appid)
    }

    #[test]
    fn finds_an_app_in_every_version() {
        let apps: &[(u32, &str, &str, &[u32])] = &[
            (10, "Counter-Strike", "Game", &[1663, 1774, 3859]),
            (291550, "Brawlhalla", "Game", &[1743, 4736, 113]),
            (431960, "Wallpaper Engine", "Application", &[]),
        ];
        for version in [27, 28, 29] {
            let file = appinfo_file(version, apps);
            let b = find(&file, 291550).unwrap().unwrap();
            assert_eq!(b.name.as_deref(), Some("Brawlhalla"), "v{version}");
            assert_eq!(b.kind.as_deref(), Some("game"));
            assert_eq!(b.tags, [1743, 4736, 113]);
            assert_eq!(b.genres, [1]);
            assert!(!b.is_not_a_game());
            let cs = find(&file, 10).unwrap().unwrap();
            assert_eq!(
                cs.tags,
                [1663, 1774, 3859],
                "numbers as strings, v{version}"
            );
            let w = find(&file, 431960).unwrap().unwrap();
            assert!(w.is_not_a_game());
            assert_eq!(find(&file, 99).unwrap(), None);
        }
    }

    #[test]
    fn broken_files_give_up_quietly() {
        let file = appinfo_file(29, &[(5, "A", "game", &[1663])]);
        // Unknown format.
        let mut other = file.clone();
        other[0] = 0x30;
        assert_eq!(find(&other, 5).unwrap(), None);
        // Cut short: an error, never a panic.
        for len in [0, 3, 10, 20, 40, file.len() - 3] {
            let _ = find(&file[..len], 5);
        }
        // Garbage in an app's data.
        let mut bad = appinfo_file(28, &[(5, "A", "game", &[1663])]);
        let at = 16 + 60;
        bad[at] = 0x42;
        assert_eq!(find(&bad, 5).unwrap(), None);
        // A key table out of the file.
        let mut lost = file;
        lost[8..16].copy_from_slice(&u64::MAX.to_le_bytes());
        assert!(find(&lost, 5).is_err() || find(&lost, 5).unwrap().is_none());
    }

    #[test]
    fn reads_app_manifests() {
        let acf = r#"
"AppState"
{
	"appid"		"291550"
	"universe"		"1"
	"LauncherPath"		"C:\\Program Files (x86)\\Steam\\steam.exe"
	"name"		"Brawlhalla"
	"StateFlags"		"4"
	"installdir"		"Brawlhalla"
	"InstalledDepots"
	{
		"291551"
		{
			"manifest"		"1234"
			"name"		"not this one"
		}
	}
	// a comment
	"SizeOnDisk"		"123"
}
"#;
        let m = parse_manifest(acf).unwrap();
        assert_eq!(
            m,
            Manifest {
                id: 291550,
                name: "Brawlhalla".into(),
                installdir: "Brawlhalla".into(),
            }
        );
        assert_eq!(parse_manifest(""), None);
        assert_eq!(parse_manifest(r#""AppState" { "name" "x" }"#), None);
        assert_eq!(parse_manifest("}}}{{"), None);
    }

    #[test]
    fn finds_the_library_of_a_game() {
        assert_eq!(
            library_of(r"D:\SteamLibrary\steamapps\common\Brawlhalla\Brawlhalla.exe"),
            Some((r"D:\SteamLibrary\steamapps".into(), "Brawlhalla".into()))
        );
        assert_eq!(
            library_of(
                r"C:\Program Files (x86)\Steam\SteamApps\Common\ELDEN RING\Game\eldenring.exe"
            ),
            Some((
                r"C:\Program Files (x86)\Steam\SteamApps".into(),
                "ELDEN RING".into()
            ))
        );
        assert_eq!(
            library_of("/home/me/.steam/steam/steamapps/common/Celeste/Celeste"),
            Some(("/home/me/.steam/steam/steamapps".into(), "Celeste".into()))
        );
        assert_eq!(library_of(r"C:\Games\Brawlhalla\Brawlhalla.exe"), None);
        assert_eq!(library_of(r"C:\steamapps\common\game.exe"), None);
    }

    #[test]
    fn looks_a_game_up_in_its_library() {
        let root = std::env::temp_dir().join(format!(
            "dualbridge-steam-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let library = root.join("Library");
        let steamapps = library.join("steamapps");
        let game = steamapps.join("common").join("Super Kart");
        std::fs::create_dir_all(&game).unwrap();
        let exe = game.join("kart.exe");
        let write = |id: u32, dir: &str| {
            std::fs::write(
                steamapps.join(format!("appmanifest_{id}.acf")),
                format!("\"AppState\" {{ \"appid\" \"{id}\" \"name\" \"Game {id}\" \"installdir\" \"{dir}\" }}"),
            )
            .unwrap();
        };
        write(1, "Other");
        write(2, "super kart");
        std::fs::write(
            steamapps.join("libraryfolders.vdf"),
            "\"libraryfolders\" {}",
        )
        .unwrap();

        // No store data yet: the manifest still names the game.
        let (m, info) = lookup(exe.to_str().unwrap(), &[]).unwrap();
        assert_eq!((m.id, m.name.as_str()), (2, "Game 2"));
        assert_eq!(info, None);

        // Steam's own folder (elsewhere) has the store data.
        let steam = root.join("Steam");
        std::fs::create_dir_all(steam.join("appcache")).unwrap();
        let file = appinfo_file(
            29,
            &[
                (1, "Game 1", "game", &[1]),
                (2, "Super Kart", "game", &[699, 1644]),
            ],
        );
        std::fs::write(steam.join("appcache").join("appinfo.vdf"), file).unwrap();
        let (_, info) = lookup(exe.to_str().unwrap(), &[root.join("missing"), steam]).unwrap();
        assert_eq!(info.unwrap().tags, [699, 1644]);

        // Not from a Steam library.
        assert!(lookup(root.join("kart.exe").to_str().unwrap(), &[]).is_none());
        let _ = std::fs::remove_dir_all(root);
    }
}
