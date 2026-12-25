use super::Entry;
use crate::fileinfo;
use std::cmp::Ordering;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Key {
    #[default]
    Name,
    Kind,
    Changed,
    Size,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Order {
    pub key: Key,
    pub down: bool,
}

impl Order {
    pub fn chosen(self, key: Key) -> Order {
        Order { key, down: if key == self.key { !self.down } else { matches!(key, Key::Changed | Key::Size) } }
    }
}

fn digits(b: &[u8]) -> &[u8] {
    let end = b.iter().position(|c| !c.is_ascii_digit()).unwrap_or(b.len());
    &b[..end]
}

fn number(a: &[u8], b: &[u8]) -> Ordering {
    let bare = |s: &[u8]| s.iter().position(|c| *c != b'0').unwrap_or(s.len());
    let (a, b) = (&a[bare(a)..], &b[bare(b)..]);
    a.len().cmp(&b.len()).then_with(|| a.cmp(b))
}

fn folded(a: &[u8], b: &[u8]) -> Ordering {
    let (mut a, mut b) = (a, b);
    while let (Some(x), Some(y)) = (a.first(), b.first()) {
        if x.is_ascii_digit() && y.is_ascii_digit() {
            let (m, n) = (digits(a), digits(b));
            match number(m, n) {
                Ordering::Equal => (a, b) = (&a[m.len()..], &b[n.len()..]),
                other => return other,
            }
        } else if x == y {
            (a, b) = (&a[1..], &b[1..]);
        } else {
            return x.cmp(y);
        }
    }
    a.len().cmp(&b.len())
}

pub fn natural(a: &str, b: &str) -> Ordering {
    folded(a.to_lowercase().as_bytes(), b.to_lowercase().as_bytes()).then_with(|| a.cmp(b))
}

pub fn sort(all: &mut [Entry], order: Order) {
    all.sort_by_cached_key(|e| Ranked { low: e.name.to_lowercase(), kind: if order.key == Key::Kind { fileinfo::kind(&e.name, e.dir) } else { "" }, e: e.clone(), order });
}

struct Ranked {
    low: String,
    kind: &'static str,
    e: Entry,
    order: Order,
}

impl Ranked {
    fn rank(&self, o: &Ranked) -> Ordering {
        let name = || folded(self.low.as_bytes(), o.low.as_bytes()).then_with(|| self.e.name.cmp(&o.e.name));
        let main = match self.order.key {
            Key::Name => name(),
            Key::Kind => self.kind.cmp(o.kind),
            Key::Changed => self.e.changed.cmp(&o.e.changed),
            Key::Size => (!self.e.dir).cmp(&!o.e.dir).then(self.e.size.cmp(&o.e.size)),
        };
        let main = if self.order.down { main.reverse() } else { main };
        main.then_with(name)
    }
}

impl PartialEq for Ranked {
    fn eq(&self, o: &Self) -> bool {
        self.rank(o) == Ordering::Equal
    }
}

impl Eq for Ranked {}

impl PartialOrd for Ranked {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

impl Ord for Ranked {
    fn cmp(&self, o: &Self) -> Ordering {
        self.rank(o)
    }
}

pub fn find(all: &[&Entry], typed: &str) -> Option<usize> {
    let typed = typed.to_lowercase();
    let starts = all.iter().position(|e| e.name.to_lowercase().starts_with(&typed));
    let after = || {
        let mut best: Option<usize> = None;
        for (i, e) in all.iter().enumerate() {
            if natural(&e.name, &typed) != Ordering::Less && best.is_none_or(|b| natural(&e.name, &all[b].name) == Ordering::Less) {
                best = Some(i);
            }
        }
        best
    };
    starts.or_else(after).or(all.len().checked_sub(1))
}
