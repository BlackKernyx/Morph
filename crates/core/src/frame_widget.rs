//! Data-only adapter for a single Frame Rust element. No expression evaluation,
//! assets, scripts, external resources or automatic folder discovery.
use serde::Deserialize;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    name: String,
    category: String,
    size: [u16; 2],
    #[serde(default)]
    author: String,
    #[serde(default)]
    license: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    set: String,
    // One non-executable text-colour setting as in the documented clock.
    // The adapter checks references but lets the native card choose its style.
    #[serde(default)]
    settings: Vec<TextColour>,
    #[serde(default)]
    palettes: Vec<Palette>,
    elements: [Element; 1],
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TextColour {
    key: String,
    #[serde(rename = "type")]
    kind: String,
    label: String,
    default: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Palette {
    name: String,
    values: PaletteValues,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PaletteValues {
    text: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Element {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    source: String,
    #[serde(default)]
    x: u16,
    #[serde(default)]
    y: u16,
    #[serde(default)]
    w: u16,
    #[serde(default)]
    h: u16,
    size: Option<u16>,
    color: Option<String>,
    fit: Option<bool>,
    font: Option<String>,
    weight: Option<String>,
}
#[derive(Debug, PartialEq)]
pub struct Conversion {
    pub title: String,
    pub credit: String,
    pub card: u8,
    pub size: usize,
}
fn plain(s: &str) -> bool {
    s.chars().count() <= 96
        && !s.contains(['\\', '/', '<', '>', '{', '}', ':'])
        && !s.chars().any(|c| c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{2028}' | '\u{2029}'))
}
fn hex(s: &str) -> bool {
    s.strip_prefix('#').is_some_and(|v| matches!(v.len(), 6 | 8) && v.bytes().all(|c| c.is_ascii_hexdigit()))
}
fn text_colour(f: &File, e: &Element) -> bool {
    match f.settings.as_slice() {
        [] => f.palettes.is_empty() && e.color.as_deref().is_none_or(hex),
        [setting] => {
            e.kind == "text"
                && e.color.as_deref() == Some("{settings.text}")
                && setting.kind == "color"
                && setting.key == "text"
                && plain(&setting.label)
                && hex(&setting.default)
                && f.palettes.len() <= 8
                && f.palettes.iter().all(|p| plain(&p.name) && hex(&p.values.text))
        }
        _ => false,
    }
}
pub fn convert(data: &[u8]) -> Option<Conversion> {
    if data.len() > 16 * 1024 {
        return None;
    }
    // The preceding size check includes a UTF-8 BOM from Windows editors.
    let f: File = serde_json::from_slice(data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data)).ok()?;
    if f.name.trim().is_empty()
        || f.name.chars().count() > 40
        || ![&f.name, &f.author, &f.license, &f.description, &f.set].into_iter().all(|s| plain(s))
        || !f.size.iter().all(|x| (1..=2048).contains(x))
    {
        return None;
    }
    let e = &f.elements[0];
    if e.x as u32 + e.w as u32 > f.size[0] as u32
        || e.y as u32 + e.h as u32 > f.size[1] as u32
        || e.size.is_some_and(|n| !(1..=256).contains(&n))
        || !text_colour(&f, e)
        || e.font.as_deref().is_some_and(|name| name.trim().is_empty() || name.chars().count() > 64 || !name.chars().all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_')))
        || e.weight.as_deref().is_some_and(|w| !matches!(w, "thin" | "light" | "regular" | "medium" | "semibold" | "bold" | "black"))
        || e.kind != "text" && e.fit.is_some()
        || !matches!(e.kind.as_str(), "text" | "calendar") && (e.font.is_some() || e.weight.is_some() || e.size.is_some())
    {
        return None;
    }
    // The native template controls typography, colour, fit and layout.
    let card = match (f.category.as_str(), e.kind.as_str(), e.text.as_str(), e.source.as_str()) {
        ("clock", "text", "{time:HH:mm}", "") => 1,
        ("calendar", "calendar", "", "") => 5,
        ("system", "graph", "", "cpu.usage" | "memory.usage" | "gpu.usage") => 9,
        ("media", "text", "{media.title}", "") => 10,
        _ => return None,
    };
    Some(Conversion {
        title: f.name,
        credit: format!("Frame Rust · {} · {}", if f.author.is_empty() { "—" } else { &f.author }, if f.license.is_empty() { "—" } else { &f.license }),
        card,
        size: if f.size[0] > 270 {
            2
        } else if f.size[0] > 180 {
            1
        } else {
            0
        },
    })
}
#[test]
fn declarative_import() {
    let src = r##"{"name":"Time","category":"clock","size":[200,90],"author":"Demo","license":"CC0","elements":[{"type":"text","text":"{time:HH:mm}","color":"#FFFFFF"}]}"##;
    let info = convert(src.as_bytes()).unwrap();
    assert_eq!(info.card, 1);
    assert!(info.credit.contains("Demo · CC0"));
    for invalid in [
        src.replace("HH:mm", "code()"),
        src.replace("Time", "../file"),
        src.replace("CC0", "https://example.com"),
        src.replace("200,", "65535,"),
        src.replace("\"type\"", r#""script":"run","type""#),
        src.replace("#FFFFFF", "file.ttf"),
        src.repeat(200),
    ] {
        assert!(convert(invalid.as_bytes()).is_none());
    }
    for (k, t, b, expected) in [("calendar", "calendar", "", 5), ("system", "graph", r#","source":"cpu.usage""#, 9), ("media", "text", r#","text":"{media.title}""#, 10)] {
        let doc = format!(r#"{{"name":"Demo","category":"{k}","size":[180,90],"elements":[{{"type":"{t}"{b}}}]}}"#);
        assert_eq!(convert(doc.as_bytes()).unwrap().card, expected);
    }
}

#[test]
fn single_clock_with_checked_colour_reference() {
    let doc = r##"{
        "name":"Studio Test Clock", "category":"clock", "size":[224,96],
        "author":"Morph QA", "license":"CC0-1.0",
        "settings":[{"key":"text","type":"color","label":"Digits","default":"#ffaa90ff"}],
        "palettes":[{"name":"Pearl","values":{"text":"#f0e4da"}}],
        "elements":[{"type":"text","w":224,"h":96,"text":"{time:HH:mm}",
                      "font":"Segoe UI","weight":"semibold","size":52,"color":"{settings.text}","fit":true}]
    }"##;
    let item = convert(doc.as_bytes()).unwrap();
    assert_eq!((item.card, item.size), (1, 1));
    assert_eq!(item.credit, "Frame Rust · Morph QA · CC0-1.0");
    assert_eq!(convert(format!("\u{feff}{doc}").as_bytes()), Some(item));
    let mut palette_case: serde_json::Value = serde_json::from_str(doc).unwrap();
    let first = palette_case["palettes"][0].clone();
    palette_case["palettes"] = serde_json::Value::Array(vec![first.clone(); 8]);
    assert!(convert(&serde_json::to_vec(&palette_case).unwrap()).is_some());
    palette_case["palettes"].as_array_mut().unwrap().push(first);
    assert!(convert(&serde_json::to_vec(&palette_case).unwrap()).is_none());
    for invalid in [
        doc.replace("Segoe UI", "../asset.ttf"),
        doc.replace("Studio Test Clock", "X\u{202e}Y"),
        doc.replace("semibold", "{settings.weight}"),
        doc.replace("settings.text", "settings.size"),
        doc.replace("ffaa90ff", "ffaa90fg"),
        doc.replace("#f0e4da", "file:///demo"),
        doc.replace("Digits", "https://example.org"),
        doc.replace("Pearl", "\u{0000}"),
        doc.replace("224,\"h\"", "225,\"h\""),
        doc.replace("\"font\"", "\"action\":\"media.next\", \"font\""),
        doc.replace("\"name\":\"Studio", "\"fonts\":[\"Demo.ttf\"],\"name\":\"Studio"),
        doc.replace("\"type\":\"text\"", "\"type\":\"text\"},{\"type\":\"text\""),
        doc.replace("\"type\":\"text\"", "\"type\":\"text\",\"repeat\":{\"count\":32767}"),
        doc.replace("\"text\":\"#f0e4da\"", "\"text\":\"#f0e4da\",\"asset\":\"a.png\""),
    ] {
        assert!(convert(invalid.as_bytes()).is_none());
    }
}

#[test]
fn only_known_graph_sources() {
    for src in ["cpu.usage", "memory.usage", "gpu.usage", "{cpu.usage}", "network.down", "cpu.usage + 1"] {
        let data = format!(r##"{{"name":"Readout","category":"system","size":[268,88],"elements":[{{"type":"graph","source":"{src}","color":"#ffeda144"}}]}}"##);
        assert_eq!(convert(data.as_bytes()).map(|c| c.card), matches!(src, "cpu.usage" | "memory.usage" | "gpu.usage").then_some(9));
    }
}
