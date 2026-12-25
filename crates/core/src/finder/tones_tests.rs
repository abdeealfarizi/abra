use super::tones::Tones;

const BLUE: [u8; 3] = [0, 122, 255];

fn near(a: [u8; 3], b: [u8; 3], room: i32) -> bool {
    a.iter().zip(b).all(|(x, y)| (*x as i32 - y as i32).abs() <= room)
}

#[test]
fn light_colours_match_the_tahoe_photos() {
    let t = Tones::of(false, true, BLUE);
    assert_eq!(t.base, [255, 255, 255]);
    assert_eq!(t.side, [248, 248, 249]);
    assert_eq!(t.side_pick, [239, 239, 239]);
    assert_eq!(t.stripe, [244, 245, 245]);
    assert!(near(t.pick, [0, 99, 225], 4), "{:?}", t.pick);
    assert_eq!(t.pick_ink, [255, 255, 255]);
}

#[test]
fn a_window_in_the_back_loses_its_colour() {
    let t = Tones::of(false, false, BLUE);
    assert_eq!(t.pick, [212, 212, 212]);
    assert_eq!(t.pick_ink, t.ink);
    assert_eq!(t.accent, t.soft);
}

#[test]
fn text_stays_readable_in_every_state() {
    let bright = |c: [u8; 3]| c.iter().map(|v| *v as i32).sum::<i32>() / 3;
    for dark in [false, true] {
        for key in [false, true] {
            let t = Tones::of(dark, key, BLUE);
            assert!((bright(t.ink) - bright(t.base)).abs() > 150);
            assert!((bright(t.soft) - bright(t.base)).abs() > 70);
            assert!((bright(t.pick_ink) - bright(t.pick)).abs() > 90, "{dark} {key}");
        }
    }
}

#[test]
fn a_yellow_accent_gets_dark_letters() {
    assert_eq!(Tones::of(false, true, [255, 204, 0]).pick_ink, [0, 0, 0]);
}
