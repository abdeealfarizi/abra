use super::{
    col, lang, sched_monday_first, today_date, visible_cap_for,
    HitAction, HitRegion, Mgr, Rect, SchedPalette, GREEN, RED,
};
use crate::prefs;
use nacre_core::desk_data;
use nacre_core::i18n::Lang;
use nacre_core::island::calendar;
use nacre_core::lunar;
use nacre_core::schedule::{self, Entry, EntryKind, ScheduleView, ViewMode};
use nacre_core::symbols::Sym;
use nacre_core::timetable::{self, TIMETABLE_COLORS};
use nacre_core::todo::{civil_from_days, days_from_civil};
use nacre_core::widgets::Kind;
use nacre_platform::time;
use windows::UI::Color;
use windows::UI::Composition::ContainerVisual;

fn vi_weekday_hdr(wd: u32, cur_lang: Lang) -> &'static str {
    if cur_lang == Lang::Vi {
        match wd % 7 {
            0 => "CN",
            1 => "Thứ 2",
            2 => "Thứ 3",
            3 => "Thứ 4",
            4 => "Thứ 5",
            5 => "Thứ 6",
            _ => "Thứ 7",
        }
    } else {
        calendar::weekday_short(wd, cur_lang)
    }
}

fn entry_block_color(e: &Entry) -> u8 {
    match &e.kind {
        EntryKind::Block { color, .. } => *color % 8,
        EntryKind::Event { color_idx, .. } => (*color_idx + 2) % 8,
        EntryKind::Task { late: true, .. } => 5,
        EntryKind::Task { .. } => 3,
    }
}

fn entry_end_min(e: &Entry) -> Option<u32> {
    match &e.kind {
        EntryKind::Block { end_min, .. } => *end_min,
        EntryKind::Event { minutes, .. } if *minutes > 0 => e.minute.map(|m| (m + *minutes).min(1440)),
        _ => None,
    }
}

impl Mgr {
    pub(super) fn upcoming_deadlines(&self) -> Vec<(u32, String, i64, schedule::Date)> {
        let today = today_date();
        let today_d = days_from_civil(today.0, today.1, today.2);
        crate::tasks::with(|list| {
            let mut out: Vec<(u32, String, i64, schedule::Date)> = list
                .tasks
                .iter()
                .filter(|t| !t.done)
                .filter_map(|t| {
                    let day = t.date_day()?;
                    let diff = day - today_d;
                    if diff >= -7 {
                        Some((t.id, t.text.clone(), diff, civil_from_days(day)))
                    } else {
                        None
                    }
                })
                .collect();
            out.sort_by_key(|(id, _, diff, _)| (*diff, *id));
            out
        })
    }

    fn wrap_lines(&self, text: &str, px: f32, weight: i32, max_w: f32, max_lines: usize) -> Vec<String> {
        let mut lines = Vec::new();
        for para in text.split('\n') {
            if para.is_empty() {
                lines.push(String::new());
                if lines.len() >= max_lines {
                    break;
                }
                continue;
            }
            let mut cur = String::new();
            for word in para.split(' ') {
                let cand = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
                if self.text_width(&cand, px, weight) <= max_w {
                    cur = cand;
                } else {
                    if !cur.is_empty() {
                        lines.push(std::mem::take(&mut cur));
                        if lines.len() >= max_lines {
                            break;
                        }
                    }
                    if self.text_width(word, px, weight) <= max_w {
                        cur = word.to_string();
                    } else {
                        let mut part = String::new();
                        for ch in word.chars() {
                            let next = format!("{part}{ch}");
                            if self.text_width(&next, px, weight) > max_w && !part.is_empty() {
                                lines.push(std::mem::take(&mut part));
                                if lines.len() >= max_lines {
                                    break;
                                }
                            }
                            part.push(ch);
                        }
                        cur = part;
                    }
                }
            }
            if lines.len() >= max_lines {
                break;
            }
            lines.push(cur);
            if lines.len() >= max_lines {
                break;
            }
        }
        if lines.is_empty() {
            lines.push(String::new());
        }
        lines
    }

    /// Image 2 Weekly Timetable View: 7 color-coded day columns with Vietnamese Lunar dates
    /// at the top, followed by the selected day's ("Hôm nay") 2-column color-matched timeline.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_timetable_week(
        &mut self,
        p: &ContainerVisual,
        w: f32,
        h: f32,
        pal: &SchedPalette,
        view: &ScheduleView,
        today: schedule::Date,
        entries: &[Entry],
        scroll: usize,
        visible_cap: usize,
        preview: bool,
        hover_hit: Option<&HitAction>,
        hits: &mut Vec<HitRegion>,
    ) -> Option<Rect> {
        let d = self.dpi;
        let current_lang = lang();
        let pref = prefs::get();
        let monday_first = sched_monday_first();
        let is_wide = w >= 420.0 * d;
        let pad = if is_wide { 12.0 * d } else { 10.0 * d };
        let dark_surface = pal.dark || pal.crystal || pal.clear;
        let is_adding = view.adding.is_some();

        // 1. Compact Header Bar (y = 6..27 dp)
        let hdr_cy = 16.5 * d;
        let add_r: Rect = (w - pad - 19.0 * d, hdr_cy - 9.5 * d, 19.0 * d, 19.0 * d);
        let add_act = if is_adding { HitAction::CancelAdd } else { HitAction::StartAdd };
        let add_hov = hover_hit == Some(&add_act);
        let add_fill = if is_adding {
            col(RED, if add_hov { 245 } else { 205 })
        } else if add_hov {
            col(pal.accent, 245)
        } else if dark_surface {
            Color { A: 58, R: 255, G: 255, B: 255 }
        } else {
            col(pal.accent, 38)
        };
        let add_fg = if is_adding || add_hov || dark_surface { [255, 255, 255] } else { pal.accent };
        let _ = self.rr(p, add_r, 9.5 * d, add_fill);
        self.sym(p, if is_adding { Sym::Close } else { Sym::Plus }, add_r.0 + add_r.2 / 2.0, add_r.1 + add_r.3 / 2.0, 8.8 * d, add_fg, 1.0);
        hits.push(HitRegion { rect: add_r, action: add_act });

        let pill_w = if is_wide { 126.0 * d } else { 104.0 * d };
        let pill_r: Rect = (add_r.0 - pill_w - 6.0 * d, hdr_cy - 8.5 * d, pill_w, 17.0 * d);
        self.draw_mode_pills(p, pill_r, view.mode, true, pal, hover_hit, hits);

        let next_r: Rect = (pill_r.0 - 21.0 * d, hdr_cy - 8.5 * d, 17.0 * d, 17.0 * d);
        let prev_r: Rect = (next_r.0 - 19.0 * d, hdr_cy - 8.5 * d, 17.0 * d, 17.0 * d);
        for (br, sym, delta) in [(prev_r, Sym::ChevronLeft, -1), (next_r, Sym::ChevronRight, 1)] {
            let act = HitAction::StepNav(delta);
            let hov = hover_hit == Some(&act);
            let _ = self.rr(p, br, 8.5 * d, if hov { pal.btn_hover } else { pal.btn_bg });
            self.sym(p, sym, br.0 + br.2 / 2.0, br.1 + br.3 / 2.0, 8.2 * d, pal.fg, if hov { 1.0 } else { 0.78 });
            hits.push(HitRegion { rect: br, action: act });
        }

        let wd_sel = vi_weekday_hdr(calendar::weekday(view.selected.0, view.selected.1, view.selected.2), current_lang);
        let hdr_title = if !pref.sched_title.is_empty() {
            pref.sched_title.as_str().to_string()
        } else if current_lang == Lang::Vi {
            format!("{wd_sel}, {} thg {}", view.selected.2, view.selected.1)
        } else {
            format!("{wd_sel}, {} {}", view.selected.2, calendar::month_short(view.selected.1, current_lang))
        };
        let title_w = (prev_r.0 - pad - 6.0 * d).max(60.0 * d);
        let fit_ht = self.fit_text(&hdr_title, 12.2 * d, 700, title_w);
        self.text_mid(p, &fit_ht, 12.2 * d, 700, pal.fg, pad, hdr_cy, 0, 0.98);
        hits.push(HitRegion { rect: (pad, hdr_cy - 10.0 * d, title_w, 20.0 * d), action: HitAction::JumpToday });

        // 2. 7-Column Color-Coded Weekly Timetable Grid (y = 30..169 dp)
        let grid_y = 30.0 * d;
        let grid_h = 139.0 * d;
        if pal.clear {
            // Subtle dark translucent backing behind the grid only (keeps bottom "Hôm nay" directly on wallpaper)
            let _ = self.rr(p, (pad - 3.0 * d, grid_y - 2.0 * d, w - 2.0 * pad + 6.0 * d, grid_h + 4.0 * d), 10.0 * d, Color { A: 68, R: 18, G: 20, B: 26 });
        }

        let days = view.week_days(monday_first);
        let col_gap = if is_wide { 3.5 * d } else { 2.5 * d };
        let col_w = (w - 2.0 * pad - 6.0 * col_gap) / 7.0;
        let sample_tb = if preview { Some(timetable::sample_preview(current_lang)) } else { None };
        let empty_tasks = nacre_core::todo::List::default();
        let now_loc = time::local_now();
        let now_min = now_loc.hour * 60 + now_loc.minute;

        for (idx, date) in days.into_iter().enumerate() {
            let cx0 = pad + idx as f32 * (col_w + col_gap);
            let col_r: Rect = (cx0, grid_y, col_w, grid_h);
            let cx = cx0 + col_w / 2.0;
            let is_sel = date == view.selected;
            let is_today = date == today;
            let act = HitAction::SelectDay(date.0, date.1, date.2);
            let is_hov = hover_hit == Some(&act);

            // Column backdrop: Selected column gets bright frosted white highlight just like Image 2!
            let (hdr_fg, lunar_op) = if is_sel {
                if dark_surface {
                    let _ = self.rr(p, col_r, 7.5 * d, Color { A: 218, R: 242, G: 244, B: 248 });
                    ([24, 24, 28], 0.56)
                } else {
                    let _ = self.rr(p, col_r, 7.5 * d, pal.today_soft);
                    (pal.today_rgb, 0.65)
                }
            } else if is_today {
                let _ = self.rr(p, col_r, 7.5 * d, if dark_surface { Color { A: 42, R: 255, G: 255, B: 255 } } else { pal.row_hover });
                (pal.fg, 0.62)
            } else if is_hov {
                let _ = self.rr(p, col_r, 7.5 * d, pal.row_hover);
                (pal.fg, 0.62)
            } else {
                if !pal.clear {
                    let _ = self.rr(p, col_r, 7.5 * d, pal.row_bg);
                }
                (pal.fg, 0.58)
            };

            // Weekday + Solar Date + Vietnamese Lunar Date
            let wd = calendar::weekday(date.0, date.1, date.2);
            let wd_lbl = vi_weekday_hdr(wd, current_lang);
            let wd_px = if is_wide { 8.6 * d } else { 7.6 * d };
            self.text_mid(p, wd_lbl, wd_px, if is_sel { 700 } else { 600 }, hdr_fg, cx, grid_y + 8.5 * d, 1, if is_sel { 0.96 } else { 0.88 });

            let day_s = date.2.to_string();
            let day_px = if is_wide { 11.4 * d } else { 10.0 * d };
            if pref.sched_show_lunar {
                let ld = lunar::solar_to_lunar(date.0, date.1, date.2);
                let show_mo = idx == 0 || is_sel || ld.day == 1;
                let lun_s = lunar::format_short(ld, show_mo);
                let lun_px = if is_wide { 7.8 * d } else { 6.8 * d };
                let dw = self.text_width(&day_s, day_px, 700);
                let lw = self.text_width(&lun_s, lun_px, 500);
                let sp = 2.0 * d;
                let total_w = dw + sp + lw;
                if total_w <= col_w - 3.0 * d {
                    let sx = cx - total_w / 2.0;
                    self.text_mid(p, &day_s, day_px, 700, hdr_fg, sx, grid_y + 21.5 * d, 0, 1.0);
                    self.text_mid(p, &lun_s, lun_px, 500, hdr_fg, sx + dw + sp, grid_y + 22.5 * d, 0, lunar_op);
                } else {
                    self.text_mid(p, &day_s, day_px, 700, hdr_fg, cx, grid_y + 21.5 * d, 1, 1.0);
                }
            } else {
                self.text_mid(p, &day_s, day_px, 700, hdr_fg, cx, grid_y + 21.5 * d, 1, 1.0);
            }

            // Stacked color-coded event blocks (up to 4 visible + "+N" overflow count)
            let day_entries: Vec<Entry> = if let Some(tb) = &sample_tb {
                schedule::merge_day_full(date, today, now_min, &[], tb, &empty_tasks)
            } else {
                self.entries_for_date(date)
            };

            let blk_top = grid_y + 30.5 * d;
            let blk_h = 22.5 * d;
            let blk_gap = 2.0 * d;
            let bx = cx0 + 1.5 * d;
            let bw = (col_w - 3.0 * d).max(12.0 * d);
            let title_px = if is_wide { 7.8 * d } else { 7.0 * d };
            let time_px = if is_wide { 6.6 * d } else { 5.9 * d };

            for (bi, ent) in day_entries.iter().take(4).enumerate() {
                let by = blk_top + bi as f32 * (blk_h + blk_gap);
                let cidx = entry_block_color(ent);
                let bg_rgb = timetable::color_rgb(cidx);
                let ink = if timetable::is_light_block(cidx) { [34, 42, 22] } else { [255, 255, 255] };
                let _ = self.rr(p, (bx, by, bw, blk_h), 4.0 * d, col(bg_rgb, 245));

                let fit_t = self.fit_text(&ent.title, title_px, 700, bw - 4.0 * d);
                self.text_mid(p, &fit_t, title_px, 700, ink, bx + 2.2 * d, by + 6.8 * d, 0, 0.98);

                let t_str = timetable::format_compact_range(ent.minute, entry_end_min(ent));
                if !t_str.is_empty() {
                    let fit_tm = self.fit_text(&t_str, time_px, 500, bw - 4.0 * d);
                    self.text_mid(p, &fit_tm, time_px, 500, ink, bx + 2.2 * d, by + 16.5 * d, 0, 0.88);
                }
            }

            if day_entries.len() > 4 {
                let extra = format!("+{}", day_entries.len() - 4);
                self.text_mid(p, &extra, 7.6 * d, 700, hdr_fg, cx, grid_y + grid_h - 5.5 * d, 1, 0.82);
            }

            hits.push(HitRegion { rect: col_r, action: act });
        }

        // 3. Bottom Section — Selected Day / "Hôm nay" 2-Column Color-Matched Timeline (y = 175..h-8)
        let sec_cy = 183.0 * d;
        let sec_heading = if view.is_today(today) {
            prefs::tr("Hari ini").to_string()
        } else if current_lang == Lang::Vi {
            format!("{wd_sel}, {} thg {}", view.selected.2, view.selected.1)
        } else {
            format!("{wd_sel}, {} {}", view.selected.2, calendar::month_short(view.selected.1, current_lang))
        };
        let head_rgb = if dark_surface { [255, 168, 38] } else { pal.today_rgb };
        self.text_mid(p, &sec_heading, 12.2 * d, 700, head_rgb, pad, sec_cy, 0, 1.0);

        if entries.len() > visible_cap && visible_cap > 0 {
            let dn_r: Rect = (w - pad - 17.0 * d, sec_cy - 8.5 * d, 17.0 * d, 17.0 * d);
            let up_r: Rect = (dn_r.0 - 20.0 * d, sec_cy - 8.5 * d, 17.0 * d, 17.0 * d);
            let can_up = scroll > 0;
            let can_dn = scroll + visible_cap < entries.len();
            let up_hov = can_up && hover_hit == Some(&HitAction::ScrollUp);
            let dn_hov = can_dn && hover_hit == Some(&HitAction::ScrollDown);
            let _ = self.rr(p, up_r, 8.5 * d, if up_hov { pal.btn_hover } else { pal.btn_bg });
            let _ = self.rr(p, dn_r, 8.5 * d, if dn_hov { pal.btn_hover } else { pal.btn_bg });
            self.sym(p, Sym::ChevronUp, up_r.0 + up_r.2 / 2.0, up_r.1 + up_r.3 / 2.0, 8.0 * d, pal.fg, if can_up { 0.9 } else { 0.25 });
            self.sym(p, Sym::ChevronDown, dn_r.0 + dn_r.2 / 2.0, dn_r.1 + dn_r.3 / 2.0, 8.0 * d, pal.fg, if can_dn { 0.9 } else { 0.25 });
            if can_up {
                hits.push(HitRegion { rect: up_r, action: HitAction::ScrollUp });
            }
            if can_dn {
                hits.push(HitRegion { rect: dn_r, action: HitAction::ScrollDown });
            }
        }

        let list_area: Rect = (pad, 195.0 * d, w - 2.0 * pad, h - 203.0 * d);
        let mut y = list_area.1;

        // Inline Timetable Quick-Add Drawer (Input + 8 Color Dots + Repeat Mode Pill)
        if let Some(draft) = view.adding.as_deref() {
            let in_h = 25.0 * d;
            let btn_w = 24.0 * d;
            let in_r: Rect = (list_area.0, y, list_area.2 - btn_w - 5.0 * d, in_h);
            self.draw_text_input_box(
                p,
                in_r,
                draft,
                prefs::tr("mis. 07:30-11:15 Kuliah · Enter"),
                view.caret,
                pal,
                hits,
            );
            let ok_r: Rect = (in_r.0 + in_r.2 + 5.0 * d, y, btn_w, in_h);
            let ok_hov = hover_hit == Some(&HitAction::CommitAdd);
            let _ = self.rr(p, ok_r, 8.0 * d, col(timetable::color_rgb(view.add_color), if ok_hov { 255 } else { 225 }));
            self.sym(p, Sym::Check, ok_r.0 + ok_r.2 / 2.0, ok_r.1 + ok_r.3 / 2.0, 9.0 * d, [255, 255, 255], 1.0);
            hits.push(HitRegion { rect: ok_r, action: HitAction::CommitAdd });
            y += in_h + 4.5 * d;

            // Row of 8 color swatches + Repeat toggle pill
            let dot_d = 14.0 * d;
            let dot_gap = 4.5 * d;
            let bar_cy = y + 9.0 * d;
            for (ci, rgb) in TIMETABLE_COLORS.iter().enumerate() {
                let dx = list_area.0 + ci as f32 * (dot_d + dot_gap);
                let dr: Rect = (dx, bar_cy - dot_d / 2.0, dot_d, dot_d);
                let active = view.add_color as usize == ci;
                if active {
                    let _ = self.rr(p, (dr.0 - 1.5 * d, dr.1 - 1.5 * d, dr.2 + 3.0 * d, dr.3 + 3.0 * d), (dr.2 + 3.0 * d) / 2.0, col(pal.fg, 220));
                }
                let _ = self.rr(p, dr, dot_d / 2.0, col(*rgb, 255));
                hits.push(HitRegion { rect: dr, action: HitAction::PickColor(ci as u8) });
            }

            let rep_lbl = view.add_repeat.label(current_lang);
            let rep_w = (self.text_width(rep_lbl, 8.8 * d, 700) + 14.0 * d).max(48.0 * d);
            let rep_r: Rect = (list_area.0 + list_area.2 - rep_w, bar_cy - 8.5 * d, rep_w, 17.0 * d);
            let rep_hov = hover_hit == Some(&HitAction::CycleRepeat);
            let _ = self.rr(p, rep_r, 8.5 * d, if rep_hov { pal.btn_hover } else { pal.btn_bg });
            self.text_mid(p, rep_lbl, 8.8 * d, 700, pal.fg, rep_r.0 + rep_r.2 / 2.0, bar_cy, 1, 0.92);
            hits.push(HitRegion { rect: rep_r, action: HitAction::CycleRepeat });

            y += 22.0 * d;
        }

        if entries.is_empty() {
            if !is_adding {
                let cx = list_area.0 + list_area.2 / 2.0;
                let cy = y + ((list_area.1 + list_area.3 - y).max(40.0 * d)) / 2.0;
                self.text_mid(p, prefs::tr("Tidak ada acara"), 10.6 * d, 600, pal.fg, cx, cy - 10.0 * d, 1, 0.62);
                let cta = prefs::tr("Tambah jadwal baru");
                let bw = (self.text_width(cta, 9.8 * d, 600) + 22.0 * d).min(list_area.2 - 12.0 * d);
                let br: Rect = (cx - bw / 2.0, cy + 4.0 * d, bw, 21.0 * d);
                let hov = hover_hit == Some(&HitAction::StartAdd);
                let _ = self.rr(p, br, 10.5 * d, if hov { col(pal.accent, 240) } else if dark_surface { col(pal.accent, 130) } else { col(pal.accent, 34) });
                self.text_mid(p, cta, 9.8 * d, 600, if hov || dark_surface { [255, 255, 255] } else { pal.accent }, cx, br.1 + br.3 / 2.0, 1, 1.0);
                hits.push(HitRegion { rect: br, action: HitAction::StartAdd });
            }
            return Some(list_area);
        }

        // Two-column colored timeline rows matching Image 2
        let row_h = 21.5 * d;
        let row_gap = 2.0 * d;
        let time_col_w = if is_wide { 82.0 * d } else { 70.0 * d };

        for ent in entries.iter().skip(scroll).take(visible_cap) {
            if y + row_h > list_area.1 + list_area.3 + 2.0 * d {
                break;
            }
            let rr: Rect = (list_area.0, y, list_area.2, row_h);
            let cy = rr.1 + rr.3 / 2.0;
            let time_s = timetable::format_agenda_range(ent.minute, entry_end_min(ent), current_lang);
            let fit_tm = self.fit_text(&time_s, 10.2 * d, 500, time_col_w - 4.0 * d);
            let title_x = rr.0 + time_col_w + 6.0 * d;

            match &ent.kind {
                EntryKind::Block { id, color, .. } => {
                    let cyc_act = HitAction::CycleBlockColor(*id);
                    let del_act = HitAction::DeleteBlock(*id);
                    let row_hov = hover_hit == Some(&cyc_act) || hover_hit == Some(&del_act);
                    let del_hov = hover_hit == Some(&del_act);
                    if row_hov {
                        let _ = self.rr(p, rr, 6.0 * d, pal.row_hover);
                    }
                    self.text_mid(p, &fit_tm, 10.2 * d, 500, pal.fg, rr.0 + 2.0 * d, cy, 0, 0.92);

                    let del_r: Rect = (rr.0 + rr.2 - 18.0 * d, cy - 8.0 * d, 16.0 * d, 16.0 * d);
                    let mut right_edge = rr.0 + rr.2 - 4.0 * d;
                    if row_hov {
                        let _ = self.rr(p, del_r, 8.0 * d, if del_hov { col(RED, 235) } else { pal.btn_hover });
                        self.sym(p, Sym::Close, del_r.0 + del_r.2 / 2.0, cy, 6.8 * d, if del_hov { [255, 255, 255] } else { pal.fg }, 0.92);
                        right_edge = del_r.0 - 4.0 * d;
                    }
                    let txt_rgb = timetable::agenda_text_rgb(*color, dark_surface);
                    let avail = (right_edge - title_x).max(30.0 * d);
                    let fit_t = self.fit_text(&ent.title, 10.8 * d, 700, avail);
                    self.text_mid(p, &fit_t, 10.8 * d, 700, txt_rgb, title_x, cy, 0, 1.0);

                    hits.push(HitRegion { rect: rr, action: cyc_act });
                    hits.push(HitRegion { rect: del_r, action: del_act });
                }
                EntryKind::Event { link, color_idx, .. } => {
                    self.text_mid(p, &fit_tm, 10.2 * d, 500, pal.fg, rr.0 + 2.0 * d, cy, 0, 0.92);
                    let mut right_edge = rr.0 + rr.2 - 4.0 * d;
                    if let Some(u) = link {
                        let act = HitAction::JoinLink(u.clone());
                        let jl = prefs::tr("Gabung");
                        let jw = (self.text_width(jl, 8.6 * d, 700) + 12.0 * d).max(32.0 * d);
                        let jr: Rect = (rr.0 + rr.2 - jw - 2.0 * d, cy - 8.0 * d, jw, 16.0 * d);
                        let hov = hover_hit == Some(&act);
                        let _ = self.rr(p, jr, 8.0 * d, col(pal.accent, if hov { 255 } else { 225 }));
                        self.text_mid(p, jl, 8.6 * d, 700, [255, 255, 255], jr.0 + jr.2 / 2.0, cy, 1, 1.0);
                        hits.push(HitRegion { rect: jr, action: act });
                        right_edge = jr.0 - 4.0 * d;
                    }
                    let txt_rgb = timetable::agenda_text_rgb((*color_idx + 2) % 8, dark_surface);
                    let avail = (right_edge - title_x).max(30.0 * d);
                    let fit_t = self.fit_text(&ent.title, 10.8 * d, 700, avail);
                    self.text_mid(p, &fit_t, 10.8 * d, 700, txt_rgb, title_x, cy, 0, 1.0);
                }
                EntryKind::Task { id, done, .. } => {
                    let tog = HitAction::ToggleTask(*id);
                    let del = HitAction::DeleteTask(*id);
                    let row_hov = hover_hit == Some(&tog) || hover_hit == Some(&del);
                    let del_hov = hover_hit == Some(&del);
                    if row_hov {
                        let _ = self.rr(p, rr, 6.0 * d, pal.row_hover);
                    }
                    self.text_mid(p, &fit_tm, 10.2 * d, 500, pal.fg, rr.0 + 2.0 * d, cy, 0, if *done { 0.45 } else { 0.85 });

                    let ck_d = 12.0 * d;
                    let ck_x = title_x;
                    let ck_y = cy - ck_d / 2.0;
                    if *done {
                        let _ = self.rr(p, (ck_x, ck_y, ck_d, ck_d), ck_d / 2.0, col(GREEN, 255));
                        self.sym(p, Sym::Check, ck_x + ck_d / 2.0, cy, 7.0 * d, [255, 255, 255], 1.0);
                    } else {
                        let _ = self.rr(p, (ck_x, ck_y, ck_d, ck_d), ck_d / 2.0, pal.ring_idle);
                        let ins = 1.6 * d;
                        let _ = self.rr(p, (ck_x + ins, ck_y + ins, ck_d - 2.0 * ins, ck_d - 2.0 * ins), (ck_d - 2.0 * ins) / 2.0, pal.input_bg);
                    }

                    let del_r: Rect = (rr.0 + rr.2 - 18.0 * d, cy - 8.0 * d, 16.0 * d, 16.0 * d);
                    let mut right_edge = rr.0 + rr.2 - 4.0 * d;
                    if row_hov {
                        let _ = self.rr(p, del_r, 8.0 * d, if del_hov { col(RED, 235) } else { pal.btn_hover });
                        self.sym(p, Sym::Close, del_r.0 + del_r.2 / 2.0, cy, 6.8 * d, if del_hov { [255, 255, 255] } else { pal.fg }, 0.92);
                        right_edge = del_r.0 - 4.0 * d;
                    }

                    let tx = ck_x + ck_d + 6.0 * d;
                    let avail = (right_edge - tx).max(24.0 * d);
                    let txt_rgb = if *done { pal.fg } else { timetable::agenda_text_rgb(3, dark_surface) };
                    let fit_t = self.fit_text(&ent.title, 10.6 * d, 600, avail);
                    let tw = self.text_mid(p, &fit_t, 10.6 * d, 600, txt_rgb, tx, cy, 0, if *done { 0.48 } else { 0.98 });
                    if *done && tw > 2.0 {
                        let _ = self.rr(p, (tx, cy, tw.min(avail), 1.1 * d), 0.5 * d, col(pal.fg, 120));
                    }

                    hits.push(HitRegion { rect: rr, action: tog });
                    hits.push(HitRegion { rect: del_r, action: del });
                }
            }
            y += row_h + row_gap;
        }
        Some(list_area)
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_text_input_box(
        &mut self,
        p: &ContainerVisual,
        r: Rect,
        draft: &str,
        placeholder: &str,
        caret: bool,
        pal: &SchedPalette,
        hits: &mut Vec<HitRegion>,
    ) {
        let d = self.dpi;
        let rad = 8.5 * d;
        let bdr = 1.4 * d;
        let _ = self.rr(p, r, rad, col(pal.accent, 225));
        let _ = self.rr(p, (r.0 + bdr, r.1 + bdr, r.2 - 2.0 * bdr, r.3 - 2.0 * bdr), (rad - bdr).max(2.0), pal.input_bg);

        let tx = r.0 + 8.0 * d;
        let cy = r.1 + r.3 / 2.0;
        let avail = (r.2 - 16.0 * d).max(24.0 * d);
        let font_px = 10.2 * d;
        let caret_h = (r.3 - 10.0 * d).max(8.0 * d);

        if draft.is_empty() {
            let fit_ph = self.fit_text(placeholder, font_px, 400, avail);
            self.text_mid(p, &fit_ph, font_px, 400, pal.fg, tx, cy, 0, 0.48);
            if caret {
                let _ = self.rr(p, (tx, cy - caret_h / 2.0, 1.5 * d, caret_h), 0.75 * d, col(pal.accent, 255));
            }
        } else {
            let mut shown = draft.to_string();
            while self.text_width(&shown, font_px, 500) > avail - 4.0 * d && shown.chars().count() > 1 {
                shown = shown.chars().skip(1).collect();
            }
            let tw = self.text_mid(p, &shown, font_px, 500, pal.fg, tx, cy, 0, 0.98);
            if caret {
                let _ = self.rr(p, (tx + tw + 1.0 * d, cy - caret_h / 2.0, 1.5 * d, caret_h), 0.75 * d, col(pal.accent, 255));
            }
        }
        hits.push(HitRegion { rect: r, action: HitAction::AddField });
    }

    /// Image 1 To-Do Paper Card (1x2): Checkered pastel top ribbon + tape tab + interactive tasks + bottom quick-add bar.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_todo_card(
        &mut self,
        p: &ContainerVisual,
        w: f32,
        h: f32,
        pal: &SchedPalette,
        widget_idx: Option<usize>,
        preview: bool,
        hits: &mut Vec<HitRegion>,
    ) -> Option<Rect> {
        let d = self.dpi;
        let pad = 12.0 * d;
        let (draft, caret, scroll, hover_hit) = match widget_idx.and_then(|i| self.list.get(i)) {
            Some(wd) => (wd.draft.clone(), wd.caret, wd.scroll, wd.hover_hit.clone()),
            None => (None, false, 0, None),
        };

        // Checkered pastel header band (like Image 1's "to-do hari ini" card!)
        let check_s = 6.5 * d;
        let cols = ((w - 2.0 * pad) / check_s).floor().max(1.0) as i32;
        let bx0 = (w - cols as f32 * check_s) / 2.0;
        let by0 = 10.0 * d;
        for r in 0..2 {
            for c in 0..cols {
                if (r + c) % 2 == 0 {
                    let _ = self.rr(
                        p,
                        (bx0 + c as f32 * check_s, by0 + r as f32 * check_s, check_s, check_s),
                        1.0 * d,
                        col(pal.accent, if pal.dark || pal.crystal { 78 } else { 52 }),
                    );
                }
            }
        }
        // Cute translucent tape tab at top center
        let tw_t = 44.0 * d;
        let _ = self.rr(p, ((w - tw_t) / 2.0, 2.0 * d, tw_t, 9.0 * d), 4.5 * d, col(pal.accent, if pal.dark { 95 } else { 78 }));

        // Title & completion count
        let today = today_date();
        let tasks: Vec<(u32, String, bool)> = if preview {
            let (a, b) = match lang() {
                Lang::Vi => ("Hoàn thiện báo cáo tháng", "Kiểm tra email khách hàng"),
                Lang::En => ("Finish monthly report", "Check client email"),
                Lang::Es => ("Terminar informe mensual", "Revisar correo"),
                Lang::Id => ("Cek laporan bulanan", "Balas email klien"),
            };
            vec![(1, a.into(), false), (2, b.into(), true)]
        } else {
            crate::tasks::with(|l| l.for_day(today, today).into_iter().map(|t| (t.id, t.text.clone(), t.done)).collect())
        };
        let done_n = tasks.iter().filter(|t| t.2).count();
        self.text(p, prefs::tr("Tugas hari ini"), 13.8 * d, 700, pal.today_rgb, pad, 29.0 * d, 0, 1.0);
        let sub = format!("{done_n} / {} {}", tasks.len(), prefs::tr("selesai"));
        self.text(p, &sub, 9.4 * d, 500, pal.fg, pad, 48.0 * d, 0, 0.56);
        let _ = self.rr(p, (pad, 63.0 * d, w - 2.0 * pad, 1.0), 0.0, pal.divider);

        // Task list area (y = 69 .. h - 46)
        let list_area: Rect = (pad, 69.0 * d, w - 2.0 * pad, h - 116.0 * d);
        let cap = visible_cap_for(Kind::TodoCard, ViewMode::Month, false);
        let scroll = scroll.min(tasks.len().saturating_sub(cap));
        let row_h = 30.0 * d;
        let gap = 3.5 * d;
        let mut y = list_area.1;

        if tasks.is_empty() {
            self.text_mid(p, prefs::tr("Tidak ada acara"), 10.0 * d, 500, pal.fg, w / 2.0, list_area.1 + list_area.3 / 2.0, 1, 0.45);
        } else {
            for (id, title, done) in tasks.iter().skip(scroll).take(cap) {
                if y + row_h > list_area.1 + list_area.3 + 2.0 * d {
                    break;
                }
                let rr: Rect = (list_area.0, y, list_area.2, row_h);
                let cy = rr.1 + rr.3 / 2.0;
                let tog = HitAction::ToggleTask(*id);
                let del = HitAction::DeleteTask(*id);
                let row_hov = hover_hit.as_ref() == Some(&tog) || hover_hit.as_ref() == Some(&del);
                let del_hov = hover_hit.as_ref() == Some(&del);
                let bg = if *done { col(GREEN, 24) } else if row_hov { pal.row_hover } else { pal.row_bg };
                let _ = self.rr(p, rr, 8.0 * d, bg);

                // Rounded square checkbox like Image 1
                let ck = 13.0 * d;
                let ck_x = rr.0 + 6.0 * d;
                let ck_y = cy - ck / 2.0;
                if *done {
                    let _ = self.rr(p, (ck_x, ck_y, ck, ck), 3.5 * d, col(pal.accent, 255));
                    self.sym(p, Sym::Check, ck_x + ck / 2.0, cy, 7.2 * d, [255, 255, 255], 1.0);
                } else {
                    let _ = self.rr(p, (ck_x, ck_y, ck, ck), 3.5 * d, pal.ring_idle);
                    let ins = 1.5 * d;
                    let _ = self.rr(p, (ck_x + ins, ck_y + ins, ck - 2.0 * ins, ck - 2.0 * ins), 2.2 * d, pal.input_bg);
                }

                let del_r: Rect = (rr.0 + rr.2 - 18.0 * d, cy - 8.0 * d, 16.0 * d, 16.0 * d);
                let mut right_edge = rr.0 + rr.2 - 5.0 * d;
                if row_hov {
                    let _ = self.rr(p, del_r, 8.0 * d, if del_hov { col(RED, 235) } else { pal.btn_hover });
                    self.sym(p, Sym::Close, del_r.0 + del_r.2 / 2.0, cy, 6.8 * d, if del_hov { [255, 255, 255] } else { pal.fg }, 0.9);
                    right_edge = del_r.0 - 3.0 * d;
                }

                let tx = ck_x + ck + 6.0 * d;
                let avail = (right_edge - tx).max(24.0 * d);
                let fit_t = self.fit_text(title, 10.2 * d, 500, avail);
                let tw = self.text_mid(p, &fit_t, 10.2 * d, 500, pal.fg, tx, cy, 0, if *done { 0.45 } else { 0.94 });
                if *done && tw > 2.0 {
                    let _ = self.rr(p, (tx, cy, tw.min(avail), 1.1 * d), 0.5 * d, col(pal.fg, 120));
                }

                hits.push(HitRegion { rect: rr, action: tog });
                hits.push(HitRegion { rect: del_r, action: del });
                y += row_h + gap;
            }
        }

        // Fixed bottom quick-add input pill + round "+" button (Image 1!)
        let bar_y = h - 38.0 * d;
        let btn_d = 25.0 * d;
        let in_r: Rect = (pad, bar_y, w - 2.0 * pad - btn_d - 6.0 * d, btn_d);
        if let Some(d_txt) = draft.as_deref() {
            self.draw_text_input_box(p, in_r, d_txt, prefs::tr("Tambah tugas…"), caret, pal, hits);
        } else {
            let hov_in = hover_hit.as_ref() == Some(&HitAction::StartAdd);
            let _ = self.rr(p, in_r, btn_d / 2.0, if hov_in { pal.row_hover } else { pal.input_bg });
            let fit_ph = self.fit_text(prefs::tr("Tambah tugas…"), 9.8 * d, 400, in_r.2 - 14.0 * d);
            self.text_mid(p, &fit_ph, 9.8 * d, 400, pal.fg, in_r.0 + 9.0 * d, bar_y + btn_d / 2.0, 0, 0.52);
            hits.push(HitRegion { rect: in_r, action: HitAction::StartAdd });
        }

        let plus_r: Rect = (in_r.0 + in_r.2 + 6.0 * d, bar_y, btn_d, btn_d);
        let plus_act = if draft.is_some() { HitAction::CommitAdd } else { HitAction::StartAdd };
        let plus_hov = hover_hit.as_ref() == Some(&plus_act);
        let _ = self.rr(p, plus_r, btn_d / 2.0, col(pal.accent, if plus_hov { 255 } else { 228 }));
        self.sym(p, if draft.is_some() { Sym::Check } else { Sym::Plus }, plus_r.0 + btn_d / 2.0, plus_r.1 + btn_d / 2.0, 9.2 * d, [255, 255, 255], 1.0);
        hits.push(HitRegion { rect: plus_r, action: plus_act });

        Some(list_area)
    }

    /// Image 1 Editable Pastel Sticky Note (1x1): click anywhere to type multi-line notes!
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_sticky_note(
        &mut self,
        p: &ContainerVisual,
        w: f32,
        h: f32,
        pal: &SchedPalette,
        widget_idx: Option<usize>,
        preview: bool,
        hits: &mut Vec<HitRegion>,
    ) {
        let d = self.dpi;
        let pad = 14.0 * d;

        // Subtle translucent tape accent at top + tiny fold mark at bottom-right
        let tape_w = 34.0 * d;
        let _ = self.rr(p, ((w - tape_w) / 2.0, 3.0 * d, tape_w, 7.0 * d), 3.5 * d, col(pal.accent, if pal.dark { 90 } else { 70 }));
        let fold = 12.0 * d;
        let _ = self.rr(p, (w - fold - 8.0 * d, h - fold - 8.0 * d, fold, fold), 3.0 * d, col(pal.accent, if pal.dark { 55 } else { 42 }));

        let (editing, caret, raw_text) = match widget_idx.and_then(|i| self.list.get(i)) {
            Some(wd) => {
                if let Some(dr) = wd.draft.as_ref() {
                    (true, wd.caret, dr.clone())
                } else {
                    (false, false, self.stickies.text(wd.id).to_string())
                }
            }
            None => {
                let sample = match lang() {
                    Lang::Vi => "nhớ nghỉ ngơi\nuống đủ nước nhé!",
                    Lang::En => "remember to rest\nstay hydrated!",
                    Lang::Es => "recuerda descansar\nbebe agua",
                    Lang::Id => "jangan lupa\nistirahat & minum",
                };
                (false, false, if preview { sample.to_string() } else { String::new() })
            }
        };

        let body_r: Rect = (pad, 18.0 * d, w - 2.0 * pad, h - 28.0 * d);
        if editing {
            let _ = self.rr(p, (pad - 5.0 * d, 14.0 * d, w - 2.0 * pad + 10.0 * d, h - 22.0 * d), 9.0 * d, col(pal.accent, 28));
        }

        let font_px = 11.6 * d;
        let line_h = 17.5 * d;
        if raw_text.is_empty() && !editing {
            let lines = self.wrap_lines(prefs::tr("Klik untuk menulis catatan…"), font_px, 500, body_r.2, 4);
            for (li, line) in lines.iter().enumerate() {
                self.text(p, line, font_px, 500, pal.fg, body_r.0, body_r.1 + li as f32 * line_h, 0, 0.45);
            }
        } else {
            let lines = self.wrap_lines(&raw_text, font_px, 600, body_r.2, 7);
            for (li, line) in lines.iter().enumerate() {
                let ly = body_r.1 + li as f32 * line_h;
                let lw = self.text(p, line, font_px, 600, pal.fg, body_r.0, ly, 0, 0.94);
                if editing && caret && li + 1 == lines.len() {
                    let _ = self.rr(p, (body_r.0 + lw + 1.0 * d, ly + 1.5 * d, 1.6 * d, 13.5 * d), 0.8 * d, col(pal.accent, 255));
                }
            }
        }
        hits.push(HitRegion { rect: (4.0 * d, 4.0 * d, w - 8.0 * d, h - 8.0 * d), action: HitAction::AddField });
    }

    /// Image 1 Deadline Countdown Card (2x2): sorted upcoming deadlines with color-coded day pills!
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_deadline_card(
        &mut self,
        p: &ContainerVisual,
        w: f32,
        h: f32,
        pal: &SchedPalette,
        widget_idx: Option<usize>,
        preview: bool,
        hits: &mut Vec<HitRegion>,
    ) -> Option<Rect> {
        let d = self.dpi;
        let pad = 16.0 * d;
        let current_lang = lang();
        let (draft, caret, scroll, hover_hit) = match widget_idx.and_then(|i| self.list.get(i)) {
            Some(wd) => (wd.draft.clone(), wd.caret, wd.scroll, wd.hover_hit.clone()),
            None => (None, false, 0, None),
        };
        let is_adding = draft.is_some();

        // Header
        let hdr_cy = 24.0 * d;
        self.text_mid(p, prefs::tr("Tenggat"), 14.5 * d, 700, pal.today_rgb, pad, hdr_cy, 0, 1.0);

        let add_act = if is_adding { HitAction::CancelAdd } else { HitAction::StartAdd };
        let add_hov = hover_hit.as_ref() == Some(&add_act);
        let add_r: Rect = (w - pad - 21.0 * d, hdr_cy - 10.5 * d, 21.0 * d, 21.0 * d);
        let _ = self.rr(p, add_r, 10.5 * d, if is_adding { col(RED, 220) } else if add_hov { col(pal.accent, 240) } else { col(pal.accent, 40) });
        self.sym(
            p,
            if is_adding { Sym::Close } else { Sym::Plus },
            add_r.0 + add_r.2 / 2.0,
            hdr_cy,
            9.0 * d,
            if is_adding || add_hov || pal.dark || pal.crystal { [255, 255, 255] } else { pal.accent },
            1.0,
        );
        hits.push(HitRegion { rect: add_r, action: add_act });

        let _ = self.rr(p, (pad, 41.0 * d, w - 2.0 * pad, 1.0), 0.0, pal.divider);

        let list_area: Rect = (pad, 48.0 * d, w - 2.0 * pad, h - 60.0 * d);
        let mut y = list_area.1;

        if let Some(dr) = draft.as_deref() {
            let in_h = 26.0 * d;
            let ok_w = 25.0 * d;
            self.draw_text_input_box(
                p,
                (list_area.0, y, list_area.2 - ok_w - 5.0 * d, in_h),
                dr,
                prefs::tr("mis. 3/12 Laporan · Enter"),
                caret,
                pal,
                hits,
            );
            let ok_r: Rect = (list_area.0 + list_area.2 - ok_w, y, ok_w, in_h);
            let _ = self.rr(p, ok_r, 8.0 * d, col(pal.accent, 240));
            self.sym(p, Sym::Check, ok_r.0 + ok_r.2 / 2.0, ok_r.1 + ok_r.3 / 2.0, 9.0 * d, [255, 255, 255], 1.0);
            hits.push(HitRegion { rect: ok_r, action: HitAction::CommitAdd });
            y += in_h + 7.0 * d;
        }

        let items: Vec<(u32, String, i64, schedule::Date)> = if preview {
            let td = today_date();
            let t0 = days_from_civil(td.0, td.1, td.2);
            let (a, b, c, dd) = match current_lang {
                Lang::Vi => ("Nộp báo cáo đồ án", "Kiểm tra tiến độ tuần", "Thuyết trình nhóm", "Đóng học phí kỳ 2"),
                Lang::En => ("Submit project report", "Weekly review", "Team presentation", "Tuition deadline"),
                Lang::Es => ("Entregar informe", "Revisión semanal", "Presentación", "Matrícula"),
                Lang::Id => ("Rekon BS selesai", "Input QB", "PPN bayar & lapor", "BPJS Kesehatan"),
            };
            vec![
                (1, a.into(), 1, civil_from_days(t0 + 1)),
                (2, b.into(), 4, civil_from_days(t0 + 4)),
                (3, c.into(), 5, civil_from_days(t0 + 5)),
                (4, dd.into(), 11, civil_from_days(t0 + 11)),
            ]
        } else {
            self.upcoming_deadlines()
        };

        if items.is_empty() {
            if !is_adding {
                let cx = list_area.0 + list_area.2 / 2.0;
                let cy = y + (list_area.1 + list_area.3 - y).max(60.0 * d) / 2.0;
                self.text_mid(p, prefs::tr("Belum ada tenggat"), 11.0 * d, 600, pal.fg, cx, cy - 10.0 * d, 1, 0.56);
                let cta = prefs::tr("Tambah tenggat");
                let bw = self.text_width(cta, 10.0 * d, 600) + 22.0 * d;
                let br: Rect = (cx - bw / 2.0, cy + 5.0 * d, bw, 22.0 * d);
                let _ = self.rr(p, br, 11.0 * d, col(pal.accent, if pal.dark || pal.crystal { 130 } else { 36 }));
                self.text_mid(p, cta, 10.0 * d, 600, if pal.dark || pal.crystal { [255, 255, 255] } else { pal.accent }, cx, br.1 + br.3 / 2.0, 1, 1.0);
                hits.push(HitRegion { rect: br, action: HitAction::StartAdd });
            }
            return Some(list_area);
        }

        let cap = visible_cap_for(Kind::Deadline, ViewMode::Month, is_adding);
        let scroll = scroll.min(items.len().saturating_sub(cap));
        let row_h = 37.0 * d;
        let gap = 4.0 * d;

        for (id, title, diff, date) in items.iter().skip(scroll).take(cap) {
            if y + row_h > list_area.1 + list_area.3 + 2.0 * d {
                break;
            }
            let rr: Rect = (list_area.0, y, list_area.2, row_h);
            let cy = rr.1 + rr.3 / 2.0;
            let tog = HitAction::ToggleTask(*id);
            let del = HitAction::DeleteTask(*id);
            let row_hov = hover_hit.as_ref() == Some(&tog) || hover_hit.as_ref() == Some(&del);
            let del_hov = hover_hit.as_ref() == Some(&del);
            let _ = self.rr(p, rr, 10.0 * d, if row_hov { pal.row_hover } else { pal.row_bg });

            // Color-coded countdown badge (Image 1!)
            let badge_lbl = desk_data::countdown_label(*diff, current_lang);
            let (pill_bg, pill_fg): (Color, [u8; 3]) = if *diff <= 0 {
                (Color { A: 245, R: 244, G: 63, B: 94 }, [255, 255, 255])
            } else if *diff == 1 {
                (Color { A: 245, R: 236, G: 96, B: 148 }, [255, 255, 255])
            } else if *diff <= 5 {
                (Color { A: 245, R: 252, G: 232, B: 164 }, [120, 82, 10])
            } else if *diff <= 14 {
                (Color { A: 245, R: 196, G: 238, B: 208 }, [24, 96, 52])
            } else {
                (Color { A: 245, R: 196, G: 226, B: 254 }, [24, 78, 138])
            };

            let mut right_edge = rr.0 + rr.2 - 8.0 * d;
            let del_r: Rect = (rr.0 + rr.2 - 22.0 * d, cy - 8.5 * d, 17.0 * d, 17.0 * d);
            if row_hov {
                let _ = self.rr(p, del_r, 8.5 * d, if del_hov { col(RED, 235) } else { pal.btn_hover });
                self.sym(p, Sym::Close, del_r.0 + del_r.2 / 2.0, cy, 7.0 * d, if del_hov { [255, 255, 255] } else { pal.fg }, 0.92);
                right_edge = del_r.0 - 5.0 * d;
            }

            let pw = (self.text_width(&badge_lbl, 9.0 * d, 700) + 14.0 * d).max(46.0 * d);
            let ph = 18.0 * d;
            let pr: Rect = (right_edge - pw, cy - ph / 2.0, pw, ph);
            let _ = self.rr(p, pr, ph / 2.0, pill_bg);
            self.text_mid(p, &badge_lbl, 9.0 * d, 700, pill_fg, pr.0 + pr.2 / 2.0, cy, 1, 1.0);

            let tx = rr.0 + 10.0 * d;
            let avail = (pr.0 - tx - 8.0 * d).max(40.0 * d);
            let fit_t = self.fit_text(title, 11.0 * d, 600, avail);
            self.text_mid(p, &fit_t, 11.0 * d, 600, pal.fg, tx, rr.1 + 12.5 * d, 0, 0.96);

            let wd = calendar::weekday(date.0, date.1, date.2);
            let date_sub = format!("{}, {} {}", calendar::weekday_short(wd, current_lang), date.2, calendar::month_short(date.1, current_lang));
            self.text_mid(p, &date_sub, 8.8 * d, 500, pal.fg, tx, rr.1 + 26.0 * d, 0, 0.54);

            hits.push(HitRegion { rect: rr, action: tog });
            hits.push(HitRegion { rect: del_r, action: del });
            y += row_h + gap;
        }
        Some(list_area)
    }

    /// Image 2 Bottom Habit Tracker Card (2x1): streak + 7 rounded day tiles (T2..CN) + checkmark!
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_habit_card(
        &mut self,
        p: &ContainerVisual,
        w: f32,
        h: f32,
        pal: &SchedPalette,
        widget_idx: Option<usize>,
        preview: bool,
        hits: &mut Vec<HitRegion>,
    ) -> Option<Rect> {
        let d = self.dpi;
        let pad = 11.0 * d;
        let current_lang = lang();
        let today = today_date();
        let today_d = days_from_civil(today.0, today.1, today.2);
        let monday_first = sched_monday_first();
        let wk_days = ScheduleView::new(today).week_days(monday_first);

        let (draft, caret, scroll, add_color, hover_hit) = match widget_idx.and_then(|i| self.list.get(i)) {
            Some(wd) => (wd.draft.clone(), wd.caret, wd.scroll, wd.add_color, wd.hover_hit.clone()),
            None => (None, false, 0, 4, None),
        };
        let is_adding = draft.is_some();

        // Compact header strip (y = 6..23 dp)
        let hdr_cy = 15.0 * d;
        self.text_mid(p, prefs::tr("Kebiasaan"), 11.0 * d, 700, pal.today_rgb, pad, hdr_cy, 0, 0.96);

        let add_act = if is_adding { HitAction::CancelAdd } else { HitAction::StartAdd };
        let add_hov = hover_hit.as_ref() == Some(&add_act);
        let add_r: Rect = (w - pad - 18.0 * d, hdr_cy - 9.0 * d, 18.0 * d, 18.0 * d);
        let _ = self.rr(p, add_r, 9.0 * d, if is_adding { col(RED, 225) } else if add_hov { col(pal.accent, 240) } else { pal.btn_bg });
        self.sym(
            p,
            if is_adding { Sym::Close } else { Sym::Plus },
            add_r.0 + add_r.2 / 2.0,
            hdr_cy,
            8.2 * d,
            if is_adding || add_hov { [255, 255, 255] } else { pal.fg },
            0.95,
        );
        hits.push(HitRegion { rect: add_r, action: add_act });

        let list_area: Rect = (pad, 27.0 * d, w - 2.0 * pad, h - 35.0 * d);
        let mut y = list_area.1;

        if let Some(dr) = draft.as_deref() {
            let in_h = 24.0 * d;
            let ok_w = 24.0 * d;
            self.draw_text_input_box(p, (list_area.0, y, list_area.2 - ok_w - 5.0 * d, in_h), dr, prefs::tr("Nama kebiasaan · Enter"), caret, pal, hits);
            let ok_r: Rect = (list_area.0 + list_area.2 - ok_w, y, ok_w, in_h);
            let _ = self.rr(p, ok_r, 8.0 * d, col(timetable::color_rgb(add_color), 240));
            self.sym(p, Sym::Check, ok_r.0 + ok_r.2 / 2.0, ok_r.1 + ok_r.3 / 2.0, 8.5 * d, [255, 255, 255], 1.0);
            hits.push(HitRegion { rect: ok_r, action: HitAction::CommitAdd });
            y += in_h + 4.0 * d;

            let dot_d = 12.5 * d;
            for (ci, rgb) in TIMETABLE_COLORS.iter().enumerate() {
                let dr: Rect = (list_area.0 + ci as f32 * (dot_d + 4.5 * d), y, dot_d, dot_d);
                if add_color as usize == ci {
                    let _ = self.rr(p, (dr.0 - 1.5 * d, dr.1 - 1.5 * d, dr.2 + 3.0 * d, dr.3 + 3.0 * d), (dr.2 + 3.0 * d) / 2.0, col(pal.fg, 220));
                }
                let _ = self.rr(p, dr, dot_d / 2.0, col(*rgb, 255));
                hits.push(HitRegion { rect: dr, action: HitAction::PickColor(ci as u8) });
            }
            y += dot_d + 6.0 * d;
        }

        let sample_store = if preview { Some(desk_data::sample_habits(today, current_lang)) } else { None };
        let habits_slice: Vec<desk_data::Habit> = match &sample_store {
            Some(s) => s.habits.clone(),
            None => self.habits.habits.clone(),
        };

        if habits_slice.is_empty() {
            if !is_adding {
                let cx = list_area.0 + list_area.2 / 2.0;
                let cy = y + (list_area.1 + list_area.3 - y).max(40.0 * d) / 2.0;
                self.text_mid(p, prefs::tr("Belum ada kebiasaan"), 10.6 * d, 600, pal.fg, cx, cy - 10.0 * d, 1, 0.56);
                let cta = prefs::tr("Tambah kebiasaan");
                let bw = self.text_width(cta, 9.6 * d, 600) + 20.0 * d;
                let br: Rect = (cx - bw / 2.0, cy + 4.0 * d, bw, 20.0 * d);
                let _ = self.rr(p, br, 10.0 * d, col(pal.accent, if pal.dark || pal.crystal { 130 } else { 36 }));
                self.text_mid(p, cta, 9.6 * d, 600, if pal.dark || pal.crystal { [255, 255, 255] } else { pal.accent }, cx, br.1 + br.3 / 2.0, 1, 1.0);
                hits.push(HitRegion { rect: br, action: HitAction::StartAdd });
            }
            return Some(list_area);
        }

        let cap = visible_cap_for(Kind::Habit, ViewMode::Month, is_adding);
        let scroll = scroll.min(habits_slice.len().saturating_sub(cap));
        let card_h = 61.0 * d;
        let card_gap = 6.0 * d;

        for hab in habits_slice.iter().skip(scroll).take(cap) {
            if y + card_h > list_area.1 + list_area.3 + 4.0 * d {
                break;
            }
            let cr: Rect = (list_area.0, y, list_area.2, card_h);
            let hrgb = timetable::color_rgb(hab.color);
            let card_bg = if pal.dark || pal.crystal || pal.clear {
                Color { A: 72, R: hrgb[0], G: hrgb[1], B: hrgb[2] }
            } else {
                Color { A: 38, R: hrgb[0], G: hrgb[1], B: hrgb[2] }
            };
            let _ = self.rr(p, cr, 12.0 * d, card_bg);

            // Icon square (click cycles color)
            let ic_r: Rect = (cr.0 + 8.0 * d, cr.1 + 7.0 * d, 21.0 * d, 21.0 * d);
            let _ = self.rr(p, ic_r, 6.5 * d, col(hrgb, 235));
            self.sym(p, Sym::Check, ic_r.0 + ic_r.2 / 2.0, ic_r.1 + ic_r.3 / 2.0, 9.0 * d, [255, 255, 255], 0.95);
            hits.push(HitRegion { rect: ic_r, action: HitAction::CycleHabitColor(hab.id) });

            // Check today button + hover delete
            let done_today = hab.is_done(today_d);
            let tog_today = HitAction::ToggleHabitDay(hab.id, today_d);
            let del_act = HitAction::DeleteHabit(hab.id);
            let ck_r: Rect = (cr.0 + cr.2 - 28.0 * d, cr.1 + 7.0 * d, 20.0 * d, 20.0 * d);
            let del_r: Rect = (ck_r.0 - 20.0 * d, cr.1 + 8.5 * d, 16.0 * d, 16.0 * d);
            let show_del = hover_hit.as_ref() == Some(&del_act)
                || hover_hit.as_ref() == Some(&HitAction::CycleHabitColor(hab.id))
                || hover_hit.as_ref() == Some(&tog_today);
            if show_del {
                let del_hov = hover_hit.as_ref() == Some(&del_act);
                let _ = self.rr(p, del_r, 8.0 * d, if del_hov { col(RED, 235) } else { pal.btn_hover });
                self.sym(p, Sym::Close, del_r.0 + del_r.2 / 2.0, del_r.1 + del_r.3 / 2.0, 6.8 * d, if del_hov { [255, 255, 255] } else { pal.fg }, 0.92);
            }
            let _ = self.rr(p, ck_r, 6.0 * d, if done_today { col(hrgb, 255) } else { pal.btn_bg });
            self.sym(p, Sym::Check, ck_r.0 + ck_r.2 / 2.0, ck_r.1 + ck_r.3 / 2.0, 9.0 * d, if done_today { [255, 255, 255] } else { pal.fg }, if done_today { 1.0 } else { 0.45 });
            hits.push(HitRegion { rect: ck_r, action: tog_today });
            hits.push(HitRegion { rect: del_r, action: del_act });

            // Name & Streak
            let tx = ic_r.0 + ic_r.2 + 8.0 * d;
            let avail = ((if show_del { del_r.0 } else { ck_r.0 }) - tx - 6.0 * d).max(40.0 * d);
            let fit_n = self.fit_text(&hab.name, 10.6 * d, 700, avail);
            self.text_mid(p, &fit_n, 10.6 * d, 700, pal.fg, tx, cr.1 + 12.5 * d, 0, 0.98);
            let streak = hab.streak(today_d);
            self.text_mid(p, &format!("{streak}d"), 8.4 * d, 600, pal.fg, tx, cr.1 + 24.0 * d, 0, 0.65);

            // 7 Rounded Day Tiles (T2..CN + date) like Image 2!
            let tiles_y = cr.1 + 33.5 * d;
            let tiles_h = 21.5 * d;
            let tgap = 4.0 * d;
            let tw = (cr.2 - 16.0 * d - 6.0 * tgap) / 7.0;
            for (di, date) in wk_days.iter().enumerate() {
                let day_num = days_from_civil(date.0, date.1, date.2);
                let is_done = hab.is_done(day_num);
                let tr: Rect = (cr.0 + 8.0 * d + di as f32 * (tw + tgap), tiles_y, tw, tiles_h);
                let act = HitAction::ToggleHabitDay(hab.id, day_num);
                let hov = hover_hit.as_ref() == Some(&act);
                let bg = if is_done {
                    col(hrgb, 240)
                } else if hov {
                    pal.btn_hover
                } else if pal.dark || pal.crystal || pal.clear {
                    Color { A: 48, R: 255, G: 255, B: 255 }
                } else {
                    Color { A: 180, R: 255, G: 255, B: 255 }
                };
                let _ = self.rr(p, tr, 5.5 * d, bg);

                let wd = calendar::weekday(date.0, date.1, date.2);
                let wd_s = calendar::weekday_short(wd, current_lang);
                let lbl = format!("{wd_s}{}", date.2);
                let ink = if is_done {
                    if timetable::is_light_block(hab.color) { [30, 36, 20] } else { [255, 255, 255] }
                } else {
                    pal.fg
                };
                let fit_l = self.fit_text(&lbl, 7.4 * d, if is_done { 700 } else { 600 }, tr.2 - 2.0 * d);
                self.text_mid(p, &fit_l, 7.4 * d, if is_done { 700 } else { 600 }, ink, tr.0 + tr.2 / 2.0, tr.1 + tr.3 / 2.0, 1, if is_done { 1.0 } else { 0.72 });
                hits.push(HitRegion { rect: tr, action: act });
            }

            y += card_h + card_gap;
        }
        Some(list_area)
    }
}
