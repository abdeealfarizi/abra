use crate::prefs;
use nacre_core::docicon::{self, Page};
use nacre_core::finder::trail::leaf;
use nacre_core::foldericon::{self, Mark};
use nacre_core::iconplate;
use nacre_platform::icons::{self, Bitmap};
use nacre_platform::{assoc, text};
use nacre_ui::gfx::Gfx;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use windows::UI::Composition::CompositionDrawingSurface;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

const HANDS: usize = 3;
const KEEP: usize = 400;
const RAW: u32 = 256;
const QUEUE: usize = 1000;
const SHOWN: usize = 1200;

static STORE: Mutex<Vec<(String, Arc<Bitmap>)>> = Mutex::new(Vec::new());

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    App,
    File,
    Photo,
    Folder(Option<Mark>),
}

struct Job {
    key: String,
    path: String,
    px: i32,
    look: Look,
    dark: bool,
}

pub type Picture = (CompositionDrawingSurface, f32, f32);
type Done = (String, Option<Arc<Bitmap>>);

#[derive(Default)]
struct Pile {
    jobs: Mutex<Vec<Job>>,
    bell: Condvar,
}

impl Pile {
    fn push(&self, job: Job) -> Vec<String> {
        let mut all = guard(&self.jobs);
        all.push(job);
        let extra = all.len().saturating_sub(QUEUE);
        let lost = all.drain(..extra).map(|j| j.key).collect();
        self.bell.notify_one();
        lost
    }

    fn next(&self, alive: &AtomicBool) -> Option<Job> {
        let mut all = guard(&self.jobs);
        loop {
            if !alive.load(Ordering::Relaxed) {
                return None;
            }
            if let Some(j) = all.pop() {
                return Some(j);
            }
            all = self.bell.wait(all).unwrap_or_else(|e| e.into_inner());
        }
    }
}

pub struct Pics {
    jobs: Arc<Pile>,
    done: Arc<Mutex<Vec<Done>>>,
    alive: Arc<AtomicBool>,
    pub waiting: Arc<AtomicBool>,
    surfaces: HashMap<String, Option<Picture>>,
}

fn guard<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn mac_folder(px: u32, mark: Option<Mark>) -> Bitmap {
    Bitmap { w: px, h: px, bgra: foldericon::render(px as usize, mark) }
}

fn emblem(name: &str, side: u32) -> Option<Bitmap> {
    let app = assoc::app_for(docicon::ending(name)?)?;
    let b = icons::load(&app, RAW as i32).filter(|b| b.w == RAW && b.h == RAW)?;
    Some(Bitmap { w: side, h: side, bgra: iconplate::trimmed(&b.bgra, RAW, side) })
}

fn paper(name: &str, side: u32) -> Bitmap {
    let page = docicon::page_for(name);
    let n = side as usize;
    let mut bgra = docicon::render(n, page);
    let at = |c: f32, w: u32| (c * side as f32 - w as f32 / 2.0).round() as i32;
    if page == Page::Blank {
        if let Some(b) = emblem(name, ((docicon::EMBLEM.2 * side as f32).round() as u32).max(6)) {
            docicon::lay(&mut bgra, n, &b.bgra, (b.w as usize, b.h as usize), (at(docicon::EMBLEM.0, b.w), at(docicon::EMBLEM.1, b.h)), 1.0);
        }
    }
    if let Some(word) = docicon::label(name).filter(|_| docicon::has_label(n)) {
        let style = text::Style { px: (docicon::LABEL_SIZE * side as f32).round() as i32, weight: 700 };
        let (w, h) = text::measure(&word, &style);
        let w = w + style.px;
        if let Some(mut t) = text::render(&word, &style, w, h) {
            for p in t.bgra.as_chunks_mut::<4>().0 {
                let a = p[3] as u32;
                let [r, g, b] = docicon::LABEL_RGB;
                p.copy_from_slice(&[(b as u32 * a / 255) as u8, (g as u32 * a / 255) as u8, (r as u32 * a / 255) as u8, a as u8]);
            }
            docicon::lay(&mut bgra, n, &t.bgra, (t.w as usize, t.h as usize), (at(0.5, t.w), at(docicon::LABEL_Y, t.h)), 1.0);
        }
    }
    Bitmap { w: side, h: side, bgra }
}

fn plain_folder(path: &str) -> bool {
    let root = path.len() <= 3 && path.contains(':');
    !root && path.contains('\\') && std::path::Path::new(path).is_dir()
}

fn draw(job: &Job) -> Option<Bitmap> {
    let side = job.px.max(1) as u32;
    if let Look::Folder(mark) = job.look {
        return Some(mac_folder(side, mark));
    }
    if job.look == Look::Photo {
        return Some(icons::preview(&job.path, job.px).map_or_else(|| paper(leaf(&job.path), side), |b| icons::fit(b, side)));
    }
    if icons::is_themed(&job.path) {
        return icons::load(&job.path, job.px);
    }
    let p = prefs::get();
    let n = RAW.max(job.px as u32);
    if job.look == Look::File {
        if plain_folder(&job.path) {
            return Some(mac_folder(side, foldericon::mark_for(leaf(&job.path))));
        }
        if std::path::Path::new(&job.path).is_file() {
            return Some(paper(leaf(&job.path), side));
        }
        let b = icons::load(&job.path, n as i32)?;
        if b.w != n || b.h != n {
            return Some(icons::fit(b, side));
        }
        return Some(Bitmap { w: side, h: side, bgra: iconplate::trimmed(&b.bgra, n, side) });
    }
    let mut b = icons::load(&job.path, n as i32).filter(|b| b.w == n && b.h == n);
    if p.dock_plates {
        let bgra = b.map_or_else(|| iconplate::generic(n), |b| iconplate::plate(&b.bgra, n));
        b = Some(Bitmap { w: n, h: n, bgra });
    }
    let b = b?;
    let small = iconplate::resample(&b.bgra, n, side);
    Some(Bitmap { w: side, h: side, bgra: iconplate::style_icon_v(&small, p.icon_style, p.icon_tint, job.dark) })
}

fn work(jobs: Arc<Pile>, done: Arc<Mutex<Vec<Done>>>, alive: Arc<AtomicBool>, waiting: Arc<AtomicBool>, notify: Arc<dyn Fn() + Send + Sync>) {
    let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() };
    while let Some(job) = jobs.next(&alive) {
        let pic = draw(&job).map(Arc::new);
        if let Some(p) = &pic {
            let mut store = guard(&STORE);
            if store.len() >= KEEP {
                store.drain(..KEEP / 4);
            }
            store.push((job.key.clone(), p.clone()));
        }
        guard(&done).push((job.key, pic));
        if !waiting.swap(true, Ordering::AcqRel) {
            notify();
        }
    }
    if com {
        unsafe { CoUninitialize() };
    }
}

fn key_for(path: &str, px: i32, look: Look) -> String {
    let p = prefs::get();
    format!("{px}|{look:?}|{}|{:?}|{:?}|{}|{:?}|{}|{path}", p.dock_plates, p.icon_style, p.icon_tint, prefs::icon_dark(), p.icon_pack, nacre_platform::iconpack::stamp())
}

pub fn at_once(path: &str, px: i32, look: Look) -> Arc<Bitmap> {
    let key = key_for(if matches!(look, Look::Folder(_)) { "" } else { path }, px, look);
    if let Some(b) = guard(&STORE).iter().find(|(k, _)| *k == key).map(|(_, b)| b.clone()) {
        return b;
    }
    Arc::new(match look {
        Look::Folder(mark) => mac_folder(px.max(1) as u32, mark),
        _ => paper(leaf(path), px.max(1) as u32),
    })
}

fn upload(gfx: &Gfx, b: &Bitmap) -> Option<Picture> {
    gfx.surface_from_bgra(b.w, b.h, &b.bgra).ok().map(|s| (s, b.w as f32, b.h as f32))
}

impl Pics {
    pub fn new(notify: impl Fn() + Send + Sync + 'static) -> Pics {
        let jobs = Arc::new(Pile::default());
        let notify: Arc<dyn Fn() + Send + Sync> = Arc::new(notify);
        let (done, alive, waiting) = (Arc::new(Mutex::new(Vec::new())), Arc::new(AtomicBool::new(true)), Arc::new(AtomicBool::new(false)));
        for _ in 0..HANDS {
            let (rx, done, alive, waiting, notify) = (jobs.clone(), done.clone(), alive.clone(), waiting.clone(), notify.clone());
            std::thread::spawn(move || work(rx, done, alive, waiting, notify));
        }
        Pics { jobs, done, alive, waiting, surfaces: HashMap::new() }
    }

    pub fn get(&mut self, gfx: &Gfx, path: &str, px: i32, look: Look) -> Option<Picture> {
        let dark = prefs::icon_dark();
        let path = if matches!(look, Look::Folder(_)) { "" } else { path };
        let key = key_for(path, px, look);
        if let Some(s) = self.surfaces.get(&key) {
            return s.clone();
        }
        let kept = guard(&STORE).iter().find(|(k, _)| *k == key).map(|(_, b)| b.clone());
        let surface = kept.and_then(|b| upload(gfx, &b));
        if surface.is_none() {
            for lost in self.jobs.push(Job { key: key.clone(), path: path.to_string(), px, look, dark }) {
                self.surfaces.remove(&lost);
            }
        }
        if self.surfaces.len() > SHOWN {
            self.surfaces.retain(|_, s| s.is_none());
        }
        self.surfaces.insert(key, surface.clone());
        surface
    }

    pub fn collect(&mut self, gfx: &Gfx) -> bool {
        self.waiting.store(false, Ordering::Release);
        let fresh: Vec<Done> = guard(&self.done).drain(..).collect();
        let any = fresh.iter().any(|(_, b)| b.is_some());
        for (key, pic) in fresh {
            if let Some(b) = pic {
                self.surfaces.insert(key, upload(gfx, &b));
            }
        }
        any
    }
}

impl Drop for Pics {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::Relaxed);
        self.jobs.bell.notify_all();
    }
}
