const NOT_GAMES: &[&str] = &[
    "chrome.exe",
    "msedge.exe",
    "firefox.exe",
    "brave.exe",
    "opera.exe",
    "opera_gx.exe",
    "vivaldi.exe",
    "arc.exe",
    "zen.exe",
    "vlc.exe",
    "mpc-hc64.exe",
    "mpc-hc.exe",
    "mpc-be64.exe",
    "potplayermini64.exe",
    "potplayermini.exe",
    "mpv.exe",
    "wmplayer.exe",
    "video.ui.exe",
    "microsoft.media.player.exe",
    "powerpnt.exe",
    "winword.exe",
    "excel.exe",
    "explorer.exe",
    "applicationframehost.exe",
    "ms-teams.exe",
    "teams.exe",
    "zoom.exe",
    "obs64.exe",
    "spotify.exe",
    "netflix.exe",
    "photos.exe",
    "acrobat.exe",
    "acrord32.exe",
    "code.exe",
    "windowsterminal.exe",
    "powershell.exe",
    "pwsh.exe",
    "cmd.exe",
    "conhost.exe",
    "mstsc.exe",
    "vmware.exe",
    "virtualboxvm.exe",
];

pub fn is_game(exe: &str) -> bool {
    let name = exe.rsplit(['\\', '/']).next().unwrap_or(exe).trim().to_ascii_lowercase();
    !name.is_empty() && !NOT_GAMES.contains(&name.as_str())
}

pub fn display_name(exe: &str) -> String {
    let name = exe.rsplit(['\\', '/']).next().unwrap_or(exe).trim();
    let stem = name.strip_suffix(".exe").or_else(|| name.strip_suffix(".EXE")).unwrap_or(name);
    let mut out = String::new();
    for (i, part) in stem.split(['-', '_']).filter(|p| !p.is_empty()).enumerate() {
        if i > 0 {
            out.push(' ');
        }
        let mut c = part.chars();
        if let Some(f) = c.next() {
            out.extend(f.to_uppercase());
            out.push_str(c.as_str());
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Started,
    Ended,
    Same,
}

pub fn step(active: bool, fullscreen_game: bool) -> Change {
    match (active, fullscreen_game) {
        (false, true) => Change::Started,
        (true, false) => Change::Ended,
        _ => Change::Same,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browsers_and_players_are_not_games() {
        assert!(!is_game("chrome.exe"));
        assert!(!is_game(r"C:\Program Files\VideoLAN\VLC\vlc.exe"));
        assert!(!is_game("MSEDGE.EXE"));
        assert!(!is_game(""));
        assert!(is_game("Valorant-Win64-Shipping.exe"));
        assert!(is_game(r"D:\Games\Genshin Impact\GenshinImpact.exe"));
    }

    #[test]
    fn names_read_well_in_the_notice() {
        assert_eq!(display_name("GenshinImpact.exe"), "GenshinImpact");
        assert_eq!(display_name(r"C:\x\valorant-win64-shipping.exe"), "Valorant Win64 Shipping");
        assert_eq!(display_name("cs2.exe"), "Cs2");
    }

    #[test]
    fn only_transitions_are_reported() {
        assert_eq!(step(false, true), Change::Started);
        assert_eq!(step(true, true), Change::Same);
        assert_eq!(step(true, false), Change::Ended);
        assert_eq!(step(false, false), Change::Same);
    }
}
