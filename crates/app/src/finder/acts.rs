use super::io;
use super::window::{After, Focus, Win};
use crate::dock::menu::Item;
use crate::prefs::tr;
use nacre_core::finder::frame::Tool;
use nacre_core::finder::order::Key;
use nacre_core::finder::rename::{self, copy_name, free_name};
use nacre_core::finder::{trail, View, APPS, NETWORK, RECENTS, TRASH};
use nacre_core::spotfield::Field;
use nacre_core::symbols::Sym;
use nacre_platform::fileops::{self, Job, Report, Step};
use nacre_platform::{files, launch};
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::ClientToScreen;

const DEEPEST_UNDO: usize = 40;

mod id {
    pub const OPEN: usize = 1;
    pub const OPEN_WITH: usize = 2;
    pub const NEW_WINDOW: usize = 3;
    pub const TRASH: usize = 4;
    pub const INFO: usize = 5;
    pub const RENAME: usize = 6;
    pub const COMPRESS: usize = 7;
    pub const DUPLICATE: usize = 8;
    pub const LOOK: usize = 9;
    pub const COPY: usize = 10;
    pub const PASTE: usize = 11;
    pub const FOLDER: usize = 12;
    pub const COPY_PATH: usize = 13;
    pub const EMPTY_TRASH: usize = 14;
    pub const EXPLORER: usize = 15;
    pub const VIEW: usize = 30;
    pub const SORT: usize = 40;
    pub const PATH_BAR: usize = 50;
    pub const STATUS_BAR: usize = 51;
    pub const SIDE_BAR: usize = 52;
    pub const HIDDEN: usize = 53;
    pub const EJECT: usize = 54;
}

const SORTS: [(Key, &str); 4] = [(Key::Name, "Nama"), (Key::Kind, "Jenis"), (Key::Changed, "Tanggal Diubah"), (Key::Size, "Finder:Ukuran")];

fn view_name(v: View) -> (&'static str, Sym, &'static str) {
    match v {
        View::Icons => ("sebagai Ikon", Sym::GridLine, "Ctrl+1"),
        View::List => ("sebagai Daftar", Sym::ListLines, "Ctrl+2"),
        View::Columns => ("sebagai Kolom", Sym::ColumnsLine, "Ctrl+3"),
        View::Gallery => ("sebagai Galeri", Sym::GalleryLine, "Ctrl+4"),
    }
}

impl Win {
    pub fn fixed(&self) -> bool {
        [APPS, NETWORK, RECENTS, TRASH, nacre_core::finder::COMPUTER].contains(&self.desk.place())
    }

    pub fn chosen_paths(&self) -> Vec<String> {
        self.desk.chosen().into_iter().map(|e| e.path.clone()).collect()
    }

    pub fn open_path(&mut self, place: String, fresh: bool) {
        if fresh {
            self.after.push(After::Window(place));
            return;
        }
        if place != self.desk.place() || self.desk.searching() {
            self.clear_search();
            self.desk.go(&place);
            self.landed();
        }
    }

    pub fn open_chosen(&mut self) {
        let all: Vec<_> = self.desk.chosen().into_iter().cloned().collect();
        if self.desk.place() == TRASH {
            return;
        }
        let lone = all.len() == 1;
        for e in all {
            if !e.dir {
                self.after.push(After::Launch(e.path));
            } else if lone {
                self.open_path(e.path, false);
            } else {
                self.after.push(After::Window(e.path));
            }
        }
    }

    pub fn climb(&mut self) {
        if self.desk.up() {
            self.clear_search();
            self.landed();
        }
    }

    pub fn set_view(&mut self, v: View) {
        self.desk.show(v);
        self.stage.reset();
        if v == View::Gallery && self.desk.pick().is_empty() {
            self.desk.select(0, nacre_core::finder::desk::How::Only);
        }
        self.fetch();
        self.reveal();
    }

    pub fn trash(&mut self) {
        let all = self.chosen_paths();
        if !all.is_empty() && !self.fixed() {
            io::run(self.id(), Job::Trash(all));
        }
    }

    pub fn show_info(&mut self) {
        let path = self.chosen_paths().first().cloned().unwrap_or_else(|| self.desk.place().to_string());
        self.after.push(After::Info(path));
    }

    pub fn copy(&mut self, cut: bool) {
        let all = self.chosen_paths();
        if !all.is_empty() && fileops::copy(self.id(), &all, cut) {
            self.cut = if cut { all } else { Vec::new() };
        }
    }

    pub fn paste(&mut self) {
        let into = self.desk.target();
        if trail::is_virtual(&into) {
            return;
        }
        if let Some((from, cut)) = fileops::pasted(self.id()) {
            self.bring(from, into, cut);
            self.cut.clear();
        }
    }

    pub fn bring(&mut self, from: Vec<String>, into: String, moves: bool) {
        let (same, other): (Vec<String>, Vec<String>) = from.into_iter().partition(|p| trail::parent(p).as_deref() == Some(into.trim_end_matches('\\')) || trail::parent(p).as_deref() == Some(into.as_str()));
        if !moves && !same.is_empty() {
            self.clone_here(same, into.clone());
        }
        if !other.is_empty() {
            io::run(self.id(), if moves { Job::Move { from: other, into } } else { Job::Copy { from: other, into } });
        }
    }

    fn clone_here(&mut self, all: Vec<String>, into: String) {
        let word = tr("salinan");
        let mut made: Vec<String> = Vec::new();
        let named: Vec<(String, String)> = all
            .into_iter()
            .map(|p| {
                let dir = std::path::Path::new(&p).is_dir();
                let taken = |n: &str| made.iter().any(|m| m.eq_ignore_ascii_case(n)) || std::path::Path::new(&into).join(n).exists();
                let name = copy_name(trail::leaf(&p), dir, word, &taken);
                made.push(name.clone());
                (p, name)
            })
            .collect();
        io::run(self.id(), Job::CopyAs { from: named, into });
    }

    pub fn duplicate(&mut self) {
        let all = self.chosen_paths();
        let Some(into) = all.first().and_then(|p| trail::parent(p)).filter(|_| !self.fixed()) else { return };
        self.clone_here(all, into);
    }

    pub fn new_folder(&mut self) {
        let into = self.desk.target();
        if trail::is_virtual(&into) {
            return;
        }
        let name = free_name(tr("folder tanpa nama"), &|n| std::path::Path::new(&into).join(n).exists());
        self.name_next = Some(std::path::Path::new(&into).join(&name).to_string_lossy().to_string());
        io::run(self.id(), Job::NewFolder { into, name });
    }

    pub fn undo_last(&mut self) {
        if let Some(steps) = self.undo.pop() {
            io::run(self.id(), Job::Undo(steps));
        }
    }

    pub fn done(&mut self, report: Report, undoable: bool) {
        let fresh: Vec<String> = report.steps.iter().filter_map(|s| match s {
            Step::Moved { to, .. } => Some(to.clone()),
            Step::Made(p) => Some(p.clone()),
            Step::Binned { .. } => None,
        }).collect();
        if undoable && !report.steps.is_empty() {
            self.undo.push(report.steps);
            if self.undo.len() > DEEPEST_UNDO {
                self.undo.remove(0);
            }
        }
        if !fresh.is_empty() {
            self.desk.wish(fresh);
        }
        self.reload();
    }

    pub fn start_naming(&mut self) {
        if self.fixed() || self.desk.pick().len() != 1 {
            return;
        }
        let Some(i) = self.desk.pick().lead() else { return };
        let Some((name, dir)) = self.desk.entry(i).map(|e| (e.name.clone(), e.dir)) else { return };
        let mut f = Field::default();
        f.set(&name);
        f.place(0, false);
        f.place(rename::stem_len(&name, dir), true);
        self.naming = Some((i, f));
        self.focus = Focus::Name;
        self.reveal();
    }

    pub fn end_naming(&mut self, keep: bool) {
        self.focus = Focus::Body;
        let Some((i, f)) = self.naming.take() else { return };
        let name = f.text().trim().to_string();
        let Some(e) = self.desk.entry(i).cloned().filter(|e| keep && e.name != name) else { return };
        if rename::check(&name).is_err() {
            nacre_platform::log::line("finder", "nama baru ditolak");
            return;
        }
        io::run(self.id(), Job::Rename { path: e.path, name });
    }

    pub fn name_arrived(&mut self) {
        let Some(path) = self.name_next.clone() else { return };
        self.desk.wish(vec![path.clone()]);
        if self.chosen_paths() == [path] {
            self.name_next = None;
            self.start_naming();
        }
    }

    pub fn clear_search(&mut self) {
        self.search.clear();
        self.reach.scope = Default::default();
        self.desk.found(None);
        if self.focus == Focus::Search {
            self.focus = Focus::Body;
        }
    }

    pub fn run_search(&mut self) {
        if self.search.is_empty() {
            self.desk.found(None);
            return;
        }
        self.ticket = self.ticket.wrapping_add(1);
        io::search(self.id(), self.ticket, self.search_root(), self.search.text().to_string(), self.hidden);
    }

    pub fn use_tool(&mut self, t: Tool) {
        match t {
            Tool::Back => self.walk(true),
            Tool::Forward => self.walk(false),
            Tool::View(v) => self.set_view(v),
            Tool::Group => {
                let items = self.sort_items();
                self.drop_menu(items, self.frame.group.map(|a| (a.x, a.bottom())));
            }
            Tool::More => {
                let at = self.frame.more_slots().last().map(|(_, a)| (a.x, a.bottom()));
                let items = if self.desk.pick().is_empty() { self.empty_items() } else { self.item_items() };
                self.drop_menu(items, at);
            }
            Tool::Share => {
                let at = self.frame.more_slots().first().map(|(_, a)| (a.x, a.bottom()));
                self.drop_menu(vec![Item::action(id::COPY, tr("Salin"), true).with_sym(Some(Sym::Copy)), Item::action(id::COPY_PATH, tr("Salin sebagai Path"), true).with_sym(Some(Sym::Doc))], at);
            }
            Tool::Tag | Tool::Search => {}
        }
    }

    fn drop_menu(&mut self, items: Vec<Item>, at: Option<(f32, f32)>) {
        let Some((x, y)) = at else { return };
        let d = self.ink.d;
        self.pop(items, (x * d) as i32, ((y + 6.0) * d) as i32);
    }

    fn pop(&mut self, items: Vec<Item>, x: i32, y: i32) {
        let mut p = POINT { x, y };
        unsafe {
            let _ = ClientToScreen(self.hwnd, &mut p);
        }
        self.menu_for = self.chosen_paths();
        let (comp, gfx) = (self.comp.clone(), self.ink.gfx.clone());
        if let Some(m) = self.menu() {
            let _ = m.show_below(&comp, &gfx, items, p.x, p.y);
        }
    }

    fn sort_items(&self) -> Vec<Item> {
        let order = self.desk.order();
        let mut out = vec![Item::heading(tr("Urutkan Menurut"))];
        out.extend(SORTS.iter().enumerate().map(|(i, (k, name))| Item::action(id::SORT + i, tr(name), true).checked(order.key == *k)));
        out
    }

    fn view_items(&self) -> Vec<Item> {
        let mut out: Vec<Item> = View::ALL
            .into_iter()
            .enumerate()
            .map(|(i, v)| {
                let (name, sym, key) = view_name(v);
                Item::action(id::VIEW + i, tr(name), true).with_sym(Some(sym)).with_accel(key).checked(self.desk.view() == v)
            })
            .collect();
        out.push(Item::separator());
        out.push(Item::action(id::SIDE_BAR, tr("Bar Samping"), true).with_accel("Ctrl+Alt+S").checked(self.side_on));
        out.push(Item::action(id::PATH_BAR, tr("Bar Path"), true).with_accel("Ctrl+Alt+P").checked(self.path_on));
        out.push(Item::action(id::STATUS_BAR, tr("Bar Status"), true).with_accel("Ctrl+/").checked(self.status_on));
        out.push(Item::action(id::HIDDEN, tr("Item Tersembunyi"), true).with_accel("Ctrl+Shift+.").checked(self.hidden));
        out
    }

    fn empty_items(&self) -> Vec<Item> {
        if self.desk.place() == TRASH {
            return vec![Item::action(id::EMPTY_TRASH, tr("Kosongkan Sampah…"), !self.desk.is_empty()).with_sym(Some(Sym::Trash))];
        }
        let free = !self.fixed();
        vec![
            Item::action(id::FOLDER, tr("Folder Baru"), free).with_sym(Some(Sym::FolderPlus)).with_accel("Ctrl+Shift+N"),
            Item::separator(),
            Item::action(id::INFO, tr("Dapatkan Info"), free).with_sym(Some(Sym::Info)).with_accel("Ctrl+I"),
            Item::separator(),
            Item::action(id::PASTE, tr("Tempel Item"), free && fileops::can_paste()).with_sym(Some(Sym::Clipboard)).with_accel("Ctrl+V"),
            Item::separator(),
            Item::action(0, tr("Finder:Tampilan"), true).with_sym(Some(Sym::GridLine)).with_sub(self.view_items()),
            Item::action(0, tr("Urutkan Menurut"), true).with_sym(Some(Sym::Sort)).with_sub(self.sort_items().split_off(1)),
            Item::separator(),
            Item::action(id::EXPLORER, tr("Buka di File Explorer"), free).with_sym(Some(Sym::Windows)),
        ]
    }

    fn item_items(&self) -> Vec<Item> {
        let all = self.desk.chosen();
        let one = all.len() == 1;
        let dir = all.iter().all(|e| e.dir);
        let free = !self.fixed();
        let place = self.desk.place();
        if place == TRASH {
            return vec![Item::action(id::EMPTY_TRASH, tr("Kosongkan Sampah…"), true).with_sym(Some(Sym::Trash))];
        }
        let name = match all.as_slice() {
            [e] => format!("{} \u{201C}{}\u{201D}", tr("Kompres"), e.name),
            _ => format!("{} {} {}", tr("Kompres"), all.len(), tr("Item")),
        };
        let mut out = vec![Item::action(id::OPEN, tr("Buka"), true).with_sym(Some(Sym::FolderGo)).with_accel("Ctrl+O")];
        if dir {
            out.push(Item::action(id::NEW_WINDOW, tr("Buka di Jendela Baru"), true).with_sym(Some(Sym::Windows)));
        } else {
            out.push(Item::action(id::OPEN_WITH, tr("Buka Dengan…"), one && place != APPS).with_sym(Some(Sym::Expand)));
        }
        out.push(Item::separator());
        out.push(Item::action(id::TRASH, tr("Pindahkan ke Sampah"), free).with_sym(Some(Sym::Trash)).with_accel("Del"));
        out.push(Item::separator());
        out.push(Item::action(id::INFO, tr("Dapatkan Info"), true).with_sym(Some(Sym::Info)).with_accel("Ctrl+I"));
        out.push(Item::action(id::RENAME, tr("Ganti Nama"), one && free).with_sym(Some(Sym::Pencil)).with_accel("Enter"));
        out.push(Item::action(id::COMPRESS, &name, free).with_sym(Some(Sym::Bag)));
        out.push(Item::action(id::DUPLICATE, tr("Duplikat"), free).with_sym(Some(Sym::Docs)).with_accel("Ctrl+D"));
        out.push(Item::action(id::LOOK, tr("Lihat Cepat"), one).with_sym(Some(Sym::Viewfinder)).with_accel(tr("Spasi")));
        out.push(Item::separator());
        out.push(Item::action(id::COPY, tr("Salin"), true).with_sym(Some(Sym::Copy)).with_accel("Ctrl+C"));
        out.push(Item::action(id::COPY_PATH, tr("Salin sebagai Path"), true).with_sym(Some(Sym::Doc)));
        out
    }

    pub fn item_menu(&mut self, x: i32, y: i32) {
        let items = self.item_items();
        self.pop(items, x, y);
    }

    pub fn empty_menu(&mut self, x: i32, y: i32) {
        let items = self.empty_items();
        self.pop(items, x, y);
    }

    pub fn side_menu(&mut self, place: String, x: i32, y: i32) {
        let mut items = vec![Item::action(id::NEW_WINDOW, tr("Buka di Jendela Baru"), true).with_sym(Some(Sym::Windows))];
        if place == TRASH {
            items.push(Item::separator());
            items.push(Item::action(id::EMPTY_TRASH, tr("Kosongkan Sampah…"), true).with_sym(Some(Sym::Trash)));
        } else if !trail::is_virtual(&place) {
            items.push(Item::action(id::INFO, tr("Dapatkan Info"), true).with_sym(Some(Sym::Info)));
        }
        if let Some(r) = self.side.rows.iter().find(|r| r.loose && r.place == place) {
            let name = format!("{} \u{201C}{}\u{201D}", tr("Keluarkan"), r.label);
            items.push(Item::separator());
            items.push(Item::action(id::EJECT, &name, true).with_sym(Some(Sym::Eject)));
        }
        self.pop(items, x, y);
        self.menu_for = vec![place];
    }

    pub fn picked(&mut self, what: usize) {
        if let Some(m) = &self.menu {
            m.hide();
        }
        let all = self.menu_for.clone();
        match what {
            id::OPEN => self.open_chosen(),
            id::OPEN_WITH => {
                if let Some(p) = all.first() {
                    launch::show("rundll32.exe", &format!("shell32.dll,OpenAs_RunDLL {p}"));
                }
            }
            id::NEW_WINDOW => self.after.extend(all.into_iter().map(After::Window)),
            id::TRASH => self.trash(),
            id::INFO => {
                let path = all.into_iter().next().unwrap_or_else(|| self.desk.target());
                self.after.push(After::Info(path));
            }
            id::RENAME => self.start_naming(),
            id::COMPRESS => self.compress(all),
            id::DUPLICATE => self.duplicate(),
            id::LOOK => crate::quicklook::toggle(),
            id::COPY => self.copy(false),
            id::PASTE => self.paste(),
            id::FOLDER => self.new_folder(),
            id::COPY_PATH => {
                nacre_platform::clipboard::copy_text(&all.join("\r\n"));
            }
            id::EMPTY_TRASH => {
                let owner = self.id();
                io::off(move || {
                    files::empty_trash(owner);
                    io::post(owner, io::WM_STIR);
                });
            }
            id::EJECT => self.after.extend(all.into_iter().map(After::Eject)),
            id::EXPLORER => super::catch::original(&self.desk.target()),
            id::PATH_BAR => self.path_on = !self.path_on,
            id::STATUS_BAR => self.status_on = !self.status_on,
            id::SIDE_BAR => self.side_on = !self.side_on,
            id::HIDDEN => {
                self.hidden = !self.hidden;
                self.reload();
            }
            n if (id::VIEW..id::VIEW + 4).contains(&n) => {
                if let Some(v) = View::ALL.get(n - id::VIEW) {
                    self.set_view(*v);
                }
            }
            n if (id::SORT..id::SORT + SORTS.len()).contains(&n) => {
                if let Some((k, _)) = SORTS.get(n - id::SORT) {
                    self.desk.sort_by(*k);
                }
            }
            _ => {}
        }
    }

    fn compress(&mut self, all: Vec<String>) {
        let Some(first) = all.first() else { return };
        let Some(at) = trail::parent(first) else { return };
        let stem = match all.as_slice() {
            [one] => trail::leaf(one).to_string(),
            _ => tr("Arsip").to_string(),
        };
        let name = rename::numbered(&stem, ".zip", &|n| std::path::Path::new(&at).join(n).exists());
        let names: Vec<String> = all.iter().map(|p| trail::leaf(p).to_string()).collect();
        self.desk.wish(vec![std::path::Path::new(&at).join(&name).to_string_lossy().to_string()]);
        io::zip(self.id(), at, name, names);
    }
}
