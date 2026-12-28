//! Morph desktop. Never move or delete a target on disk.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Group {
    #[serde(default)]
    pub free: bool,
    #[serde(default)]
    pub tint: u8,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub sizes: [u16; 5],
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
    pub fn position(&self, grid: Grid, slot: usize) -> (i32, i32) {
        if !self.free {
            return grid.origin(slot);
        }
        let (w, h, _) = self.metrics(grid).area;
        (self.x.clamp(8, (grid.cols * grid.cell_w - w - 8).max(8)), self.y.clamp(74, (74 + grid.rows * grid.cell_h - h - 8).max(74)))
    }
    pub fn metrics(&self, grid: Grid) -> Metrics {
        if self.card > 0 {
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
        Self { free: false, tint: 0, note: String::new(), sizes: [0; 5], card: 0, keep: false, loose: false, monitor, x, y, title: title.into(), items: vec![] }
    }
    pub fn add(&mut self, items: Vec<PathBuf>) {
        for p in items {
            if p.is_absolute() && !self.items.contains(&p) {
                self.items.push(p)
            }
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Mode {
    #[serde(default)]
    pub bar: Option<crate::config::Bar>,
    #[serde(default)]
    pub covers: std::collections::BTreeMap<PathBuf, String>,
    pub name: String,
    pub groups: Vec<Group>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Desk {
    #[serde(default)]
    pub library: std::collections::BTreeSet<PathBuf>,
    pub active: usize,
    pub modes: Vec<Mode>,
}
impl Default for Desk {
    fn default() -> Self {
        Self {
            library: Default::default(),
            active: 0,
            modes: ["Разработка", "Игры", "Учёба", "Отдых"].iter().map(|n| Mode { bar: None, covers: Default::default(), name: n.to_string(), groups: vec![] }).collect(),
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
        let cover = self.current().covers.get(&path).cloned();
        let dest = &mut self.modes[to];
        if !dest.groups.iter().any(|g| g.items.contains(&path)) {
            dest.groups.push(Group::tile(screen, (10, 80), path.clone()));
            if let Some(pic) = cover {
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
        Self { free: false, tint: 0, note: String::new(), sizes: [0; 5], card: 0, keep: false, monitor, x: xy.0, y: xy.1, title: path.to_string_lossy().into_owned(), items: vec![path], loose: true }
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
        for (i, s) in slots.iter().enumerate() {
            if let Some(index) = *s {
                let (x, y) = self.groups[index].position(grid, i);
                let (a, b, _) = self.groups.get(index).map(|g| g.metrics(grid).area).unwrap_or((grid.cell_w - 20, grid.down * 90 + 48, grid.across));
                blocked.push((i / grid.count(), x, y, a, b));
            }
        }
        for (i, g) in self.groups.iter().enumerate().filter(|(_, g)| g.loose && g.monitor == screen && !g.items.is_empty()) {
            let fit = |x: i32, y: i32| (x.clamp(8, w - 90), y.clamp(76, h - 96));
            let preferred = if snap { fit(8 + ((g.x.max(0).min(w) + dx / 2 - 8) / dx).min(cols - 1) * dx, 80 + ((g.y.clamp(80, h) + dy / 2 - 80) / dy).min(rows - 1) * dy) } else { fit(g.x, g.y) };
            let (page, x, y) = (0usize..)
                .flat_map(|p| std::iter::once(preferred).chain((0..cols * rows).map(|n| (8 + n / rows * dx, 80 + n % rows * dy))).map(move |(x, y)| (p, x, y)))
                .find(|&(p, x, y)| !blocked.iter().any(|&(page, l, t, a, b)| p == page && x < l + a && x + 82 > l && y < t + b && y + 94 > t))
                .unwrap();
            blocked.push((page, x, y, 82, 94));
            out.push((i, page, x, y));
        }
        out
    }
}
#[test]
fn loose_layout_overflow_and_unplug() {
    let mut m = Mode { bar: None, covers: Default::default(), name: "A".into(), groups: vec![Group::new("a".into(), 10, 86, "Group")] };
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
        let mut m = Mode { bar: None, covers: Default::default(), name: "Work".into(), groups: vec![Group::new("a".into(), 10, 90, "Files")] };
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
    let mut m = Mode { bar: None, covers: Default::default(), name: "A".into(), groups: (0..3).map(|i| Group::tile("L".into(), (8, 80), i.to_string().into())).collect() };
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
