use std::ops::Range;

pub const CARD: (f32, f32) = (96.0, 118.0);
pub const MAX: usize = 5;
const STEP: f32 = 62.0;
const STEP_SPREAD: f32 = 82.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub x: f32,
    pub y: f32,
    pub angle: f32,
    pub scale: f32,
}

pub fn pose(i: usize, n: usize, spread: bool, picked: bool) -> Pose {
    let k = i as f32 - n.saturating_sub(1) as f32 / 2.0;
    let x = k * if spread { STEP_SPREAD } else { STEP };
    if picked {
        Pose { x, y: -8.0, angle: 0.0, scale: 1.1 }
    } else {
        Pose { x, y: k * k * 3.5, angle: k * 6.5, scale: 1.0 }
    }
}

pub fn chip(name: &str) -> Option<(String, [u8; 3])> {
    let (stem, ext) = name.rsplit_once('.')?;
    if stem.is_empty() || ext.is_empty() || ext.chars().count() > 5 || !ext.chars().all(char::is_alphanumeric) {
        return None;
    }
    let low = ext.to_lowercase();
    let color = match low.as_str() {
        "pdf" => [0xe5, 0x48, 0x4d],
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "heic" | "bmp" | "svg" | "avif" => [0x3f, 0x7a, 0x69],
        "doc" | "docx" | "odt" | "rtf" | "txt" | "md" => [0x2b, 0x6f, 0xd6],
        "xls" | "xlsx" | "csv" | "ods" => [0x1f, 0x8a, 0x4c],
        "ppt" | "pptx" | "odp" | "key" => [0xd2, 0x5f, 0x1e],
        "mp4" | "mov" | "mkv" | "avi" | "webm" => [0x7a, 0x4f, 0xd0],
        "mp3" | "wav" | "flac" | "m4a" | "ogg" => [0xd6, 0x3a, 0x6a],
        _ => [0x8e, 0x8e, 0x93],
    };
    Some((ext.to_uppercase(), color))
}

pub fn window(len: usize, pick: Option<usize>) -> Range<usize> {
    let start = len.saturating_sub(MAX);
    let start = pick.map_or(start, |p| start.min(p));
    start..(start + MAX).min(len)
}

pub fn keep(pick: Option<usize>, len: usize) -> Option<usize> {
    pick.filter(|_| len > 0).map(|p| p.min(len.saturating_sub(1)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cards_fan_out_from_the_middle() {
        assert_eq!(pose(0, 3, false, false), Pose { x: -62.0, y: 3.5, angle: -6.5, scale: 1.0 });
        assert_eq!(pose(1, 3, false, false), Pose { x: 0.0, y: 0.0, angle: 0.0, scale: 1.0 });
        assert_eq!(pose(2, 3, true, true), Pose { x: 82.0, y: -8.0, angle: 0.0, scale: 1.1 });
    }

    #[test]
    fn a_full_fan_stays_inside_the_panel() {
        let edge = pose(MAX - 1, MAX, true, true);
        assert!(edge.x + CARD.0 * edge.scale / 2.0 < 235.0);
    }

    #[test]
    fn at_most_five_cards_and_the_chosen_one_is_among_them() {
        assert_eq!([window(3, None), window(9, None), window(9, Some(0)), window(9, Some(7)), window(0, None)], [0..3, 4..9, 0..5, 4..9, 0..0]);
        for pick in 0..9 {
            assert!(window(9, Some(pick)).contains(&pick));
        }
    }

    #[test]
    fn the_label_names_the_kind_of_file() {
        assert_eq!(chip("Laporan.pdf"), Some(("PDF".to_string(), [0xe5, 0x48, 0x4d])));
        assert_eq!(chip("Pantai.JPEG").map(|c| c.0), Some("JPEG".to_string()));
        assert_eq!(chip("arsip.tar.gz").map(|c| c.1), chip("a.zip").map(|c| c.1));
        assert_eq!((chip("Folder"), chip(".gitignore"), chip("Rapat 3. bagian akhir"), chip("catatan.")), (None, None, None, None));
    }

    #[test]
    fn a_removed_file_moves_the_choice_back_in_range() {
        assert_eq!([keep(Some(4), 3), keep(Some(0), 0), keep(None, 3), keep(Some(1), 3)], [Some(2), None, None, Some(1)]);
    }
}
