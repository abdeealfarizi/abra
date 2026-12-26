# ABRA version history

## 1.0.1

- **Smoother Visor**: its shape, light and shadow now move together when it opens, closes or switches between music,
  focus, tasks and your shelf. In 1.0.0 the corners and round buttons could look cut off for a moment.

## 1.0.0

The first full release. Everything built since 0.6.2 is in here.

- **New Visor**: it shows one thing at a time, each with its own colour, and round buttons switch between music, focus,
  tasks and your shelf. Lyrics are large, follow the song, and you can click a line to jump to it.
- **Notifications in the Visor**: messages from any app, with a preview or only the app's name and logo. Reply, open or
  copy a one-time code from there.
- **Finder**: opens your folders instead of File Explorer, with icon, list, column and gallery views. `Space` previews a file.
- **Notification Center**: click the clock for your Windows notifications and widgets.
- **Window buttons**: red, yellow and green on the active window, with tiling from the green one.
- **New glass** across the Deck, Rail, menus and panels, and sharper text everywhere.
- **Overview, the app switcher and Settings** are redrawn, and Settings no longer flickers when you change pages.
- **Wi-Fi and Bluetooth** lists update live. ABRA explains each permission before it asks.
- **Also new**: Mac-style cursors and sounds, screenshots with `Alt` + `Shift` + `3` / `4` / `5`, Game Mode, a desktop
  right-click menu, About This PC, a setup assistant and a new logo.
- **Icon packs**: *Settings → Appearance* opens the icon pack folder, and new icons appear without a restart. See the
  [guide](GUIDE.md#icon-packs).
- **Lighter**: ABRA returns memory to Windows when it has nothing to do.

## 0.6.2

- **Start at sign‑in no longer looks suspicious**: ABRA now registers its sign‑in task through the Windows Task Scheduler
  API instead of running `schtasks.exe` with a temporary file, which Microsoft Defender could flag as
  `Behavior:Win32/Persistence.A!ml` (#11).
- **No more scrambled text**: ABRA's bundled font now has its own family name, *ABRA Inter*, so it can't mix with an
  *Inter* font you installed yourself. That mix turned bold titles and dates in the Visor, Rail and Settings into random
  characters (#9). Medium and SemiBold text now really use the Medium and SemiBold weights too.

## 0.6.1

- **Español**: ABRA now speaks Spanish (*Settings → General → Language*). The whole interface is translated, including
  dates, the calendar, Focus sessions, tasks, the Rail app menus and the Send to phone page. Thanks to
  [itssebxs](https://github.com/itssebxs) for this community contribution!
- The Visor size slider is now labelled **Visor size**, so it no longer shares its name with the Deck's size group.
- Other apps' own menus in the Rail are shown exactly as the app provides them, in every language.

## 0.6.0

- **More than one screen**: choose where the Deck, Rail, Visor and desktop widgets appear (*Main*, *Screen 1*, *Screen 2*…)
  under **Show on** in each page of Settings. Unplug a screen and everything moves to the main one; plug it back in and
  it returns. Mixed scaling (for example 100% and 150%) is handled per screen.
- **Presets**: one click restyles the Deck, Rail and Visor together — *Default*, *Prism* (bright glass), *Neon* (black with
  a glowing edge), *Aurora* (soft violet glass), *Stealth* (pure black, minimal) and *Pixel* (retro, square corners,
  monospace). *Settings → Appearance → Preset*; you can still fine‑tune everything afterwards.
- **Music visualizer styles** in the Visor: *Bars*, a 16‑band *Spectrum*, *Wave* and *Dots* (*Settings → Visor*).
- **Focus sessions** in the Visor: pick *Work*, *Study*, *Reading* or your own named session, each with its own focus and
  break length; four rounds with automatic breaks, a pill when each part ends, sessions that survive a restart, and a
  *Today* card with your focus minutes and the last 7 days.
- **Clipboard stack** in Quick Search: images (with thumbnails) and colour codes next to text, and **pins** for things you
  keep pasting. Only pinned items are saved to disk.
- **Quick actions**: drop files on the new *Quick actions* zone of the Visor to shrink images by half, convert them to JPG
  or PNG, or zip anything, saved next to the originals. Quick Search adds *Make a QR code from the clipboard* and *Pick a
  colour from the screen*.
- **Meeting companion**: ten minutes before a meeting in your Windows Calendar the Visor shows a countdown and a **Join**
  button when the event has a Meet, Zoom or Teams link; during the meeting it shows the time and whether your mic or
  camera is on.
- **Capsule modules**: choose what the idle Visor and Capsule show (greeting, clock, date, battery, CPU and RAM, Wi‑Fi
  network and your next calendar event), put them in any order, and show them one at a time or **side by side** (the
  first module stays on the left while the others take turns on the right). Add an accent dot or a soft edge glow
  (*Settings → Visor → Capsule modules*).
- **Community themes**: share your look as a small `.abratheme` text file and apply themes from others in one click
  (*Settings → Appearance → Community themes*). A theme can only set appearance options (preset, accent colour, font,
  visualizer, transparency, corners, glow, motion, decoration and Capsule modules). Every file is checked first: unknown
  keys are ignored and named, numbers are kept in range, and nothing in a theme is ever run, opened or downloaded.
- **Sturdier on more PCs**: Quick Search and Settings open on the screen your mouse is on, window animations work on
  every screen, external monitors get real brightness through DDC/CI (or software dimming on each screen), the Visor fits
  narrow portrait screens, YouTube thumbnails are no longer squashed into the album square, files on slow network
  drives no longer freeze the Visor shelf, and ABRA recovers by itself when the graphics driver resets or a laptop
  switches GPUs.
- **Smart Deck reacts right away**: when you switch to another app the Deck now hides at once, even while other
  windows keep popping up in the background.
- **Volume keys**: the volume up, down and mute keys now show only ABRA's glass HUD; the Windows volume bar no longer
  pops up on top of it.
- **Sensitivity**: choose *Quick* or *Relaxed* for the Deck, Rail and Visor. *Relaxed* waits about half a second at the
  screen edge, so they no longer pop up when the mouse just passes by; *Quick* also opens the Visor faster.
- **Fonts**: Inter, Segoe UI, Bahnschrift or a monospace font, applied after a one‑click restart, plus **Reduce motion**
  to keep the visualizer, Aurora light and Visor morph still (*Settings → Appearance → Text and motion*).

<p align="center">
  <img src="../assets/screenshots/notch-focus.png" alt="Focus session in the Visor" width="560">
  <img src="../assets/screenshots/notch-quick-actions.png" alt="Quick actions card in the Visor" width="560">
</p>
<p align="center">
  <img src="../assets/screenshots/visor-modules.png" alt="Capsule modules side by side: clock with an accent dot, CPU and RAM" width="440">
</p>
<p align="center">
  <img src="../assets/screenshots/settings-presets.png" alt="Appearance settings with presets" width="400">
  <img src="../assets/screenshots/settings-themes.png" alt="Community themes with validation status" width="400">
</p>
<p align="center">
  <img src="../assets/screenshots/settings-capsule.png" alt="Capsule modules settings" width="400">
</p>

## 0.5.0

- **Built‑in updates**: ABRA checks GitHub for a new release, shows it in the Visor and installs it with one click
  (*Settings → General → About*). The installer is checked against its SHA‑256 fingerprint before it runs.
- **Tasks & reminders**: press `Ctrl` + `Alt` + `N` (or **Add a task** in the Visor), type `15:30 meeting`,
  `10m stretch` or `tomorrow 08:00 report` right in the Visor and press Enter. The new **Tasks** page lists them, and
  reminders pop up in the Visor when they are due.
- **Visor pills**: short notices when Bluetooth earbuds, a mouse or a USB drive connects or disconnects.
- **Aurora**: while music plays, soft waves of light in the colours of the album art move along the bottom of the Visor
  and Capsule and rise with the bass, mids and treble — the Visor now has real depth.
- **A fresh look for the open Visor**: a two‑tone page title, the date and time in the middle, page dots instead of tabs,
  a colour for every page and no more grey boxes.
- **Visor & Capsule**: adjustable **size**, adjustable **distance from the top edge** for the Capsule, and a springy
  “water drop” animation when switching between them. **Send** now has a **Cancel** button.
- **Rail**: a **behaviour** setting like the Deck’s (Fixed · Overlay · Smart), **menus that match the app**
  (browsers, File Explorer, Office, code editors, Spotify), *About* opens the app’s own details, *Help → ABRA Guide*
  opens the guide, and Store apps show their real names.
- **Fullscreen**: the Rail, Visor and Deck now hide during fullscreen videos and games.
- **Fixes**: the Windows taskbar stays hidden after a restart, maximized apps no longer get an extra gap under the Rail,
  the Smart Visor reappears at the top edge reliably, and the Visor follows the app that is actually playing music.
- **Fixes from your reports**:
  - ABRA starts right after sign‑in instead of minutes later;
  - no more cursor stutter or freezes from ABRA’s input hooks;
  - brightness works on laptops where Windows can’t set it, using a gentle software dimmer instead;
  - Task Manager, Calculator and Notepad open again from ABRA;
  - smoother minimize and restore animations;
  - the Clock widget category shows a clock;
  - Settings closes with ✕ or `Esc`;
  - the tray icon opens Settings with a left click;
  - Quick Panel sliders follow the pointer all the way to both ends;
  - Settings → Appearance explains why the Deck looks solid when Windows transparency or battery saver is on.

<details>
<summary><b>In 0.4.1</b></summary>

- **New look out of the box**: a fresh install now starts with the Rail, Visor and Deck together, with an auto‑hiding
  Deck. Settings you already changed are kept.
- **Fixes**: the Visor battery percentage keeps updating instead of freezing after the first reading, and the Wi‑Fi and
  Bluetooth controls in the Quick Panel open their menus again instead of closing straight away.
</details>

<details>
<summary><b>In 0.4.0</b></summary>

- **Desktop widgets**: Clock, World Clock, Today, Month, Digital Clock, Battery and System Monitor, in the **Original** or
  **Crystal** material. Add them from a widget gallery; they snap to a tidy grid with a placeholder while you drag.
- **Capsule**: an optional floating, pill‑shaped Visor.
- **Global scale** (100 · 125 · 150%) for the Deck, Visor, Rail and Quick Panel.
- **Quick Panel editing**: drag controls to rearrange them (neighbours slide out of the way) and drag the glass corner
  handle to resize any control — Wi‑Fi down to a single circle, sliders vertical or wide, Playing from a play button up
  to a large card.
- **Wi‑Fi**: connect to your saved networks without location access, live signal strength, and new Wi‑Fi and battery icons
  in the Rail with the battery percentage inside, outside or hidden.
- **Windows** open and close with an animation; Scene cards fly in from where they sit.
- **Settings** redesigned with a floating glass sidebar, and your own image as the Rail logo.
- **Own names** for every part: Deck, Visor, Rail, Scene, Quick Search, Quick Panel, Overview and App Grid.
- **Fixes**: Deck pins survive app updates (Microsoft Store and auto‑updating apps), closed apps can be removed from the
  Deck, opening apps no longer freezes ABRA, the Visor and Deck always stay above other windows, and text can no longer be
  garbled by third‑party fonts.
- **Lighter**: about a third of the memory of the previous development build.
</details>

<details>
<summary><b>In 0.3.0</b></summary>

- A brand‑new Visor with **Play**, **Shelf** and **Timer** tabs, live lyrics, a music idle mode and download progress.
- **Send to phone**: drop files on the Visor and scan a QR code with any Android or iPhone.
- Wi‑Fi and Bluetooth pickers, the ABRA app icon and a **Buy me a coffee** button.
</details>
