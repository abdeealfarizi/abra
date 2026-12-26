pub const MAX_SECONDS: i64 = 180 * 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Running,
    Paused,
    Finished,
}

#[derive(Clone, Copy, Debug)]
pub struct Timer {
    pub duration: i64,
    remaining_ms: i64,
    deadline_ms: i64,
    pub phase: Phase,
}

impl Timer {
    pub fn new(duration_secs: i64) -> Timer {
        let d = duration_secs.clamp(1, MAX_SECONDS);
        Timer { duration: d, remaining_ms: d * 1000, deadline_ms: 0, phase: Phase::Idle }
    }

    pub fn set_duration(&mut self, secs: i64) {
        *self = Timer::new(secs);
    }

    pub fn adjust(&mut self, delta_secs: i64) {
        if matches!(self.phase, Phase::Idle | Phase::Finished) {
            self.set_duration(self.duration + delta_secs);
        }
    }

    pub fn extend(&mut self, secs: i64, now_ms: i64) {
        let left = (self.remaining_ms(now_ms) + secs * 1000).clamp(0, MAX_SECONDS * 1000);
        self.duration = (self.duration + secs).clamp(1, MAX_SECONDS);
        self.remaining_ms = left;
        self.deadline_ms = now_ms + left;
    }

    pub fn dialed(&mut self, minutes: i64, now_ms: i64) {
        let going = matches!(self.phase, Phase::Running | Phase::Paused);
        *self = Timer::new(minutes.max(1) * 60);
        if going {
            self.start(now_ms);
            self.pause(now_ms);
        }
    }

    pub fn nudge(&mut self, minutes: i64, now_ms: i64) {
        if matches!(self.phase, Phase::Idle | Phase::Finished) {
            let whole = if minutes < 0 { (self.duration + 59) / 60 } else { self.duration / 60 };
            self.set_duration((whole + minutes).max(1) * 60);
        } else if self.remaining_secs(now_ms) + minutes * 60 >= 60 {
            self.extend(minutes * 60, now_ms);
        }
    }

    pub fn start(&mut self, now_ms: i64) {
        match self.phase {
            Phase::Finished => *self = Timer::new(self.duration),
            Phase::Running => return,
            _ => {}
        }
        self.deadline_ms = now_ms + self.remaining_ms;
        self.phase = Phase::Running;
    }

    pub fn pause(&mut self, now_ms: i64) {
        if self.phase == Phase::Running {
            self.remaining_ms = (self.deadline_ms - now_ms).max(0);
            self.phase = Phase::Paused;
        }
    }

    pub fn reset(&mut self) {
        *self = Timer::new(self.duration);
    }

    pub fn tick(&mut self, now_ms: i64) -> bool {
        if self.phase == Phase::Running && now_ms >= self.deadline_ms {
            self.remaining_ms = 0;
            self.phase = Phase::Finished;
            return true;
        }
        false
    }

    pub fn restore(duration_secs: i64, remaining_ms: i64, running: bool, now_ms: i64) -> Timer {
        let mut t = Timer::new(duration_secs);
        let left = remaining_ms.clamp(0, t.duration * 1000);
        if left == 0 {
            return t;
        }
        t.remaining_ms = left;
        t.phase = Phase::Paused;
        if running {
            t.start(now_ms);
        }
        t
    }

    pub fn remaining_ms(&self, now_ms: i64) -> i64 {
        if self.phase == Phase::Running {
            (self.deadline_ms - now_ms).max(0)
        } else {
            self.remaining_ms
        }
    }

    pub fn remaining_secs(&self, now_ms: i64) -> i64 {
        let ms = if self.phase == Phase::Running { (self.deadline_ms - now_ms).max(0) } else { self.remaining_ms };
        (ms + 999) / 1000
    }
}

pub fn format_mmss(secs: i64) -> String {
    let s = secs.max(0);
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_down_and_finishes_once() {
        let mut t = Timer::new(10);
        t.start(1000);
        assert_eq!(t.remaining_secs(1000), 10);
        assert_eq!(t.remaining_secs(5500), 6);
        assert!(!t.tick(10_999));
        assert!(t.tick(11_000));
        assert!(!t.tick(12_000), "selesai hanya dilaporkan sekali");
        assert_eq!(t.phase, Phase::Finished);
        assert_eq!(t.remaining_secs(99_999), 0);
    }

    #[test]
    fn pause_keeps_remaining_and_resume_continues() {
        let mut t = Timer::new(60);
        t.start(0);
        t.pause(20_000);
        assert_eq!(t.remaining_secs(50_000), 40);
        t.start(50_000);
        assert_eq!(t.remaining_secs(60_000), 30);
    }

    #[test]
    fn start_after_finish_restarts_from_chosen_duration() {
        let mut t = Timer::new(5);
        t.start(0);
        t.tick(5000);
        t.start(9000);
        assert_eq!(t.phase, Phase::Running);
        assert_eq!(t.remaining_secs(9000), 5);
    }

    #[test]
    fn duration_is_clamped_and_adjust_only_when_not_running() {
        assert_eq!(Timer::new(10_000_000).duration, MAX_SECONDS);
        assert_eq!(Timer::new(-5).duration, 1);
        let mut t = Timer::new(300);
        t.adjust(60);
        assert_eq!(t.duration, 360);
        t.start(0);
        t.adjust(60);
        assert_eq!(t.duration, 360, "tidak boleh berubah saat berjalan");
    }

    #[test]
    fn five_more_minutes_work_while_running_and_paused() {
        let mut t = Timer::new(60);
        t.start(0);
        t.extend(300, 20_000);
        assert_eq!((t.remaining_secs(20_000), t.duration, t.phase), (340, 360, Phase::Running));
        assert!(!t.tick(60_000));
        t.pause(20_000);
        t.extend(300, 90_000);
        assert_eq!((t.remaining_secs(95_000), t.phase), (640, Phase::Paused));
        t.extend(MAX_SECONDS, 95_000);
        assert_eq!((t.remaining_secs(95_000), t.duration), (MAX_SECONDS, MAX_SECONDS));
    }

    #[test]
    fn formatting() {
        assert_eq!(format_mmss(65), "01:05");
        assert_eq!(format_mmss(3725), "1:02:05");
        assert_eq!(format_mmss(-3), "00:00");
    }

    #[test]
    fn restore_keeps_progress_and_running_state() {
        let t = Timer::restore(1500, 600_000, true, 1_000);
        assert_eq!(t.phase, Phase::Running);
        assert_eq!(t.remaining_secs(61_000), 540);
        let p = Timer::restore(1500, 90_000, false, 0);
        assert_eq!((p.phase, p.remaining_ms(5_000)), (Phase::Paused, 90_000));
        assert_eq!(Timer::restore(1500, 0, true, 0).phase, Phase::Idle);
        assert_eq!(Timer::restore(60, 999_999, false, 0).remaining_ms(0), 60_000);
    }

    #[test]
    fn turning_the_dial_stops_a_running_timer_at_the_new_minutes() {
        let mut t = Timer::new(1500);
        t.start(0);
        t.dialed(40, 60_000);
        assert_eq!((t.phase, t.duration, t.remaining_secs(60_000)), (Phase::Paused, 2400, 2400));
        let mut idle = Timer::new(1500);
        idle.dialed(10, 0);
        assert_eq!((idle.phase, idle.remaining_secs(0)), (Phase::Idle, 600));
    }

    #[test]
    fn arrows_move_the_time_by_a_minute_and_never_end_it() {
        let mut t = Timer::new(1500);
        t.nudge(1, 0);
        assert_eq!((t.phase, t.duration), (Phase::Idle, 1560));
        t.start(0);
        t.nudge(-1, 0);
        assert_eq!((t.phase, t.remaining_secs(0)), (Phase::Running, 1500));
        t.nudge(-1, 1_470_000);
        assert_eq!((t.phase, t.remaining_secs(1_470_000)), (Phase::Running, 30));
        let mut small = Timer::new(60);
        small.nudge(-1, 0);
        assert_eq!(small.duration, 60);
        let mut odd = Timer::new(90);
        odd.nudge(1, 0);
        assert_eq!(odd.duration, 120);
    }
}
