# ABRA guide

The details behind the [README](../README.md): installing, every feature, privacy, building and troubleshooting.
Bahasa Indonesia: [PANDUAN.md](PANDUAN.md). Older versions: [CHANGELOG.md](CHANGELOG.md).

- [Install](#install)
- [How to use each feature](#how-to-use-each-feature)
- [Turn off what you don't want](#modular-turn-off-what-you-dont-want)
- [Privacy](#privacy)
- [Build from source](#build-from-source)
- [Configuration and troubleshooting](#configuration--troubleshooting)

---

## Install

> Requires **Windows 11** (build 22000 or newer), 64‑bit.

Download from the **[Releases](https://github.com/abdeealfarizi/abra/releases)** page, or from the **[ABRA website](https://abdeealfarizi.github.io/abra-site/)**, which always links to the latest version:

| File | Best for |
|---|---|
| `ABRA-Setup-1.0.0.exe` | Most people. Per‑user install, **no administrator rights**, optional Start menu shortcut and “launch at sign‑in”, clean uninstall from *Windows Settings → Apps*. |
| `ABRA-1.0.0-win-x64.zip` | Portable. Extract anywhere and keep `abra.exe`, `abra-guard.exe` and the `fonts` folder **together**. |

### Installer

1. Run `ABRA-Setup-1.0.0.exe`.
2. Windows SmartScreen may warn about an unsigned app: choose **More info → Run anyway** (only for files from this repository).
3. Pick the options you want (Start menu shortcut, launch at sign‑in) and finish. ABRA starts.

### “My antivirus says it’s a virus”

Some antivirus engines flag ABRA (for example on VirusTotal). It’s a **false positive**: ABRA is unsigned, new, and does
things that look unusual to a heuristic scanner, because a desktop shell has to do them — hiding the taskbar, a keyboard hook for
Alt+Tab, moving other apps’ windows, and starting at sign‑in. There is no telemetry and the full source is in this repository.

To make sure your copy is the real one:

1. Download only from the **[Releases](https://github.com/abdeealfarizi/abra/releases)** page of this repository.
2. In PowerShell run `Get-FileHash .\ABRA-Setup-1.0.0.exe -Algorithm SHA256` and compare the result with the
   **sha256** shown next to the file on the Releases page. They must match exactly.
3. If you prefer, build ABRA yourself from source (see below).

If Windows Defender quarantines the file, you can restore it from *Windows Security → Virus & threat protection →
Protection history*, but only after the fingerprint check above matches. Before 0.6.2, turning on *Launch at sign‑in*
could trigger `Behavior:Win32/Persistence.A!ml`; update to 0.6.2 or later, which registers the sign‑in task in a way
Defender no longer treats as suspicious.

### Portable

1. Extract the zip to a folder you keep, for example `Documents\ABRA`.
2. Double‑click `abra.exe`.

### First run

- The Windows taskbar hides and the Rail, Visor and Deck appear. The Deck hides itself until you move the pointer to the
  bottom of the screen (turn the takeover off in *Settings → General* if you prefer your taskbar).
- Open **Settings**: right‑click the Deck → **ABRA Settings…**, or click the logo in the Rail.
- Language: *Settings → General → Language* (**English**, **Indonesia** or **Español**).

### Updating from an older version

Install 1.0.0 over the old version. Your settings, pinned apps and Quick Panel layout are kept. From 0.5.0 on, ABRA
offers new versions itself.

### Quit and uninstall

- **Quit**: right‑click an empty part of the Deck (or the Start icon) → **Quit ABRA**. The taskbar comes back automatically.
  If ABRA is ever killed, `abra-guard.exe` restores the taskbar and any windows it moved.
- **Uninstall**: *Windows Settings → Apps → Installed apps → ABRA → Uninstall* (installer), or quit ABRA and delete the folder
  (portable). Your settings are in `%APPDATA%\ABRA`; delete that folder too for a clean removal.

---

## How to use each feature

### Deck

The dock at the bottom of the screen.

- Click an icon to open or switch to an app. Running apps have a dot, and hovering one shows live previews of its windows.
- Right-click an app to keep it in the Deck, remove it, change its icon or close it. Drag icons to reorder them.
- Apps you closed recently stay on the right. Next to them are your **Downloads** and the **Trash**.
- Minimized windows fly into the Deck. Choose the effect, size, magnification and behaviour in *Settings → Deck*.

### Visor

The notch at the top of the screen. Choose **Visor** (attached to the edge) or **Capsule** (floating) in
*Settings → Visor → Shape*. While music plays it shows the album cover and the current lyric line.

Rest the pointer on it, or click it, to open it. It shows one thing at a time, and the round buttons under it switch to
the others. The `←` and `→` keys do the same, `Esc` closes it.

<p align="center">
  <img src="../assets/screenshots/visor-music.jpg" alt="The Visor playing a song with lyrics" width="560">
</p>

- **Music**: click a lyric line to jump there, scroll to look ahead, click the cover to pause. Jumping works in players
  that allow it. Put your own `Artist - Title.lrc` files in `%APPDATA%\ABRA\lyrics`, or let ABRA look them up on
  [LRCLIB](https://lrclib.net).
- **Focus**: turn the dial to set the minutes, then press **Start**. A session has four rounds with breaks in between.
- **Tasks**: your to-do list. `Ctrl` + `Alt` + `N` adds a task from anywhere. A time at the start makes it a reminder:
  `15:30 …`, `10m …`, `2h …`, `tomorrow 08:00 …`.
- **Shelf**: drag files onto the Visor and drop them on **Save**, **Send to phone** or **Convert** (JPG, PNG, half size or
  ZIP). Drag them out again when you need them.
- **Messages, downloads and meetings** appear when there is something to show. Meetings from your Windows calendar get a
  **Join** button when they have a link.

**Notifications in the Visor**: *Settings → Visor → Notifications → Show in Visor* has *With preview*, *App name* (hides the
text) and *Off*, and you can choose per app. ABRA needs your permission in Windows to read them. **Reply** uses the reply
box that Windows provides.

**Send to phone**: scan the QR code with your phone's camera and tap **Download**. It works with Android and iPhone without
an app. Both devices must be on the same Wi-Fi. If Windows Firewall asks, allow ABRA on **Private networks**.

### Rail

The menu bar.

- **Logo menu**: About This PC, settings, App Grid, Overview, Force Quit, Sleep, Restart, Shut Down and Lock Screen.
- **App menus**: the active app's own menus when it has classic ones, otherwise menus made for it.
- **Right side**: Wi-Fi, battery, Quick Search, Quick Panel and the clock. Click the clock for Notification Center.
- The **Wi-Fi menu** lists your known networks and the ones nearby. Windows only shares nearby networks with apps when
  **Location** is on. ABRA never reads or stores your location.

### Finder

*Settings → General* has a switch that opens folders in ABRA's Finder instead of File Explorer.

- Icon, list, column and gallery views: `Ctrl` + `1` … `4`.
- `Space` previews a file, `Enter` renames it, `Ctrl` + `O` opens it, `Ctrl` + `Backspace` moves it to the Trash.
- `Ctrl` + `N` opens a new window, `Ctrl` + `Shift` + `N` makes a folder, `Ctrl` + `F` searches, `Ctrl` + `Z` undoes.
- Copying, moving and deleting go through Windows itself, so you can undo them and deleted files land in the Recycle Bin.

### Notification Center

Click the clock. Your Windows notifications are grouped by app, with widgets below them. **Edit Widgets** adds, moves and
removes widgets, and you can also place them on the desktop.

<p align="center">
  <img src="../assets/screenshots/notification-center.jpg" alt="Notification Center" width="300">
</p>

### Quick Panel

Click the two-switch icon in the Rail for Wi-Fi, Bluetooth, display, sound, dark mode, music and more. Click the round
icon to switch Wi-Fi or Bluetooth on and off, and the rest of the tile to pick a network or device. **Edit Controls** lets
you move, resize, add and remove controls.

### Quick Search

`Ctrl` + `Space`. It finds apps, files and actions, does calculations, and keeps an optional clipboard history.

<p align="center">
  <img src="../assets/screenshots/spotlight.jpg" alt="Quick Search" width="560">
</p>

### Windows

- **Red, yellow and green buttons** close, minimize and zoom the active window. Rest the pointer on the green one for
  tiling. You can turn them off in *Settings → General*.
- **Overview** (`Ctrl` + `↑`) shows every window and your desktops.
- **Scene** keeps one window on stage and the others as cards at the side. Shift-click a card to group windows.
- **App Grid** (`Ctrl` + `Shift` + `Space`) shows all installed apps.
- **Screen Corners** run an action when the pointer rests in a corner.
- **Screenshots**: `Alt` + `Shift` + `3` for the screen, `4` for an area, `5` for the menu.
- **Game Mode** makes ABRA step aside while a game runs in fullscreen.

### Appearance and settings

*Settings → Appearance* has light, dark and automatic modes, the accent colour, icon styles, the glass material,
transparency, scale and presets. You can share your look as a small `.abratheme` file.

<p align="center">
  <img src="../assets/screenshots/dark.jpg" alt="ABRA in dark mode with Settings open" width="720">
</p>

### Icon packs

ABRA ships no icons from other people. It can read a pack that you download yourself, for the Windows apps that have a
clear Mac counterpart (Explorer, Calculator, Notepad, Settings, Terminal and so on). Other apps keep their own icons.

1. Download a pack of PNG icons, for example [macOS-26-Icons](https://github.com/zagnut531/macOS-26-Icons)
   (*Code → Download ZIP*).
2. Extract the ZIP.
3. In ABRA, open *Settings → Appearance → Icon pack folder* and move the extracted folder there.
4. Click the Settings window again. The Deck picks up the new icons without a restart.

That pack is a third-party project. It has no licence file and contains Apple's own icons, which remain the property of
Apple Inc. ABRA does not host it, include it or endorse it, so whether you may use it is between you and its owners.
Please do not share it as part of ABRA.

### Keyboard shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl` + `Space` | Quick Search |
| `Ctrl` + `Shift` + `Space` | App Grid |
| `Ctrl` + `1` … `4` | Inside Quick Search: Apps · Files · Actions · Clipboard |
| `Ctrl` + `Alt` + `N` | Add a task or reminder |
| `Ctrl` + `↑` | Overview |
| `Alt` + `Shift` + `3` / `4` / `5` | Screenshot: screen, area, menu |
| `` Alt + ` `` | Next window of the same app |
| `Ctrl` + `Alt` + `H` / `M` / `Q` | Hide, minimize or quit the active app |
| `Alt` + `Tab` | ABRA window switcher (while Scene is on) |
| `Esc` | Close the active overlay |

The complete guide in Indonesian is in [`PANDUAN.md`](PANDUAN.md).

---

## Modular: turn off what you don’t want

Every part of ABRA is independent. Keep only the pieces you like:

| Part | Where to turn it off |
|---|---|
| Deck | *Settings → Deck → Enable Deck* |
| Visor | *Settings → Visor → Enable Visor* |
| Rail | *Settings → Rail → Enable Rail* |
| Widgets | Right‑click a widget → *Remove Widget* |
| Scene | *Settings → Scene*, or the Quick Panel control |
| Screen Corners | *Settings → Screen Corners* (set each corner to “None”) |
| Windows taskbar | *Settings → General → Hide the Windows taskbar* (turn off to keep your taskbar) |
| Finder | *Settings → General* (File Explorer comes back) |
| Window buttons | *Settings → General* |
| Window animations | *Settings → General → Window animations* |
| Recent apps in the Deck | *Settings → Deck → Recent apps* |

Use only the Deck with your normal taskbar, only the Visor, only the Rail — any mix works.

---

## Privacy

**ABRA does not collect, store or send any data about you.** There is no telemetry, no analytics, no account and no ads.
Everything ABRA knows stays on your PC, in `%APPDATA%\ABRA`.

- **Lyrics**: if a song has no local `.lrc` file, ABRA asks [LRCLIB](https://lrclib.net) using only the title, artist,
  album and length. You can turn it off (*Settings → Visor*).
- **Update check**: about once every 12 hours ABRA reads the public list of releases from `api.github.com`. Nothing about
  you is sent. Turn it off in *Settings → General → About*. Updates are only downloaded when you click **Update**.
- **Tasks** are stored on your PC in `%APPDATA%\ABRA\todo.txt`.
- **Send to phone** runs a tiny temporary web server on your **local network only**, under a random link, serving only the files
  you dropped. It stops when you click Cancel, after 15 idle minutes, or when ABRA quits.
- **Read‑only, on demand**: saved Wi‑Fi network names and signal strength, Bluetooth devices, calendar events, download
  progress (file names and sizes only), and which apps use the microphone / camera. ABRA never reads your location.
- **Clipboard history** is optional, text only, kept in memory for 8 hours and never written to disk.
- **Notifications**: with your permission, ABRA reads the notifications Windows is showing so they can appear in
  Notification Center and the Visor. They are never written to disk or sent.
- **Keyboard hooks** act on ABRA's own keys only: the app switcher, the volume keys, `Win+E`, and `Space`, `Esc` and the
  arrow keys while an ABRA menu, preview or Finder window is in use. For `Space`, ABRA also remembers the time you last typed
  (never which key), so a preview doesn't pop up while you are writing. Keystrokes are never logged or sent.
- Release builds are checked so that they contain no paths or user names from the developer’s PC.

---

## Built with

- **[Rust](https://www.rust-lang.org)** — the whole app, in five crates.
- **[windows‑rs](https://github.com/microsoft/windows-rs)** — direct access to Win32 and WinRT APIs.
- **Windows.UI.Composition** — GPU‑composited visuals, springs and blur for the glass materials and all animations, with
  one shared graphics device for the whole app.
- **Win32 / WinRT platform APIs** — WASAPI, System Media Transport Controls, WLAN, Bluetooth, network information, WIC,
  GDI text rendering, OLE drag and drop.
- **[Inno Setup](https://jrsoftware.org/isinfo.php)** — the installer.
- Bundled font: **[Inter](https://rsms.me/inter/)** (SIL Open Font License), shipped under the family name *ABRA Inter* so it never clashes with an Inter font installed on the PC, with Segoe UI Variable as the fallback.
  ABRA never uses fonts you installed yourself, so a broken third‑party font can’t garble its text.

No Electron, no web view, no .NET runtime. Self‑written pieces include the QR‑code encoder, the LRC lyrics parser and the
small HTTP server for *Send to phone*.

---

## Build from source

<details>
<summary><b>Step by step</b></summary>

### 1. Install the toolchain

1. Install **Rust** with [rustup](https://rustup.rs) and select the MSVC toolchain:
   ```powershell
   rustup default stable-x86_64-pc-windows-msvc
   ```
2. Install **Visual Studio Build Tools** with the workload **Desktop development with C++** (includes `link.exe` and the Windows 11 SDK).
3. Install **Git**.

### 2. Clone and build

```powershell
git clone https://github.com/abdeealfarizi/abra.git
cd abra
cargo build --release
.\target\release\abra.exe
```

You get `abra.exe` and `abra-guard.exe` in `target\release\`.

> **“link.exe not found”?** Install the C++ workload above, or create a local `.cargo\config.toml` that points Cargo at `rust-lld`
> and your MSVC / Windows SDK library folders. `.cargo/` is git‑ignored because it holds machine‑specific paths.

### 3. Tests and release build

```powershell
cargo test --workspace

winget install JRSoftware.InnoSetup                            # once
powershell -File installer\build-installer.ps1 -Version 1.0.0
```

The release script rebuilds ABRA with local paths stripped, **refuses to continue** if a binary still contains your user
name or a local path, and writes `dist\ABRA-Setup-1.0.0.exe` and `dist\ABRA-1.0.0-win-x64.zip`.

### 4. Safe experiments

Run an **isolated** instance that does not touch your real settings:

```powershell
$env:NACRE_CONFIG_DIR = "$PWD\target\cfg-test"
.\target\release\abra.exe --keep-taskbar --exit-after 30
```

Useful flags: `--keep-taskbar`, `--no-dock`, `--no-island`, `--no-hud`, `--open-settings`, `--open-widgets`,
`--exit-after <seconds>`, `--add-app <path>`, `--set-icon <app|start|launchpad> <image>`. Set `NACRE_NO_LAUNCH=1` to stop the
test instance from opening links and apps; it writes them to the log instead.

> With Scene on, ABRA moves your real windows. Let a test instance exit normally (`--exit-after`) instead of killing it.

Testing several screens on one display: set `NACRE_FAKE_MONITORS_FILE` to a text file such as
`0,0,960,1080;960,0,960,1080@144` (each screen is `x,y,width,height`, optional `@dpi`, the first one is the main screen).
ABRA splits your display into those screens and re‑reads the file every second, so editing it simulates plugging or
unplugging a screen.

</details>

### Project layout

| Path | Contents |
|---|---|
| `crates/core` | Pure, unit‑tested logic: Visor state, lyrics, QR codes, Deck layout, widgets, settings, i18n, icons |
| `crates/platform` | Win32 / WinRT wrappers: windows, media, audio, Wi‑Fi, Bluetooth, downloads, icons, text, local send server |
| `crates/ui` | The glass materials on `Windows.UI.Composition`, the shared graphics device and live window capture |
| `crates/app` | The `abra` app: Deck, Visor, Rail, Quick Panel, Quick Search, Scene, Widgets, Settings |
| `crates/guard` | `abra-guard`, the watchdog that restores the taskbar and moved windows |
| `docs/` · `installer/` · `tools/` | Indonesian user guide, installer and release script, taskbar safety test |

Internal crates are named `nacre-*` (the former codename), and some internal names (settings keys, window classes, flags such
as `--no-dock`) keep their original words so existing settings keep working.

---

## Configuration & troubleshooting

Settings live in `%APPDATA%\ABRA\settings.cfg` (plain `key=value`), next to `pins.txt` (Deck), `icons.txt` (custom icons),
`cc_layout.txt` (Quick Panel), `widgets.txt` (widget positions), `actions.txt` (Quick Search quick keys),
`stage_exclude.txt`, `lyrics\` and `abra.log`. Set `NACRE_CONFIG_DIR` to use another folder.

- **Taskbar missing after a crash** — start `abra.exe` and quit normally, or let `abra-guard.exe` do it.
- **A window seems to have vanished** — Scene parked it. Start ABRA again; it restores parked windows.
- **Phone can’t open the Send link** — same Wi‑Fi on both? Allow ABRA in Windows Firewall for Private networks.
- **Wi‑Fi menu shows only saved networks** — Windows needs *Location* allowed before apps can see nearby networks.
- **A hotkey does nothing** — another program owns the shortcut (see `abra.log`).

**Known limitations**: dragging a Scene card onto the stage isn’t implemented (Shift‑click to group); Focus, Hotspot,
Nearby Sharing and Airplane mode open the matching Windows Settings page; only Bluetooth audio devices connect from the menu;
*Send to phone* sends files, not folders; the World Clock uses fixed time zones without daylight saving; multi‑screen support is new and
has been tested with simulated screens, so please report how it behaves on your setup.

---

## Trademarks

ABRA is an independent, fan-made project. It is not affiliated with, endorsed by or sponsored by Apple Inc. "Apple", "Mac",
"macOS", "Tahoe", "Finder", "Liquid Glass", "Dynamic Island", "Stage Manager", "Mission Control", "Spotlight", "Launchpad",
"AirDrop", "AirPlay" and related names are trademarks of Apple Inc. ABRA ships no Apple code, icons, fonts or other assets.
