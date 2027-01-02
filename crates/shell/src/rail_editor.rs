//! Keep geometry, hit areas and paint parameters together. Drafts apply only on Studio Save.
use super::*;
use smooth_core::config::{Bar, Rail};
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Control {
    Style(bool),
    Preset(u8),
    Step(usize, i8),
    Drag(usize),
    Color(bool),
    Ink(bool, Option<u32>),
    Choice(u8),
    Toggle(u8),
}
const ROWS: [(&str, u8, u8, u8); 6] =
    [("Радиус", 0, 27, 3), ("Шаг приложений", 38, 64, 2), ("Между блоками", 4, 24, 2), ("Поля центра", 0, 90, 15), ("Стекло", 25, 100, 5), ("Сила оттенка", 0, 80, 5)];
impl Editor {
    pub(super) fn active_bar(&self) -> Bar {
        self.mode().bar.clone().unwrap_or_else(|| self.prefs.cfg.bar.clone())
    }
    pub(super) fn track_rail(&mut self, i: usize, x: f32) {
        let Some((r, _)) = self.buttons.iter().find(|(_, act)| *act == Action::Rail(Control::Drag(i))) else { return };
        let (_, lo, hi, _) = ROWS[i];
        let v = lo + (((x - r.x) / r.w).clamp(0., 1.) * (hi - lo) as f32).round() as u8;
        let mut bar = self.active_bar();
        let idx = (!bar.unified) as usize;
        let mut style = bar.rail();
        match i {
            0 => style.radius = v,
            1 => style.slot = v,
            2 => style.gap = v,
            3 => style.spread = v,
            4 => style.glass = v,
            _ => {
                style.strength = v;
                if style.tint.is_none() {
                    style.tint = Some(0x302728)
                }
            }
        }
        bar.faces[idx] = style;
        self.d.current().bar = Some(bar);
    }
    pub(super) fn rail_control(&mut self, cmd: Control) {
        use Control::*;
        let active = self.active_bar();
        let idx = (!active.unified) as usize;
        let mut v = active.rail();
        let mut bar = self.mode().bar.clone().unwrap_or_else(|| self.prefs.cfg.bar.clone());
        match cmd {
            Drag(_) => return,
            Style(u) => {
                bar.set_unified(u);
                // An explicit editor choice must supersede any earlier style choice in the settings draft.
                self.remember();
                self.d.current().bar = Some(bar);
                self.prefs.cfg.bar.set_unified(u);
                return;
            }
            Preset(n) => {
                v = match n {
                    1 => Rail { radius: 10, gap: 4, spread: 0, slot: 38, line: 0, seam: 0, inner: false, glass: 85, ..Default::default() },
                    2 => Rail { radius: 27, gap: 14, spread: 60, slot: 50, line: 1, tint: Some(0x332529), marker: Some(0xff9975), indicator: 2, ..Default::default() },
                    _ => Rail::default(),
                }
            }
            Color(mark) => {
                self.buffer = format!("#{:06X}", if mark { v.marker.unwrap_or(0x63eed3) } else { v.tint.unwrap_or(0x29272b) });
                self.library.select_all = true;
                self.field = Some(Field::RailColor(mark));
                return;
            }
            Ink(mark, c) => {
                if mark {
                    v.marker = c
                } else {
                    v.tint = c
                }
            }
            Choice(n) => v.indicator = n,
            Toggle(n) => match n {
                0 => v.inner = !v.inner,
                1 => v.shadow = !v.shadow,
                2 => v.line = (v.line + 1) % 3,
                _ => v.seam = (v.seam + 1) % 3,
            },
            Step(n, dir) => {
                let (_, min, max, step) = ROWS[n];
                let value = match n {
                    0 => &mut v.radius,
                    1 => &mut v.slot,
                    2 => &mut v.gap,
                    3 => &mut v.spread,
                    4 => &mut v.glass,
                    _ => &mut v.strength,
                };
                *value = (*value as i16 + dir as i16 * step as i16).clamp(min as i16, max as i16) as u8;
                if n == 5 && v.tint.is_none() {
                    v.tint = Some(0x302728);
                }
            }
        }
        if !v.valid() {
            return;
        }
        self.remember();
        bar.faces[idx] = v;
        self.d.current().bar = Some(bar);
    }
    pub(super) fn draw_rail(&self, u: &mut Canvas) {
        use Control::*;
        let b = self.active_bar();
        let s = b.rail();
        let fg = rgb(TXT);
        let dim = rgb(MUTED);
        let p = u.p;
        u.button(Action::Rail(Style(true)), "Цельная", rect(416., 85., 134., 37.), b.unified);
        u.button(Action::Rail(Style(false)), "Островки", rect(555., 85., 134., 37.), !b.unified);
        u.text("Для выбранного пространства", rect(731., 85., 300., 37.), 14., dim, false);
        let stage = rect(25., 136., 1004., 113.);
        p.fill_gradient(stage, 18., &[(0., rgb(0x55434b)), (0.55, rgb(0x28272c)), (1., rgb(0x414a44))], true);
        let w = s.slot as f32;
        let g = s.gap as f32 + if b.unified { s.spread as f32 * 0.58 } else { 0. };
        let size = w * 5.;
        let center = 527.;
        let mid = center - size / 2.;
        let left = mid - g - 182.;
        let right = mid + size + g;
        let ink = rgb(s.marker.unwrap_or(0x63eed3));
        let shape = |r: Rect, rad: f32| {
            p.fill(r, rad, rgb(0x171519).alpha(0.22 + 0.006 * s.glass as f32));
            if let Some(c) = s.tint {
                p.fill(r, rad, rgb(c).alpha(s.strength as f32 / 100.));
            }
            if s.line > 0 {
                p.stroke(r, rad, s.line as f32, fg.alpha(0.24));
            }
        };
        if b.unified {
            shape(rect(left - 6., 152., right + 188. - left + 6., 54.), s.contour(21., 54.));
            if s.seam > 0 {
                for x in [mid - g / 2., right - g / 2.] {
                    p.fill(rect(x, 163., s.seam as f32, 32.), 0.5, fg.alpha(0.45));
                }
            }
        }
        for (x, width) in [(left, 182.), (mid, size), (right, 182.)] {
            let r = rect(x, 158., width, 42.);
            if !b.unified {
                shape(r, s.contour(21., 42.));
            } else if s.inner {
                p.fill(r, s.contour(17., 42.), rgb(0).alpha(0.22));
                p.stroke(r, s.contour(17., 42.), 0.8, fg.alpha(0.11));
            }
        }
        crate::setup::mark(p, rect(left + 17., 169., 20., 20.), u.accent);
        p.icon('\u{E721}', rect(left + 48., 158., 29., 42.), 15., fg);
        u.text("Поиск", rect(left + 80., 158., 89., 42.), 14., fg, false);
        for (j, ch) in ['\u{E8B7}', '\u{E774}', '\u{E790}', '\u{E7C3}', '\u{E713}'].into_iter().enumerate() {
            let x = mid + (j as f32 + 0.5) * w;
            p.icon(ch, rect(x - 18., 158., 36., 39.), b.icon_size.min(26.), if j == 1 { u.accent } else { fg });
            if j < 2 && s.indicator != 3 {
                let len = if s.indicator == 2 || (!b.unified && s.indicator == 0) { 17. } else { 5. };
                p.fill(rect(x - len / 2., 194., len, 3.), 1.5, ink);
            }
        }
        for (j, ch) in ['\u{E701}', '\u{E767}', '\u{E91C}'].into_iter().enumerate() {
            p.icon(ch, rect(right + 16. + j as f32 * 34., 157., 30., 44.), 17., fg);
        }
        u.text(&self.readings[1], rect(right + 122., 158., 56., 42.), 14., fg, true);
        u.text("Пример формы и интервалов  ·  порядок и состав меняются в Morph → Панель", rect(235., 212., 687., 26.), 13., dim, false);
        for (j, t) in ["Стандарт", "Компактно", "Мягкий контур"].into_iter().enumerate() {
            u.button(Action::Rail(Preset(j as u8)), t, rect(26. + j as f32 * 153., 263., 145., 35.), j == 0 && s == Rail::default());
        }
        u.box_at(rect(25., 311., 478., 289.), 17.);
        for (i, &v) in [s.radius, s.slot, s.gap, s.spread, s.glass, s.strength].iter().enumerate() {
            if !b.unified && i == 3 {
                continue;
            }
            let (label, lo, hi, _) = ROWS[i];
            let y = 320. + 46. * i as f32;
            u.text(label, rect(42., y, 154., 37.), 14., fg, false);
            u.hits.push((rect(199., y + 3., 134., 32.), Action::Rail(Drag(i))));
            let len = 134. * (v - lo) as f32 / (hi - lo) as f32;
            p.fill(rect(199., y + 17., 134., 4.), 2., fg.alpha(0.15));
            p.fill(rect(199., y + 17., len.max(0.1), 4.), 2., u.accent);
            p.circle(199. + len, y + 19., 4., u.accent);
            u.button(Action::Rail(Step(i, -1)), "−", rect(355., y + 2., 32., 33.), false);
            let val = match i {
                0 if v == 0 => "Авто".into(),
                3 => format!("{}%", v as f32 / 10.),
                4 | 5 => format!("{v}%"),
                _ => v.to_string(),
            };
            u.text(&val, rect(397., y, 55., 37.), 13., fg, true);
            u.button(Action::Rail(Step(i, 1)), "＋", rect(454., y + 2., 32., 33.), false);
        }
        u.box_at(rect(517., 263., 512., 337.), 17.);
        for (i, (title, color)) in [("Оттенок", s.tint), ("Индикатор", s.marker)].into_iter().enumerate() {
            let y = 278. + i as f32 * 49.;
            u.text(title, rect(536., y, 135., 36.), 15., fg, true);
            let label = color.map(|v| format!("#{v:06X}")).unwrap_or("Авто".into());
            u.button(Action::Rail(Color(i == 1)), &label, rect(682., y, 188., 36.), false);
            p.circle(706., y + 18., 9., rgb(color.unwrap_or(if i == 0 { 0x26252a } else { 0x63eed3 })));
            u.button(Action::Rail(Ink(i == 1, None)), "Сбросить", rect(881., y, 127., 36.), false);
        }
        for (i, label) in ["Штатно", "Точки", "Линии", "Скрыть"].iter().enumerate() {
            u.button(Action::Rail(Choice(i as u8)), label, rect(535. + i as f32 * 120., 381., 111., 34.), s.indicator == i as u8);
        }
        let weight = ["нет", "тонкая", "яркая"];
        for (i, (name, on)) in [
            ("Сегменты".to_string(), s.inner),
            ("Тень".into(), s.shadow),
            (format!("Рамка · {}", weight[s.line as usize]), s.line > 0),
            (format!("Разделитель · {}", weight[s.seam as usize]), s.seam > 0),
        ]
        .into_iter()
        .enumerate()
        {
            if !b.unified && matches!(i, 0 | 3) {
                continue;
            }
            u.button(Action::Rail(Toggle(i as u8)), &name, rect(535. + (i % 2) as f32 * 240., 433. + (i / 2) as f32 * 47., 231., 39.), on);
        }
        u.text("Изменения применятся после сохранения.", rect(537., 544., 467., 36.), 14., dim, false);
    }
}
