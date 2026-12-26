use super::scene::Scene;

pub type Trio = [[u8; 3]; 3];

pub const NEUTRAL: [u8; 3] = [96, 96, 104];

pub fn shades(rgb: [u8; 3]) -> Trio {
    let dark = rgb.map(|c| (c as f32 * 0.55) as u8);
    let light = rgb.map(|c| (c as f32 + (255.0 - c as f32) * 0.35) as u8);
    [rgb, dark, light]
}

pub fn of(scene: Scene) -> Trio {
    match scene {
        Scene::Music | Scene::Messages => shades(NEUTRAL),
        Scene::Focus => [[0xc2, 0x6a, 0x00], [0x8a, 0x3b, 0x00], [0xff, 0x9f, 0x0a]],
        Scene::Tasks => [[0xa8, 0x36, 0x56], [0x6d, 0x23, 0x40], [0xff, 0x64, 0x82]],
        Scene::Shelf => [[0x13, 0x7c, 0x92], [0x0e, 0x4d, 0x66], [0x40, 0xc8, 0xe0]],
        Scene::Download => [[0x0b, 0x3f, 0x7d], [0x0a, 0x2c, 0x5c], [0x0a, 0x84, 0xff]],
        Scene::Meeting => [[0x17, 0x80, 0x3a], [0x0d, 0x4a, 0x2a], [0x30, 0xd1, 0x58]],
    }
}

pub fn disc(n: u32) -> Vec<u8> {
    let half = n as f32 / 2.0;
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = ((x as f32 + 0.5) / half - 1.0, (y as f32 + 0.5) / half - 1.0);
            let a = ((1.0 - (dx * dx + dy * dy).min(1.0)).powi(2) * 255.0) as u8;
            out.extend_from_slice(&[a; 4]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_scene_has_its_own_light() {
        assert_eq!((of(Scene::Focus)[0], of(Scene::Download)[2], of(Scene::Meeting)[2]), ([0xc2, 0x6a, 0x00], [0x0a, 0x84, 0xff], [0x30, 0xd1, 0x58]));
        assert_eq!((of(Scene::Tasks)[2], of(Scene::Shelf)[2]), ([0xff, 0x64, 0x82], [0x40, 0xc8, 0xe0]));
        assert_eq!((of(Scene::Music), of(Scene::Messages)), (shades(NEUTRAL), shades(NEUTRAL)));
    }

    #[test]
    fn one_colour_becomes_a_dark_and_a_light_companion() {
        let [base, dark, light] = shades([200, 100, 50]);
        assert_eq!(base, [200, 100, 50]);
        assert!(dark.iter().zip(base).all(|(d, b)| *d < b) && light.iter().zip(base).all(|(l, b)| *l > b));
    }

    #[test]
    fn the_light_fades_out_before_its_edge() {
        let d = disc(64);
        let at = |x: usize, y: usize| d[(y * 64 + x) * 4 + 3];
        assert_eq!((at(0, 0), at(63, 32)), (0, 0));
        assert!(at(32, 32) > 250 && at(48, 32) < at(40, 32));
        assert!(d.as_chunks::<4>().0.iter().all(|p| p[0] == p[3] && p[1] == p[3] && p[2] == p[3]));
        assert!(disc(0).is_empty());
    }
}
