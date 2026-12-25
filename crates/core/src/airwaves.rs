pub const RESCAN_MS: u64 = 10_000;
pub const SETTLE_MS: u64 = 200;
pub const SCAN_LIMIT_MS: u64 = 4_000;
pub const LINK_MS: u64 = 15_000;

const ACM: u32 = 8;
const MSM: u32 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pulse {
    Link,
    List,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    Link,
    Read,
    Scan,
}

pub fn wlan_pulse(source: u32, code: u32) -> Option<Pulse> {
    match (source, code) {
        (ACM, 7 | 13 | 14 | 15 | 18 | 19 | 26) => Some(Pulse::List),
        (ACM, 10 | 11 | 21) | (MSM, 4 | 6 | 7 | 8 | 10) => Some(Pulse::Link),
        _ => None,
    }
}

fn sooner(at: Option<u64>, other: u64) -> Option<u64> {
    Some(at.map_or(other, |a| a.min(other)))
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Pace {
    link_at: Option<u64>,
    read_at: Option<u64>,
    scan_at: Option<u64>,
    open: bool,
}

impl Pace {
    pub fn new(now: u64) -> Pace {
        Pace { link_at: Some(now), ..Pace::default() }
    }

    pub fn open(&mut self, now: u64) {
        self.open = true;
        self.read_at = Some(now);
        self.scan_at = Some(now);
    }

    pub fn close(&mut self) {
        self.open = false;
        self.read_at = None;
        self.scan_at = None;
    }

    pub fn pulse(&mut self, p: Pulse, now: u64) {
        if p == Pulse::Link {
            self.link_at = sooner(self.link_at, now + SETTLE_MS);
        }
        if self.open {
            self.read_at = sooner(self.read_at, now + SETTLE_MS);
        }
    }

    pub fn due(&mut self, now: u64) -> Option<Task> {
        let ready = |at: Option<u64>| at.is_some_and(|t| t <= now);
        if ready(self.link_at) {
            self.link_at = Some(now + LINK_MS);
            return Some(Task::Link);
        }
        if ready(self.read_at) {
            self.read_at = None;
            return Some(Task::Read);
        }
        if ready(self.scan_at) {
            self.scan_at = Some(now + RESCAN_MS);
            self.read_at = sooner(self.read_at, now + SCAN_LIMIT_MS);
            return Some(Task::Scan);
        }
        None
    }

    pub fn wait(&self, now: u64) -> u64 {
        let next = [self.link_at, self.read_at, self.scan_at].into_iter().flatten().min().unwrap_or(now + LINK_MS);
        next.saturating_sub(now)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Alarms(Vec<u64>);

impl Alarms {
    pub fn set(&mut self, at: u64) {
        self.0.push(at);
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn due(&mut self, now: u64) -> bool {
        let before = self.0.len();
        self.0.retain(|at| *at > now);
        self.0.len() < before
    }

    pub fn wait(&self, now: u64) -> Option<u64> {
        self.0.iter().min().map(|at| at.saturating_sub(now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drain(p: &mut Pace, now: u64) -> Vec<Task> {
        let mut out = Vec::new();
        while let Some(t) = p.due(now) {
            out.push(t);
            assert!(out.len() < 10, "tidak pernah selesai: {out:?}");
        }
        out
    }

    #[test]
    fn wlan_codes_tell_the_link_from_the_list() {
        for code in [7, 13, 14, 15, 18, 19, 26] {
            assert_eq!(wlan_pulse(ACM, code), Some(Pulse::List), "acm {code}");
        }
        for code in [10, 11, 21] {
            assert_eq!(wlan_pulse(ACM, code), Some(Pulse::Link), "acm {code}");
        }
        for code in [4, 6, 7, 8, 10] {
            assert_eq!(wlan_pulse(MSM, code), Some(Pulse::Link), "msm {code}");
        }
        assert_eq!(wlan_pulse(ACM, 3), None);
        assert_eq!(wlan_pulse(MSM, 1), None);
        assert_eq!(wlan_pulse(4, 7), None);
    }

    #[test]
    fn opening_reads_at_once_then_scans() {
        let mut p = Pace::new(0);
        drain(&mut p, 0);
        p.open(1_000);
        assert_eq!(drain(&mut p, 1_000), [Task::Read, Task::Scan]);
        assert_eq!(p.wait(1_000), SCAN_LIMIT_MS);
        assert_eq!(drain(&mut p, 1_000 + SCAN_LIMIT_MS), [Task::Read]);
    }

    #[test]
    fn a_finished_scan_is_read_once_after_the_burst_settles() {
        let mut p = Pace::new(0);
        drain(&mut p, 0);
        p.open(0);
        drain(&mut p, 0);
        p.pulse(Pulse::List, 900);
        p.pulse(Pulse::List, 950);
        assert_eq!(drain(&mut p, 1_000), []);
        assert_eq!(drain(&mut p, 900 + SETTLE_MS), [Task::Read]);
        assert_eq!(drain(&mut p, SCAN_LIMIT_MS), [], "batas waktu tidak membaca dua kali");
    }

    #[test]
    fn an_open_list_keeps_scanning_and_a_closed_one_stops() {
        let mut p = Pace::new(0);
        p.open(0);
        drain(&mut p, 0);
        assert!(drain(&mut p, RESCAN_MS).contains(&Task::Scan));
        p.close();
        p.pulse(Pulse::List, RESCAN_MS + 10);
        let later = drain(&mut p, 10 * RESCAN_MS);
        assert!(!later.contains(&Task::Scan) && !later.contains(&Task::Read), "{later:?}");
    }

    #[test]
    fn the_link_is_followed_even_when_nothing_is_open() {
        let mut p = Pace::new(0);
        assert_eq!(drain(&mut p, 0), [Task::Link]);
        assert_eq!(p.wait(0), LINK_MS);
        p.pulse(Pulse::Link, 500);
        assert_eq!(p.wait(500), SETTLE_MS);
        assert_eq!(drain(&mut p, 500 + SETTLE_MS), [Task::Link]);
        assert_eq!(drain(&mut p, 600 + SETTLE_MS + LINK_MS), [Task::Link]);
    }

    #[test]
    fn a_link_change_also_refreshes_an_open_list() {
        let mut p = Pace::new(0);
        p.open(0);
        drain(&mut p, 0);
        p.pulse(Pulse::Link, 100);
        assert_eq!(drain(&mut p, 100 + SETTLE_MS), [Task::Link, Task::Read]);
    }

    #[test]
    fn alarms_ring_once_each_and_tell_how_long_to_sleep() {
        let mut a = Alarms::default();
        assert_eq!(a.wait(0), None);
        a.set(700);
        a.set(250);
        assert_eq!(a.wait(100), Some(150));
        assert!(!a.due(249));
        assert!(a.due(250) && !a.due(251));
        assert_eq!(a.wait(900), Some(0));
        a.set(800);
        assert!(a.due(900) && !a.due(900), "alarm yang lewat bersamaan hanya berbunyi sekali");
        a.set(1_000);
        a.clear();
        assert_eq!(a.wait(0), None);
    }
}
