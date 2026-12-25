#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Specs {
    pub model: String,
    pub code: String,
    pub cpu: String,
    pub memory: String,
    pub gpu: String,
    pub serial: String,
    pub windows: String,
    pub laptop: bool,
}

const EMPTY: [&str; 9] = [
    "to be filled by o.e.m.",
    "default string",
    "system serial number",
    "system product name",
    "system manufacturer",
    "not applicable",
    "not specified",
    "none",
    "0",
];

pub fn real(s: &str) -> Option<String> {
    let t = s.split_whitespace().collect::<Vec<_>>().join(" ");
    (!t.is_empty() && !EMPTY.contains(&t.to_ascii_lowercase().as_str())).then_some(t)
}

pub fn cpu(raw: &str) -> String {
    let mut t = raw.replace("(R)", "").replace("(TM)", "").replace("(r)", "").replace("(tm)", "");
    if let Some(i) = t.find('@') {
        t.truncate(i);
    }
    t.split_whitespace().filter(|w| !matches!(*w, "CPU" | "Processor") && !w.ends_with("-Core") && !w.ends_with("th") && *w != "Gen").collect::<Vec<_>>().join(" ")
}

pub fn gpu(raw: &str) -> String {
    raw.replace("(R)", "").replace("(TM)", "").split_whitespace().filter(|w| !matches!(*w, "Laptop" | "GPU")).collect::<Vec<_>>().join(" ")
}

pub fn memory(kb: u64) -> String {
    format!("{} GB", (kb as f64 / 1_048_576.0).round().max(1.0) as u64)
}

pub fn model(maker: &str, product: &str) -> (String, String) {
    let maker = real(maker).unwrap_or_default();
    let short = maker.split([' ', ',']).next().unwrap_or("").to_string();
    let Some(product) = real(product) else {
        return (if short.is_empty() { "PC".into() } else { format!("PC {short}") }, String::new());
    };
    let (name, code) = match product.split_once('_') {
        Some((n, c)) => (n.trim().to_string(), c.trim().to_string()),
        None => (product, String::new()),
    };
    if short.is_empty() || name.to_ascii_lowercase().starts_with(&short.to_ascii_lowercase()) {
        return (name, code);
    }
    let brand = match short.to_ascii_uppercase().as_str() {
        "ASUSTEK" => "ASUS".to_string(),
        "MICRO-STAR" => "MSI".to_string(),
        "HEWLETT-PACKARD" => "HP".to_string(),
        _ => short,
    };
    if name.to_ascii_lowercase().starts_with(&brand.to_ascii_lowercase()) {
        return (name, code);
    }
    (format!("{brand} {name}"), code)
}

pub fn windows(product: &str, build: u32, release: &str) -> String {
    let edition = product.replace("Windows 10", "").replace("Windows 11", "").replace("Single Language", "");
    let edition = edition.split_whitespace().collect::<Vec<_>>().join(" ");
    [if build >= 22000 { "11" } else { "10" }, edition.as_str(), release.trim()].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ")
}

fn box_depth(x: f32, y: f32, r: (f32, f32, f32, f32), radius: f32) -> f32 {
    let (cx, cy) = (x - (r.0 + r.2 / 2.0), y - (r.1 + r.3 / 2.0));
    let (qx, qy) = (cx.abs() - (r.2 / 2.0 - radius), cy.abs() - (r.3 / 2.0 - radius));
    radius - (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() - qx.max(qy).min(0.0)
}

pub const PLATE_W: f32 = 280.0;
pub const PICTURE: (f32, f32, f32, f32) = (64.5, 92.0, 151.0, 100.0);
pub const NAME_Y: f32 = 244.7;
pub const CODE_Y: f32 = 268.0;
const ROW_TOP: f32 = 301.0;
const ROW_PITCH: f32 = 16.0;
const USUAL_ROWS: f32 = 4.0;
const COLUMN_GAP: f32 = 10.0;
const EDGE: f32 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plate {
    pub h: f32,
    pub button: (f32, f32),
    pub foot: [f32; 3],
}

pub fn plate(rows: usize) -> Plate {
    let drop = (rows as f32 - USUAL_ROWS) * ROW_PITCH;
    Plate { h: 487.0 + drop, button: (376.0 + drop, 24.0), foot: [421.0, 436.0, 450.0].map(|y| y + drop) }
}

pub fn button_width(words: f32) -> f32 {
    (words + 24.0).clamp(92.0, PLATE_W - 2.0 * EDGE)
}

pub fn row(i: usize) -> f32 {
    ROW_TOP + i as f32 * ROW_PITCH
}

pub fn split(label: f32, value: f32) -> (f32, f32, f32) {
    let left = ((PLATE_W - label - COLUMN_GAP - value) / 2.0).max(EDGE);
    let at = left + label + COLUMN_GAP;
    (left + label, at, value.min(PLATE_W - EDGE - at))
}

fn deck_depth(x: f32, y: f32, top: (f32, f32, f32), bottom: (f32, f32, f32)) -> f32 {
    let t = ((y - top.2) / (bottom.2 - top.2)).clamp(0.0, 1.0);
    let (l, r) = (top.0 + (bottom.0 - top.0) * t, top.1 + (bottom.1 - top.1) * t);
    (x - l).min(r - x).min(y - top.2).min(bottom.2 - y)
}

pub fn device(w: u32, h: u32, laptop: bool) -> Vec<u8> {
    let mut out = vec![0u8; (w * h * 4) as usize];
    let k = w as f32 / PICTURE.2;
    let lid = if laptop { (17.0, 1.0, 117.0, 78.5) } else { (10.0, 1.0, 131.0, 76.0) };
    let bezel = if laptop { (3.7, 5.0, 5.0) } else { (3.2, 3.2, 3.2) };
    let screen = (lid.0 + bezel.0, lid.1 + bezel.1, lid.2 - 2.0 * bezel.0, lid.3 - bezel.1 - bezel.2);
    for py in 0..h {
        for px in 0..w {
            let (x, y) = ((px as f32 + 0.5) / k, (py as f32 + 0.5) / k);
            let mut c = [0f32; 4];
            let mut put = |rgb: [f32; 3], a: f32| {
                let a = a.clamp(0.0, 1.0);
                for i in 0..3 {
                    c[i] = rgb[i] * a + c[i] * (1.0 - a);
                }
                c[3] = a + c[3] * (1.0 - a);
            };
            let solid = |depth: f32| depth * k + 0.5;
            if laptop {
                let far = (((x - 75.5) / 74.0).powi(2) + ((y - 87.6) / 3.4).powi(2)).sqrt();
                put([0.0; 3], (1.0 - far) * 0.55);
                let shade = 226.0 - (y - 79.0) * 4.0;
                put([shade, shade, shade + 2.0], solid(deck_depth(x, y, (15.0, 136.0, 78.6), (1.5, 149.5, 83.6))));
                put([30.0, 30.0, 32.0], solid(deck_depth(x, y, (20.0, 131.0, 79.4), (16.0, 135.0, 81.4))));
                let lip = 206.0 - (y - 83.0) * 22.0;
                put([lip, lip, lip + 3.0], solid(box_depth(x, y, (0.6, 83.0, 149.8, 3.8), 1.8)));
                put([150.0, 150.0, 154.0], solid(box_depth(x, y, (62.0, 83.0, 27.0, 1.5), 0.7)));
            } else {
                put([196.0, 196.0, 202.0], solid(box_depth(x, y, (64.0, 76.0, 23.0, 15.0), 1.0)));
                put([214.0, 214.0, 219.0], solid(box_depth(x, y, (49.0, 90.0, 53.0, 4.0), 2.0)));
            }
            put([12.0, 12.0, 14.0], solid(box_depth(x, y, lid, 4.0)));
            let down = ((y - screen.1) / screen.3).clamp(0.0, 1.0);
            let mix = |a: f32, b: f32| a + (b - a) * down;
            put([mix(78.0, 112.0), mix(138.0, 174.0), mix(203.0, 238.0)], solid(box_depth(x, y, screen, if laptop { 0.6 } else { 2.0 })));
            let i = ((py * w + px) * 4) as usize;
            if let Some(o) = out.get_mut(i..i + 4) {
                o.copy_from_slice(&[c[2].round() as u8, c[1].round() as u8, c[0].round() as u8, (c[3] * 255.0).round() as u8]);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn processor_and_graphics_names_are_trimmed_like_about_this_mac() {
        assert_eq!(cpu("Intel(R) Core(TM) i5-10300H CPU @ 2.50GHz"), "Intel Core i5-10300H");
        assert_eq!(cpu("13th Gen Intel(R) Core(TM) i5-1335U"), "Intel Core i5-1335U");
        assert_eq!(cpu("AMD Ryzen 5 5600X 6-Core Processor"), "AMD Ryzen 5 5600X");
        assert_eq!(gpu("NVIDIA GeForce RTX 3050 Laptop GPU"), "NVIDIA GeForce RTX 3050");
        assert_eq!(gpu("Intel(R) UHD Graphics"), "Intel UHD Graphics");
    }

    #[test]
    fn model_gets_one_brand_and_drops_placeholders() {
        assert_eq!(model("ASUSTeK COMPUTER INC.", "VivoBook_X1404VA"), ("ASUS VivoBook".into(), "X1404VA".into()));
        assert_eq!(model("LENOVO", "Lenovo Legion 5"), ("Lenovo Legion 5".into(), String::new()));
        assert_eq!(model("Micro-Star International Co., Ltd.", "MS-7C95"), ("MSI MS-7C95".into(), String::new()));
        assert_eq!(model("Gigabyte Technology Co., Ltd.", "To be filled by O.E.M.").0, "PC Gigabyte");
        assert_eq!(model("", "").0, "PC");
        assert_eq!(real("Default string"), None);
        assert_eq!(real("  AB  12 "), Some("AB 12".into()));
    }

    #[test]
    fn the_plate_keeps_the_measured_tahoe_layout() {
        let four = plate(4);
        assert_eq!((PLATE_W, four.h), (280.0, 487.0));
        assert_eq!(four.button, (376.0, 24.0));
        assert_eq!(four.foot, [421.0, 436.0, 450.0]);
        assert_eq!((row(0), row(3)), (301.0, 349.0));
    }

    #[test]
    fn every_extra_row_pushes_the_rest_down() {
        let (four, five, three) = (plate(4), plate(5), plate(3));
        assert_eq!(five.h - four.h, 16.0);
        assert_eq!(five.button.0 - four.button.0, 16.0);
        assert_eq!(five.foot[2] - four.foot[2], 16.0);
        assert_eq!(four.h - three.h, 16.0);
    }

    #[test]
    fn the_button_grows_for_longer_words() {
        assert_eq!(button_width(67.0), 92.0);
        assert_eq!(button_width(82.0), 106.0);
        assert_eq!(button_width(400.0), PLATE_W - 32.0);
    }

    #[test]
    fn labels_and_values_sit_in_the_middle_together() {
        assert_eq!(split(72.0, 78.0), (132.0, 142.0, 78.0));
        let (edge, at, room) = split(72.0, 300.0);
        assert_eq!(edge - 72.0, 16.0);
        assert_eq!(at + room, PLATE_W - 16.0);
    }

    #[test]
    fn the_laptop_has_a_black_lid_a_bright_screen_and_a_silver_base() {
        let (w, h) = (302u32, 200u32);
        let px = device(w, h, true);
        let at = |x: u32, y: u32| {
            let i = ((y * w + x) * 4) as usize;
            [px[i + 2], px[i + 1], px[i], px[i + 3]]
        };
        let lid = at(w / 2, 4);
        assert!(lid[3] == 255 && lid[0] < 40, "{lid:?}");
        let screen = at(w / 2, 80);
        assert!(screen[2] > 180 && screen[2] > screen[0] + 60, "{screen:?}");
        let base = at(20, 168);
        assert!(base[3] == 255 && base[0] > 150, "{base:?}");
        assert_eq!(at(4, 60)[3], 0);
    }

    #[test]
    fn windows_eleven_is_not_called_ten() {
        assert_eq!(windows("Windows 10 Home Single Language", 26200, "25H2"), "11 Home 25H2");
        assert_eq!(windows("Windows 10 Pro", 19045, "22H2"), "10 Pro 22H2");
        assert_eq!(memory(16 * 1_048_576), "16 GB");
        assert_eq!(memory(16_600_000), "16 GB");
    }

    #[test]
    fn device_art_is_premultiplied() {
        for laptop in [true, false] {
            let px = device(160, 100, laptop);
            assert_eq!(px.len(), 160 * 100 * 4);
            assert_eq!(px[3], 0);
            assert!(px.chunks(4).all(|p| p[0] <= p[3].saturating_add(1) && p[2] <= p[3].saturating_add(1)));
        }
    }
}
