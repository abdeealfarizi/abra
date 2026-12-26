use super::lyrics::Lyrics;

pub const SIZE: f32 = 23.0;
pub const ROW: f32 = 27.0;
pub const GAP: f32 = 9.0;
pub const ANCHOR: f32 = 34.0;
pub const MAX_ROWS: u8 = 4;
pub const MOVE_MS: u32 = 620;
const SUNG_PART: f32 = 0.86;
const LETTER_MS: i64 = 350;
const LAST_LINE_MS: i64 = 5000;

#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub text: String,
    pub words: (usize, usize),
    pub part: (f32, f32),
    pub row: u8,
    pub x: f32,
    pub w: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub scale: f32,
    pub opacity: f32,
    pub blur: f32,
    pub delay: u32,
}

fn letters(word: &str) -> i64 {
    word.chars().count() as i64
}

pub fn spans(lyr: &Lyrics, line: usize) -> Vec<(i64, i64)> {
    let Some(l) = lyr.lines.get(line).filter(|_| lyr.synced) else { return Vec::new() };
    let gap = lyr.lines.get(line + 1).map_or(LAST_LINE_MS, |n| n.at_ms - l.at_ms).max(1);
    let words: Vec<&str> = l.text.split_whitespace().collect();
    let all: i64 = words.iter().map(|w| letters(w)).sum();
    let sung = ((gap as f32 * SUNG_PART) as i64).min(all * LETTER_MS).max(1);
    if l.words.len() == words.len() {
        let end = l.at_ms + (gap as f32 * SUNG_PART) as i64;
        return words
            .iter()
            .zip(&l.words)
            .enumerate()
            .map(|(i, (w, at))| (*at, l.words.get(i + 1).copied().unwrap_or(end.min(at + letters(w) * LETTER_MS)).max(at + 1)))
            .collect();
    }
    let mut done = 0;
    words
        .iter()
        .map(|w| {
            let from = l.at_ms + sung * done / all.max(1);
            done += letters(w);
            (from, l.at_ms + sung * done / all.max(1))
        })
        .collect()
}

pub fn rtl(text: &str) -> bool {
    text.chars().any(|c| matches!(c, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{fefc}'))
}

fn split(word: &str, index: usize, max: f32, row: &mut u8, measure: &impl Fn(&str) -> f32) -> Vec<Piece> {
    let total = letters(word).max(1) as f32;
    let (mut out, mut now, mut done) = (Vec::new(), String::new(), 0.0);
    let mut push = |text: String, row: &mut u8| {
        let end = done + letters(&text) as f32;
        out.push(Piece { w: measure(&text).min(max), text, words: (index, index), part: (done / total, end / total), row: *row, x: 0.0 });
        done = end;
        *row = row.saturating_add(1);
    };
    for c in word.chars() {
        now.push(c);
        if now.chars().count() > 1 && measure(&now) > max {
            now.pop();
            push(std::mem::replace(&mut now, c.to_string()), row);
        }
    }
    push(now, row);
    *row -= 1;
    out
}

pub fn pieces(text: &str, max: f32, measure: impl Fn(&str) -> f32) -> Vec<Piece> {
    let space = (measure("n n") - 2.0 * measure("n")).max(0.0);
    let whole_rows = rtl(text);
    let mut out: Vec<Piece> = Vec::new();
    let mut row = 0u8;
    for (i, word) in text.split_whitespace().enumerate() {
        let w = measure(word);
        let here = out.last().filter(|p| p.row == row).map(|p| p.x + p.w);
        if let Some(end) = here.filter(|end| end + space + w <= max) {
            if whole_rows {
                if let Some(p) = out.last_mut() {
                    p.text = format!("{} {word}", p.text);
                    p.words.1 = i;
                    p.w = measure(&p.text).min(max);
                }
            } else {
                out.push(Piece { text: word.into(), words: (i, i), part: (0.0, 1.0), row, x: end + space, w });
            }
            continue;
        }
        row = row.saturating_add(here.is_some() as u8);
        if w <= max {
            out.push(Piece { text: word.into(), words: (i, i), part: (0.0, 1.0), row, x: 0.0, w });
        } else {
            out.extend(split(word, i, max, &mut row, &measure));
        }
        if row >= MAX_ROWS {
            break;
        }
    }
    out.retain(|p| p.row < MAX_ROWS);
    out
}

pub fn timed(list: &[Piece], spans: &[(i64, i64)]) -> Vec<(i64, i64)> {
    let inside = |word: usize, part: f32| spans.get(word).map_or(0, |(a, b)| a + ((b - a) as f32 * part) as i64);
    list.iter().map(|p| (inside(p.words.0, p.part.0), inside(p.words.1, p.part.1))).collect()
}

pub fn pose(distance: i32) -> Pose {
    let d = distance.unsigned_abs();
    if d == 0 {
        return Pose { scale: 1.0, opacity: 1.0, blur: 0.0, delay: 0 };
    }
    Pose { scale: 0.94, opacity: 0.36, blur: (0.5 + d as f32 * 0.75).min(3.0), delay: d.min(5) * 35 }
}

pub fn tops(heights: &[f32], active: usize) -> Vec<f32> {
    let above: f32 = heights.iter().take(active).map(|h| h + GAP).sum();
    let mut y = ANCHOR - above;
    heights
        .iter()
        .map(|h| {
            let top = y;
            y += h + GAP;
            top
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notch::lyrics::parse;

    fn wide(s: &str) -> f32 {
        s.chars().count() as f32 * 10.0
    }

    #[test]
    fn words_share_the_line_by_their_letters() {
        let l = parse("[00:00.00]aku pulang\n[00:01.80]besok");
        assert_eq!(spans(&l, 0), [(0, 516), (516, 1548)]);
    }

    #[test]
    fn real_word_times_win() {
        let l = parse("[00:10.00]<00:10.00>satu <00:12.50>dua\n[00:20.00]x");
        assert_eq!(spans(&l, 0), [(10000, 12500), (12500, 13550)]);
        assert!(spans(&l, 99).is_empty());
    }

    #[test]
    fn a_long_break_does_not_make_words_crawl() {
        let l = parse("[00:00.00]ya\n[01:00.00]lagi");
        assert_eq!(spans(&l, 0), [(0, 700)]);
        assert_eq!(spans(&l, 1), [(60_000, 61_400)]);
    }

    #[test]
    fn lyrics_without_times_have_no_word_times() {
        assert!(spans(&parse("tanpa waktu"), 0).is_empty());
    }

    #[test]
    fn a_line_wraps_at_words() {
        let p = pieces("kopi masih hangat", 100.0, wide);
        assert_eq!(p.iter().map(|p| (p.row, p.x)).collect::<Vec<_>>(), [(0, 0.0), (0, 50.0), (1, 0.0)]);
        assert_eq!(p.iter().map(|p| p.words).collect::<Vec<_>>(), [(0, 0), (1, 1), (2, 2)]);
        assert!(pieces("   ", 100.0, wide).is_empty());
    }

    #[test]
    fn text_without_spaces_never_leaves_the_panel() {
        for long in ["xxxxxxxxxxxxxxxxxxxxxxxxx", "今日はいい天気ですね今日はとても", "\u{1f600}\u{1f600}\u{1f600}\u{1f600}\u{1f600}\u{1f600}\u{1f600}\u{1f600}\u{1f600}\u{1f600}\u{1f600}\u{1f600}"] {
            let p = pieces(long, 100.0, wide);
            assert!(p.len() > 1 && p.iter().all(|p| p.x + p.w <= 100.0 && p.words == (0, 0)));
            assert_eq!(p.iter().map(|p| p.text.as_str()).collect::<String>(), long);
        }
        assert!(pieces(&"kata ".repeat(60), 100.0, wide).iter().all(|p| p.row < MAX_ROWS));
    }

    #[test]
    fn right_to_left_lines_stay_in_whole_rows() {
        let p = pieces("مرحبا بك يا صديقي", 100.0, wide);
        assert!(rtl("مرحبا") && !rtl("halo"));
        assert!(p.len() == 2 && p.iter().enumerate().all(|(i, p)| p.row as usize == i));
        assert_eq!(p.iter().map(|p| p.words).collect::<Vec<_>>(), [(0, 1), (2, 3)]);
    }

    #[test]
    fn a_split_word_splits_its_time_too() {
        assert_eq!(timed(&pieces("aku pulang", 200.0, wide), &[(0, 516), (516, 1548)]), [(0, 516), (516, 1548)]);
        assert_eq!(timed(&pieces("xxxxxxxxxxxxxxxxxxxx", 100.0, wide), &[(0, 1000)]), [(0, 500), (500, 1000)]);
        assert_eq!(timed(&pieces("satu dua", 200.0, wide), &[]), [(0, 0), (0, 0)]);
    }

    #[test]
    fn far_lines_are_dimmer_softer_and_later() {
        assert_eq!([pose(0), pose(1), pose(-9)], [Pose { scale: 1.0, opacity: 1.0, blur: 0.0, delay: 0 }, Pose { scale: 0.94, opacity: 0.36, blur: 1.25, delay: 35 }, Pose { scale: 0.94, opacity: 0.36, blur: 3.0, delay: 175 }]);
    }

    #[test]
    fn the_sung_line_always_sits_at_the_same_height() {
        assert_eq!(tops(&[27.0, 54.0, 27.0], 1), [-2.0, 34.0, 97.0]);
        assert_eq!(tops(&[27.0, 54.0], 0), [34.0, 70.0]);
        assert!(tops(&[], 0).is_empty());
    }
}
