//! The existing settings rows, hosted on a clipped visual in Studio's HWND.
use super::*;
use crate::state::{Change, Field as InputField, Menu, Page, Slide, What};
use crate::views::settings;
use smooth_core::config::{Bar, Config, Keys};

pub(super) struct Prefs {
    pub layer: Layer,
    pub page: Page,
    pub studio: bool,
    pub dirty: bool,
    pub scroll: f32,
    max: f32,
    pub changes: Vec<Change>,
    pub spots: Vec<crate::ui::Spot>,
    pub pending: Option<Act>,
    pub submitted: Option<(InputField, String)>,
    pub lang: bool,
    /// The spaces bindings editor is open over the Keys page.
    pub spkeys: bool,
    pub cfg: Config,
    base: Config,
    pub pointer: f32,
    init: bool,
}
const X: f32 = SIDE + 273.;
const Y: f32 = 83.;
const WIDTH: f32 = 750.;
const HEIGHT: f32 = 518.;
impl Prefs {
    pub fn new(layer: Layer, c: &Config) -> Self {
        Self {
            layer,
            page: Page::General,
            studio: false,
            dirty: true,
            scroll: 0.,
            max: 0.,
            changes: vec![],
            spots: vec![],
            pending: None,
            submitted: None,
            lang: false,
            spkeys: false,
            cfg: c.clone(),
            base: c.clone(),
            pointer: 0.,
            init: false,
        }
    }
    pub fn restore(&mut self, changes: Vec<Change>) {
        self.cfg = self.base.clone();
        for f in &changes {
            f(&mut self.cfg);
        }
        self.changes = changes;
    }
}
impl Editor {
    pub fn main_prefs(&self) -> bool {
        self.tab == 4 && !self.designer && !self.prefs.studio && self.field.is_none()
    }
    pub fn pref_change(&mut self, f: Change) {
        self.remember();
        let unified = self.prefs.cfg.bar.unified;
        f(&mut self.prefs.cfg);
        if unified != self.prefs.cfg.bar.unified {
            let mut b = self.active_bar();
            b.set_unified(self.prefs.cfg.bar.unified);
            self.d.current().bar = Some(b);
            return;
        }
        self.modules = Modules::read(&self.prefs.cfg);
        self.prefs.changes.push(f);
    }
    pub fn pref_action(&mut self, i: usize) {
        let Some(spot) = self.prefs.spots.get(i).cloned() else { return };
        match spot.act {
            Act::Set(f) => {
                self.prefs.lang = false;
                self.pref_change(f);
            }
            Act::Open(What::Menu(Menu::Language)) => self.prefs.lang = !self.prefs.lang,
            Act::Open(What::Menu(Menu::Keyboard)) => self.prefs.spkeys = !self.prefs.spkeys,
            Act::Slide(slide) => {
                let x = ((self.prefs.pointer - X - spot.r.x) / spot.r.w).clamp(0., 1.);
                match slide {
                    Slide::Tint => self.pref_change(Rc::new(move |c| c.look.tint = 0.30 + 0.65 * x)),
                    Slide::IconSize => self.pref_change(Rc::new(move |c| c.bar.icon_size = (Bar::ICON_SIZE_MIN + (Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN) * x).round())),
                    _ => {}
                }
            }
            Act::Field(f) => {
                self.field = Some(Field::Pref(f));
                self.library.select_all = true;
                let c = &self.prefs.cfg;
                self.buffer = match f {
                    InputField::Name => c.general.name.clone(),
                    InputField::Github => c.feeds.github.clone(),
                    InputField::Font => c.look.font.clone(),
                    _ => String::new(),
                };
            }
            a => self.prefs.pending = Some(a),
        }
    }
    pub fn navigate(&self, u: &mut Canvas) {
        // One rounded switch: two halves that are separate hit zones without a gap.
        let track = rect(395., 15., 322., 39.);
        u.p.fill(track, 12., rgb(TXT).alpha(0.06));
        u.p.stroke(track, 12., 1., u.accent.alpha(0.4));
        let halves = [
            (Action::Prefs(false), "Morph", None, rect(395., 15., 149., 39.), !self.prefs.studio),
            (Action::Prefs(true), "Morph Studio", Some('\u{E81E}'), rect(544., 15., 173., 39.), self.prefs.studio),
        ];
        for (act, label, glyph, zone, on) in halves {
            let hot = u.hover == Some(act);
            let pill = zone.inset(2., 2.);
            if on || hot {
                u.p.fill(pill, 10., u.accent.alpha(if on { 0.18 } else { 0.1 }));
                u.p.stroke(pill, 10., 1., u.accent.alpha(if on { 0.36 } else { 0.3 }));
            }
            let col = rgb(TXT);
            let w = u.p.measure(label, 13.5, if on { 610 } else { 450 });
            let x = zone.x + (zone.w - w - 26.) * 0.5;
            match glyph {
                Some(g) => u.p.icon(g, rect(x, zone.cy() - 9., 18., 18.), 15., col),
                None => crate::setup::mark(u.p, rect(x, zone.cy() - 9., 18., 18.), u.accent),
            }
            u.text(label, rect(x + 26., zone.y, w + 8., zone.h), 13.5, col, on);
            u.hits.push((zone, act));
        }
        if !self.prefs.studio && self.prefs.page == Page::Keys {
            // Header controls share the same content-to-window transform.
            {
                let zone = rect(735., 15., 240., 39.);
                u.hits.push((zone, Action::SpaceKeys));
                let on = self.prefs.spkeys;
                let hot = self.hot == Some(Action::SpaceKeys) || self.focused == Some(Action::SpaceKeys);
                let pill = zone.inset(2., 2.);
                u.p.fill(pill, 10., u.accent.alpha(if on { 0.18 } else if hot { 0.1 } else { 0.04 }));
                u.p.stroke(pill, 10., 1., u.accent.alpha(if on { 0.36 } else if hot { 0.3 } else { 0.2 }));
                let label = "Пространства";
                let w = u.p.measure(label, 13., if on { 610 } else { 450 });
                let x = zone.x + (zone.w - w - 26.) * 0.5;
                u.p.icon(settings::page(Page::Keys).0, rect(x, zone.cy() - 9., 18., 18.), 15., rgb(TXT));
                u.text(label, rect(x + 26., zone.y, w + 8., zone.h), 13., rgb(TXT), on);
            }
        }
        if self.prefs.studio {
            return;
        }
        u.p.fill(rect(256., 89., 1., 504.), 0., rgb(TXT).alpha(0.13));
        for (i, p) in Page::ALL.into_iter().enumerate() {
            let r = rect(21., 89. + i as f32 * 45.5, 224., 42.);
            let (icon, name) = settings::page(p);
            let a = Action::Section(i);
            let on = p == self.prefs.page;
            if on || self.hot == Some(a) {
                u.p.fill(r, 12., u.accent.alpha(if on { 0.19 } else { 0.08 }));
            }
            let c = if on { u.accent } else { rgb(TXT) };
            u.p.icon(icon, rect(r.x + 10., r.y, 23., r.h), 18., c);
            u.text(name, rect(r.x + 42., r.y, 179., r.h), 14.5, c, on);
            u.hits.push((r, a));
        }
    }
    pub fn scroll_prefs(&mut self, by: f32) {
        if !self.prefs.spkeys || self.prefs.page != Page::Keys {
            self.prefs.scroll = (self.prefs.scroll + by).clamp(0., self.prefs.max);
        }
        self.prefs.lang = false;
    }
    pub fn reorder(&mut self, i: usize, j: usize) -> bool {
        let key = |n| self.prefs.spots.get(n).and_then(|s: &crate::ui::Spot| s.status_control);
        let (Some((a, 0)), Some((b, _))) = (key(i), key(j)) else { return false };
        if a == b {
            return false;
        }
        self.pref_change(Rc::new(move |c| {
            if let (Some(from), Some(to)) = (c.bar.status.iter().position(|v| *v == a), c.bar.status.iter().position(|v| *v == b)) {
                c.bar.status.remove(from);
                c.bar.status.insert(to, a);
                c.bar.selected_status = Some(a);
            }
        }));
        true
    }
    fn render_prefs(&mut self, st: &crate::state::State, monitor: isize) {
        self.prefs.dirty = false;
        let accent = smooth_core::color::readable(rgb(self.theme().studio_accent()));
        let pref = &mut self.prefs;
        let s = self.scale;
        let mut out = None;
        let res = pref.layer.paint(WIDTH, HEIGHT, s, |p| {
            let mut ui = crate::ui::Ui::new(p, st, crate::ui::Ctx { apps: 0, monitor, w: WIDTH, h: HEIGHT });
            ui.c = Palette::new(true, accent, 0.75);
            ui.c.accent = accent;
            ui.c.on_accent = rgb(0x241e1e);
            ui.c.card = rgb(0xf0f6ff).alpha(0.043);
            ui.c.dim = rgb(0xd0d0d1);
            pref.max = settings::embedded(&mut ui, pref.page, &pref.cfg, &mut pref.scroll);
            if pref.max > 0. {
                let len = HEIGHT * HEIGHT / (HEIGHT + pref.max);
                ui.p.fill(rect(WIDTH - 5., (HEIGHT - len) * pref.scroll / pref.max, 4., len), 2., accent.alpha(0.7));
            }
            if pref.lang {
                let languages = smooth_core::i18n::locales();
                let n = languages.len() + 1;
                let rows = n.min(12);
                let w = WIDTH / n.div_ceil(rows) as f32;
                ui.p.fill(rect(0., 0., WIDTH, HEIGHT), 16., rgb(0x242224));
                ui.out.spots.clear();
                for (i, (code, name)) in std::iter::once((smooth_core::i18n::AUTO, "Авто")).chain(languages.iter().map(|l| (l.code, l.name()))).enumerate() {
                    let r = rect(w * (i / rows) as f32 + 3., (i % rows) as f32 * 42. + 3., w - 6., 38.);
                    let kind = if code == pref.cfg.general.language { crate::ui::Kind::Primary } else { crate::ui::Kind::Normal };
                    let code = code.to_owned();
                    ui.button(r, None, name, kind, Act::Set(Rc::new(move |c| c.general.language = code.clone())));
                }
            }
            if pref.page == Page::Keys && !pref.studio && pref.spkeys {
                // The spaces editor takes the whole page, in the manner of the language picker.
                ui.out.spots.clear();
                ui.p.fill(rect(0., 0., WIDTH, HEIGHT), 16., rgb(0x242224));
                spaces_keys(&mut ui, &pref.cfg);
            }
            for (i, spot) in ui.out.spots.iter().enumerate() {
                let a = Action::PrefRow(i);
                if self.hot == Some(a) || self.focused == Some(a) {
                    ui.p.stroke(spot.r.inset(1., 1.), 10., 1., accent.alpha(0.64));
                }
            }
            out = Some(ui.out.spots);
        });
        if res.is_err() {
            self.message = "Не удалось отобразить параметры".into();
            return;
        }
        pref.spots = out.unwrap_or_default();
        self.buttons.retain(|(_, a)| !matches!(a, Action::PrefRow(_)));
        for (i, spot) in pref.spots.iter().enumerate() {
            let mut r = spot.r;
            let top = r.y.max(0.);
            r.h = r.bottom().min(HEIGHT) - top;
            r.y = top;
            if r.h > 0. {
                self.buttons.push((r.offset(X, Y), Action::PrefRow(i)))
            }
        }
        let _ = pref.layer.visual.SetOffset(windows_numerics::Vector3 { X: X * s, Y: Y * s, Z: 0. });
        let _ = pref.layer.visual.SetIsVisible(true);
    }
}

/// The modifier bits of a binding: alt 1, ctrl 2, shift 4, win 8.
fn mods_of(s: &str) -> u8 {
    let mut m = 0;
    for part in s.split('+').map(str::trim) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => m |= 2,
            "alt" => m |= 1,
            "shift" => m |= 4,
            "win" | "windows" => m |= 8,
            _ => {}
        }
    }
    m
}

/// The key of a binding, lowercased; empty when it names none.
fn key_of(s: &str) -> String {
    for part in s.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" | "alt" | "shift" | "win" | "windows" => {}
            other => return other.into(),
        }
    }
    String::new()
}

/// A binding put together from modifier bits and a key, in the `ctrl+alt+left` shape.
fn binding(mods: u8, key: &str) -> String {
    let mut parts: Vec<&str> = vec![];
    if mods & 2 != 0 {
        parts.push("ctrl");
    }
    if mods & 1 != 0 {
        parts.push("alt");
    }
    if mods & 4 != 0 {
        parts.push("shift");
    }
    if mods & 8 != 0 {
        parts.push("win");
    }
    let mut s = parts.join("+");
    if !key.is_empty() {
        if !s.is_empty() {
            s.push('+');
        }
        s.push_str(key);
    }
    s
}

/// How a binding reads: `Ctrl + Alt + ←`.
fn pretty(s: &str) -> String {
    s.split('+').map(str::trim).filter(|p| !p.is_empty()).map(|p| match p.to_ascii_lowercase().as_str() {
        "ctrl" | "control" => "Ctrl".to_string(),
        "alt" => "Alt".to_string(),
        "shift" => "Shift".to_string(),
        "win" | "windows" => "Win".to_string(),
        "left" => "←".to_string(),
        "right" => "→".to_string(),
        "up" => "↑".to_string(),
        "down" => "↓".to_string(),
        "pageup" | "pgup" | "page up" => "Pg↑".to_string(),
        "pagedown" | "pgdn" | "page down" => "Pg↓".to_string(),
        "home" => "Home".to_string(),
        "end" => "End".to_string(),
        "space" => "Space".to_string(),
        _ => p.to_string(),
    }).collect::<Vec<_>>().join(" + ")
}

fn read_prev(c: &Config) -> &str {
    &c.keys.prev
}
fn write_prev(c: &mut Config, s: String) {
    c.keys.prev = s;
}
fn read_next(c: &Config) -> &str {
    &c.keys.next
}
fn write_next(c: &mut Config, s: String) {
    c.keys.next = s;
}

/// The editor of one binding, `prev` or `next`. `fallback` is the family default that
/// editing grows from while the binding is off, so it is one click back on.
fn combo_row(ui: &mut crate::ui::Ui, y: f32, title: &str, cur: &str, fallback: &'static str, read: fn(&Config) -> &str, write: fn(&mut Config, String)) {
    let c = ui.c;
    ui.text(title, rect(24., y, 320., 16.), 12.5, 600, c.dim);
    // What it is now.
    let on = Keys::combo(cur).is_some();
    let chip = rect(WIDTH - 214., y - 4., 190., 26.);
    ui.p.fill(chip, 8., c.track);
    let label = if on { pretty(cur) } else { "выключено".into() };
    ui.center(&label, chip.inset(4., 0.), 12., 450, if on { c.text } else { c.dim });
    // The modifiers, any set of them.
    for (i, (bit, name)) in [(2u8, "Ctrl"), (1, "Alt"), (4, "Shift"), (8, "Win")].into_iter().enumerate() {
        let r = rect(24. + i as f32 * 88., y + 20., 80., 30.);
        let act = Act::Set(Rc::new(move |c: &mut Config| {
            let cur = read(c);
            let on = Keys::combo(cur).is_some();
            let mods = if on { mods_of(cur) ^ bit } else { bit };
            let key = if on { key_of(cur) } else { key_of(fallback) };
            let new = binding(mods, &key);
            if Keys::combo(&new).is_some() {
                write(c, new);
            }
        }));
        ui.button(r, None, name, if mods_of(cur) & bit != 0 { crate::ui::Kind::Primary } else { crate::ui::Kind::Normal }, act);
    }
    // The key, any of these.
    let mut x = 24.;
    for (label, key) in [("←", "left"), ("→", "right"), ("↑", "up"), ("↓", "down"), ("Home", "home"), ("End", "end"), ("Pg↑", "pageup"), ("Pg↓", "pagedown")] {
        let w = if key.len() <= 5 { 46. } else { ui.p.measure(label, 12., 450) + 24. };
        let r = rect(x, y + 56., w, 30.);
        let act = Act::Set(Rc::new(move |c: &mut Config| {
            let cur = read(c);
            let mods = if Keys::combo(cur).is_some() { mods_of(cur) } else { mods_of(fallback) };
            let new = binding(mods, key);
            if Keys::combo(&new).is_some() {
                write(c, new);
            }
        }));
        ui.button(r, None, label, if key_of(cur) == key { crate::ui::Kind::Primary } else { crate::ui::Kind::Normal }, act);
        x += w + 8.;
    }
    // Off, which is a binding of its own.
    ui.button(rect(WIDTH - 98., y + 56., 74., 30.), None, "Выкл", crate::ui::Kind::Normal, Act::Set(Rc::new(move |c: &mut Config| write(c, String::new()))));
}

/// The spaces bindings, one page over the Keys page: `keys.spaces`, `keys.prev`, `keys.next`
/// and the nine of `keys.direct`. Every change is an ordinary `Act::Set`, so it is undone and
/// saved with the rest of the settings.
fn spaces_keys(ui: &mut crate::ui::Ui, cfg: &Config) {
    let c = ui.c;
    let m = 24.;
    // Back into the Keys page, and what this is about.
    ui.button(rect(m, 24., 104., 32.), None, "← Назад", crate::ui::Kind::Normal, Act::Open(What::Menu(Menu::Keyboard)));
    ui.text("Пространства", rect(m + 128., 22., 300., 24.), 16.5, 600, c.text);
    ui.text("Сочетания клавиш для переключения рабочих столов", rect(m + 128., 48., 470., 18.), 12., 450, c.dim);
    // The one switch that rules them all.
    let r = rect(m, 72., WIDTH - 2. * m, 46.);
    ui.p.fill(r, 13., c.card);
    ui.text("Переключение пространств", rect(r.x + 16., r.y + 6., 430., 20.), 14., 550, c.text);
    ui.text(
        if cfg.keys.spaces { "Действуют при включённом рабочем столе Morph" } else { "Сочетания можно настроить до включения" },
        rect(r.x + 16., r.y + 26., 520., 16.),
        12.,
        450,
        c.dim,
    );
    ui.toggle(r, 14., 13., cfg.keys.spaces, "Переключение пространств", Act::Set(Rc::new(|c: &mut Config| c.keys.spaces ^= true)));
    // Previous and next.
    combo_row(ui, 130., "Предыдущее пространство", &cfg.keys.prev, "ctrl+alt+left", read_prev, write_prev);
    combo_row(ui, 232., "Следующее пространство", &cfg.keys.next, "ctrl+alt+right", read_next, write_next);
    // Direct: one family of modifiers, nine numbers.
    ui.text("Прямые пространства", rect(m, 336., 320., 16.), 12.5, 600, c.dim);
    let mut family = 0;
    for s in &cfg.keys.direct {
        if let Some((mm, _)) = Keys::combo(s) {
            family = mm;
            break;
        }
    }
    for (i, (bit, name)) in [(2u8, "Ctrl"), (1, "Alt"), (4, "Shift"), (8, "Win")].into_iter().enumerate() {
        let r = rect(m + i as f32 * 88., 360., 80., 30.);
        let act = Act::Set(Rc::new(move |c: &mut Config| {
            let mut cur_family = 0;
            let mut any = false;
            for s in &c.keys.direct {
                if let Some((mm, _)) = Keys::combo(s) {
                    cur_family = mm;
                    any = true;
                    break;
                }
            }
            let target = if any { cur_family ^ bit } else { bit };
            for i in 1..=9 {
                let cur = c.keys.direct.get(i - 1).map_or("", String::as_str);
                let on = Keys::combo(cur).is_some();
                if target == 0 {
                    if on {
                        c.keys.direct[i - 1].clear();
                    }
                } else if on || !any {
                    let key = if on { key_of(cur) } else { i.to_string() };
                    let s = binding(target, &key);
                    if Keys::combo(&s).is_some() {
                        while c.keys.direct.len() < i {
                            c.keys.direct.push(String::new());
                        }
                        c.keys.direct[i - 1] = s;
                    }
                }
            }
        }));
        ui.button(r, None, name, if family & bit != 0 { crate::ui::Kind::Primary } else { crate::ui::Kind::Normal }, act);
    }
    ui.text("Одни модификаторы для всех номеров", rect(m + 360., 368., 240., 16.), 11.5, 450, c.faint);
    ui.button(rect(WIDTH - m - 96., 360., 96., 30.), None, "Выкл все", crate::ui::Kind::Normal, Act::Set(Rc::new(|c: &mut Config| c.keys.direct.clear())));
    // The numbers, three by three.
    for (i, n) in (1u8..=9).enumerate() {
        let r = rect(m + (i % 3) as f32 * 238., 402. + (i / 3) as f32 * 38., 226., 32.);
        let cur = cfg.keys.direct.get(i).map_or("", String::as_str);
        let on = Keys::combo(cur).is_some();
        ui.p.fill(r, 10., if on { c.track } else { c.card });
        let label = format!("Пространство {} · {}", n, if on { pretty(cur) } else { "выкл".into() });
        ui.center(&label, r.inset(6., 0.), 12., 450, if on { c.text } else { c.dim });
        let act = Act::Set(Rc::new(move |c: &mut Config| {
            let cur = c.keys.direct.get(i).map_or("", String::as_str);
            if Keys::combo(cur).is_some() {
                c.keys.direct[i].clear();
            } else {
                let mut family = 0;
                for s in &c.keys.direct {
                    if let Some((mm, _)) = Keys::combo(s) {
                        family = mm;
                        break;
                    }
                }
                let s = binding(if family == 0 { 3 } else { family }, &n.to_string());
                while c.keys.direct.len() <= i {
                    c.keys.direct.push(String::new());
                }
                c.keys.direct[i] = s;
            }
        }));
        ui.spot(r, &label, 10., act);
    }
}

// Called from the STA between Win32 dispatch and shell actions. Never keep an
// App or State pointer in a window callback.
pub(crate) fn pump(app: &mut App) {
    let next = EDIT.with(|q| {
        let mut state = q.try_borrow_mut().ok()?;
        let e = state.as_mut().filter(|e| e.main_prefs() && !e.closing && e.prefs.dirty)?;
        let monitor = PANES.with(|p| p.borrow().get(&e.owner).map_or(0, |p| p.monitor));
        if !e.prefs.init {
            app.st.autostart = crate::install::autostart();
            app.st.claude_ready = crate::install::claude_ready();
            e.prefs.init = true;
        }
        if let Some((f, v)) = e.prefs.submitted.take() {
            app.st.drafts.insert(f, smooth_core::edit::TextBox::new(&v));
            app.submit(f);
        }
        for (f, t) in [(InputField::Name, &e.prefs.cfg.general.name), (InputField::Font, &e.prefs.cfg.look.font), (InputField::Github, &e.prefs.cfg.feeds.github)] {
            app.st.drafts.insert(f, smooth_core::edit::TextBox::new(t));
        }
        e.render_prefs(&app.st, monitor);
        let a = e.prefs.pending.take()?;
        e.prefs.dirty = true;
        Some((a, monitor))
    });
    if let Some((act, monitor)) = next {
        app.act(act, At { monitor, slot: Slot::Sheet, from: Default::default(), x: 0., y: 0. });
    }
}
