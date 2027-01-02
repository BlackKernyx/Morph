//! A separate, reversible working copy for one widget. The desktop only receives committed drafts.
use std::cell::Cell;
use super::*;
use smooth_core::design::{Design, Part, Source, Tap};
const INKS: [u32; 8] = [0xfffaf6, 0xffa487, 0xf6d492, 0xbde8bf, 0x94d9ea, 0xd0b9ff, 0x312f35, 0x151517];
const FILLS: [u32; 6] = [0x252326, 0x231c1c, 0x242a20, 0x133330, 0x32283e, 0xeee6de];
const SOURCES: [Source; 13] =
    [Source::Text, Source::Clock, Source::Date, Source::Cpu, Source::Ram, Source::Gpu, Source::Song, Source::Graph, Source::Shape, Source::Dial, Source::RamGraph, Source::GpuGraph, Source::Image];
const NAMES: [&str; 13] = ["Надпись", "Время", "Дата", "ЦП", "ОЗУ", "GPU", "Трек", "График ЦП", "Фигура", "Циферблат", "График ОЗУ", "График GPU", "Изображение"];
fn source(v: Source) -> usize {
    SOURCES.iter().position(|s| *s == v).unwrap_or(0)
}
#[derive(PartialEq, Clone, Copy)]
pub(super) enum Menu {
    Source,
    Font,
    Click,
    Insert,
    Ink,
}
const FONTS: [&str; 4] = ["Segoe UI", "Полужирный", "Consolas", "Georgia"];
const TAPS: [Tap; 4] = [Tap::None, Tap::Quick, Tap::Timer, Tap::Media];
const ACTIONS: [&str; 4] = ["Без действия", "Быстрые настройки", "Таймер", "Музыка · пуск / пауза"];
/// Snap the selected layer against the card: horizontal first, vertical second.
const EDGES: [&str; 6] = ["⇤", "↔", "⇥", "↑", "↕", "↓"];
#[derive(PartialEq, Clone, Copy)]
pub(super) enum Tool {
    Select(Menu, usize),
    Dismiss,
    Wallpaper,
    Resize(usize),
    Start(usize),
    Edit,
    Preview,
    Library(bool),
    Prev(i32),
    Close,
    Keep,
    Apply,
    Title,
    Scene(usize),
    Add,
    Layer(usize),
    Drag(usize),
    Shift(i32),
    Remove,
    Clone,
    Text,
    Bind,
    Font,
    Color(usize),
    Fill(usize),
    Backdrop,
    Clear,
    Animate,
    Click,
    Step(usize, i16),
    Undo,
    Redo,
    Reset,
    Panel(bool),
    Show,
    Snap,
    Zoom(i32),
    Slide,
    Name,
    Hex,
    File,
    Visible(usize),
    Lock(usize),
    AlignLayer(usize),
    /// Opens the overlay with the preset inks of the colour field.
    Swatches,
}
pub(super) struct Board {
    pub d: Design,
    original: Design,
    overwrite: bool,
    history: Vec<Design>,
    redo: Vec<Design>,
    pub group: Option<usize>,
    sel: usize,
    scene: usize,
    object: bool,
    drag: Option<(f32, f32, i16, i16, bool)>,
    pub menu: Option<Menu>,
    wallpaper: Option<Rc<Bitmap>>,
    image: Option<Rc<Bitmap>>,
    /// The picture layers of `d` by path; `None` marks a refused file.
    shots: widget_art::Shots,
    /// Zoom relative to the fit scale, in per-mille; 1000 fits the stage exactly.
    zoom: u16,
    snap: bool,
    preview: bool,
    sliding: bool,
    /// The editor spans the whole window; remembered between draws for drag math.
    wide: Cell<f32>,
    /// The x and width of the last drawn opacity track.
    slider: Cell<(f32, f32)>,
}
/// Full-width editor columns: the layers panel, the stage and the property panel.
fn layout(wide: f32) -> (f32, f32, f32, f32) {
    let lw = wide * 0.22;
    (lw, lw + 6., wide * 0.53 - 6., wide * 0.76)
}
fn area(wide: f32) -> Rect {
    let (_, sx, sw, _) = layout(wide);
    rect(sx + 15., 160., sw - 30., 385.)
}
fn short(s: &str, n: usize) -> String {
    let mut out: String = s.chars().take(n).collect();
    if s.chars().count() > n {
        out.push('…')
    }
    out
}
fn default_name(l: &Part) -> String {
    if l.source == Source::Text {
        l.text.clone()
    } else {
        NAMES[source(l.source)].into()
    }
}
fn layer_name(l: &Part) -> String {
    short(&l.name.clone().filter(|v| !v.trim().is_empty()).unwrap_or_else(|| default_name(l)), 12)
}
fn btn(u: &mut Canvas, v: Tool, s: &str, x: f32, y: f32, w: f32, h: f32, on: bool) {
    u.button(Action::Art(v), s, rect(x, y, w, h), on)
}
/// A compact icon button: Fluent glyphs need the icon font, not the text path.
fn icon_button(u: &mut Canvas, v: Tool, code: char, a: Rect, on: bool) {
    let act = Action::Art(v);
    let hot = u.hover == Some(act);
    let color = if on { u.accent } else { rgb(TXT).alpha(0.62) };
    u.p.fill(a, 8., color.alpha(if on { 0.18 } else if hot { 0.14 } else { 0.067 }));
    u.p.stroke(a, 8., 1., color.alpha(if on || hot { 0.36 } else { 0.07 }));
    u.p.icon(code, a.inset(3., 3.), 12., color);
    u.hits.push((a, act))
}
/// A side label: the caption that names the control beside it.
pub(super) fn side(u: &mut Canvas, s: &str, x: f32, y: f32, w: f32, h: f32) {
    u.text(s, rect(x, y + (h - 15.) / 2., w, 16.), 10.5, rgb(TXT).alpha(0.64), false)
}
/// A rounded value input: − and ＋ live inside its ends, the number between them.
/// One thin border, the same for every input of the column.
fn stepper(u: &mut Canvas, i: usize, value: i16, x: f32, y: f32, w: f32, by: i16) {
    let a = rect(x, y, w, 32.);
    u.p.fill(a, 8., rgb(TXT).alpha(0.05));
    u.p.stroke(a, 8., 1., rgb(TXT).alpha(0.15));
    u.p.text(&value.to_string(), rect(x + 16., y + 6., w - 32., 20.), TextStyle { size: 12.5, weight: 620, align: Align::Center, color: rgb(TXT), wrap: false });
    for (act, glyph, mx) in [(Tool::Step(i, -by), "−", x + 1.), (Tool::Step(i, by), "＋", x + w - 17.)] {
        let hit = Action::Art(act);
        let hot = u.hover == Some(hit);
        if hot {
            u.p.fill(rect(mx, y + 2., 16., 28.), 7., rgb(TXT).alpha(0.09));
        }
        u.p.text(glyph, rect(mx, y + 6., 16., 20.), TextStyle { size: 13., weight: 600, align: Align::Center, color: rgb(TXT).alpha(if hot { 1. } else { 0.72 }), wrap: false });
        u.hits.push((rect(mx, y, 16., 32.), hit));
    }
}
/// A rounded field that opens the keyboard; the pencil points at the text.
fn editable(u: &mut Canvas, v: Tool, s: &str, a: Rect, on: bool) {
    let act = Action::Art(v);
    let hot = u.hover == Some(act);
    u.p.fill(a, 8., if on { u.accent.alpha(0.10) } else { rgb(TXT).alpha(if hot { 0.09 } else { 0.05 }) });
    u.p.stroke(a, 8., 1., if on { u.accent.alpha(0.45) } else { rgb(TXT).alpha(if hot { 0.28 } else { 0.15 }) });
    u.p.icon('\u{E70F}', rect(a.x + 9., a.y + 8., 15., 15.), 11., if on { u.accent } else { rgb(TXT).alpha(0.62) });
    u.p.text(s, rect(a.x + 30., a.y + 6., a.w - 36., 20.), TextStyle { size: 12.5, weight: 620, align: Align::Left, color: rgb(TXT), wrap: false });
    u.hits.push((a, act))
}
/// What leads a toolbar chip: a font glyph, or one of the two marks whose
/// icon-font codepoints are not worth trusting.
#[derive(Clone, Copy)]
enum Mark {
    Glyph(char),
    Circle,
    Stack,
}
/// A toolbar chip: one thin border, a leading mark and a label.
fn chip(u: &mut Canvas, v: Tool, mark: Mark, s: &str, a: Rect) {
    let act = Action::Art(v);
    let hot = u.hover == Some(act);
    let col = rgb(TXT).alpha(if hot { 0.98 } else { 0.86 });
    u.p.fill(a, 10., rgb(TXT).alpha(if hot { 0.12 } else { 0.05 }));
    u.p.stroke(a, 10., 1., rgb(TXT).alpha(if hot { 0.30 } else { 0.13 }));
    match mark {
        Mark::Glyph(c) => u.p.icon(c, rect(a.x + 7., a.y + 7., 16., 16.), 12., col),
        Mark::Circle => u.p.stroke(rect(a.x + 8., a.y + 8., 14., 14.), 7., 1.4, col),
        Mark::Stack => {
            u.p.fill(rect(a.x + 8., a.y + 8., 16., 3.5), 1.75, col);
            u.p.fill(rect(a.x + 8., a.y + 13.2, 13., 3.5), 1.75, col);
            u.p.fill(rect(a.x + 8., a.y + 18.4, 10., 3.5), 1.75, col);
        }
    }
    u.p.text(s, rect(a.x + 28., a.y + 5., a.w - 32., 20.), TextStyle { size: 12.5, weight: 600, align: Align::Left, color: col, wrap: false });
    u.hits.push((a, act))
}
/// A segmented row of glyph cells under one thin border.
fn segment(u: &mut Canvas, x: f32, y: f32, w: f32, h: f32, glyphs: &[&str], tools: &[Tool], on: Option<usize>) {
    let cw = w / glyphs.len() as f32;
    u.p.fill(rect(x, y, w, h), 8., rgb(TXT).alpha(0.05));
    u.p.stroke(rect(x, y, w, h), 8., 1., rgb(TXT).alpha(0.15));
    for (i, g) in glyphs.iter().enumerate() {
        let c = rect(x + i as f32 * cw, y, cw, h);
        if i > 0 {
            u.p.fill(rect(c.x, y + 5., 1., h - 10.), 0., rgb(TXT).alpha(0.13));
        }
        let act = Action::Art(tools[i]);
        let picked = on == Some(i);
        if picked || u.hover == Some(act) {
            u.p.fill(c, 7., if picked { u.accent.alpha(0.2) } else { rgb(TXT).alpha(0.09) });
        }
        u.p.text(g, rect(c.x, y + 5., cw, h - 10.), TextStyle { size: 13., weight: 600, align: Align::Center, color: if picked { u.accent } else { rgb(TXT).alpha(0.82) }, wrap: false });
        u.hits.push((c, act));
    }
}
impl Board {
    pub fn new(d: Design, group: Option<usize>) -> Self {
        let image = widget_art::picture(&d);
        let mut shots = widget_art::Shots::new();
        widget_art::warm_shots(&mut shots, &d);
        Self {
            overwrite: false,
            original: d.clone(),
            d,
            history: vec![],
            redo: vec![],
            group,
            sel: 0,
            scene: 0,
            menu: None,
            wallpaper: None,
            object: false,
            drag: None,
            image,
            shots,
            zoom: 1000,
            snap: true,
            preview: false,
            sliding: false,
            wide: Cell::new(W),
            slider: Cell::new((0., 1.)),
        }
    }
    fn record(&mut self) {
        if self.history.len() >= 32 {
            self.history.remove(0);
        }
        self.overwrite = false;
        self.redo.clear();
        self.history.push(self.d.clone())
    }
    fn sync(&mut self) {
        self.sel = self.sel.min(self.d.layers.len().saturating_sub(1));
        self.image = widget_art::picture(&self.d);
        widget_art::warm_shots(&mut self.shots, &self.d)
    }
    pub fn begin(&mut self, i: usize, x: f32, y: f32, resize: bool) {
        self.sel = i;
        self.object = false;
        let l = &self.d.layers[i];
        if l.lock {
            self.drag = None;
            return;
        }
        self.drag = Some(if resize { (x, y, l.w, l.h, true) } else { (x, y, l.x, l.y, false) });
        self.record()
    }
    pub fn moving(&mut self, x: f32, y: f32) -> bool {
        let Some((a, b, u, v, resize)) = self.drag else { return false };
        let s = widget_art::frame(&self.d, area(self.wide.get())).1 * self.zoom as f32 / 1000.;
        let l = &mut self.d.layers[self.sel];
        let mut dx = u.saturating_add(((x - a) / s).round() as i16);
        let mut dy = v.saturating_add(((y - b) / s).round() as i16);
        if resize {
            l.stretch(dx, dy, self.d.width, self.d.height)
        } else {
            if self.snap {
                dx -= dx.rem_euclid(4);
                dy -= dy.rem_euclid(4);
                if (dx + l.w - self.d.width).abs() <= 4 {
                    dx = self.d.width - l.w;
                }
                if (dy + l.h - self.d.height).abs() <= 4 {
                    dy = self.d.height - l.h;
                }
            }
            l.x = dx;
            l.y = dy;
            l.fit(self.d.width, self.d.height)
        }
        true
    }
    pub fn end(&mut self, revert: bool) -> bool {
        if self.drag.take().is_none() {
            return false;
        }
        if revert {
            if let Some(v) = self.history.pop() {
                self.d = v
            }
        } else if self.history.last() == Some(&self.d) {
            self.history.pop();
        }
        true
    }
    pub fn begin_slide(&mut self) {
        self.record();
        self.sliding = true;
    }
    pub fn slide_opacity(&mut self, x: f32) {
        if !self.sliding {
            return;
        }
        let (tx, tw) = self.slider.get();
        let t = ((x - tx) / tw.max(1.)).clamp(0., 1.);
        if let Some(l) = self.d.layers.get_mut(self.sel) {
            l.opacity = (t * 100.).round() as u8;
        }
    }
    /// Roll back a slider drag that never finished, e.g. Esc or a lost capture.
    pub fn cancel_slide(&mut self) {
        if !self.sliding {
            return;
        }
        self.sliding = false;
        if let Some(v) = self.history.pop() {
            self.d = v;
            self.sync();
        }
    }
    pub fn finish_slide(&mut self) {
        self.sliding = false;
    }
    pub fn input(&mut self, which: Field, value: String) {
        if which == Field::LayerInk {
            if let Some(c) = u32::from_str_radix(value.trim(), 16).ok().filter(|c| *c <= 0xffffff) {
                self.record();
                if let Some(l) = self.d.layers.get_mut(self.sel) {
                    l.ink = c;
                }
            }
            return;
        }
        self.record();
        match which {
            Field::BoardTitle => self.d.title = value.chars().take(80).collect(),
            Field::LayerName => {
                if let Some(l) = self.d.layers.get_mut(self.sel) {
                    l.name = Some(value.chars().take(48).collect())
                }
            }
            _ => {
                if let Some(l) = self.d.layers.get_mut(self.sel) {
                    l.text = value.chars().take(200).collect()
                }
            }
        }
    }
    pub fn previewing(&self) -> bool {
        self.preview
    }
    pub fn draw(&self, e: &Editor, u: &mut Canvas) {
        use Tool::*;
        let wide = e.width.max(W);
        self.wide.set(wide);
        let (_, _, _, rx) = layout(wide);
        let d = &self.d;
        btn(u, Close, "←  Виджеты", 26., 16., 118., 37., false);
        u.text("Live Canvas", rect(152., 10., 175., 50.), 21., rgb(TXT), true);
        if self.preview {
            u.text(&format!("Просмотр  ·  {}", d.title), rect(336., 18., rx - 346., 37.), 15., rgb(MUTED), false);
            self.watch(e, u);
            return;
        }
        btn(u, Title, &format!("✎   {}", short(&d.title, 22)), wide - 346., 16., 240., 37., false);
        btn(u, Reset, "Сначала", wide - 106., 16., 84., 37., false);
        self.layer_list(u, wide);
        self.stage(e, u, wide);
        self.props(u, wide);
        self.bottom(e, u, wide);
        if let Some(menu) = self.menu {
            u.hits.clear();
            u.hits.push((rect(0., 0., wide, H), Action::Art(Dismiss)));
            if menu == Menu::Ink {
                self.ink_menu(u, wide);
                return;
            }
            let (title, items, on): (&str, &[&str], Option<usize>) = match menu {
                Menu::Insert => ("Добавить слой", &NAMES, None),
                Menu::Source => ("Источник данных", &NAMES, d.layers.get(self.sel).map(|v| source(v.source))),
                Menu::Font => ("Шрифт", &FONTS, d.layers.get(self.sel).map(|v| v.font as usize)),
                Menu::Click => ("При нажатии", &ACTIONS, TAPS.iter().position(|t| *t == d.tap)),
                // The ink overlay returns before the list menus are built.
                Menu::Ink => ("Цвет", &[], None),
            };
            let height = 68. + items.len().div_ceil(2) as f32 * 48.;
            let x = if menu == Menu::Insert { 28. } else { wide - 15. - 422. };
            let y = match menu {
                Menu::Insert => 123.,
                Menu::Source => 510. - 6. - height,
                _ => 315.,
            };
            let body = rect(x, y, 422., height);
            u.p.fill(body, 21., rgb(0x242225));
            u.box_at(body, 21.);
            u.text(title, rect(x + 20., y + 9., 320., 38.), 16., rgb(TXT), true);
            btn(u, Dismiss, "×", x + 371., y + 9., 34., 32., false);
            for (i, n) in items.iter().enumerate() {
                btn(u, Select(menu, i), n, x + 15. + (i % 2) as f32 * 200., y + 52. + (i / 2) as f32 * 48., 191., 40., on == Some(i))
            }
        }
    }
    /// A modal look at the card alone, without any editing handles.
    fn watch(&self, e: &Editor, u: &mut Canvas) {
        use Tool::*;
        let p = u.p;
        let d = &self.d;
        let wide = self.wide.get();
        let stage = rect(22., 78., wide - 44., 522.);
        let bg = match self.scene {
            0 => rgb(0x161515).alpha(0.12),
            1 => rgb(0xece6e0),
            _ => rgb(0x101012),
        };
        p.fill(stage, 19., bg);
        p.stroke(stage, 19., 1., rgb(0xffffff).alpha(0.16));
        let fg = if self.scene == 1 { rgb(0x292429) } else { rgb(TXT) };
        if let Some(pic) = self.wallpaper.as_ref().filter(|_| self.scene == 3) {
            p.image(pic, stage, 19., 1.);
            p.fill_gradient(stage, 19., &[(0., rgb(0).alpha(0.24)), (0.45, rgb(0).alpha(0.03)), (1., rgb(0).alpha(0.30))], false);
        } else {
            for col in 0..=(((wide - 74.) - 30.) / 25.) as usize {
                p.fill(rect(37. + col as f32 * 25., 100., 1., 470.), 0., fg.alpha(0.05));
            }
            for row in 0..=(470. / 25.) as usize {
                p.fill(rect(37., 100. + row as f32 * 25., wide - 74., 1.), 0., fg.alpha(0.05));
            }
        }
        let zone = rect(60., 96., wide - 120., 486.);
        widget_art::draw_scaled(p, d, zone, &e.live, self.image.as_deref(), &self.shots, widget_art::fit_permille(d, zone));
        u.text("Просмотр без правок  ·  Esc или кнопка — вернуться", rect(26., 610., 380., 33.), 13., rgb(MUTED), false);
        btn(u, Show, "Выйти из просмотра", 418., 621., 220., 43., true);
    }
    fn layer_list(&self, u: &mut Canvas, wide: f32) {
        use Tool::*;
        let d = &self.d;
        let (lw, _, _, _) = layout(wide);
        u.box_at(rect(20., 78., lw - 20., 522.), 19.);
        u.text("Слои", rect(34., 87., 60., 36.), 17., rgb(TXT), true);
        if d.layers.len() < 12 {
            btn(u, Add, "＋ Слой", lw - 92., 88., 72., 34., true)
        }
        for (i, l) in d.layers.iter().enumerate() {
            let y = 134. + i as f32 * 33.;
            icon_button(u, Visible(i), if l.visible { '\u{E890}' } else { '\u{E7B1}' }, rect(28., y, 30., 29.), false);
            btn(u, Layer(i), &layer_name(l), 60., y, lw - 96., 29., i == self.sel && !self.object);
            icon_button(u, Lock(i), if l.lock { '\u{E72E}' } else { '\u{E785}' }, rect(lw - 32., y, 28., 29.), l.lock);
        }
        if d.layers.is_empty() {
            u.text("Добавьте первый слой", rect(34., 138., lw - 60., 40.), 13., rgb(MUTED), false)
        } else {
            for (i, (t, s)) in [(Shift(-1), "↑"), (Shift(1), "↓"), (Clone, "⧉"), (Remove, "−")].into_iter().enumerate() {
                btn(u, t, s, 34. + i as f32 * 45., 551., 40., 34., false)
            }
        }
    }
    fn stage(&self, e: &Editor, u: &mut Canvas, wide: f32) {
        use Tool::*;
        let p = u.p;
        let d = &self.d;
        let (_, sx, sw, _) = layout(wide);
        let stage = rect(sx, 78., sw, 522.);
        let bg = match self.scene {
            0 => rgb(0x161515).alpha(0.12),
            1 => rgb(0xece6e0),
            _ => rgb(0x101012),
        };
        p.fill(stage, 19., bg);
        p.stroke(stage, 19., 1., rgb(0xffffff).alpha(0.16));
        let fg = if self.scene == 1 { rgb(0x292429) } else { rgb(TXT) };
        if let Some(pic) = self.wallpaper.as_ref().filter(|_| self.scene == 3) {
            p.image(pic, stage, 19., 1.);
            p.fill_gradient(stage, 19., &[(0., rgb(0).alpha(0.24)), (0.45, rgb(0).alpha(0.03)), (1., rgb(0).alpha(0.30))], false);
            p.fill(rect(sx + 14., 514., sw - 28., 74.), 14., rgb(0x141314).alpha(0.78));
        } else {
            for col in 0..=((sw - 30.) / 25.) as usize {
                p.fill(rect(sx + 15. + col as f32 * 25., 160., 1., 385.), 0., fg.alpha(0.05));
            }
            for row in 0..=(385. / 25.) as usize {
                p.fill(rect(sx + 15., 160. + row as f32 * 25., sw - 30., 1.), 0., fg.alpha(0.05));
            }
        }
        p.fill(rect(sx + 12., 84., sw - 24., 74.), 17., rgb(0x161516).alpha(0.85));
        let tx = sx + 18.;
        // The pointer — the only real tool — stays selected in its coral outline;
        // it picks the card itself. The rest of the row inserts layers.
        let a = rect(tx, 90., 30., 30.);
        p.fill(a, 10., u.accent.alpha(0.16));
        p.stroke(a, 10., 1.3, u.accent);
        p.text("↖", rect(a.x, a.y + 4., 30., 24.), TextStyle { size: 15., weight: 620, align: Align::Center, color: u.accent, wrap: false });
        u.hits.push((a, Action::Art(Panel(true))));
        chip(u, Select(Menu::Insert, 0), Mark::Glyph('\u{E8D2}'), "Текст", rect(tx + 36., 90., 70., 30.));
        chip(u, Select(Menu::Insert, 8), Mark::Circle, "Фигура", rect(tx + 110., 90., 78., 30.));
        chip(u, Select(Menu::Insert, 12), Mark::Glyph('\u{E8B9}'), duo("Изображение", "Image"), rect(tx + 192., 90., 136., 30.));
        chip(u, Add, Mark::Stack, duo("Данные", "Data"), rect(tx + 332., 90., 96., 30.));
        btn(u, Undo, "↶", tx + 432., 90., 34., 30., false);
        btn(u, Redo, "↷", tx + 470., 90., 34., 30., false);
        for (i, n) in ["Стекло", "Светлый", "Тёмный", "Фото…"].iter().enumerate() {
            btn(u, if i == 3 { Wallpaper } else { Scene(i) }, n, sx + 18. + 118. * i as f32, 125., 112., 28., i == self.scene)
        }
        let scale = (self.zoom as u32 * widget_art::fit_permille(d, area(wide)) as u32 / 1000) as u16;
        widget_art::draw_scaled(p, d, area(wide), &e.live, self.image.as_deref(), &self.shots, scale);
        let (r, s) = widget_art::frame_scaled(d, area(wide), scale);
        for (i, l) in d.layers.iter().enumerate() {
            if !l.visible {
                continue;
            }
            let b = widget_art::bounds(l, r, s);
            u.hits.push((b, Action::Art(if l.lock { Layer(i) } else { Drag(i) })));
            if i == self.sel && !self.object {
                p.stroke(b, 4., 1.3, u.accent);
                if l.lock {
                    p.icon('\u{E72E}', rect(b.right() - 17., b.y + 3., 14., 14.), 11., u.accent);
                } else {
                    for (x, y) in [(b.x, b.y), (b.right(), b.y), (b.x, b.bottom()), (b.right(), b.bottom())] {
                        p.circle(x, y, 3., u.accent)
                    }
                }
            }
        }
        if let Some(l) = d.layers.get(self.sel).filter(|l| !self.object && l.visible && !l.lock) {
            let b = widget_art::bounds(l, r, s);
            p.circle(b.right(), b.bottom(), 5.5, u.accent);
            u.hits.push((rect(b.right() - 10., b.bottom() - 10., 20., 20.), Action::Art(Resize(self.sel))));
        }
        btn(u, Show, "Предпросмотр", sx + 21., 551., 108., 32., false);
        u.text(&format!("{} × {}", d.width, d.height), rect(sx + 133., 551., 96., 32.), 13., fg, true);
        btn(u, Zoom(-1), "−", sx + 237., 551., 30., 32., false);
        u.text(&format!("{} %", self.zoom / 10), rect(sx + 271., 551., 64., 32.), 13., fg, true);
        btn(u, Zoom(1), "＋", sx + 339., 551., 30., 32., false);
        btn(u, Snap, "Прилипание", sx + 377., 551., 120., 32., self.snap);
    }
    fn props(&self, u: &mut Canvas, wide: f32) {
        use Tool::*;
        let p = u.p;
        let d = &self.d;
        let (_, _, _, rx) = layout(wide);
        let px = rx + 15.;
        let iw = wide - rx - 30.;
        let half = iw / 2. - 4.;
        let g2 = px + iw / 2. + 4.;
        u.box_at(rect(rx, 78., wide - rx, 522.), 19.);
        u.text(if self.object { "Свойства карточки" } else { "Свойства слоя" }, rect(px, 88., iw - 100., 30.), 14., rgb(TXT), true);
        btn(u, Panel(self.object), if self.object { "К слою" } else { "К карточке" }, wide - 100., 86., 85., 30., false);
        if self.object {
            for (i, (n, val, by)) in [("Ширина", d.width, 16), ("Высота", d.height, 12), ("Радиус", d.radius as i16, 4), ("Плотность", d.opacity as i16, 5)].into_iter().enumerate() {
                let y = 130. + i as f32 * 38.;
                side(u, n, px, y, 64., 32.);
                stepper(u, i + 6, val, px + 66., y, iw - 66., by);
            }
            for (i, color) in FILLS.iter().enumerate() {
                let x = px + 17. + i as f32 * 37.8;
                p.circle(x, 288., 13., rgb(*color));
                p.stroke(rect(x - 14.5, 273.5, 29., 29.), 14.5, 1.6, if *color == d.fill { u.accent } else { rgb(TXT).alpha(0.28) });
                u.hits.push((rect(x - 15., 273., 30., 30.), Action::Art(Fill(i))))
            }
            btn(u, Backdrop, "Обложка из файла", px, 324., iw - 48., 34., d.cover.is_some());
            btn(u, Clear, "×", wide - 44., 324., 30., 34., false);
            btn(u, Animate, "Подъём при наведении", px, 366., iw, 34., d.animate);
            side(u, "При нажатии", px, 408., iw, 20.);
            let a = rect(px, 430., iw, 36.);
            p.fill(a, 10., rgb(TXT).alpha(0.05));
            p.stroke(a, 10., 1., rgb(TXT).alpha(0.15));
            let name = match d.tap {
                Tap::None => "Без действия",
                Tap::Quick => "Быстрые настройки",
                Tap::Timer => "Таймер",
                Tap::Media => "Музыка · пуск / пауза",
            };
            p.text(name, rect(a.x + 12., a.y + 7., a.w - 34., 22.), TextStyle { size: 12.5, weight: 620, align: Align::Left, color: rgb(TXT), wrap: false });
            p.text("›", rect(a.right() - 24., a.y + 4., 20., 26.), TextStyle { size: 14., weight: 600, align: Align::Center, color: rgb(TXT).alpha(0.55), wrap: false });
            u.hits.push((a, Action::Art(Click)));
            u.text("Только встроенные действия", rect(px + 2., 476., iw, 20.), 12., rgb(MUTED), false);
        } else if let Some(l) = d.layers.get(self.sel) {
            editable(u, Name, &layer_name(l), rect(px, 124., iw, 32.), false);
            if l.source == Source::Text {
                editable(u, Text, &short(&l.text, 20), rect(px, 168., iw, 30.), false);
            }
            side(u, "X", px, 212., 12., 32.);
            stepper(u, 0, l.x, px + 14., 212., half - 14., 2);
            side(u, "Y", g2, 212., 12., 32.);
            stepper(u, 1, l.y, g2 + 14., 212., half - 14., 2);
            side(u, "Ширина", px, 252., 48., 32.);
            stepper(u, 2, l.w, px + 50., 252., half - 50., 8);
            side(u, "Высота", g2, 252., 44., 32.);
            stepper(u, 3, l.h, g2 + 46., 252., half - 46., 4);
            if l.source == Source::Image {
                let file = l.file.as_deref().map_or_else(|| "Выбрать файл…".to_owned(), |f| f.rsplit(['\\', '/']).next().unwrap_or(f).to_owned());
                editable(u, File, &short(&file, 16), rect(px, 296., iw, 32.), l.file.is_some());
            } else if !matches!(l.source, Source::Shape | Source::Dial | Source::Graph | Source::RamGraph | Source::GpuGraph) {
                let a = rect(px, 296., half, 32.);
                p.fill(a, 8., rgb(TXT).alpha(0.05));
                p.stroke(a, 8., 1., rgb(TXT).alpha(0.15));
                p.text(FONTS[l.font as usize], rect(a.x + 11., a.y + 6., a.w - 30., 20.), TextStyle { size: 12.5, weight: 620, align: Align::Left, color: rgb(TXT), wrap: false });
                p.text("›", rect(a.right() - 22., a.y + 4., 18., 24.), TextStyle { size: 14., weight: 600, align: Align::Center, color: rgb(TXT).alpha(0.55), wrap: false });
                u.hits.push((a, Action::Art(Font)));
                stepper(u, 4, l.size as i16, g2, 296., half, 2);
            }
            side(u, duo("Выравнивание", "Alignment"), px, 342., 96., 30.);
            segment(u, px + 100., 342., iw - 100., 30., &["←", "↔", "→"], &[AlignLayer(6), AlignLayer(7), AlignLayer(8)], Some(l.align as usize));
            side(u, "К краям", px, 380., 48., 30.);
            segment(u, px + 50., 380., iw - 50., 30., &EDGES, &[AlignLayer(0), AlignLayer(1), AlignLayer(2), AlignLayer(3), AlignLayer(4), AlignLayer(5)], None);
            side(u, "Цвет", px, 424., 40., 32.);
            let a = rect(px + 44., 424., iw - 44., 32.);
            p.fill(a, 8., rgb(TXT).alpha(0.05));
            p.stroke(a, 8., 1., rgb(TXT).alpha(0.15));
            let swatch = rect(a.x + 8., a.y + 7., 18., 18.);
            p.fill(swatch, 5., rgb(l.ink));
            p.stroke(swatch, 5., 1., rgb(TXT).alpha(0.22));
            p.text(&format!("#{:06x}", l.ink), rect(a.x + 34., a.y + 6., a.w - 60., 20.), TextStyle { size: 12.5, weight: 620, align: Align::Left, color: rgb(TXT), wrap: false });
            p.text("›", rect(a.right() - 22., a.y + 4., 18., 24.), TextStyle { size: 14., weight: 600, align: Align::Center, color: rgb(TXT).alpha(0.55), wrap: false });
            u.hits.push((rect(a.x, a.y, a.w - 22., a.h), Action::Art(Hex)));
            u.hits.push((rect(a.right() - 22., a.y, 22., a.h), Action::Art(Swatches)));
            side(u, "Прозрачность", px, 470., 76., 30.);
            let track = rect(px + 80., 483., iw - 80. - 46., 5.);
            p.fill(track, 2.5, rgb(TXT).alpha(0.14));
            p.fill(rect(track.x, track.y, track.w * l.opacity as f32 / 100., 5.), 2.5, u.accent);
            p.circle(track.x + track.w * l.opacity as f32 / 100., track.y + 2.5, 7., u.accent);
            self.slider.set((track.x, track.w));
            u.hits.push((rect(track.x - 6., 468., track.w + 12., 30.), Action::Art(Slide)));
            let badge = rect(px + iw - 42., 474., 42., 22.);
            p.fill(badge, 7., u.accent.alpha(0.16));
            p.text(&format!("{} %", l.opacity), rect(badge.x, badge.y + 2., 42., 18.), TextStyle { size: 11., weight: 640, align: Align::Center, color: u.accent, wrap: false });
            let a = rect(px, 510., iw, 36.);
            p.fill(a, 10., rgb(TXT).alpha(0.05));
            p.stroke(a, 10., 1., rgb(TXT).alpha(0.15));
            p.text("Привязка", rect(a.x + 12., a.y + 8., 66., 20.), TextStyle { size: 11.5, weight: 450, align: Align::Left, color: rgb(TXT).alpha(0.6), wrap: false });
            p.text(NAMES[source(l.source)], rect(a.x + 82., a.y + 7., a.w - 110., 22.), TextStyle { size: 12.5, weight: 620, align: Align::Left, color: rgb(TXT), wrap: false });
            p.text("›", rect(a.right() - 24., a.y + 4., 20., 26.), TextStyle { size: 14., weight: 600, align: Align::Center, color: rgb(TXT).alpha(0.55), wrap: false });
            u.hits.push((a, Action::Art(Bind)));
        } else {
            btn(u, Add, "＋    Добавить слой", px, 163., iw, 40., true)
        }
    }
    /// The overlay of the colour field: the preset inks as swatch circles, dropped
    /// right under the field. The hex itself stays editable in the field.
    fn ink_menu(&self, u: &mut Canvas, wide: f32) {
        let (_, _, _, rx) = layout(wide);
        let (px, iw) = (rx + 15., wide - rx - 30.);
        let body = rect(px, 462., iw, 112.);
        u.p.fill(body, 14., rgb(0x242225));
        u.box_at(body, 14.);
        u.text("Цвет", rect(px + 16., body.y + 9., iw - 60., 22.), 13., rgb(TXT), true);
        if let Some(l) = self.d.layers.get(self.sel) {
            for (i, color) in INKS.iter().enumerate() {
                let (x, y) = (px + 26. + (i % 4) as f32 * 57., body.y + 38. + (i / 4) as f32 * 42.);
                u.p.circle(x, y, 12., rgb(*color));
                u.p.stroke(rect(x - 15., y - 15., 30., 30.), 15., 1.6, if *color == l.ink { u.accent } else { rgb(TXT).alpha(0.26) });
                u.hits.push((rect(x - 15., y - 15., 30., 30.), Action::Art(Tool::Color(i))));
            }
        }
    }
    fn bottom(&self, e: &Editor, u: &mut Canvas, wide: f32) {
        use Tool::*;
        u.text(&e.message, rect(24., 617., 350., 48.), 13., rgb(MUTED), false);
        btn(u, Close, "Отмена", wide - 660., 621., 106., 43., false);
        u.primary(Action::Art(Keep), if self.overwrite { "Заменить шаблон?" } else { "Сохранить шаблон" }, rect(wide - 546., 621., 196., 43.));
        btn(
            u,
            Apply,
            if self.group.is_some() {
                "Применить к карточке"
            } else if !e.modules.0[2] {
                "Добавить и включить виджеты"
            } else {
                "Добавить на рабочий стол"
            },
            wide - 342.,
            621.,
            326.,
            43.,
            true,
        );
    }
}
impl Editor {
    pub(super) fn art(&mut self, tool: Tool) {
        use Tool::*;
        if tool != Keep {
            if let Some(b) = &mut self.board {
                b.overwrite = false;
            }
        }
        match tool {
            Start(k) => self.board = Some(Board::new(Design::preset(k), None)),
            Edit => {
                if let Some(k) = self.group {
                    let g = &self.mode().groups[k];
                    let mut d = g.active_design().cloned().unwrap_or_else(|| {
                        Design::preset(match g.card {
                            9 => 3,
                            10 => 4,
                            _ => 1,
                        })
                    });
                    d.title = g.title.clone();
                    self.board = Some(Board::new(d, Some(k)))
                }
            }
            Preview => {
                if let Some(d) = self.sample.as_ref().and_then(|(_, g)| g.design.as_ref()).filter(|d| d.valid()) {
                    self.board = Some(Board::new(d.clone(), None))
                }
            }
            Library(personal) => {
                self.personal = personal;
                self.group = None;
                self.tpage = 0
            }
            Prev(n) => self.tpage = self.tpage.saturating_add_signed(n as isize).min(self.d.templates.len().saturating_sub(1) / 6),
            Close => {
                self.board = None;
                self.message = "Изменения мастерской отменены".into()
            }
            Keep | Apply => {
                let Some(b) = self.board.as_ref() else { return };
                if !b.d.valid() || b.d.layers.is_empty() {
                    self.message = "Добавьте хотя бы один слой".into();
                    return;
                }
                let (d, index) = (b.d.clone(), b.group);
                if tool == Keep && self.d.templates.iter().any(|t| t.title == d.title && t != &d) && !b.overwrite {
                    self.board.as_mut().unwrap().overwrite = true;
                    self.message = "Имя занято. Повторите сохранение для замены".into();
                    return;
                }
                self.board.as_mut().unwrap().overwrite = false;
                self.remember();
                if tool == Keep {
                    self.sample = None;
                    if let Some(t) = self.d.templates.iter_mut().find(|v| v.title == d.title) {
                        *t = d
                    } else {
                        self.d.templates.push(d)
                    }
                    self.message = "Шаблон в черновике · сохраните Studio для записи".into();
                } else {
                    if index.is_none() {
                        self.enable_widget_layer();
                    }
                    let k = index.unwrap_or_else(|| {
                        let g = smooth_core::desktop::Group::new(self.screen.clone(), 8, 82, &d.title);
                        self.d.current().groups.push(g);
                        self.mode().groups.len() - 1
                    });
                    let g = &mut self.d.current().groups[k];
                    g.card = 11;
                    g.keep = true;
                    g.title = d.title.clone();
                    g.design = Some(d);
                    self.group = Some(k);
                    self.right = self.groups().iter().position(|i| *i == k).unwrap_or(0);
                    self.board = None;
                    self.message = "Карточка в пространстве · нажмите «Сохранить»".into()
                }
            }
            other => {
                let Some(b) = self.board.as_mut() else { return };
                match other {
                    Dismiss => {
                        b.menu = None;
                        return;
                    }
                    Add | Bind | Font | Click | Swatches => {
                        b.menu = Some(match other {
                            Add => Menu::Insert,
                            Bind => Menu::Source,
                            Font => Menu::Font,
                            Swatches => Menu::Ink,
                            _ => Menu::Click,
                        });
                        return;
                    }
                    Wallpaper => {
                        if let Some(path) = picker(self.h, false, true) {
                            if let Some(px) = smooth_platform::image::local_preview(&path.to_string_lossy()) {
                                b.wallpaper = Some(Bitmap::new(px.w, px.h, px.bgra));
                                b.scene = 3;
                                self.message = "Фото только для просмотра. Обои Windows сохранены".into();
                            } else {
                                self.message = "Выберите локальное изображение до 32 МБ".into()
                            }
                        }
                        return;
                    }
                    Undo => {
                        if let Some(v) = b.history.pop() {
                            b.redo.push(std::mem::replace(&mut b.d, v));
                            b.sync()
                        }
                        return;
                    }
                    Redo => {
                        if let Some(v) = b.redo.pop() {
                            b.history.push(std::mem::replace(&mut b.d, v));
                            b.sync()
                        }
                        return;
                    }
                    Reset => {
                        b.record();
                        b.d = b.original.clone();
                        b.sync();
                        return;
                    }
                    Show => {
                        b.preview = !b.preview;
                        return;
                    }
                    Snap => {
                        b.snap = !b.snap;
                        return;
                    }
                    Zoom(n) => {
                        b.zoom = (b.zoom as i32 + n * 250).clamp(500, 1000) as u16;
                        return;
                    }
                    Slide => {
                        b.sliding = false;
                        return;
                    }
                    Panel(v) => {
                        b.object = v;
                        return;
                    }
                    Scene(i) => {
                        b.scene = i;
                        return;
                    }
                    Layer(i) | Drag(i) => {
                        b.sel = i;
                        b.object = false;
                        return;
                    }
                    Title => {
                        self.buffer = b.d.title.clone();
                        self.field = Some(Field::BoardTitle);
                        return;
                    }
                    Name => {
                        if let Some(l) = b.d.layers.get(b.sel) {
                            self.buffer = l.name.clone().filter(|v| !v.trim().is_empty()).unwrap_or_else(|| default_name(l));
                            self.field = Some(Field::LayerName);
                        }
                        return;
                    }
                    Hex => {
                        if let Some(l) = b.d.layers.get(b.sel) {
                            self.buffer = format!("{:06x}", l.ink);
                            self.field = Some(Field::LayerInk);
                        }
                        return;
                    }
                    Text => {
                        if let Some(l) = b.d.layers.get(b.sel) {
                            self.buffer = l.text.clone();
                            self.field = Some(Field::LayerText)
                        }
                        return;
                    }
                    File => {
                        if b.d.layers.get(b.sel).is_some_and(|l| l.source == Source::Image) {
                            if let Some(path) = picker(self.h, false, true) {
                                let name = path.to_string_lossy().into_owned();
                                if widget_art::import_shot(&mut b.shots, &name) {
                                    b.record();
                                    if let Some(l) = b.d.layers.get_mut(b.sel) {
                                        l.file = Some(name);
                                    }
                                } else {
                                    self.message = "Нужно локальное изображение до 32 МБ".into();
                                }
                            }
                        }
                        return;
                    }
                    Select(Menu::Insert, 12) if b.d.layers.len() < 12 => {
                        // The picture is chosen before any history change: a cancel or a
                        // refused file leaves the design and the menu untouched.
                        if let Some(path) = picker(self.h, false, true) {
                            let name = path.to_string_lossy().into_owned();
                            if widget_art::import_shot(&mut b.shots, &name) {
                                b.menu = None;
                                b.record();
                                let mut l = Part::new(Source::Image, 12, 12, 128, 96, 18, 0xffffff);
                                if let Some(last) = b.d.layers.last() {
                                    l.y = last.y + last.h + 6;
                                    if l.y + l.h > b.d.height {
                                        l.y = 12;
                                        l.x = b.d.width - l.w - 12
                                    }
                                }
                                l.file = Some(name);
                                l.fit(b.d.width, b.d.height);
                                b.d.layers.push(l);
                                b.sel = b.d.layers.len() - 1;
                                b.object = false;
                            } else {
                                self.message = "Нужно локальное изображение до 32 МБ".into();
                            }
                        }
                        return;
                    }
                    _ => {}
                }
                b.menu = None;
                b.record();
                let d = &mut b.d;
                match other {
                    Select(Menu::Insert, _) | Clone if d.layers.len() < 12 => {
                        let mut l = if other == Clone && !d.layers.is_empty() { d.layers[b.sel].clone() } else { Part::new(Source::Text, 12, 12, 180, 40, 20, 0xfffaf6) };
                        if let Select(Menu::Insert, k) = other {
                            l.source = SOURCES[k];
                            let (w, h, size) = match l.source {
                                Source::Clock => (180, 64, 45),
                                Source::Dial => (112, 112, 18),
                                Source::Graph | Source::GpuGraph | Source::RamGraph => (140, 48, 18),
                                Source::Shape => (100, 54, 18),
                                _ => (170, 36, 19),
                            };
                            l.w = w;
                            l.h = h;
                            l.size = size;
                            if matches!(l.source, Source::Shape | Source::Graph | Source::RamGraph | Source::GpuGraph | Source::Date) {
                                l.ink = 0xffac8c
                            }
                            if let Some(last) = d.layers.last() {
                                l.y = last.y + last.h + 6;
                                if l.y + l.h > d.height {
                                    l.y = 12;
                                    l.x = d.width - l.w - 12
                                }
                            }
                        } else {
                            l.y += 10;
                            l.x += 10;
                        }
                        l.fit(d.width, d.height);
                        d.layers.push(l);
                        b.sel = d.layers.len() - 1;
                        b.object = false
                    }
                    Remove => {
                        if !d.layers.is_empty() {
                            d.layers.remove(b.sel);
                            b.sel = b.sel.saturating_sub(1)
                        }
                    }
                    Shift(n) => {
                        let i = b.sel.saturating_add_signed(n as isize);
                        if i < d.layers.len() {
                            d.layers.swap(i, b.sel);
                            b.sel = i
                        }
                    }
                    Animate => d.animate = !d.animate,
                    Select(Menu::Click, i) => d.tap = TAPS[i],
                    Backdrop => {
                        if let Some(path) = picker(self.h, false, true) {
                            let name = path.to_string_lossy().into_owned();
                            if let Some(px) = smooth_platform::image::local_preview(&name) {
                                b.image = Some(Bitmap::new(px.w, px.h, px.bgra));
                                d.cover = Some(name);
                                d.opacity = 35
                            } else {
                                self.message = "Нужно локальное изображение до 32 МБ".into()
                            }
                        }
                    }
                    Clear => {
                        d.cover = None;
                        b.image = None
                    }
                    Fill(i) => d.fill = FILLS[i],
                    Step(6, n) => d.resize(d.width + n, d.height),
                    Step(7, n) => d.resize(d.width, d.height + n),
                    Step(8, n) => d.radius = (d.radius as i16 + n).clamp(0, 40) as u8,
                    Step(9, n) => d.opacity = (d.opacity as i16 + n).clamp(0, 100) as u8,
                    AlignLayer(k) => {
                        if let Some(l) = d.layers.get_mut(b.sel) {
                            match k {
                                0 => l.x = 0,
                                1 => l.x = (d.width - l.w) / 2,
                                2 => l.x = d.width - l.w,
                                3 => l.y = 0,
                                4 => l.y = (d.height - l.h) / 2,
                                5 => l.y = d.height - l.h,
                                _ => l.align = (k - 6) as u8,
                            }
                            l.fit(d.width, d.height);
                        }
                    }
                    Visible(i) => {
                        if let Some(l) = d.layers.get_mut(i) {
                            l.visible = !l.visible
                        }
                    }
                    Lock(i) => {
                        if let Some(l) = d.layers.get_mut(i) {
                            l.lock = !l.lock
                        }
                    }
                    t => {
                        if let Some(l) = d.layers.get_mut(b.sel) {
                            match t {
                                Select(Menu::Source, i) => l.source = SOURCES[i],
                                Color(i) => l.ink = INKS[i],
                                Select(Menu::Font, i) => l.font = i as u8,
                                Step(i, n) => {
                                    if !(l.lock && i < 4) {
                                        match i {
                                            0 => l.x += n,
                                            1 => l.y += n,
                                            2 => l.w += n,
                                            3 => l.h += n,
                                            4 => l.size = (l.size as i16 + n).clamp(10, 96) as u8,
                                            _ => l.opacity = (l.opacity as i16 + n).clamp(0, 100) as u8,
                                        }
                                        l.fit(d.width, d.height)
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
        }
    }
}
