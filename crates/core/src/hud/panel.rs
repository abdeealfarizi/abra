pub const WIDTH: f32 = 286.0;
pub const HEIGHT: f32 = 62.0;
pub const RADIUS: f32 = 22.0;
pub const DROP: f32 = 9.0;
pub const MARGIN: f32 = 14.0;
pub const TITLE_X: f32 = 16.0;
pub const TITLE_MID: f32 = 19.0;
pub const TRACK_X: f32 = 30.0;
pub const TRACK_W: f32 = 218.0;
pub const TRACK_H: f32 = 4.0;
pub const TRACK_Y: f32 = 38.0;
pub const LOW_ICON: f32 = 18.5;
pub const HIGH_ICON: f32 = 261.5;
pub const TICKS: usize = 17;
pub const TICK: f32 = 1.8;
pub const TICK_MID: f32 = 46.0;
pub const TICK_INSET: f32 = 5.0;

pub fn left_for(icon_center: f32, screen_w: f32) -> f32 {
    (icon_center - WIDTH / 2.0).min(screen_w - MARGIN - WIDTH).max(MARGIN)
}

pub fn device_label(raw: &str) -> String {
    const NOISE: [&str; 9] = ["hands-free", "handsfree", "ag audio", "stereo", "audio device", "high definition", "realtek", "nvidia", "intel"];
    let (outer, inner) = raw.split_once('(').map_or((raw, ""), |(a, b)| (a, b.strip_suffix(')').unwrap_or(b)));
    let (outer, inner) = (outer.trim(), inner.trim());
    let inner = inner.split_once("- ").filter(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())).map_or(inner, |(_, r)| r);
    let words = ["speakers", "speaker", "headphones", "headphone", "headset", "earphones"];
    let generic = words.iter().any(|w| outer.eq_ignore_ascii_case(w));
    let driver = |s: &str| ["high definition", "realtek", "nvidia", "intel"].iter().any(|n| s.to_ascii_lowercase().contains(n));
    if !generic || inner.is_empty() || driver(inner) {
        return outer.to_string();
    }
    let lower = inner.to_ascii_lowercase();
    let cut = NOISE.iter().filter_map(|n| lower.find(n)).min().unwrap_or(inner.len());
    let name = inner.get(..cut).unwrap_or(inner).trim();
    if name.is_empty() { outer.to_string() } else { name.to_string() }
}

pub fn tick_x(i: usize) -> f32 {
    let span = TRACK_W - 2.0 * TICK_INSET;
    TRACK_X + TICK_INSET + span * i as f32 / (TICKS - 1) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sits_centred_under_its_menu_bar_icon() {
        assert_eq!(left_for(1000.0, 1440.0), 1000.0 - WIDTH / 2.0);
    }

    #[test]
    fn stays_inside_the_screen_near_the_corners() {
        assert_eq!(left_for(1430.0, 1440.0), 1440.0 - MARGIN - WIDTH);
        assert_eq!(left_for(3.0, 1440.0), MARGIN);
        assert_eq!(left_for(100.0, 200.0), MARGIN);
    }

    #[test]
    fn speaker_names_drop_the_driver_part() {
        assert_eq!(device_label("Speakers (Realtek(R) Audio)"), "Speakers");
        assert_eq!(device_label("Headphones (High Definition Audio Device)"), "Headphones");
        assert_eq!(device_label("Headphones (WH-1000XM4 Stereo)"), "WH-1000XM4");
        assert_eq!(device_label("Headset (2- AirPods Pro Hands-Free AG Audio)"), "AirPods Pro");
        assert_eq!(device_label("LG ULTRAGEAR (NVIDIA High Definition Audio)"), "LG ULTRAGEAR");
        assert_eq!(device_label("Studio Display"), "Studio Display");
        assert_eq!(device_label("  "), "");
        assert_eq!(device_label("Aneh ("), "Aneh");
    }

    #[test]
    fn ticks_span_the_track_evenly() {
        let first = tick_x(0);
        let last = tick_x(TICKS - 1);
        assert!((first - (TRACK_X + TICK_INSET)).abs() < 0.01);
        assert!((last - (TRACK_X + TRACK_W - TICK_INSET)).abs() < 0.01);
        assert!((tick_x(1) - first - 13.0).abs() < 0.1);
        assert_eq!(TICKS, 17);
    }
}
