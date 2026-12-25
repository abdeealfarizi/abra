use nacre_core::dock::items::{format_pins, name_from_path, parse_pins, stale_name, Pin};
use std::io::Write;
use std::path::Path;

pub fn name_for(path: &str) -> String {
    let n = nacre_platform::wins::names::friendly(path);
    if n.is_empty() {
        name_from_path(path)
    } else {
        n
    }
}

pub fn refresh_packaged_names(pins: &mut [Pin]) -> bool {
    let mut changed = false;
    for p in pins.iter_mut() {
        if nacre_platform::wins::identity::packaged_shell_path(&p.path).is_none() {
            continue;
        }
        let fresh = nacre_platform::wins::names::friendly(&p.path);
        let stem = Path::new(&p.path).file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
        let old = [nacre_platform::wins::names::read(&p.path), name_from_path(&p.path), stem];
        if stale_name(&p.name, &old, &fresh) {
            p.name = fresh;
            changed = true;
        }
    }
    changed
}

fn default_pins() -> Vec<Pin> {
    let win = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let explorer = format!("{win}\\explorer.exe");
    vec![Pin { name: name_for(&explorer), path: explorer }]
}

pub fn load(path: &Path) -> Vec<Pin> {
    load_with_separators(path).0
}

pub fn load_with_separators(path: &Path) -> (Vec<Pin>, Vec<String>) {
    match std::fs::read_to_string(path) {
        Ok(text) => parse_pins(&text, &name_for),
        Err(_) => (default_pins(), Vec::new()),
    }
}

pub fn save(path: &Path, pins: &[Pin]) -> std::io::Result<()> {
    save_with_separators(path, pins, &[])
}

pub fn save_with_separators(path: &Path, pins: &[Pin], seps: &[String]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(format_pins(pins, seps).as_bytes())?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&tmp, path)
}
