const DOTS: &str = "\u{2026}";

fn clings(c: char) -> bool {
    matches!(c, '\u{200D}' | '\u{FE00}'..='\u{FE0F}' | '\u{0300}'..='\u{036F}' | '\u{20D0}'..='\u{20FF}' | '\u{1F3FB}'..='\u{1F3FF}')
}

fn clusters(s: &str) -> Vec<&str> {
    let mut cuts = Vec::new();
    let mut joined = false;
    for (at, c) in s.char_indices() {
        if at > 0 && !joined && !clings(c) {
            cuts.push(at);
        }
        joined = c == '\u{200D}';
    }
    cuts.push(s.len());
    let mut from = 0;
    cuts.into_iter().map(|to| &s[std::mem::replace(&mut from, to)..to]).collect()
}

fn most(n: usize, fits: impl Fn(usize) -> bool) -> usize {
    let (mut low, mut high) = (0, n);
    while low < high {
        let mid = (low + high).div_ceil(2);
        if fits(mid) {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    low
}

pub fn middle(name: &str, measure: &dyn Fn(&str) -> f32, room: f32) -> String {
    if measure(name) <= room {
        return name.to_string();
    }
    let all = clusters(name);
    let cut = |keep: usize| {
        let (head, tail) = (keep.div_ceil(2), keep / 2);
        format!("{}{DOTS}{}", all[..head].concat().trim_end(), all[all.len() - tail..].concat().trim_start())
    };
    cut(most(all.len().saturating_sub(1), |k| measure(&cut(k)) <= room))
}

pub fn shares(wide: &[f32], room: f32) -> Vec<f32> {
    let Some((last, others)) = wide.split_last() else { return Vec::new() };
    let last = last.min(room);
    let mut left = (room - last).max(0.0);
    let mut order: Vec<usize> = (0..others.len()).collect();
    order.sort_by(|a, b| others[*a].total_cmp(&others[*b]));
    let mut out = vec![0.0; others.len()];
    for (done, i) in order.into_iter().enumerate() {
        let given = others[i].min(left / (others.len() - done) as f32);
        out[i] = given;
        left -= given;
    }
    out.push(last);
    out
}

pub fn wrap(name: &str, measure: &dyn Fn(&str) -> f32, room: f32) -> Vec<String> {
    if measure(name) <= room {
        return vec![name.to_string()];
    }
    let all = clusters(name);
    let fit = most(all.len(), |k| measure(all[..k].concat().trim_end()) <= room).max(1);
    let at = (1..=fit).rev().find(|k| matches!(all[k - 1], " " | "-")).unwrap_or(fit);
    let rest = all[at..].concat();
    vec![all[..at].concat().trim_end().to_string(), middle(rest.trim_start(), measure, room)]
}
