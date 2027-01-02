//! Virtualized, local library and per-space composition. No shell mutations.
use super::*;
const TYPES: [&str; 6] = ["Все типы", "Папки", "Программы и ярлыки", "Документы и текст", "Изображения", "Прочее"];
pub(super) const ROWS: usize = 7;
pub(super) const MEMBERS: usize = 5;
const STEP: f32 = 45.;
const TOP: f32 = 230.;
pub(super) const INSPECT_COUNT: usize = 4;
const SLIDER_X: f32 = 742.;
const SLIDER_W: f32 = 194.;
const LIMITS: [(u8, u8); 3] = [(28, 56), (1, 32), (40, 100)];

fn slider_value(n: usize, x: f32) -> u8 {
    let (lo, hi) = LIMITS[n];
    let t = ((x - SLIDER_X) / SLIDER_W).clamp(0., 1.);
    lo + (t * f32::from(hi - lo)).round() as u8
}
pub(super) fn step_value(n: usize, current: u8) -> u8 {
    let (lo, hi) = LIMITS[n];
    if current >= hi {
        lo
    } else {
        current.clamp(lo, hi).saturating_add([4, 4, 10][n]).min(hi)
    }
}
#[test]
fn shortcut_slider_bounds_match_desktop() {
    for (n, (lo, hi)) in LIMITS.into_iter().enumerate() {
        assert_eq!(slider_value(n, SLIDER_X - 50.), lo);
        assert_eq!(slider_value(n, SLIDER_X + SLIDER_W + 50.), hi);
        assert_eq!(step_value(n, hi - 1), hi);
        assert_eq!(step_value(n, hi), lo);
    }
    assert_eq!(slider_value(2, SLIDER_X + SLIDER_W * 0.75), 85);
}
#[derive(Default)]
pub(super) struct Library {
    pub menu: Option<usize>,
    pub inspect: Option<usize>,
    pub offset: usize,
    pub dragging: Option<(bool, f32)>,
    pub query: String,
    pub select_all: bool,
    pub entries: usize,
    pub members: usize,
    pub hint: Option<usize>,
    pub picks: smooth_core::studio::Picks,
    pub anchor: Option<PathBuf>,
}
fn thin(u: &mut Canvas, a: Rect, text: &str, act: Action, on: bool) {
    let col = if on { u.accent } else { rgb(MUTED) };
    if u.hover == Some(act) {
        u.p.fill(a, 9., col.alpha(0.09))
    }
    u.p.text(text, a, TextStyle { size: 14., weight: if on { 650 } else { 490 }, align: Align::Center, color: col, wrap: false });
    if on {
        u.p.fill(rect(a.x + 10., a.bottom() - 2., a.w - 20., 2.), 1., col)
    }
    u.hits.push((a, act))
}
fn bar(u: &mut Canvas, r: Rect, first: usize, count: usize, total: usize, right: bool) {
    if total <= count {
        return;
    }
    let h = (r.h * count as f32 / total as f32).max(26.);
    let y = r.y + (r.h - h) * first as f32 / (total - count) as f32;
    let hovered = u.hover == Some(Action::Scroll(right)) || u.pressed == Some(Action::Scroll(right));
    u.p.fill(r.inset(5., 0.), 4., rgb(TXT).alpha(0.06));
    u.p.fill(rect(r.x + if hovered { 3. } else { 5. }, y, if hovered { 8. } else { 4. }, h), 4., if hovered { u.accent } else { rgb(TXT).alpha(0.39) });
    u.hits.push((r, Action::Scroll(right)));
}
/// A picker button: file glyph + label, the same face as a regular button.
fn file_pick(u: &mut Canvas, a: Rect, glyph: char, label: &str, act: Action) {
    let hot = u.hover == Some(act);
    let face = if u.pressed == Some(act) { a.inset(1., 1.) } else { a };
    u.p.fill(face, 10., rgb(TXT).alpha(if hot { 0.14 } else { 0.067 }));
    u.p.stroke(face, 10., 1., rgb(TXT).alpha(if hot { 0.36 } else { 0.07 }));
    u.p.icon(glyph, rect(face.x + 9., face.y + 8., 18., 18.), 11., rgb(TXT));
    u.p.text(label, rect(face.x + 31., face.y, face.w - 31., face.h), TextStyle { size: 13., weight: 600, align: Align::Left, color: rgb(TXT), wrap: false });
    u.hits.push((a, act))
}
impl Editor {
    pub(super) fn display(&self, i: usize) -> &str {
        let (path, name) = &self.rows[i];
        self.d.aliases.get(path).map_or(name.as_str(), String::as_str)
    }
    pub(super) fn track_tile(&mut self, n: usize, x: f32) {
        let Some((path, _)) = self.library.inspect.and_then(|i| self.rows.get(i)) else { return };
        let v = self.d.current().tile_view.entry(path.clone()).or_insert([44, 17, 100, 1]);
        v[n] = slider_value(n, x - SIDE);
    }
    pub(super) fn track(&mut self, right: bool, y: f32, begin: bool) {
        let (at, h, count, total, first) = if right { (265., 235., MEMBERS, self.library.members, self.right) } else { (TOP, STEP * ROWS as f32, ROWS, self.library.entries, self.page) };
        if total <= count {
            return;
        }
        let thumb = (h * count as f32 / total as f32).max(26.);
        let delta = y - at - (h - thumb) * first as f32 / (total - count) as f32;
        if begin {
            self.library.dragging = Some((right, if (0.0..=thumb).contains(&delta) { delta } else { thumb / 2. }));
        }
        let grab = self.library.dragging.map_or(0., |(_, v)| v);
        let row = smooth_core::studio::scroll_row(total, count, (y - at - grab) / (h - thumb));
        if right {
            self.right = row
        } else {
            self.page = row
        }
    }
    pub(super) fn catalog_view(&self, u: &mut Canvas, left: &[usize], tiles: &[usize], compact: bool) {
        let fg = rgb(TXT);
        let muted = rgb(MUTED);
        let p = u.p;
        let accent = u.accent;
        let library = self.tab == 1;
        let narrow = library && !compact;
        let trim = if narrow { 94. } else if compact { 0. } else { -64. };
        if !compact {
            u.box_at(rect(23., 136., 400. - trim, 466.), 14.)
        }
        let selected = self.field == Some(Field::Search);
        let a = rect(35., 145., 374. - trim, 39.);
        p.fill(a, 12., rgb(0x08080a).alpha(0.34));
        p.stroke(a, 12., 1., if selected { accent } else { fg.alpha(0.17) });
        p.icon('\u{E721}', rect(46., 154., 22., 21.), 15., if selected { accent } else { muted });
        let q = &self.library.query;
        if q.is_empty() {
            u.text(
                if selected {
                    "│  Введите название"
                } else if self.apps {
                    "Искать приложение"
                } else {
                    "Найти файл или ярлык"
                },
                rect(76., 145., 274. - trim, 39.),
                14.,
                muted,
                false,
            );
            u.text("Ctrl+F", rect(354. - trim, 145., 55., 39.), 12., muted, false)
        } else {
            let tail = q.chars().rev().take(27).collect::<Vec<_>>().into_iter().rev().collect::<String>();
            if selected && self.library.select_all {
                p.fill(rect(74., 151., p.measure(&tail, 14., 450).min(273. - trim) + 5., 26.), 5., accent.alpha(0.25))
            }
            u.text(&format!("{tail}{}", if selected { "│" } else { "" }), rect(76., 145., 286. - trim, 39.), 14., fg, false);
        }
        u.hits.push((a, Action::Input));
        if !q.is_empty() {
            thin(u, rect(372. - trim, 148., 34., 31.), "×", Action::Empty, false)
        }
        // The list has its name right above the tabs it belongs to.
        u.text("Доступные ярлыки", rect(35., 184., 340. - trim, 13.), 11.5, muted, true);
        if narrow {
            thin(u, rect(31., 197., 63., 32.), "Стол", Action::Source(false), !self.apps);
            thin(u, rect(95., 197., 107., 32.), "Приложения", Action::Source(true), self.apps);
        } else {
            thin(u, rect(33., 197., 118., 32.), "Рабочий стол", Action::Source(false), !self.apps);
            thin(u, rect(155., 197., 136., 32.), "Все приложения", Action::Source(true), self.apps);
        }
        for (i, glyph) in ['\u{E71C}', '\u{E8CB}', '\u{E712}'].into_iter().enumerate() {
            if i == 0 && self.apps {
                continue;
            }
            let a = rect(301. - trim + i as f32 * 37., 197., 33., 32.);
            let on = self.library.menu == Some(i) || i == 0 && self.category != 0 || i == 1 && self.descending || i == 2 && !self.all;
            if on || u.hover == Some(Action::Drop(i)) {
                p.fill(a, 9., accent.alpha(0.16))
            }
            p.icon(glyph, a, 15., if on { accent } else { fg });
            u.hits.push((a, Action::Drop(i)))
        }
        if left.is_empty() {
            u.text("Нет совпадений", rect(55., 290., 337. - trim, 34.), 18., fg, true);
            u.button(Action::ShowAll, "Очистить поиск и фильтры", rect(55., 345., 258., 39.), false);
        }
        for (j, &i) in left.iter().enumerate() {
            let y = TOP + j as f32 * STEP;
            let path = &self.rows[i].0;
            let used = self.d.contains_link(self.d.active, path);
            let row = rect(33., y, 368. - trim, 43.);
            let act = if library { Action::Inspect(i) } else { Action::Link(i) };
            let picked = self.library.picks.contains(path);
            let chosen = picked || (library && self.library.inspect == Some(i));
            let shift = if !library && !compact { 23. } else { 0. };
            let hot = self.hot == Some(act) || self.hot == Some(Action::Tick(i));
            if hot || chosen {
                p.fill(row, 12., if chosen { accent.alpha(0.14) } else { fg.alpha(0.08) })
            }
            if narrow && chosen {
                p.stroke(row, 11., 1.6, accent);
            }
            if let Some(Some(pic)) = self.icons.get(&i) {
                p.image_fit(pic, rect(43. + shift, y + 6., 31., 31.), 1.)
            }
            let text_x = 85. + shift;
            let text_w = row.right() - text_x - if library { 30. } else { 45. };
            u.text(self.display(i), rect(text_x, y, text_w, 23.), 14.5, fg, true);
            let modes = self.d.modes.iter().enumerate().filter(|(n, _)| self.d.contains_link(*n, path)).map(|(_, m)| m.name.as_str()).collect::<Vec<_>>().join(" · ");
            let info = if modes.is_empty() {
                if self.apps {
                    "Из меню «Пуск»"
                } else {
                    TYPES[self.kinds[i]]
                }
            } else {
                &modes
            };
            u.text(info, rect(text_x, y + 21., text_w, 20.), 12., if used { accent } else { muted }, false);
            u.hits.push((row, act));
            if library {
                p.icon('\u{E76C}', rect(row.right() - 24., y, 21., 43.), 12., muted);
                continue;
            }
            let x = 378. - trim;
            let col = if used { accent } else { fg };
            p.circle(x, row.cy(), 12., col.alpha(if used || hot { 0.18 } else { 0.06 }));
            p.icon(if used { '\u{E73E}' } else { '\u{E710}' }, rect(x - 10., row.cy() - 10., 20., 20.), 12., col);
            if !compact {
                let check = rect(33., y, 32., 43.);
                p.icon(if picked { '\u{E73D}' } else { '\u{E739}' }, check, 15., if picked { accent } else { muted });
                u.hits.push((check, Action::Pick(i)))
            }
            u.hits.push((rect(x - 20., y + 1., 42., 41.), Action::Tick(i)));
        }
        bar(u, rect(403. - trim, TOP, 14., STEP * ROWS as f32), self.page, ROWS, self.library.entries, false);
        let bottom = match self.hot {
            Some(Action::Drop(n)) => ["Фильтр по типу", "Порядок по названию", "Другие действия", "Управление пространством", "Значок пространства", "Выбрать обложку"].get(n).copied().unwrap_or("Меню").into(),
            Some(Action::Tick(i)) => {
                if self.d.contains_link(self.d.active, &self.rows[i].0) {
                    "Скрыть в этом пространстве".into()
                } else {
                    "Добавить в это пространство".into()
                }
            }
            _ if self.apps => format!("Найдено: {}", self.library.entries),
            _ => format!("Найдено: {}  ·  {}", self.library.entries, TYPES[self.category]),
        };
        u.text(&bottom, rect(43., 552., 260. - trim, 38.), 13., muted, false);
        u.button(Action::All, if self.all { "Все" } else { "Свободные" }, rect(306. - trim, 555., 100., 31.), !self.all);
        if !compact {
            if library || !self.library.picks.is_empty() {
                self.inspector(u)
            } else {
                self.composition(u, tiles)
            }
        }
        if let Some(i) = self.library.hint.filter(|&i| i < self.rows.len()) {
            if let Some((r, _)) = u.hits.iter().find(|(_, a)| Some(*a) == self.hot && matches!(a, Action::Inspect(j) | Action::Link(j) | Action::Hide(j) if *j == i)) {
                let x = r.x;
                let width = r.w;
                let h = p.height(self.display(i), 14., 570, width - 24.).clamp(22., 96.) + 18.;
                let a = rect(x, if r.y > 330. { r.y - h - 3. } else { r.bottom() + 3. }, width, h);
                p.fill(a, 13., rgb(0x19181a));
                p.stroke(a, 13., 1., fg.alpha(0.23));
                p.text(self.display(i), a.inset(12., 7.), TextStyle { size: 14., weight: 570, align: Align::Left, color: fg, wrap: true })
            }
        }
    }
    fn composition(&self, u: &mut Canvas, tiles: &[usize]) {
        let p = u.p;
        let fg = rgb(TXT);
        let muted = rgb(MUTED);
        u.box_at(rect(501., 136., 531., 466.), 14.);
        // The header pairs the big colored badge with the inline space-name field.
        let badge = rect(519., 147., 58., 58.);
        let on = self.library.menu == Some(4) || u.hover == Some(Action::Drop(4));
        p.fill(badge, 14., u.accent.mix(rgb(0xffdac5), if on { 0.38 } else { 0.10 }));
        let pic = self.pictures.get(&self.mode().badge).cloned().flatten();
        draw_mark(p, space_icon(&self.mode().name, &self.mode().badge), pic.as_deref(), badge.inset(12., 12.), 28., rgb(0x211c1b));
        p.icon('\u{E70D}', rect(badge.x + 37., badge.bottom() - 15., 15., 13.), 8., rgb(0x211c1b).alpha(0.72));
        u.hits.push((badge, Action::Drop(4)));
        u.text(&format!("{}: {}", duo("Состав", "Space contents"), self.mode().name), rect(591., 147., 380., 26.), 17., fg, true);
        u.button(Action::Drop(3), "•••", rect(973., 153., 41., 33.), self.library.menu == Some(3));
        let name = rect(591., 178., 369., 32.);
        let on = self.field == Some(Field::Rename) || u.hover == Some(Action::Rename);
        p.fill(name, 9., rgb(0x08080a).alpha(0.34));
        p.stroke(name, 9., 1., if on { u.accent } else { fg.alpha(0.17) });
        u.text(&self.mode().name, rect(603., 178., 320., 32.), 13.5, fg, true);
        p.icon('\u{E70F}', rect(928., 186., 18., 16.), 10., muted);
        u.hits.push((name, Action::Rename));
        let shortcuts = duo("Ярлыки", "Shortcuts");
        let groups = duo("Группы и виджеты", "Groups and widgets");
        u.text(&format!("{shortcuts}: {}     ·     {groups}: {}", self.library.members, self.groups().len()), rect(591., 214., 369., 17.), 12., muted, false);
        u.text(&format!("{} ({})", duo("Включено в пространство", "Included in space"), self.library.members), rect(521., 235., 400., 20.), 13., fg, true);
        p.fill(rect(517., 259., 499., 241.), 12., rgb(0x0a090a).alpha(0.20));
        if tiles.is_empty() {
            p.icon('\u{E8B7}', rect(714., 296., 44., 46.), 33., u.accent);
            u.text("Здесь пока нет ярлыков", rect(625., 352., 282., 37.), 17., fg, true);
            u.text("Выберите слева ярлыки для этого пространства.", rect(560., 398., 421., 33.), 14., muted, false)
        }
        for (j, &i) in tiles.iter().enumerate() {
            let y = 265. + j as f32 * 47.;
            let tile = rect(523., y, 474., 44.);
            let path = &self.rows[i].0;
            p.fill(tile, 8., fg.alpha(0.045));
            if self.hot == Some(Action::Hide(i)) {
                p.stroke(tile, 8., 1., u.accent);
            }
            if let Some(Some(pic)) = self.icons.get(&i) {
                if self.mode().covers.contains_key(path) {
                    p.image_at(pic, rect(534., y + 5., 66., 34.), 6., 1., self.mode().framing(path));
                } else {
                    p.image_fit(pic, rect(548., y + 5., 34., 34.), 1.);
                }
            }
            u.text(self.display(i), rect(612., y, 338., 44.), 15., fg, true);
            p.icon('\u{E738}', rect(957., y, 32., 44.), 14., muted);
            u.hits.push((tile, Action::Hide(i)));
        }
        bar(u, rect(998., 265., 14., 235.), self.right, MEMBERS, self.library.members, true);
        u.button(Action::Duplicate, "Дублировать", rect(517., 501., 138., 37.), false);

        let target = self.group.and_then(|i| self.mode().groups.get(i)).filter(|g| g.card == 0).map_or("Стол", |g| g.title.as_str());
        if self.groups().iter().any(|&k| self.mode().groups[k].card == 0) {
            u.button(Action::Target, &format!("Добавлять в: {target}  ›"), rect(799., 501., 217., 37.), false);
        }
        u.text("Выбор — отметьте ярлыки галочками слева, чтобы назначить их сюда.", rect(519., 545., 499., 21.), 13., muted, false);
        u.text(&format!("Назначение — новые ярлыки встанут в «{target}»."), rect(519., 567., 499., 21.), 13., muted, false)
    }
    // Both inspectors use the same draft grid and item bounds as the desktop.
    // An unassigned shortcut only has an illustrative span, not a physical size.
    pub(super) fn shortcut_preview(&self, u: &Canvas, i: usize, area: Rect) -> Option<(i32, i32)> {
        let mode = self.mode();
        let path = &self.rows[i].0;
        let bounds = mode.groups.iter().filter(|g| !g.loose && g.card == 0).find_map(|g| {
            let pos = g.items.iter().position(|item| item == path)?;
            let m = mode.tile_metrics(g, self.draft_grid(&g.monitor));
            let (_, _, w, h) = mode.cells(g, m).get(pos)?.bounds(m);
            Some((w, h, (m.icon as f32 / m.side as f32 * w.min(h) as f32).min(128.)))
        });
        let [cols, rows] = mode.span(path);
        let (w, h, default_icon) = bounds.unwrap_or((i32::from(cols) * 80, i32::from(rows) * 80, 44.));
        let scale = (area.w / w as f32).min(area.h / h as f32);
        let cell = area.center(w as f32 * scale, h as f32 * scale);
        let radius = mode.corners(path, w, h) * scale;
        let style = mode.tile_view.get(path);
        let alpha = style.map_or(1., |v| v[2].clamp(40, 100) as f32 / 100.);
        u.box_at(cell, radius);
        if let Some(&c) = mode.tile_color.get(path) {
            u.p.fill(cell, radius, rgb(c).alpha(0.7 * alpha));
        }
        if let Some(Some(pic)) = self.icons.get(&i) {
            if mode.covers.contains_key(path) {
                u.p.image_at(pic, cell, radius, alpha, mode.framing(path));
            } else {
                let size = style.map_or(default_icon, |v| (v[0].clamp(28, 56) as f32).min(w.min(h) as f32 - 4.)) * scale;
                u.p.image_fit(pic, cell.center(size, size), alpha);
            }
        }
        u.p.stroke(cell, radius, 2., u.accent);
        bounds.map(|(w, h, _)| (w, h))
    }
    fn inspector(&self, u: &mut Canvas) {
        let p = u.p;
        let fg = rgb(TXT);
        let muted = rgb(MUTED);
        if !self.library.picks.is_empty() {
            u.box_at(rect(501., 136., 531., 466.), 14.);
            let picks = &self.library.picks;
            u.text(&format!("Выбрано ярлыков: {}", picks.len()), rect(521., 152., 330., 43.), 20., fg, true);
            u.button(Action::Unpick, "Снять выбор", rect(861., 156., 145., 36.), false);
            u.text("Ctrl — выбор по одному   ·   Shift — диапазон", rect(521., 197., 482., 31.), 14., muted, false);
            u.text("В каких пространствах показывать", rect(521., 242., 399., 37.), 17., fg, true);
            let first = self.library.offset;
            for (n, m) in self.d.modes.iter().enumerate().skip(first).take(INSPECT_COUNT) {
                let r = rect(521., 288. + (n - first) as f32 * 44., 486., 39.);
                let count = self.d.assigned(n, picks);
                let (sym, label) = if count == 0 {
                    ('\u{E739}', "Ни одного")
                } else if count == picks.len() {
                    ('\u{E73D}', "Все")
                } else {
                    ('\u{E73C}', "Часть")
                };
                p.fill(r, 11., if count > 0 { u.accent.alpha(0.105) } else { fg.alpha(0.05) });
                p.icon(sym, rect(532., r.y, 25., 39.), 16., if count > 0 { u.accent } else { muted });
                u.text(&m.name, rect(571., r.y, 320., 39.), 15., fg, true);
                u.text(label, rect(902., r.y, 104., 39.), 13., u.accent, false);
                u.hits.push((r, Action::Member(n)));
            }
            if self.d.modes.len() > INSPECT_COUNT {
                u.arrow(Action::Right(-1), 929., 241., true);
                u.arrow(Action::Right(1), 969., 241., false)
            }
            u.text("Нажмите, чтобы добавить недостающие или скрыть все выбранные.", rect(521., 467., 490., 34.), 13., muted, false);
            u.button(Action::BatchIcon(true), "Общий значок…", rect(521., 513., 203., 38.), false);
            u.button(Action::BatchIcon(false), "Вернуть значки Windows", rect(735., 513., 252., 38.), false);
            u.text("Только в Morph. Исходные файлы и имена сохраняются.", rect(521., 553., 490., 33.), 13., muted, false);
            return;
        }
        u.box_at(rect(340., 136., 361., 466.), 14.);
        u.box_at(rect(712., 136., 320., 466.), 14.);
        let Some(i) = self.library.inspect.filter(|&i| i < self.rows.len()) else {
            u.text("Выберите ярлык слева", rect(483., 267., 490., 52.), 22., fg, true);
            u.text("Измените значок, подпись или форму плитки.", rect(483., 324., 515., 45.), 15., muted, false);
            return;
        };
        let path = &self.rows[i].0;
        let mode = self.mode();
        let [cols, rows] = mode.span(path);
        let [size, round, opacity, caption] = mode.tile_view.get(path).copied().unwrap_or([44, 17, 100, 1]);
        let bounds = self.shortcut_preview(u, i, rect(367., 271., 306., 165.));
        let title = bounds.map_or_else(|| "Предпросмотр".into(), |(w, h)| format!("Предпросмотр  ·  {w} × {h}"));
        u.text(&title, rect(357., 148., 310., 29.), 17., fg, true);
        for (n, (w, h)) in [(1, 1), (2, 1), (1, 2), (2, 2)].into_iter().enumerate() {
            let a = rect(355. + n as f32 * 84., 187., 78., 72.);
            let active = [cols, rows] == [w, h];
            let color = if active { u.accent } else { fg };
            u.button(Action::Span(w, h), "", a, active);
            let part = rect(a.x, a.y + 5., a.w, 35.).center(w as f32 * 14., h as f32 * 14.);
            p.stroke(part, 3., 1.5, color);
            if active {
                p.fill(part, 3., color.alpha(0.22));
                p.stroke(a, 12., 1.7, color);
            }
            p.text(&format!("{w} × {h}"), rect(a.x, a.y + 40., a.w, 27.), TextStyle { size: 14., weight: 600, color, align: Align::Center, wrap: false });
        }
        let tint = mode.tile_color.get(path).copied();
        if caption != 0 {
            label(p, self.display(i), 357., 443., 327., 15., fg);
        }
        u.text("Цвет", rect(359., 473., 52., 31.), 14., fg, true);
        for (n, color) in [None, Some(0x935748), Some(0x716075), Some(0x475f74), Some(0x416563), Some(0x928e88)].into_iter().enumerate() {
            let a = rect(416. + n as f32 * 45., 474., 36., 28.);
            let act = Action::TileColor(color);
            p.fill(a, 7., rgb(color.unwrap_or(0x25282b)));
            if color.is_none() {
                p.icon('\u{E711}', a, 12., muted);
            }
            p.stroke(a, 7., 2., if color == tint || self.hot == Some(act) { u.accent } else { fg.alpha(0.13) });
            u.hits.push((a, act));
        }
        u.text("Размер плитки внутри группы", rect(359., 512., 323., 27.), 13., muted, false);
        for (n, v) in [cols, rows].into_iter().enumerate() {
            let x = 356. + n as f32 * 170.;
            u.button(Action::Bump(n, -1), "−", rect(x, 548., 30., 34.), false);
            u.text(&format!("{}  {v}", ["Ширина", "Высота"][n]), rect(x + 38., 548., 86., 34.), 13., fg, true);
            u.button(Action::Bump(n, 1), "＋", rect(x + 126., 548., 30., 34.), false);
        }

        u.text("Название", rect(729., 146., 284., 22.), 14., fg, true);
        // The name is an inline field with a pencil, as the space name is.
        let name = rect(729., 174., 286., 33.);
        let on = self.field == Some(Field::Alias);
        p.fill(name, 12., rgb(0x08080a).alpha(0.34));
        p.stroke(name, 12., 1., if on || u.hover == Some(Action::Alias) { u.accent } else { fg.alpha(0.17) });
        u.text(self.display(i), rect(741., 174., 235., 33.), 13.5, fg, true);
        p.icon('\u{E70F}', rect(986., 182., 19., 17.), 10., muted);
        u.hits.push((name, Action::Alias));
        u.text("Значок", rect(729., 213., 284., 20.), 13., fg, true);
        let icon_box = rect(729., 239., 34., 34.);
        p.fill(icon_box, 9., rgb(0x08080a).alpha(0.34));
        p.stroke(icon_box, 9., 1., fg.alpha(0.13));
        if let Some(Some(pic)) = self.icons.get(&i) {
            p.image_fit(pic, icon_box.inset(5., 5.), 1.);
        }
        file_pick(u, rect(771., 239., 120., 34.), '\u{E8B7}', "Значок…", Action::Icon);
        u.button(Action::DefaultIcon, "Как в Windows", rect(895., 239., 121., 34.), false);
        u.text("Обложка", rect(729., 279., 284., 20.), 13., fg, true);
        let covered = mode.covers.contains_key(path);
        let thumb = rect(729., 303., 46., 34.);
        p.fill(thumb, 9., rgb(0x08080a).alpha(0.34));
        p.stroke(thumb, 9., 1., if covered { u.accent.alpha(0.4) } else { fg.alpha(0.13) });
        if covered {
            if let Some(Some(pic)) = self.icons.get(&i) {
                p.image_at(pic, thumb, 9., 1., mode.framing(path));
            }
        } else {
            p.icon('\u{E8B9}', thumb.inset(8., 6.), 15., muted);
        }
        file_pick(u, rect(781., 303., 116., 34.), '\u{E896}', "Обложка…", Action::Cover);
        u.button(Action::Drop(5), duo("Выбрать  ⌄", "Choose  ⌄"), rect(901., 303., 115., 34.), self.library.menu == Some(5));
        for (n, v) in [size, round, opacity].into_iter().enumerate() {
            let y = 345. + n as f32 * 54.;
            let (lo, hi) = LIMITS[n];
            let ratio = f32::from(v.clamp(lo, hi) - lo) / f32::from(hi - lo);
            let value = match n {
                1 if v == 255 => "Капсула".into(),
                2 => format!("{v}%"),
                _ => format!("{v} px"),
            };
            u.text(["Размер значка", "Скругление", "Непрозрачность"][n], rect(730., y, 215., 24.), 14., fg, true);
            let line = rect(SLIDER_X, y + 38., SLIDER_W, 5.);
            p.fill(line, 2.5, fg.alpha(0.22));
            p.fill(rect(line.x, line.y, line.w * ratio, line.h), 2.5, u.accent);
            p.circle(line.x + line.w * ratio, line.cy(), 7., fg);
            u.hits.push((rect(line.x - 10., y + 25., line.w + 20., 31.), Action::TileSlider(n)));
            u.button(Action::TileView(n), &value, rect(949., y + 25., 66., 31.), false);
        }
        // The caption is a segmented control; the active half has no hit, so the toggle cannot flip itself.
        u.text("Подпись", rect(729., 523., 72., 18.), 13., fg, true);
        for (n, (word, on)) in [(duo("Показать", "Show"), caption != 0), (duo("Скрыть", "Hide"), caption == 0)].into_iter().enumerate() {
            let a = rect(807. + n as f32 * 104., 517., 104., 32.);
            if on {
                p.fill(a, 9., u.accent.alpha(0.10));
                p.stroke(a, 9., 1., u.accent);
                p.fill(rect(a.x + 10., a.bottom() - 2., a.w - 20., 2.), 1., u.accent);
                p.text(word, a, TextStyle { size: 14., weight: 650, align: Align::Center, color: u.accent, wrap: false });
            } else {
                thin(u, a, word, Action::TileView(3), false);
            }
        }
        if covered {
            u.button(Action::Uncover, "Без обложки", rect(729., 555., 132., 34.), false);
        }
        u.button(Action::TileView(4), "Сбросить стиль", rect(869., 555., 146., 34.), false);
    }
    pub(super) fn drop_menu(&self, u: &mut Canvas, menu: usize) {
        use Action::*;
        if menu == 4 {
            u.hits.clear();
            u.hits.push((rect(-SIDE, 0., FULL, H), Dismiss));
            let pop = rect(519., 211., 260., 231.);
            u.p.fill(pop, 18., rgb(0x262426));
            u.box_at(pop, 18.);
            for (i, &glyph) in SPACE_MARKS.iter().enumerate() {
                let a = rect(532. + 59. * (i % 4) as f32, 225. + 52. * (i / 4) as f32, 51., 45.);
                u.button(Badge(i), "", a, false);
                u.p.icon(glyph, a, 22., u.accent);
            }
            u.button(Badge(9), "Своё изображение…", rect(533., 335., 231., 41.), false);
            u.button(Badge(8), "По умолчанию", rect(533., 386., 231., 41.), false);
            return;
        }
        let rows = match menu {
            0 => TYPES.iter().enumerate().map(|(i, t)| (Filter(i), *t, self.category == i)).collect::<Vec<_>>(),
            1 => vec![(Order(false), "По названию   А–Я", !self.descending), (Order(true), "По названию   Я–А", self.descending)],
            2 => vec![(Path, "Добавить файл…", false), (Refresh, "Обновить список", false), (ShowAll, "Сбросить фильтры", false)],
            5 => {
                let inspected = self.library.inspect.filter(|&i| i < self.rows.len());
                let covered = inspected.is_some_and(|i| self.mode().covers.contains_key(&self.rows[i].0));
                let mut rows = vec![(Cover, "Выбрать обложку", covered)];
                if let Some(i) = inspected {
                    rows.push((Detail(i), "Форма и кадр", false));
                }
                if covered {
                    rows.push((Uncover, "Без обложки", false));
                }
                rows
            }
            _ => vec![
                (Appearance, "Оформление пространства", false),
                (Move(-1), "Сдвинуть влево", false),
                (Move(1), "Сдвинуть вправо", false),
                (Clear, if self.confirm && self.message.starts_with("Скрыть") { "Скрыть все ярлыки?" } else { "Скрыть все ярлыки" }, false),
                (EmptySpace, if self.confirm && self.message.starts_with("Убрать все") { "Да, очистить" } else { "Очистить пространство" }, false),
                (Delete, if self.confirm && self.message.starts_with("Удалить") { "Удалить пространство?" } else { "Удалить пространство" }, false),
            ],
        };
        let r = rect(
            if menu == 3 { 748. } else if menu == 5 { 756. } else { 152. },
            if menu == 3 { 191. } else if menu == 5 { 341. } else { 225. },
            260.,
            rows.len() as f32 * 41. + 18.,
        );
        u.hits.clear();
        u.hits.push((rect(-SIDE, 0., FULL, H), Dismiss));
        let p = u.p;
        p.fill(r, 17., rgb(0x232124));
        u.box_at(r, 17.);
        for (j, (act, name, on)) in rows.into_iter().enumerate() {
            let a = rect(r.x + 8., r.y + 9. + j as f32 * 41., 244., 39.);
            if on || self.hot == Some(act) {
                p.fill(a, 10., u.accent.alpha(0.16))
            }
            u.text(name, rect(a.x + 15., a.y, 206., 39.), 14., if act == Delete { rgb(0xffb197) } else { rgb(TXT) }, false);
            if on {
                p.icon('\u{E73E}', rect(a.right() - 32., a.y + 8., 21., 22.), 14., u.accent)
            }
            u.hits.push((a, act))
        }
    }
}
