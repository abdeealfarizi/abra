<p align="center">
  <img src="assets/logo-rounded.png" alt="ABRA logo" width="128">
</p>

<h1 align="center">ABRA</h1>

<p align="center">
  <b>Windows 11, with the feel of a Mac.</b><br>
  A dock, a menu bar, a notch, a Finder and more, in one small native app.
</p>

<p align="center">
  <a href="https://github.com/abdeealfarizi/abra/releases/latest"><img alt="Latest version" src="https://img.shields.io/github/v/release/abdeealfarizi/abra?label=version&color=0a84ff"></a>
  <a href="https://github-release-stats.ghostbyte.dev/abdeealfarizi/abra"><img alt="Total downloads" src="https://img.shields.io/github/downloads/abdeealfarizi/abra/total?label=downloads&color=brightgreen"></a>
  <img alt="Windows 11, 64-bit" src="https://img.shields.io/badge/Windows%2011-64--bit-0078D4">
  <a href="LICENSE.md"><img alt="License: PolyForm Noncommercial" src="https://img.shields.io/badge/license-PolyForm%20Noncommercial-lightgrey"></a>
  <a href="https://saweria.co/kreativadev"><img alt="Buy me a coffee" src="https://img.shields.io/badge/Buy%20me%20a%20coffee-Saweria-faae2b?logo=buymeacoffee&logoColor=black"></a>
</p>

<p align="center">
  <a href="https://github.com/abdeealfarizi/abra/releases/latest"><b>Download</b></a>
  &nbsp;·&nbsp;
  <a href="https://abdeealfarizi.github.io/abra-site/">Website</a>
  &nbsp;·&nbsp;
  <a href="docs/GUIDE.md">Guide</a>
  &nbsp;·&nbsp;
  <a href="docs/PANDUAN.md">Panduan (Bahasa Indonesia)</a>
  &nbsp;·&nbsp;
  <a href="docs/CHANGELOG.md">Changelog</a>
</p>

<p align="center">
  <img src="assets/screenshots/hero.jpg" alt="ABRA on Windows 11: a menu bar and notch at the top, a Finder window, and a dock at the bottom">
</p>

ABRA replaces the parts of Windows 11 you look at all day with ones that look and behave like a Mac. Your apps, files and
games stay where they are, and quitting ABRA brings the normal taskbar back.

It is written from scratch in Rust and draws with the same graphics layer Windows uses. There is no Electron or web view
inside, no account, no ads and no tracking. It is free.

## Contents

- [Features](#features)
- [Install](#install)
- [Getting started](#getting-started)
- [Keyboard shortcuts](#keyboard-shortcuts)
- [Use only the parts you want](#use-only-the-parts-you-want)
- [Privacy](#privacy)
- [Troubleshooting](#troubleshooting)
- [Known limitations](#known-limitations)
- [Build from source](#build-from-source)
- [Contributing](#contributing)
- [Support ABRA](#support-abra)
- [License and credits](#license-and-credits)

## Features

ABRA has its own name for each part. This is what they are:

| Part | What it is |
|---|---|
| [**Visor**](#visor-the-notch) | The notch: music, focus timer, tasks, files and messages |
| [**Deck**](#deck-the-dock) | The dock: your apps, Downloads and the Trash |
| [**Rail**](#rail-the-menu-bar) | The menu bar: app menus, Wi-Fi, battery and the clock |
| [**Finder**](#finder) | A file window that opens instead of File Explorer |
| [**Quick Search**](#quick-search) | Search for apps and files, and do sums |
| [**Quick Panel**](#quick-panel) | Wi-Fi, Bluetooth, sound, display and other controls |
| [**Notification Center**](#notification-center-and-widgets) | Your notifications, with widgets below them |
| [**Overview and Scene**](#windows-and-desktops) | See every window at once, or keep one on stage |

### Visor, the notch

Rest the pointer on the notch and it opens. It shows one thing at a time, and the round buttons below it switch between
them. While it is closed, it shows the song that is playing and the current line of the lyrics.

<table>
  <tr>
    <td width="50%"><img src="assets/screenshots/visor-music.jpg" alt="The notch playing a song with synced lyrics"></td>
    <td width="50%"><img src="assets/screenshots/visor-focus.jpg" alt="The notch with a 25 minute focus timer"></td>
  </tr>
  <tr>
    <td><b>Music.</b> Lyrics follow the song. Click a line to jump to it, in players that allow it.</td>
    <td><b>Focus.</b> Turn the dial to set the minutes. A session has four rounds with breaks in between.</td>
  </tr>
  <tr>
    <td width="50%"><img src="assets/screenshots/visor-tasks.jpg" alt="The notch with a list of three tasks"></td>
    <td width="50%"><img src="assets/screenshots/visor-shelf.jpg" alt="The notch holding files, with a Send to phone button"></td>
  </tr>
  <tr>
    <td><b>Tasks.</b> Type <code>15:30 Call the bank</code> to get a reminder, or <code>25m</code> to start a timer.</td>
    <td><b>Shelf.</b> Drop files here to keep them close, send them to your phone with a QR code, or convert them.</td>
  </tr>
</table>

Messages from your apps can appear in the Visor too. You choose whether it shows the text, only the name of the app, or
nothing at all, and you can set this for each app.

<p align="center">
  <img src="assets/screenshots/visor-message.jpg" alt="The notch showing a message with a Reply button" width="560">
</p>

### Deck, the dock

- Icons grow under the pointer, running apps have a dot, and hovering over one shows live previews of its windows.
- Drag icons to reorder them. Right-click one to keep it, remove it, or give it another icon.
- Minimized windows fly into the Deck. Recently closed apps, your Downloads and the Trash sit on the right.
- It can stay on screen, hide until you need it, or hide only when a window covers it.

<p align="center">
  <img src="assets/screenshots/deck.jpg" alt="The dock with app icons, a Downloads folder and the Trash" width="720">
</p>

### Rail, the menu bar

- The menus of the active app, when it has classic menus. Other apps get a set of useful ones made for them.
- Wi-Fi, battery, search, the Quick Panel and the clock on the right.
- A logo menu with About This PC, settings, Force Quit, Sleep, Restart, Shut Down and Lock Screen.

### Finder

Folders open in a Mac-style window with icon, list, column and gallery views. Press `Space` to look inside a file without
opening it. Copying, moving and deleting go through Windows itself, so you can undo them, and deleted files land in the
Recycle Bin.

<p align="center">
  <img src="assets/screenshots/finder.jpg" alt="A Finder window with folders, pictures and documents" width="720">
</p>

### Quick Search

`Ctrl` + `Space` finds apps, files and actions, and does the maths. It also remembers text you copied, for up to 8 hours
and only in memory. You can turn that off.

<p align="center">
  <img src="assets/screenshots/spotlight.jpg" alt="Quick Search showing the answer to a calculation" width="560">
</p>

### Quick Panel

Wi-Fi, Bluetooth, brightness, sound, dark mode, music and more in one place. Pick a network or device straight from the
list, or press **Edit Controls** to move, resize, add and remove controls.

<p align="center">
  <img src="assets/screenshots/quick-panel.jpg" alt="The Quick Panel with round glass controls and sliders" width="400">
</p>

### Notification Center and widgets

Click the clock to see your Windows notifications, grouped by app, with widgets below them. **Edit Widgets** adds clocks, a
calendar, the battery and system load, and you can place widgets on the desktop as well.

<p align="center">
  <img src="assets/screenshots/notification-center.jpg" alt="Notification Center with messages, a calendar and clocks" width="300">
</p>

### Windows and desktops

- **Window buttons:** red, yellow and green buttons on the active window. Rest the pointer on the green one to tile it.
- **Overview:** see every open window and all your desktops at once.
- **Scene:** keep one window on stage and the others as cards at the side.
- **App Grid:** all your installed apps on one page.
- **Screen Corners:** run an action by resting the pointer in a corner.
- **Screenshots:** capture the screen or an area with Mac-style shortcuts.
- **Game Mode:** ABRA steps aside while a game runs in fullscreen.

### Appearance

Light, dark or automatic. Pick an accent colour, an icon style, how clear the glass is, and the size of everything. You can
save your look as a small `.abratheme` file and share it, or use an [icon pack](docs/GUIDE.md#icon-packs) you downloaded.
ABRA speaks English, Indonesian and Spanish.

<p align="center">
  <img src="assets/screenshots/dark.jpg" alt="ABRA in dark mode with the Settings window open">
</p>

## Install

You need **64-bit Windows 11** (build 22000 or newer). You don't need administrator rights.

| File | Best for |
|---|---|
| `ABRA-Setup-….exe` | Most people. Adds a Start menu shortcut and can start ABRA when you sign in. |
| `ABRA-…-win-x64.zip` | A portable copy. Extract it and keep all the files together. |

1. Download one of these files from the [latest release](https://github.com/abdeealfarizi/abra/releases/latest).
2. Run the installer, or `abra.exe` from the portable folder.

**Windows shows a warning?** ABRA isn't code-signed yet, so SmartScreen may stop it the first time. If you downloaded it from
this repository, choose *More info → Run anyway*. Some antivirus programs also flag it, because a dock has to do unusual
things such as hiding the taskbar and moving windows. The guide explains
[why this happens and how to check your download](docs/GUIDE.md#my-antivirus-says-its-a-virus).

**Updating:** ABRA tells you when there is a new version. You can also install it over the old one. Your settings and pinned
apps stay.

**Uninstalling:** go to *Windows Settings → Apps → Installed apps → ABRA*. For the portable copy, quit ABRA and delete the
folder. Your settings are in `%APPDATA%\ABRA`, so delete that folder too if you want nothing left.

## Getting started

1. Start ABRA. The Windows taskbar hides, and the Rail, Visor and Deck appear.
2. A short setup explains what ABRA uses and why. Turn on the permissions you want and skip the rest.
3. Right-click the Deck and choose **ABRA Settings…** to change the look, the language and which parts are on.

To leave ABRA, right-click an empty part of the Deck and choose **Quit ABRA**. The taskbar comes back. If ABRA ever closes
unexpectedly, a small helper called `abra-guard` restores the taskbar and any windows ABRA had moved.

## Keyboard shortcuts

| Shortcut | What it does |
|---|---|
| `Ctrl` + `Space` | Quick Search |
| `Ctrl` + `Shift` + `Space` | App Grid |
| `Ctrl` + `↑` | Overview |
| `Ctrl` + `Alt` + `N` | Add a task or reminder |
| `Alt` + `Shift` + `3` / `4` / `5` | Screenshot of the screen, an area, or the screenshot menu |
| `` Alt + ` `` | Next window of the same app |
| `Ctrl` + `Alt` + `H` / `M` / `Q` | Hide, minimize or quit the active app |
| `Space` in Finder | Preview the selected file |
| `Esc` | Close whatever ABRA has open |

The [guide](docs/GUIDE.md#finder) has the Finder shortcuts as well.

## Use only the parts you want

Every part works on its own. You can use just the dock with your normal taskbar, or just the notch.

| Part | Where to turn it off |
|---|---|
| Deck, Visor, Rail | *Settings → Deck*, *Visor* or *Rail* |
| Hiding the Windows taskbar | *Settings → General* |
| Finder and window buttons | *Settings → General* |
| Scene and Screen Corners | *Settings → Scene* or *Screen Corners* |
| Widgets | Right-click a widget |

## Privacy

**ABRA does not collect anything about you.** What it knows stays on your PC, in `%APPDATA%\ABRA`.

It goes online by itself for two things only, and you can turn both off:

| What | Where it goes | What it sends |
|---|---|---|
| Lyrics | [LRCLIB](https://lrclib.net) | The song's title, artist, album and length |
| Update check | GitHub | Nothing about you |

Some features need a permission from Windows:

| Permission | Why ABRA asks |
|---|---|
| Notifications | To show them in Notification Center and the Visor. They are never saved to disk or sent. |
| Location | Windows only lists nearby Wi-Fi networks when this is on. ABRA never reads your location. |
| Wi-Fi and Bluetooth | To switch them on and off, and to list your devices. |
| Calendar | To show your next meeting in the Visor. It is only read, never changed. |

*Send to phone* works over your own Wi-Fi, without a server in between. ABRA uses keyboard hooks for its own shortcuts, and
never records what you type. The [guide](docs/GUIDE.md#privacy) has the full list.

## Troubleshooting

| Problem | Try this |
|---|---|
| The taskbar is missing after a crash | Start ABRA again and quit it normally. |
| A window has disappeared | Scene may have moved it. Start ABRA again and it comes back. |
| The Wi-Fi list only shows saved networks | Turn on *Location* in Windows Settings. |
| The phone can't open the *Send to phone* link | Use the same Wi-Fi on both, and allow ABRA on private networks in Windows Firewall. |
| A shortcut does nothing | Another program is using it. |

Still stuck? [Open an issue](https://github.com/abdeealfarizi/abra/issues) with your ABRA version, your Windows version and
what you did before it went wrong.

## Known limitations

- The tray icons of other apps don't appear in the Rail yet.
- ABRA has only been tested with simulated screens on multi-monitor setups. Reports from real ones are welcome.
- The buttons and menus inside other apps keep their own look.
- Only Bluetooth audio devices can be connected from the menu.
- *Send to phone* sends files, not folders.

## Build from source

You need [Rust](https://rustup.rs) with the MSVC toolchain, and Visual Studio Build Tools with *Desktop development with C++*.

```powershell
git clone https://github.com/abdeealfarizi/abra.git
cd abra
cargo build --release
.\target\release\abra.exe
```

Run the tests with `cargo test --workspace`.

| Folder | What is inside |
|---|---|
| `crates/core` | Logic and layout, with unit tests and no Windows code |
| `crates/platform` | Access to Windows: audio, media, Wi-Fi, files, text and icons |
| `crates/ui` | The glass material and the graphics device |
| `crates/app` | The app itself: the Deck, Visor, Rail, Finder and Settings |
| `crates/guard` | The helper that restores the taskbar after a crash |

The [guide](docs/GUIDE.md#build-from-source) covers the installer, and how to run a test copy that leaves your own settings
alone.

## Contributing

Bug reports and ideas go to [Issues](https://github.com/abdeealfarizi/abra/issues). A screenshot or a short recording helps
a lot.

For code, please open an issue before you start on something big, so we can agree on it first. ABRA follows what a real Mac
does, and it can't include Apple's icons, fonts or sounds.

## Support ABRA

ABRA is made in spare time by [kreativa.dev](https://saweria.co/kreativadev). If you enjoy it, leave a star, tell a friend, or
[buy me a coffee](https://saweria.co/kreativadev). Thank you to everyone who already has.

## License and credits

ABRA is free for noncommercial use under the [PolyForm Noncommercial License 1.0.0](LICENSE.md).

- [Inter](https://rsms.me/inter/), the bundled font, is under the SIL Open Font License.
- [LRCLIB](https://lrclib.net) provides the lyrics.
- [windows-rs](https://github.com/microsoft/windows-rs) connects Rust to Windows.
- [itssebxs](https://github.com/itssebxs) wrote the Spanish translation.

ABRA is an independent project, not affiliated with or endorsed by Apple Inc., and it ships no Apple code, icons or fonts.
Mac, macOS and Finder are trademarks of Apple Inc.

Required Notice: Copyright (c) 2026 Abdee Alfarizi
