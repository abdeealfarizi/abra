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

pub fn device(w: u32, h: u32, laptop: bool) -> Vec<u8> {
    let mut out = vec![0u8; (w * h * 4) as usize];
    let k = w as f32 / 160.0;
    let lid = if laptop { (18.0, 4.0, 124.0, 82.0) } else { (14.0, 2.0, 132.0, 78.0) };
    let screen = (lid.0 + 4.0, lid.1 + 4.0, lid.2 - 8.0, lid.3 - 8.0);
    for py in 0..h {
        for px in 0..w {
            let (x, y) = ((px as f32 + 0.5) / k, (py as f32 + 0.5) / k);
            let mut c = [0f32; 4];
            let mut put = |rgb: [f32; 3], depth: f32| {
                let a = (depth * k + 0.5).clamp(0.0, 1.0);
                for i in 0..3 {
                    c[i] = rgb[i] * a + c[i] * (1.0 - a);
                }
                c[3] = a + c[3] * (1.0 - a);
            };
            if laptop {
                let shade = 214.0 - (y - 86.0) * 5.0;
                put([shade, shade, shade + 4.0], box_depth(x, y, (4.0, 86.0, 152.0, 7.0), 3.4));
                put([168.0, 168.0, 174.0], box_depth(x, y, (66.0, 86.0, 28.0, 2.6), 1.3));
            } else {
                put([196.0, 196.0, 202.0], box_depth(x, y, (68.0, 78.0, 24.0, 14.0), 1.0));
                put([214.0, 214.0, 219.0], box_depth(x, y, (52.0, 90.0, 56.0, 4.0), 2.0));
            }
            put([24.0, 24.0, 28.0], box_depth(x, y, lid, 6.0));
            let (u, v) = ((x - screen.0) / screen.2, (y - screen.1) / screen.3);
            let wave = ((u * 3.1 + v * 1.7).sin() * 0.5 + 0.5) * 0.35 + v * 0.65;
            let wave = wave.clamp(0.0, 1.0);
            let mix = |a: f32, b: f32| a + (b - a) * wave;
            put([mix(104.0, 236.0), mix(126.0, 142.0), mix(255.0, 214.0)], box_depth(x, y, screen, 3.0));
            let i = ((py * w + px) * 4) as usize;
            out[i] = c[2].round() as u8;
            out[i + 1] = c[1].round() as u8;
            out[i + 2] = c[0].round() as u8;
            out[i + 3] = (c[3] * 255.0).round() as u8;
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
