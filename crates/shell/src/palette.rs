//! Native, inline theme editor. Pointer motion edits a transient colour only.
//! One release creates one undo step. Escape and lost capture discard the gesture.
use super::*;
use smooth_core::studio::{set_component, Spectrum};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Choice {
    Target(usize),
    Swatch(usize),
    Input(usize),
    Plane,
    Hue,
    Density,
    Radius,
}
use Choice::*;

struct Entry {
    index: usize,
    value: String,
    selected: bool,
}
#[derive(Default)]
pub(super) struct Picker {
    pub expanded: bool,
    pub offset: usize,
    target: usize,
    hsv: Option<Spectrum>,
    temp: Option<Theme>,
    drag: Option<Choice>,
    input: Option<Entry>,
}

const INKS: [u32; 6] = [0xffffff, 0xffe9db, 0xffecaf, 0xc3eddf, 0xdcd1ff, 0xf8d0e2];
const X: f32 = 638.;
const WIDTH: f32 = 376.;
const Y: f32 = 216.;
const HEIGHT: f32 = 142.;
const HUE: f32 = 384.;
const DENSITY: f32 = 552.;
// Match Theme::valid so releasing at either end commits a valid draft.
const RADIUS_MIN: f32 = 4.;
const RADIUS_MAX: f32 = 26.;
fn radius_at(ratio: f32) -> u8 {
    (RADIUS_MIN + ratio.clamp(0., 1.) * (RADIUS_MAX - RADIUS_MIN)).round() as u8
}
#[test]
fn theme_radius_slider_round_trips_valid_values() {
    for radius in 4..=26 {
        assert_eq!(radius_at((radius as f32 - RADIUS_MIN) / (RADIUS_MAX - RADIUS_MIN)), radius);
    }
    assert_eq!((radius_at(-0.1), radius_at(1.1)), (4, 26));
}
const fn action(c: Choice) -> Action {
    Action::Colour(c)
}
fn swatches(i: usize) -> &'static [u32] {
    match i {
        0 => &ACCENTS,
        1 | 3 => &GLASS,
        _ => &INKS,
    }
}
fn number(c: u32, i: usize) -> String {
    if i == 0 {
        format!("#{c:06X}")
    } else {
        ((c >> (8 * (3 - i))) & 255).to_string()
    }
}
fn swatch(t: &Theme, i: usize) -> u32 {
    match i {
        0 => t.studio_accent(),
        1 => t.glass_rgb(),
        3 => t.group_rgb(),
        _ => t.caption_rgb(),
    }
}
fn apply(t: &mut Theme, i: usize, rgb: u32) {
    match i {
        0 => {
            t.accent = rgb;
            t.studio_rgb = Some(rgb);
        }
        1 => t.surface = Some(rgb),
        3 => t.backing = Some(rgb),
        _ => t.ink = Some(rgb),
    }
}

impl Picker {
    pub(super) fn preview(&self, t: Theme) -> Theme {
        self.temp.unwrap_or(t)
    }
    fn spectrum(&self, c: u32) -> Spectrum {
        self.hsv.filter(|v| v.rgb() == c).unwrap_or_else(|| Spectrum::from_rgb(c))
    }
    fn update_pointer(&mut self, mut t: Theme, which: Choice, x: f32, y: f32) {
        let ratio = ((x - X) / WIDTH).clamp(0., 1.);
        if which == Density {
            t.opacity = 25 + (ratio * 70.).round() as u8;
        } else if which == Radius {
            t.radius = radius_at(ratio);
        } else {
            let mut s = self.spectrum(swatch(&t, self.target));
            if which == Hue {
                s.h = ratio;
            } else {
                s.s = ratio;
                s.v = (1. - (y - Y) / HEIGHT).clamp(0., 1.);
            }
            apply(&mut t, self.target, s.rgb());
            self.hsv = Some(s);
        }
        self.temp = Some(t)
    }
    fn input_changed(&mut self, mut t: Theme) {
        let Some(e) = &self.input else { return };
        self.temp = set_component(swatch(&t, self.target), e.index, &e.value).map(|c| {
            apply(&mut t, self.target, c);
            t
        });
    }
    fn edit(&mut self, t: Theme, i: usize) {
        self.input = Some(Entry { index: i, value: number(swatch(&t, self.target), i), selected: true });
        self.temp = Some(t);
    }
}
const WIDGET_SWATCHES: [u32; 8] = [0x28262a, 0x1d3936, 0x302e44, 0x4e3230, 0xffe9db, 0xffecaf, 0xc3eddf, 0xdcd1ff];
fn parse_widget_hex(text: &str) -> Option<u32> {
    let hex = text.trim().strip_prefix('#').unwrap_or(text.trim());
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(hex, 16).ok()
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum WidgetDrag {
    Plane,
    Hue,
    Opacity,
}
#[derive(Clone)]
pub(crate) struct WidgetPicker {
    pub color: u32,
    pub opacity: u8,
    hsv: Option<Spectrum>,
    pub drag: Option<WidgetDrag>,
    hex: Option<String>,
    hex_fresh: bool,
}
impl WidgetPicker {
    pub fn new(color: u32, opacity: u8) -> Self {
        let color = color & 0xffffff;
        Self { color, opacity: opacity.clamp(10, 100), hsv: Some(Spectrum::from_rgb(color)), drag: None, hex: None, hex_fresh: false }
    }
    pub fn swatches() -> &'static [u32] {
        &WIDGET_SWATCHES
    }
    pub fn spectrum(&self) -> Spectrum {
        self.hsv.filter(|v| v.rgb() == self.color).unwrap_or_else(|| Spectrum::from_rgb(self.color))
    }
    pub fn set_color(&mut self, color: u32) {
        self.color = color & 0xffffff;
        self.hsv = None;
        self.hex = None;
        self.hex_fresh = false;
    }
    pub fn set_sv(&mut self, s: f32, v: f32) {
        let mut sp = self.spectrum();
        sp.s = s.clamp(0., 1.);
        sp.v = v.clamp(0., 1.);
        self.hsv = Some(sp);
        self.color = sp.rgb();
        self.hex = None;
        self.hex_fresh = false;
    }
    pub fn set_hue(&mut self, h: f32) {
        let mut sp = self.spectrum();
        sp.h = h.clamp(0., 1.);
        self.hsv = Some(sp);
        self.color = sp.rgb();
        self.hex = None;
        self.hex_fresh = false;
    }
    pub fn set_opacity(&mut self, opacity: u8) {
        self.opacity = opacity.clamp(10, 100);
    }
    pub fn hex_active(&self) -> bool {
        self.hex.is_some()
    }
    pub fn begin_hex(&mut self) {
        self.hex = Some(format!("#{:06X}", self.color));
        self.hex_fresh = true;
        self.drag = None;
    }
    pub fn hex_display(&self) -> String {
        self.hex.as_ref().map_or_else(|| format!("#{:06X}", self.color), |v| format!("{v}│"))
    }
    pub fn hex_char(&mut self, ch: char) {
        if !(ch == '#' || ch.is_ascii_hexdigit()) {
            return;
        }
        let parsed = {
            let Some(buf) = self.hex.as_mut() else { return };
            if self.hex_fresh {
                buf.clear();
                self.hex_fresh = false;
            }
            if ch == '#' {
                if buf.is_empty() {
                    buf.push('#');
                }
            } else if buf.len() < 7 {
                buf.push(ch);
            }
            parse_widget_hex(buf)
        };
        if let Some(color) = parsed {
            self.color = color;
            self.hsv = None;
        }
    }
    pub fn hex_backspace(&mut self) {
        let parsed = {
            let Some(buf) = self.hex.as_mut() else { return };
            if self.hex_fresh {
                buf.clear();
                self.hex_fresh = false;
            } else if !(buf.len() == 1 && buf.starts_with('#')) {
                buf.pop();
            }
            parse_widget_hex(buf)
        };
        if let Some(color) = parsed {
            self.color = color;
            self.hsv = None;
        }
    }
    pub fn finish_hex(&mut self) -> bool {
        let Some(buf) = self.hex.as_ref() else { return true };
        let Some(color) = parse_widget_hex(buf) else { return false };
        self.color = color;
        self.hsv = None;
        self.hex = None;
        self.hex_fresh = false;
        true
    }
}

impl Editor {
    fn accept_color(&mut self, submit: bool) {
        let candidate = self.palette.temp.take();
        self.palette.input = None;
        self.palette.drag = None;
        self.focused = None;
        self.down = None;
        if submit {
            if let Some(t) = candidate.filter(|t| t != &self.theme()) {
                self.set_theme(t);
                self.message.clear()
            }
        } else {
            self.palette.hsv = None
        }
    }
    pub(super) fn choose_color(&mut self, c: Choice) {
        let mut t = self.theme();
        match c {
            Target(i) => {
                self.palette.expanded = true;
                self.palette.target = i;
                self.palette.hsv = None;
            }
            Swatch(i) => {
                let target = self.palette.target;
                apply(&mut t, target, swatches(target)[i]);
                self.palette.hsv = None;
                self.set_theme(t);
            }
            Input(i) => self.palette.edit(t, i),
            _ => {}
        }
    }

    /// Keep typed HEX and RGB local until the user confirms or leaves a field.
    pub(super) fn palette_event(&mut self, m: u32, w: WPARAM, hit: Option<Action>, x: f32, y: f32) -> bool {
        use windows::Win32::UI::Input::KeyboardAndMouse::*;
        let t = self.theme();
        let x = x - SIDE;
        if let Some(which) = self.palette.drag {
            match m {
                WM_MOUSEMOVE | WM_LBUTTONUP => {
                    self.palette.update_pointer(t, which, x, y);
                    if m == WM_LBUTTONUP {
                        self.accept_color(true);
                        unsafe {
                            let _ = ReleaseCapture();
                        }
                    }
                }
                WM_CAPTURECHANGED | WM_CANCELMODE => self.accept_color(false),
                WM_KEYDOWN if w.0 == 27 => {
                    self.accept_color(false);
                    unsafe {
                        let _ = ReleaseCapture();
                    }
                }
                WM_KEYDOWN | WM_MOUSEWHEEL => return true,
                _ => return false,
            }
            let _ = self.paint();
            return true;
        }
        if m == WM_LBUTTONDOWN {
            if self.palette.input.is_some() {
                if self.palette.temp.is_none() && matches!(hit, Some(Action::Save | Action::Export | Action::StyleName)) {
                    self.message = duo("Укажите HEX из 6 знаков или RGB от 0 до 255", "Enter six HEX digits or RGB from 0 to 255").into();
                    let _ = self.paint();
                    return true;
                }
                self.accept_color(true);
            }
            if let Some(Action::Colour(c @ (Plane | Hue | Density | Radius))) = hit {
                self.focused = None;
                self.palette.drag = Some(c);
                self.palette.update_pointer(self.theme(), c, x, y);
                unsafe {
                    SetCapture(self.h);
                }
                let _ = self.paint();
                return true;
            }
            return false;
        }
        if m == WM_KEYDOWN && self.palette.input.is_none() && matches!(w.0, 37..=40) {
            if let Some(Action::Colour(c @ (Plane | Hue | Density | Radius))) = self.focused {
                let a = if w.0 == 37 || w.0 == 40 { -1. } else { 1. };
                let mut next = t;
                if c == Density {
                    next.opacity = (next.opacity as f32 + a).clamp(25., 95.) as u8
                } else if c == Radius {
                    next.radius = (next.radius as f32 + a).clamp(RADIUS_MIN, RADIUS_MAX) as u8
                } else {
                    let mut s = self.palette.spectrum(swatch(&t, self.palette.target));
                    if c == Hue {
                        s.h = (s.h + a / 360.).clamp(0., 1.)
                    } else if w.0 == 37 || w.0 == 39 {
                        s.s = (s.s + a / 100.).clamp(0., 1.)
                    } else {
                        s.v = (s.v + a / 100.).clamp(0., 1.)
                    }
                    self.palette.hsv = Some(s);
                    apply(&mut next, self.palette.target, s.rgb());
                }
                if next != t {
                    self.set_theme(next)
                }
                let _ = self.paint();
                return true;
            }
        }
        let Some(e) = &mut self.palette.input else { return false };
        match m {
            WM_CHAR => {
                if w.0 == 8 {
                    if e.selected {
                        e.value.clear();
                    } else {
                        e.value.pop();
                    }
                } else if let Some(c) = char::from_u32(w.0 as u32).filter(|c| if e.index == 0 { c.is_ascii_hexdigit() || *c == '#' } else { c.is_ascii_digit() }) {
                    if e.selected {
                        e.value.clear();
                    }
                    if e.value.len() < if e.index == 0 { 7 } else { 3 } {
                        e.value.push(c);
                    }
                } else {
                    return true;
                }
                e.selected = false;
                self.palette.input_changed(t)
            }
            WM_KEYDOWN => match w.0 {
                27 => {
                    self.accept_color(false);
                    self.message.clear()
                }
                9 | 13 => {
                    if self.palette.temp.is_some() {
                        let i = e.index;
                        self.accept_color(true);
                        if w.0 == 9 {
                            let j = if unsafe { GetKeyState(16) } < 0 { i.wrapping_sub(1) } else { i + 1 };
                            if j < 4 {
                                self.palette.edit(self.theme(), j)
                            } else {
                                self.focused = Some(action(Density))
                            }
                        }
                    }
                }
                65 if unsafe { GetKeyState(17) } < 0 => e.selected = true,
                86 if unsafe { GetKeyState(17) } < 0 => {
                    use smooth_platform::clipboard::{read, Clip};
                    if let Some(Clip::Text(data)) = read(self.h.0 as isize) {
                        let v = data.trim();
                        if set_component(0, e.index, v).is_some() {
                            e.value = v.into();
                            e.selected = false;
                            self.palette.input_changed(t);
                        }
                    }
                }
                46 => {
                    e.value.clear();
                    e.selected = false;
                    self.palette.input_changed(t)
                }
                _ => return true,
            },
            WM_MOUSEWHEEL => return true,
            _ => return false,
        }
        let _ = self.paint();
        true
    }

    pub(super) fn appearance(&self, u: &mut Canvas) {
        let t = self.palette.preview(self.theme());
        let p = u.p;
        let accent = u.accent;
        let fg = rgb(TXT);
        let dim = rgb(MUTED);

        let texture = self.pictures.get(&self.mode().texture).and_then(|pic| pic.as_deref());
        // ---- Четыре высокие карточки: Графит, Светлая, сохранённая, Новая ----
        let a = rgb(t.studio_accent());
        let text = rgb(t.caption_rgb());
        for (k, (title, acc, glass, index)) in [(duo("Графит", "Graphite"), 0xffab90u32, 0x222124u32, 1usize), (duo("Светлая", "Light"), 0xe87858, 0xe4e8ee, 3)].into_iter().enumerate() {
            let x = 25. + k as f32 * 146.;
            let r = rect(x, 78., 136., 118.);
            let g = rgb(glass);
            let c = rgb(acc);
            p.fill_gradient(r, 12., &[(0., g.mix(c, 0.45)), (1., g)], true);
            if let Some(pic) = texture {
                p.image(pic, r, 12., 0.30);
            }
            p.fill_gradient(r, 12., &[(0., g.alpha(0.02)), (1., rgb(0x101214).alpha(0.88))], false);
            let active = t.studio_accent() == acc && t.glass_rgb() == glass;
            p.stroke(r, 12., if active { 2.5 } else { 1. }, if active || self.hot == Some(Action::Theme(index)) { c } else { fg.alpha(0.19) });
            if active {
                p.circle(r.right() - 18., r.y + 18., 10., c);
                p.icon('\u{E73E}', rect(r.right() - 28., r.y + 8., 20., 20.), 11., rgb(0x171719));
            }
            u.text(title, rect(x + 12., 166., 112., 24.), 15., fg, true);
            u.hits.push((r, Action::Theme(index)));
        }
        let x3 = 25. + 2. * 146.;
        let r3 = rect(x3, 78., 136., 118.);
        let saved = self.d.styles.len();
        let index = self.palette.offset.min(saved.saturating_sub(1));
        if let Some((name, style)) = self.d.styles.iter().nth(index) {
            let g = rgb(style.glass_rgb());
            let c = rgb(style.studio_accent());
            p.fill_gradient(r3, 12., &[(0., g.mix(c, 0.45)), (1., g)], true);
            if let Some(pic) = self.d.textures.get(name).and_then(|path| self.pictures.get(path)).and_then(|v| v.as_deref()) {
                p.image(pic, r3, 12., 0.86);
            }
            p.fill_gradient(r3, 12., &[(0., g.alpha(0.02)), (1., rgb(0x101214).alpha(0.88))], false);
            let active = t.studio_accent() == style.studio_accent() && t.glass_rgb() == style.glass_rgb();
            p.stroke(r3, 12., if active { 2.5 } else { 1. }, if active || self.hot == Some(Action::StylePick(index)) { c } else { fg.alpha(0.19) });
            if active {
                p.circle(r3.right() - 18., r3.y + 18., 10., c);
                p.icon('\u{E73E}', rect(r3.right() - 28., r3.y + 8., 20., 20.), 11., rgb(0x171719));
            }
            u.text(name, rect(x3 + 10., 166., 116., 24.), 14., fg, true);
            u.hits.push((r3, Action::StylePick(index)));
        } else {
            u.box_at(r3, 12.);
            u.text(duo("Мои темы пусты", "No themes yet"), rect(x3 + 12., 96., 112., 20.), 13., dim, false);
            u.text(duo("Сохраните тему", "Save a theme"), rect(x3 + 12., 166., 116., 24.), 14., accent, true);
            u.hits.push((r3, Action::StyleName));
        }
        if saved > 1 {
            u.button(Action::StylePage(-1), "‹", rect(317., 200., 30., 22.), false);
            u.text(&format!("{}/{}", index + 1, saved), rect(352., 201., 66., 20.), 12., dim, false);
            u.button(Action::StylePage(1), "›", rect(423., 200., 30., 22.), false);
        }
        let x4 = 25. + 3. * 146.;
        let r4 = rect(x4, 78., 136., 118.);
        {
            let g = rgb(t.glass_rgb());
            p.fill_gradient(r4, 12., &[(0., g.mix(a, 0.45)), (1., g)], true);
            if let Some(pic) = texture {
                p.image(pic, r4, 12., 0.30);
            }
            p.fill_gradient(r4, 12., &[(0., g.alpha(0.02)), (1., rgb(0x101214).alpha(0.88))], false);
            p.stroke(r4, 12., 1., if self.hot == Some(Action::StyleName) { accent } else { fg.alpha(0.19) });
            p.fill(rect(x4 + 48., 100., 40., 40.), 20., a.alpha(0.2));
            p.stroke(rect(x4 + 48., 100., 40., 40.), 20., 1., a.alpha(0.4));
            u.text("＋", rect(x4 + 57., 104., 30., 34.), 22., a, true);
            u.text(duo("Новая тема", "New theme"), rect(x4 + 10., 166., 116., 24.), 14., fg, true);
            u.hits.push((r4, Action::StyleName));
        }
        // ---- Настоящий предпросмотр: реальные фон, часы и мини-интерфейс ----
        let open = self.theme_more;
        let (by, bh) = if open { (228., 120.) } else { (228., 308.) };
        let backdrop = rect(25., by, 574., bh);
        p.fill_gradient(backdrop, 15., &[(0., a.mix(rgb(0x161e23), 0.60)), (0.56, rgb(t.glass_rgb())), (1., rgb(0x121619))], true);
        let mut clock = smooth_core::design::Design::preset(2);
        clock.fill = t.group_rgb();
        clock.opacity = t.opacity;
        clock.radius = t.radius;
        for part in &mut clock.layers {
            part.ink = if part.source == smooth_core::design::Source::Clock { t.caption_rgb() } else { t.studio_accent() };
        }
        match self.theme_preview.min(2) {
            1 => {
                if let Some(pic) = texture {
                    p.image(pic, backdrop, 15., 1.);
                } else {
                    u.text(duo("Фон не выбран", "No background selected"), rect(220., backdrop.cy() - 15., 200., 30.), 15., fg, false);
                }
            }
            2 => {
                let left = rect(40., by + 14., 260., bh - 28.);
                let right = rect(314., by + 14., 270., bh - 28.);
                widget_art::draw(p, &clock, left, &self.live, None);
                if let Some(pic) = texture {
                    p.image(pic, right, 12., 1.);
                } else {
                    self.live.draw(p, 9, right, a);
                }
            }
            _ => {
                if let Some(pic) = texture {
                    p.image(pic, backdrop, 15., 0.86);
                }
                let panel = rect(66., by + 22., 492., bh - 45.);
                p.fill(panel, t.radius as f32, rgb(t.glass_rgb()).alpha(t.opacity as f32 / 100.));
                p.fill(panel, t.radius as f32, rgb(t.group_rgb()).alpha(0.42));
                p.stroke(panel, t.radius as f32, 1., fg.alpha(0.2));
                crate::setup::mark(p, rect(84., by + 36., 23., 23.), a);
                u.text("Morph Studio", rect(115., by + 34., 192., 28.), 15., text, true);
                u.text(&self.live.time, rect(461., by + 34., 80., 28.), 14., text, true);
                if !open {
                    let w = t.scale as f32 * 0.23;
                    let pitch = 31. + t.gap as f32 * 0.3;
                    for (i, symbol) in SYMBOLS.iter().enumerate() {
                        let cell = rect(99. - w / 2., by + 89. + i as f32 * pitch - w / 2., w, w);
                        let tone = if i == 3 { a } else { text };
                        p.fill(cell, (t.radius as f32).min(w / 2.), tone.alpha(if i == 3 { 0.2 } else { 0.08 }));
                        p.stroke(cell, (t.radius as f32).min(w / 2.), 1., tone.alpha(0.3));
                        p.icon(*symbol, cell, w * 0.48, tone);
                    }
                    let clock_r = rect(128., by + 69., 191., 111.);
                    widget_art::draw(p, &clock, clock_r, &self.live, None);
                    let image = rect(328., by + 69., 211., 111.);
                    p.fill(image, 12., text.alpha(0.06));
                    if let Some(pic) = texture {
                        p.image(pic, image, 12., 1.);
                    } else {
                        p.icon('\u{E8B9}', image, 26., text.alpha(0.45));
                    }
                    let media = rect(128., by + 191., 225., 73.);
                    p.fill(media, 12., text.alpha(0.06));
                    let art = rect(138., media.y + 11., 51., 51.);
                    if let Some(pic) = &self.live.art {
                        p.image(pic, art, 8., 1.);
                    } else {
                        p.icon('\u{E8D6}', art, 20., text.alpha(0.65));
                    }
                    let title = self.live.song.as_ref().map_or(duo("Нет воспроизведения", "Not playing"), |v| v.0.as_str());
                    u.text(title, rect(198., media.y + 8., 148., 24.), 12., text, true);
                    if let Some((_, artist, _, _)) = &self.live.song {
                        u.text(artist, rect(198., media.y + 34., 148., 23.), 12., text.alpha(0.7), false);
                    }
                    let graph = rect(364., media.y, 175., 73.);
                    p.fill(graph, 12., text.alpha(0.06));
                    let samples = &self.live.series[0];
                    if samples.len() > 1 {
                        p.chart(graph.inset(12., 11.), samples, 2., a, true);
                    } else {
                        u.text(duo("ЦП · нет данных", "CPU · no data"), graph.inset(12., 10.), 12., text, false);
                    }
                }
            }
        }
        p.stroke(backdrop, 15., 1., fg.alpha(0.2));

        // ---- Компактная строка под предпросмотром: просмотр и фон ----
        let row_y = backdrop.bottom() + 8.;
        let mode_name = [duo("Оболочка", "Shell"), duo("Фон", "Background"), duo("Виджеты", "Widgets")][self.theme_preview.min(2)];
        u.button(Action::ThemePreview, &format!("{mode_name}   ›"), rect(25., row_y, 155., 28.), false);
        for i in 0..3 {
            p.circle(282. + i as f32 * 14., row_y + 14., 3.5, if i == self.theme_preview { accent } else { dim.alpha(0.4) });
        }
        u.button(Action::Texture(true), duo("Загрузить фон", "Load background"), rect(443., row_y, 156., 28.), false);
        if !self.mode().texture.is_empty() {
            u.button(Action::Texture(false), duo("Убрать", "Remove"), rect(351., row_y, 84., 28.), false);
        }
        // ---- Раскрываемый раздел «Дополнительно» ----
        let toggle_y = row_y + 36.;
        u.button(
            Action::ThemeMore,
            if open { duo("Дополнительно  ▴", "More  ▴") } else { duo("Дополнительно · Резерв и перенос  ▾", "More · Backup and transfer  ▾") },
            rect(25., toggle_y, 574., 28.),
            open,
        );
        if open {
            u.text(duo("Пространство", "Space"), rect(25., 431., 104., 20.), 12., dim, true);
            u.button(Action::Next(-1), "‹", rect(133., 428., 28., 26.), false);
            u.text(&self.mode().name, rect(167., 428., 150., 26.), 15., fg, true);
            u.button(Action::Next(1), "›", rect(323., 428., 28., 26.), false);
            u.text(duo("Резерв и перенос", "Backup and transfer"), rect(25., 458., 320., 13.), 12., dim, true);
            u.button(Action::BackupSpace, duo("Копия", "Back up"), rect(25., 474., 137., 26.), false);
            u.button(Action::Restore, duo("Восстановить", "Restore"), rect(170., 474., 137., 26.), false);
            u.button(Action::PortableSpace, duo("Схема", "Export layout"), rect(315., 474., 137., 26.), false);
            u.button(Action::ImportScheme, duo("Импорт схемы", "Import layout"), rect(460., 474., 139., 26.), false);
            u.text(duo("Стиль, область и фон", "Style, scope and background"), rect(25., 504., 320., 13.), 12., dim, true);
            u.button(Action::Toggle(5), if self.global { duo("Все без своей темы", "All unthemed spaces") } else { duo("Это пространство", "This space") }, rect(25., 520., 180., 26.), true);
            u.button(Action::Import, duo("Импорт", "Import"), rect(213., 520., 90., 26.), false);
            u.button(Action::Export, duo("Только стиль", "Style only"), rect(311., 520., 120., 26.), false);
            if !self.mode().texture.is_empty() {
                u.button(Action::ExportPicture, duo("Экспорт с фоном", "With background"), rect(439., 520., 160., 26.), false);
            }
            u.text(duo("Масштаб", "Scale"), rect(25., 550., 78., 24.), 13., dim, true);
            u.button(Action::Step(0, -1), "−", rect(107., 550., 32., 24.), false);
            u.text(&format!("{} %", t.scale), rect(143., 552., 64., 22.), 14., accent, true);
            u.button(Action::Step(0, 1), "＋", rect(211., 550., 32., 24.), false);
            u.text(duo("Отступ", "Gap"), rect(290., 550., 68., 24.), 13., dim, true);
            u.button(Action::Step(1, -1), "−", rect(362., 550., 32., 24.), false);
            u.text(&format!("{} px", t.gap), rect(398., 552., 64., 22.), 14., accent, true);
            u.button(Action::Step(1, 1), "＋", rect(466., 550., 32., 24.), false);
            u.text(duo("Пресеты", "Presets"), rect(25., 583., 76., 22.), 13., dim, true);
            u.button(Action::Theme(0), duo("Лес", "Forest"), rect(109., 580., 116., 26.), t.studio_accent() == 0x5ae2bd && t.glass_rgb() == 0x1c2b26);
            u.button(Action::Theme(1), duo("Графит", "Graphite"), rect(233., 580., 116., 26.), t.studio_accent() == 0xffab90 && t.glass_rgb() == 0x222124);
            u.button(Action::Theme(2), duo("Аврора", "Aurora"), rect(357., 580., 116., 26.), t.studio_accent() == 0xc19dff && t.glass_rgb() == 0x252132);
            u.button(Action::Theme(3), duo("Светлая", "Light"), rect(481., 580., 118., 26.), t.studio_accent() == 0xe87858 && t.glass_rgb() == 0xe4e8ee);
        }

        u.text(duo("Оформление", "Appearance"), rect(638., 78., 200., 22.), 16., fg, true);
        u.box_at(rect(617., 104., 415., 506.), 14.);
        let target = self.palette.target;
        let value = swatch(&t, target);
        let s = self.palette.spectrum(value);
        if !self.palette.expanded {
            // Вертикальный инспектор: строка на цвет, слайдеры, анимации.
            for (k, (i, name)) in [(1, duo("Стекло", "Glass")), (0, duo("Акцент", "Accent")), (2, duo("Подписи", "Labels")), (3, duo("Фон групп", "Group background"))].into_iter().enumerate() {
                let y = 119. + k as f32 * 48.;
                let row = rect(X, y, WIDTH, 36.);
                let on = target == i;
                let field = rect(X + 172., y, WIDTH - 172., 36.);
                p.fill(field, 9., fg.alpha(if self.hot == Some(action(Target(i))) { 0.10 } else { 0.035 }));
                p.stroke(field, 9., 1., if on { accent.alpha(0.4) } else { fg.alpha(0.18) });
                u.text(name, rect(X + 8., y, 160., 36.), 15., fg, false);
                u.text(&number(swatch(&t, i), 0), rect(field.x + 43., y, 120., 36.), 14., fg, false);
                let chip = rect(field.x + 12., y + 8., 20., 20.);
                p.fill(chip, 6., rgb(swatch(&t, i)));
                p.stroke(chip, 6., 1., fg.alpha(0.25));
                p.icon('\u{E70D}', rect(field.right() - 28., y + 8., 20., 20.), 11., dim);
                u.hits.push((row, action(Target(i))));
                if k < 3 {
                    p.fill(rect(X + 10., y + 42., WIDTH - 20., 1.), 0., fg.alpha(0.09));
                }
            }
            p.fill(rect(X + 10., 304., WIDTH - 20., 1.), 0., fg.alpha(0.13));
            u.text(duo("Прозрачность", "Opacity"), rect(X + 14., 312., 200., 20.), 13., fg, true);
            u.text(&format!("{} %", t.opacity), rect(X + WIDTH - 90., 312., 76., 20.), 13., accent, true);
            p.fill(rect(X, 346., WIDTH, 6.), 3., fg.alpha(0.14));
            let amount = WIDTH * (t.opacity.saturating_sub(25) as f32 / 70.);
            p.fill(rect(X, 346., amount.max(1.), 6.), 3., accent);
            p.circle(X + amount, 349., 8.5, rgb(0).alpha(0.6));
            p.circle(X + amount, 349., 7., rgb(0xffffff));
            p.circle(X + amount, 349., 4.5, accent);
            u.hits.push((rect(X, 306., WIDTH, 52.), action(Density)));
            u.text(duo("Скругление", "Corner radius"), rect(X + 14., 370., 200., 20.), 13., fg, true);
            u.text(&format!("{} px", t.radius), rect(X + WIDTH - 90., 370., 76., 20.), 13., accent, true);
            p.fill(rect(X, 404., WIDTH, 6.), 3., fg.alpha(0.14));
            let filled = WIDTH * (t.radius as f32 - RADIUS_MIN) / (RADIUS_MAX - RADIUS_MIN);
            p.fill(rect(X, 404., filled.max(1.), 6.), 3., accent);
            p.circle(X + filled, 407., 8.5, rgb(0).alpha(0.6));
            p.circle(X + filled, 407., 7., rgb(0xffffff));
            p.circle(X + filled, 407., 4.5, accent);
            u.hits.push((rect(X, 364., WIDTH, 52.), action(Radius)));
            p.fill(rect(X + 10., 424., WIDTH - 20., 1.), 0., fg.alpha(0.13));
            let calm = self.prefs.cfg.look.style == smooth_core::config::MotionStyle::Calm;
            let motion_row = rect(X, 449., WIDTH, 36.);
            if self.theme_motion || self.hot == Some(Action::ThemeMotion) {
                p.fill(motion_row, 10., accent.alpha(if self.theme_motion { 0.17 } else { 0.09 }));
            }
            p.stroke(motion_row, 10., 1., if self.theme_motion { accent.alpha(0.36) } else { fg.alpha(0.07) });
            let options = [duo("Плавные", "Calm"), duo("Упругие", "Springy")];
            u.text(duo("Анимации", "Animation"), rect(X + 14., motion_row.y, 150., 36.), 15., fg, true);
            u.text(options[usize::from(!calm)], rect(X + WIDTH - 176., motion_row.y, 150., 36.), 14., fg, false);
            p.icon('\u{E70D}', rect(motion_row.right() - 28., motion_row.y + 8., 20., 20.), 11., dim);
            u.hits.push((motion_row, Action::ThemeMotion));
            if self.theme_motion {
                u.box_at(rect(X, 493., WIDTH, 86.), 12.);
                for (i, label) in options.into_iter().enumerate() {
                    let on = (i == 0) == calm;
                    let r = rect(X + 5., 499. + i as f32 * 38., WIDTH - 10., 34.);
                    if on {
                        p.fill(r, 9., accent.alpha(0.17));
                    }
                    u.text(label, rect(r.x + 14., r.y, r.w - 28., 28.), 14., if on { fg } else { dim }, on);
                    if on {
                        p.circle(r.right() - 18., r.y + 14., 7., accent);
                    }
                    u.hits.push((r, Action::ThemeMotionPick(i)));
                }
            } else {
                u.text(duo("Анимации применяются ко всей оболочке", "Animation applies across the shell"), rect(X + 8., 496., WIDTH - 16., 24.), 12., dim, false);
            }
            return;
        }
        for (i, name) in [duo("Акцент", "Accent"), duo("Стекло", "Glass"), duo("Подписи", "Labels"), duo("Фон групп", "Groups")].into_iter().enumerate() {
            let x = X + i as f32 * 95.;
            let r = rect(x, 158., 92., 40.);
            u.button(action(Target(i)), &format!("    {name}"), r, target == i);
            p.circle(x + 14., 178., 7.5, fg.alpha(0.3));
            p.circle(x + 14., 178., 6.5, rgb(swatch(&t, i)))
        }
        u.button(Action::StyleClose, duo("Готово", "Done"), rect(910., 567., 96., 28.), true);
        let plane = rect(X, Y, WIDTH, HEIGHT);
        p.fill_gradient(plane, 13., &[(0., rgb(0xffffff)), (1., Color::from_hsl(s.h * 360., 1., 0.5))], true);
        p.fill_gradient(plane, 13., &[(0., rgb(0).alpha(0.)), (1., rgb(0))], false);
        p.stroke(plane, 13., 1., fg.alpha(0.21));
        u.hits.push((plane, action(Plane)));
        let marker = |x: f32, y: f32, c: Color| {
            p.circle(x, y, 10.5, rgb(0).alpha(0.6));
            p.circle(x, y, 9., rgb(0xffffff));
            p.circle(x, y, 6.4, c);
        };
        marker(X + WIDTH * s.s, Y + HEIGHT * (1. - s.v), rgb(value));
        let stops = [0xff0000, 0xffff00, 0x00ff00, 0x00ffff, 0x0000ff, 0xff00ff, 0xff0000];
        let spectrum: Vec<_> = stops.iter().enumerate().map(|(i, c)| (i as f32 / 6., rgb(*c))).collect();
        p.fill_gradient(rect(X, HUE - 5., WIDTH, 10.), 5., &spectrum, true);
        marker(X + WIDTH * s.h, HUE, Color::from_hsl(s.h * 360., 1., 0.5));
        u.hits.push((rect(X, HUE - 12., WIDTH, 24.), action(Hue)));
        for (i, name) in ["HEX", "R", "G", "B"].into_iter().enumerate() {
            let x = if i == 0 { X } else { X + 136. + 82. * (i - 1) as f32 };
            let w = if i == 0 { 126. } else { 76. };
            let field = rect(x, 419., w, 37.);
            let edit = self.palette.input.as_ref().filter(|e| e.index == i);
            let digits = edit.map(|e| format!("{}│", e.value)).unwrap_or_else(|| number(value, i));
            let edge = if edit.is_some() && self.palette.temp.is_none() { rgb(0xff9078) } else { accent };
            u.text(name, rect(x + 2., 397., w, 22.), 12., dim, true);
            p.fill(field, 10., if edit.is_some_and(|e| e.selected) { accent.alpha(0.19) } else { rgb(0x120f10).alpha(0.51) });
            p.stroke(field, 10., 1., if edit.is_some() { edge } else { fg.alpha(0.22) });
            u.text(&digits, field.inset(12., 0.), 15., fg, true);
            u.hits.push((field, action(Input(i))));
        }
        if self.palette.input.is_some() && self.palette.temp.is_none() {
            u.text(duo("HEX из 6 знаков или RGB от 0 до 255", "Six HEX digits or RGB from 0 to 255"), rect(X, 462., WIDTH, 31.), 14., rgb(0xffb492), false);
        } else {
            for (i, c) in swatches(target).iter().copied().enumerate() {
                let x = X + 14. + i as f32 * 39.;
                let y = 483.;
                p.circle(x, y, 13., fg.alpha(0.26));
                p.circle(x, y, 12., rgb(c));
                let r = rect(x - 16., y - 16., 32., 32.);
                if c == value {
                    p.stroke(r, 16., 1.5, accent)
                }
                u.hits.push((r, action(Swatch(i))));
            }
            let note = if target == 2 && text.contrast(rgb(t.group_rgb())) < 4.5 {
                duo("Низкий контраст", "Low contrast")
            } else if target == 2 {
                duo("Ярлыки и группы", "Shortcuts & groups")
            } else if target == 3 {
                duo("Группы без оттенка", "Untinted groups")
            } else {
                duo("Быстрый выбор", "Quick pick")
            };
            u.text(note, rect(877., 466., 138., 35.), 13., dim, false);
        }
        u.text(duo("Плотность стекла", "Glass opacity"), rect(X, 509., 300., 30.), 14., fg, true);
        u.text(&format!("{} %", t.opacity), rect(957., 509., 60., 30.), 14., accent, true);
        p.fill(rect(X, DENSITY - 3., WIDTH, 6.), 3., fg.alpha(0.14));
        let amount = WIDTH * (t.opacity.saturating_sub(25) as f32 / 70.);
        p.fill(rect(X, DENSITY - 3., amount.max(1.), 6.), 3., accent);
        marker(X + amount, DENSITY, accent);
        u.hits.push((rect(X, DENSITY - 12., WIDTH, 24.), action(Density)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widget_picker_keeps_draft_local_and_rejects_invalid_hex() {
        let original = WidgetPicker::new(0x28262a, 100);
        let mut picker = original.clone();
        picker.set_hue(0.5);
        picker.set_sv(0.25, 0.75);
        picker.set_opacity(35);
        picker.set_color(0xabcdef);
        assert_eq!(picker.color, 0xabcdef);
        assert_eq!(picker.opacity, 35);
        assert_eq!((original.color, original.opacity), (0x28262a, 100));

        picker.begin_hex();
        for ch in "#12g".chars() {
            picker.hex_char(ch);
        }
        assert!(!picker.finish_hex());
        assert!(picker.hex_active());

        picker.begin_hex();
        for ch in "#A1B2C3".chars() {
            picker.hex_char(ch);
        }
        assert!(picker.finish_hex());
        assert!(!picker.hex_active());
        assert_eq!(picker.color, 0xa1b2c3);
        assert_eq!(original.color, 0x28262a);

        let mut bounded = WidgetPicker::new(0, 5);
        assert_eq!(bounded.opacity, 10);
        bounded.set_opacity(200);
        assert_eq!(bounded.opacity, 100);
    }
}
