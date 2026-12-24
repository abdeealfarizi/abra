use nacre_core::chime::{wav, Chime};
use std::sync::OnceLock;
use windows::core::PCWSTR;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};

static BANK: [OnceLock<Vec<u8>>; Chime::ALL.len()] = [const { OnceLock::new() }; Chime::ALL.len()];

pub fn play_wav(bytes: &'static [u8]) -> bool {
    unsafe { PlaySoundW(PCWSTR(bytes.as_ptr() as *const u16), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT) }.as_bool()
}

pub fn play(kind: Chime) {
    let _ = std::thread::Builder::new().name("abra-suara".into()).spawn(move || {
        let Some(at) = Chime::ALL.iter().position(|c| *c == kind) else { return };
        if !play_wav(BANK[at].get_or_init(|| wav(kind))) {
            crate::log::line("suara", &format!("{kind:?} gagal diputar"));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_accepts_the_sound_format() {
        let mut quiet = wav(Chime::Pop);
        quiet[44..].fill(0);
        println!("diputar={}", play_wav(Box::leak(quiet.into_boxed_slice())));
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
}
