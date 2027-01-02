//! All mutations are scoped to the draft. No file-system operations.
use crate::desktop::{Desk, Group, Theme};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StyleFile {
    pub version: u8,
    pub theme: Theme,
}
impl StyleFile {
    pub fn read(data: &[u8]) -> Option<Theme> {
        if data.len() > 4096 {
            return None;
        }
        let v: Self = serde_json::from_slice(data).ok()?;
        (v.version == 1 && v.theme.valid()).then_some(v.theme)
    }
    pub fn encode(theme: Theme) -> Option<Vec<u8>> {
        if !theme.valid() {
            return None;
        }
        serde_json::to_vec_pretty(&Self { version: 1, theme }).ok()
    }
}

/// V2 is a bounded appearance-only document. No archive extraction, external
/// references, image metadata, script expressions, profile names or shortcuts.
pub const PACK_LIMIT: usize = 2_600_000;
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Texture {
    width: u16,
    height: u16,
    pixels: Vec<u32>,
}
impl Texture {
    pub fn new(w: u32, h: u32, bgra: &[u8]) -> Option<Self> {
        if !(1..=480).contains(&w) || !(1..=480).contains(&h) || bgra.len() != w as usize * h as usize * 4 {
            return None;
        }
        let pixels = bgra.chunks_exact(4).map(|p| u32::from_le_bytes([p[0], p[1], p[2], p[3]])).collect();
        let t = Self { width: w as u16, height: h as u16, pixels };
        t.valid().then_some(t)
    }
    pub fn bgra(&self) -> (u32, u32, Vec<u8>) {
        (self.width as u32, self.height as u32, self.pixels.iter().flat_map(|p| p.to_le_bytes()).collect())
    }
    fn valid(&self) -> bool {
        (1..=480).contains(&self.width)
            && (1..=480).contains(&self.height)
            && self.pixels.len() == self.width as usize * self.height as usize
            && self.pixels.iter().all(|p| {
                let [b, g, r, a] = p.to_le_bytes();
                b <= a && g <= a && r <= a
            })
    }
    pub fn encode(&self) -> Option<Vec<u8>> {
        self.valid().then(|| serde_json::to_vec(self).ok())?
    }
    pub fn read(data: &[u8]) -> Option<Self> {
        if data.len() > PACK_LIMIT {
            return None;
        }
        let t: Self = serde_json::from_slice(data).ok()?;
        t.valid().then_some(t)
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StylePack {
    version: u8,
    pub theme: Theme,
    pub panels: [crate::config::Rail; 2],
    pub background: Option<Texture>,
}
impl StylePack {
    fn valid(&self) -> bool {
        self.version == 2 && self.theme.valid() && self.panels.iter().all(|s| s.valid()) && self.background.as_ref().is_none_or(Texture::valid)
    }
    pub fn read(data: &[u8]) -> Option<Self> {
        if data.len() > PACK_LIMIT {
            return None;
        }
        let v: Self = serde_json::from_slice(data).ok()?;
        v.valid().then_some(v)
    }
    pub fn encode(theme: Theme, panels: [crate::config::Rail; 2], background: Option<Texture>) -> Option<Vec<u8>> {
        let v = Self { version: 2, theme, panels, background };
        if !v.valid() {
            return None;
        }
        serde_json::to_vec(&v).ok().filter(|d| d.len() <= PACK_LIMIT)
    }
}
#[test]
fn portable_graphite_and_pixels_round_trip_without_paths() {
    let t = Theme::from_cfg(&crate::config::Config::default().search);
    let px = [0, 10, 20, 255, 80, 10, 0, 128];
    let image = Texture::new(2, 1, &px).unwrap();
    let mut panels = [crate::config::Rail::default(); 2];
    panels[1].gap = 13;
    let bytes = StylePack::encode(t, panels, Some(image)).unwrap();
    let p = StylePack::read(&bytes).unwrap();
    assert_eq!(p.panels, panels);
    assert_eq!(p.background.unwrap().bgra().2, px);
    assert_eq!(StyleFile::read(&StyleFile::encode(t).unwrap()), Some(t));
    let mut j: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    j["background"]["path"] = "../x.exe".into();
    assert!(StylePack::read(&serde_json::to_vec(&j).unwrap()).is_none());
    j["background"] = serde_json::Value::Null;
    j["panels"][0]["gap"] = 255.into();
    assert!(StylePack::read(&serde_json::to_vec(&j).unwrap()).is_none());
    assert!(Texture::new(0, 1, &[]).is_none());
    assert!(Texture::new(1, 1, &[255, 255, 255, 0]).is_none());
    assert!(StylePack::read(&vec![0; PACK_LIMIT + 1]).is_none());
}
#[test]
fn largest_portable_image_is_bounded() {
    let t = Theme::from_cfg(&crate::config::Config::default().search);
    let tx = Texture::new(480, 480, &vec![255; 480 * 480 * 4]).unwrap();
    let blob = StylePack::encode(t, Default::default(), Some(tx)).unwrap();
    assert!(blob.len() <= PACK_LIMIT);
    assert!(StylePack::read(&blob).is_some());
}
impl Desk {
    pub fn contains_link(&self, index: usize, p: &Path) -> bool {
        self.modes.get(index).is_some_and(|m| m.groups.iter().any(|g| g.items.iter().any(|v| v == p)))
    }
    pub fn visible_link(&mut self, index: usize, p: &Path, screen: &str, on: bool, dest: Option<usize>) {
        if self.contains_link(index, p) == on {
            return;
        }
        let Some(m) = self.modes.get_mut(index) else { return };
        self.library.insert(p.to_owned());
        if on {
            if let Some(g) = dest.and_then(|i| m.groups.get_mut(i)).filter(|g| !g.loose && g.card == 0) {
                g.items.push(p.to_owned());
            } else {
                m.groups.push(Group::tile(screen.to_string(), (8, 80), p.to_owned()))
            }
        } else {
            for g in &mut m.groups {
                g.items.retain(|v| v != p)
            }
            m.groups.retain(|g| !g.loose || !g.items.is_empty())
        }
    }
}
pub fn reorder(keys: &mut Vec<u8>, a: u8, b: u8) {
    if let (Some(i), Some(j)) = (keys.iter().position(|k| *k == a), keys.iter().position(|k| *k == b)) {
        keys.remove(i);
        keys.insert(j, a);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sharing() {
        let mut d = Desk::default();
        let a = Path::new("A.lnk");
        let b = Path::new("B.lnk");
        d.visible_link(0, a, "L", true, None);
        d.visible_link(1, a, "R", true, None);
        d.visible_link(0, b, "L", true, None);
        assert!(d.contains_link(0, a) && d.contains_link(1, a) && !d.contains_link(1, b));
        d.visible_link(0, a, "L", false, None);
        let d: Desk = serde_json::from_slice(&serde_json::to_vec(&d).unwrap()).unwrap();
        assert!(!d.contains_link(0, a) && d.contains_link(0, b) && d.contains_link(1, a) && d.library.contains(a));
    }
    #[test]
    fn theme_is_data_only() {
        let t = Theme::from_cfg(&crate::config::Config::parse("").search);
        let data = StyleFile::encode(t).unwrap();
        assert_eq!(StyleFile::read(&data), Some(t));
        let mut v: serde_json::Value = serde_json::from_slice(&data).unwrap();
        for key in ["path", "script", "url", "profile"] {
            v["theme"][key] = "example".into();
            assert!(StyleFile::read(&serde_json::to_vec(&v).unwrap()).is_none());
            v["theme"].as_object_mut().unwrap().remove(key);
        }
        v["version"] = 2.into();
        assert!(StyleFile::read(&serde_json::to_vec(&v).unwrap()).is_none());
        assert!(StyleFile::read(&[0; 4097]).is_none());
    }
    #[test]
    fn move_by_key() {
        let mut keys = vec![6, 1, 4, 0, 2, 5, 3];
        reorder(&mut keys, 4, 5);
        assert_eq!(keys, [6, 1, 0, 2, 5, 4, 3]);
        reorder(&mut keys, 4, 6);
        assert_eq!(keys, [4, 6, 1, 0, 2, 5, 3]);
        reorder(&mut keys, 8, 3);
        assert_eq!(keys.len(), 7);
    }
}

/// Onboarding pages 2 to 5 are the four possible draft selections.
/// Changes are committed once, only after the final button.
pub fn finish_tour(c: &mut crate::config::Config, choices: u8) {
    c.general.panel = choices & 2 != 0;
    c.general.replace_taskbar = c.general.panel;
    c.search.desktop = choices & 1 != 0;
    c.search.hide_icons = c.search.desktop;
    c.general.welcomed = true;
}

#[test]
fn tour_modules_are_independent_after_restart() {
    for n in 0..4 {
        let mut c = crate::config::Config::parse("");
        finish_tour(&mut c, n);
        let cfg = crate::config::Config::parse(&toml::to_string(&c).unwrap());
        assert!(cfg.general.welcomed);
        assert_eq!((cfg.general.panel, cfg.general.replace_taskbar), (n & 2 != 0, n & 2 != 0));
        assert_eq!((cfg.search.desktop, cfg.search.hide_icons), (n & 1 != 0, n & 1 != 0));
    }
}

pub fn category(path: &Path, folder: bool) -> usize {
    if folder {
        return 1;
    }
    let ext = path.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
    match ext.as_str() {
        "lnk" | "url" | "appref-ms" | "exe" | "com" | "msi" | "cmd" | "bat" => 2,
        "txt" | "log" | "pdf" | "md" | "rtf" | "doc" | "docx" | "odt" | "xls" | "xlsx" | "ppt" | "pptx" | "csv" | "ods" | "epub" => 3,
        "bmp" | "webp" | "jpg" | "jpeg" | "png" | "gif" | "ico" | "heic" | "avif" | "svg" | "tif" | "tiff" => 4,
        _ => 5,
    }
}
#[test]
fn desktop_filters_respect_folder_and_case() {
    for (s, dir, n) in [("A.lnk", false, 2), ("photo.PNG", false, 4), ("a.pdf", true, 1), ("audio.ogg", false, 5), ("readme.Txt", false, 3), ("A.url", false, 2)] {
        assert_eq!(category(Path::new(s), dir), n);
    }
}

impl Desk {
    pub fn place_link(&mut self, p: &Path, screen: &str, x: i32, y: i32) {
        self.visible_link(self.active, p, screen, false, None);
        self.visible_link(self.active, p, screen, true, None);
        if let Some(g) = self.current().groups.last_mut() {
            g.x = x;
            g.y = y;
            g.free = true;
        }
    }
    pub fn name_used(&self, v: &str, create: bool) -> bool {
        self.modes.iter().enumerate().any(|(j, m)| (create || j != self.active) && m.name.to_lowercase() == v.trim().to_lowercase())
    }
}
#[test]
fn place_link_in_two_spaces() {
    let mut d = Desk::default();
    let p = Path::new("morph-app:demo");
    d.place_link(p, "Left", 80, 120);
    d.active = 1;
    d.place_link(p, "Right", 600, 310);
    d.place_link(p, "Left", 110, 258);
    assert!(!d.name_used(" Игры ", false));
    assert!(d.name_used("Игры", true));
    assert!(d.name_used("РАЗРАБОТКА", false));
    let mut n: Desk = serde_json::from_slice(&serde_json::to_vec(&d).unwrap()).unwrap();
    assert_eq!(n.current().groups.len(), 1);
    assert_eq!(n.current().groups[0].y, 258);
    n.visible_link(1, p, "Left", false, None);
    assert_eq!(n.modes[0].groups[0].x, 80);
    assert!(n.library.contains(p))
}

// Conversion keeps hue separate from the quantized RGB colour, so dragging
// away from white or black doesn't unexpectedly jump to red.
#[derive(Clone, Copy, Debug)]
pub struct Spectrum {
    pub h: f32,
    pub s: f32,
    pub v: f32,
}
impl Spectrum {
    pub fn from_rgb(value: u32) -> Self {
        let c = crate::color::rgb(value);
        let v = c.r.max(c.g).max(c.b);
        Self { h: c.hsl().0 / 360., s: if v == 0. { 0. } else { 1. - c.r.min(c.g).min(c.b) / v }, v }
    }
    pub fn rgb(self) -> u32 {
        let shade = crate::color::Color::from_hsl(self.h * 360., 1., 0.5);
        let channel = |c: f32| ((1. - (1. - c) * self.s) * self.v * 255.).round().clamp(0., 255.) as u32;
        channel(shade.r) << 16 | channel(shade.g) << 8 | channel(shade.b)
    }
}

/// HEX or an unsigned decimal channel. Never silently wrap malformed input.
pub fn set_component(value: u32, index: usize, digits: &str) -> Option<u32> {
    if index == 0 {
        let hex = digits.strip_prefix('#').unwrap_or(digits);
        return (hex.len() == 6 && hex.bytes().all(|c| c.is_ascii_hexdigit())).then(|| u32::from_str_radix(hex, 16).ok()).flatten();
    }
    if index > 3 || digits.len() > 3 || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let byte = digits.parse::<u8>().ok()?;
    let shift = (3 - index) * 8;
    Some((value & !(255 << shift)) | ((byte as u32) << shift))
}

#[test]
fn palette_persists_custom_colors_and_reads_legacy_themes() {
    let base = Theme::from_cfg(&crate::config::Config::parse("").search);
    let old = StyleFile::encode(base).unwrap();
    assert!(!std::str::from_utf8(&old).unwrap().contains("studio_rgb"));
    assert_eq!(StyleFile::read(&old).unwrap().studio_accent(), 0xffab90);
    let a = set_component(0, 0, "#F08F76").unwrap();
    let b = set_component(0x212122, 2, "38").unwrap();
    assert_eq!(b, 0x212622);
    let t = Theme { surface: Some(b), backing: Some(0x703722), ink: Some(0xfaf8f3), studio_rgb: Some(a), accent: a, ..base };
    assert_eq!(StyleFile::read(&StyleFile::encode(t).unwrap()), Some(t));
    assert!(StyleFile::encode(Theme { ink: Some(0x1000000), ..t }).is_none());
    for v in ["#ff00", "0000000", "+22222", "0xFF77", "１２３"] {
        assert_eq!(set_component(0, 0, v), None);
    }
    for v in ["256", "+1", "33%", "1.2", "-1", ""] {
        assert_eq!(set_component(0, 2, v), None);
    }
    for i in (0..=0xffffff).step_by(863) {
        assert_eq!(Spectrum::from_rgb(i).rgb(), i);
    }
    assert_eq!(Spectrum { h: 0.5, s: 1., v: 1. }.rgb(), 0x00ffff);
    assert_eq!(Spectrum { h: 1., s: 1., v: 1. }.rgb(), 0xff0000);
}

/// Convert a position on the scroll track to a first visible row.
pub fn scroll_row(total: usize, visible: usize, fraction: f32) -> usize {
    ((total.saturating_sub(visible) as f32) * fraction.clamp(0., 1.)).round() as usize
}

#[test]
fn extended_catalog() {
    assert_eq!(scroll_row(124, 7, 1.), 117);
    assert_eq!(scroll_row(124, 7, -0.5), 0);
    assert_eq!(scroll_row(1, 7, 1.), 0);
    assert_eq!(scroll_row(124, 7, 0.5), 59);
    let mut d = Desk::default();
    let path = Path::new("Original.lnk");
    d.aliases.insert(path.to_owned(), "Custom name".into());
    d.custom_icons.insert(path.to_owned(), "picture.png".into());
    for i in 0..2 {
        d.visible_link(i, path, "left", true, None)
    }
    d.visible_link(0, path, "left", false, None);
    let mut d: Desk = serde_json::from_slice(&serde_json::to_vec(&d).unwrap()).unwrap();
    assert_eq!(d.aliases[path], "Custom name");
    assert_eq!(d.custom_icons[path], "picture.png");
    assert!(d.contains_link(1, path) && !d.contains_link(0, path));
    d.aliases.remove(path);
    assert!(d.contains_link(1, path));
}

pub type Picks = std::collections::BTreeSet<std::path::PathBuf>;
impl Desk {
    pub fn assigned(&self, n: usize, paths: &Picks) -> usize {
        paths.iter().filter(|p| self.contains_link(n, p)).count()
    }
    pub fn assign(&mut self, n: usize, paths: &Picks, screen: &str) {
        let add = self.assigned(n, paths) < paths.len();
        for p in paths {
            self.visible_link(n, p, screen, add, None);
        }
    }
}
#[test]
fn batch_visibility_does_not_move_links() {
    let mut d = Desk::default();
    let p = Path::new("A.lnk");
    let b = Path::new("B.docx");
    let picks = Picks::from([p.into(), b.into()]);
    d.place_link(p, "L", 240, 310);
    d.active = 1;
    d.place_link(p, "R", 45, 92);
    assert_eq!(d.assigned(0, &picks), 1);
    d.assign(0, &picks, "R");
    assert_eq!(d.assigned(0, &picks), 2);
    assert_eq!(d.modes[0].groups[0].x, 240);
    let mut d: Desk = serde_json::from_slice(&serde_json::to_vec(&d).unwrap()).unwrap();
    d.assign(0, &picks, "R");
    assert_eq!(d.assigned(0, &picks), 0);
    assert_eq!(d.modes[1].groups[0].x, 45);
    assert!(d.library.contains(b));
}
#[derive(Clone, Copy, PartialEq)]
pub struct Modules(pub [bool; 10]);
impl Modules {
    pub fn read(c: &crate::config::Config) -> Self {
        let g = &c.general;
        Self([g.panel && g.replace_taskbar, c.search.desktop, g.cards, g.launcher, g.quick, g.alt_tab, c.home.notifications, g.win_key, g.media_keys, c.games.step_aside])
    }
    pub fn apply(self, before: Self, c: &mut crate::config::Config) {
        for (i, on) in self.0.into_iter().enumerate() {
            if before.0[i] == on {
                continue;
            }
            match i {
                0 => {
                    c.general.panel = on;
                    c.general.replace_taskbar = on;
                }
                1 => {
                    c.search.desktop = on;
                    c.search.hide_icons = on;
                }
                2 => c.general.cards = on,
                3 => c.general.launcher = on,
                4 => c.general.quick = on,
                5 => c.general.alt_tab = on,
                6 => c.home.notifications = on,
                7 => c.general.win_key = on,
                8 => c.general.media_keys = on,
                _ => c.games.step_aside = on,
            }
        }
    }
}
#[test]
fn only_selected_module_changes() {
    let mut c = crate::config::Config::default();
    finish_tour(&mut c, 3);
    let a = Modules::read(&c);
    let mut b = a;
    b.0[0] = false;
    c.general.quick = !a.0[4];
    b.apply(a, &mut c);
    let c = crate::config::Config::parse(&toml::to_string(&c).unwrap());
    assert!(!c.general.panel && !c.general.replace_taskbar && c.search.desktop && c.search.hide_icons);
    assert_eq!(c.general.quick, !a.0[4]);
}

#[test]
fn studio_toggle_cycles_persist_all_four_shell_combinations() {
    use crate::config::Config;
    for initial in 0..4 {
        let mut c = Config::default();
        finish_tour(&mut c, initial);
        // From 11 (panel, desktop), repeat the two Studio acceptance paths:
        // 11 → 01 → 11 and 11 → 10 → 00 → 10 → 11, then the mixed cycle.
        for i in [0, 0, 1, 0, 0, 1, 1, 1, 0, 1, 0, 1, 0, 0] {
            let before = Modules::read(&c);
            let mut target = before;
            target.0[i] ^= true;
            target.apply(before, &mut c);
            c.repair();
            c = Config::parse(&toml::to_string(&c).unwrap());
            assert_eq!(Modules::read(&c).0, target.0);
            assert_eq!((c.general.panel, c.search.desktop), (target.0[0], target.0[1]));
            assert_eq!(c.search.desktop, c.search.hide_icons);
            assert_eq!(c.general.panel, c.general.replace_taskbar);
        }
    }
}
