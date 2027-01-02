//! A layout snapshot, not a local backup. Never serialize a Mode, Group,
//! Design or Part wholesale here: each can contain paths or private text.
//! «Импорт схемы» goes through smooth_core::exchange and lands in the draft
//! only, as a new space besides the existing ones.
use super::{backup::read_local_file, picker, Editor, Mode};
use serde_json::{json, Value};
use std::io::Write;
use std::path::PathBuf;

fn scheme_name(modes: &[Mode]) -> String {
    let mut name = "Схема".to_owned();
    for n in 2.. {
        if !modes.iter().any(|mode| mode.name == name) {
            break;
        }
        name = format!("Схема · {n}");
    }
    name
}

fn layout(mode: &Mode) -> Value {
    let mut monitors = Vec::new();
    let mut groups = Vec::new();
    for g in &mode.groups {
        let monitor = monitors.iter().position(|m| *m == g.monitor.as_str()).unwrap_or_else(|| {
            monitors.push(g.monitor.as_str());
            monitors.len() - 1
        });
        let spans: Vec<_> = g.items.iter().map(|p| mode.span(p)).collect();
        let canvas = g.active_design().map(|d| {
            let layers: Vec<_> = d.layers.iter().map(|l| json!({
                "source": l.source, "rect": [l.x, l.y, l.w, l.h],
                "visible": l.visible, "locked": l.lock, "opacity": l.opacity,
                "ink": l.ink, "font": l.font, "size": l.size, "align": l.align
            })).collect();
            json!({"width": d.width, "height": d.height, "radius": d.radius,
                "fill": d.fill, "opacity": d.opacity, "layers": layers})
        });
        groups.push(json!({
            "monitor": monitor, "position": [g.x, g.y], "card": g.card,
            "loose": g.loose, "snap": g.snap, "free": g.free, "sizes": g.sizes,
            "tint": g.tint, "widget_size": g.widget_size, "widget_color": g.widget_color,
            "widget_opacity": g.widget_opacity, "slots": spans, "canvas": canvas
        }));
    }
    json!({"format": "morph-space-layout", "version": 1, "groups": groups})
}

impl Editor {
    pub(super) fn import_scheme(&mut self, path: PathBuf) -> &'static str {
        if self.board.is_some() || self.field.is_some() || self.selected.is_some() {
            return "Сначала завершите текущее редактирование";
        }
        let bytes = match read_local_file(&path, 4 * 1024 * 1024) {
            Ok(bytes) => bytes,
            Err(e) => return e,
        };
        let mut mode = match smooth_core::exchange::layout(&bytes, &self.screen) {
            Ok(mode) => mode,
            Err(e) => return e,
        };
        mode.name = scheme_name(&self.d.modes);
        self.remember();
        self.d.modes.push(mode);
        self.d.active = self.d.modes.len() - 1;
        self.reset_selection();
        self.tpage = 0;
        self.copy_page = 0;
        self.tab = 0;
        "Схема добавлена в черновик без файлов и ярлыков. Нажмите «Сохранить» для применения."
    }

    pub(super) fn export_portable_space(&mut self) {
        let Some(path) = picker(self.h, true, false) else { return };
        let bytes = serde_json::to_vec_pretty(&layout(self.mode()));
        self.message = (match bytes {
            Ok(data) if data.len() <= 4 * 1024 * 1024 && path.extension().is_some_and(|s| s.eq_ignore_ascii_case("json")) => {
                match std::fs::File::create_new(&path) {
                    Ok(mut file) => {
                        if file.write_all(&data).and_then(|_| file.sync_all()).is_ok() {
                            "Схема сохранена без файлов, путей и личного текста"
                        } else {
                            drop(file);
                            let _ = std::fs::remove_file(&path);
                            "Ошибка записи схемы"
                        }
                    }
                    Err(_) => "Выберите новое имя файла в доступной папке",
                }
            }
            _ => "Нужен файл JSON, размер схемы — до 4 МБ",
        }).into();
    }
}

#[test]
fn imported_scheme_does_not_reuse_an_existing_name() {
    let mut desk = smooth_core::desktop::Desk::default();
    desk.modes[0].name = "Схема".into();
    assert_eq!(scheme_name(&desk.modes), "Схема · 2");
}

#[test]
fn layout_omits_local_references_and_private_content() {
    use smooth_core::{desktop::{Desk, Group}, design::{Design, Source}};
    let mut desk = Desk::default();
    let mode = desk.current();
    let private = r"C:\PRIVATE\card.png";
    let mut group = Group::new("PRIVATE".into(), 24, 96, "PRIVATE");
    group.note = "PRIVATE".into();
    group.items.push(private.into());
    group.card = 11;
    let mut design = Design::preset(1);
    design.cover = Some(private.into());
    design.layers[0].source = Source::Image;
    design.layers[0].file = Some(private.into());
    design.layers[1].text = "PRIVATE".into();
    group.design = Some(design);
    mode.groups = vec![group];
    let data = layout(mode);
    assert_eq!(data["groups"][0]["canvas"]["layers"][0]["source"], "Image");
    assert!(!data.to_string().contains("PRIVATE"));
}
