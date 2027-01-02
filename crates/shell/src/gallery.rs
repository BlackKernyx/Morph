//! Library cards are detached from the desktop until explicitly added.
use super::*;
use smooth_core::design::Design;

const TINTS: [u32; 4] = [0x28262a, 0x1d3936, 0x302e44, 0x4e3230];
// Reset uses the default Canvas dimensions and scales the current layers to fit.
const SIZES: [(i16, i16); 4] = [(210, 112), (310, 170), (426, 240), (320, 148)];

fn category(i: usize) -> &'static str {
    match i {
        0 | 1 | 5 | 9 => "Время и дата",
        3 | 18 => "Медиа",
        4 | 13..=16 => "Группы",
        10 | 11 => "Продуктивность",
        100.. => "Мои шаблоны",
        _ => "Система",
    }
}

pub(super) fn tint(g: &mut Group, n: usize) {
    let Some(&fill) = TINTS.get(n) else { return };
    g.tint = n as u8;
    if g.card == 11 {
        if let Some(d) = &mut g.design {
            d.fill = fill;
        }
    } else if g.card > 0 {
        g.widget_color = None;
    }
}

pub(super) fn set_color(g: &mut Group, fill: u32) -> bool {
    let fill = fill & 0xffffff;
    if g.card == 11 {
        let Some(d) = g.design.as_mut() else { return false };
        d.fill = fill;
        return true;
    }
    if g.card > 0 {
        g.widget_color = Some(fill);
        return true;
    }
    false
}

pub(super) fn set_opacity(g: &mut Group, opacity: u8) -> bool {
    let opacity = opacity.clamp(10, 100);
    if g.card == 11 {
        let Some(d) = g.design.as_mut() else { return false };
        d.opacity = opacity;
        return true;
    }
    if g.card > 0 {
        g.widget_opacity = Some(opacity);
        return true;
    }
    false
}

pub(super) fn widget_color(g: &Group) -> u32 {
    if g.card == 11 {
        if let Some(d) = &g.design {
            return d.fill;
        }
    }
    g.widget_color.unwrap_or_else(|| TINTS[usize::from(g.tint).min(3)])
}

pub(super) fn widget_opacity(g: &Group) -> u8 {
    if g.card == 11 {
        if let Some(d) = &g.design {
            return d.opacity;
        }
    }
    g.widget_opacity.unwrap_or(100)
}

pub(super) fn tint_index(g: &Group) -> usize {
    if g.card == 11 {
        if let Some(d) = &g.design {
            return TINTS.iter().position(|&c| c == d.fill).unwrap_or(4);
        }
    }
    if g.card > 0 && g.widget_color.is_some() {
        4
    } else {
        usize::from(g.tint).min(3)
    }
}

pub(super) fn format_color(c: u32) -> String {
    format!("#{:06X}", c & 0xffffff)
}

pub(super) fn parse_color(text: &str) -> Option<u32> {
    let s = text.trim();
    let hex = s.strip_prefix('#').unwrap_or(s);
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(hex, 16).ok()
}

pub(super) fn parse_opacity(text: &str) -> Option<u8> {
    let s = text.trim();
    let s = s.strip_suffix('%').unwrap_or(s).trim();
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let value = s.parse::<u8>().ok()?;
    (10..=100).contains(&value).then_some(value)
}

pub(super) fn size_index(g: &Group) -> usize {
    if g.card > 0 && g.active_design().is_none() && g.widget_size.is_some() {
        4
    } else if let Some(d) = g.active_design() {
        match d.width {
            ..=249 => 0,
            250..=369 => 1,
            _ => 2,
        }
    } else {
        match g.sizes[1] {
            0..=60 => 0,
            61..=90 => 1,
            _ => 2,
        }
    }
}

pub(super) fn adjust(g: &mut Group, act: Action) {
    let canvas = g.active_design().is_some();
    match act {
        Action::Opacity(n) if canvas => {
            if let Some(d) = &mut g.design {
                d.opacity = (i16::from(d.opacity) + n).clamp(10, 100) as u8;
            }
        }
        Action::WidgetFont if canvas => {
            if let Some(d) = &mut g.design {
                let font = d.layers.first().map_or(0, |l| (l.font + 1) % 4);
                for l in &mut d.layers {
                    l.font = font;
                }
            }
        }
        Action::Columns => {
            let n = g.sizes[3].clamp(2, 6);
            if g.sizes[1] == 0 {
                g.sizes = [62, 76, 10, 3, 2];
            }
            g.sizes[3] = if n == 6 { 2 } else { n + 1 };
        }
        Action::Size(n) if n < SIZES.len() => {
            g.widget_size = None;
            if let Some(d) = g.design.as_mut().filter(|_| canvas) {
                let (w, h) = SIZES[n];
                let (ow, oh) = (d.width, d.height);
                for l in &mut d.layers {
                    l.x = (l.x as i32 * w as i32 / ow as i32) as i16;
                    l.y = (l.y as i32 * h as i32 / oh as i32) as i16;
                    l.w = (l.w as i32 * w as i32 / ow as i32) as i16;
                    l.h = (l.h as i32 * h as i32 / oh as i32) as i16;
                }
                d.resize(w, h);
            } else if n == 3 {
                g.sizes = [0; 5];
            } else {
                g.sizes = [[38, 58, 8, 3, 2], [62, 76, 10, 3, 2], [92, 104, 12, 2, 2]][n];
            }
        }
        Action::Tint => {
            let next = (usize::from(g.tint) + 1) % TINTS.len();
            tint(g, next);
        }
        _ => {}
    }
}

pub(crate) struct WidgetCard {
    pub(crate) choice: usize,
    pub(crate) title: String,
    pub(crate) subtitle: &'static str,
    pub(crate) sample: Group,
    pub(crate) selected: bool,
    pub(crate) live: std::rc::Rc<crate::desktop::Live>,
    pub(crate) readings: std::rc::Rc<[String; 9]>,
    picture: Option<std::rc::Rc<smooth_compose::Bitmap>>,
    shots: widget_art::Shots,
}
fn sample_widget(screen: &str, templates: &[Design], id: usize) -> Option<Group> {
    let d = match id {
        0..=3 => Design::preset(id + 1),
        100.. => templates.get(id - 100)?.clone(),
        _ => {
            let i = id - 4;
            let mut g = Group::new(screen.into(), 8, 82, WIDGETS.get(i)?);
            g.card = match i {
                0..=8 => i as u8,
                13 => 9,
                14 => 10,
                _ => 0,
            };
            g.sizes = match i {
                10 => [92, 100, 8, 4, 2],
                12 => [38, 50, 8, 4, 1],
                13 | 14 => [92, 104, 10, 3, 2],
                _ => [62, 76, 10, 3, 2],
            };
            return Some(g);
        }
    };
    let mut g = Group::new(screen.into(), 8, 82, &d.title);
    g.card = 11;
    g.design = Some(d);
    Some(g)
}
pub(super) fn widget_type_title(card: u8) -> Option<&'static str> {
    match card {
        1..=8 => WIDGETS.get(usize::from(card)),
        9 => WIDGETS.get(13),
        10 => WIDGETS.get(14),
        _ => None,
    }
    .copied()
}
pub(super) fn widget_gallery(screen: &str, templates: &[Design], current: &Group, live: std::rc::Rc<crate::desktop::Live>, readings: std::rc::Rc<[String; 9]>) -> Vec<WidgetCard> {
    let mut cards = Vec::new();
    for choice in 1..=10 {
        let id = if choice <= 8 { choice + 4 } else { choice + 8 };
        let Some(sample) = sample_widget(screen, templates, id) else { continue };
        cards.push(WidgetCard {
            choice,
            title: sample.title.clone(),
            subtitle: category(id),
            sample,
            selected: current.card == choice as u8,
            live: live.clone(),
            readings: readings.clone(),
            picture: None,
            shots: Default::default(),
        });
    }
    if let Some(design) = current.design.as_ref().filter(|d| d.valid()) {
        let shared = templates.iter().any(|t| t == design);
        let mut sample = current.clone();
        sample.card = 11;
        let title = if design.title.is_empty() { "Live Canvas".into() } else { design.title.clone() };
        sample.title = title.clone();
        let picture = sample.design.as_ref().and_then(widget_art::picture);
        cards.push(WidgetCard {
            choice: 11,
            shots: widget_art::shots_for(design),
            title,
            subtitle: "Live Canvas",
            sample,
            selected: current.card == 11 && !shared,
            live: live.clone(),
            readings: readings.clone(),
            picture,
        });
    }
    for (i, design) in templates.iter().enumerate() {
        let Some(sample) = sample_widget(screen, templates, 100 + i) else { continue };
        let picture = sample.design.as_ref().and_then(widget_art::picture);
        cards.push(WidgetCard {
            choice: 12 + i,
            shots: widget_art::shots_for(design),
            title: sample.title.clone(),
            subtitle: "Мои шаблоны",
            sample,
            selected: current.card == 11 && current.design.as_ref() == Some(design),
            live: live.clone(),
            readings: readings.clone(),
            picture,
        });
    }
    cards
}
fn paint_sample(p: &smooth_compose::Painter, g: &Group, r: Rect, accent: smooth_core::color::Color, live: &crate::desktop::Live, readings: &[String; 9], image: Option<&smooth_compose::Bitmap>, shots: &widget_art::Shots) {
    let color = [accent, rgb(0x86dec3), rgb(0xae86fc), rgb(0xffaf73)][g.tint.min(3) as usize];
    let small = r.h < 80. || r.w < 120.;
    p.fill_gradient(r, 11., &[(0., rgb(0x272b2c)), (1., rgb(0x111415))], true);
    if let Some(d) = &g.design {
        widget_art::draw_shots(p, d, r.inset(3., 3.), live, image, shots);
    } else if matches!(g.card, 9 | 10) && !small {
        live.draw(p, g.card, r, color);
    } else if g.card == 5 && calendar_face(p, r, live, color, &g.title) {
        // The month grid of the live date; `calendar_face` falls back to the icon below.
    } else if g.card == 7 && timer_face(p, r, readings, live.timer_total, color) {
        // The ring by the full session; `timer_face` falls back when the total is unknown.
    } else if g.card == 7 && idle_timer_face(p, r, readings, color) {
        // The word that starts it and the focus length, never cut short.
    } else {
        let (glyph, reading) = match g.card {
            9 => (13, live.time.as_str()),
            10 => (14, live.song.as_ref().map_or("", |s| s.0.as_str())),
            n => (n as usize, readings[n.min(8) as usize].as_str()),
        };
        let reading: String = reading.chars().take(10).collect();
        let large = r.h > 120.;
        let icon = if reading.is_empty() { r } else { rect(r.x, r.y + r.h * 0.1, r.w, r.h * 0.42) };
        p.icon(GLYPHS[glyph], icon, if large { 42. } else if small { 16. } else { 28. }, color);
        if !reading.is_empty() {
            let line = rect(r.x + 3., r.cy(), r.w - 6., r.h * 0.42);
            p.text(&reading, line, TextStyle { size: if large { 19. } else if small { 8.5 } else { 13. }, weight: 600, align: Align::Center, color: rgb(TXT), wrap: false });
        }
    }
}
/// The day the shell keeps, out of the live date it shows; `None` when it cannot be read.
fn today_of(live: &crate::desktop::Live) -> Option<smooth_core::date::Date> {
    let mut parts = live.date.split('.');
    let d = parts.next()?.parse::<u8>().ok()?;
    let m = parts.next()?.parse::<u8>().ok()?;
    let y = parts.next()?.parse::<i32>().ok()?;
    let today = smooth_core::date::Date::new(y, m, d);
    (m >= 1 && m <= 12 && d >= 1 && d <= today.month_len()).then_some(today)
}

/// The seconds in a countdown string (`12:34`, `1:02:03`); `None` for anything else, the
/// word for a stopped timer among them.
fn countdown_secs(s: &str) -> Option<i64> {
    let mut total = 0i64;
    for part in s.split(':') {
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        total = total * 60 + part.parse::<i64>().ok()?;
    }
    (total > 0 || s.contains(':')).then_some(total)
}

/// The calendar as the widget itself draws it: the live month, days in their true weekday
/// columns, and today circled. `false` when the date or the room is not there, so the plain
/// icon is drawn instead.
fn calendar_face(p: &smooth_compose::Painter, r: Rect, live: &crate::desktop::Live, accent: smooth_core::color::Color, title: &str) -> bool {
    let Some(today) = today_of(live) else { return false };
    let first = smooth_core::date::Date::new(today.y, today.m, 1);
    let dx = (r.w - 16.) / 7.;
    let step = (r.h - 40.) / 6.;
    if dx < 6. || step < 3. {
        return false;
    }
    p.text(&format!("{}  {:02}/{}", title, today.m, today.y), rect(r.x + 8., r.y + 7., r.w - 16., 14.), TextStyle { size: 12.5, weight: 620, align: Align::Left, color: rgb(TXT), wrap: false });
    let day_font = step.min(14.) - 1.;
    for i in 0..7 {
        p.text(smooth_core::i18n::weekday_short(i).trim_end_matches('.'), rect(r.x + 8. + i as f32 * dx, r.y + 21., dx, 10.), TextStyle { size: (day_font - 2.).max(6.5), weight: 450, align: Align::Center, color: rgb(MUTED), wrap: false });
    }
    for n in 1..=first.month_len() {
        let k = first.weekday() + n as usize - 1;
        let x = r.x + 8. + (k % 7) as f32 * dx;
        let y = r.y + 32. + (k / 7) as f32 * step;
        if n == today.d {
            p.fill(rect(x, y, dx, step), 6., accent.alpha(0.4));
        }
        p.text(&n.to_string(), rect(x, y + (step - day_font - 2.) / 2., dx, day_font + 2.), TextStyle { size: day_font, weight: 550, align: Align::Center, color: rgb(TXT), wrap: false });
    }
    true
}

/// The share of the whole session left, as the ring takes it; `None` without a real total.
fn ring_value(left: i64, total: Option<i64>) -> Option<f32> {
    let total = total.filter(|v| *v > 0)?;
    Some((left as f32 / total as f32).clamp(0., 1.))
}

/// The ring by the full duration of the session: it runs down while the timer runs and keeps
/// still while it is paused, and the countdown in the middle is the truth both are drawn
/// from. Without the total there is no ring — the plain icon with the text is drawn instead,
/// never a made-up share.
fn timer_face(p: &smooth_compose::Painter, r: Rect, readings: &[String; 9], total: Option<i64>, accent: smooth_core::color::Color) -> bool {
    let Some(left) = countdown_secs(readings[7].as_str()) else { return false };
    let Some(value) = ring_value(left, total) else { return false };
    let radius = r.h.min(r.w) * 0.30;
    let width = (radius * 0.16).clamp(2., 6.);
    p.ring(r.cx(), r.cy(), radius, width, value, accent, rgb(TXT).alpha(0.14));
    let font = (radius * 0.42).clamp(10., 20.);
    p.text(&readings[7], rect(r.x + 4., r.cy() - font * 0.8, r.w - 8., font * 1.6), TextStyle { size: font, weight: 630, align: Align::Center, color: rgb(TXT), wrap: false });
    true
}

/// Text that gives up size instead of letters when the room is short.
fn fit_text(p: &smooth_compose::Painter, s: &str, a: Rect, size: f32, color: smooth_core::color::Color) {
    let wide = p.measure(s, size, 600);
    let size = if wide > a.w && wide > 0. { (size * a.w / wide).max(7.) } else { size };
    p.text(s, a, TextStyle { size, weight: 600, align: Align::Center, color, wrap: false });
}

/// The face of a timer that is not running: the live reading — the word that starts it and
/// the focus length it will start with. Compact previews prioritize the duration.
fn idle_timer_face(p: &smooth_compose::Painter, r: Rect, readings: &[String; 9], accent: smooth_core::color::Color) -> bool {
    let text = readings[7].as_str();
    if text.is_empty() || countdown_secs(text).is_some() {
        return false;
    }
    let small = r.h < 80. || r.w < 120.;
    let large = r.h > 120.;
    p.icon(GLYPHS[7], rect(r.x, r.y + r.h * 0.1, r.w, r.h * 0.42), if large { 42. } else if small { 16. } else { 28. }, accent);
    let (caption, length) = text.split_once(" · ").unwrap_or(("", text));
    let zone = rect(r.x + 3., r.cy(), r.w - 6., r.h * 0.42);
    if caption.is_empty() || zone.h < 30. {
        fit_text(p, length, zone, if large { 16. } else { 11.5 }, rgb(TXT));
    } else {
        fit_text(p, caption, rect(zone.x, zone.y, zone.w, zone.h * 0.45), 11_f32.min(zone.h * 0.35), rgb(MUTED));
        fit_text(p, length, rect(zone.x, zone.y + zone.h * 0.45, zone.w, zone.h * 0.55), if large { 19. } else { 12.5 }, rgb(TXT));
    }
    true
}

pub(super) fn paint_preview(p: &smooth_compose::Painter, card: &WidgetCard, r: Rect, accent: smooth_core::color::Color) {
    paint_sample(p, &card.sample, r, accent, card.live.as_ref(), card.readings.as_ref(), card.picture.as_deref(), &card.shots);
}

/// A dropdown field: one thin border, an optional colour swatch and a trailing chevron.
/// The label sits on its left, the way the inspector names its controls.
fn dropdown(u: &mut Canvas, act: Action, value: &str, swatch: Option<u32>, a: Rect) {
    let hot = u.hover == Some(act);
    u.p.fill(a, 8., rgb(TXT).alpha(if hot { 0.09 } else { 0.05 }));
    u.p.stroke(a, 8., 1., rgb(TXT).alpha(if hot { 0.28 } else { 0.15 }));
    let mut tx = a.x + 11.;
    if let Some(c) = swatch {
        let s = rect(a.x + 9., a.y + 7., 14., 14.);
        u.p.fill(s, 4., rgb(c));
        u.p.stroke(s, 4., 1., rgb(TXT).alpha(0.22));
        tx = a.x + 29.;
    }
    if !value.is_empty() {
        u.p.text(value, rect(tx, a.y + 6., a.right() - 20. - tx, 20.), TextStyle { size: 12., weight: 600, align: Align::Left, color: rgb(TXT), wrap: false });
    }
    u.p.text("›", rect(a.right() - 20., a.y + 4., 16., 21.), TextStyle { size: 14., weight: 600, align: Align::Center, color: rgb(TXT).alpha(0.55), wrap: false });
    u.hits.push((a, act))
}

/// The size picker as one segmented row: thin border, coral for the picked size.
fn choice(u: &mut Canvas, x: f32, y: f32, w: f32, h: f32, on: Option<usize>) {
    u.p.fill(rect(x, y, w, h), 8., rgb(TXT).alpha(0.05));
    u.p.stroke(rect(x, y, w, h), 8., 1., rgb(TXT).alpha(0.15));
    for (i, title) in ["Малый", "Средний", "Крупный"].into_iter().enumerate() {
        let c = rect(x + i as f32 * w / 3., y, w / 3., h);
        if i > 0 {
            u.p.fill(rect(c.x, y + 5., 1., h - 10.), 0., rgb(TXT).alpha(0.13));
        }
        let act = Action::Size(i);
        let picked = on == Some(i);
        if picked || u.hover == Some(act) {
            u.p.fill(c, 7., if picked { u.accent.alpha(0.2) } else { rgb(TXT).alpha(0.09) });
        }
        u.p.text(title, rect(c.x, y + 6., w / 3., h - 12.), TextStyle { size: 12., weight: 600, align: Align::Center, color: if picked { u.accent } else { rgb(TXT).alpha(0.85) }, wrap: false });
        u.hits.push((c, act));
    }
}

impl Editor {
    pub(super) fn gallery_page(&self) -> Vec<usize> {
        if self.personal {
            (100..100 + self.d.templates.len()).skip(self.tpage * 6).take(6).collect()
        } else {
            // Mouse wheel and arrows scroll one three-card row at a time.
            self.widget_entries().into_iter().skip(self.page * 3).take(9).collect()
        }
    }

    pub(super) fn widget_sample(&self, id: usize) -> Option<Group> {
        sample_widget(&self.screen, &self.d.templates, id)
    }

    pub(super) fn sync_sample(&mut self) {
        self.tpage = self.tpage.min(self.d.templates.len().saturating_sub(1) / 6);
        if self.group.is_some() {
            self.sample = None;
            return;
        }
        let page = self.gallery_page();
        if self.sample.as_ref().is_none_or(|(id, _)| !page.contains(id)) {
            self.sample = page.first().and_then(|&id| self.widget_sample(id).map(|g| (id, g)));
        }
    }

    pub(super) fn add_widget(&mut self, mut g: Group) {
        self.remember();
        g.keep = true;
        self.group = Some(self.mode().groups.len());
        self.d.current().groups.push(g);
        self.right = self.groups().len() - 1;
    }

    fn sample_face(&self, u: &Canvas, g: &Group, r: Rect) {
        let image = g.design.as_ref().and_then(|d| d.cover.as_ref()).and_then(|key| self.pictures.get(key)).and_then(|v| v.as_deref());
        paint_sample(u.p, g, r, u.accent, &self.live, &self.readings, image, &self.pictures);
    }

    pub(super) fn gallery_card(&self, u: &mut Canvas, j: usize, id: usize) {
        let Some(g) = self.widget_sample(id) else { return };
        let r = rect(26. + (j % 3) as f32 * 216., 187. + (j / 3) as f32 * 140., 203., 133.);
        let face = rect(r.x, r.y, r.w, 94.);
        let selected = self.sample.as_ref().is_some_and(|(i, _)| *i == id);
        let browse = Action::Browse(id);
        self.sample_face(u, &g, face);
        u.p.stroke(face, 11., if selected { 2.5 } else { 1. }, if selected || self.hot == Some(browse) { u.accent } else { rgb(TXT).alpha(0.17) });
        u.text(&g.title, rect(r.x + 3., r.y + 95., r.w - 6., 21.), 13.5, rgb(TXT), true);
        u.text(category(id), rect(r.x + 3., r.y + 115., r.w - 6., 18.), 12., rgb(MUTED), false);
        u.hits.push((r, browse));
        // Hits are resolved back to front: '+' adds, the rest selects or drags.
        let plus = rect(face.right() - 34., face.bottom() - 34., 32., 32.);
        let hot = self.hot == Some(Action::Ready(id));
        u.p.circle(plus.cx(), plus.cy(), 13., if hot { u.accent } else { rgb(0x424547) });
        u.p.icon('\u{E710}', plus, 13., if hot { rgb(0x211c1b) } else { rgb(TXT) });
        u.hits.push((plus, Action::Ready(id)));
    }

    pub(super) fn track_gallery_opacity(&mut self, x: f32) {
        let Some((r, _)) = self.buttons.iter().find(|(_, a)| matches!(a, Action::GalleryOpacity(_))) else { return };
        let t = ((x - r.x - 7.) / (r.w - 14.)).clamp(0., 1.);
        if let Some((_, g)) = &mut self.sample {
            set_opacity(g, 10 + (90. * t).round() as u8);
        }
    }

    pub(super) fn restore_gallery_opacity(&mut self, old: Option<u8>) {
        if let Some((_, g)) = &mut self.sample {
            if g.card == 11 {
                if let Some(value) = old {
                    set_opacity(g, value);
                }
            } else {
                g.widget_opacity = old;
            }
        }
    }

    pub(super) fn gallery_inspector(&self, u: &mut Canvas, empty: bool) {
        let top = if empty { 84. } else { 134. };
        u.box_at(rect(681., top, 350., 602. - top), 14.);
        let Some((id, g)) = &self.sample else {
            u.text("Нет шаблонов для просмотра", rect(700., top + 18., 312., 35.), 16., rgb(MUTED), true);
            u.button(Action::Art(Tool::Start(0)), "Создать в Live Canvas", rect(699., top + 75., 314., 40.), false);
            return;
        };
        u.text(&g.title, rect(699., top + 8., 314., 29.), 18., rgb(TXT), true);
        u.text(category(*id), rect(699., top + 36., 314., 21.), 13., rgb(MUTED), false);
        let face = rect(699., top + 60., 314., 132.);
        self.sample_face(u, g, face);
        u.hits.push((face, Action::Browse(*id)));
        let size = size_index(g);
        workshop::side(u, "Размер", 699., 340., 62., 30.);
        choice(u, 767., 340., 246., 30., if size < 3 { Some(size) } else { None });
        workshop::side(u, "Цвет", 699., 380., 62., 28.);
        dropdown(u, Action::Tint, "", Some(widget_color(g)), rect(767., 380., 246., 28.));
        if let Some(d) = &g.design {
            let font = d.layers.first().map_or(0, |l| l.font.min(3)) as usize;
            workshop::side(u, "Шрифт", 699., 418., 62., 28.);
            dropdown(u, Action::WidgetFont, ["Segoe UI", "Полужирный", "Consolas", "Georgia"][font], None, rect(767., 418., 246., 28.));
        } else if g.card == 0 {
            workshop::side(u, "Столбцы", 699., 418., 62., 28.);
            dropdown(u, Action::Columns, &format!("до {}", g.sizes[3].clamp(2, 6)), None, rect(767., 418., 246., 28.));
        }
        if g.card > 0 {
            let value = widget_opacity(g);
            let old = if g.card == 11 { Some(value) } else { g.widget_opacity };
            workshop::side(u, "Фон", 699., 454., 62., 30.);
            let r = rect(767., 454., 196., 30.);
            let w = (r.w - 14.) * (value.clamp(10, 100) - 10) as f32 / 90.;
            u.p.fill(rect(r.x + 7., r.cy() - 2., r.w - 14., 4.), 2., rgb(TXT).alpha(0.18));
            if w > 0. {
                u.p.fill(rect(r.x + 7., r.cy() - 2., w, 4.), 2., u.accent);
            }
            u.p.circle(r.x + 7. + w, r.cy(), 7., u.accent);
            u.hits.push((r, Action::GalleryOpacity(old)));
            // The percent stays apart from the label, in its own badge.
            let b = rect(969., 458., 42., 22.);
            u.p.fill(b, 7., u.accent.alpha(0.16));
            u.p.text(&format!("{value}%"), rect(b.x, b.y + 2., 42., 18.), TextStyle { size: 11.5, weight: 640, align: Align::Center, color: u.accent, wrap: false });
        }
        let hint = if self.modules.0[2] { "Можно перетащить прямо на стол" } else { "Добавление включит виджеты" };
        u.text(hint, rect(700., 492., 313., 22.), 13., rgb(MUTED), false);
        if g.design.is_some() {
            // Edit, with the pencil, above the big coral Add.
            let a = rect(699., 518., 314., 32.);
            let act = Action::Art(Tool::Preview);
            let hot = u.hover == Some(act);
            u.p.fill(a, 10., rgb(TXT).alpha(if hot { 0.10 } else { 0.045 }));
            u.p.stroke(a, 10., 1., rgb(TXT).alpha(if hot { 0.28 } else { 0.14 }));
            u.p.icon('\u{E70F}', rect(713., a.y + 8., 15., 15.), 11., rgb(TXT).alpha(0.85));
            u.p.text("Редактировать в Live Canvas", rect(735., a.y + 6., 270., 20.), TextStyle { size: 12.5, weight: 620, align: Align::Left, color: rgb(TXT), wrap: false });
            u.hits.push((a, act));
        }
        u.primary(Action::Ready(*id), "Добавить", rect(699., 554., 314., 44.));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widget_gallery_maps_stable_choices() {
        let current = {
            let mut g = Group::new(String::new(), 8, 82, "Calendar");
            g.card = 5;
            g
        };
        let mut template = Design::preset(1);
        template.title = "Solo".into();
        let templates = vec![template.clone()];
        let live = std::rc::Rc::new(crate::desktop::Live {
            minute: 0,
            time: String::new(),
            date: String::new(),
            series: [Vec::new(), Vec::new(), Vec::new()],
            levels: [None; 3],
            song: None,
            art: None,
            sample: 0,
            timer_total: None,
        });
        let readings: std::rc::Rc<[String; 9]> = std::rc::Rc::new(std::array::from_fn(|_| String::new()));
        let cards = widget_gallery("Screen", &templates, &current, live.clone(), readings.clone());
        assert_eq!(cards.iter().find(|c| c.choice == 5).map(|c| (c.title.as_str(), c.selected)), Some(("Календарь", true)));
        assert_eq!(cards.last().map(|c| c.choice), Some(12));
        assert!(cards.iter().filter(|c| c.choice == 5).all(|c| c.sample.card == 5));
        assert_eq!(current.card, 5);

        let mut canvas = Group::new(String::new(), 8, 82, "Canvas");
        canvas.card = 11;
        canvas.design = Some(template);
        let cards = widget_gallery("Screen", &templates, &canvas, live, readings);
        assert!(cards.iter().any(|c| c.choice == 12 && c.selected));
        assert!(cards.iter().filter(|c| c.choice == 11).all(|c| !c.selected));
        assert_eq!(canvas.active_design(), canvas.design.as_ref());
    }

    #[test]
    fn preview_edits_preserve_template_and_keep_layers_in_bounds() {
        let original = Design::preset(2);
        let mut sample = Group::new(String::new(), 8, 82, &original.title);
        sample.card = 11;
        sample.design = Some(original.clone());
        for n in [0, 2, 1] {
            adjust(&mut sample, Action::Size(n));
            let d = sample.design.as_ref().unwrap();
            assert!(d.valid());
            assert_eq!((d.width, d.height), SIZES[n]);
        }
        adjust(&mut sample, Action::WidgetFont);
        adjust(&mut sample, Action::Opacity(-5));
        let d = sample.design.unwrap();
        assert_eq!(d.opacity, original.opacity - 5);
        assert!(d.layers.iter().all(|l| l.font == 1));
        assert_eq!(original, Design::preset(2));
    }

    #[test]
    fn custom_color_and_opacity_are_independent_and_preserve_suspended_design() {
        let original = Design::preset(2);
        let mut g = Group::new(String::new(), 8, 82, "Widget");
        g.card = 5;
        g.design = Some(original.clone());
        assert!(set_color(&mut g, 0x123456));
        assert!(set_opacity(&mut g, 55));
        assert_eq!(widget_color(&g), 0x123456);
        assert_eq!(widget_opacity(&g), 55);
        assert_eq!(g.design, Some(original.clone()));
        assert_eq!(format_color(widget_color(&g)), "#123456");
        assert_eq!(parse_color(" #a1B2c3 "), Some(0xa1b2c3));
        assert_eq!(parse_color("#abc"), None);
        assert_eq!(parse_opacity("55%"), Some(55));
        assert_eq!(parse_opacity("150%"), None);
        tint(&mut g, 2);
        assert_eq!(widget_color(&g), TINTS[2]);
        assert_eq!(widget_opacity(&g), 55);
        g.card = 11;
        assert_eq!(widget_color(&g), original.fill);
        assert_eq!(widget_opacity(&g), original.opacity);
        assert!(set_color(&mut g, 0x112233));
        assert_eq!(g.design.as_ref().unwrap().fill, 0x112233);
        assert_eq!(g.design.as_ref().unwrap().opacity, original.opacity);
        assert!(set_opacity(&mut g, 40));
        assert_eq!(g.design.as_ref().unwrap().opacity, 40);
        tint(&mut g, 1);
        assert_eq!(g.design.as_ref().unwrap().fill, TINTS[1]);
        assert_eq!(g.design.as_ref().unwrap().opacity, 40);
    }

    #[test]
    fn custom_builtin_size_preserves_design_until_preset_resets_it() {
        let original = Design::preset(2);
        let mut g = Group::new(String::new(), 8, 82, "Widget");
        g.card = 5;
        g.design = Some(original.clone());
        assert!(g.resize_widget_size(400, 220));
        assert_eq!(g.widget_dimensions(), (400, 220));
        assert_eq!(g.design, Some(original));
        assert_eq!(size_index(&g), 4);
        adjust(&mut g, Action::Size(1));
        assert!(g.widget_size.is_none());
        assert_eq!(size_index(&g), 1);
    }

    #[test]
    fn switching_widget_type_suspends_canvas_until_restored() {
        let mut g = Group::new(String::new(), 8, 82, "Test");
        let original = Design::preset(4);
        g.design = Some(original.clone());
        g.card = 5;
        assert!(g.active_design().is_none());
        adjust(&mut g, Action::Size(2));
        adjust(&mut g, Action::Tint);
        assert_eq!(size_index(&g), 2);
        g.card = 11;
        assert_eq!(g.active_design(), Some(&original));
        adjust(&mut g, Action::Size(0));
        assert_eq!(size_index(&g), 0);
        adjust(&mut g, Action::Size(3));
        let d = g.active_design().unwrap();
        assert_eq!((d.width, d.height), (original.width, original.height));
        assert_eq!(d.tap, original.tap);
        assert_eq!(d.layers.len(), original.layers.len());
    }

    #[test]
    fn faces_read_the_live_date_and_the_countdown() {
        let live = |date: &str| crate::desktop::Live {
            minute: 0,
            time: String::new(),
            date: date.into(),
            series: [Vec::new(), Vec::new(), Vec::new()],
            levels: [None; 3],
            song: None,
            art: None,
            sample: 0,
            timer_total: None,
        };
        let today = today_of(&live("02.01.2027")).unwrap();
        assert_eq!((today.y, today.m, today.d), (2027, 1, 2));
        // Friday: the first day of January 2027 lands in the fifth, Monday-first column.
        assert_eq!(smooth_core::date::Date::new(2027, 1, 1).weekday(), 4);
        assert_eq!(today_of(&live("")), None);
        assert_eq!(today_of(&live("29.02.2027")), None);
        assert_eq!(today_of(&live("02.13.2027")), None);
        assert_eq!(countdown_secs("12:34"), Some(754));
        assert_eq!(countdown_secs("1:02:03"), Some(3723));
        assert_eq!(countdown_secs("0:00"), Some(0));
        assert_eq!(countdown_secs("Начать"), None);
        assert_eq!(countdown_secs("Начать · 25 мин"), None);
        assert_eq!(ring_value(30, Some(60)), Some(0.5));
        assert_eq!(ring_value(90, Some(60)), Some(1.));
        assert_eq!(ring_value(0, Some(60)), Some(0.));
        assert_eq!(ring_value(30, None), None);
        assert_eq!(ring_value(30, Some(0)), None);
    }
}
