use serde_json::{json, Value};
use smooth_core::{config::Config, desktop::Desk, exchange::{layout, restore}};

fn backup() -> Value {
    let mut settings = serde_json::to_value(Config::default()).unwrap();
    let sections = settings.as_object_mut().unwrap();
    sections.remove("ai");
    sections.remove("feeds");
    let mut desk = Desk::default();
    desk.current().name = "Studio 123".into();
    json!({
        "version": 1, "personal": true,
        "note": "Личная копия: содержит локальные пути",
        "desk": desk, "settings": settings
    })
}

fn scheme() -> Value {
    json!({
        "format": "morph-space-layout", "version": 1,
        "groups": [{
            "monitor": 0, "position": [104, 116], "card": 7,
            "loose": false, "snap": false, "free": true,
            "sizes": [0, 0, 0, 0, 0], "tint": 0,
            "widget_size": [248, 124], "widget_color": null,
            "widget_opacity": 57, "slots": [], "canvas": null
        }]
    })
}

#[test]
fn personal_backup_round_trip_keeps_current_private_sections() {
    let mut current = Config::default();
    current.ai.sources.push("local-only".into());
    current.feeds.github = "current-account".into();
    current.keys.spaces = true;
    let doc = backup();
    let (desk, cfg) = restore(&serde_json::to_vec(&doc).unwrap(), &current).unwrap();
    assert_eq!(serde_json::to_value(desk).unwrap(), doc["desk"]);
    assert_eq!(cfg.ai.sources, current.ai.sources);
    assert_eq!(cfg.feeds.github, current.feeds.github);
    assert!(!cfg.keys.spaces);
}

#[test]
fn restore_rejects_bad_envelope_indices_and_size() {
    let current = Config::default();
    for (pointer, value) in [("/version", json!(2)), ("/personal", json!(false)), ("/desk/active", json!(9999)), ("/desk/modes", json!([]))] {
        let mut doc = backup();
        *doc.pointer_mut(pointer).unwrap() = value;
        assert!(restore(&serde_json::to_vec(&doc).unwrap(), &current).is_err(), "{pointer}");
    }
    let mut bytes = serde_json::to_vec(&backup()).unwrap();
    bytes.resize(4_000_001, b' ');
    assert!(restore(&bytes, &current).is_err());
}

#[test]
fn layout_preserves_real_timer_and_does_not_invent_targets() {
    let mode = layout(&serde_json::to_vec(&scheme()).unwrap(), "display").unwrap();
    assert_eq!(mode.groups.len(), 1);
    let g = &mode.groups[0];
    assert_eq!((g.card, g.x, g.y), (7, 104, 116));
    assert_eq!(g.monitor, "display");
    assert_eq!(g.widget_opacity, Some(57));
    assert!(g.items.is_empty() && g.note.is_empty());
}

#[test]
fn layout_image_keeps_only_geometry_and_no_local_file() {
    let mut doc = scheme();
    let group = &mut doc["groups"][0];
    group["card"] = json!(11);
    group["widget_size"] = Value::Null;
    group["canvas"] = json!({
        "width": 320, "height": 148, "radius": 24, "fill": 2433830, "opacity": 76,
        "layers": [{
            "source": "Image", "rect": [104, 16, 128, 96], "visible": true,
            "locked": false, "opacity": 57, "ink": 16777215, "font": 0, "size": 18, "align": 0
        }]
    });
    let mode = layout(&serde_json::to_vec(&doc).unwrap(), "display").unwrap();
    let layer = &mode.groups[0].active_design().unwrap().layers[0];
    assert_eq!(layer.source, smooth_core::design::Source::Image);
    assert_eq!((layer.x, layer.y, layer.w, layer.h, layer.opacity), (104, 16, 128, 96, 57));
    assert!(layer.file.is_none());
    doc["groups"][0]["canvas"]["layers"][0]["file"] = json!(r"\\server\share\pic.png");
    assert!(layout(&serde_json::to_vec(&doc).unwrap(), "display").is_err());
}

#[test]
fn layout_rejects_private_fields_bad_coordinates_and_oversize() {
    for (field, value) in [
        ("file", json!(r"C:\Pictures\private.png")),
        ("items", json!([r"\\server\share\file.lnk"])),
        ("text", json!("private")),
        ("position", json!([i64::MAX, 1])),
    ] {
        let mut doc = scheme();
        doc["groups"][0][field] = value;
        assert!(layout(&serde_json::to_vec(&doc).unwrap(), "display").is_err(), "{field}");
    }
    let mut bytes = serde_json::to_vec(&scheme()).unwrap();
    bytes.resize(4 * 1024 * 1024 + 1, b' ');
    assert!(layout(&bytes, "display").is_err());
}
