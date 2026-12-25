#[derive(Clone, Debug, Default, PartialEq)]
pub struct Field {
    chars: Vec<char>,
    shown: String,
    caret: usize,
    anchor: usize,
}

impl Field {
    pub fn text(&self) -> &str {
        &self.shown
    }

    pub fn caret(&self) -> usize {
        self.caret
    }

    pub fn is_empty(&self) -> bool {
        self.chars.is_empty()
    }

    pub fn selection(&self) -> Option<(usize, usize)> {
        (self.caret != self.anchor).then(|| (self.caret.min(self.anchor), self.caret.max(self.anchor)))
    }

    pub fn selected(&self) -> String {
        self.selection().map(|(a, b)| self.chars.iter().skip(a).take(b - a).collect()).unwrap_or_default()
    }

    pub fn clear(&mut self) {
        *self = Field::default();
    }

    pub fn set(&mut self, text: &str) {
        self.clear();
        self.insert(text);
    }

    pub fn insert(&mut self, text: &str) {
        self.cut();
        let clean = text.replace("\r\n", "\n");
        let fresh: Vec<char> = clean.chars().map(|c| if matches!(c, '\n' | '\r' | '\t') { ' ' } else { c }).filter(|c| !c.is_control()).collect();
        let n = fresh.len();
        self.chars.splice(self.caret..self.caret, fresh);
        self.put(self.caret + n);
    }

    pub fn backspace(&mut self, word: bool) -> bool {
        if self.selection().is_none() {
            self.anchor = self.behind(word);
        }
        self.cut()
    }

    pub fn delete(&mut self, word: bool) -> bool {
        if self.selection().is_none() {
            self.anchor = self.ahead(word);
        }
        self.cut()
    }

    pub fn left(&mut self, word: bool, keep: bool) {
        let to = match self.selection() {
            Some((a, _)) if !keep && !word => a,
            _ => self.behind(word),
        };
        self.place(to, keep);
    }

    pub fn right(&mut self, word: bool, keep: bool) {
        let to = match self.selection() {
            Some((_, b)) if !keep && !word => b,
            _ => self.ahead(word),
        };
        self.place(to, keep);
    }

    pub fn home(&mut self, keep: bool) {
        self.place(0, keep);
    }

    pub fn end(&mut self, keep: bool) {
        self.place(self.chars.len(), keep);
    }

    pub fn select_all(&mut self) {
        self.anchor = 0;
        self.caret = self.chars.len();
    }

    pub fn place(&mut self, at: usize, keep: bool) {
        self.caret = at.min(self.chars.len());
        if !keep {
            self.anchor = self.caret;
        }
    }

    fn put(&mut self, at: usize) {
        self.shown = self.chars.iter().collect();
        self.place(at, false);
    }

    fn cut(&mut self) -> bool {
        let Some((a, b)) = self.selection() else { return false };
        self.chars.drain(a..b);
        self.put(a);
        true
    }

    fn blank(&self, i: usize) -> bool {
        self.chars.get(i).is_none_or(|c| c.is_whitespace())
    }

    fn behind(&self, word: bool) -> usize {
        let mut i = self.caret.saturating_sub(1);
        if word {
            while i > 0 && self.blank(i) {
                i -= 1;
            }
            while i > 0 && !self.blank(i - 1) {
                i -= 1;
            }
        }
        i
    }

    fn ahead(&self, word: bool) -> usize {
        let n = self.chars.len();
        let mut i = (self.caret + 1).min(n);
        if word {
            i = self.caret;
            while i < n && self.blank(i) {
                i += 1;
            }
            while i < n && !self.blank(i) {
                i += 1;
            }
        }
        i
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(s: &str) -> Field {
        let mut f = Field::default();
        f.insert(s);
        f
    }

    #[test]
    fn typing_goes_in_at_the_caret() {
        let mut f = typed("kalkltor");
        f.left(false, false);
        f.left(false, false);
        f.left(false, false);
        f.insert("u");
        f.insert("la");
        assert_eq!((f.text(), f.caret()), ("kalklulator", 8));
        f.end(false);
        assert_eq!(f.caret(), 11);
        f.home(false);
        f.insert("\u{1F600}");
        assert_eq!(f.caret(), 1);
    }

    #[test]
    fn pasted_lines_become_one_line() {
        assert_eq!(typed("satu\r\ndua\ttiga\u{7}").text(), "satu dua tiga");
    }

    #[test]
    fn backspace_and_delete_work_on_both_sides() {
        let mut f = typed("abcd");
        f.left(false, false);
        assert!(f.backspace(false));
        assert_eq!((f.text(), f.caret()), ("abd", 2));
        assert!(f.delete(false));
        assert_eq!(f.text(), "ab");
        assert!(!f.delete(false));
        f.home(false);
        assert!(!f.backspace(false));
    }

    #[test]
    fn word_moves_jump_over_whole_words() {
        let mut f = typed("buka  pengaturan suara");
        f.left(true, false);
        assert_eq!(f.caret(), 17);
        f.left(true, false);
        assert_eq!(f.caret(), 6);
        f.right(true, false);
        assert_eq!(f.caret(), 16);
        f.end(false);
        assert!(f.backspace(true));
        assert_eq!(f.text(), "buka  pengaturan ");
        f.home(false);
        assert!(f.delete(true));
        assert_eq!(f.text(), "  pengaturan ");
    }

    #[test]
    fn selection_is_replaced_and_collapses_like_a_mac_field() {
        let mut f = typed("halo dunia");
        f.select_all();
        assert_eq!(f.selection(), Some((0, 10)));
        assert_eq!(f.selected(), "halo dunia");
        f.insert("x");
        assert_eq!((f.text(), f.selection()), ("x", None));
        let mut f = typed("halo dunia");
        f.left(true, true);
        assert_eq!(f.selected(), "dunia");
        f.left(false, false);
        assert_eq!((f.caret(), f.selection()), (5, None));
        f.place(0, false);
        f.place(4, true);
        assert_eq!(f.selected(), "halo");
        assert!(f.backspace(false));
        assert_eq!(f.text(), " dunia");
        f.place(99, false);
        assert_eq!(f.caret(), 6);
    }

    #[test]
    fn clearing_resets_everything() {
        let mut f = typed("abc");
        f.select_all();
        f.clear();
        assert_eq!(f, Field::default());
        f.set("baru");
        assert_eq!((f.text(), f.caret(), f.is_empty()), ("baru", 4, false));
    }
}
