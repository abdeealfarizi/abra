#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Now {
    pub meeting: bool,
    pub music: bool,
    pub focus: bool,
    pub focus_ending: bool,
    pub download: bool,
    pub shelf: bool,
    pub apps: u8,
}

pub const MAX_APPS: u8 = 3;
