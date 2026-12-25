use super::{APPS, COMPUTER, NETWORK, RECENTS, TRASH};

#[derive(Clone, Debug)]
pub struct Trail {
    steps: Vec<String>,
    at: usize,
}

impl Trail {
    pub fn new(place: &str) -> Trail {
        Trail { steps: vec![place.to_string()], at: 0 }
    }

    pub fn here(&self) -> &str {
        self.steps.get(self.at).map_or("", String::as_str)
    }

    pub fn go(&mut self, place: &str) {
        if self.here() == place {
            return;
        }
        self.steps.truncate(self.at + 1);
        self.steps.push(place.to_string());
        self.at = self.steps.len() - 1;
    }

    pub fn can_back(&self) -> bool {
        self.at > 0
    }

    pub fn can_forward(&self) -> bool {
        self.at + 1 < self.steps.len()
    }

    pub fn back(&mut self) -> bool {
        let ok = self.can_back();
        self.at -= usize::from(ok);
        ok
    }

    pub fn forward(&mut self) -> bool {
        let ok = self.can_forward();
        self.at += usize::from(ok);
        ok
    }
}

pub fn is_virtual(place: &str) -> bool {
    [RECENTS, APPS, TRASH, COMPUTER, NETWORK].contains(&place)
}

pub fn parent(path: &str) -> Option<String> {
    if is_virtual(path) {
        return None;
    }
    let bare = path.trim_end_matches('\\');
    if bare.len() == 2 && bare.ends_with(':') {
        return Some(COMPUTER.to_string());
    }
    if let Some(net) = bare.strip_prefix("\\\\") {
        if net.matches('\\').count() < 2 {
            return None;
        }
    }
    let cut = bare.rfind('\\')?;
    let up = &bare[..cut];
    Some(if up.ends_with(':') { format!("{up}\\") } else { up.to_string() })
}

pub fn leaf(path: &str) -> &str {
    let bare = path.trim_end_matches('\\');
    bare.rsplit('\\').next().unwrap_or(bare)
}

pub fn crumbs(path: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut at = Some(path.to_string());
    while let Some(p) = at.filter(|p| !is_virtual(p)) {
        out.push((leaf(&p).to_string(), p.clone()));
        at = parent(&p);
    }
    out.reverse();
    out
}

pub fn within(root: &str, place: &str) -> bool {
    let bare = |s: &str| s.trim_end_matches('\\').to_lowercase();
    let (root, place) = (bare(root), bare(place));
    !root.is_empty() && place.strip_prefix(&root).is_some_and(|rest| rest.is_empty() || rest.starts_with('\\'))
}
