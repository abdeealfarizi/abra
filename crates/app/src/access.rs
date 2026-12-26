use crate::page::{Page, Rect, Rgb};
use crate::prefs::tr;
use crate::setup::Ink;
use nacre_core::symbols::{render, Sym};
use nacre_platform::consent::{Access, Consent, States, ALL};

const CARD: Rect = (44.0, 122.0, 552.0, 287.0);
const ROW_H: f32 = 41.0;
const TILE: f32 = 28.0;
const GLYPH: f32 = 18.0;
const TEXT_X: f32 = 54.0;
const BUTTON: (f32, f32) = (128.0, 25.0);
const EDGE: f32 = 14.0;

struct Row {
    sym: Sym,
    tile: Rgb,
    name: &'static str,
    about: &'static str,
    gate: Option<Access>,
}

const ROWS: [Row; 7] = [
    Row { sym: Sym::Location, tile: [0, 122, 255], name: "Lokasi", about: "Nama Wi-Fi di sekitarmu. Posisimu tidak dibaca.", gate: Some(Access::Wifi) },
    Row { sym: Sym::Bluetooth, tile: [0, 122, 255], name: "Wi-Fi dan Bluetooth", about: "Menyalakan, mematikan, dan melihat perangkatnya.", gate: Some(Access::Radios) },
    Row { sym: Sym::Calendar, tile: [255, 59, 48], name: "Kalender", about: "Acaramu tampil di Visor. Hanya dibaca.", gate: Some(Access::Calendar) },
    Row { sym: Sym::Bell, tile: [255, 59, 48], name: "Notifikasi", about: "Tampil di Pusat Notifikasi dan Visor. Tidak disimpan atau dikirim.", gate: Some(Access::Notices) },
    Row { sym: Sym::Keyboard, tile: [142, 142, 147], name: "Keyboard dan mouse", about: "Pintasan, tombol volume, dan gerakan Deck. Ketikanmu tidak dicatat.", gate: None },
    Row { sym: Sym::Photo, tile: [88, 86, 214], name: "Layar, suara, dan clipboard", about: "Screenshot, animasi musik, dan riwayat salin. Tetap di PC ini.", gate: None },
    Row { sym: Sym::Globe, tile: [50, 173, 230], name: "Internet", about: "Judul dan artis lagu dikirim ke lrclib.net untuk lirik. Cek versi baru di GitHub.", gate: None },
];

pub fn draw(p: &mut Page, ink: &Ink, states: Option<&States>) -> Vec<(Rect, Access)> {
    let mut spots = vec![];
    let glyph = (GLYPH * p.dpi).round() as u32;
    let right = CARD.0 + CARD.2 - EDGE;
    p.rounded(CARD, 16.0, ink.main, if ink.dark { 0.07 } else { 0.045 });
    for (i, row) in ROWS.iter().enumerate() {
        let y = CARD.1 + i as f32 * ROW_H;
        if i > 0 {
            p.rounded((CARD.0 + TEXT_X, y, CARD.2 - TEXT_X - EDGE, 1.0), 0.0, ink.main, 0.09);
        }
        let tile = (CARD.0 + EDGE, y + (ROW_H - TILE) / 2.0, TILE, TILE);
        p.rounded(tile, 7.0, row.tile, 1.0);
        let inset = (TILE - GLYPH) / 2.0;
        p.put(&render(row.sym, glyph, [255, 255, 255]), glyph, glyph, tile.0 + inset, tile.1 + inset, None);
        let room = CARD.2 - TEXT_X - EDGE - if row.gate.is_some() { BUTTON.0 + 12.0 } else { 0.0 };
        p.line(tr(row.name), 13.0, 500, ink.main, CARD.0 + TEXT_X, y + 4.0, 0.0, room);
        p.line(tr(row.about), 11.5, 400, ink.soft, CARD.0 + TEXT_X, y + 21.5, 0.0, room);
        let Some(gate) = row.gate else { continue };
        let state = states.and_then(|s| ALL.iter().position(|a| *a == gate).map(|i| s[i]));
        let button = (right - BUTTON.0, y + (ROW_H - BUTTON.1) / 2.0, BUTTON.0, BUTTON.1);
        let (label, fill, text, alpha) = match state {
            Some(Consent::Allowed) => {
                p.line(tr("Diizinkan"), 12.5, 500, ink.soft, right, y + 12.0, 1.0, BUTTON.0);
                continue;
            }
            Some(Consent::Ask) => ("Izinkan", ink.accent, [255, 255, 255], 1.0),
            Some(Consent::Denied) => ("Buka Pengaturan", ink.main, ink.main, 0.09),
            Some(Consent::Unknown) | None => continue,
        };
        p.rounded(button, BUTTON.1 / 2.0, fill, alpha);
        p.line(tr(label), 12.5, 500, text, button.0 + button.2 / 2.0, button.1 + 4.0, 0.5, button.2 - 14.0);
        spots.push((button, gate));
    }
    spots
}
