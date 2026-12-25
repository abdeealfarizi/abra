//! Notification-area model for the Rail tray.
//!
//! `Shell_NotifyIcon` reaches the taskbar as a `WM_COPYDATA` whose payload is
//! `{ signature, message, NOTIFYICONDATAW }`. Shell32 always sends handles in
//! that structure as 32-bit values, even from 64-bit processes, so the layout
//! is parsed by hand here instead of casting to the `windows` crate struct.
//! Everything in this module is pure so it can be unit tested.

pub const COPYDATA_APPBAR: usize = 0;
pub const COPYDATA_NOTIFY: usize = 1;
pub const SIGNATURE: u32 = 0x3475_3423;

pub const NIM_ADD: u32 = 0;
pub const NIM_MODIFY: u32 = 1;
pub const NIM_DELETE: u32 = 2;
pub const NIM_SETFOCUS: u32 = 3;
pub const NIM_SETVERSION: u32 = 4;

pub const NIF_MESSAGE: u32 = 0x01;
pub const NIF_ICON: u32 = 0x02;
pub const NIF_TIP: u32 = 0x04;
pub const NIF_STATE: u32 = 0x08;
pub const NIF_GUID: u32 = 0x20;

pub const NIS_HIDDEN: u32 = 0x01;

pub const VERSION_4: u32 = 4;

const WM_CONTEXTMENU: u32 = 0x007B;
const NIN_SELECT: u32 = 0x0400;

/// Size of `NOTIFYICONDATAW` (32-bit handle layout) for each historic version.
pub const SIZE_V1: u32 = 152;
pub const SIZE_V2: u32 = 936;
pub const SIZE_V3: u32 = 952;
pub const SIZE_V4: u32 = 956;

const HEADER: usize = 8;
const OFF_HWND: usize = 4;
const OFF_UID: usize = 8;
const OFF_FLAGS: usize = 12;
const OFF_CALLBACK: usize = 16;
const OFF_ICON: usize = 20;
const OFF_TIP: usize = 24;
const OFF_STATE: usize = 280;
const OFF_STATE_MASK: usize = 284;
const OFF_VERSION: usize = 800;
const OFF_GUID: usize = 936;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    Guid([u8; 16]),
    Win(u32, u32),
}

/// One decoded `Shell_NotifyIcon` call.
#[derive(Clone, Debug, PartialEq)]
pub struct Notify {
    pub message: u32,
    pub size: u32,
    pub hwnd: u32,
    pub uid: u32,
    pub flags: u32,
    pub callback: u32,
    pub icon: u32,
    pub tip: String,
    pub state: u32,
    pub state_mask: u32,
    pub version: u32,
    pub guid: Option<[u8; 16]>,
}

impl Notify {
    pub fn key(&self) -> Key {
        match self.guid {
            Some(g) => Key::Guid(g),
            None => Key::Win(self.hwnd, self.uid),
        }
    }

    pub fn has(&self, flag: u32) -> bool {
        self.flags & flag != 0
    }
}

fn u32_at(b: &[u8], off: usize) -> Option<u32> {
    b.get(off..off + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn wstr_at(b: &[u8], off: usize, chars: usize) -> String {
    let end = (off + chars * 2).min(b.len());
    let Some(s) = b.get(off..end) else { return String::new() };
    let units: Vec<u16> = s.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|u| *u != 0).collect();
    String::from_utf16_lossy(&units)
}

/// Decodes the payload of a `WM_COPYDATA` with `dwData == COPYDATA_NOTIFY`.
pub fn parse(bytes: &[u8]) -> Option<Notify> {
    if u32_at(bytes, 0)? != SIGNATURE {
        return None;
    }
    let message = u32_at(bytes, 4)?;
    let nid = bytes.get(HEADER..)?;
    let size = u32_at(nid, 0)?;
    let usable = (size as usize).min(nid.len());
    let nid = &nid[..usable];
    let flags = u32_at(nid, OFF_FLAGS)?;
    let tip_chars = if size <= SIZE_V1 { 64 } else { 128 };
    let guid = if flags & NIF_GUID != 0 {
        nid.get(OFF_GUID..OFF_GUID + 16).map(|g| {
            let mut out = [0u8; 16];
            out.copy_from_slice(g);
            out
        }).filter(|g| g.iter().any(|b| *b != 0))
    } else {
        None
    };
    Some(Notify {
        message,
        size,
        hwnd: u32_at(nid, OFF_HWND)?,
        uid: u32_at(nid, OFF_UID)?,
        flags,
        callback: u32_at(nid, OFF_CALLBACK).unwrap_or(0),
        icon: u32_at(nid, OFF_ICON).unwrap_or(0),
        tip: if flags & NIF_TIP != 0 { wstr_at(nid, OFF_TIP, tip_chars) } else { String::new() },
        state: u32_at(nid, OFF_STATE).unwrap_or(0),
        state_mask: u32_at(nid, OFF_STATE_MASK).unwrap_or(0),
        version: u32_at(nid, OFF_VERSION).unwrap_or(0),
        guid,
    })
}

/// Rewrites the message of a notify payload (used to retry a duplicate
/// `NIM_ADD` as `NIM_MODIFY`). Returns `None` if the payload is not a notify call.
pub fn with_message(bytes: &[u8], message: u32) -> Option<Vec<u8>> {
    if u32_at(bytes, 0)? != SIGNATURE {
        return None;
    }
    let mut out = bytes.to_vec();
    out[4..8].copy_from_slice(&message.to_le_bytes());
    Some(out)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry<I> {
    pub key: Key,
    pub hwnd: u32,
    pub uid: u32,
    pub callback: Option<u32>,
    pub version: u32,
    pub tip: String,
    pub hidden: bool,
    pub image: Option<I>,
    /// Bumped whenever `image` changes, so the Rail can cache by `(key, stamp)`.
    pub stamp: u64,
}

impl<I> Entry<I> {
    pub fn shown(&self) -> bool {
        !self.hidden && self.image.is_some()
    }
}

#[derive(Clone, Debug)]
pub struct Model<I> {
    pub entries: Vec<Entry<I>>,
    next_stamp: u64,
}

impl<I> Default for Model<I> {
    fn default() -> Self {
        Model { entries: Vec::new(), next_stamp: 1 }
    }
}

impl<I> Model<I> {
    fn find(&self, n: &Notify) -> Option<usize> {
        let key = n.key();
        self.entries.iter().position(|e| e.key == key)
    }

    /// Applies a decoded call. `image` is the already captured bitmap of
    /// `n.icon` when `NIF_ICON` is set (`None` when the handle was null or
    /// could not be read). Returns whether anything visible changed.
    pub fn apply(&mut self, n: &Notify, image: Option<I>) -> bool {
        match n.message {
            NIM_ADD | NIM_MODIFY => {
                let idx = match self.find(n) {
                    Some(i) => i,
                    None => {
                        self.entries.push(Entry {
                            key: n.key(),
                            hwnd: n.hwnd,
                            uid: n.uid,
                            callback: None,
                            version: 0,
                            tip: String::new(),
                            hidden: false,
                            image: None,
                            stamp: 0,
                        });
                        self.entries.len() - 1
                    }
                };
                let stamp = self.next_stamp;
                let e = &mut self.entries[idx];
                if n.hwnd != 0 {
                    e.hwnd = n.hwnd;
                }
                if n.guid.is_none() {
                    e.uid = n.uid;
                }
                if n.has(NIF_MESSAGE) {
                    e.callback = Some(n.callback);
                }
                if n.has(NIF_TIP) {
                    e.tip = n.tip.clone();
                }
                if n.has(NIF_STATE) && n.state_mask & NIS_HIDDEN != 0 {
                    e.hidden = n.state & NIS_HIDDEN != 0;
                }
                if n.has(NIF_ICON) {
                    e.image = image;
                    e.stamp = stamp;
                    self.next_stamp += 1;
                }
                true
            }
            NIM_DELETE => match self.find(n) {
                Some(i) => {
                    self.entries.remove(i);
                    true
                }
                None => false,
            },
            NIM_SETVERSION => match self.find(n) {
                Some(i) => {
                    self.entries[i].version = n.version;
                    false
                }
                None => false,
            },
            _ => false,
        }
    }

    /// Drops icons whose owner window no longer exists.
    pub fn prune(&mut self, alive: impl Fn(u32) -> bool) -> bool {
        let before = self.entries.len();
        self.entries.retain(|e| alive(e.hwnd));
        before != self.entries.len()
    }

    pub fn clear(&mut self) -> bool {
        let had = !self.entries.is_empty();
        self.entries.clear();
        had
    }

    pub fn get(&self, key: Key) -> Option<&Entry<I>> {
        self.entries.iter().find(|e| e.key == key)
    }

    /// Fills in an image for an icon that has none (fallback when the icon
    /// handle could not be drawn). Returns whether it was used.
    pub fn set_image(&mut self, key: Key, image: I) -> bool {
        let stamp = self.next_stamp;
        match self.entries.iter_mut().find(|e| e.key == key && e.image.is_none()) {
            Some(e) => {
                e.image = Some(image);
                e.stamp = stamp;
                self.next_stamp += 1;
                true
            }
            None => false,
        }
    }
}

/// Redraws a premultiplied BGRA icon in one colour, like a macOS menu bar
/// extra. Icons that are a drawing on a filled shape (a white glyph on a
/// coloured disc) keep the shape and cut the drawing out of it; anything else
/// becomes a plain silhouette.
pub fn single_colour(bgra: &[u8], rgb: [u8; 3]) -> Vec<u8> {
    let cut = cut_out(bgra);
    let mut out = Vec::with_capacity(bgra.len());
    for (i, p) in bgra.chunks_exact(4).enumerate() {
        let keep = cut.as_ref().map_or(1.0, |c| 1.0 - c[i]);
        let a = (p[3] as f32 * keep).round() as u32;
        let ch = |v: u8| (v as u32 * a / 255) as u8;
        out.extend_from_slice(&[ch(rgb[2]), ch(rgb[1]), ch(rgb[0]), a as u8]);
    }
    out
}

/// How much of each pixel belongs to the drawing on top of the icon's filled
/// shape (0 to 1), or `None` when there is no such shape or no such drawing.
fn cut_out(bgra: &[u8]) -> Option<Vec<f32>> {
    // Colours closer than this to the shape's are shading, not a drawing.
    const NEAR: f32 = 60.0;
    let n = bgra.len() / 4;
    let colours = |least: u8| -> Vec<Option<[f32; 3]>> {
        bgra.chunks_exact(4).map(|p| (p[3] >= least).then(|| [0, 1, 2].map(|c| (p[c] as f32 * 255.0 / p[3] as f32).min(255.0)))).collect()
    };
    let px = colours(128);
    let solid = px.iter().flatten().count();
    // Line icons (Wi-Fi, volume) leave most of the square empty.
    if solid == 0 || (solid as f32) < n as f32 * 0.5 {
        return None;
    }
    let bin = |c: &[f32; 3]| c.map(|v| (v / 64.0) as usize).iter().fold(0, |k, v| k * 4 + v);
    let mut bins = [(0u32, [0.0f32; 3]); 64];
    for c in px.iter().flatten() {
        let b = &mut bins[bin(c)];
        b.0 += 1;
        for k in 0..3 {
            b.1[k] += c[k];
        }
    }
    let (count, sum) = bins.into_iter().max_by_key(|b| b.0)?;
    let base = sum.map(|v| v / count as f32);
    let far = |c: &[f32; 3]| (0..3).map(|k| (c[k] - base[k]).abs()).fold(0.0, f32::max);
    let top = px.iter().flatten().map(far).fold(0.0, f32::max);
    if top < NEAR {
        return None;
    }
    // The faint edge of the drawing goes too, or it would stay behind as specks.
    let cut: Vec<f32> = colours(16)
        .iter()
        .map(|c| c.as_ref().map_or(0.0, |c| ((far(c) - NEAR * 0.5) / (top * 0.8 - NEAR * 0.5).max(1.0)).clamp(0.0, 1.0)))
        .collect();
    // Never erase most of the icon: a busy picture reads better as a silhouette.
    let gone: f32 = cut.iter().sum();
    (gone < solid as f32 * 0.6).then_some(cut)
}

/// Normalizes an exe path so the same app keeps one identity across updates:
/// Store apps drop the version from their package folder and Squirrel apps
/// (Discord and friends) drop their `app-<version>` folder.
pub fn app_key(exe: &str) -> String {
    let p = exe.replace('/', "\\").to_lowercase();
    let parts: Vec<&str> = p.split('\\').collect();
    let mut out: Vec<String> = Vec::with_capacity(parts.len());
    let mut i = 0;
    while i < parts.len() {
        let seg = parts[i];
        if seg == "windowsapps" && i + 1 < parts.len() {
            if let Some((left, publisher)) = parts[i + 1].split_once("__") {
                let name = left.split('_').next().unwrap_or(left);
                out.clear();
                out.push(format!("pkg:{name}__{publisher}"));
                i += 2;
                continue;
            }
        }
        let version = !seg.is_empty() && seg.contains('.') && seg.chars().all(|c| c.is_ascii_digit() || c == '.');
        let squirrel = seg.strip_prefix("app-").is_some_and(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_digit() || c == '.'));
        out.push(if squirrel {
            "app-*".to_string()
        } else if version {
            "*".to_string()
        } else {
            seg.to_string()
        });
        i += 1;
    }
    out.join("\\")
}

/// Identity of one icon of one app, stable across restarts of ABRA and of the app.
pub fn identity(exe: &str, key: Key, uid: u32) -> String {
    let app = if exe.is_empty() { "?".to_string() } else { app_key(exe) };
    match key {
        Key::Guid(g) => format!("{app}|g:{}", g.iter().map(|b| format!("{b:02x}")).collect::<String>()),
        Key::Win(..) => format!("{app}|u:{uid}"),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct StoreItem {
    pub id: String,
    pub visible: bool,
    pub label: String,
}

/// Which icons go in the Rail and in what order (`tray.txt`). Line order is
/// the left-to-right order; apps never seen before start hidden, as on Windows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Store {
    pub items: Vec<StoreItem>,
}

fn clean(s: &str) -> String {
    s.chars().map(|c| if c == '\t' || c == '\n' || c == '\r' { ' ' } else { c }).collect::<String>().trim().to_string()
}

/// Whether two stored icons are most likely one icon seen under two ids: the
/// same GUID (an id stored before the version folder was normalised), or the
/// same app with the same name (apps that pick a new `uID` every time they
/// start, like MSI Afterburner, or that moved from a GUID to a `uID`).
pub fn same_icon(a: &str, a_label: &str, b: &str, b_label: &str) -> bool {
    if a == b {
        return true;
    }
    let (a_app, a_key) = a.rsplit_once('|').unwrap_or((a, ""));
    let (b_app, b_key) = b.rsplit_once('|').unwrap_or((b, ""));
    if a_key.starts_with("g:") && a_key == b_key {
        return true;
    }
    let (al, bl) = (clean(a_label).to_lowercase(), clean(b_label).to_lowercase());
    a_app == b_app && !al.is_empty() && al == bl
}

impl Store {
    pub fn parse(text: &str) -> Store {
        let mut items: Vec<StoreItem> = Vec::new();
        for line in text.lines() {
            let mut f = line.splitn(3, '\t');
            let (Some(flag), Some(id)) = (f.next(), f.next()) else { continue };
            let id = id.trim();
            if id.is_empty() || items.iter().any(|i| i.id == id) {
                continue;
            }
            let visible = match flag.trim() {
                "1" => true,
                "0" => false,
                _ => continue,
            };
            items.push(StoreItem { id: id.to_string(), visible, label: f.next().map(clean).unwrap_or_default() });
        }
        Store { items }
    }

    pub fn serialize(&self) -> String {
        let mut s = String::new();
        for i in &self.items {
            s.push_str(&format!("{}\t{}\t{}\n", if i.visible { 1 } else { 0 }, clean(&i.id), clean(&i.label)));
        }
        s
    }

    /// Records an icon. New ones are added hidden at the end. Returns whether
    /// anything changed.
    pub fn see(&mut self, id: &str, label: &str) -> bool {
        let label = clean(label);
        match self.items.iter_mut().find(|i| i.id == id) {
            Some(i) => {
                if !label.is_empty() && i.label != label {
                    i.label = label;
                    return true;
                }
                false
            }
            None => {
                self.items.push(StoreItem { id: id.to_string(), visible: false, label });
                true
            }
        }
    }

    /// `see` for an icon on screen now (`live` = every id on screen). A new id
    /// that is a stored icon not on screen under an older id (`same_icon`)
    /// takes over that entry, keeping its place and its Rail/flyout choice,
    /// instead of adding one more hidden line.
    pub fn see_among(&mut self, id: &str, label: &str, live: &[&str]) -> bool {
        if !self.items.iter().any(|i| i.id == id) {
            if let Some(old) = self.items.iter_mut().find(|i| !live.contains(&i.id.as_str()) && same_icon(&i.id, &i.label, id, label)) {
                old.id = id.to_string();
                let label = clean(label);
                if !label.is_empty() {
                    old.label = label;
                }
                return true;
            }
        }
        self.see(id, label)
    }

    /// Removes stored icons not on screen that are the same as one that is
    /// (`same_icon`); the one on screen stays in the Rail if any of them was.
    /// Returns whether anything changed.
    pub fn drop_twins(&mut self, live: &[&str]) -> bool {
        let mut changed = false;
        for id in live {
            let Some(label) = self.items.iter().find(|i| i.id == *id).map(|i| i.label.clone()) else { continue };
            let mut in_rail = false;
            let before = self.items.len();
            self.items.retain(|i| {
                let twin = i.id != *id && !live.contains(&i.id.as_str()) && same_icon(&i.id, &i.label, id, &label);
                in_rail |= twin && i.visible;
                !twin
            });
            if self.items.len() != before {
                changed = true;
                if in_rail {
                    self.set_visible(id, true);
                }
            }
        }
        changed
    }

    pub fn visible(&self, id: &str) -> bool {
        self.items.iter().any(|i| i.id == id && i.visible)
    }

    pub fn rank(&self, id: &str) -> usize {
        self.items.iter().position(|i| i.id == id).unwrap_or(usize::MAX)
    }

    pub fn set_visible(&mut self, id: &str, visible: bool) -> bool {
        match self.items.iter_mut().find(|i| i.id == id) {
            Some(i) if i.visible != visible => {
                i.visible = visible;
                true
            }
            _ => false,
        }
    }

    /// Moves `id` right before `before` (or to the end) and sets its place.
    pub fn place(&mut self, id: &str, visible: bool, before: Option<&str>) {
        let Some(from) = self.items.iter().position(|i| i.id == id) else { return };
        let mut it = self.items.remove(from);
        it.visible = visible;
        let at = before.and_then(|b| self.items.iter().position(|i| i.id == b)).unwrap_or(self.items.len());
        self.items.insert(at, it);
    }
}

/// Where a drop at `x` lands among icons whose centres are `centers`
/// (left to right): the id of the first icon to the right of `x`, or `None`
/// for the end.
pub fn drop_before(centers: &[(f32, &str)], x: f32) -> Option<String> {
    centers.iter().find(|(c, _)| x < *c).map(|(_, id)| id.to_string())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
    Middle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Down,
    Up,
    Double,
    /// Release that ends a double click: no second `NIN_SELECT`.
    UpAfterDouble,
}

fn mouse_msg(b: Button, p: Phase) -> u32 {
    let base = match b {
        Button::Left => 0x0201,
        Button::Right => 0x0204,
        Button::Middle => 0x0207,
    };
    match p {
        Phase::Down => base,
        Phase::Up | Phase::UpAfterDouble => base + 1,
        Phase::Double => base + 2,
    }
}

/// The `(wParam, lParam)` pairs Windows posts to the icon's callback message
/// for one mouse event, in order. `anchor` is the screen point (used by
/// `NOTIFYICON_VERSION_4`).
pub fn callback_params(version: u32, uid: u32, b: Button, p: Phase, anchor: (i32, i32)) -> Vec<(usize, isize)> {
    let mut msgs = vec![mouse_msg(b, p)];
    if version >= 3 && p == Phase::Up {
        match b {
            Button::Left => msgs.push(NIN_SELECT),
            Button::Right => msgs.push(WM_CONTEXTMENU),
            Button::Middle => {}
        }
    }
    msgs.into_iter()
        .map(|m| {
            if version >= VERSION_4 {
                let wp = (anchor.0 as u16 as usize) | ((anchor.1 as u16 as usize) << 16);
                let lp = ((m & 0xFFFF) | ((uid & 0xFFFF) << 16)) as isize;
                (wp, lp)
            } else {
                (uid as usize, m as isize)
            }
        })
        .collect()
}

/// Whether a press counts as the second click of a double click.
pub fn is_double(prev: Option<(u32, u32, i32, i32)>, id: u32, t_ms: u32, x: i32, y: i32, max_ms: u32, slop: (i32, i32)) -> bool {
    match prev {
        Some((pid, pt, px, py)) => pid == id && t_ms.wrapping_sub(pt) <= max_ms && (x - px).abs() <= slop.0 / 2 && (y - py).abs() <= slop.1 / 2,
        None => false,
    }
}

/// How many icons fit in `budget` pixels. When not all of them fit, room is
/// kept for the overflow chevron. Returns `(shown, chevron)`.
pub fn fit(count: usize, slot: f32, chevron: f32, budget: f32) -> (usize, bool) {
    if count == 0 || slot <= 0.0 {
        return (0, false);
    }
    if count as f32 * slot <= budget {
        return (count, false);
    }
    let room = (budget - chevron).max(0.0);
    (((room / slot).floor() as usize).min(count), true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn payload(message: u32, size: u32, hwnd: u32, uid: u32, flags: u32, tip: &str) -> Vec<u8> {
        let mut b = vec![0u8; HEADER + SIZE_V4 as usize];
        b[0..4].copy_from_slice(&SIGNATURE.to_le_bytes());
        b[4..8].copy_from_slice(&message.to_le_bytes());
        let n = HEADER;
        b[n..n + 4].copy_from_slice(&size.to_le_bytes());
        b[n + OFF_HWND..n + OFF_HWND + 4].copy_from_slice(&hwnd.to_le_bytes());
        b[n + OFF_UID..n + OFF_UID + 4].copy_from_slice(&uid.to_le_bytes());
        b[n + OFF_FLAGS..n + OFF_FLAGS + 4].copy_from_slice(&flags.to_le_bytes());
        b[n + OFF_CALLBACK..n + OFF_CALLBACK + 4].copy_from_slice(&0x8001u32.to_le_bytes());
        b[n + OFF_ICON..n + OFF_ICON + 4].copy_from_slice(&0x0001_2345u32.to_le_bytes());
        for (i, u) in tip.encode_utf16().enumerate() {
            let o = n + OFF_TIP + i * 2;
            b[o..o + 2].copy_from_slice(&u.to_le_bytes());
        }
        b
    }

    fn set_u32(b: &mut [u8], off: usize, v: u32) {
        b[HEADER + off..HEADER + off + 4].copy_from_slice(&v.to_le_bytes());
    }

    #[test]
    fn parses_a_full_add() {
        let b = payload(NIM_ADD, SIZE_V4, 0x00AB_CDEF, 7, NIF_MESSAGE | NIF_ICON | NIF_TIP, "Steam");
        let n = parse(&b).unwrap();
        assert_eq!((n.message, n.hwnd, n.uid, n.callback, n.icon), (NIM_ADD, 0x00AB_CDEF, 7, 0x8001, 0x0001_2345));
        assert_eq!(n.tip, "Steam");
        assert_eq!(n.key(), Key::Win(0x00AB_CDEF, 7));
    }

    #[test]
    fn rejects_other_payloads() {
        let mut b = payload(NIM_ADD, SIZE_V4, 1, 1, NIF_ICON, "");
        b[0] = 0;
        assert!(parse(&b).is_none());
        assert!(parse(&[0x23, 0x34]).is_none());
    }

    #[test]
    fn short_v1_payload_reads_a_64_char_tip_and_no_state() {
        let mut b = payload(NIM_ADD, SIZE_V1, 5, 1, NIF_TIP | NIF_ICON, "Old app");
        b.truncate(HEADER + SIZE_V1 as usize);
        let n = parse(&b).unwrap();
        assert_eq!(n.tip, "Old app");
        assert_eq!((n.state, n.version, n.guid), (0, 0, None));
    }

    #[test]
    fn guid_identity_wins_over_window_and_id() {
        let mut b = payload(NIM_ADD, SIZE_V4, 9, 3, NIF_ICON | NIF_GUID, "");
        for i in 0..16 {
            b[HEADER + OFF_GUID + i] = i as u8 + 1;
        }
        let n = parse(&b).unwrap();
        assert!(matches!(n.key(), Key::Guid(g) if g[0] == 1 && g[15] == 16));
        let mut z = payload(NIM_ADD, SIZE_V4, 9, 3, NIF_ICON | NIF_GUID, "");
        z[HEADER + OFF_GUID] = 0;
        assert_eq!(parse(&z).unwrap().key(), Key::Win(9, 3), "an all-zero GUID is ignored");
    }

    #[test]
    fn duplicate_add_can_be_resent_as_modify() {
        let b = payload(NIM_ADD, SIZE_V4, 1, 1, NIF_ICON, "");
        let m = with_message(&b, NIM_MODIFY).unwrap();
        assert_eq!(parse(&m).unwrap().message, NIM_MODIFY);
        assert_eq!(&m[8..], &b[8..]);
    }

    #[test]
    fn model_adds_updates_and_deletes() {
        let mut m: Model<u8> = Model::default();
        let add = parse(&payload(NIM_ADD, SIZE_V4, 1, 1, NIF_MESSAGE | NIF_ICON | NIF_TIP, "A")).unwrap();
        assert!(m.apply(&add, Some(10)));
        let s0 = m.entries[0].stamp;
        let tip = parse(&payload(NIM_MODIFY, SIZE_V4, 1, 1, NIF_TIP, "B")).unwrap();
        m.apply(&tip, None);
        assert_eq!(m.entries[0].tip, "B");
        assert_eq!(m.entries[0].image, Some(10), "a tip-only modify keeps the icon");
        let icon = parse(&payload(NIM_MODIFY, SIZE_V4, 1, 1, NIF_ICON, "")).unwrap();
        m.apply(&icon, Some(11));
        assert_eq!(m.entries[0].image, Some(11));
        assert!(m.entries[0].stamp > s0);
        let del = parse(&payload(NIM_DELETE, SIZE_V4, 1, 1, 0, "")).unwrap();
        assert!(m.apply(&del, None));
        assert!(m.entries.is_empty());
    }

    #[test]
    fn modify_of_an_unknown_icon_adds_it() {
        let mut m: Model<u8> = Model::default();
        let n = parse(&payload(NIM_MODIFY, SIZE_V4, 4, 2, NIF_ICON | NIF_MESSAGE, "")).unwrap();
        m.apply(&n, Some(1));
        assert_eq!(m.entries.len(), 1);
        assert_eq!(m.entries[0].callback, Some(0x8001));
    }

    #[test]
    fn re_adding_the_same_icon_does_not_duplicate() {
        let mut m: Model<u8> = Model::default();
        let n = parse(&payload(NIM_ADD, SIZE_V4, 4, 2, NIF_ICON, "")).unwrap();
        m.apply(&n, Some(1));
        m.apply(&n, Some(2));
        assert_eq!(m.entries.len(), 1);
        assert_eq!(m.entries[0].image, Some(2));
    }

    #[test]
    fn hidden_state_respects_the_mask() {
        let mut m: Model<u8> = Model::default();
        m.apply(&parse(&payload(NIM_ADD, SIZE_V4, 1, 1, NIF_ICON, "")).unwrap(), Some(1));
        let mut b = payload(NIM_MODIFY, SIZE_V4, 1, 1, NIF_STATE, "");
        set_u32(&mut b, OFF_STATE, NIS_HIDDEN);
        m.apply(&parse(&b).unwrap(), None);
        assert!(!m.entries[0].hidden, "state without the hidden bit in the mask is ignored");
        set_u32(&mut b, OFF_STATE_MASK, NIS_HIDDEN);
        m.apply(&parse(&b).unwrap(), None);
        assert!(m.entries[0].hidden && !m.entries[0].shown());
        set_u32(&mut b, OFF_STATE, 0);
        m.apply(&parse(&b).unwrap(), None);
        assert!(m.entries[0].shown());
    }

    #[test]
    fn set_version_is_remembered() {
        let mut m: Model<u8> = Model::default();
        m.apply(&parse(&payload(NIM_ADD, SIZE_V4, 1, 1, NIF_ICON, "")).unwrap(), Some(1));
        let mut b = payload(NIM_SETVERSION, SIZE_V4, 1, 1, 0, "");
        set_u32(&mut b, OFF_VERSION, VERSION_4);
        m.apply(&parse(&b).unwrap(), None);
        assert_eq!(m.entries[0].version, VERSION_4);
    }

    fn icon(n: usize, at: impl Fn(usize, usize) -> [u8; 4]) -> Vec<u8> {
        (0..n * n).flat_map(|i| at(i % n, i / n)).collect()
    }

    #[test]
    fn single_colour_keeps_the_alpha_of_line_icons() {
        let src = icon(8, |x, _| if x < 2 { [0, 0, 200, 255] } else if x == 2 { [0, 60, 0, 100] } else { [0; 4] });
        let out = single_colour(&src, [255, 255, 255]);
        assert_eq!(&out[0..4], &[255, 255, 255, 255]);
        assert_eq!(&out[8..12], &[100, 100, 100, 100]);
        assert_eq!(&out[12..16], &[0, 0, 0, 0]);
    }

    #[test]
    fn single_colour_cuts_the_drawing_out_of_a_filled_icon() {
        let glyph = |x: usize, y: usize| (3..5).contains(&x) && (2..6).contains(&y);
        let src = icon(8, |x, y| if glyph(x, y) { [255, 255, 255, 255] } else { [60, 180, 30, 255] });
        let out = single_colour(&src, [18, 18, 22]);
        let at = |x: usize, y: usize| &out[(y * 8 + x) * 4..(y * 8 + x) * 4 + 4];
        assert_eq!(at(0, 0), &[22, 18, 18, 255]);
        assert_eq!(at(3, 3)[3], 0);
    }

    #[test]
    fn single_colour_leaves_no_specks_around_the_drawing() {
        // A badge that reaches past the shape: its half transparent edge goes with it.
        let src = icon(8, |x, y| match (x, y) {
            (0..=5, _) => [200, 90, 20, 255],
            (6, 3..=5) => [0, 200, 250, 255],
            (7, 3..=5) => [0, 50, 62, 63],
            _ => [0; 4],
        });
        let out = single_colour(&src, [255, 255, 255]);
        let alpha = |x: usize, y: usize| out[(y * 8 + x) * 4 + 3];
        assert_eq!((alpha(0, 0), alpha(6, 4), alpha(7, 4)), (255, 0, 0));
    }

    #[test]
    fn single_colour_flat_filled_icon_stays_whole() {
        let out = single_colour(&icon(8, |_, y| [200, 100, 20 + y as u8, 255]), [255, 255, 255]);
        assert!(out.iter().all(|v| *v == 255));
        assert!(single_colour(&[], [255, 255, 255]).is_empty());
    }

    #[test]
    fn prune_drops_dead_windows() {
        let mut m: Model<u8> = Model::default();
        m.apply(&parse(&payload(NIM_ADD, SIZE_V4, 1, 1, NIF_ICON, "")).unwrap(), Some(1));
        m.apply(&parse(&payload(NIM_ADD, SIZE_V4, 2, 1, NIF_ICON, "")).unwrap(), Some(1));
        assert!(m.prune(|h| h == 2));
        assert_eq!(m.entries.len(), 1);
        assert_eq!(m.entries[0].hwnd, 2);
        assert!(!m.prune(|_| true));
    }

    #[test]
    fn old_style_clicks_carry_the_id_and_message() {
        assert_eq!(callback_params(0, 7, Button::Left, Phase::Down, (0, 0)), vec![(7, 0x0201)]);
        assert_eq!(callback_params(0, 7, Button::Right, Phase::Up, (0, 0)), vec![(7, 0x0205)]);
        assert_eq!(callback_params(0, 7, Button::Left, Phase::Double, (0, 0)), vec![(7, 0x0203)]);
    }

    #[test]
    fn version_3_adds_select_and_context_menu() {
        assert_eq!(callback_params(3, 2, Button::Left, Phase::Up, (0, 0)), vec![(2, 0x0202), (2, 0x0400)]);
        assert_eq!(callback_params(3, 2, Button::Right, Phase::Up, (0, 0)), vec![(2, 0x0205), (2, 0x007B)]);
        assert_eq!(callback_params(3, 2, Button::Left, Phase::UpAfterDouble, (0, 0)), vec![(2, 0x0202)]);
    }

    #[test]
    fn version_4_packs_anchor_and_id() {
        let v = callback_params(VERSION_4, 9, Button::Right, Phase::Up, (1200, 14));
        let wp = 1200usize | (14usize << 16);
        assert_eq!(v, vec![(wp, (0x0205 | (9 << 16)) as isize), (wp, (0x007B | (9 << 16)) as isize)]);
        let neg = callback_params(VERSION_4, 1, Button::Left, Phase::Down, (-5, 3));
        assert_eq!(neg[0].0 & 0xFFFF, 0xFFFB, "negative coordinates on a left monitor keep their low word");
    }

    #[test]
    fn double_click_needs_same_icon_time_and_place() {
        let prev = Some((3, 1000, 50, 10));
        assert!(is_double(prev, 3, 1300, 51, 10, 500, (4, 4)));
        assert!(!is_double(prev, 4, 1300, 51, 10, 500, (4, 4)));
        assert!(!is_double(prev, 3, 1600, 51, 10, 500, (4, 4)));
        assert!(!is_double(prev, 3, 1300, 60, 10, 500, (4, 4)));
        assert!(!is_double(None, 3, 1300, 50, 10, 500, (4, 4)));
    }

    #[test]
    fn app_key_survives_updates() {
        assert_eq!(
            app_key(r"C:\Program Files\WindowsApps\5319275A.WhatsAppDesktop_2.2645.101.0_x64__cv1g1gvanyjgm\WhatsApp.Root.exe"),
            r"pkg:5319275a.whatsappdesktop__cv1g1gvanyjgm\whatsapp.root.exe"
        );
        assert_eq!(
            app_key(r"C:\Program Files\WindowsApps\5319275A.WhatsAppDesktop_2.2700.1.0_x64__cv1g1gvanyjgm\WhatsApp.Root.exe"),
            app_key(r"C:\Program Files\WindowsApps\5319275A.WhatsAppDesktop_2.2645.101.0_x64__cv1g1gvanyjgm\WhatsApp.Root.exe")
        );
        assert_eq!(app_key(r"C:\Users\x\AppData\Local\Discord\app-1.0.9215\Discord.exe"), r"c:\users\x\appdata\local\discord\app-*\discord.exe");
        assert_eq!(app_key("C:/Program Files (x86)/Steam/steam.exe"), r"c:\program files (x86)\steam\steam.exe");
        assert_eq!(app_key(r"C:\Apps\app-store\x.exe"), r"c:\apps\app-store\x.exe", "only numeric versions are dropped");
        assert_eq!(
            app_key(r"C:\Program Files\Google\Drive File Stream\134.0.1.0\GoogleDriveFS.exe"),
            r"c:\program files\google\drive file stream\*\googledrivefs.exe"
        );
        assert_eq!(app_key(r"C:\Games\2077\x.exe"), r"c:\games\2077\x.exe", "a bare number is not a version folder");
    }

    #[test]
    fn identity_tells_icons_of_one_app_apart() {
        let a = identity(r"C:\A\a.exe", Key::Win(1, 1), 1);
        let b = identity(r"C:\A\a.exe", Key::Win(1, 2), 2);
        let g = identity(r"C:\A\a.exe", Key::Guid([0xAB; 16]), 1);
        assert_ne!(a, b);
        assert!(g.ends_with("|g:abababababababababababababababab"));
        assert_eq!(a, identity(r"c:\a\A.EXE", Key::Win(99, 1), 1), "a new window handle keeps the identity");
        assert!(identity("", Key::Win(1, 1), 1).starts_with("?|"));
    }

    #[test]
    fn store_round_trips_and_new_apps_start_hidden() {
        let mut s = Store::default();
        assert!(s.see("a|u:1", "Steam"));
        assert!(!s.see("a|u:1", "Steam"));
        assert!(!s.visible("a|u:1"));
        s.see("b|u:1", "Discord\twith tab");
        assert!(s.set_visible("b|u:1", true));
        let back = Store::parse(&s.serialize());
        assert_eq!(back, Store::parse(&back.serialize()));
        assert!(back.visible("b|u:1") && !back.visible("a|u:1"));
        assert_eq!(back.items[1].label, "Discord with tab");
        assert_eq!(Store::parse("x\tbad\n1\t\n1\tok\tOK\n1\tok\tdup\n").items.len(), 1);
    }

    #[test]
    fn twins_fold_into_the_icon_on_screen() {
        let mut s = Store::parse("0\ta|u:1\tMSI Afterburner\n1\ta|u:2\tMSI Afterburner\n0\tgd\\1.0\\g.exe|g:ab\tGoogle Drive\n0\te|g:01\tVolume\n0\te|g:02\tBluetooth\n");
        let live = ["a|u:3", "gd\\*\\g.exe|g:ab", "e|g:01", "e|g:02"];
        for id in &live[..2] {
            assert!(s.see_among(id, if id.starts_with('a') { "MSI Afterburner" } else { "Google Drive" }, &live));
        }
        assert!(s.drop_twins(&live));
        let ids: Vec<&str> = s.items.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, ["a|u:3", "gd\\*\\g.exe|g:ab", "e|g:01", "e|g:02"]);
        assert!(s.visible("a|u:3"), "it was in the Rail under an old id");
        assert!(!s.drop_twins(&live));
        // Two icons of one app on screen at once both stay.
        let mut t = Store::parse("0\ta|u:1\tX\n0\ta|u:2\tX\n");
        assert!(!t.drop_twins(&["a|u:1", "a|u:2"]));
        assert_eq!(t.items.len(), 2);
    }

    #[test]
    fn place_moves_and_shows() {
        let mut s = Store::parse("1\ta\t\n1\tb\t\n0\tc\t\n");
        s.place("c", true, Some("a"));
        assert_eq!(s.items.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), ["c", "a", "b"]);
        assert!(s.visible("c"));
        s.place("c", false, None);
        assert_eq!(s.items.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), ["a", "b", "c"]);
        assert!(!s.visible("c"));
        s.place("a", true, Some("a"));
        assert_eq!(s.items.len(), 3, "dropping on itself keeps every item");
        assert!(s.rank("b") < s.rank("c"));
    }

    #[test]
    fn drop_lands_before_the_first_icon_right_of_the_cursor() {
        let c = [(10.0, "a"), (36.0, "b"), (62.0, "c")];
        assert_eq!(drop_before(&c, 5.0).as_deref(), Some("a"));
        assert_eq!(drop_before(&c, 40.0).as_deref(), Some("c"));
        assert_eq!(drop_before(&c, 70.0), None);
    }

    #[test]
    fn set_image_only_fills_missing_images() {
        let mut m: Model<u8> = Model::default();
        m.apply(&parse(&payload(NIM_ADD, SIZE_V4, 1, 1, NIF_TIP, "x")).unwrap(), None);
        assert!(m.set_image(Key::Win(1, 1), 5));
        assert!(!m.set_image(Key::Win(1, 1), 6));
        assert_eq!(m.entries[0].image, Some(5));
    }

    #[test]
    fn overflow_keeps_room_for_the_chevron() {
        assert_eq!(fit(0, 26.0, 20.0, 500.0), (0, false));
        assert_eq!(fit(5, 26.0, 20.0, 130.0), (5, false));
        assert_eq!(fit(6, 26.0, 20.0, 130.0), (4, true));
        assert_eq!(fit(6, 26.0, 20.0, 10.0), (0, true));
    }
}
