//! Documents the Studio may bring back from disk: a whole personal backup
//! (desk plus settings without secrets) and the portable «Схема пространства».
//! Both are checked in full before anything reaches the shell: bounds,
//! indices, counts, coordinates, colours, closed enums and `Design::valid`.
//! Nothing here opens a file, launches a target or talks to the network:
//! links stay inert data — drive paths, `morph-app:` identifiers and the two
//! shell folders the product pins — while shares, URLs and arbitrary shell
//! namespaces are dropped before the caller ever sees them.
use crate::config::{Bar, Config};
use crate::desktop::{Desk, Group, Mode};
use crate::design::{Design, Part, Source, Tap};
use serde::Deserialize;
use serde_json::Value;
use std::path::Path;

/// A personal copy is bounded exactly like the export in the shell.
const BACKUP_LIMIT: usize = 4_000_000;
/// A portable layout travels in the same 4 MiB envelope the shell writes.
const LAYOUT_LIMIT: usize = 4 * 1024 * 1024;
/// Finite ceilings for the collections a document may describe.
const MONITORS: u32 = 63;
const GROUPS: usize = 512;
const SLOTS: usize = 1024;
const ITEMS: usize = 4096;

const BAD_SIZE: &str = "Файл больше 4 МБ";
const NOT_BACKUP: &str = "Файл не похож на личную копию Morph";
const BAD_SECTIONS: &str = "В копии есть недопустимые разделы";
const BAD_BACKUP: &str = "Копия повреждена";
const NOT_SCHEME: &str = "Файл не похож на схему пространства";
const BAD_SCHEME: &str = "Схема повреждена";

/// The settings a personal copy may carry: never `ai` (accounts, numbers,
/// sources) and never `feeds` (personal addresses). Mirrors the export list.
const SECTIONS: [&str; 9] = ["general", "keys", "look", "bar", "home", "weather", "search", "alerts", "games"];

/// A screen-plausible coordinate: the renderer clamps anything into the
/// visible grid, so anything beyond a 16-bit range only signals a broken file.
fn coord(v: i64) -> bool {
    (-32_768..=32_767).contains(&v)
}

/// True when a string is unsafe as a reference: a UNC share (`\\server`), a
/// URL or any scheme-like prefix (`http:`, `ms-settings:`, `shell:`), or a
/// drive path smuggling a second colon (alternate streams). A single letter
/// before the one colon stays a local drive path, exactly the shape the
/// backup export insists on. Morph's own identifiers are carved back out by
/// `safe_ref`; this predicate alone knows nothing about them.
fn risky(text: &str) -> bool {
    let lower = text.trim().to_ascii_lowercase();
    if lower.starts_with("\\\\") || lower.starts_with("//") {
        return true;
    }
    let colons = lower.matches(':').count();
    if colons == 0 {
        return false;
    }
    let mut prefix = 0;
    for c in lower.chars() {
        if c == ':' {
            break;
        }
        prefix += 1;
    }
    match prefix {
        // A single letter before the one colon is a drive path; ":…" and
        // every longer scheme are never a local file.
        1 => !(colons == 1 && lower.starts_with(|c: char| c.is_ascii_alphabetic())),
        _ => true,
    }
}

/// The virtual link shapes a real Desk holds besides drive paths: Morph's
/// own `morph-app:` identifier, and exactly the two shell folders the product
/// pins — This PC and the Recycle Bin. Arbitrary shell namespaces, URLs and
/// shares stay refused.
fn virtual_link(text: &str) -> bool {
    let t = text.trim();
    if t.eq_ignore_ascii_case("::{20D04FE0-3AEA-1069-A2D8-08002B30309D}") || t.eq_ignore_ascii_case("::{645FF040-5081-101B-9F08-00AA002F954E}") {
        return true;
    }
    let Some(id) = t.strip_prefix("morph-app:") else {
        return false;
    };
    !id.is_empty() && id.chars().count() <= 256 && !id.contains(':') && !id.contains('\\') && !id.contains('/')
}

/// A reference string is kept when it is neither a share, a URL nor an
/// arbitrary scheme — Morph's own identifiers excepted.
fn safe_ref(text: &str) -> bool {
    !risky(text) || virtual_link(text)
}

/// A link worth keeping: an absolute drive path carrying nothing that
/// resolves off the machine, or one of Morph's own virtual identifiers.
/// Plain relative names never survive `Group::add`, so a real backup cannot
/// hold one.
fn safe_path(p: &Path) -> bool {
    let text = p.to_string_lossy();
    if p.is_absolute() {
        return !risky(&text);
    }
    virtual_link(&text)
}

/// The envelope of a personal backup. Unknown top-level keys are refused so
/// a renamed or hostile file never opens a side door.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Personal {
    version: u8,
    personal: bool,
    #[serde(default, rename = "note")]
    _note: String,
    desk: Desk,
    settings: Value,
}

/// Bring a whole space and its safe settings back. The desk keeps the user's
/// real links and identifiers; anything that would resolve over the network
/// is dropped in place. `ai` and `feeds` are never taken from the document:
/// they stay whatever the running copy has.
pub fn restore(bytes: &[u8], current: &Config) -> Result<(Desk, Config), &'static str> {
    if bytes.len() > BACKUP_LIMIT {
        return Err(BAD_SIZE);
    }
    let doc: Personal = serde_json::from_slice(bytes).map_err(|_| NOT_BACKUP)?;
    if doc.version != 1 || !doc.personal {
        return Err(NOT_BACKUP);
    }
    let mut desk = doc.desk;
    sanitize_desk(&mut desk)?;
    let map = doc.settings.as_object().ok_or(BAD_SECTIONS)?;
    if map.len() != SECTIONS.len() || map.keys().any(|k| !SECTIONS.contains(&k.as_str())) {
        return Err(BAD_SECTIONS);
    }
    let mut merged = current.clone();
    for (key, value) in map {
        if !value.is_object() {
            return Err(BAD_SECTIONS);
        }
        apply_section(&mut merged, key.as_str(), value)?;
    }
    merged.repair();
    Ok((desk, merged))
}

/// Replace one settings section from the document. The white list lives in
/// `SECTIONS`; reaching the last arm means a section the export never writes.
fn apply_section(cfg: &mut Config, key: &str, value: &Value) -> Result<(), &'static str> {
    match key {
        "general" => cfg.general = serde_json::from_value(value.clone()).map_err(|_| BAD_BACKUP)?,
        "keys" => cfg.keys = serde_json::from_value(value.clone()).map_err(|_| BAD_BACKUP)?,
        "look" => cfg.look = serde_json::from_value(value.clone()).map_err(|_| BAD_BACKUP)?,
        "bar" => {
            let mut b: Bar = serde_json::from_value(value.clone()).map_err(|_| BAD_BACKUP)?;
            sanitize_bar(&mut b)?;
            cfg.bar = b;
        }
        "home" => cfg.home = serde_json::from_value(value.clone()).map_err(|_| BAD_BACKUP)?,
        "weather" => cfg.weather = serde_json::from_value(value.clone()).map_err(|_| BAD_BACKUP)?,
        "search" => cfg.search = serde_json::from_value(value.clone()).map_err(|_| BAD_BACKUP)?,
        "alerts" => cfg.alerts = serde_json::from_value(value.clone()).map_err(|_| BAD_BACKUP)?,
        "games" => cfg.games = serde_json::from_value(value.clone()).map_err(|_| BAD_BACKUP)?,
        _ => return Err(BAD_SECTIONS),
    }
    Ok(())
}

/// Every structured thing a desk can embed must be well formed; references
/// are only screened, because a personal copy owns its local paths.
fn sanitize_desk(d: &mut Desk) -> Result<(), &'static str> {
    if d.modes.is_empty() || d.active >= d.modes.len() || d.modes.len() > GROUPS {
        return Err(BAD_BACKUP);
    }
    if let Some(t) = &d.theme {
        if !t.valid() {
            return Err(BAD_BACKUP);
        }
    }
    if d.templates.len() > GROUPS || d.templates.iter().any(|t| !t.valid()) {
        return Err(BAD_BACKUP);
    }
    if d.styles.values().any(|t| !t.valid()) || d.skins.values().any(|r| r.iter().any(|x| !x.valid())) {
        return Err(BAD_BACKUP);
    }
    d.library.retain(|p| safe_path(p));
    d.aliases.retain(|p, _| safe_path(p));
    d.custom_icons.retain(|p, v| safe_path(p) && safe_ref(v));
    d.textures.retain(|_, v| safe_ref(v));
    for t in &mut d.templates {
        sanitize_design(t);
    }
    for m in &mut d.modes {
        sanitize_mode(m)?;
    }
    Ok(())
}

fn sanitize_mode(m: &mut Mode) -> Result<(), &'static str> {
    if m.groups.len() > GROUPS || m.name.chars().count() > 256 || m.badge.chars().count() > 256 {
        return Err(BAD_BACKUP);
    }
    if let Some(t) = &m.theme {
        if !t.valid() {
            return Err(BAD_BACKUP);
        }
    }
    if let Some(b) = &mut m.bar {
        sanitize_bar(b)?;
    }
    if !safe_ref(&m.badge) {
        m.badge.clear();
    }
    if !safe_ref(&m.texture) {
        m.texture.clear();
    }
    // The per-item maps follow the product's own clamps on read (span, framing,
    // corners), so only their keys and raw colours need a decision here.
    m.tile_view.retain(|p, _| safe_path(p));
    m.tile_snap.retain(|p, _| safe_path(p));
    m.tile_color.retain(|p, v| safe_path(p) && *v <= 0xffffff);
    m.spans.retain(|p, _| safe_path(p));
    m.covers.retain(|p, v| safe_path(p) && safe_ref(v.as_str()));
    m.crop.retain(|p, _| safe_path(p));
    for g in &mut m.groups {
        sanitize_group(g)?;
    }
    Ok(())
}

fn sanitize_group(g: &mut Group) -> Result<(), &'static str> {
    if g.card > 11 || g.tint > 3 {
        return Err(BAD_BACKUP);
    }
    if !coord(i64::from(g.x)) || !coord(i64::from(g.y)) {
        return Err(BAD_BACKUP);
    }
    if g.sizes.iter().any(|&v| v > 999) {
        return Err(BAD_BACKUP);
    }
    if g.widget_size.is_some_and(|(w, h)| !(160..=480).contains(&w) || !(80..=300).contains(&h)) {
        return Err(BAD_BACKUP);
    }
    if g.widget_color.is_some_and(|c| c > 0xffffff) || g.widget_opacity.is_some_and(|o| o > 100) {
        return Err(BAD_BACKUP);
    }
    if g.items.len() > ITEMS || g.title.chars().count() > 256 || g.note.chars().count() > 4096 || g.monitor.chars().count() > 256 {
        return Err(BAD_BACKUP);
    }
    g.items.retain(|p| safe_path(p));
    if let Some(d) = &mut g.design {
        if !d.valid() {
            return Err(BAD_BACKUP);
        }
        sanitize_design(d);
    }
    Ok(())
}

/// A design is valid or the document is refused; the local image references
/// it may point at are only screened, since a missing file draws nothing.
fn sanitize_design(d: &mut Design) {
    if d.cover.as_ref().is_some_and(|c| !safe_ref(c)) {
        d.cover = None;
    }
    for l in &mut d.layers {
        if l.file.as_ref().is_some_and(|f| !safe_ref(f)) {
            l.file = None;
        }
    }
}

/// Bar geometry must be well formed; pin lists and icon paths that name
/// something off the machine are dropped in place.
fn sanitize_bar(b: &mut Bar) -> Result<(), &'static str> {
    if b.faces.iter().any(|r| !r.valid()) {
        return Err(BAD_BACKUP);
    }
    if let Some(pins) = &mut b.pins {
        pins.retain(|s| safe_ref(s));
    }
    if let Some(pins) = &mut b.start_pins {
        pins.retain(|s| safe_ref(s));
    }
    b.tray_pins.retain(|s| safe_ref(s));
    b.icons.retain(|_, v| safe_ref(v));
    Ok(())
}

/// The portable «Схема пространства»: geometry, widget kinds and Canvas
/// drawing only. Every nested structure refuses unknown fields, so a file
/// cannot smuggle in paths, private text or shortcuts the export leaves out.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Scheme {
    format: String,
    version: u8,
    groups: Vec<SchemeGroup>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SchemeGroup {
    monitor: u32,
    position: [i64; 2],
    card: u8,
    loose: bool,
    snap: Option<bool>,
    free: bool,
    sizes: [u16; 5],
    tint: u8,
    widget_size: Option<[u16; 2]>,
    widget_color: Option<u32>,
    widget_opacity: Option<u8>,
    slots: Vec<[u8; 2]>,
    canvas: Option<SchemeCanvas>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SchemeCanvas {
    width: i16,
    height: i16,
    radius: u8,
    fill: u32,
    opacity: u8,
    layers: Vec<SchemeLayer>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SchemeLayer {
    source: Source,
    rect: [i16; 4],
    visible: bool,
    locked: bool,
    opacity: u8,
    ink: u32,
    font: u8,
    size: u8,
    align: u8,
}

/// Rebuild a clean Mode from a portable layout on the monitor the caller
/// chose. The file names no monitor, no file and no text, so groups arrive
/// empty, Canvas designs keep only their geometry, and nothing is invented:
/// no paths, no shortcuts, no fabricated files. Empty groups survive.
pub fn layout(bytes: &[u8], monitor: &str) -> Result<Mode, &'static str> {
    if bytes.len() > LAYOUT_LIMIT {
        return Err(BAD_SIZE);
    }
    let doc: Scheme = serde_json::from_slice(bytes).map_err(|_| NOT_SCHEME)?;
    if doc.format != "morph-space-layout" || doc.version != 1 || doc.groups.len() > GROUPS {
        return Err(NOT_SCHEME);
    }
    let mut groups = Vec::with_capacity(doc.groups.len());
    for raw in &doc.groups {
        let [x, y] = raw.position;
        if !coord(x) || !coord(y) || raw.monitor > MONITORS || raw.card > 11 || raw.tint > 3 {
            return Err(BAD_SCHEME);
        }
        if raw.sizes.iter().any(|&v| v > 999) || raw.slots.len() > SLOTS || raw.slots.iter().any(|s| !(1..=6).contains(&s[0]) || !(1..=4).contains(&s[1])) {
            return Err(BAD_SCHEME);
        }
        if raw.widget_size.is_some_and(|[w, h]| !(160..=480).contains(&w) || !(80..=300).contains(&h)) {
            return Err(BAD_SCHEME);
        }
        if raw.widget_color.is_some_and(|c| c > 0xffffff) || raw.widget_opacity.is_some_and(|o| o > 100) {
            return Err(BAD_SCHEME);
        }
        // A suspended design belongs to a different card type, never to an
        // active Canvas. Do not construct a broken widget without a design.
        let design = match &raw.canvas {
            None if raw.card == 11 => return Err(BAD_SCHEME),
            None => None,
            Some(c) => {
                if raw.card != 11 || c.layers.len() > 12 {
                    return Err(BAD_SCHEME);
                }
                let layers = c.layers.iter().map(|l| Part {
                    source: l.source,
                    text: String::new(),
                    x: l.rect[0],
                    y: l.rect[1],
                    w: l.rect[2],
                    h: l.rect[3],
                    ink: l.ink,
                    size: l.size,
                    font: l.font,
                    opacity: l.opacity,
                    visible: l.visible,
                    lock: l.locked,
                    align: l.align,
                    name: None,
                    file: None,
                }).collect::<Vec<_>>();
                let d = Design {
                    title: "Мой виджет".into(),
                    width: c.width,
                    height: c.height,
                    radius: c.radius,
                    fill: c.fill,
                    opacity: c.opacity,
                    tap: Tap::None,
                    animate: false,
                    cover: None,
                    layers,
                };
                if !d.valid() || d.layers.iter().any(|l| i32::from(l.x) + i32::from(l.w) > i32::from(d.width)
                    || i32::from(l.y) + i32::from(l.h) > i32::from(d.height)) {
                    return Err(BAD_SCHEME);
                }
                Some(d)
            }
        };
        let mut g = Group::new(monitor.to_string(), x as i32, y as i32, "");
        g.card = raw.card;
        if raw.loose {
            if raw.card != 0 {
                return Err(BAD_SCHEME);
            }
            // A free shortcut has no meaning without its deliberately omitted target.
            continue;
        }
        g.keep = true;
        g.snap = raw.snap;
        g.free = raw.free;
        g.sizes = raw.sizes;
        g.tint = raw.tint;
        g.widget_size = raw.widget_size.map(|[w, h]| (w, h));
        g.widget_color = raw.widget_color;
        g.widget_opacity = raw.widget_opacity;
        g.design = design;
        groups.push(g);
    }
    Ok(Mode { name: "Схема".into(), groups, ..Mode::default() })
}
