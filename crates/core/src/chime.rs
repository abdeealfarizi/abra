pub const RATE: u32 = 44_100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chime {
    Shutter,
    Pop,
    Trash,
    Poof,
    Power,
    Bell,
    Hello,
}

impl Chime {
    pub const ALL: [Chime; 7] = [Chime::Shutter, Chime::Pop, Chime::Trash, Chime::Poof, Chime::Power, Chime::Bell, Chime::Hello];

    fn peak(self) -> f32 {
        match self {
            Chime::Shutter => 0.42,
            Chime::Pop => 0.22,
            Chime::Trash => 0.32,
            Chime::Poof => 0.24,
            Chime::Power => 0.26,
            Chime::Bell => 0.3,
            Chime::Hello => 0.26,
        }
    }

    fn seconds(self) -> f32 {
        match self {
            Chime::Shutter => 0.16,
            Chime::Pop => 0.09,
            Chime::Trash => 0.5,
            Chime::Poof => 0.32,
            Chime::Power => 1.1,
            Chime::Bell => 1.5,
            Chime::Hello => 2.4,
        }
    }
}

struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

fn hiss(seed: u32, n: usize, low: impl Fn(f32) -> f32, high: f32) -> Vec<f32> {
    let mut noise = Noise(seed);
    let (mut a, mut b) = (0.0f32, 0.0f32);
    let pole = |hz: f32| 1.0 - (-std::f32::consts::TAU * hz / RATE as f32).exp();
    (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            a += (noise.next() - a) * pole(low(t));
            b += (a - b) * pole(high);
            a - b
        })
        .collect()
}

fn decay(t: f32, start: f32, attack: f32, fall: f32) -> f32 {
    let t = t - start;
    if t < 0.0 {
        return 0.0;
    }
    (t / attack).min(1.0) * (-t / fall).exp()
}

fn tone(hz: f32, t: f32) -> f32 {
    (std::f32::consts::TAU * hz * t).sin()
}

fn strike(hz: f32, t: f32, start: f32, fall: f32) -> f32 {
    let at = t - start;
    tone(hz, at) * decay(t, start, 0.004, fall) + tone(hz * 2.0, at) * 0.32 * decay(t, start, 0.003, fall * 0.55) + tone(hz * 3.01, at) * 0.1 * decay(t, start, 0.002, fall * 0.3)
}

pub fn samples(kind: Chime) -> Vec<f32> {
    let n = (kind.seconds() * RATE as f32) as usize;
    let time = |i: usize| i as f32 / RATE as f32;
    let mut out: Vec<f32> = match kind {
        Chime::Shutter => {
            let click = hiss(0x51A7, n, |_| 7800.0, 900.0);
            (0..n)
                .map(|i| {
                    let t = time(i);
                    click[i] * (decay(t, 0.0, 0.0006, 0.007) + 0.75 * decay(t, 0.052, 0.0008, 0.011)) + 0.22 * tone(170.0, t) * decay(t, 0.052, 0.001, 0.014)
                })
                .collect()
        }
        Chime::Pop => (0..n)
            .map(|i| {
                let t = time(i);
                (tone(660.0 - 900.0 * t, t) + 0.25 * tone(1320.0, t)) * decay(t, 0.0, 0.0015, 0.016)
            })
            .collect(),
        Chime::Trash => {
            let paper = hiss(0x7A31, n, |t| 6200.0 - 5200.0 * t, 1100.0);
            let mut dice = Noise(0x9E37);
            let grains: Vec<(f32, f32, f32)> = (0..30).map(|_| ((dice.next() * 0.5 + 0.5) * 0.36, 0.004 + (dice.next() * 0.5 + 0.5) * 0.016, 0.4 + (dice.next() * 0.5 + 0.5) * 0.6)).collect();
            (0..n)
                .map(|i| {
                    let t = time(i);
                    paper[i] * grains.iter().map(|g| g.2 * decay(t, g.0, 0.001, g.1)).sum::<f32>() * (1.0 - t * 1.4).max(0.0)
                })
                .collect()
        }
        Chime::Poof => {
            let air = hiss(0x2B5D, n, |t| 3600.0 * (-t / 0.09).exp() + 260.0, 120.0);
            (0..n).map(|i| air[i] * decay(time(i), 0.0, 0.018, 0.075)).collect()
        }
        Chime::Power => (0..n).map(|i| strike(783.99, time(i), 0.0, 0.2) + 0.9 * strike(1174.66, time(i), 0.12, 0.3)).collect(),
        Chime::Bell => (0..n).map(|i| [0.0, 0.24, 0.48].iter().map(|s| strike(880.0, time(i), *s, 0.24) + 0.6 * strike(1318.5, time(i), *s, 0.2)).sum()).collect(),
        Chime::Hello => {
            let chord = [(146.83, 0.0), (220.0, 0.03), (293.66, 0.07), (369.99, 0.12), (554.37, 0.18)];
            (0..n)
                .map(|i| {
                    let t = time(i);
                    chord.iter().map(|(hz, s)| (tone(*hz, (t - s).max(0.0)) + 0.18 * tone(hz * 2.0, (t - s).max(0.0))) * decay(t, *s, 0.07, 0.62)).sum()
                })
                .collect()
        }
    };
    let loud = out.iter().fold(1e-6f32, |m, v| m.max(v.abs()));
    let tail = (RATE as usize / 100).min(n);
    for (i, v) in out.iter_mut().enumerate() {
        *v *= kind.peak() / loud * ((n - i) as f32 / tail as f32).min(1.0);
    }
    out
}

pub fn wav(kind: Chime) -> Vec<u8> {
    let pcm = samples(kind);
    let bytes = pcm.len() as u32 * 2;
    let mut v = Vec::with_capacity(44 + bytes as usize);
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&(36 + bytes).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&RATE.to_le_bytes());
    v.extend_from_slice(&(RATE * 2).to_le_bytes());
    v.extend_from_slice(&2u16.to_le_bytes());
    v.extend_from_slice(&16u16.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&bytes.to_le_bytes());
    for s in pcm {
        v.extend_from_slice(&((s * 32_767.0) as i16).to_le_bytes());
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_is_audible_gentle_and_ends_quietly() {
        for k in Chime::ALL {
            let s = samples(k);
            let loud = s.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!(s.iter().all(|v| v.is_finite()), "{k:?} rusak");
            assert!((0.15..=0.45).contains(&loud), "{k:?} puncak {loud}");
            assert!(s[0].abs() < 0.12, "{k:?} mulai dengan letupan {}", s[0]);
            assert!(s[s.len() - 1].abs() < 0.005, "{k:?} berhenti mendadak");
            let mean = s.iter().sum::<f32>() / s.len() as f32;
            assert!(mean.abs() < 0.01, "{k:?} tidak seimbang {mean}");
        }
    }

    #[test]
    fn feedback_sounds_are_short() {
        assert!(samples(Chime::Pop).len() < RATE as usize / 10);
        assert!(samples(Chime::Shutter).len() < RATE as usize / 5);
    }

    #[test]
    fn wav_header_matches_the_data() {
        let v = wav(Chime::Pop);
        assert_eq!(&v[0..4], b"RIFF");
        assert_eq!(&v[8..16], b"WAVEfmt ");
        assert_eq!(u32::from_le_bytes([v[4], v[5], v[6], v[7]]) as usize + 8, v.len());
        assert_eq!(u32::from_le_bytes([v[40], v[41], v[42], v[43]]) as usize + 44, v.len());
    }
}
