//! Shared by Studio, gallery and desktop. Coordinates are logical units in the card.
use super::*;
use smooth_core::design::*;
pub(super) fn picture(d: &Design) -> Option<Rc<Bitmap>> {
    let px = smooth_platform::image::local_preview(d.cover.as_deref()?)?;
    Some(Bitmap::new(px.w, px.h, px.bgra))
}
/// Picture layers by path; `None` marks a file that failed the local checks.
/// The same shape as the Studio cover cache, so one map can serve both.
pub(super) type Shots = std::collections::HashMap<String, Option<Rc<Bitmap>>>;
/// Every `Image` layer of a design, read from disk once per load, never per frame.
pub(super) fn warm_shots(shots: &mut Shots, d: &Design) {
    for l in d.layers.iter().filter(|l| l.source == Image) {
        if let Some(f) = &l.file {
            shots.entry(f.clone()).or_insert_with(|| shot(f));
        }
    }
}
/// The whole cache one desktop tile needs, read when the tile is rebuilt.
pub(super) fn shots_for(d: &Design) -> Shots {
    let mut shots = Shots::new();
    warm_shots(&mut shots, d);
    shots
}
/// A fresh verdict for one explicitly chosen file. `local_preview` keeps it to a
/// fixed drive without reparse or cloud attributes, at most 32 MB and 480 px.
pub(super) fn import_shot(shots: &mut Shots, path: &str) -> bool {
    let v = if path.chars().count() <= 260 { shot(path) } else { None };
    let ok = v.is_some();
    shots.insert(path.into(), v);
    ok
}
fn shot(path: &str) -> Option<Rc<Bitmap>> {
    smooth_platform::image::local_preview(path).map(|px| Bitmap::new(px.w, px.h, px.bgra))
}
pub(super) fn frame(d: &Design, area: smooth_core::Rect) -> (smooth_core::Rect, f32) {
    let s = (area.w / d.width as f32).min(area.h / d.height as f32);
    let (w, h) = (s * d.width as f32, s * d.height as f32);
    (rect(area.cx() - w / 2., area.cy() - h / 2., w, h), s)
}
/// The fit scale of `d` inside `area`, in per-mille of card logical units.
pub(super) fn fit_permille(d: &Design, area: smooth_core::Rect) -> u16 {
    ((area.w / d.width as f32).min(area.h / d.height as f32) * 1000.) as u16
}
/// The Live Canvas view: an absolute scale in per-mille, centered in `area`.
/// Callers derive it from the fit scale, so a card never leaves the stage.
pub(super) fn frame_scaled(d: &Design, area: smooth_core::Rect, permille: u16) -> (smooth_core::Rect, f32) {
    let s = permille as f32 / 1000.;
    let (w, h) = (s * d.width as f32, s * d.height as f32);
    (rect(area.cx() - w / 2., area.cy() - h / 2., w, h), s)
}
pub(super) fn bounds(v: &Part, r: smooth_core::Rect, s: f32) -> smooth_core::Rect {
    rect(r.x + v.x as f32 * s, r.y + v.y as f32 * s, v.w as f32 * s, v.h as f32 * s)
}
pub(super) fn draw(p: &Painter, d: &Design, area: smooth_core::Rect, live: &Live, image: Option<&Bitmap>) {
    let (r, s) = frame(d, area);
    paint_card(p, d, r, s, live, image, None)
}
/// The desktop form of `draw`, with the picture layers of the design.
pub(super) fn draw_shots(p: &Painter, d: &Design, area: smooth_core::Rect, live: &Live, image: Option<&Bitmap>, shots: &Shots) {
    let (r, s) = frame(d, area);
    paint_card(p, d, r, s, live, image, Some(shots))
}
/// Board variant of `draw` at the editor zoom instead of the fit scale.
pub(super) fn draw_scaled(p: &Painter, d: &Design, area: smooth_core::Rect, live: &Live, image: Option<&Bitmap>, shots: &Shots, permille: u16) {
    let (r, s) = frame_scaled(d, area, permille);
    paint_card(p, d, r, s, live, image, Some(shots))
}
fn paint_card(p: &Painter, d: &Design, r: smooth_core::Rect, s: f32, live: &Live, image: Option<&Bitmap>, shots: Option<&Shots>) {
    if !d.valid() {
        return;
    }
    let radius = (d.radius as f32 * s).min(r.h * 0.5);
    let a = d.opacity as f32 / 100.;
    if let Some(pic) = image {
        p.image(pic, r, radius, 1.)
    }
    p.fill_gradient(r, radius, &[(0., rgb(d.fill).mix(rgb(0xffffff), 0.08).alpha(a)), (1., rgb(d.fill).alpha(a))], true);
    p.stroke(r.inset(0.5, 0.5), radius, 1., rgb(0xffffff).alpha(0.21));
    for l in &d.layers {
        if !l.visible {
            continue;
        }
        let b = bounds(l, r, s);
        let c = rgb(l.ink).alpha(l.opacity as f32 / 100.);
        let text = match l.source {
            Shape => {
                p.fill(b, (b.h / 2.).min(radius), c);
                continue;
            }
            Graph | RamGraph | GpuGraph => {
                let index = match l.source {
                    RamGraph => 1,
                    GpuGraph => 2,
                    _ => 0,
                };
                if live.levels[index].is_some() && live.series[index].len() > 1 {
                    p.chart(b, &live.series[index], 1.75 * s, c, true);
                    continue;
                } else {
                    "—".to_owned()
                }
            }
            Dial => {
                let (x, y, rd) = (b.cx(), b.cy(), b.w.min(b.h) / 2. - 1.);
                for i in 0..60 {
                    let phi = i as f32 * std::f32::consts::TAU / 60.;
                    let big = i % 5 == 0;
                    p.circle(x + rd * 0.91 * phi.sin(), y - rd * 0.91 * phi.cos(), if big { 1.9 * s } else { 0.75 * s }, c)
                }
                for (f, len, t) in [(live.minute as f32 / 720., 0.49, 2.), (live.minute as f32 / 60., 0.75, 1.36)] {
                    let phi = f * std::f32::consts::TAU;
                    for i in 0..48 {
                        let a = rd * len * i as f32 / 48.;
                        p.circle(x + a * phi.sin(), y - a * phi.cos(), t * s, c)
                    }
                }
                p.circle(x, y, 3.5 * s, c);
                continue;
            }
            Image => {
                // Only the real pixels of a file that passed the local checks; a
                // missing picture draws nothing invented.
                if let Some(pic) = shots.and_then(|m| l.file.as_deref().and_then(|f| m.get(f).and_then(|v| v.as_deref()))) {
                    p.image(pic, b, (b.h / 2.).min(radius), l.opacity as f32 / 100.);
                }
                continue;
            }
            Text => l.text.clone(),
            Clock => live.time.clone(),
            Date => live.date.clone(),
            Song => live.song.as_ref().map_or_else(|| "Нет медиасеанса".into(), |t| t.0.clone()),
            Cpu | Ram | Gpu => {
                let i = match l.source {
                    Cpu => 0,
                    Ram => 1,
                    _ => 2,
                };
                format!("{}  {}", ["ЦП", "ОЗУ", "GPU"][i], live.levels[i].map_or_else(|| "—".into(), |n| format!("{:.0} %", n * 100.)))
            }
        };
        let (weight, family) = match l.font {
            1 => (700, None),
            2 => (500, Some("Consolas")),
            3 => (500, Some("Georgia")),
            _ => (500, None),
        };
        let mut size = (l.size as f32 * s).min(b.h * 0.82);
        if matches!(l.source, Clock | Date | Cpu | Ram | Gpu) {
            let text_width = p.measure(&text, size, weight);
            if text_width > b.w - 2. {
                size *= (b.w - 2.).max(1.) / text_width.max(1.)
            }
        }
        p.text_family(&text, b, TextStyle { size, weight, align: match l.align { 1 => Align::Center, 2 => Align::Right, _ => Align::Left }, color: c, wrap: false }, family);
    }
}
