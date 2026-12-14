//! Phones as controllers.
//!
//! A small web server on the local network serves a touch controller page
//! (`phone.html`). A phone that opens it joins over a WebSocket and gets its
//! own virtual Xbox controller: the page sends its buttons and stick, the PC
//! sends back vibrations, the player's color and party signals.
//!
//! Only devices on the local network can connect, and only with the code in
//! the link (the QR code shown in the app), which changes every time the
//! server starts. Up to [`MAX_PHONES`] phones play at once.

use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use dualbridge_core::mapping::XInputState;
use dualbridge_virtual::{RumbleCallback, VirtualError, VirtualPad};
use serde::Serialize;
use tungstenite::protocol::Role;
use tungstenite::{Message, WebSocket};

pub const MAX_PHONES: usize = 4;
const FIRST_PORT: u16 = 47820;
const PORTS_TO_TRY: u16 = 10;
/// A phone that sends nothing for this long is gone (it sends at least
/// twice a second).
const SILENT_LIMIT: Duration = Duration::from_secs(5);
/// How long a connection's read waits before looking at its outbox.
const READ_SLICE: Duration = Duration::from_millis(30);
/// Connections handled at once (page loads included), so a flood of them
/// can't pile up threads.
const MAX_CONNECTIONS: usize = 16;
/// Longest player name, in characters.
const MAX_NAME: usize = 20;

const PAGE: &str = include_str!("phone.html");

/// What the server needs from the engine. It is never called with the
/// server's list locked, so it may take its own locks.
pub trait PhoneHost: Send + Sync + 'static {
    /// Plugs in a virtual Xbox controller for a phone.
    fn create_pad(&self, rumble: RumbleCallback) -> Result<Box<dyn VirtualPad>, VirtualError>;
    /// The look of the phone at `index` (0-based, in order of arrival).
    fn style(&self, id: &str, index: usize) -> PhoneStyle;
    /// The list of phones changed.
    fn changed(&self);
}

/// How a phone's page looks: the player's color, and their team in party
/// mode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PhoneStyle {
    pub color: String,
    /// The team's own name, if it has one.
    pub team: Option<String>,
    /// Otherwise the team is named after its color ("red": "The Reds")...
    pub team_color: Option<&'static str>,
    /// ...or its 1-based number, in party mode.
    pub team_number: Option<u8>,
}

/// A phone that is playing, as the app shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PhoneView {
    /// Stable per phone (kept by its page): `phone-…`.
    pub id: String,
    pub name: String,
    /// 1-based, in order of arrival.
    pub number: u8,
    pub address: String,
    pub has_virtual: bool,
    pub virtual_error: Option<String>,
}

/// A message for a phone's connection thread.
enum Outgoing {
    Rumble(u8, u8),
    /// A party signal: flash this color, and vibrate.
    Signal(&'static str, String),
    /// Removed from the app.
    Kick,
    /// The same phone connected again (page reloaded): this connection ends.
    Replaced,
}

struct Phone {
    /// This connection (a phone that reconnects gets a new one).
    conn: u64,
    id: String,
    name: String,
    address: IpAddr,
    has_virtual: bool,
    virtual_error: Option<String>,
    outbox: Sender<Outgoing>,
}

struct Shared {
    host: Arc<dyn PhoneHost>,
    token: String,
    stop: AtomicBool,
    phones: Mutex<Vec<Phone>>,
    next_conn: AtomicU64,
    connections: AtomicUsize,
}

pub struct PhoneServer {
    shared: Arc<Shared>,
    /// The link to open on a phone.
    pub url: String,
}

impl PhoneServer {
    /// Starts listening on the local network. Fails when no port is free.
    pub fn start(host: Arc<dyn PhoneHost>) -> std::io::Result<PhoneServer> {
        let listener = (FIRST_PORT..FIRST_PORT + PORTS_TO_TRY)
            .find_map(|port| TcpListener::bind(("0.0.0.0", port)).ok())
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::AddrInUse, "no free port"))?;
        PhoneServer::with_listener(host, listener)
    }

    fn with_listener(
        host: Arc<dyn PhoneHost>,
        listener: TcpListener,
    ) -> std::io::Result<PhoneServer> {
        let port = listener.local_addr()?.port();
        listener.set_nonblocking(true)?;
        let token = new_token();
        let ip = local_ip().map_or_else(|| "localhost".to_string(), |ip| ip.to_string());
        let url = format!("http://{ip}:{port}/?k={token}");
        let shared = Arc::new(Shared {
            host,
            token,
            stop: AtomicBool::new(false),
            phones: Mutex::new(Vec::new()),
            next_conn: AtomicU64::new(1),
            connections: AtomicUsize::new(0),
        });
        let s = shared.clone();
        std::thread::Builder::new()
            .name("dualbridge-phones".into())
            .spawn(move || accept_loop(s, listener))?;
        Ok(PhoneServer { shared, url })
    }

    /// The phones playing now. (The app colors them itself: their team's
    /// color changes with the settings, not with this list.)
    pub fn phones(&self) -> Vec<PhoneView> {
        let phones = self.shared.phones.lock().unwrap();
        phones
            .iter()
            .enumerate()
            .map(|(i, p)| PhoneView {
                id: p.id.clone(),
                name: p.name.clone(),
                number: i as u8 + 1,
                address: p.address.to_string(),
                has_virtual: p.has_virtual,
                virtual_error: p.virtual_error.clone(),
            })
            .collect()
    }

    /// Identities of the phones playing now.
    pub fn ids(&self) -> Vec<String> {
        self.shared
            .phones
            .lock()
            .unwrap()
            .iter()
            .map(|p| p.id.clone())
            .collect()
    }

    /// Sends a phone away; it doesn't come back by itself.
    pub fn kick(&self, id: &str) -> bool {
        let phones = self.shared.phones.lock().unwrap();
        phones
            .iter()
            .find(|p| p.id == id)
            .is_some_and(|p| p.outbox.send(Outgoing::Kick).is_ok())
    }

    /// Plays a party signal on a phone ("reveal" or "victory").
    pub fn signal(&self, id: &str, kind: &'static str, color: String) {
        let phones = self.shared.phones.lock().unwrap();
        if let Some(p) = phones.iter().find(|p| p.id == id) {
            let _ = p.outbox.send(Outgoing::Signal(kind, color));
        }
    }

    /// Stops listening and lets every phone go (their virtual controllers
    /// are unplugged).
    pub fn stop(&self) {
        self.shared.stop.store(true, Ordering::Release);
    }
}

impl Drop for PhoneServer {
    fn drop(&mut self) {
        self.stop();
    }
}

/// A code nobody can guess from the network: from the system's randomness.
fn new_token() -> String {
    const ALPHABET: &[u8] = b"abcdefghijkmnpqrstuvwxyz23456789";
    (0..10)
        .map(|_| ALPHABET[(crate::party::random_seed() % ALPHABET.len() as u64) as usize] as char)
        .collect()
}

/// This computer's address on the local network: the one the system would
/// use to reach other machines (nothing is sent).
pub fn local_ip() -> Option<IpAddr> {
    ["8.8.8.8:80", "192.168.1.1:80", "10.0.0.1:80"]
        .iter()
        .find_map(|target| {
            let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
            socket.connect(target).ok()?;
            let ip = socket.local_addr().ok()?.ip();
            (!ip.is_unspecified()).then_some(ip)
        })
}

/// Only machines on the same local network may connect.
fn is_local(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_private() || v4.is_loopback() || v4.is_link_local(),
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_local(IpAddr::V4(v4));
            }
            let first = v6.segments()[0];
            v6.is_loopback() || first & 0xFE00 == 0xFC00 || first & 0xFFC0 == 0xFE80
        }
    }
}

fn accept_loop(shared: Arc<Shared>, listener: TcpListener) {
    while !shared.stop.load(Ordering::Acquire) {
        match listener.accept() {
            Ok((stream, peer)) => {
                // On Windows an accepted socket inherits the listener's
                // non-blocking mode: the connection threads want blocking
                // reads (with timeouts).
                if !is_local(peer.ip())
                    || shared.connections.load(Ordering::Acquire) >= MAX_CONNECTIONS
                    || stream.set_nonblocking(false).is_err()
                {
                    continue;
                }
                shared.connections.fetch_add(1, Ordering::AcqRel);
                let s = shared.clone();
                let spawned = std::thread::Builder::new()
                    .name("dualbridge-phone".into())
                    .spawn(move || {
                        handle(&s, stream, peer);
                        s.connections.fetch_sub(1, Ordering::AcqRel);
                    });
                if spawned.is_err() {
                    shared.connections.fetch_sub(1, Ordering::AcqRel);
                }
            }
            Err(_) => std::thread::sleep(Duration::from_millis(50)),
        }
    }
}

/// The parts of an HTTP request we look at.
#[derive(Debug, Default, PartialEq)]
struct Request {
    method: String,
    path: String,
    query: Vec<(String, String)>,
    websocket_key: Option<String>,
}

impl Request {
    fn param(&self, name: &str) -> Option<&str> {
        self.query
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }
}

/// Reads an HTTP request head (at most 8 KiB).
fn read_request(stream: &mut TcpStream) -> Option<Request> {
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 1024];
    while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 || buf.len() + n > 8192 {
            return None;
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    parse_request(&String::from_utf8_lossy(&buf))
}

fn parse_request(head: &str) -> Option<Request> {
    let mut lines = head.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let method = first.next()?.to_string();
    let target = first.next()?;
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let query = query
        .split('&')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (k, v) = p.split_once('=').unwrap_or((p, ""));
            (percent_decode(k), percent_decode(v))
        })
        .collect();
    let mut req = Request {
        method,
        path: path.to_string(),
        query,
        websocket_key: None,
    };
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            if name.trim().eq_ignore_ascii_case("sec-websocket-key") {
                req.websocket_key = Some(value.trim().to_string());
            }
        }
    }
    Some(req)
}

fn percent_decode(s: &str) -> String {
    let hex = |b: u8| (b as char).to_digit(16).map(|d| d as u8);
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() => match (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                (Some(h), Some(l)) => {
                    out.push(h << 4 | l);
                    i += 2;
                }
                _ => out.push(b'%'),
            },
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A player name as the page sent it, made safe to show.
fn clean_name(raw: &str) -> String {
    let name: String = raw
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_NAME)
        .collect::<String>()
        .trim()
        .to_string();
    if name.is_empty() {
        "?".into()
    } else {
        name
    }
}

fn respond(stream: &mut TcpStream, status: &str, content_type: &str, body: &str) {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body.as_bytes());
    let _ = stream.flush();
}

fn handle(shared: &Arc<Shared>, mut stream: TcpStream, peer: SocketAddr) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    // A phone that stops reading (asleep, out of range) can't block its
    // connection thread for long.
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_nodelay(true);
    let Some(req) = read_request(&mut stream) else {
        return;
    };
    let token_ok = req.param("k") == Some(shared.token.as_str());
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/") if token_ok => respond(&mut stream, "200 OK", "text/html; charset=utf-8", PAGE),
        ("GET", "/") => respond(
            &mut stream,
            "403 Forbidden",
            "text/html; charset=utf-8",
            "<!doctype html><meta charset=utf-8><meta name=viewport content=\"width=device-width\">\
             <body style=\"background:#09090b;color:#f2efe6;font:18px system-ui;padding:24px\">\
             <h1 style=\"color:#d9ff3d\">DualBridge</h1>\
             <p>Lien expiré : scannez le nouveau QR code dans l'app.</p>\
             <p>Link expired: scan the new QR code in the app.</p>",
        ),
        ("GET", "/ws") if token_ok && req.websocket_key.is_some() => {
            let id = req.param("id").unwrap_or_default();
            let valid_id = !id.is_empty()
                && id.len() <= 40
                && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
            if valid_id {
                let name = clean_name(req.param("name").unwrap_or_default());
                session(shared, stream, &req, format!("phone-{id}"), name, peer.ip());
            } else {
                respond(&mut stream, "400 Bad Request", "text/plain", "bad id");
            }
        }
        ("GET", "/ws") => respond(&mut stream, "403 Forbidden", "text/plain", "forbidden"),
        _ => respond(&mut stream, "404 Not Found", "text/plain", "not found"),
    }
}

/// The 8-byte input report a phone sends: buttons (XInput bits, LE), left
/// and right triggers, left stick X and Y (LE, Y up).
pub fn parse_input(b: &[u8]) -> Option<XInputState> {
    if b.len() != 8 {
        return None;
    }
    // No Guide button from a phone (it opens the Game Bar), nor unused bits.
    let buttons = u16::from_le_bytes([b[0], b[1]]) & !0x0C00;
    Some(XInputState {
        buttons,
        left_trigger: b[2],
        right_trigger: b[3],
        thumb_lx: i16::from_le_bytes([b[4], b[5]]),
        thumb_ly: i16::from_le_bytes([b[6], b[7]]),
        thumb_rx: 0,
        thumb_ry: 0,
    })
}

fn json_style(kind: &str, number: usize, style: &PhoneStyle, has_virtual: bool) -> String {
    serde_json::json!({
        "t": kind,
        "number": number,
        "color": style.color,
        "team": style.team,
        "teamColor": style.team_color,
        "teamNumber": style.team_number,
        "virtual": has_virtual,
    })
    .to_string()
}

fn send(ws: &mut WebSocket<TcpStream>, text: String) -> bool {
    ws.send(Message::text(text)).is_ok()
}

/// One phone playing: from the WebSocket handshake to its goodbye.
fn session(
    shared: &Arc<Shared>,
    mut stream: TcpStream,
    req: &Request,
    id: String,
    name: String,
    address: IpAddr,
) {
    let key = req.websocket_key.as_deref().unwrap_or_default();
    let accept = tungstenite::handshake::derive_accept_key(key.as_bytes());
    let head = format!(
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
         Sec-WebSocket-Accept: {accept}\r\n\r\n"
    );
    if stream.write_all(head.as_bytes()).is_err() {
        return;
    }
    let _ = stream.set_read_timeout(Some(READ_SLICE));
    let mut ws = WebSocket::from_raw_socket(stream, Role::Server, None);

    let conn = shared.next_conn.fetch_add(1, Ordering::Relaxed);
    let (outbox, inbox) = channel();
    {
        let mut phones = shared.phones.lock().unwrap();
        // The same phone again (page reloaded, Wi-Fi hiccup): the old
        // connection makes way.
        if let Some(i) = phones.iter().position(|p| p.id == id) {
            let old = phones.remove(i);
            let _ = old.outbox.send(Outgoing::Replaced);
        }
        if phones.len() >= MAX_PHONES {
            drop(phones);
            send(&mut ws, r#"{"t":"full"}"#.into());
            let _ = ws.close(None);
            let _ = ws.flush();
            return;
        }
        phones.push(Phone {
            conn,
            id: id.clone(),
            name: name.clone(),
            address,
            has_virtual: false,
            virtual_error: None,
            outbox: outbox.clone(),
        });
    }

    let rumble_out = outbox.clone();
    let mut pad = match shared.host.create_pad(Box::new(move |large, small| {
        let _ = rumble_out.send(Outgoing::Rumble(large, small));
    })) {
        Ok(pad) => Some(pad),
        Err(e) => {
            let mut phones = shared.phones.lock().unwrap();
            if let Some(p) = phones.iter_mut().find(|p| p.conn == conn) {
                p.virtual_error = Some(e.to_string());
            }
            None
        }
    };
    let index = |shared: &Shared| {
        shared
            .phones
            .lock()
            .unwrap()
            .iter()
            .position(|p| p.conn == conn)
    };
    {
        let mut phones = shared.phones.lock().unwrap();
        if let Some(p) = phones.iter_mut().find(|p| p.conn == conn) {
            p.has_virtual = pad.is_some();
        }
    }
    shared.host.changed();

    let mut style = index(shared).map(|i| (i, shared.host.style(&id, i)));
    if let Some((i, s)) = &style {
        send(&mut ws, json_style("hello", i + 1, s, pad.is_some()));
    }
    let mut last_input: Option<XInputState> = None;
    let mut heard = Instant::now();
    let mut styled = Instant::now();
    let mut kicked = false;
    'session: while !shared.stop.load(Ordering::Acquire) {
        match ws.read() {
            Ok(Message::Binary(b)) => {
                heard = Instant::now();
                if let (Some(x), Some(pad)) = (parse_input(&b), pad.as_mut()) {
                    if last_input != Some(x) {
                        let _ = pad.update(&x);
                        last_input = Some(x);
                    }
                }
            }
            Ok(Message::Close(_)) => break,
            Ok(_) => heard = Instant::now(),
            Err(tungstenite::Error::Io(e))
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(_) => break,
        }
        if heard.elapsed() > SILENT_LIMIT {
            break;
        }
        while let Ok(msg) = inbox.try_recv() {
            let text = match msg {
                Outgoing::Rumble(l, s) => {
                    serde_json::json!({ "t": "rumble", "l": l, "s": s }).to_string()
                }
                Outgoing::Signal(kind, color) => {
                    serde_json::json!({ "t": "signal", "kind": kind, "color": color }).to_string()
                }
                Outgoing::Kick => {
                    kicked = true;
                    send(&mut ws, r#"{"t":"bye"}"#.into());
                    break 'session;
                }
                Outgoing::Replaced => {
                    kicked = true;
                    send(&mut ws, r#"{"t":"replaced"}"#.into());
                    break 'session;
                }
            };
            if !send(&mut ws, text) {
                break 'session;
            }
        }
        // Color and team follow party mode, and the number follows the
        // phones leaving.
        if styled.elapsed() >= Duration::from_millis(400) {
            styled = Instant::now();
            let now = index(shared).map(|i| (i, shared.host.style(&id, i)));
            if now.is_none() {
                break;
            }
            if now != style {
                style = now;
                if let Some((i, s)) = &style {
                    if !send(&mut ws, json_style("style", i + 1, s, pad.is_some())) {
                        break;
                    }
                }
            }
        }
    }
    if shared.stop.load(Ordering::Acquire) && !kicked {
        send(&mut ws, r#"{"t":"bye"}"#.into());
    }
    let _ = ws.close(None);
    let _ = ws.flush();
    // Unplug its controller, then forget it (unless it already reconnected).
    pad.take();
    shared.phones.lock().unwrap().retain(|p| p.conn != conn);
    shared.host.changed();
}

/// An SVG QR code of `text`, in the app's colors, ready to put in a page
/// (no XML declaration).
pub fn qr_svg(text: &str) -> Option<String> {
    use qrcode::render::svg;
    let code = qrcode::QrCode::new(text.as_bytes()).ok()?;
    let svg = code
        .render::<svg::Color>()
        .min_dimensions(220, 220)
        .dark_color(svg::Color("#0f0f13"))
        .light_color(svg::Color("#f2efe6"))
        .quiet_zone(true)
        .build();
    Some(svg[svg.find("<svg")?..].to_string())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use dualbridge_virtual::mock::MockVirtualBackend;
    use dualbridge_virtual::VirtualBackend;
    use std::sync::atomic::AtomicU32;

    struct Host {
        backend: Mutex<MockVirtualBackend>,
        changes: AtomicU32,
        team: Mutex<Option<String>>,
    }

    impl PhoneHost for Host {
        fn create_pad(&self, rumble: RumbleCallback) -> Result<Box<dyn VirtualPad>, VirtualError> {
            self.backend.lock().unwrap().create_xbox360(rumble)
        }
        fn style(&self, _id: &str, index: usize) -> PhoneStyle {
            let team = self.team.lock().unwrap().clone();
            PhoneStyle {
                color: format!("#00000{index}"),
                team_number: team.as_ref().map(|_| 1),
                team_color: None,
                team,
            }
        }
        fn changed(&self) {
            self.changes.fetch_add(1, Ordering::Relaxed);
        }
    }

    impl PhoneServer {
        fn port(&self) -> u16 {
            let after = self.url.rsplit_once(':').unwrap().1;
            after.split('/').next().unwrap().parse().unwrap()
        }
    }

    fn server() -> (PhoneServer, Arc<Host>, MockVirtualBackend) {
        let backend = MockVirtualBackend::default();
        let host = Arc::new(Host {
            backend: Mutex::new(backend.clone()),
            changes: AtomicU32::new(0),
            team: Mutex::new(None),
        });
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let s = PhoneServer::with_listener(host.clone(), listener).unwrap();
        (s, host, backend)
    }

    fn get(port: u16, path: &str) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(s, "GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        out
    }

    pub(crate) type Client = WebSocket<tungstenite::stream::MaybeTlsStream<TcpStream>>;

    fn join(s: &PhoneServer, id: &str, name: &str) -> Client {
        let token = s.url.split("k=").nth(1).unwrap();
        let url = format!(
            "ws://127.0.0.1:{}/ws?k={token}&id={id}&name={name}",
            s.port()
        );
        let (ws, _) = tungstenite::connect(url).unwrap();
        fail_instead_of_hanging(&ws);
        ws
    }

    /// A message that never comes fails the test instead of hanging it.
    pub(crate) fn fail_instead_of_hanging(ws: &Client) {
        if let tungstenite::stream::MaybeTlsStream::Plain(s) = ws.get_ref() {
            s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        }
    }

    fn next_json(ws: &mut Client) -> serde_json::Value {
        loop {
            if let Message::Text(t) = ws.read().unwrap() {
                return serde_json::from_str(&t).unwrap();
            }
        }
    }

    fn wait_until(mut f: impl FnMut() -> bool) {
        let start = Instant::now();
        while !f() {
            assert!(start.elapsed() < Duration::from_secs(5), "timed out");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn serves_the_page_only_with_the_code() {
        let (s, _host, _virt) = server();
        let token = s.url.split("k=").nth(1).unwrap().to_string();
        assert!(get(s.port(), &format!("/?k={token}")).starts_with("HTTP/1.1 200"));
        assert!(get(s.port(), "/?k=wrong").starts_with("HTTP/1.1 403"));
        assert!(get(s.port(), "/nothing").starts_with("HTTP/1.1 404"));
        assert_eq!(token.len(), 10);
    }

    #[test]
    fn a_phone_plays_with_its_own_virtual_controller() {
        let (s, host, virt) = server();
        let mut ws = join(&s, "abc", "L%C3%A9o");
        let hello = next_json(&mut ws);
        assert_eq!(hello["t"], "hello");
        assert_eq!(hello["number"], 1);
        assert_eq!(hello["virtual"], true);
        assert_eq!(s.phones()[0].name, "Léo");
        assert_eq!(s.ids(), ["phone-abc"]);
        assert!(host.changes.load(Ordering::Relaxed) >= 1);

        // A: 0x1000, right trigger full, stick up.
        let mut report = [0u8; 8];
        report[..2].copy_from_slice(&0x1000u16.to_le_bytes());
        report[3] = 255;
        report[6..8].copy_from_slice(&32767i16.to_le_bytes());
        ws.send(Message::binary(report.to_vec())).unwrap();
        let pads = virt.pads();
        wait_until(|| pads[0].last().is_some());
        let x = pads[0].last().unwrap();
        assert_eq!(
            (x.buttons, x.right_trigger, x.thumb_ly),
            (0x1000, 255, 32767)
        );

        // Game rumble reaches the phone.
        pads[0].game_rumble(200, 40);
        let r = next_json(&mut ws);
        assert_eq!(
            (r["t"].as_str(), r["l"].as_u64(), r["s"].as_u64()),
            (Some("rumble"), Some(200), Some(40))
        );

        // Party mode: the team shows on the page.
        *host.team.lock().unwrap() = Some("Les Rouges".into());
        let style = next_json(&mut ws);
        assert_eq!(
            (style["t"].as_str(), style["team"].as_str()),
            (Some("style"), Some("Les Rouges"))
        );

        // Kicked from the app: told so, and its controller is unplugged.
        assert!(s.kick("phone-abc"));
        assert_eq!(next_json(&mut ws)["t"], "bye");
        wait_until(|| s.phones().is_empty());
        assert!(pads[0].is_unplugged());
    }

    #[test]
    fn at_most_four_phones_and_reconnects_replace() {
        let (s, _host, virt) = server();
        let mut phones: Vec<Client> = (0..MAX_PHONES)
            .map(|i| {
                let mut ws = join(&s, &format!("p{i}"), "x");
                assert_eq!(next_json(&mut ws)["t"], "hello");
                ws
            })
            .collect();
        let mut fifth = join(&s, "p9", "x");
        assert_eq!(next_json(&mut fifth)["t"], "full");
        assert_eq!(s.phones().len(), MAX_PHONES);

        // The first phone reloads its page: same player, new connection.
        let mut again = join(&s, "p0", "x");
        assert_eq!(next_json(&mut again)["t"], "hello");
        assert_eq!(next_json(&mut phones[0])["t"], "replaced");
        wait_until(|| s.phones().len() == MAX_PHONES && virt.pads()[0].is_unplugged());
        s.stop();
        assert_eq!(next_json(&mut again)["t"], "bye");
        wait_until(|| s.phones().is_empty());
    }

    #[test]
    fn requests_and_inputs_parse() {
        let r = parse_request(
            "GET /ws?k=abc&id=x1&name=L%C3%A9o+B HTTP/1.1\r\nSec-WebSocket-Key: dGhl\r\n\r\n",
        )
        .unwrap();
        assert_eq!((r.method.as_str(), r.path.as_str()), ("GET", "/ws"));
        assert_eq!(r.param("name"), Some("Léo B"));
        assert_eq!(r.websocket_key.as_deref(), Some("dGhl"));
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("%zz"), "%zz");
        assert_eq!(clean_name("  a\u{7}b  "), "ab");
        assert_eq!(clean_name(""), "?");
        assert_eq!(clean_name(&"x".repeat(50)).len(), MAX_NAME);
        // Guide is never pressed from a phone; wrong sizes are ignored.
        assert_eq!(
            parse_input(&[0xFF, 0xFF, 0, 0, 0, 0, 0, 0])
                .unwrap()
                .buttons,
            0xF3FF
        );
        assert!(parse_input(&[0; 7]).is_none());
    }

    #[test]
    fn local_addresses_only() {
        for ip in [
            "192.168.1.20",
            "10.0.0.5",
            "172.16.3.4",
            "127.0.0.1",
            "169.254.1.1",
            "fe80::1",
            "fd00::1",
            "::1",
        ] {
            assert!(is_local(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["8.8.8.8", "2001:4860::8888", "172.32.0.1"] {
            assert!(!is_local(ip.parse().unwrap()), "{ip}");
        }
    }

    #[test]
    fn qr_code_renders() {
        let svg = qr_svg("http://192.168.1.20:47820/?k=abcdefghij").unwrap();
        assert!(svg.starts_with("<svg") && svg.ends_with("</svg>"));
        assert!(svg.contains("#0f0f13"));
    }
}
