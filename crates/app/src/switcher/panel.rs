use super::apps::App;
use crate::label::Label;
use crate::lift::Lift;
use crate::popup::Popup;
use crate::{motion, prefs};
use nacre_core::iconplate;
use nacre_core::settings::Look;
use nacre_core::switcher::{Row, NAME_PX, PICK_RADIUS};
use nacre_platform::icons::{self, Bitmap, Worker};
use nacre_platform::monitors;
use nacre_platform::text::{snap, Style};
use nacre_ui::gfx::Gfx;
use nacre_ui::glass::GlassParams;
use std::collections::HashMap;
use windows::core::w;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Color;
use windows::UI::Composition::{CompositionDrawingSurface, CompositionStretch, Compositor, SpriteVisual};
use windows_core::Result;
use windows_numerics::{Vector2, Vector3};

const BODY: f32 = 103.0;
const NAME_WEIGHT: i32 = 600;
const NAME_INK: f32 = 0.88;
const PICK_ON_LIGHT: u8 = 67;
const PICK_ON_DARK: u8 = 58;
const FADE_MS: u32 = 120;

#[derive(Default)]
pub struct Art {
    px: i32,
    worker: Option<Worker>,
    ready: HashMap<String, CompositionDrawingSurface>,
}

impl Art {
    pub fn forget(&mut self) {
        *self = Art::default();
    }

    fn ask(&mut self, px: i32, apps: &[App], notify: impl Fn() + Send + 'static) {
        if self.px != px || self.worker.is_none() {
            self.ready.clear();
            self.px = px;
            self.worker = Some(icons::spawn_dressed_worker(px, dress, notify));
        }
        if let Some(w) = &self.worker {
            for a in apps {
                let _ = w.requests.send(a.path.clone());
            }
        }
    }

    pub fn take(&mut self, gfx: &Gfx) -> bool {
        let Some(w) = &self.worker else { return false };
        let mut fresh = false;
        while let Ok((path, bmp)) = w.results.try_recv() {
            let n = self.px.max(1) as u32;
            let b = bmp.unwrap_or_else(|| Bitmap { w: n, h: n, bgra: iconplate::generic(n) });
            if let Ok(s) = gfx.surface_from_bgra(b.w, b.h, &b.bgra) {
                self.ready.insert(path, s);
                fresh = true;
            }
        }
        fresh
    }
}

pub fn dress(path: &str, mut b: Bitmap) -> Bitmap {
    if b.w != b.h || icons::is_themed(path) {
        return b;
    }
    let p = prefs::get();
    if p.dock_plates {
        b.bgra = iconplate::plate(&b.bgra, b.w);
    }
    b.bgra = iconplate::style_icon_v(&b.bgra, p.icon_style, p.icon_tint, prefs::icon_dark());
    b
}

pub struct Panel {
    popup: Popup,
    lift: Option<Lift>,
    comp: Compositor,
    gfx: Gfx,
    look: Look,
    row: Row,
    dpi: f32,
    pick: SpriteVisual,
    icons: Vec<SpriteVisual>,
    name: Option<SpriteVisual>,
}

impl Panel {
    pub fn new(comp: &Compositor, proc: WNDPROC) -> Result<Panel> {
        let look = prefs::row_look();
        let popup = Popup::new(comp, w!("AbraSwitcher"), proc, WINDOW_EX_STYLE(0), prefs::apply(GlassParams::dark((10.0, 10.0), 10.0), &look))?;
        let pick = comp.CreateSpriteVisual()?;
        popup.content.Children()?.InsertAtTop(&pick)?;
        Ok(Panel {
            popup,
            lift: Lift::new(comp).ok(),
            comp: comp.clone(),
            gfx: Gfx::shared(comp)?,
            look,
            row: Row::new(0, 0.0),
            dpi: 1.0,
            pick,
            icons: Vec::new(),
            name: None,
        })
    }

    pub fn owns(&self, hwnd: HWND) -> bool {
        self.popup.hwnd == hwnd
    }

    pub fn fill(&mut self, apps: &[App], art: &mut Art, notify: impl Fn() + Send + 'static) -> Result<()> {
        let mon = monitors::under_cursor();
        let dpi = mon.scale();
        self.dpi = dpi;
        self.row = Row::new(apps.len(), mon.area.w as f32 / dpi);
        let (w, h) = ((self.row.w * dpi).round() as i32, (self.row.h * dpi).round() as i32);
        self.popup.set_rect(mon.area.x + (mon.area.w - w) / 2, mon.area.y + (mon.area.h - h) / 2, w, h)?;
        self.popup.panel.set_radius(self.row.radius() * dpi)?;
        let kids = self.popup.content.Children()?;
        for old in self.icons.drain(..) {
            kids.Remove(&old)?;
        }
        let side = (BODY / iconplate::BODY * self.row.scale * dpi).round().max(1.0);
        art.ask(side as i32, apps, notify);
        for i in 0..apps.len() {
            let (x, y, s) = self.row.icon(i);
            let v = self.comp.CreateSpriteVisual()?;
            v.SetSize(Vector2 { X: side, Y: side })?;
            v.SetOffset(Vector3 { X: snap((x + s / 2.0) * dpi - side / 2.0), Y: snap((y + s / 2.0) * dpi - side / 2.0), Z: 0.0 })?;
            kids.InsertAtTop(&v)?;
            self.icons.push(v);
        }
        self.paint(apps, art)
    }

    pub fn paint(&self, apps: &[App], art: &Art) -> Result<()> {
        for (v, a) in self.icons.iter().zip(apps) {
            if let Some(s) = art.ready.get(&a.path) {
                let b = self.comp.CreateSurfaceBrushWithSurface(s)?;
                b.SetStretch(CompositionStretch::Uniform)?;
                v.SetBrush(&b)?;
            }
        }
        Ok(())
    }

    pub fn choose(&mut self, i: usize, title: &str) -> Result<()> {
        let dpi = self.dpi;
        let (x, y, s) = self.row.pick(i);
        let side = (s * dpi).round();
        let size = Vector2 { X: side, Y: side };
        self.pick.SetOffset(Vector3 { X: snap(x * dpi), Y: snap(y * dpi), Z: 0.0 })?;
        self.pick.SetSize(size)?;
        let tone = if self.look.dark { Color { A: PICK_ON_DARK, R: 255, G: 255, B: 255 } } else { Color { A: PICK_ON_LIGHT, R: 0, G: 0, B: 0 } };
        self.pick.SetBrush(&self.comp.CreateColorBrushWithColor(tone)?)?;
        self.pick.SetClip(&crate::dock::rounded_clip(&self.comp, side, side, PICK_RADIUS * self.row.scale * dpi)?)?;
        let kids = self.popup.content.Children()?;
        if let Some(old) = self.name.take() {
            kids.Remove(&old)?;
        }
        let style = Style { px: (NAME_PX * dpi).round() as i32, weight: NAME_WEIGHT };
        let room = (self.row.w - 2.0 * self.row.name_margin()) * dpi;
        let Some(name) = Label::new(&self.comp, &self.gfx, title, &style, self.look.fg, room) else { return Ok(()) };
        name.at(self.row.name_x(i, name.w / dpi) * dpi, self.row.name_y() * dpi - name.h / 2.0)?;
        name.sprite.SetOpacity(NAME_INK)?;
        kids.InsertAtTop(&name.sprite)?;
        self.name = Some(name.sprite);
        Ok(())
    }

    pub fn show(&mut self) {
        self.popup.show();
        if let Some(l) = self.lift.as_mut() {
            let _ = l.show(&self.gfx, self.popup.hwnd, self.popup.rect, self.row.radius(), self.dpi, false);
        }
    }

    pub fn hit(&self, x: i32, y: i32) -> Option<usize> {
        self.row.hit(x as f32 / self.dpi, y as f32 / self.dpi)
    }

    pub fn fade(&self) -> u32 {
        if prefs::get().reduce_motion {
            return 0;
        }
        let _ = motion::scalar(&self.comp, self.popup.root(), "Opacity", 1.0, 0.0, FADE_MS);
        if let Some(l) = &self.lift {
            let _ = l.fade(1.0, 0.0, FADE_MS);
        }
        FADE_MS
    }
}

impl Drop for Panel {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.popup.hwnd);
        }
    }
}
