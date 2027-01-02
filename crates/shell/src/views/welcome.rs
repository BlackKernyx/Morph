//! The first run: three short questions and nothing else.
use crate::state::*;
use crate::ui::*;
use smooth_core::config::{Edge, Theme};
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub const SIZE: (f32, f32) = (520.0, 400.0);

pub fn draw(ui: &mut Ui, step: u8) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(34.0, 30.0);
    let mut foot = a.cut_bottom(40.0);
    for i in 0..3u8 {
        let on = i == step.min(2);
        ui.p.fill(rect(foot.x + i as f32 * 14.0 + if i > step { 14.0 } else { 0.0 }, foot.cy() - 3.5, if on { 21.0 } else { 7.0 }, 7.0), 3.5, if on { c.accent } else { c.track });
    }
    let next = foot.cut_right(140.0);
    match step {
        0 => {
            mark(ui, rect(a.x, a.y, 44.0, 44.0));
            a.cut_top(62.0);
            ui.text(&tr("This is {}").replace("{}", smooth_core::APP), a.cut_top(36.0), 26.0, 600, c.text);
            a.cut_top(6.0);
            let h = ui.para(
                duo(
                    "Разные пространства для работы и отдыха. Выбирайте ярлыки, собирайте карточки и переключайте весь рабочий стол.",
                    "Build separate work and leisure spaces with your own shortcuts and widgets.",
                ),
                a,
                14.0,
                c.dim,
            );
            a.cut_top(h + 20.0);
            for (gl, t) in [
                (g::KEYBOARD, tr("The Windows key opens Start and search")),
                (g::SHIELD, tr("No account, no tracking, everything stays on this PC")),
                (g::RESTART, tr("Quit at any time and your taskbar comes back")),
            ] {
                let mut r = a.cut_top(30.0);
                ui.p.icon(gl, r.cut_left(20.0), 15.0, c.accent);
                r.cut_left(12.0);
                ui.text(t, r, 13.5, 400, c.text);
            }
            ui.button(next, None, tr("Continue"), Kind::Primary, Act::Open(What::Welcome(1)));
        }
        1 => {
            head(ui, &mut a, tr("How should it look?"), tr("You can change all of this later in settings."));
            ui.text(tr("Theme"), a.cut_top(26.0), 12.5, 600, c.dim);
            let t = st.cfg.look.theme;
            let set = |t: Theme| Act::Set(Rc::new(move |c| c.look.theme = t));
            ui.segments(
                a.cut_top(42.0),
                &[(tr("Dark").into(), t == Theme::Dark, set(Theme::Dark)), (tr("Light").into(), t == Theme::Light, set(Theme::Light)), (tr("Like Windows").into(), t == Theme::Auto, set(Theme::Auto))],
            );
            a.cut_top(14.0);
            ui.text(tr("Place on the screen"), a.cut_top(26.0), 12.5, 600, c.dim);
            let e = st.cfg.bar.edge;
            let set = |e: Edge| Act::Set(Rc::new(move |c| c.bar.edge = e));
            ui.segments(a.cut_top(42.0), &[(tr("Bottom").into(), e == Edge::Bottom, set(Edge::Bottom)), (tr("Top").into(), e == Edge::Top, set(Edge::Top))]);
            ui.button(foot.cut_right(110.0).inset(6.0, 0.0), None, tr("Back"), Kind::Quiet, Act::Open(What::Welcome(0)));
            ui.button(next, None, tr("Continue"), Kind::Primary, Act::Open(What::Welcome(2)));
        }
        _ => {
            let choices = step.saturating_sub(2);
            head(ui, &mut a, duo("Выберите модули", "Choose your modules"), duo("Применим выбор только после нажатия «Начать».", "Changes apply only when you select Start."));
            for (bit, title, detail) in [
                (1, duo("Рабочий стол Morph", "Morph desktop"), duo("Пространства и виджеты вместо значков Windows", "Spaces and widgets replace desktop icons")),
                (2, duo("Панель задач Morph", "Morph taskbar"), duo("Рекомендуем заменить панель Windows до выхода", "Recommended · replaces Windows taskbar until exit")),
            ] {
                let r = a.cut_top(75.).inset(0., 4.);
                ui.card(r);
                ui.text(title, rect(r.x + 15., r.y + 9., r.w - 80., 22.), 15., 600, c.text);
                ui.text(detail, rect(r.x + 15., r.y + 32., r.w - 80., 23.), 12.5, 450, c.dim);
                ui.toggle(r, 16., 16., choices & bit != 0, title, Act::Open(What::Welcome(2 + (choices ^ bit))));
            }
            a.cut_top(8.);
            ui.para(
                if choices == 0 {
                    duo("Откроются настройки. Рабочий стол и панель Windows останутся на месте.", "Settings will open. Windows desktop and taskbar will stay in place.")
                } else {
                    duo("При выходе Morph вернёт штатный вид Windows. Файлы останутся на месте.", "Quitting Morph restores Windows. Files stay where they are.")
                },
                a,
                13.,
                c.dim,
            );
            ui.button(foot.cut_right(110.).inset(6., 0.), None, tr("Back"), Kind::Quiet, Act::Open(What::Welcome(1)));
            ui.button(next, None, tr("Start"), Kind::Primary, Act::FinishTour(choices));
        }
    }
}
fn head(ui: &mut Ui, a: &mut Rect, title: &str, sub: &str) {
    ui.text(title, a.cut_top(36.0), 24.0, 600, ui.c.text);
    ui.text(sub, a.cut_top(24.0), 13.5, 400, ui.c.dim);
    a.cut_top(18.0);
}
pub fn mark(ui: &Ui, r: Rect) {
    crate::setup::mark(ui.p, r, ui.c.accent);
}
