use crate::display::Screen;
use crate::finder::habits::Habits;
use crate::theme::{FontChoice, Preset, VisStyle};
use crate::notch::glance::{Capsule, Decor, Layout};
use crate::i18n::Lang;
use crate::visibility::policy::Mode;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Reveal {
    #[default]
    Quick,
    Calm,
}

impl Reveal {
    pub const ALL: [Reveal; 2] = [Reveal::Quick, Reveal::Calm];

    pub fn parse(s: &str) -> Option<Reveal> {
        match s.trim().to_ascii_lowercase().as_str() {
            "quick" | "cepat" | "fast" | "sensitive" => Some(Reveal::Quick),
            "calm" | "santai" | "relaxed" | "delay" => Some(Reveal::Calm),
            _ => None,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Reveal::Quick => "quick",
            Reveal::Calm => "calm",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Reveal::Quick => "Cepat",
            Reveal::Calm => "Santai",
        }
    }

    pub fn deck_ms(self) -> u32 {
        match self {
            Reveal::Quick => 200,
            Reveal::Calm => 550,
        }
    }

    pub fn rail_ms(self) -> u32 {
        match self {
            Reveal::Quick => 150,
            Reveal::Calm => 500,
        }
    }

    pub fn visor_edge_ms(self) -> u32 {
        match self {
            Reveal::Quick => 200,
            Reveal::Calm => 500,
        }
    }

    pub fn visor_open_ms(self) -> u32 {
        match self {
            Reveal::Quick => 180,
            Reveal::Calm => 450,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Behavior {
    Fixed,
    Overlay,
    Smart,
}

impl Behavior {
    pub fn parse(s: &str) -> Option<Behavior> {
        match s.trim().to_ascii_lowercase().as_str() {
            "fixed" | "tetap" | "permanent" => Some(Behavior::Fixed),
            "overlay" | "menimpa" => Some(Behavior::Overlay),
            "smart" | "autohide" | "auto-hide" | "auto" | "peek" | "hidden" => Some(Behavior::Smart),
            _ => None,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Behavior::Fixed => "fixed",
            Behavior::Overlay => "overlay",
            Behavior::Smart => "smart",
        }
    }

    pub fn mode(self) -> Mode {
        match self {
            Behavior::Fixed | Behavior::Overlay => Mode::Always,
            Behavior::Smart => Mode::AutoHide,
        }
    }

    pub fn reserves(self) -> bool {
        self == Behavior::Fixed
    }

    pub const ALL: [Behavior; 3] = [Behavior::Fixed, Behavior::Overlay, Behavior::Smart];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    Auto,
    Light,
    Dark,
}

impl Theme {
    pub fn parse(s: &str) -> Option<Theme> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" | "system" => Some(Theme::Auto),
            "light" | "terang" => Some(Theme::Light),
            "dark" | "gelap" => Some(Theme::Dark),
            _ => None,
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Theme::Auto => "auto",
            Theme::Light => "light",
            Theme::Dark => "dark",
        }
    }
    pub const ALL: [Theme; 3] = [Theme::Auto, Theme::Light, Theme::Dark];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlurStyle {
    Frosted,
    Clear,
    Vivid,
}

impl BlurStyle {
    pub fn parse(s: &str) -> Option<BlurStyle> {
        match s.trim().to_ascii_lowercase().as_str() {
            "frosted" | "buram" => Some(BlurStyle::Frosted),
            "clear" | "bening" => Some(BlurStyle::Clear),
            "vivid" | "hidup" => Some(BlurStyle::Vivid),
            _ => None,
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            BlurStyle::Frosted => "frosted",
            BlurStyle::Clear => "clear",
            BlurStyle::Vivid => "vivid",
        }
    }
    pub const ALL: [BlurStyle; 3] = [BlurStyle::Frosted, BlurStyle::Clear, BlurStyle::Vivid];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    Blur,
    Glass,
    Black,
}

impl Material {
    pub fn parse(s: &str) -> Option<Material> {
        match s.trim().to_ascii_lowercase().as_str() {
            "blur" | "buram" | "frosted" => Some(Material::Blur),
            "glass" | "liquid" | "liquidglass" => Some(Material::Glass),
            "black" | "hitam" => Some(Material::Black),
            "clear" | "transparan" | "transparent" => Some(Material::Glass),
            _ => None,
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Material::Blur => "blur",
            Material::Glass => "glass",
            Material::Black => "black",
        }
    }
    pub const ALL: [Material; 3] = [Material::Blur, Material::Glass, Material::Black];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarStyle {
    Light,
    Dark,
}

impl BarStyle {
    pub fn parse(s: &str) -> Option<BarStyle> {
        match s.trim().to_ascii_lowercase().as_str() {
            "light" | "terang" => Some(BarStyle::Light),
            "dark" | "gelap" => Some(BarStyle::Dark),
            _ => None,
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            BarStyle::Light => "light",
            BarStyle::Dark => "dark",
        }
    }
}

pub const ACCENT_MULTI: u8 = 255;

pub const ACCENTS: [[u8; 3]; 8] = [[10, 132, 255], [175, 82, 222], [255, 55, 95], [255, 69, 58], [255, 149, 10], [255, 204, 0], [48, 209, 88], [142, 142, 147]];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconStyle {
    Default,
    Dark,
    Clear,
    Tinted,
}

impl IconStyle {
    pub fn parse(s: &str) -> Option<IconStyle> {
        match s.trim().to_ascii_lowercase().as_str() {
            "default" | "bawaan" => Some(IconStyle::Default),
            "dark" | "gelap" => Some(IconStyle::Dark),
            "clear" | "bening" => Some(IconStyle::Clear),
            "tinted" | "berwarna" => Some(IconStyle::Tinted),
            _ => None,
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            IconStyle::Default => "default",
            IconStyle::Dark => "dark",
            IconStyle::Clear => "clear",
            IconStyle::Tinted => "tinted",
        }
    }
}

pub fn round_factor(round: u8) -> f32 {
    0.2 + 1.6 * (round.min(100) as f32 / 100.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotAction {
    None,
    Mission,
    Launchpad,
    Desktop,
    Stage,
    Notifications,
    Lock,
}

impl HotAction {
    pub const ALL: [HotAction; 7] =
        [HotAction::None, HotAction::Mission, HotAction::Launchpad, HotAction::Desktop, HotAction::Stage, HotAction::Notifications, HotAction::Lock];

    pub fn parse(s: &str) -> Option<HotAction> {
        Self::ALL.into_iter().find(|a| a.key() == s.trim().to_ascii_lowercase())
    }
    pub fn key(self) -> &'static str {
        match self {
            HotAction::None => "none",
            HotAction::Mission => "mission",
            HotAction::Launchpad => "launchpad",
            HotAction::Desktop => "desktop",
            HotAction::Stage => "stage",
            HotAction::Notifications => "notifications",
            HotAction::Lock => "lock",
        }
    }
    pub fn next(self) -> HotAction {
        let i = Self::ALL.iter().position(|a| *a == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ShortText {
    len: u8,
    buf: [u8; 96],
}

impl ShortText {
    pub const EMPTY: ShortText = ShortText { len: 0, buf: [0; 96] };

    pub fn new(s: &str) -> ShortText {
        let clean: String = s.chars().filter(|c| !c.is_control()).collect();
        let clean = clean.trim();
        let mut end = clean.len().min(96);
        while !clean.is_char_boundary(end) {
            end -= 1;
        }
        let mut buf = [0u8; 96];
        buf[..end].copy_from_slice(&clean.as_bytes()[..end]);
        ShortText { len: end as u8, buf }
    }

    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.buf[..self.len as usize]).unwrap_or("")
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl Default for ShortText {
    fn default() -> Self {
        ShortText::EMPTY
    }
}

impl std::fmt::Debug for ShortText {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self.as_str())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub takeover: bool,
    pub dock: Behavior,
    pub notch: Behavior,
    pub blur: u8,
    pub style: BlurStyle,
    pub transparency: u8,
    pub theme: Theme,
    pub lang: Lang,
    pub dock_material: Material,
    pub dock_round: u8,
    pub notch_material: Material,
    pub notch_round: u8,
    pub autostart: bool,
    pub dock_size: u8,
    pub dock_gap: u8,
    pub dock_zoom: u8,
    pub dock_margin: u8,
    pub anim: bool,
    pub dock_enabled: bool,
    pub notch_enabled: bool,
    pub notch_hover_open: bool,
    pub win_shadow: bool,
    pub traffic_lights: bool,
    pub game_mode: bool,
    pub desktop_menu: bool,
    pub quick_look: bool,
    pub mac_pointer: bool,
    pub ui_sounds: bool,
    pub volume_sound: bool,
    pub start_sound: bool,
    pub access_told: bool,
    pub spot_list: bool,
    pub finder: bool,
    pub finder_look: Habits,
    pub visor_notices: u8,
    pub menubar: bool,
    pub clock_24h: bool,
    pub menubar_glass: bool,
    pub menubar_material: bool,
    pub menubar_style: BarStyle,
    pub hot: [HotAction; 4],
    pub stage: bool,
    pub switcher: bool,
    pub stage_right: bool,
    pub stage_size: u8,
    pub stage_gap: u8,
    pub stage_count: u8,
    pub stage_speed: u8,
    pub stage_desktop_click: bool,
    pub stage_media: bool,
    pub stage_icons: u8,
    pub stage_titles: bool,
    pub hide_desktop_icons: bool,
    pub dock_plates: bool,
    pub above_fullscreen: bool,
    pub clipboard_history: bool,
    pub icon_style: IconStyle,
    pub icon_tint: u8,
    pub accent: u8,
    pub icon_variant: u8,
    pub min_effect: u8,
    pub notch_idle: u8,
    pub greet_name: ShortText,
    pub greet_text: ShortText,
    pub lyrics_compact: bool,
    pub lyrics_online: bool,
    pub notch_downloads: bool,
    pub notch_send: bool,
    pub mac_shortcuts: bool,
    pub downloads_stack: bool,
    pub recent_apps: bool,
    pub icon_pack: bool,
    pub ui_scale: u8,
    pub notch_island: bool,
    pub widget_style: u8,
    pub battery_pct: u8,
    pub rail: Behavior,
    pub dock_reveal: Reveal,
    pub rail_reveal: Reveal,
    pub notch_reveal: Reveal,
    pub notch_scale: u8,
    pub island_gap: u8,
    pub update_check: bool,
    pub notch_glow: bool,
    pub pill_devices: bool,
    pub pill_notices: bool,
    pub pill_reminders: bool,
    pub todo_hotkey: bool,
    pub deck_screen: Screen,
    pub rail_screen: Screen,
    pub notch_screen: Screen,
    pub widget_screen: Screen,
    pub preset: Preset,
    pub visualizer: VisStyle,
    pub font: FontChoice,
    pub reduce_motion: bool,
    pub focus_cat: u8,
    pub focus_mins: [u8; crate::focus::CATS],
    pub break_mins: [u8; crate::focus::CATS],
    pub focus_name: ShortText,
    pub capsule: Capsule,
    pub capsule_layout: Layout,
    pub capsule_decor: Decor,
    pub accent_rgb: Option<[u8; 3]>,
    pub meeting_companion: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            takeover: true,
            dock: Behavior::Smart,
            notch: Behavior::Fixed,
            blur: 100,
            style: BlurStyle::Clear,
            transparency: 50,
            theme: Theme::Auto,
            lang: Lang::Id,
            dock_material: Material::Glass,
            dock_round: 62,
            notch_material: Material::Black,
            notch_round: 60,
            autostart: false,
            dock_size: 48,
            dock_gap: 8,
            dock_zoom: 184,
            dock_margin: 8,
            anim: true,
            dock_enabled: true,
            notch_enabled: true,
            notch_hover_open: true,
            win_shadow: true,
            traffic_lights: true,
            game_mode: true,
            desktop_menu: true,
            quick_look: true,
            mac_pointer: true,
            ui_sounds: true,
            volume_sound: false,
            start_sound: false,
            access_told: false,
            spot_list: false,
            finder: true,
            finder_look: Habits::default(),
            visor_notices: 2,
            menubar: true,
            clock_24h: false,
            menubar_glass: false,
            menubar_material: false,
            menubar_style: BarStyle::Dark,
            hot: [HotAction::None; 4],
            stage: false,
            switcher: true,
            stage_right: false,
            stage_size: 152,
            stage_gap: 20,
            stage_count: 6,
            stage_speed: 100,
            stage_desktop_click: true,
            stage_media: false,
            stage_icons: 2,
            stage_titles: true,
            hide_desktop_icons: true,
            dock_plates: true,
            above_fullscreen: false,
            clipboard_history: true,
            icon_style: IconStyle::Default,
            icon_tint: 0,
            accent: 0,
            icon_variant: 1,
            min_effect: 0,
            notch_idle: 1,
            greet_name: ShortText::EMPTY,
            greet_text: ShortText::EMPTY,
            lyrics_compact: true,
            lyrics_online: true,
            notch_downloads: true,
            notch_send: true,
            mac_shortcuts: true,
            downloads_stack: true,
            recent_apps: true,
            icon_pack: true,
            ui_scale: 100,
            notch_island: false,
            widget_style: 0,
            battery_pct: 2,
            rail: Behavior::Fixed,
            dock_reveal: Reveal::Quick,
            rail_reveal: Reveal::Quick,
            notch_reveal: Reveal::Quick,
            notch_scale: 100,
            island_gap: 7,
            update_check: true,
            notch_glow: true,
            pill_devices: true,
            pill_notices: false,
            pill_reminders: true,
            todo_hotkey: true,
            deck_screen: Screen::Follow,
            rail_screen: Screen::Primary,
            notch_screen: Screen::Primary,
            widget_screen: Screen::Primary,
            preset: Preset::Default,
            visualizer: VisStyle::Bars,
            font: FontChoice::Inter,
            reduce_motion: false,
            focus_cat: 0,
            focus_mins: crate::focus::DEFAULT_FOCUS,
            break_mins: crate::focus::DEFAULT_BREAK,
            focus_name: ShortText::EMPTY,
            meeting_companion: true,
            capsule: Capsule::default(),
            capsule_layout: Layout::Rotate,
            capsule_decor: Decor::None,
            accent_rgb: None,
        }
    }
}

impl Settings {
    pub fn parse(text: &str) -> Settings {
        let mut s = Settings::default();
        let mut legacy_glass = false;
        let mut tahoe = false;
        for line in text.trim_start_matches('\u{feff}').lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            match k {
                "takeover" => {
                    if let Some(b) = parse_bool(v) {
                        s.takeover = b;
                    }
                }
                "dock" => s.dock = Behavior::parse(v).unwrap_or(s.dock),
                "notch" => s.notch = Behavior::parse(v).unwrap_or(s.notch),
                "blur" => s.blur = v.parse::<i32>().map(|n| n.clamp(0, 100) as u8).unwrap_or(s.blur),
                "style" => {}
                "transparency" => s.transparency = v.parse::<i32>().map(|n| n.clamp(0, 100) as u8).unwrap_or(s.transparency),
                "theme" => s.theme = Theme::parse(v).unwrap_or(s.theme),
                "lang" => s.lang = Lang::parse(v).unwrap_or(s.lang),
                "dock_material" => s.dock_material = Material::parse(v).unwrap_or(s.dock_material),
                "notch_material" => s.notch_material = Material::parse(v).unwrap_or(s.notch_material),
                "dock_round" => s.dock_round = v.parse::<i32>().map(|n| n.clamp(0, 100) as u8).unwrap_or(s.dock_round),
                "notch_round" => s.notch_round = v.parse::<i32>().map(|n| n.clamp(0, 100) as u8).unwrap_or(s.notch_round),
                "dock_size" => s.dock_size = v.parse::<i32>().map(|n| n.clamp(32, 72) as u8).unwrap_or(s.dock_size),
                "dock_gap" => s.dock_gap = v.parse::<i32>().map(|n| n.clamp(0, 24) as u8).unwrap_or(s.dock_gap),
                "dock_zoom" => s.dock_zoom = v.parse::<i32>().map(|n| n.clamp(100, 250) as u8).unwrap_or(s.dock_zoom),
                "dock_margin" => s.dock_margin = v.parse::<i32>().map(|n| n.clamp(0, 60) as u8).unwrap_or(s.dock_margin),
                "dock_enabled" => {
                    if let Some(b) = parse_bool(v) {
                        s.dock_enabled = b;
                    }
                }
                "menubar" => {
                    if let Some(b) = parse_bool(v) {
                        s.menubar = b;
                    }
                }
                "hot_tl" => s.hot[0] = HotAction::parse(v).unwrap_or(s.hot[0]),
                "hot_tr" => s.hot[1] = HotAction::parse(v).unwrap_or(s.hot[1]),
                "hot_bl" => s.hot[2] = HotAction::parse(v).unwrap_or(s.hot[2]),
                "hot_br" => s.hot[3] = HotAction::parse(v).unwrap_or(s.hot[3]),
                "switcher" => {
                    if let Some(b) = parse_bool(v) {
                        s.switcher = b;
                    }
                }
                "stage" => {
                    if let Some(b) = parse_bool(v) {
                        s.stage = b;
                    }
                }
                "stage_right" => {
                    if let Some(b) = parse_bool(v) {
                        s.stage_right = b;
                    }
                }
                "stage_desktop_click" => {
                    if let Some(b) = parse_bool(v) {
                        s.stage_desktop_click = b;
                    }
                }
                "icon_style" => s.icon_style = IconStyle::parse(v).unwrap_or(s.icon_style),
                "downloads_stack" => {
                    if let Some(b) = parse_bool(v) {
                        s.downloads_stack = b;
                    }
                }
                "icon_pack" => {
                    if let Some(b) = parse_bool(v) {
                        s.icon_pack = b;
                    }
                }
                "recent_apps" => {
                    if let Some(b) = parse_bool(v) {
                        s.recent_apps = b;
                    }
                }
                "mac_shortcuts" => {
                    if let Some(b) = parse_bool(v) {
                        s.mac_shortcuts = b;
                    }
                }
                "accent" => s.accent = v.parse::<i32>().map(|n| if n == ACCENT_MULTI as i32 { ACCENT_MULTI } else { n.clamp(0, 7) as u8 }).unwrap_or(s.accent),
                "min_effect" => s.min_effect = v.parse::<i32>().map(|n| n.clamp(0, 1) as u8).unwrap_or(s.min_effect),
                "notch_idle" => s.notch_idle = v.parse::<i32>().map(|n| n.clamp(0, 2) as u8).unwrap_or(s.notch_idle),
                "greet_name" => s.greet_name = ShortText::new(v),
                "greet_text" => s.greet_text = ShortText::new(v),
                "lyrics_compact" => {
                    if let Some(b) = parse_bool(v) {
                        s.lyrics_compact = b;
                    }
                }
                "lyrics_online" => {
                    if let Some(b) = parse_bool(v) {
                        s.lyrics_online = b;
                    }
                }
                "notch_downloads" => {
                    if let Some(b) = parse_bool(v) {
                        s.notch_downloads = b;
                    }
                }
                "notch_send" => {
                    if let Some(b) = parse_bool(v) {
                        s.notch_send = b;
                    }
                }
                "icon_variant" => s.icon_variant = v.parse::<i32>().map(|n| n.clamp(0, 2) as u8).unwrap_or(s.icon_variant),
                "icon_tint" => s.icon_tint = v.parse::<i32>().map(|n| n.clamp(0, 4) as u8).unwrap_or(s.icon_tint),
                "clipboard_history" => {
                    if let Some(b) = parse_bool(v) {
                        s.clipboard_history = b;
                    }
                }
                "over_fullscreen" => {
                    if let Some(b) = parse_bool(v) {
                        s.above_fullscreen = b;
                    }
                }
                "dock_plates" => {
                    if let Some(b) = parse_bool(v) {
                        s.dock_plates = b;
                    }
                }
                "hide_desktop_icons" => {
                    if let Some(b) = parse_bool(v) {
                        s.hide_desktop_icons = b;
                    }
                }
                "stage_media" => {
                    if let Some(b) = parse_bool(v) {
                        s.stage_media = b;
                    }
                }
                "stage_titles" => {
                    if let Some(b) = parse_bool(v) {
                        s.stage_titles = b;
                    }
                }
                "stage_size" => s.stage_size = v.parse::<i32>().map(|n| n.clamp(70, 260) as u8).unwrap_or(s.stage_size),
                "stage_gap" => s.stage_gap = v.parse::<i32>().map(|n| n.clamp(0, 60) as u8).unwrap_or(s.stage_gap),
                "stage_count" => s.stage_count = v.parse::<i32>().map(|n| n.clamp(2, 10) as u8).unwrap_or(s.stage_count),
                "stage_speed" => s.stage_speed = v.parse::<i32>().map(|n| n.clamp(50, 200) as u8).unwrap_or(s.stage_speed),
                "stage_icons" => s.stage_icons = v.parse::<i32>().map(|n| n.clamp(0, 2) as u8).unwrap_or(s.stage_icons),
                "menubar_style" => {
                    if matches!(v.to_ascii_lowercase().as_str(), "glass" | "kaca") {
                        legacy_glass = true;
                    } else {
                        s.menubar_style = BarStyle::parse(v).unwrap_or(s.menubar_style);
                    }
                }
                "menubar_material" => {
                    if let Some(b) = parse_bool(v) {
                        s.menubar_material = b;
                    }
                }
                "menubar_glass" => {
                    if let Some(b) = parse_bool(v) {
                        s.menubar_glass = b;
                    }
                }
                "clock_24h" => {
                    if let Some(b) = parse_bool(v) {
                        s.clock_24h = b;
                    }
                }
                "win_shadow" => {
                    if let Some(b) = parse_bool(v) {
                        s.win_shadow = b;
                    }
                }
                "traffic_lights" => {
                    if let Some(b) = parse_bool(v) {
                        s.traffic_lights = b;
                    }
                }
                "game_mode" => {
                    if let Some(b) = parse_bool(v) {
                        s.game_mode = b;
                    }
                }
                "desktop_menu" => {
                    if let Some(b) = parse_bool(v) {
                        s.desktop_menu = b;
                    }
                }
                "quick_look" => {
                    if let Some(b) = parse_bool(v) {
                        s.quick_look = b;
                    }
                }
                "mac_pointer" => {
                    if let Some(b) = parse_bool(v) {
                        s.mac_pointer = b;
                    }
                }
                "ui_sounds" => {
                    if let Some(b) = parse_bool(v) {
                        s.ui_sounds = b;
                    }
                }
                "volume_sound" => {
                    if let Some(b) = parse_bool(v) {
                        s.volume_sound = b;
                    }
                }
                "start_sound" => {
                    if let Some(b) = parse_bool(v) {
                        s.start_sound = b;
                    }
                }
                "notch_hover_open" => {
                    if let Some(b) = parse_bool(v) {
                        s.notch_hover_open = b;
                    }
                }
                "notch_enabled" => {
                    if let Some(b) = parse_bool(v) {
                        s.notch_enabled = b;
                    }
                }
                "anim" => {
                    if let Some(b) = parse_bool(v) {
                        s.anim = b;
                    }
                }
                "ui_scale" => s.ui_scale = v.trim_end_matches('%').parse::<i32>().map(|n| n.clamp(75, 200) as u8).unwrap_or(s.ui_scale),
                "notch_island" => {
                    if let Some(b) = parse_bool(v) {
                        s.notch_island = b;
                    }
                }
                "widget_style" => s.widget_style = v.parse::<u8>().map(|n| n.min(1)).unwrap_or(s.widget_style),
                "battery_pct" => s.battery_pct = v.parse::<u8>().map(|n| n.min(2)).unwrap_or(s.battery_pct),
                "rail" => s.rail = Behavior::parse(v).unwrap_or(s.rail),
                "dock_reveal" => s.dock_reveal = Reveal::parse(v).unwrap_or(s.dock_reveal),
                "rail_reveal" => s.rail_reveal = Reveal::parse(v).unwrap_or(s.rail_reveal),
                "notch_reveal" => s.notch_reveal = Reveal::parse(v).unwrap_or(s.notch_reveal),
                "notch_scale" => s.notch_scale = v.trim_end_matches('%').parse::<u16>().map(|n| n.clamp(80, 130) as u8).unwrap_or(s.notch_scale),
                "island_gap" => s.island_gap = v.parse::<u16>().map(|n| n.min(40) as u8).unwrap_or(s.island_gap),
                "update_check" => s.update_check = parse_bool(v).unwrap_or(s.update_check),
                "notch_glow" => s.notch_glow = parse_bool(v).unwrap_or(s.notch_glow),
                "pill_devices" => s.pill_devices = parse_bool(v).unwrap_or(s.pill_devices),
                "pill_notices" => s.pill_notices = parse_bool(v).unwrap_or(s.pill_notices),
                "pill_reminders" => s.pill_reminders = parse_bool(v).unwrap_or(s.pill_reminders),
                "todo_hotkey" => s.todo_hotkey = parse_bool(v).unwrap_or(s.todo_hotkey),
                "deck_screen" => s.deck_screen = Screen::parse(v).unwrap_or(s.deck_screen),
                "rail_screen" => s.rail_screen = Screen::parse(v).unwrap_or(s.rail_screen),
                "notch_screen" => s.notch_screen = Screen::parse(v).unwrap_or(s.notch_screen),
                "widget_screen" => s.widget_screen = Screen::parse(v).unwrap_or(s.widget_screen),
                "preset" => s.preset = Preset::parse(v).unwrap_or(s.preset),
                "visualizer" => s.visualizer = VisStyle::parse(v).unwrap_or(s.visualizer),
                "font" => s.font = FontChoice::parse(v).unwrap_or(s.font),
                "reduce_motion" => s.reduce_motion = parse_bool(v).unwrap_or(s.reduce_motion),
                "focus_cat" => s.focus_cat = v.parse::<u8>().ok().filter(|c| (*c as usize) < crate::focus::CATS).unwrap_or(s.focus_cat),
                "focus_mins" => s.focus_mins = crate::focus::parse_list(v, s.focus_mins, false),
                "break_mins" => s.break_mins = crate::focus::parse_list(v, s.break_mins, true),
                "focus_name" => s.focus_name = ShortText::new(v),
                "meeting_companion" => s.meeting_companion = parse_bool(v).unwrap_or(s.meeting_companion),
                "capsule" => s.capsule = Capsule::parse(v),
                "capsule_layout" => s.capsule_layout = Layout::parse(v).unwrap_or(s.capsule_layout),
                "capsule_decor" => s.capsule_decor = Decor::parse(v).unwrap_or(s.capsule_decor),
                "accent_rgb" => s.accent_rgb = parse_hex(v),
                "access_told" => s.access_told = parse_bool(v).unwrap_or(s.access_told),
                "spot_list" => s.spot_list = parse_bool(v).unwrap_or(s.spot_list),
                "finder" => s.finder = parse_bool(v).unwrap_or(s.finder),
                "finder_look" => s.finder_look = Habits::parse(v),
                "visor_notices" => s.visor_notices = v.parse::<i32>().map(|n| n.clamp(0, 2) as u8).unwrap_or(s.visor_notices),
                "tahoe" => tahoe = parse_bool(v).unwrap_or(false),
                "autostart" => {
                    if let Some(b) = parse_bool(v) {
                        s.autostart = b;
                    }
                }
                _ => {}
            }
        }
        if legacy_glass {
            s.menubar_glass = false;
        }
        if !tahoe {
            s.menubar_material = false;
        }
        s
    }

    pub fn serialize(&self) -> String {
        format!(
            "# ABRA settings\ntakeover={}\ndock={}\nnotch={}\nblur={}\nstyle={}\ntransparency={}\ntheme={}\nlang={}\ndock_material={}\ndock_round={}\nnotch_material={}\nnotch_round={}\nautostart={}\ndock_size={}\ndock_gap={}\ndock_zoom={}\ndock_margin={}\nanim={}\ndock_enabled={}\nnotch_enabled={}\nnotch_hover_open={}\nwin_shadow={}\nmenubar={}\nclock_24h={}\nmenubar_glass={}\nhot_tl={}\nhot_tr={}\nhot_bl={}\nhot_br={}\nstage={}\nswitcher={}\nstage_right={}\nstage_size={}\nstage_gap={}\nstage_count={}\nstage_speed={}\nstage_desktop_click={}\nstage_media={}\nstage_icons={}\nstage_titles={}\nhide_desktop_icons={}\nmenubar_style={}\ndock_plates={}\nover_fullscreen={}\nclipboard_history={}\nicon_style={}\nicon_tint={}\naccent={}\nmac_shortcuts={}\ndownloads_stack={}\nrecent_apps={}\nicon_pack={}\nmenubar_material={}\nicon_variant={}\nmin_effect={}\nnotch_idle={}\ngreet_name={}\ngreet_text={}\nlyrics_compact={}\nlyrics_online={}\nnotch_downloads={}\nnotch_send={}\nui_scale={}\nnotch_island={}\nwidget_style={}\nbattery_pct={}\nrail={}\nnotch_scale={}\nisland_gap={}\nupdate_check={}\nnotch_glow={}\npill_devices={}\npill_notices={}\npill_reminders={}\ntodo_hotkey={}\ndeck_screen={}\nrail_screen={}\nnotch_screen={}\nwidget_screen={}\npreset={}\nvisualizer={}\nfont={}\nreduce_motion={}\nfocus_cat={}\nfocus_mins={}\nbreak_mins={}\nfocus_name={}\nmeeting_companion={}\ncapsule={}\ncapsule_layout={}\ncapsule_decor={}\naccent_rgb={}\ndock_reveal={}\nrail_reveal={}\nnotch_reveal={}\ntraffic_lights={}\ngame_mode={}\ndesktop_menu={}\nquick_look={}\nmac_pointer={}\nui_sounds={}\nvolume_sound={}\nstart_sound={}\naccess_told={}\nspot_list={}\nfinder={}\nfinder_look={}\nvisor_notices={}\ntahoe=true\n",
            self.takeover,
            self.dock.key(),
            self.notch.key(),
            self.blur,
            self.style.key(),
            self.transparency,
            self.theme.key(),
            self.lang.key(),
            self.dock_material.key(),
            self.dock_round,
            self.notch_material.key(),
            self.notch_round,
            self.autostart,
            self.dock_size,
            self.dock_gap,
            self.dock_zoom,
            self.dock_margin,
            self.anim,
            self.dock_enabled,
            self.notch_enabled,
            self.notch_hover_open,
            self.win_shadow,
            self.menubar,
            self.clock_24h,
            self.menubar_glass,
            self.hot[0].key(),
            self.hot[1].key(),
            self.hot[2].key(),
            self.hot[3].key(),
            self.stage,
            self.switcher,
            self.stage_right,
            self.stage_size,
            self.stage_gap,
            self.stage_count,
            self.stage_speed,
            self.stage_desktop_click,
            self.stage_media,
            self.stage_icons,
            self.stage_titles,
            self.hide_desktop_icons,
            self.menubar_style.key(),
            self.dock_plates,
            self.above_fullscreen,
            self.clipboard_history,
            self.icon_style.key(),
            self.icon_tint,
            self.accent,
            self.mac_shortcuts,
            self.downloads_stack,
            self.recent_apps,
            self.icon_pack,
            self.menubar_material,
            self.icon_variant,
            self.min_effect,
            self.notch_idle,
            self.greet_name.as_str(),
            self.greet_text.as_str(),
            self.lyrics_compact,
            self.lyrics_online,
            self.notch_downloads,
            self.notch_send,
            self.ui_scale,
            self.notch_island,
            self.widget_style,
            self.battery_pct,
            self.rail.key(),
            self.notch_scale,
            self.island_gap,
            self.update_check,
            self.notch_glow,
            self.pill_devices,
            self.pill_notices,
            self.pill_reminders,
            self.todo_hotkey,
            self.deck_screen.key(),
            self.rail_screen.key(),
            self.notch_screen.key(),
            self.widget_screen.key(),
            self.preset.key(),
            self.visualizer.key(),
            self.font.key(),
            self.reduce_motion,
            self.focus_cat,
            crate::focus::list_text(self.focus_mins),
            crate::focus::list_text(self.break_mins),
            self.focus_name.as_str(),
            self.meeting_companion,
            self.capsule.text(),
            self.capsule_layout.key(),
            self.capsule_decor.key(),
            self.accent_rgb.map(hex).unwrap_or_default(),
            self.dock_reveal.key(),
            self.rail_reveal.key(),
            self.notch_reveal.key(),
            self.traffic_lights,
            self.game_mode,
            self.desktop_menu,
            self.quick_look,
            self.mac_pointer,
            self.ui_sounds,
            self.volume_sound,
            self.start_sound,
            self.access_told,
            self.spot_list,
            self.finder,
            self.finder_look.text(),
            self.visor_notices
        )
    }
}

pub fn parse_hex(v: &str) -> Option<[u8; 3]> {
    let h = v.trim().strip_prefix('#')?;
    if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let b = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some([b(0)?, b(2)?, b(4)?])
}

pub fn hex(c: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

fn parse_bool(v: &str) -> Option<bool> {
    match v.to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub dark: bool,
    pub blur_sigma: f32,
    pub saturation: f32,
    pub tint: [u8; 4],
    pub rim: [u8; 4],
    pub solid: [u8; 4],
    pub fg: [u8; 3],
    pub fused: bool,
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn hairline(dark: bool) -> [u8; 4] {
    if dark {
        [46, 255, 255, 255]
    } else {
        [30, 0, 0, 0]
    }
}

pub fn glass_rim(dark: bool) -> [u8; 4] {
    [if dark { 78 } else { 150 }, 255, 255, 255]
}

pub fn look(s: &Settings, system_dark: bool, material: Material) -> Look {
    let dark = match (material, s.theme) {
        (Material::Black, _) => true,
        (_, Theme::Auto) => system_dark,
        (_, Theme::Dark) => true,
        (_, Theme::Light) => false,
    };
    let b = s.blur.min(100) as f32 / 100.0;
    let t = s.transparency.min(100) as f32 / 100.0;
    let (sigma_k, sat_k) = match s.style {
        BlurStyle::Frosted => (1.0, 1.0),
        BlurStyle::Clear => (0.5, 0.85),
        BlurStyle::Vivid => (0.9, 1.15),
    };
    let fg = if dark { [255u8, 255, 255] } else { [24, 24, 28] };
    let rim = hairline(dark);
    let (blur_sigma, saturation, a, tone, solid) = match material {
        Material::Glass => (
            lerp(4.0, 14.0, b) * sigma_k,
            1.6 * sat_k,
            if dark { lerp(190.0, 90.0, t) } else { lerp(110.0, 30.0, t) },
            if dark { (28u8, 28u8, 32u8) } else { (250, 250, 252) },
            if dark { [245u8, 34, 34, 38] } else { [245, 238, 238, 242] },
        ),
        Material::Blur => (
            lerp(12.0, 34.0, b) * sigma_k,
            1.8 * sat_k,
            if dark { lerp(170.0, 80.0, t) } else { lerp(190.0, 100.0, t) },
            if dark { (30, 30, 34) } else { (246, 246, 248) },
            if dark { [245, 32, 32, 36] } else { [245, 236, 236, 240] },
        ),
        Material::Black => (lerp(1.0, 40.0, b) * sigma_k * 0.8, 1.0, lerp(255.0, 225.0, t), (10, 10, 12), [255, 10, 10, 12]),
    };
    let rim = match material {
        Material::Black => [0, 255, 255, 255],
        Material::Glass => glass_rim(dark),
        Material::Blur => rim,
    };
    let mut l = Look { dark, blur_sigma, saturation, tint: [a.round() as u8, tone.0, tone.1, tone.2], rim, solid, fg, fused: false };
    crate::theme::tune(&mut l, s.preset);
    l
}

pub fn control_look(s: &Settings, system_dark: bool) -> Look {
    let themed = look(s, system_dark, s.dock_material);
    if s.dock_material == Material::Black {
        return readable(themed);
    }
    let (sigma_k, sat_k) = match s.style {
        BlurStyle::Clear => (1.0, 1.0),
        BlurStyle::Frosted => (2.0, 0.9),
        BlurStyle::Vivid => (1.4, 1.1),
    };
    let (alpha, tone) = if themed.dark { (150.0, (44, 43, 46)) } else { (128.0, (92, 88, 87)) };
    let veil = (alpha + (50.0 - s.transparency.min(100) as f32) * 1.2).clamp(96.0, 230.0);
    let mut l = Look {
        dark: true,
        blur_sigma: lerp(3.0, 8.0, s.blur.min(100) as f32 / 100.0) * sigma_k,
        saturation: 2.66 * sat_k,
        tint: [veil.round() as u8, tone.0, tone.1, tone.2],
        rim: [120, 255, 255, 255],
        solid: [245, 52, 52, 56],
        fg: [255, 255, 255],
        fused: true,
    };
    crate::theme::tune(&mut l, s.preset);
    l
}

pub fn spot_look(s: &Settings, system_dark: bool) -> Look {
    let themed = look(s, system_dark, s.dock_material);
    if s.dock_material == Material::Black {
        return readable(themed);
    }
    let (sigma_k, sat_k) = match s.style {
        BlurStyle::Clear => (1.0, 1.0),
        BlurStyle::Frosted => (1.6, 0.9),
        BlurStyle::Vivid => (1.2, 1.1),
    };
    let (alpha, tone, saturation) = if themed.dark { (168.0, [26, 26, 28], 2.35) } else { (189.0, [255, 255, 255], 2.4) };
    let veil = (alpha + (50.0 - s.transparency.min(100) as f32) * 0.5).clamp(140.0, 235.0);
    let mut l = Look {
        blur_sigma: lerp(10.0, 15.0, s.blur.min(100) as f32 / 100.0) * sigma_k,
        saturation: saturation * sat_k,
        tint: [veil.round() as u8, tone[0], tone[1], tone[2]],
        fused: true,
        ..themed
    };
    crate::theme::tune(&mut l, s.preset);
    l
}

pub fn row_look(s: &Settings, system_dark: bool) -> Look {
    let themed = look(s, system_dark, s.dock_material);
    if s.dock_material == Material::Black {
        return readable(themed);
    }
    let (sigma_k, sat_k) = match s.style {
        BlurStyle::Clear => (1.0, 1.0),
        BlurStyle::Frosted => (2.0, 0.95),
        BlurStyle::Vivid => (1.4, 1.1),
    };
    let (alpha, tone) = if themed.dark { (120.0, 46) } else { (88.0, 172) };
    let veil = (alpha + (50.0 - s.transparency.min(100) as f32) * 1.2).clamp(60.0, 230.0);
    let mut l = Look {
        blur_sigma: lerp(3.0, 8.0, s.blur.min(100) as f32 / 100.0) * sigma_k,
        saturation: 1.35 * sat_k,
        tint: [veil.round() as u8, tone, tone, tone],
        rim: [if themed.dark { 90 } else { 170 }, 255, 255, 255],
        fused: true,
        ..themed
    };
    crate::theme::tune(&mut l, s.preset);
    l
}

pub fn spaces_look(s: &Settings, system_dark: bool) -> Look {
    let themed = look(s, system_dark, Material::Blur);
    let tint = if themed.dark { [70, 0, 0, 0] } else { [36, 255, 255, 255] };
    Look { blur_sigma: 30.0, saturation: 1.2, tint, rim: [0, 255, 255, 255], fused: true, ..themed }
}

pub fn sheet_look(s: &Settings, system_dark: bool) -> Look {
    let themed = look(s, system_dark, Material::Blur);
    let tint = if themed.dark { [214, 30, 30, 32] } else { [217, 255, 255, 255] };
    Look { blur_sigma: 40.0, saturation: 1.9, tint, rim: [if themed.dark { 60 } else { 0 }, 255, 255, 255], fused: true, ..themed }
}

pub fn notice_look(s: &Settings, system_dark: bool) -> Look {
    let themed = look(s, system_dark, Material::Blur);
    let tint = if themed.dark { [150, 30, 30, 32] } else { [168, 255, 255, 255] };
    let fg = if themed.dark { [255; 3] } else { [0; 3] };
    Look { blur_sigma: 24.0, saturation: 1.6, tint, rim: [if themed.dark { 70 } else { 90 }, 255, 255, 255], fused: true, fg, ..themed }
}

pub fn readable(mut l: Look) -> Look {
    l.tint[0] = l.tint[0].max(if l.dark { 130 } else { 186 });
    l.blur_sigma = l.blur_sigma.max(16.0);
    l
}

pub fn bar_look(s: &Settings, system_dark: bool) -> Look {
    let mut t = s.clone();
    match s.menubar_style {
        BarStyle::Light => t.theme = Theme::Light,
        BarStyle::Dark => t.theme = Theme::Dark,
    }
    let mut l = look(&t, system_dark, Material::Blur);
    l.tint[0] = l.tint[0].max(200);
    l.rim[0] = 0;
    l
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panels_with_text_stay_readable_over_any_window() {
        let clear = Settings { transparency: 100, blur: 0, ..Settings::default() };
        let light = readable(look(&Settings { theme: Theme::Light, ..clear.clone() }, false, Material::Glass));
        let dark = readable(look(&Settings { theme: Theme::Dark, ..clear }, false, Material::Glass));
        assert!(light.tint[0] >= 180 && dark.tint[0] >= 130, "{:?} {:?}", light.tint, dark.tint);
        assert!(light.blur_sigma >= 16.0 && dark.blur_sigma >= 16.0);
    }

    #[test]
    fn menu_bar_starts_clear_like_tahoe() {
        let s = Settings::default();
        assert!(!s.menubar_material && !s.menubar_glass);
    }

    #[test]
    fn the_access_page_is_shown_once_even_to_people_who_update() {
        assert!(!Settings::parse("dock_size=60\ntahoe=true\n").access_told);
        let seen = Settings { access_told: true, ..Settings::default() };
        assert!(Settings::parse(&seen.serialize()).access_told);
        assert!(!Settings::parse(&Settings::default().serialize()).access_told);
    }

    #[test]
    fn notice_cards_match_the_tahoe_picture() {
        let l = notice_look(&Settings { theme: Theme::Light, ..Settings::default() }, false);
        let over = |back: [f32; 3]| {
            let luma = 0.2126 * back[0] + 0.7152 * back[1] + 0.0722 * back[2];
            let a = l.tint[0] as f32 / 255.0;
            [0, 1, 2].map(|i| (luma + (back[i] - luma) * l.saturation).clamp(0.0, 255.0) * (1.0 - a) + l.tint[i + 1] as f32 * a)
        };
        for (got, want) in over([41.0, 115.0, 165.0]).iter().zip([175.0, 212.0, 238.0]) {
            assert!((got - want).abs() < 8.0, "{got} {want}");
        }
        assert!(!l.dark && l.fg == [0, 0, 0]);
        let d = notice_look(&Settings { theme: Theme::Dark, ..Settings::default() }, false);
        assert!(d.dark && d.fg == [255, 255, 255]);
    }

    #[test]
    fn small_windows_take_the_wallpaper_colour_like_about_this_mac() {
        let l = sheet_look(&Settings { theme: Theme::Light, ..Settings::default() }, false);
        let m = crate::theme::fused_matrix(l.tint, l.saturation);
        let seen = [0usize, 1, 2].map(|to| ([80.0, 140.0, 190.0].iter().enumerate().map(|(from, c)| c * m[from * 4 + to]).sum::<f32>() + m[16 + to] * 255.0).min(255.0));
        for (got, want) in seen.into_iter().zip([222.0, 249.0, 255.0]) {
            assert!((got - want).abs() < 12.0, "{seen:?}");
        }
        let d = sheet_look(&Settings { theme: Theme::Dark, ..Settings::default() }, false);
        assert!(d.dark && d.tint[0] >= 200 && d.tint[1] < 60 && l.blur_sigma >= 30.0);
    }

    #[test]
    fn switcher_glass_matches_the_measured_tahoe_panel() {
        let of = |theme| row_look(&Settings { theme, transparency: 50, blur: 50, ..Settings::default() }, false);
        let (light, dark) = (of(Theme::Light), of(Theme::Dark));
        let through = |l: &Look, c: [f32; 3]| {
            let m = crate::theme::fused_matrix(l.tint, l.saturation);
            [0usize, 1, 2].map(|to| (0..3).map(|from| c[from] * m[from * 4 + to]).sum::<f32>() + m[16 + to] * 255.0)
        };
        for (behind, seen) in [([253.0, 253.0, 253.0], [225.0, 225.0, 225.0]), ([43.0, 49.0, 61.0], [85.0, 91.0, 102.0]), ([95.0, 189.0, 232.0], [112.0, 196.0, 233.0])] {
            for (got, want) in through(&light, behind).into_iter().zip(seen) {
                assert!((got - want).abs() < 11.0, "{behind:?}: {got} {want}");
            }
        }
        assert!(!light.dark && light.fg[0] < 60 && dark.dark && dark.fg == [255, 255, 255]);
        assert!(light.fused && (4.0..7.0).contains(&light.blur_sigma));
        let black = row_look(&Settings { dock_material: Material::Black, ..Settings::default() }, false);
        assert!(black.dark && black.tint[0] > 200);
    }

    #[test]
    fn the_spaces_bar_lightens_the_wallpaper_like_tahoe() {
        let light = spaces_look(&Settings { theme: Theme::Light, ..Settings::default() }, false);
        let m = crate::theme::fused_matrix(light.tint, light.saturation);
        let seen = [0usize, 1, 2].map(|to| (0..3).map(|from| [52.0, 128.0, 176.0][from] * m[from * 4 + to]).sum::<f32>() + m[16 + to] * 255.0);
        for (got, want) in seen.into_iter().zip([76.0, 148.0, 197.0]) {
            assert!((got - want).abs() < 9.0, "{seen:?}");
        }
        assert!(light.fg[0] < 60 && light.rim[0] == 0);
        let dark = spaces_look(&Settings { theme: Theme::Dark, ..Settings::default() }, false);
        assert_eq!(dark.fg, [255, 255, 255]);
    }

    #[test]
    fn spotlight_glass_matches_the_measured_tahoe_panel() {
        let of = |theme, transparency| spot_look(&Settings { theme, transparency, ..Settings::default() }, false);
        let (light, dark) = (of(Theme::Light, 50), of(Theme::Dark, 50));
        assert_eq!(light.tint, [189, 255, 255, 255]);
        assert_eq!(dark.tint, [168, 26, 26, 28]);
        assert!(light.fused && dark.fused && dark.dark && !light.dark);
        assert!((2.1..=2.75).contains(&light.saturation));
        assert!((12.0..=18.0).contains(&light.blur_sigma));
        assert!(of(Theme::Light, 100).tint[0] >= 160);
        assert!(of(Theme::Dark, 0).tint[0] > dark.tint[0]);
        let black = spot_look(&Settings { dock_material: Material::Black, ..Settings::default() }, false);
        assert!(!black.fused);
    }

    #[test]
    fn the_app_list_view_is_remembered_and_starts_as_a_grid() {
        assert!(!Settings::parse("dock_size=60\n").spot_list);
        let on = Settings { spot_list: true, ..Settings::default() };
        assert!(Settings::parse(&on.serialize()).spot_list);
        assert!(!Settings::parse(&Settings::default().serialize()).spot_list);
    }

    #[test]
    fn older_settings_move_to_the_clear_bar_once() {
        let old = Settings::parse("menubar_material=true\ndock_size=60\n");
        assert!(!old.menubar_material);
        assert_eq!(old.dock_size, 60);
        let mut chosen = old;
        chosen.menubar_material = true;
        assert!(Settings::parse(&chosen.serialize()).menubar_material);
        let solid = Settings::parse("menubar_material=false\nmenubar_glass=true\nmenubar_style=dark\n");
        assert!(solid.menubar_glass, "pilihan bar warna solid tidak diubah");
    }

    fn through(l: &Look, p: [f32; 3]) -> [f32; 3] {
        let m = crate::theme::fused_matrix(l.tint, l.saturation);
        [0, 1, 2].map(|c| ((m[c] * p[0] + m[4 + c] * p[1] + m[8 + c] * p[2]) + m[16 + c] * 255.0).clamp(0.0, 255.0).round())
    }

    #[test]
    fn control_glass_turns_the_wallpaper_into_the_measured_tahoe_tile() {
        let l = control_look(&Settings { theme: Theme::Light, ..Settings::default() }, false);
        let got = through(&l, [52.0, 129.0, 181.0]);
        for (g, want) in got.iter().zip([0.0, 120.0, 191.0]) {
            assert!((g - want).abs() <= 20.0, "{got:?}");
        }
        assert!(got[2] - got[0] > 130.0, "warna wallpaper harus tetap jenuh: {got:?}");
        assert_eq!(l.fg, [255, 255, 255]);
    }

    #[test]
    fn control_glass_follows_dark_theme_and_the_transparency_slider() {
        let of = |theme, transparency| control_look(&Settings { theme, transparency, ..Settings::default() }, false);
        assert!(of(Theme::Dark, 50).tint[1] < of(Theme::Light, 50).tint[1]);
        assert!(of(Theme::Light, 0).tint[0] > of(Theme::Light, 50).tint[0]);
        assert!(of(Theme::Light, 100).tint[0] < of(Theme::Light, 50).tint[0]);
        assert_eq!(of(Theme::Light, 50).tint[0], 128);
    }

    #[test]
    fn bar_styles_force_theme_and_are_denser_than_glass() {
        let mut s = Settings::default();
        s.menubar_style = BarStyle::Light;
        let light = bar_look(&s, true);
        s.menubar_style = BarStyle::Dark;
        let dark = bar_look(&s, false);
        assert!(!light.dark && dark.dark);
        assert!(light.tint[0] >= 200 && dark.tint[0] >= 200);
        assert_eq!(light.rim[0], 0);
        assert_eq!(BarStyle::parse("terang"), Some(BarStyle::Light));
        let again = Settings::parse(&s.serialize());
        assert_eq!(again.menubar_style, BarStyle::Dark);
    }

    #[test]
    fn legacy_glass_bar_becomes_transparent_and_light_glass_is_brighter() {
        let s = Settings::parse("menubar_glass=true
menubar_style=glass
");
        assert!(!s.menubar_glass, "latar kaca lama menjadi transparan");
        let mut st = Settings::default();
        st.theme = Theme::Light;
        let light = look(&st, false, Material::Glass);
        st.theme = Theme::Dark;
        let dark = look(&st, false, Material::Glass);
        assert!(light.tint[0] >= 50 && light.tint[0] <= 90 && light.tint[1] >= 240, "kaca terang cukup terang: {:?}", light.tint);
        assert!(dark.tint[0] >= 60);
    }

    #[test]
    fn the_finder_is_on_until_it_is_turned_off() {
        let old = Settings::parse("dock_size=60\n");
        assert!(old.finder && old.finder_look == Habits::default());
        let own = Settings { finder: false, finder_look: Habits { path: true, side_w: 240, ..Habits::default() }, ..Settings::default() };
        assert_eq!(Settings::parse(&own.serialize()), own);
    }

    #[test]
    fn roundtrip() {
        let s = Settings { takeover: false, dock: Behavior::Smart, notch: Behavior::Overlay, blur: 12, style: BlurStyle::Clear, transparency: 90, theme: Theme::Light, lang: Lang::En, dock_material: Material::Black, dock_round: 80, notch_material: Material::Glass, notch_round: 10, autostart: true, dock_size: 60, dock_gap: 10, dock_zoom: 200, dock_margin: 30, anim: false, dock_enabled: false, notch_enabled: false, notch_hover_open: false, win_shadow: false, menubar: true, clock_24h: false, menubar_glass: true, hot: [HotAction::Mission, HotAction::Launchpad, HotAction::Lock, HotAction::Stage], stage: true, switcher: false, ..Default::default() };
        assert_eq!(Settings::parse(&s.serialize()), s);
    }

    #[test]
    fn defaults_show_rail_visor_and_dock() {
        let d = Settings::default();
        assert!(d.takeover && d.menubar && d.notch_enabled && d.dock_enabled && d.notch.reserves());
        assert_eq!((d.dock, d.menubar_style, d.autostart), (Behavior::Smart, BarStyle::Dark, false));
    }

    #[test]
    fn dock_metrics_clamped() {
        let s = Settings::parse("dock_size=500
dock_zoom=5
dock_margin=900");
        assert_eq!((s.dock_size, s.dock_zoom, s.dock_margin), (72, 100, 60));
    }

    #[test]
    fn junk_is_ignored_and_clamped() {
        let s = Settings::parse("\u{feff}blur=999\ntransparency=-5\ndock=banana\nwat\ntheme=gelap\n#x=1");
        assert_eq!(s.blur, 100);
        assert_eq!(s.transparency, 0);
        assert_eq!(s.dock, Behavior::Smart);
        assert_eq!(s.theme, Theme::Dark);
    }

    #[test]
    fn behavior_maps_to_policy() {
        assert_eq!(Behavior::Fixed.mode(), Mode::Always);
        assert!(Behavior::Fixed.reserves());
        assert!(!Behavior::Overlay.reserves());
        assert_eq!(Behavior::Overlay.mode(), Mode::Always);
        assert_eq!(Behavior::Smart.mode(), Mode::AutoHide);
        assert!(!Behavior::Smart.reserves());
        for old in ["autohide", "peek", "smart"] {
            assert_eq!(Behavior::parse(old), Some(Behavior::Smart));
        }
    }

    #[test]
    fn materials_differ() {
        let s = Settings::default();
        let g = look(&s, false, Material::Glass);
        let k = look(&s, false, Material::Black);
        assert!(!g.dark && k.dark, "hitam selalu gelap");
        assert!(g.tint[0] < k.tint[0], "alfa: glass < black");
        assert_eq!(Material::parse("clear"), Some(Material::Glass));
    }

    #[test]
    fn round_factor_scales() {
        assert!((round_factor(50) - 1.0).abs() < 1e-6);
        assert!(round_factor(0) < 0.5 && round_factor(100) > 1.5);
    }

    #[test]
    fn blur_material_is_foggier_than_glass_and_follows_theme() {
        let s = Settings::default();
        let glass = look(&s, true, Material::Glass);
        let blur = look(&s, true, Material::Blur);
        assert!(blur.blur_sigma > glass.blur_sigma * 1.5, "blur {} vs glass {}", blur.blur_sigma, glass.blur_sigma);
        assert!(blur.saturation > 1.0 && glass.saturation > 1.0, "vibrancy menaikkan saturasi");
        assert_eq!(look(&s, false, Material::Blur).rim, hairline(false));
        assert_eq!(glass.rim, glass_rim(true));
        assert!(blur.dark && !look(&s, false, Material::Blur).dark);
        assert!(blur.tint[0] >= 60 && blur.rim[0] > 0 && blur.rim[0] < 60, "rim Blur sangat tipis");
        assert_eq!(Material::parse("blur"), Some(Material::Blur));
        assert_eq!(Material::Blur.key(), "blur");
        assert_eq!(Material::ALL.len(), 3);
    }

    #[test]
    fn visor_notices_default_to_the_full_preview_and_survive_saving() {
        assert_eq!(Settings::default().visor_notices, 2);
        assert_eq!(Settings::parse("visor_notices=9\n").visor_notices, 2);
        assert_eq!(Settings::parse("visor_notices=-1\n").visor_notices, 0);
        assert_eq!(Settings::parse("visor_notices=apa\n").visor_notices, 2);
        for v in 0..=2 {
            assert_eq!(Settings::parse(&Settings { visor_notices: v, ..Settings::default() }.serialize()).visor_notices, v);
        }
    }

    #[test]
    fn a_config_from_the_old_visor_still_loads() {
        let old = Settings::parse("notch_idle=2\nnotch_glow=true\npill_notices=false\nisland_gap=12\nlang=en\n");
        assert_eq!((old.notch_idle, old.island_gap, old.lang, old.visor_notices), (2, 12, crate::i18n::Lang::En, 2));
    }

    #[test]
    fn notch_greeting_settings_round_trip() {
        let s = Settings::parse("notch_idle=1\ngreet_name=  Kreativa =)  \ngreet_text=Semangat, \u{1F680}!\n");
        assert_eq!(s.notch_idle, 1);
        assert_eq!(s.greet_name.as_str(), "Kreativa =)");
        let again = Settings::parse(&s.serialize());
        assert_eq!((again.notch_idle, again.greet_name, again.greet_text), (1, s.greet_name, s.greet_text));
        assert_eq!(Settings::default().notch_idle, 1, "Visor baru diam tanpa teks");
        assert_eq!(Settings::parse(&Settings::parse("notch_idle=2\n").serialize()).notch_idle, 2, "musik & lirik");
        assert_eq!(Settings::parse("notch_idle=9\n").notch_idle, 2);
        let d = Settings::default();
        assert!(d.lyrics_compact && d.lyrics_online, "lirik online aktif bawaan (keputusan pengguna)");
        let off = Settings::parse(&Settings::parse("lyrics_online=false\nlyrics_compact=0\nnotch_downloads=0\n").serialize());
        assert!(!off.lyrics_online && !off.lyrics_compact && !off.notch_downloads);
        assert!(d.notch_downloads, "unduhan di notch aktif bawaan");
        assert!(d.notch_send, "zona Kirim aktif bawaan");
        assert!(!Settings::parse(&Settings::parse("notch_send=0\n").serialize()).notch_send);
        assert!(Settings::default().greet_name.is_empty());
        assert_eq!(ShortText::new("a\nb").as_str(), "ab");
        let long = "é".repeat(80);
        let t = ShortText::new(&long);
        assert!(t.as_str().len() <= 96 && t.as_str().chars().all(|c| c == 'é'));
    }

    #[test]
    fn multicolor_accent_and_icon_variant_round_trip() {
        let s = Settings::parse("accent=255\nicon_variant=2\n");
        assert_eq!(s.accent, ACCENT_MULTI);
        assert_eq!(s.icon_variant, 2);
        let again = Settings::parse(&s.serialize());
        assert_eq!((again.accent, again.icon_variant), (ACCENT_MULTI, 2));
        assert_eq!(Settings::parse("accent=9\n").accent, 7);
    }

    #[test]
    fn blur_style_option_is_gone_and_always_clear() {
        let s = Settings::parse("style=vivid
menubar_material=true
tahoe=true
");
        assert_eq!(s.style, BlurStyle::Clear);
        assert!(s.menubar_material);
        assert!(Settings::default().style == BlurStyle::Clear);
    }

    #[test]
    fn look_responds_to_controls() {
        let mut s = Settings::default();
        let base = look(&s, true, Material::Glass);
        s.blur = 20;
        assert!(look(&s, true, Material::Glass).blur_sigma < base.blur_sigma);
        s = Settings::default();
        s.transparency = 100;
        assert!(look(&s, true, Material::Glass).tint[0] < base.tint[0]);
        s = Settings::default();
        s.theme = Theme::Light;
        assert!(!look(&s, true, Material::Glass).dark);
        s.theme = Theme::Auto;
        assert!(look(&s, true, Material::Glass).dark && !look(&s, false, Material::Glass).dark);
    }

    #[test]
    fn scale_island_and_widget_style_round_trip() {
        let s = Settings::parse("ui_scale=125%\nnotch_island=1\nwidget_style=1\n");
        assert_eq!((s.ui_scale, s.notch_island, s.widget_style), (125, true, 1));
        let again = Settings::parse(&s.serialize());
        assert_eq!((again.ui_scale, again.notch_island, again.widget_style), (125, true, 1));
        assert_eq!(Settings::parse("ui_scale=999").ui_scale, 200);
        assert_eq!(Settings::default().ui_scale, 100);
        assert_eq!(Settings::parse(&Settings::parse("battery_pct=2").serialize()).battery_pct, 2);
        assert_eq!(Settings::parse("battery_pct=9").battery_pct, 2);
        assert_eq!(Settings::default().battery_pct, 2);
        let r = Settings::parse(&Settings::parse("rail=smart\nnotch_scale=120%\nisland_gap=18\n").serialize());
        assert_eq!((r.rail, r.notch_scale, r.island_gap), (Behavior::Smart, 120, 18));
        assert_eq!((Settings::parse("notch_scale=300").notch_scale, Settings::parse("island_gap=99").island_gap), (130, 40));
        assert_eq!((Settings::default().rail, Settings::default().notch_scale, Settings::default().island_gap), (Behavior::Fixed, 100, 7));
        let d = Settings::default();
        assert_eq!((d.update_check, d.notch_glow, d.pill_devices, d.pill_notices, d.pill_reminders, d.todo_hotkey), (true, true, true, false, true, true));
        let f = Settings::parse(&Settings::parse("update_check=0\nnotch_glow=0\npill_devices=0\npill_notices=1\npill_reminders=0\ntodo_hotkey=0\n").serialize());
        assert_eq!((f.update_check, f.notch_glow, f.pill_devices, f.pill_notices, f.pill_reminders, f.todo_hotkey), (false, false, false, true, false, false));
    }

    #[test]
    fn screen_choices_default_and_round_trip() {
        let d = Settings::default();
        assert_eq!((d.deck_screen, d.rail_screen, d.notch_screen, d.widget_screen), (Screen::Follow, Screen::Primary, Screen::Primary, Screen::Primary));
        let f = Settings::parse(&Settings::parse("deck_screen=2\nrail_screen=1\nnotch_screen=primary\nwidget_screen=3\n").serialize());
        assert_eq!((f.deck_screen, f.rail_screen, f.notch_screen, f.widget_screen), (Screen::Nth(2), Screen::Nth(1), Screen::Primary, Screen::Nth(3)));
        assert_eq!(Settings::parse("deck_screen=9\n").deck_screen, Screen::Follow);
        assert_eq!(Settings::parse(&Settings::parse("deck_screen=primary\n").serialize()).deck_screen, Screen::Primary);
        assert_eq!(Settings::parse(&Settings::parse("deck_screen=follow\n").serialize()).deck_screen, Screen::Follow);
    }

    #[test]
    fn appearance_settings_round_trip() {
        let d = Settings::default();
        assert_eq!((d.preset, d.visualizer, d.font, d.reduce_motion), (Preset::Default, VisStyle::Bars, FontChoice::Inter, false));
        let f = Settings::parse(&Settings::parse("preset=neon\nvisualizer=wave_\nvisualizer=dots\nfont=mono\nreduce_motion=1\n").serialize());
        assert_eq!((f.preset, f.visualizer, f.font, f.reduce_motion), (Preset::Neon, VisStyle::Dots, FontChoice::Mono, true));
    }

    #[test]
    fn focus_settings_round_trip() {
        let d = Settings::default();
        assert_eq!((d.focus_cat, d.focus_mins, d.break_mins, d.focus_name.as_str()), (0, crate::focus::DEFAULT_FOCUS, crate::focus::DEFAULT_BREAK, ""));
        let f = Settings::parse(&Settings::parse("focus_cat=3\nfocus_mins=15,45,20,90\nbreak_mins=0,5,5,15\nfocus_name=Ngoding ABRA\n").serialize());
        assert_eq!((f.focus_cat, f.focus_mins, f.break_mins, f.focus_name.as_str()), (3, [15, 45, 20, 90], [0, 5, 5, 15], "Ngoding ABRA"));
        assert_eq!(Settings::parse("focus_cat=9\n").focus_cat, 0);
    }

    #[test]
    fn reveal_modes_round_trip_and_calm_is_always_slower() {
        let d = Settings::default();
        assert_eq!((d.dock_reveal, d.rail_reveal, d.notch_reveal), (Reveal::Quick, Reveal::Quick, Reveal::Quick));
        let f = Settings::parse(&Settings::parse("dock_reveal=santai\nrail_reveal=calm\nnotch_reveal=cepat\n").serialize());
        assert_eq!((f.dock_reveal, f.rail_reveal, f.notch_reveal), (Reveal::Calm, Reveal::Calm, Reveal::Quick));
        assert_eq!(Settings::parse("dock_reveal=999\n").dock_reveal, Reveal::Quick);
        for r in Reveal::ALL {
            assert_eq!(Reveal::parse(r.key()), Some(r));
        }
        let (q, c) = (Reveal::Quick, Reveal::Calm);
        assert!(c.deck_ms() >= q.deck_ms() + 250 && c.rail_ms() >= q.rail_ms() + 250);
        assert!(c.visor_edge_ms() > q.visor_edge_ms() && c.visor_open_ms() > q.visor_open_ms());
        assert_eq!((q.deck_ms(), q.rail_ms(), q.visor_edge_ms()), (200, 150, 200), "Cepat sama dengan perilaku lama");
        assert!(q.visor_open_ms() < 300, "Cepat membuka Visor lebih cepat dari 300 ms lama");
    }

    #[test]
    fn capsule_settings_round_trip() {
        let d = Settings::default();
        assert_eq!((d.capsule, d.capsule_layout, d.capsule_decor, d.accent_rgb), (Capsule::default(), Layout::Rotate, Decor::None, None));
        assert_eq!(Settings::parse(&d.serialize()), d);
        let f = Settings::parse(&Settings::parse("capsule=clock,system,agenda\ncapsule_layout=split\ncapsule_decor=edge\naccent_rgb=#7f77dd\n").serialize());
        assert_eq!(f.capsule.text(), "clock,system,agenda");
        assert_eq!((f.capsule_layout, f.capsule_decor, f.accent_rgb), (Layout::Split, Decor::Edge, Some([0x7F, 0x77, 0xDD])));
        assert_eq!(Settings::parse(&Settings::parse("capsule=\n").serialize()).capsule.on, 0);
        assert_eq!(Settings::parse("accent_rgb=#12345\n").accent_rgb, None);
        assert_eq!(Settings::parse("accent_rgb=red\n").accent_rgb, None);
        assert_eq!((parse_hex("#FFFFFF"), hex([1, 171, 255])), (Some([255, 255, 255]), "#01ABFF".to_string()));
    }
}
