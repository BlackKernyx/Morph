//! Morph desktop. Never move or delete a target on disk.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Group {
    #[serde(default)]
    pub design: Option<crate::design::Design>,
    #[serde(default)]
    pub free: bool,
    /// Per-widget grid override. None inherits the space setting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snap: Option<bool>,
    #[serde(default)]
    pub tint: u8,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub sizes: [u16; 5],
    /// Custom size for a built-in widget. Canvas widgets keep their size in Design.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub widget_size: Option<(u16, u16)>,
    /// Custom colour/opacity for a built-in widget, isolated from Canvas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub widget_color: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub widget_opacity: Option<u8>,
    #[serde(default)]
    pub card: u8,
    #[serde(default)]
    pub keep: bool,
    #[serde(default)]
    pub loose: bool,
    pub monitor: String,
    pub x: i32,
    pub y: i32,
    pub title: String,
    pub items: Vec<PathBuf>,
}
impl Group {
    /// Switching a Canvas widget to a built-in type keeps the drawing available
    /// to switch back, but it no longer owns the layout or click action.
    pub fn active_design(&self) -> Option<&crate::design::Design> {
        self.design.as_ref().filter(|v| self.card == 11 && v.valid())
    }
    pub fn snap_enabled(&self, inherited: bool) -> bool {
        self.snap.unwrap_or(inherited)
    }
    /// Size shown in the custom-size editor before any custom override.
    pub fn widget_dimensions(&self) -> (u16, u16) {
        if let Some(d) = self.active_design() {
            return (d.width as u16, d.height as u16);
        }
        if let Some((w, h)) = self.widget_size {
            return (w, h);
        }
        match self.sizes[1] {
            0..=60 => (196, 124),
            61..=90 => (248, 124),
            _ => (360, 164),
        }
    }
    /// Resize either widget kind from the context menu: active Canvas widgets
    /// scale their layers; built-in widgets store dimensions and leave any
    /// suspended Canvas design untouched.
    pub fn resize_widget_size(&mut self, width: i32, height: i32) -> bool {
        if self.active_design().is_some() {
            self.widget_size = None;
            return self.resize_canvas(width, height);
        }
        if self.card == 0 || self.card == 11 {
            return false;
        }
        self.widget_size = Some((width.clamp(160, 480) as u16, height.clamp(80, 300) as u16));
        true
    }
    /// Resize an active Canvas widget, scaling its current layers. Built-in
    /// widgets return false and keep any suspended Canvas design untouched.
    pub fn resize_canvas(&mut self, width: i32, height: i32) -> bool {
        if self.active_design().is_none() {
            return false;
        }
        let w = width.clamp(160, 480) as i16;
        let h = height.clamp(80, 300) as i16;
        let Some(d) = self.design.as_mut() else { return false };
        let (ow, oh) = (d.width.max(1), d.height.max(1));
        for l in &mut d.layers {
            l.x = (i32::from(l.x) * i32::from(w) / i32::from(ow)) as i16;
            l.y = (i32::from(l.y) * i32::from(h) / i32::from(oh)) as i16;
            l.w = (i32::from(l.w) * i32::from(w) / i32::from(ow)) as i16;
            l.h = (i32::from(l.h) * i32::from(h) / i32::from(oh)) as i16;
        }
        d.resize(w, h);
        true
    }
    fn free_layout(&self) -> bool {
        match self.snap {
            Some(true) => false,
            Some(false) => true,
            None => self.free,
        }
    }
    pub fn position(&self, grid: Grid, slot: usize) -> (i32, i32) {
        if !self.free_layout() {
            return grid.origin(slot);
        }
        let (w, h, _) = self.metrics(grid).area;
        (self.x.clamp(8, (grid.cols * grid.cell_w - w - 8).max(8)), self.y.clamp(74, (74 + grid.rows * grid.cell_h - h - 8).max(74)))
    }
    pub fn metrics(&self, grid: Grid) -> Metrics {
        if let Some(d) = self.active_design() {
            let r = 1f32.min((grid.cell_w - 20) as f32 / d.width as f32).min((grid.cell_h - 16) as f32 / d.height as f32);
            return Metrics { area: ((d.width as f32 * r) as i32, (d.height as f32 * r) as i32, 1), capacity: 1, side: 58, icon: 38, pitch: 90 };
        }
        if self.card > 0 {
            if let Some((w, h)) = self.widget_size {
                let (w, h) = (i32::from(w), i32::from(h));
                let r = 1f32.min((grid.cell_w - 20) as f32 / w as f32).min((grid.cell_h - 16) as f32 / h as f32);
                return Metrics { area: ((w as f32 * r) as i32, (h as f32 * r) as i32, 1), capacity: 1, side: 58, icon: 38, pitch: 90 };
            }
            return Metrics {
                area: (
                    (grid.cell_w - 20).min(match self.sizes[1] {
                        0..=60 => 196,
                        61..=90 => 248,
                        _ => 360,
                    }),
                    if self.sizes[1] > 90 { 164 } else { 124 },
                    1,
                ),
                capacity: 1,
                side: 58,
                icon: 38,
                pitch: 90,
            };
        }
        if self.sizes[1] == 0 {
            return Metrics { area: grid.zone(self.items.len()), capacity: grid.capacity(), side: 58, icon: 38, pitch: 90 };
        }
        let [i, s, g, c, r] = self.sizes.map(i32::from);
        let gap = g.clamp(2, 24);
        let side = s.clamp(44, 128).min((grid.cell_h - 86 - gap).max(44));
        let icon = i.clamp(24, side - 4);
        let pitch = side + 26 + gap;
        let cols = c.clamp(1, 6).min(((grid.cell_w - 32) / (side + gap)).max(1));
        let rows = r.clamp(1, 4).min(((grid.cell_h - 60) / pitch).max(1));
        Metrics { area: ((cols * (side + gap) + 12).max(158).min(grid.cell_w - 20), rows * pitch + 48, cols), capacity: (rows * cols) as usize, side, icon, pitch }
    }
    pub fn new(monitor: String, x: i32, y: i32, title: &str) -> Self {
        Self { design: None, free: false, snap: None, tint: 0, note: String::new(), sizes: [0; 5], widget_size: None, widget_color: None, widget_opacity: None, card: 0, keep: false, loose: false, monitor, x, y, title: title.into(), items: vec![] }
    }
    pub fn add(&mut self, items: Vec<PathBuf>) {
        for p in items {
            if p.is_absolute() && !self.items.contains(&p) {
                self.items.push(p)
            }
        }
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Mode {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub badge: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub texture: String,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub tile_view: std::collections::BTreeMap<PathBuf, [u8; 4]>,
    /// Missing entries inherit the space's grid and glass. Keep path keys across drags.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub tile_snap: std::collections::BTreeMap<PathBuf, bool>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub tile_color: std::collections::BTreeMap<PathBuf, u32>,
    #[serde(default)]
    pub theme: Option<Theme>,
    #[serde(default)]
    pub bar: Option<crate::config::Bar>,
    #[serde(default)]
    pub spans: std::collections::BTreeMap<PathBuf, [u8; 2]>,
    #[serde(default)]
    pub covers: std::collections::BTreeMap<PathBuf, String>,
    /// Alignment of scaled cover overflow, in percentages. Absent means centered.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub crop: std::collections::BTreeMap<PathBuf, [u8; 2]>,
    pub name: String,
    pub groups: Vec<Group>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Desk {
    /// Local presentation only. Never written into a shortcut or an exported theme.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub aliases: std::collections::BTreeMap<PathBuf, String>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub custom_icons: std::collections::BTreeMap<PathBuf, String>,
    #[serde(default)]
    pub templates: Vec<crate::design::Design>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub styles: std::collections::BTreeMap<String, Theme>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub textures: std::collections::BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub skins: std::collections::BTreeMap<String, [crate::config::Rail; 2]>,
    #[serde(default)]
    pub theme: Option<Theme>,
    #[serde(default)]
    pub library: std::collections::BTreeSet<PathBuf>,
    pub active: usize,
    pub modes: Vec<Mode>,
}
impl Default for Desk {
    fn default() -> Self {
        Self {
            aliases: Default::default(),
            custom_icons: Default::default(),
            templates: vec![],
            styles: Default::default(),
            textures: Default::default(),
            skins: Default::default(),
            theme: None,
            library: Default::default(),
            active: 0,
            modes: ["Разработка", "Игры", "Учёба", "Отдых"]
                .iter()
                .map(|n| Mode { name: n.to_string(), ..Default::default() })
                .collect(),
        }
    }
}
impl Desk {
    pub fn remember_links(&mut self) {
        self.library.extend(self.modes.iter().flat_map(|m| &m.groups).flat_map(|g| g.items.iter().cloned()));
    }

    pub fn transfer(&mut self, src: usize, item: usize, to: usize, screen: String) -> bool {
        if to == self.active || to >= self.modes.len() {
            return false;
        }
        let Some(path) = self.current().groups.get(src).and_then(|g| g.items.get(item)).cloned() else { return false };
        let crop = self.current().crop.get(&path).copied();
        let cover = self.current().covers.get(&path).cloned();
        let dest = &mut self.modes[to];
        if !dest.groups.iter().any(|g| g.items.contains(&path)) {
            dest.groups.push(Group::tile(screen, (10, 80), path.clone()));
            if let Some(pic) = cover {
                if let Some(c) = crop {
                    dest.crop.insert(path.clone(), c);
                }
                dest.covers.insert(path, pic);
            }
        }
        self.current().groups[src].items.remove(item);
        true
    }

    pub fn repair(&mut self) {
        if self.modes.is_empty() {
            *self = Self::default()
        }
        self.active = self.active.min(self.modes.len() - 1)
    }
    pub fn current(&mut self) -> &mut Mode {
        &mut self.modes[self.active]
    }
    // Keep the catalogue and user templates, including when the last mode is
    // removed. Never run repair on an empty collection (it restores defaults).
    pub fn clear_current(&mut self, delete: bool) {
        self.remember_links();
        if delete && self.modes.len() > 1 {
            self.modes.remove(self.active);
            self.active = self.active.min(self.modes.len() - 1);
        } else if delete {
            self.modes[self.active] = Mode { name: "Новое пространство".into(), ..Default::default() };
        } else {
            self.current().groups.clear();
        }
    }
    /// A new space inherits the shell style, not the current space's content
    /// or overrides. Duplicating a space, in contrast, keeps both.
    pub fn create_space(&mut self, name: String) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        let source = &self.modes[self.active];
        let blank = Mode { name: name.into(), theme: source.theme, bar: source.bar.clone(), ..Default::default() };
        self.modes.push(blank);
        self.active = self.modes.len() - 1;
    }
    pub fn duplicate(&mut self, name: String) {
        if name.trim().is_empty() {
            return;
        }
        let mut m = self.current().clone();
        m.name = name.trim().to_owned();
        self.active = self.modes.len();
        self.modes.push(m)
    }
    pub fn screen(&mut self, id: &str) {
        let index = self.active % 4;
        let mode = self.current();
        if !mode.groups.iter().any(|g| g.monitor == id) {
            mode.groups.push(Group::new(id.into(), [36, 340, 54, 216][index], [90, 120, 288, 200][index], ["Проект", "Запуск", "Материалы", "Коллекция"][index]));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_modes_and_displays() {
        let mut d = Desk::default();
        d.screen("A");
        d.screen("B");
        d.screen("A");
        assert_eq!(d.current().groups.len(), 2);
        let path = std::env::current_dir().unwrap();
        d.current().groups[0].add(vec![path.clone(), path, "relative".into()]);
        d.duplicate("Работа".into());
        d.current().groups[0].items.clear();
        assert_eq!(d.modes[0].groups[0].items.len(), 1);
        let round: Desk = serde_json::from_str(&serde_json::to_string(&d).unwrap()).unwrap();
        assert_eq!(round, d);
        d.modes.clear();
        d.repair();
        assert_eq!(d, Desk::default());
    }
}

/// Logical grid in device-independent pixels. Physical monitor origins can be negative.
#[derive(Clone, Copy, Debug)]
pub struct Grid {
    pub cols: i32,
    pub rows: i32,
    pub cell_w: i32,
    pub cell_h: i32,
    pub across: i32,
    pub down: i32,
}
impl Grid {
    pub fn new(w: i32, h: i32) -> Self {
        let cols = (w / 360).clamp(1, 6);
        let rows = ((h - 74) / 264).clamp(1, 4);
        let cell_w = w / cols;
        let cell_h = (h - 74) / rows;
        Self { cols, rows, cell_w, cell_h, across: ((cell_w - 36) / 86).clamp(2, 6), down: ((cell_h - 68) / 90).clamp(1, 4) }
    }
    pub fn density(w: i32, h: i32, compact: bool) -> Self {
        if !compact {
            return Self::new(w, h);
        }
        let cols = (w / 276).clamp(1, 12);
        let rows = ((h - 74) / 244).clamp(1, 8);
        Self { cols, rows, cell_w: w / cols, cell_h: (h - 74) / rows, across: 3, down: 2 }
    }
    pub fn zone(self, n: usize) -> (i32, i32, i32) {
        let across = self.across.min(n.max(2) as i32);
        let rows = (n.max(1).div_ceil(across as usize) as i32).min(self.down);
        ((across * 86 + 12).min(self.cell_w - 20), rows * 90 + 48, across)
    }
    pub fn count(self) -> usize {
        (self.cols * self.rows) as usize
    }
    pub fn capacity(self) -> usize {
        (self.across * self.down) as usize
    }
    pub fn slot(self, x: i32, y: i32) -> Option<usize> {
        let y = y - 74;
        (x >= 0 && y >= 0 && x < self.cell_w * self.cols && y < self.cell_h * self.rows).then(|| (x / self.cell_w + y / self.cell_h * self.cols) as usize)
    }
    pub fn origin(self, i: usize) -> (i32, i32) {
        let i = (i % self.count()) as i32;
        ((i % self.cols) * self.cell_w + 10, 74 + i / self.cols * self.cell_h + 10)
    }
}
impl Mode {
    pub fn slots(&self, screen: &str, grid: Grid, editing: bool) -> Vec<Option<usize>> {
        let mut slots = vec![None; grid.count()];
        for (i, g) in self.groups.iter().enumerate().filter(|(_, g)| !g.loose && g.monitor == screen && (editing || g.keep || !g.items.is_empty())) {
            let preferred = grid.slot(g.x, g.y).unwrap_or(0);
            let j = (preferred..slots.len()).chain(0..preferred).find(|j| slots[*j].is_none()).unwrap_or(slots.len());
            if j == slots.len() {
                slots.resize(j + grid.count(), None)
            }
            slots[j] = Some(i)
        }
        slots
    }
    pub fn move_item(&mut self, src: usize, n: usize, dst: usize, to: usize) {
        if src >= self.groups.len() || dst >= self.groups.len() || n >= self.groups[src].items.len() {
            return;
        }
        let item = self.groups[src].items.remove(n);
        let items = &mut self.groups[dst].items;
        items.retain(|p| p != &item);
        items.insert(to.min(items.len()), item);
    }
    pub fn move_zone(&mut self, src: usize, dst: Option<usize>, monitor: String, xy: (i32, i32)) {
        if let Some(i) = dst {
            if i == src {
                return;
            }
            let g = &self.groups[src];
            let old = (g.monitor.clone(), g.x, g.y);
            let g = &mut self.groups[i];
            (g.monitor, g.x, g.y) = old;
        }
        let g = &mut self.groups[src];
        (g.monitor, g.x, g.y) = (monitor, xy.0, xy.1)
    }
}
#[test]
fn zones_survive_cross_display_moves() {
    let mut d = Desk::default();
    let grid = Grid::new(1450, 830);
    for n in 0..grid.count() {
        let (x, y) = grid.origin(n);
        assert_eq!(grid.slot(x, y), Some(n))
    }
    d.screen("A");
    d.screen("B");
    let m = d.current();
    assert!(m.slots("A", grid, false).iter().all(Option::is_none));
    m.groups[0].items.push("one".into());
    m.groups[1].items.push("two".into());
    m.move_item(0, 0, 1, 0);
    assert_eq!(m.groups[1].items, [PathBuf::from("one"), PathBuf::from("two")]);
    m.move_zone(0, Some(1), "B".into(), grid.origin(3));
    assert_eq!(m.groups[1].monitor, "A");
    for _ in 0..21 {
        m.groups.push(Group::new("B".into(), 22, 98, "x"))
    }
    assert_eq!(m.slots("B", Grid::new(700, 420), true).iter().flatten().count(), 22);
    assert!(d.modes[1].groups.is_empty())
}

impl Group {
    pub fn tile(monitor: String, xy: (i32, i32), path: PathBuf) -> Self {
        Self {
            design: None,
            free: false,
            snap: None,
            tint: 0,
            note: String::new(),
            sizes: [0; 5],
            widget_size: None,
            widget_color: None,
            widget_opacity: None,
            card: 0,
            keep: false,
            monitor,
            x: xy.0,
            y: xy.1,
            title: path.to_string_lossy().into_owned(),
            items: vec![path],
            loose: true,
        }
    }
}
impl Mode {
    /// Place each tile once, retaining saved coordinates when possible. Never rewrite the
    /// stored position on a temporary resolution change. Overflow gets another sheet.
    pub fn tiles(&self, screen: &str, grid: Grid, slots: &[Option<usize>], gap: i32, snap: bool) -> Vec<(usize, usize, i32, i32)> {
        let (dx, dy) = (82 + gap, 94 + gap);
        let (w, h) = (grid.cols * grid.cell_w, 74 + grid.rows * grid.cell_h);
        let (cols, rows) = (((w - 16) / dx).max(1), ((h - 80) / dy).max(1));
        let mut out = Vec::new();
        let mut blocked = Vec::new();
        let origins = self.placements(grid, slots);
        for (i, s) in slots.iter().enumerate() {
            if let Some(index) = *s {
                let (x, y) = origins[i];
                let (a, b, _) = self.groups.get(index).map(|g| self.tile_metrics(g, grid).area).unwrap_or((grid.cell_w - 20, grid.down * 90 + 48, grid.across));
                blocked.push((i / grid.count(), x, y, a, b));
            }
        }
        for (i, g) in self.groups.iter().enumerate().filter(|(_, g)| g.loose && g.monitor == screen && !g.items.is_empty()) {
            // The footprint comes from the span: one 82×94 slot per unit, so
            // [1, 1] keeps the exact geometry and placement it always had.
            let met = self.tile_metrics_with_gap(g, grid, gap);
            let (fw, fh) = (met.area.0, met.area.1);
            let fit = |x: i32, y: i32| (x.clamp(8, (w - fw - 8).max(8)), y.clamp(76, (h - fh - 2).max(76)));
            let snap = self.tile_snap.get(&g.items[0]).copied().unwrap_or(snap);
            let (fit_cols, fit_rows) = ((((w - 16 - (fw - 82)) / dx).max(1)).min(cols), (((h - 80 - (fh - 94)) / dy).max(1)).min(rows));
            let preferred = if snap {
                let col = ((g.x.clamp(0, w) + dx / 2 - 8) / dx).min(fit_cols - 1);
                let row = ((g.y.clamp(80, h) + dy / 2 - 80) / dy).min(fit_rows - 1);
                fit(8 + col * dx, 80 + row * dy)
            } else {
                fit(g.x, g.y)
            };
            let (page, x, y) = (0usize..)
                .flat_map(|p| std::iter::once(preferred).chain((0..fit_cols * fit_rows).map(|n| (8 + n / fit_rows * dx, 80 + n % fit_rows * dy))).map(move |(x, y)| (p, x, y)))
                .find(|&(p, x, y)| !blocked.iter().any(|&(page, l, t, a, b)| p == page && x < l + a && x + fw > l && y < t + b && y + fh > t))
                .unwrap();
            blocked.push((page, x, y, fw, fh));
            out.push((i, page, x, y));
        }
        out
    }
}
#[test]
fn loose_shortcut_span_survives_move_and_stays_inside_grid() {
    let mut desk = Desk::default();
    let m = desk.current();
    let grid = Grid::new(1366, 768);
    m.groups.push(Group::tile("a".into(), (8, 80), "one".into()));
    assert_eq!(m.tile_metrics_with_gap(&m.groups[0], grid, 8).area, (82, 94, 1));
    m.spans.insert("one".into(), [2, 2]);
    let met = m.tile_metrics_with_gap(&m.groups[0], grid, 8);
    assert_eq!(met.area, (172, 196, 2));
    let cells = m.cells(&m.groups[0], met);
    assert_eq!((cells[0].width, cells[0].height), (2, 2));
    // The second shortcut starts in the bottom-right slot of the first.
    m.groups.push(Group::tile("a".into(), (98, 182), "two".into()));
    let tiles = m.tiles("a", grid, &[], 8, true);
    assert_eq!(tiles[0], (0, 0, 8, 80));
    let (_, page, x, y) = tiles[1];
    assert_eq!(page, 0);
    assert!(x >= 180 || y >= 276);

    m.move_zone(0, None, "b".into(), (10_000, 10_000));
    let mut restored: Desk = serde_json::from_slice(&serde_json::to_vec(&desk).unwrap()).unwrap();
    let m = restored.current();
    let small = Grid::new(800, 600);
    assert_eq!(m.tile_metrics_with_gap(&m.groups[0], small, 8).area, (172, 196, 2));
    assert_eq!(m.tiles("a", grid, &[], 8, false), [(1, 0, 98, 182)]);
    for snap in [false, true] {
        let tiles = m.tiles("b", small, &[], 8, snap);
        assert_eq!(tiles.len(), 1);
        let (id, page, x, y) = tiles[0];
        assert_eq!((id, page), (0, 0));
        assert!(x >= 8 && x + 172 <= small.cols * small.cell_w - 8);
        assert!(y >= 76 && y + 196 <= 74 + small.rows * small.cell_h - 2);
        if snap {
            assert_eq!(((x - 8) % 90, (y - 80) % 102), (0, 0));
        }
    }
}

#[test]
fn shortcut_grid_overrides_survive_reload_and_do_not_rewrite_positions() {
    let mut desk = Desk::default();
    let grid = Grid::new(1366, 768);
    let m = desk.current();
    m.groups.push(Group::tile("a".into(), (39, 101), "first".into()));
    m.groups.push(Group::tile("a".into(), (327, 208), "second".into()));
    let old = serde_json::to_string(&desk).unwrap();
    assert!(!old.contains("tile_snap") && !old.contains("tile_color"));
    let mut desk: Desk = serde_json::from_str(&old).unwrap();
    desk.current().tile_snap.insert("first".into(), false);
    desk.current().tile_snap.insert("second".into(), true);
    desk.current().tile_color.insert("first".into(), 0xff8e73);
    let mut restored: Desk = serde_json::from_slice(&serde_json::to_vec(&desk).unwrap()).unwrap();
    assert_eq!(restored, desk);
    let mode = restored.current();
    for snap in [true, false] {
        assert_eq!(mode.tiles("a", grid, &[], 8, snap), [(0, 0, 39, 101), (1, 0, 368, 182)]);
    }
    mode.tile_snap.clear();
    assert_eq!(mode.tiles("a", grid, &[], 8, true)[0], (0, 0, 8, 80));
    assert_eq!(mode.tiles("a", grid, &[], 8, false)[1], (1, 0, 327, 208));
    assert!(restored.modes[1].tile_snap.is_empty());
}
#[test]
fn widget_snap_override_survives_reload_and_controls_placement() {
    let plain = serde_json::to_string(&Group::new("A".into(), 0, 0, "Widget")).unwrap();
    assert!(!plain.contains("\"snap\""));
    let placed = |snap: Option<bool>, free: bool| {
        let mut desk = Desk::default();
        let mut g = Group::new("A".into(), 137, 171, "Widget");
        g.card = 1;
        g.keep = true;
        g.free = free;
        g.snap = snap;
        desk.current().groups.push(g);
        let mut restored: Desk = serde_json::from_slice(&serde_json::to_vec(&desk).unwrap()).unwrap();
        assert_eq!(restored.current().groups[0].snap, snap);
        let grid = Grid::new(1440, 900);
        let slots = restored.current().slots("A", grid, false);
        (restored.current().groups[0].snap, restored.current().placements(grid, &slots)[0])
    };
    assert_eq!(placed(None, true), (None, (137, 171)));
    assert_eq!(placed(Some(true), true), (Some(true), (10, 84)));
    assert_eq!(placed(Some(false), false), (Some(false), (137, 171)));
}
#[test]
fn canvas_custom_size_scales_layers_and_clamps_bounds() {
    let mut g = Group::new("A".into(), 8, 82, "Canvas");
    let original = crate::design::Design::preset(1);
    g.card = 11;
    g.design = Some(original.clone());
    assert!(g.resize_canvas(320, 150));
    let d = g.active_design().unwrap();
    assert_eq!((d.width, d.height), (320, 150));
    assert!(d.valid());
    assert!(g.resize_canvas(1000, 10));
    let d = g.active_design().unwrap();
    assert_eq!((d.width, d.height), (480, 80));
    assert!(d.valid());
    g.card = 1;
    let before = g.design.clone();
    assert!(!g.resize_canvas(300, 150));
    assert_eq!(g.design, before);
    assert!(g.resize_widget_size(10, 1000));
    assert_eq!(g.widget_dimensions(), (160, 300));
    assert_eq!(g.design, before);
    g.widget_color = Some(0x123456);
    g.widget_opacity = Some(55);
    let restored: Group = serde_json::from_slice(&serde_json::to_vec(&g).unwrap()).unwrap();
    assert_eq!(restored.widget_size, Some((160, 300)));
    assert_eq!(restored.widget_color, Some(0x123456));
    assert_eq!(restored.widget_opacity, Some(55));
    assert_eq!(restored.design, before);
    let plain = serde_json::to_string(&Group::new("A".into(), 0, 0, "Plain")).unwrap();
    assert!(!plain.contains("widget_color") && !plain.contains("widget_opacity"));
}
#[test]
fn loose_layout_overflow_and_unplug() {
    let mut m = Mode {
        badge: String::new(),
        texture: String::new(),
        tile_view: Default::default(),
        tile_snap: Default::default(),
        tile_color: Default::default(),
        theme: None,
        bar: None,
        covers: Default::default(),
        crop: Default::default(),
        spans: Default::default(),
        name: "A".into(),
        groups: vec![Group::new("a".into(), 10, 86, "Group")],
    };
    m.groups[0].items.push("item".into());
    for i in 0..15 {
        m.groups.push(Group::tile("a".into(), (21, 101), i.to_string().into()));
    }
    let grid = Grid::new(540, 350);
    let tiles = m.tiles("a", grid, &m.slots("a", grid, false), 8, false);
    assert_eq!(tiles.len(), 15);
    assert_eq!(tiles[0].1, 0);
    assert!(tiles[0].2 >= 200);
    assert!(tiles.iter().any(|t| t.1 > 0));
    assert_eq!(m.tiles("a", grid, &[], 8, false)[0], (1, 0, 21, 101));
    assert_eq!(tiles.iter().map(|&(_, p, x, y)| (p, x, y)).collect::<std::collections::HashSet<_>>().len(), 15);
    assert!(m.tiles("b", grid, &[], 8, true).is_empty());
    assert_eq!(m.groups[1].x, 21);
}

#[test]
fn compact_groups_and_large_collections() {
    for (w, h) in [(540, 350), (1280, 720), (1920, 1080), (3200, 1720)] {
        let grid = Grid::density(w, h, true);
        let (gw, gh, _) = grid.zone(2);
        assert!(gw <= 190 && gh == 138);
        let mut m = Mode {
            badge: String::new(),
            texture: String::new(),
            tile_view: Default::default(),
            tile_snap: Default::default(),
            tile_color: Default::default(),
            theme: None,
            bar: None,
            covers: Default::default(),
            crop: Default::default(),
            spans: Default::default(),
            name: "Work".into(),
            groups: vec![Group::new("a".into(), 10, 90, "Files")],
        };
        m.groups[0].items = vec!["a".into(), "b".into()];
        for i in 0..96 {
            m.groups.push(Group::tile("a".into(), (8, 80), i.to_string().into()));
        }
        let positions = m.tiles("a", grid, &m.slots("a", grid, false), 2, true);
        assert_eq!(positions.len(), 96);
        for (j, &(_, page, x, y)) in positions.iter().enumerate() {
            assert!(x >= 0 && y >= 74 && x + 82 <= w && y + 94 <= h);
            assert!(page > 0 || x >= 10 + gw || y >= 84 + gh);
            assert!(positions[..j].iter().all(|&(_, q, a, b)| q != page || (a - x).abs() >= 82 || (b - y).abs() >= 94));
        }
    }
}

/// Mouse messages are physical screen pixels, tile placement is monitor-local.
#[derive(Clone, Copy)]
pub struct Gesture {
    pub start: (i32, i32),
    pub threshold: (i32, i32),
    pub moving: bool,
}
impl Gesture {
    pub fn update(&mut self, at: (i32, i32)) -> (i32, i32) {
        let d = (at.0 - self.start.0, at.1 - self.start.1);
        self.moving |= d.0.abs() >= self.threshold.0.max(1) || d.1.abs() >= self.threshold.1.max(1);
        d
    }
}
pub fn local(px: i32, origin: i32, scale: f32) -> i32 {
    // Compensate for f32 representation of scales such as 1.2 at exact edges.
    let v = (px - origin) as f64 / scale as f64;
    (v + v.abs() * f32::EPSILON as f64).floor() as i32
}
#[test]
fn drag_threshold_is_latched_and_per_axis() {
    let mut g = Gesture { start: (-413, 620), threshold: (5, 6), moving: false };
    g.update((-409, 625));
    assert!(!g.moving);
    assert_eq!(g.update((-418, 620)), (-5, 0));
    assert!(g.moving);
    g.update(g.start);
    assert!(g.moving);
}
#[test]
fn monitor_crossing_preserves_grab() {
    let anchor = local(-1884, -1920, 1.2) - 8;
    assert_eq!(local(1248, 0, 0.8) - anchor, 1538);
    assert_eq!(local(-1921, -1920, 1.25), -1);
}

impl Mode {
    // Materialize packed positions before moving. Otherwise another tile with the
    // same preferred origin may reclaim a free slot when the file is reloaded.
    pub fn relocate(&mut self, positions: &[(usize, i32, i32)], keys: &[(usize, usize)], src: usize, dst: Option<usize>, screen: &str, point: (i32, i32)) -> bool {
        let Some(&(_, x, y)) = positions.iter().find(|p| p.0 == src) else { return false };
        if !keys.iter().all(|&(i, j)| j == 0 && positions.iter().any(|p| p.0 == i)) {
            return false;
        }
        let swap = dst.filter(|&d| !keys.contains(&(d, 0)));
        let (nx, ny) = positions.iter().find(|p| Some(p.0) == swap).map_or(point, |p| (p.1, p.2));
        let old = self.groups[src].monitor.clone();
        for &(i, a, b) in positions {
            let g = &mut self.groups[i];
            (g.x, g.y) = if keys.contains(&(i, 0)) {
                g.monitor = screen.to_owned();
                (nx + a - x, ny + b - y)
            } else if Some(i) == swap {
                g.monitor = old.clone();
                (x, y)
            } else {
                (a, b)
            };
        }
        true
    }
}
#[test]
fn packed_move_reload_and_swap() {
    let mut m = Mode {
        badge: String::new(),
        texture: String::new(),
        tile_view: Default::default(),
        tile_snap: Default::default(),
        tile_color: Default::default(),
        theme: None,
        bar: None,
        covers: Default::default(),
        crop: Default::default(),
        spans: Default::default(),
        name: "A".into(),
        groups: (0..3).map(|i| Group::tile("L".into(), (8, 80), i.to_string().into())).collect(),
    };
    let g = Grid::density(1100, 700, true);
    let before = m.tiles("L", g, &[], 2, true);
    let visible = before.iter().map(|&(i, _, x, y)| (i, x, y)).collect::<Vec<_>>();
    assert!(m.relocate(&visible, &[(0, 0), (1, 0)], 1, None, "L", (260, 176)));
    let mut m: Mode = serde_json::from_slice(&serde_json::to_vec(&m).unwrap()).unwrap();
    let after = m.tiles("L", g, &[], 2, true);
    assert_eq!(after[0], (0, 0, 260, 80));
    assert_eq!(after[1], (1, 0, 260, 176));
    assert_eq!(after[2], before[2]);
    let visible = after.iter().map(|&(i, _, x, y)| (i, x, y)).collect::<Vec<_>>();
    assert!(m.relocate(&visible, &[(0, 0)], 0, Some(2), "L", (50, 100)));
    assert_eq!(m.groups[2].x, 260);
    assert_eq!(m.groups[0].items[0], PathBuf::from("0"));
    assert!(m.relocate(&visible, &[(1, 0)], 1, None, "R", (15, 100)));
    assert_eq!(m.tiles("R", g, &[], 2, false), vec![(1, 0, 15, 100)]);
}

#[derive(Clone, Copy, Default)]
pub struct Metrics {
    pub area: (i32, i32, i32),
    pub capacity: usize,
    pub side: i32,
    pub icon: i32,
    pub pitch: i32,
}
#[test]
fn cards_fit() {
    for (w, h) in [(540, 350), (1366, 768), (1920, 1080), (3840, 2160)] {
        let grid = Grid::density(w, h, true);
        let mut g = Group::new("a".into(), 10, 80, "x");
        g.keep = true;
        for s in [[38, 58, 6, 3, 2], [92, 104, 12, 3, 2], [65535; 5]] {
            g.sizes = s;
            let m = g.metrics(grid);
            assert!(m.area.0 < grid.cell_w && m.area.1 <= grid.cell_h && m.icon <= m.side && m.capacity > 0);
        }
    }
}

#[test]
fn profile_transfer_and_precise_drop() {
    let mut d = Desk::default();
    let mut g = Group::new("A".into(), 137, 175, "Clock");
    g.free = true;
    g.keep = true;
    g.card = 1;
    let grid = Grid::new(1400, 820);
    assert_eq!(g.position(grid, 0), (137, 175));
    g.y = -200;
    assert_eq!(g.position(grid, 0).1, 74);
    let path = PathBuf::from("sample.lnk");
    d.current().groups.push(Group::tile("A".into(), (1, 2), path.clone()));
    assert!(!d.transfer(0, 0, 0, "A".into()));
    assert!(d.transfer(0, 0, 1, "B".into()));
    assert_eq!(d.modes[1].groups[0].items, [path]);
    assert!(d.current().groups[0].items.is_empty());
}

#[test]
fn links_survive_hiding_and_reload() {
    let mut d: Desk = serde_json::from_str(r#"{"active":0,"modes":[{"name":"Work","groups":[{"title":"Files","items":["demo.lnk"],"x":0,"y":0,"monitor":"Screen"}]}]}"#).unwrap();
    d.remember_links();
    d.current().groups.clear();
    let saved = serde_json::to_string(&d).unwrap();
    let restored: Desk = serde_json::from_str(&saved).unwrap();
    assert!(restored.library.contains(&PathBuf::from("demo.lnk")));
    assert!(restored.modes[0].groups.is_empty());
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Theme {
    /// Explicit colours live in the profile. Older profiles keep the original
    /// swatch indexes, independent of the old desktop-only accent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backing: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ink: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub studio_rgb: Option<u32>,
    #[serde(default)]
    pub glass: u8,
    #[serde(default)]
    pub highlight: u8,
    pub scale: u8,
    pub gap: u8,
    pub opacity: u8,
    pub radius: u8,
    pub accent: u32,
    pub compact: bool,
    pub snap: bool,
    pub light: bool,
    #[serde(default)]
    pub center: bool,
    #[serde(default = "controls")]
    pub tiles: [u8; 9],
    #[serde(default)]
    pub large: bool,
}
fn controls() -> [u8; 9] {
    [1, 2, 3, 4, 5, 6, 7, 8, 9]
}
impl Theme {
    pub fn appearance_on(mut self, target: Self) -> Self {
        self.light = target.light;
        self.tiles = target.tiles;
        self.center = target.center;
        self.large = target.large;
        self.compact = target.compact;
        self.snap = target.snap;
        self
    }

    pub fn glass_rgb(&self) -> u32 {
        self.surface.unwrap_or([0x222124, 0x302522, 0x1c2b26, 0x252132][self.glass.min(3) as usize])
    }
    pub fn studio_accent(&self) -> u32 {
        self.studio_rgb.unwrap_or([0xffab90, 0xf1cd82, 0xbbdfaa, 0x95dfd5, 0xd0b6ff, 0xffaac9][self.highlight.min(5) as usize])
    }
    pub fn group_rgb(&self) -> u32 {
        self.backing.unwrap_or(self.glass_rgb())
    }
    pub fn caption_rgb(&self) -> u32 {
        self.ink.unwrap_or(0xffffff)
    }
    pub fn from_cfg(c: &crate::config::SearchCfg) -> Self {
        Self {
            surface: None,
            backing: None,
            ink: None,
            studio_rgb: None,
            glass: 0,
            highlight: 0,
            scale: c.tile_scale,
            gap: c.tile_gap,
            opacity: c.opacity,
            radius: 20,
            accent: 0xffab90,
            compact: c.compact,
            snap: c.snap,
            light: false,
            center: false,
            tiles: controls(),
            large: false,
        }
    }
    pub fn apply(self, c: &mut crate::config::SearchCfg) {
        c.tile_scale = self.scale;
        c.tile_gap = self.gap;
        c.opacity = self.opacity;
        c.compact = self.compact;
        c.snap = self.snap;
    }
    pub fn valid(&self) -> bool {
        (70..=120).contains(&self.scale)
            && self.gap <= 24
            && self.glass < 4
            && self.highlight < 6
            && (25..=95).contains(&self.opacity)
            && (4..=26).contains(&self.radius)
            && self.accent <= 0xffffff
            && [self.surface, self.ink, self.studio_rgb, self.backing].into_iter().flatten().all(|c| c <= 0xffffff)
            && self.tiles.iter().enumerate().all(|(i, &t)| t <= 9 && (t == 0 || !self.tiles[..i].contains(&t)))
            && (!self.center || self.tiles.iter().any(|t| *t != 0))
    }
    pub fn parse(data: &str) -> Option<Self> {
        if data.len() > 1024 {
            return None;
        }
        serde_json::from_str::<Self>(data).ok().filter(Self::valid)
    }
}
impl Desk {
    pub fn choose(&mut self, selected: &std::collections::BTreeSet<PathBuf>, screen: &str) {
        self.remember_links();
        self.library.extend(selected.iter().cloned());
        let m = self.current();
        for g in &mut m.groups {
            g.items.retain(|p| selected.contains(p))
        }
        m.groups.retain(|g| !g.loose || !g.items.is_empty());
        let present: std::collections::BTreeSet<_> = m.groups.iter().flat_map(|g| g.items.iter().cloned()).collect();
        for p in selected.difference(&present) {
            m.groups.push(Group::tile(screen.into(), (8, 80), p.clone()))
        }
    }
}
#[test]
fn mode_selection_round_trip() {
    let mut d = Desk::default();
    let paths = |s: &str| s.split_whitespace().map(PathBuf::from).collect::<std::collections::BTreeSet<_>>();
    d.choose(&paths("A B C"), "L");
    d.choose(&paths("A B"), "L");
    d.active = 1;
    d.choose(&paths("C"), "R");
    d.active = 0;
    let mut restored: Desk = serde_json::from_slice(&serde_json::to_vec(&d).unwrap()).unwrap();
    assert_eq!(restored.library, paths("A B C"));
    for (i, labels) in [(0, "A B"), (1, "C")] {
        restored.active = i;
        assert_eq!(restored.current().groups.iter().flat_map(|g| g.items.iter().cloned()).collect::<std::collections::BTreeSet<_>>(), paths(labels));
    }
    let t = Theme::from_cfg(&crate::config::Config::parse("").search);
    let json = serde_json::to_string(&t).unwrap();
    assert_eq!(Theme::parse(&json), Some(t));
    assert!(Theme::parse(&json.replace("{", "{\"script\":true,")).is_none());
    assert!(!Theme { scale: 1, ..t }.valid());
    assert!(!Theme { tiles: [1; 9], ..t }.valid());
    assert!(!Theme { center: true, tiles: [0; 9], ..t }.valid());
    assert!(Theme { center: true, tiles: [9, 1, 0, 0, 0, 0, 0, 0, 0], ..t }.valid());
}

/// Logical item coordinates are retained even when there are holes in a page.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cell {
    pub item: usize,
    pub page: usize,
    pub col: i32,
    pub row: i32,
    pub width: i32,
    pub height: i32,
}
impl Cell {
    pub fn bounds(self, m: Metrics) -> (i32, i32, i32, i32) {
        let step = m.area.0 / m.area.2;
        (self.col * step + (step - m.side) / 2, 46 + self.row * m.pitch, m.side + (self.width - 1) * step, m.side + (self.height - 1) * m.pitch)
    }
}
impl Mode {
    /// Old layouts store 0..=100 focal points. A separate sentinel means aspect-fit.
    pub fn framing(&self, path: &std::path::Path) -> [u8; 2] {
        match self.crop.get(path).copied() {
            Some([255, 255]) => [255, 255],
            Some([x, y]) => [x.min(100), y.min(100)],
            None => [50, 50],
        }
    }
    pub fn corners(&self, path: &std::path::Path, w: i32, h: i32) -> f32 {
        let limit = w.min(h) as f32 * 0.5;
        match self.tile_view.get(path).map(|v| v[1]) {
            Some(255) => limit,
            Some(v) => (v.clamp(1, 32) as f32).min(limit),
            None => (w.min(h).min(42) as f32 * 0.32).min(limit),
        }
    }
    pub fn span(&self, path: &std::path::Path) -> [u8; 2] {
        let [w, h] = self.spans.get(path).copied().unwrap_or([1, 1]);
        [w.clamp(1, 6), h.clamp(1, 4)]
    }
    pub fn tile_metrics(&self, g: &Group, grid: Grid) -> Metrics {
        self.tile_metrics_with_gap(g, grid, 0)
    }
    pub fn tile_metrics_with_gap(&self, g: &Group, grid: Grid, gap: i32) -> Metrics {
        let old = g.metrics(grid);
        if g.loose {
            // A loose shortcut covers whole slots of its own: one 82×94 slot per
            // unit of its span, the tile box 64 of each, the icon filling it as
            // the 44 of 64 of a single tile does. [1, 1] keeps the exact
            // geometry it always had; a span too wide for the screen shrinks
            // to what fits, never hanging over the edge.
            let [mut w, mut h] = g.items.first().map_or([1, 1], |p| self.span(p));
            let (dx, dy) = (82 + gap, 94 + gap);
            w = w.min((1 + (grid.cols * grid.cell_w - 98) / dx).clamp(1, 6) as u8);
            h = h.min((1 + (74 + grid.rows * grid.cell_h - 176) / dy).clamp(1, 4) as u8);
            let (bw, bh) = (64 + (w as i32 - 1) * dx, 64 + (h as i32 - 1) * dy);
            return Metrics { area: (bw + 18, bh + 30, w as i32), capacity: w as usize * h as usize, side: 64, icon: (44.0 / 64.0 * bw.min(bh) as f32).round().min(128.) as i32, pitch: dy };
        }
        if g.card != 0 || self.spans.is_empty() {
            return old;
        }
        let (mut cols, mut rows) = (1, 1);
        for path in &g.items {
            let [w, h] = self.span(path);
            cols = cols.max(w as i32);
            rows = rows.max(h as i32);
        }
        if (cols, rows) == (1, 1) {
            return old;
        }
        // Keep the group inside its reserved area. Shrink cells before clipping a span.
        cols = cols.max((g.sizes[3] as i32).clamp(2, 6)).min(((grid.cell_w - 32) / 40).max(1));
        rows = rows.max((g.sizes[4] as i32).clamp(2, 4)).min(((grid.cell_h - 50) / 54).max(1));
        let gap = (g.sizes[2] as i32).clamp(4, 14);
        let pitch = ((grid.cell_h - 50) / rows).min(old.side + 26 + gap);
        let side = old.side.min((grid.cell_w - 32) / cols - gap).min(pitch - 26 - gap).max(14);
        Metrics { area: (((old.area.0).max(cols * (side + gap) + 12)).min(grid.cell_w - 20), rows * pitch + 48, cols), capacity: (cols * rows) as usize, side, icon: old.icon.min(side - 4), pitch }
    }
    pub fn cells(&self, g: &Group, m: Metrics) -> Vec<Cell> {
        let cols = m.area.2.max(1);
        let rows = (m.capacity as i32 / cols).max(1);
        let mut used = vec![false; (cols * rows) as usize];
        let mut page = 0;
        let mut cells = Vec::with_capacity(g.items.len());
        for (item, path) in g.items.iter().enumerate() {
            let [w, h] = self.span(path);
            let (width, height) = ((w as i32).min(cols), (h as i32).min(rows));
            loop {
                let slot = (0..=rows - height).find_map(|y| (0..=cols - width).find(|&x| (y..y + height).all(|r| (x..x + width).all(|c| !used[(c + r * cols) as usize]))).map(|x| (x, y)));
                if let Some((col, row)) = slot {
                    for r in row..row + height {
                        for c in col..col + width {
                            used[(c + r * cols) as usize] = true;
                        }
                    }
                    cells.push(Cell { item, page, col, row, width, height });
                    break;
                }
                used.fill(false);
                page += 1;
            }
        }
        cells
    }
}
#[test]
fn variable_cards_survive_reorder_resize_and_reload() {
    let mut desk = Desk::default();
    let mut group = Group::new("main".into(), 8, 82, "Games");
    group.sizes = [92, 100, 8, 4, 2];
    desk.current().crop.insert("game1".into(), [255, 255]);
    desk.current().tile_view.insert("game0".into(), [44, 255, 100, 1]);
    desk.current().tile_view.insert("game1".into(), [44, 1, 100, 1]);
    for (n, v) in [[2, 1], [1, 2], [1, 1], [2, 2], [6, 4], [0, 255]].into_iter().enumerate() {
        let path = PathBuf::from(format!("game{n}"));
        group.items.push(path.clone());
        desk.current().spans.insert(path, v);
    }
    desk.current().groups.push(group);
    let file = serde_json::to_vec(&desk).unwrap();
    let mut d: Desk = serde_json::from_slice(&file).unwrap();
    let m = d.current();
    assert_eq!(m.framing(std::path::Path::new("game1")), [255, 255]);
    assert_eq!(m.framing(std::path::Path::new("game2")), [50, 50]);
    assert_eq!(m.corners(std::path::Path::new("game0"), 200, 76), 38.);
    assert_eq!(m.corners(std::path::Path::new("game1"), 76, 200), 1.);
    m.groups[0].items.swap(0, 2);
    assert_eq!(m.span(&m.groups[0].items[2]), [2, 1]);
    for (w, h) in [(720, 400), (1366, 768), (1920, 1000), (3840, 2160)] {
        for compact in [true, false] {
            let grid = Grid::density(w, h, compact);
            let g = &m.groups[0];
            let metrics = m.tile_metrics(g, grid);
            let cells = m.cells(g, metrics);
            assert_eq!(cells.len(), g.items.len());
            let mut taken = std::collections::BTreeSet::new();
            for c in cells {
                let (x, y, a, b) = c.bounds(metrics);
                assert!(x >= 0 && y > 0 && x + a <= metrics.area.0 && y + b + 26 <= metrics.area.1 && metrics.area.1 <= grid.cell_h);
                for col in c.col..c.col + c.width {
                    for row in c.row..c.row + c.height {
                        assert!(taken.insert((c.page, col, row)));
                    }
                }
            }
        }
    }
    assert_eq!(d.modes[1].span(&PathBuf::from("game0")), [1, 1]);
}

impl Mode {
    /// Every slot starts with a valid fallback inside its cell. Respect free
    /// positions when possible, including across cell boundaries. A drag or
    /// a change of resolution must never cover another group's controls.
    pub fn placements(&self, grid: Grid, slots: &[Option<usize>]) -> Vec<(i32, i32)> {
        let mut points = Vec::with_capacity(slots.len());
        for sheet in slots.chunks(grid.count()) {
            let mut pos = (0..sheet.len()).map(|i| grid.origin(i)).collect::<Vec<_>>();
            // The slot-pitch gap only shapes loose shortcuts, which never take a slot.
            let sizes = sheet.iter().map(|k| k.map(|i| self.tile_metrics(&self.groups[i], grid).area)).collect::<Vec<_>>();
            // Compare the actual rectangles together before falling back to
            // grid origins. A later card may be far from its nominal cell.
            let wanted: Vec<_> = sheet
                .iter()
                .enumerate()
                .map(|(i, &index)| {
                    let Some(g) = index.map(|k| &self.groups[k]).filter(|g| g.free_layout()) else { return pos[i] };
                    let (w, h, _) = sizes[i].unwrap();
                    (g.x.clamp(8, (grid.cols * grid.cell_w - w - 8).max(8)), g.y.clamp(74, (74 + grid.rows * grid.cell_h - h - 8).max(74)))
                })
                .collect();
            if wanted.iter().enumerate().all(|(i, &(x, y))| {
                let Some((w, h, _)) = sizes[i] else { return true };
                wanted[..i].iter().enumerate().all(|(j, &(a, b))| sizes[j].is_none_or(|(u, v, _)| x + w <= a || a + u <= x || y + h <= b || b + v <= y))
            }) {
                points.extend(wanted);
                continue;
            }
            for (i, &id) in sheet.iter().enumerate() {
                let Some(g) = id.map(|i| &self.groups[i]).filter(|g| g.free_layout()) else { continue };
                let (w, h, _) = sizes[i].unwrap();
                let (right, bottom) = ((grid.cols * grid.cell_w - w - 8).max(8), (74 + grid.rows * grid.cell_h - h - 8).max(74));
                let (x, y) = (g.x.clamp(8, right), g.y.clamp(74, bottom));
                let others = pos
                    .iter()
                    .enumerate()
                    .filter_map(|(j, &(a, b))| {
                        let (c, d, _) = sizes[j]?;
                        (j != i).then_some((a, b, c, d))
                    })
                    .collect::<Vec<_>>();
                let clear = |&(u, v): &(i32, i32)| others.iter().all(|&(a, b, c, d)| u + w <= a || u >= a + c || v + h <= b || v >= b + d);
                if clear(&(x, y)) {
                    pos[i] = (x, y);
                    continue;
                }
                let adjacent = others.iter().flat_map(|&(a, b, c, d)| [(a + c + 8, y), (a - w - 8, y), (x, b + d + 8), (x, b - h - 8)]);
                let reserve = (0..grid.count()).map(|j| grid.origin(j));
                if let Some(pt) = adjacent
                    .chain(reserve)
                    .filter(|&(a, b)| a >= 8 && b >= 74 && a <= right && b <= bottom)
                    .filter(clear)
                    .min_by_key(|&(a, b)| (a as i64 - x as i64).pow(2) + (b as i64 - y as i64).pow(2))
                {
                    pos[i] = pt
                }
            }
            points.extend(pos);
        }
        points
    }
    pub fn merge_desktop_alias(&mut self, duplicate: &std::path::Path, canonical: &std::path::Path) {
        let mut visible = self.groups.iter().any(|g| g.items.iter().any(|p| p == canonical));
        for g in &mut self.groups {
            g.items.retain_mut(|p| {
                if p != duplicate {
                    return true;
                }
                if visible {
                    return false;
                }
                *p = canonical.to_owned();
                visible = true;
                true
            });
        }
        self.groups.retain(|g| !g.loose || !g.items.is_empty());
        rekey(&mut self.spans, duplicate, canonical);
        rekey(&mut self.crop, duplicate, canonical);
        rekey(&mut self.covers, duplicate, canonical);
        rekey(&mut self.tile_view, duplicate, canonical);
        rekey(&mut self.tile_snap, duplicate, canonical);
        rekey(&mut self.tile_color, duplicate, canonical);
    }
}
fn rekey<T>(map: &mut std::collections::BTreeMap<PathBuf, T>, duplicate: &std::path::Path, canonical: &std::path::Path) {
    if let Some(value) = map.remove(duplicate) {
        map.entry(canonical.to_owned()).or_insert(value);
    }
}
impl Desk {
    pub fn merge_desktop_alias(&mut self, duplicate: &std::path::Path, canonical: &std::path::Path) {
        if duplicate == canonical {
            return;
        }
        if self.library.remove(duplicate) {
            self.library.insert(canonical.to_owned());
        }
        rekey(&mut self.aliases, duplicate, canonical);
        rekey(&mut self.custom_icons, duplicate, canonical);
        for mode in &mut self.modes {
            mode.merge_desktop_alias(duplicate, canonical);
        }
    }
}
#[test]
fn moved_cards_reserve_their_whole_surface() {
    let mut desk = Desk::default();
    let mode = desk.current();
    let grid = Grid::density(2032, 940, true);
    for i in 0..8 {
        let mut g = Group::new("desk".into(), 8, 82, "Widget");
        g.keep = true;
        g.card = 9;
        g.free = i > 2;
        g.sizes = [92, 104, 10, 3, 2];
        mode.groups.push(g);
    }
    let slots = mode.slots("desk", grid, false);
    let pos = mode.placements(grid, &slots);
    for (i, id) in slots.iter().enumerate().filter_map(|(i, k)| k.map(|k| (i, k))) {
        let (w, h, _) = mode.tile_metrics(&mode.groups[id], grid).area;
        let (x, y) = pos[i];
        for (j, k) in slots.iter().enumerate().take(i) {
            if let Some(other) = k {
                let (a, b) = pos[j];
                let (u, v, _) = mode.tile_metrics(&mode.groups[*other], grid).area;
                assert!(x + w <= a || y + h <= b || a + u <= x || b + v <= y);
            }
        }
    }
    assert_eq!(pos, mode.placements(grid, &slots));
}
#[test]
fn aliases_keep_independent_visibility() {
    let mut d = Desk::default();
    let a = PathBuf::from("public/app.lnk");
    let b = PathBuf::from("personal/app.lnk");
    for (mode, path) in [(0, &a), (0, &b), (1, &a)] {
        d.visible_link(mode, path, "A", true, None);
    }
    d.modes[1].spans.insert(a.clone(), [2, 1]);
    d.aliases.insert(a.clone(), "App".into());
    d.custom_icons.insert(a.clone(), "app.png".into());
    d.modes[1].tile_view.insert(a.clone(), [32, 12, 85, 0]);
    d.modes[1].tile_snap.insert(a.clone(), false);
    d.modes[0].tile_color.insert(a.clone(), 0x112233);
    d.modes[0].tile_color.insert(b.clone(), 0x445566);
    d.merge_desktop_alias(&a, &b);
    assert!(!d.library.contains(&a) && d.library.contains(&b));
    assert_eq!(d.aliases[&b], "App");
    assert_eq!(d.custom_icons[&b], "app.png");
    assert_eq!(d.modes[1].tile_view[&b], [32, 12, 85, 0]);
    assert!(!d.modes[1].tile_snap[&b] && d.modes[0].tile_snap.is_empty());
    assert_eq!(d.modes[0].tile_color[&b], 0x445566);
    assert!(!d.modes[0].tile_color.contains_key(&a));
    assert_eq!(d.modes[0].groups.len(), 1);
    assert_eq!(d.modes[1].span(&b), [2, 1]);
    d.visible_link(0, &b, "A", false, None);
    assert!(d.contains_link(1, &b) && !d.contains_link(0, &b) && !d.contains_link(2, &b));
}
#[test]
fn only_duplicate_inherits_shortcut_overrides() {
    let mut d = Desk::default();
    let path = PathBuf::from("app.lnk");
    d.visible_link(0, &path, "A", true, None);
    d.current().bar = Some(Default::default());
    d.current().tile_snap.insert(path.clone(), false);
    d.current().tile_color.insert(path.clone(), 0x112233);
    d.current().tile_view.insert(path, [32, 12, 85, 0]);
    d.duplicate("Copy".into());
    let mut expected = d.modes[0].clone();
    expected.name = "Copy".into();
    assert_eq!(d.current(), &expected);
    d.create_space(" Blank ".into());
    assert_eq!(d.current(), &Mode { name: "Blank".into(), bar: expected.bar, ..Default::default() });
}

impl Mode {
    /// Reserve a full slot for a poster group before packing the page. Otherwise the
    /// standard third-height slot reduces a large cover to an icon on a 1080p monitor.
    pub fn grid_for(&self, screen: &str, w: i32, h: i32, compact: bool) -> Grid {
        let mut grid = Grid::density(w, h, compact);
        for g in self.groups.iter().filter(|g| g.monitor == screen && !g.loose) {
            let (ww, hh) = if let Some(d) = g.active_design() {
                (d.width as i32 + 20, d.height as i32 + 16)
            } else if g.card == 0 && g.sizes[1] >= 90 && g.items.iter().any(|p| self.covers.contains_key(p) || self.span(p) != [1, 1]) {
                let (mut cols, mut rows) = ((g.sizes[3] as i32).clamp(2, 6), (g.sizes[4] as i32).clamp(2, 4));
                for p in &g.items {
                    let [a, b] = self.span(p);
                    cols = cols.max(a as i32);
                    rows = rows.max(b as i32)
                }
                let pitch = (g.sizes[1] as i32).min(128) + (g.sizes[2] as i32).clamp(4, 14);
                (cols * pitch + 32, rows * (pitch + 26) + 58)
            } else {
                continue;
            };
            grid.cols = grid.cols.min((w / ww).max(1));
            grid.rows = grid.rows.min(((h - 74) / hh).max(1));
        }
        grid.cell_w = w / grid.cols;
        grid.cell_h = (h - 74) / grid.rows;
        grid
    }
}
#[test]
fn poster_group_uses_available_height() {
    let mut d = Desk::default();
    let m = d.current();
    let mut g = Group::new("A".into(), 20, 75, "Demo");
    g.sizes = [96, 114, 9, 3, 3];
    for (i, span) in [[2, 1], [1, 2], [1, 1], [1, 1], [2, 1]].into_iter().enumerate() {
        let p = PathBuf::from(i.to_string());
        m.spans.insert(p.clone(), span);
        g.items.push(p);
    }
    m.groups.push(g);
    let g = &m.groups[0];
    let grid = m.grid_for("A", 2032, 1000, false);
    let met = m.tile_metrics(g, grid);
    assert_eq!(met.side, 114);
    assert!(m.cells(g, met).iter().all(|c| c.page == 0));
    assert_eq!(m.grid_for("B", 2032, 1000, false).rows, Grid::new(2032, 1000).rows);
}

#[test]
fn named_theme_roundtrip_preserves_controls() {
    let mut d = Desk::default();
    let mut t = Theme::from_cfg(&crate::config::Config::default().search);
    t.surface = Some(0x232021);
    t.studio_rgb = Some(0xf79378);
    d.styles.insert("Sunset".into(), t);
    let r: Desk = serde_json::from_slice(&serde_json::to_vec(&d).unwrap()).unwrap();
    let target = Theme { light: true, center: true, ..t };
    let v = r.styles["Sunset"].appearance_on(target);
    assert!(v.light && v.center);
    assert_eq!(v.surface, Some(0x232021));
    assert_eq!(v.studio_rgb, Some(0xf79378));
}

#[test]
fn drag_uses_real_edges_not_grid_placeholders() {
    let grid = Grid::new(1440, 900);
    let mut d = Desk::default();
    let m = d.current();
    for x in [240, 436] {
        let mut g = Group::new("A".into(), x, 86, "Clock");
        g.free = true;
        g.keep = true;
        g.card = 1;
        m.groups.push(g);
    }
    let slots = m.slots("A", grid, false);
    assert_eq!(m.placements(grid, &slots)[..2], [(240, 86), (436, 86)]);
    m.groups[0].x = 239;
    assert_eq!(m.placements(grid, &slots)[..2], [(239, 86), (436, 86)]);
    m.groups[0].x = 241;
    let v = m.placements(grid, &slots);
    assert!((v[0].0 - v[1].0).abs() >= 196 || (v[0].1 - v[1].1).abs() >= 124);
}

#[test]
fn clearing_spaces_preserves_shared_catalogue_after_restart() {
    let mut d = Desk::default();
    let p = std::path::PathBuf::from("sample.txt");
    d.current().groups.push(Group::tile("display".into(), (8, 72), p.clone()));
    d.duplicate("Copy".into());
    let first = d.modes[0].clone();
    d.clear_current(false);
    assert!(d.current().groups.is_empty());
    assert_eq!(d.modes[0], first);
    while d.modes.len() > 1 {
        d.clear_current(true);
    }
    d.clear_current(true);
    let mut d: Desk = serde_json::from_slice(&serde_json::to_vec(&d).unwrap()).unwrap();
    d.repair();
    assert_eq!(d.modes.len(), 1);
    assert!(d.current().groups.is_empty());
    assert!(d.library.contains(&p));
}
