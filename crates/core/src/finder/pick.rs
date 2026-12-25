#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pick {
    set: Vec<usize>,
    anchor: Option<usize>,
    lead: Option<usize>,
}

impl Pick {
    pub fn items(&self) -> Vec<usize> {
        self.set.clone()
    }

    pub fn len(&self) -> usize {
        self.set.len()
    }

    pub fn is_empty(&self) -> bool {
        self.set.is_empty()
    }

    pub fn has(&self, i: usize) -> bool {
        self.set.binary_search(&i).is_ok()
    }

    pub fn lead(&self) -> Option<usize> {
        self.lead
    }

    pub fn clear(&mut self) {
        *self = Pick::default();
    }

    pub fn click(&mut self, i: usize) {
        *self = Pick { set: vec![i], anchor: Some(i), lead: Some(i) };
    }

    pub fn toggle(&mut self, i: usize) {
        match self.set.binary_search(&i) {
            Ok(at) => {
                self.set.remove(at);
            }
            Err(at) => self.set.insert(at, i),
        }
        (self.anchor, self.lead) = (Some(i), Some(i));
    }

    pub fn extend(&mut self, i: usize) {
        let from = self.anchor.unwrap_or(i);
        self.set = (from.min(i)..=from.max(i)).collect();
        (self.anchor, self.lead) = (Some(from), Some(i));
    }

    pub fn all(&mut self, n: usize) {
        self.set = (0..n).collect();
        self.lead = self.lead.filter(|l| *l < n).or(n.checked_sub(1));
        self.anchor = self.anchor.filter(|a| *a < n).or(self.lead);
    }

    pub fn band(&mut self, before: &Pick, caught: &[usize], flip: bool) {
        let mut set = caught.to_vec();
        if flip {
            set.retain(|i| !before.has(*i));
            set.extend(before.set.iter().filter(|i| !caught.contains(i)));
        }
        set.sort_unstable();
        self.lead = caught.last().copied().or(before.lead);
        self.anchor = set.first().copied();
        self.set = set;
    }

    pub fn remap(&mut self, to: impl Fn(usize) -> Option<usize>) {
        let mut set: Vec<usize> = self.set.iter().filter_map(|i| to(*i)).collect();
        set.sort_unstable();
        let keep = |i: Option<usize>| i.and_then(&to).filter(|i| set.binary_search(i).is_ok());
        let (anchor, lead) = (keep(self.anchor), keep(self.lead));
        self.anchor = anchor.or(set.first().copied());
        self.lead = lead.or(set.last().copied());
        self.set = set;
    }
}
