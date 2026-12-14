<p align="center">
  <img src="docs/images/banner.en.webp" width="100%" alt="DualBridge: PS4, PS5 and Switch Pro controllers in every PC game">
</p>

<p align="center">
  <a href="https://github.com/venatus57/DualBridge/releases/latest"><img alt="Download the latest version" src="https://img.shields.io/github/v/release/venatus57/DualBridge?style=for-the-badge&label=download&color=d9ff3d&labelColor=16161b"></a>
  <img alt="Windows and macOS" src="https://img.shields.io/badge/Windows%20%C2%B7%20macOS-2c2c35?style=for-the-badge">
  <img alt="PS4, PS5 and Switch Pro controllers" src="https://img.shields.io/badge/PS4%20%C2%B7%20PS5%20%C2%B7%20Switch%20Pro-2c2c35?style=for-the-badge">
  <a href="LICENSE"><img alt="GPL-3.0 license" src="https://img.shields.io/badge/license-GPL--3.0-f2efe6?style=for-the-badge&labelColor=16161b"></a>
</p>

<p align="center">
  <b>English</b> · <a href="README.fr.md">Français</a>
</p>

<p align="center">
  <b>Your PlayStation and Switch Pro controllers, in every PC game.</b><br>
  DualBridge runs up to 8 controllers at once and gives each one its own color, profile and vibrations.<br>
  Free and open source.
</p>

<p align="center">
  <a href="#download">Download</a> ·
  <a href="#features">Features</a> ·
  <a href="#questions">Questions</a> ·
  <a href="#build-it-yourself">Build it yourself</a>
</p>

<p align="center">
  <img src="docs/images/controllers.en.webp" width="100%" alt="The Controllers page: a DualSense, a DualShock 4 and a Pro Controller, each with its player number, color, battery and a live view of the buttons">
</p>

## Download

1. Open the **[latest release](https://github.com/venatus57/DualBridge/releases/latest)** and download the installer:
   - **Windows:** `DualBridge_x.y.z_x64-setup.exe`
   - **macOS:** `DualBridge_x.y.z_universal.dmg`
2. Install it. On Windows, the installer offers the two drivers DualBridge needs: **ViGEmBus** (virtual Xbox controller) and **HidHide** (stops games from seeing each controller twice).
3. Plug in a controller with a USB cable, or pair it over Bluetooth. A short assistant sets up the rest in under a minute.

> [!NOTE]
> Builds are not code-signed yet. On Windows, click **More info** then **Run anyway**. On macOS, allow the app in **System Settings > Privacy & Security**.

Once installed, DualBridge tells you when a new version is out and installs it in one click.

## Features

### Works in every game

- **PS4 (DualShock 4), PS5 (DualSense, DualSense Edge) and Switch Pro controllers**, over USB or Bluetooth.
- **Each controller shows up as an Xbox controller** on Windows, and the real one is hidden, so games never see it twice.
- **Up to 8 controllers at once**, mixed models. Each one gets a player number (P1 to P8), a color and a profile.
- **Low latency**: every controller has its own high-priority input thread, and its card shows the delay DualBridge adds, live.

### A color for every player

Each player gets their own lightbar color, or pick an effect: solid, breathing, rainbow, your own color cycle, strobe or battery level. Changes show on the controller right away. You can also set the brightness, a low-battery warning and the DualSense player lights.

<p align="center">
  <img src="docs/images/lighting.en.webp" width="100%" alt="The Lighting page: lighting effects and a live preview of the DualSense lightbar">
</p>

### Party mode

Split the players into 2 to 4 teams, or draw them at random. Each controller glows in its team's color, the scoreboard keeps track of the night, and the winners' controllers celebrate.

<p align="center">
  <img src="docs/images/party.en.webp" width="100%" alt="The Party page: the Reds lead the Blues one win to zero">
</p>

### Phones as extra controllers

Not enough controllers? Up to 4 phones on the same Wi-Fi scan a QR code and become Xbox controllers (Windows), in their team's color, with vibration on Android. No app to install, and the stick and the buttons sit right under the thumbs.

<p align="center">
  <img src="docs/images/phones.en.webp" width="100%" alt="The phones card: a QR code to scan, three steps, and a phone that has joined">
</p>

<p align="center">
  <img src="docs/images/phone.en.webp" width="82%" alt="A phone turned sideways into a controller: a stick on the left, A, B, X and Y on the right, triggers and bumpers on top">
</p>

### Vibrations that learn each game

On top of the game's own rumble, the controller answers your moves: a tap when you jump, a knock when you hit, a hum while you charge an attack. In **Automatic**, DualBridge recognizes the game you launch (from its program, its Steam tags or its name), picks effects for its genre, and learns how you play it: a button you mash hits like a combo, one you hold charges up.

<p align="center">
  <img src="docs/images/vibration.en.webp" width="100%" alt="Vibration settings: Automatic mode has recognized Brawlhalla as a fighting game and is learning how it is played">
</p>

### Made for fighting and platform games

- **Sharp directions with rapid trigger**: the stick works like arrow keys, and a direction turns on as soon as you push and off as soon as you ease off. Faster dashes and turnarounds.
- **Input history**, fighting-game style: every input with how many frames it lasted, to work on timings and combos.
- **Press counter**: pick a button and see how many times, and how fast, you press it.

<table>
  <tr>
    <td width="50%"><img src="docs/images/sticks.en.webp" alt="Stick settings: sharp directions and rapid trigger"></td>
    <td width="50%"><img src="docs/images/history.en.webp" alt="Input history with frame counts on one controller, press counter on another"></td>
  </tr>
</table>

### Ready in a minute

A short assistant checks the drivers, finds your controller and picks its color. After that, DualBridge starts with your computer, waits in the notification area and switches profiles by itself for the games you link.

<table>
  <tr>
    <td width="50%"><img src="docs/images/welcome.en.webp" alt="The welcome assistant, step 1 of 5"></td>
    <td width="50%"><img src="docs/images/settings.en.webp" alt="The Settings page: general options, mouse mode and drivers"></td>
  </tr>
</table>

### And also

- **Profiles**: button remapping, stick dead zones and curves, trigger settings, DualSense adaptive triggers and vibration, switched automatically for the games you link.
- **Bluetooth pairing from the app** (Windows): find controllers in pairing mode, pair them, or forget one that no longer reconnects.
- **Battery**: level for each controller, battery saver, switch off from the app, and automatic switch-off when idle.
- **Alerts on the controller**: it flashes and vibrates at 15% and 5% battery, glows green once charged, and the others flash when a player's controller drops.
- **Mouse mode** (Windows): the touchpad becomes a mouse. One finger moves the pointer, two scroll, and pressing it clicks.
- **In English and French**, with automatic updates and an icon in the notification area.

## Questions

<details>
<summary><b>A game sees my controller twice</b></summary>

Install **HidHide** (the Windows installer offers it, or go to **Settings > Drivers**), then turn on **Stop games from seeing my controllers twice**. Close DS4Windows or DSX if they are open: DualBridge warns you when they are. In Steam games, if you still get double input, turn off Steam Input for PlayStation controllers (**Steam > Settings > Controller**), or for that game in its properties.

</details>

<details>
<summary><b>Does it work on macOS?</b></summary>

Yes. On macOS, most games support PlayStation controllers directly, and DualBridge adds lighting, battery and profiles. The first time, macOS asks you to allow **Input Monitoring** for DualBridge (**System Settings > Privacy & Security**). There is no virtual Xbox controller on macOS (it needs Apple's approval), so phones as controllers and mouse mode are Windows only.

</details>

<details>
<summary><b>Which controllers work?</b></summary>

The DualShock 4 (PS4), the DualSense and DualSense Edge (PS5), and the Nintendo Switch Pro Controller, over USB or Bluetooth, up to 8 at once in any mix. Some features still need testing on more controllers, so reports are welcome: see the [hardware test checklist](docs/hardware-testing.md).

</details>

<details>
<summary><b>What does a phone need to join?</b></summary>

A web browser and the same Wi-Fi as the PC: nothing to install. On the **Party** page, click **Let phones join**, scan the QR code, pick a name and turn the phone sideways. If Windows asks, allow DualBridge on private networks. Vibration works on Android.

</details>

<details>
<summary><b>Windows says “Windows protected your PC”</b></summary>

DualBridge is not code-signed yet, so Windows doesn't know it. Click **More info**, then **Run anyway**. The installers are built from this repository by GitHub Actions.

</details>

## Build it yourself

DualBridge is written in **Rust** (controller protocols, lighting engine, low-latency input loop), with a **[Tauri 2](https://tauri.app)** app and a **Svelte** interface. GitHub Actions build the Windows and macOS installers.

Requirements: [Rust](https://rustup.rs) (stable), [Node.js](https://nodejs.org) 22, and on Linux the
[Tauri system libraries](https://tauri.app/start/prerequisites/) plus `libudev-dev`.

```sh
cd app
npm install
npm run tauri dev                     # run the app
DUALBRIDGE_DEMO=1 npm run tauri dev   # with simulated controllers
npm run dev                           # UI only, in a browser, simulated backend
npm run tauri build                   # build the installer for this OS
```

From the repository root:

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

| Path | What it is |
|---|---|
| `crates/dualbridge-core` | Controller protocols, lighting engine, mapping, profiles. No OS dependencies. |
| `crates/dualbridge-hid` | Device discovery, hotplug, per-controller input/output threads, mock backend |
| `crates/dualbridge-virtual` | Virtual Xbox controller (ViGEmBus), HidHide, mock backend |
| `app/src-tauri` | Tauri 2 desktop app: engine threads (hotplug, lighting and UI snapshots), commands, tray, NSIS installer hooks |
| `app/ui` | Svelte + TypeScript interface (English and French) |
| `tools` | Scripts that make the controller pictures and the README images |

## Contributing

Issues and pull requests are welcome. The maintainers can't test every controller and OS combination, so **hardware test reports are especially valuable**: please include your controller model, the connection (USB or Bluetooth) and your OS version. The [hardware test checklist](docs/hardware-testing.md) lists what to try, and the [roadmap](docs/ROADMAP.md) shows what comes next.

## License

DualBridge is free software under the [GPL-3.0](LICENSE).

The controller photos come from Wikimedia Commons and keep their own licenses: the DualSense by Chris Woodrich ([CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/)), the DualShock 4 and the Pro Controller by Evan-Amos (public domain). The screenshots and banners in [`docs/images`](docs/images) show these photos, so they are shared under CC BY-SA 4.0 as well. Details in [`CREDITS.md`](app/ui/src/assets/controllers/CREDITS.md).

DualBridge is an independent project inspired by DS4Windows. It is not affiliated with DS4Windows, Sony, Nintendo, Microsoft or Apple. PlayStation, DualShock and DualSense are trademarks of Sony Interactive Entertainment, Nintendo Switch is a trademark of Nintendo, and Xbox is a trademark of Microsoft.
