//! Morph desktop. Native tool windows, managed by the shell's own STA.
//! Window callbacks enqueue edits so no borrow of App crosses a Win32 callback.
use crate::ui::duo;
use crate::{acts::At, app::App, overlay::Slot, state::Act};
use smooth_core::{
    desktop::{local, Desk, Gesture, Group},
    store,
};
use smooth_platform::util::{self, Monitor};
use std::{cell::RefCell, collections::HashMap, path::PathBuf, time::Instant};
use windows::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};

fn app_id(path: &std::path::Path) -> Option<&str> {
    path.to_str()?.strip_prefix("morph-app:")
}
fn launch(path: &std::path::Path, apps: &[smooth_platform::apps::App]) {
    if let Some(id) = app_id(path) {
        if let Some(app) = apps.iter().find(|a| a.id == id) {
            let id = app.id.clone();
            util::thread("desktop-app", move || {
                smooth_platform::apps::launch(&id, false);
            });
        }
        return;
    }

    let target = if system(path).is_some() {
        format!("shell:{}", path.display())
    } else if path.is_absolute() {
        path.to_string_lossy().into_owned()
    } else {
        return;
    };
    util::thread("desktop-open", move || {
        util::open(&target);
    });
}
fn file() -> PathBuf {
    crate::app::file("desktop.json")
}
fn marker() -> PathBuf {
    crate::app::file("desktop-visible.flag")
}
// Keep groups just above the desktop host, below ordinary windows.
unsafe fn behind(h: HWND) -> HWND {
    if let Some(owner) = list().and_then(|l| {
        let root = GetAncestor(l, GA_ROOT);
        (!root.is_invalid()).then_some(root)
    }) {
        if let Ok(above) = GetWindow(owner, GW_HWNDPREV) {
            if above == h {
                return GetWindow(h, GW_HWNDPREV).unwrap_or(HWND_TOP);
            }
            return above;
        }
        return HWND_TOP;
    }
    HWND_BOTTOM
}
unsafe fn list() -> Option<HWND> {
    // Windows 11 can put the desktop view below a nested WorkerW.
    unsafe extern "system" fn child(h: HWND, param: LPARAM) -> windows::core::BOOL {
        let mut class = [0u16; 64];
        let n = GetClassNameW(h, &mut class);
        if n > 0 && class[..n as usize].iter().copied().eq("SHELLDLL_DefView".encode_utf16()) {
            if let Ok(l) = FindWindowExW(Some(h), None, w!("SysListView32"), None) {
                let mut pid = 0;
                GetWindowThreadProcessId(l, Some(&mut pid));
                if util::process_path(pid).is_some_and(|path| path.to_ascii_lowercase().ends_with("\\explorer.exe")) {
                    *(param.0 as *mut HWND) = l;
                    return false.into();
                }
            }
        }
        true.into()
    }
    for class in [w!("Progman"), w!("WorkerW")] {
        let mut prev = None;
        while let Ok(h) = FindWindowExW(None, prev, class, None) {
            prev = Some(h);
            let mut found = HWND::default();
            let _ = EnumChildWindows(Some(h), Some(child), LPARAM(&mut found as *mut HWND as isize));
            if !found.is_invalid() {
                return Some(found);
            }
        }
    }
    None
}
pub fn restore() {
    if marker().exists() {
        unsafe {
            if let Some(l) = list() {
                let _ = ShowWindowAsync(l, SW_SHOWNA);
                for _ in 0..10 {
                    if IsWindowVisible(l).as_bool() {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                if IsWindowVisible(l).as_bool() {
                    let _ = std::fs::remove_file(marker());
                }
            }
        }
    }
}
fn list_available() -> bool {
    unsafe { list().is_some() }
}
fn hide() {
    unsafe {
        if let Some(l) = list() {
            if IsWindowVisible(l).as_bool() && store::write_atomic(&marker(), b"visible").is_ok() {
                let _ = ShowWindowAsync(l, SW_HIDE);
                for _ in 0..10 {
                    if !IsWindowVisible(l).as_bool() {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
            }
        }
    }
}
use smooth_core::desktop::{Grid, Mode};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, SetFocus};
const CLASS: windows::core::PCWSTR = w!("MorphWorkspaceV3");
struct Zone {
    m: smooth_core::desktop::Metrics,
    card: u8,
    pos: (i32, i32),
    tint: u8,
    note: String,
    reading: String,
    idx: Option<usize>,
    slot: usize,
    title: String,
    point: Option<(i32, i32)>,
    icons: Vec<(String, Option<Rc<Bitmap>>)>,
    page: usize,
    total: usize,
    delta: (i32, i32),
}
use smooth_compose::{Align, Backdrop, Bitmap, Gfx, Glass, GlassStyle, Layer, Painter, Shape, TextStyle};
use smooth_core::{
    color::{rgb, Palette},
    rect,
};
use std::rc::Rc;
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::{core::Interface, Win32::System::WinRT::Composition::ICompositorDesktopInterop, UI::Composition::Desktop::DesktopWindowTarget};
const SYSTEM: [(&str, &str); 2] = [("::{20D04FE0-3AEA-1069-A2D8-08002B30309D}", "Этот ПК"), ("::{645FF040-5081-101B-9F08-00AA002F954E}", "Корзина")];
fn system(path: &std::path::Path) -> Option<&'static str> {
    SYSTEM.iter().find(|(id, _)| path.as_os_str() == *id).map(|&(_, name)| name)
}
type Key = (usize, usize);
struct Tile {
    mark: windows::UI::Composition::SpriteVisual,
    key: Option<Key>,
    glass: Glass,
    layer: Rc<Layer>,
    rest: Shape,
}
struct Scene {
    root: windows::UI::Composition::ContainerVisual,
    _target: DesktopWindowTarget,
    tiles: Vec<Tile>,
    spring: Option<smooth_motion::Spring>,
}
fn shade(p: &Painter, tint: u8, w: f32, h: f32) {
    let col = match tint {
        1 => 0x074945,
        2 => 0x393161,
        3 => 0x54351f,
        _ => return,
    };
    p.fill(rect(0., 0., w, h), 22., rgb(col).alpha(0.53));
}
fn label(p: &Painter, text: &str, x: f32, y: f32, w: f32, size: f32, color: smooth_core::color::Color) {
    let style = TextStyle { size, weight: 600, align: Align::Center, color, wrap: false };
    p.text(text, rect(x, y + 1., w, 22.), TextStyle { color: rgb(0).alpha(0.88), ..style });
    p.text(text, rect(x, y, w, 22.), style);
}
impl Pane {
    fn left(&self) -> i32 {
        (self.w - 326) / 2
    }
    fn card(&self) -> bool {
        self.cards && self.w >= 1030 && !self.editing
    }
    fn caption(&self, layer: &Layer) -> windows::core::Result<()> {
        layer.paint(326., 46., self.s, |p| {
            let white = rgb(0xf6faff);
            label(p, if self.preview { "◉" } else { "M" }, 6., 12., 38., 18., self.pal.accent);
            label(p, &format!("{}{}  ▾", if self.preview { "Просмотр · " } else { "" }, self.title), 44., 12., 139., 14., white);
            label(p, if self.editing { duo("Готово", "Done") } else { duo("Правка", "Edit") }, 184., 12., 66., 13., white);
            label(p, "＋", 252., 12., 36., 13., white);
            if self.pages > 1 {
                label(p, &format!("{}/{}", self.page + 1, self.pages), 286., 12., 36., 11., white);
            }
        })
    }
    fn widget(&self, layer: &Layer) -> windows::core::Result<()> {
        layer.paint(316., 46., self.s, |p| {
            label(p, &self.timer, 4., 12., 146., 12., self.pal.accent);
            label(p, self.media.as_deref().unwrap_or("Быстрые настройки"), 152., 12., 158., 12., rgb(0xffffff));
        })
    }
    fn compose(&self, h: HWND, gfx: &Rc<Gfx>, existing: Option<DesktopWindowTarget>) -> windows::core::Result<Scene> {
        let c = &gfx.compositor;
        let target = match existing {
            Some(t) => t,
            None => unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(h, false)? },
        };
        let root = c.CreateContainerVisual()?;

        let s = self.s;
        let style = GlassStyle::new(gfx, Backdrop::Live, s, 0.29)?;
        let spring = (!self.reduced).then(|| smooth_motion::Spring::new(19., 0.77));
        let mut tiles = vec![];
        let mut make = |key: Option<Key>, x: i32, y: i32, w: i32, b: i32, r: f32, delta: (i32, i32)| -> windows::core::Result<Rc<Layer>> {
            let glass = Glass::new(gfx, (self.w as f32 * s, self.h as f32 * s))?;
            let palette = self.pal;
            glass.style(&style, &palette)?;
            let (width, height) = (w as f32 * s, b as f32 * s);
            let rest = Shape { rect: rect(x as f32 * s, y as f32 * s, width, height), radius: r * s };
            let mut start = rest;
            start.rect.x += delta.0 as f32 * s;
            start.rect.y += delta.1 as f32 * s;
            glass.move_to(start, None)?;
            glass.show()?;
            root.Children()?.InsertAtTop(&glass.root)?;
            let holder = c.CreateContainerVisual()?;
            let layer = Rc::new(gfx.layer()?);
            holder.Children()?.InsertAtTop(&layer.visual)?;
            glass.above.Children()?.InsertAtTop(&holder)?;
            glass.pin(&holder, width, height)?;
            glass.move_to(rest, spring)?;
            let mark = gfx.layer()?;
            mark.paint(w as f32, b as f32, s, |p| p.stroke(rect(1., 1., w as f32 - 2., b as f32 - 2.), r - 1., 2., palette.accent))?;
            mark.visual.SetIsVisible(key.is_some_and(|k| self.selected.contains(&k)))?;
            holder.Children()?.InsertAtTop(&mark.visual)?;
            tiles.push(Tile { mark: mark.visual.clone(), key, glass, layer: layer.clone(), rest });
            Ok(layer)
        };
        if self.preview {
            let background = make(None, 1, 1, self.w - 2, self.h - 2, 26., (0, 0))?;
            background.paint(1., 1., s, |_| {})?;
        }
        self.caption(make(None, self.left(), 10, 326, 46, 23., (0, 0))?.as_ref())?;
        if self.card() {
            self.widget(make(None, self.w - 330, 10, 316, 46, 23., (0, 0))?.as_ref())?;
        }
        for z in &self.zones {
            let (ax, ay, w, b) = self.section(z);
            let (x, y) = (ax - (self.k * z.delta.0 as f32) as i32, ay - (self.k * z.delta.1 as f32) as i32);
            let loose = z.point.is_some();
            if !loose {
                let layer = make(z.idx.map(|i| (i, usize::MAX)), x, y, w, b, 24., z.delta)?;
                layer.paint(w as f32, b as f32, s, |p| {
                    shade(p, z.tint, w as f32, b as f32);
                    let width = if z.total > 1 { w - 95 } else { w - 24 };
                    label(p, &z.title, 12., 9., width as f32, 15., rgb(0xffffff));
                    if z.total > 1 {
                        label(p, &format!("{} / {}", z.page + 1, z.total), (w - 82) as f32, 10., 76., 12., self.pal.accent);
                    }
                    if z.card > 0 {
                        label(p, "…", 0., (b / 2) as f32, w as f32, 16., self.pal.accent);
                    } else if z.icons.is_empty() {
                        label(p, duo("Перетащите сюда ярлыки", "Drop shortcuts here"), 0., (b / 2) as f32, w as f32, 13., rgb(0xffffff));
                    }
                })?;
            }
            let across = z.m.area.2;
            let cw = if loose { 82 } else { w / across };
            for (j, (name, icon)) in z.icons.iter().enumerate() {
                let side = if loose { 64 } else { z.m.side };
                let l = x + j as i32 % across * cw + (cw - side) / 2;
                let t = y + if loose { 2 } else { 46 + j as i32 / across * z.m.pitch };
                let layer = make(z.idx.map(|i| (i, z.page * z.m.capacity + j)), l, t, side, side, 17., z.delta)?;
                let a = side as f32;
                let caption_h = if loose { 32. } else { (z.m.pitch - side).clamp(26, 32) as f32 };
                layer.paint(a, a + caption_h, s, |p| {
                    if let Some(icon) = icon {
                        let u = if loose { 44. } else { z.m.icon as f32 };
                        let pad = (a - u) / 2.;
                        p.image_fit(icon, rect(pad, pad, u, u), 1.)
                    } else {
                        label(p, "?", 0., a / 2. - 11., a, 16., rgb(0xffffff));
                    }
                    // Keep the original hit area. DirectWrite wraps before trimming at the second line.
                    if p.shared().measure(name, 12., 600, None).0 <= a {
                        label(p, name, 0., a + 2., a, 12., rgb(0xffffff));
                    } else {
                        let size = if caption_h >= 30. { 11. } else { 10. };
                        let style = TextStyle { size, weight: 600, align: Align::Center, color: rgb(0xffffff), wrap: true };
                        p.text(name, rect(0., a + 1., a, caption_h - 1.), TextStyle { color: rgb(0).alpha(0.94), ..style });
                        p.text(name, rect(0., a, a, caption_h - 1.), style);
                    }
                })?;
            }
        }
        target.SetRoot(&root)?;
        Ok(Scene { root, _target: target, tiles, spring })
    }
}
fn pointer(id: isize, hit: Option<Hit>, down: bool, offset: (i32, i32)) {
    let key = hit.and_then(|a| Some((a.group?, a.item.unwrap_or(usize::MAX))));
    PANES.with(|v| {
        let Ok(panes) = v.try_borrow() else { return };
        let Some(p) = panes.get(&id) else { return };
        let Some(sc) = &p.scene else { return };
        for tile in &sc.tiles {
            let Some(k) = tile.key else { continue };
            let hot = Some(k) == key;
            let moved = down && (hot || key.is_some_and(|i| (i.1 == usize::MAX && i.0 == k.0) || (p.selected.contains(&i) && p.selected.contains(&k))));
            let _ = tile.glass.press(moved, sc.spring);
            let _ = tile.glass.lift(if hot && !down { -4. * p.s } else { 0. }, sc.spring);
            let mut pos = tile.rest;
            if moved {
                pos.rect.x += offset.0 as f32;
                pos.rect.y += offset.1 as f32;
            }
            if tile.glass.target() != pos {
                let _ = tile.glass.move_to(pos, if moved { None } else { sc.spring });
            }
        }
    });
}
struct Pane {
    fly: Option<Flyout>,
    preview: bool,
    name: String,
    monitor: isize,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    s: f32,
    grid: Grid,
    zones: Vec<Zone>,
    title: String,
    editing: bool,
    editor: Option<(HWND, usize)>,
    cards: bool,
    timer: String,
    media: Option<String>,
    start: Instant,
    k: f32,
    scene: Option<Scene>,
    reduced: bool,
    selected: Vec<Key>,
    page: usize,
    pages: usize,
    pal: Palette,
}
#[derive(Clone)]
struct Hit {
    loose: bool,
    ctrl: bool,
    anchor: (i32, i32),
    choice: usize,
    screen: String,
    monitor: isize,
    group: Option<usize>,
    item: Option<usize>,
    pos: usize,
    header: bool,
    top: i32,
    xy: (i32, i32),
}
enum Event {
    CancelEdit,
    Open(Hit),
    Click(Hit, bool),
    Move(Hit, Hit),
    Add(Hit, Vec<PathBuf>),
    Wheel(Hit, i32),
}
thread_local! {
 static PANES:RefCell<HashMap<isize,Pane>>=RefCell::new(HashMap::new());
 static QUEUE:RefCell<Vec<(isize,Event)>>=const{RefCell::new(Vec::new())};
 static DRAG:RefCell<Option<Drag>>=const{RefCell::new(None)};
}
impl Pane {
    fn section(&self, z: &Zone) -> (i32, i32, i32, i32) {
        if let Some((x, y)) = z.point {
            return (x + (self.k * z.delta.0 as f32) as i32, y + (self.k * z.delta.1 as f32) as i32, 82, 94);
        }
        let (x, y) = z.pos;
        let (w, h, _) = z.m.area;
        (x + (self.k * z.delta.0 as f32) as i32, y + (self.k * z.delta.1 as f32) as i32, w, h)
    }
    fn hit(&self, px: i32, py: i32) -> Option<Hit> {
        let x = local(px, self.x, self.s);
        let y = local(py, self.y, self.s);
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return None;
        }
        let mut hit = Hit {
            loose: false,
            ctrl: false,
            anchor: (41, 45),
            choice: 0,
            screen: self.name.clone(),
            monitor: self.monitor,
            group: None,
            item: None,
            pos: 0,
            header: false,
            top: -1,
            xy: (x - 41, y - 45),
        };
        if y < 62 && self.card() && x >= self.w - 330 {
            hit.top = if x < self.w - 180 { 510 } else { 680 };
            return Some(hit);
        }
        if y < 62 && (self.left()..self.left() + 326).contains(&x) {
            hit.top = match x - self.left() {
                0..184 => 1,
                184..252 => 258,
                252..288 => 360,
                _ => 420,
            };
            return Some(hit);
        }
        for z in &self.zones {
            let (l, t, w, h) = self.section(z);
            if !(l..l + w).contains(&x) || !(t..t + h).contains(&y) {
                continue;
            }
            hit.group = z.idx;
            if z.point.is_some() {
                hit.loose = true;
                hit.anchor = (x - l, y - t);
                hit.item = Some(0);
                return Some(hit);
            }
            hit.header = z.card > 0 || y < t + 42;
            hit.anchor = (x - l, y - t);
            hit.xy = z.pos;

            if !hit.header {
                let across = z.m.area.2;
                let col = ((x - l) * across / w).min(across - 1);
                let j = ((y - t - 42) / z.m.pitch * across + col) as usize;
                hit.pos = z.page * z.m.capacity + j;
                if j < z.icons.len() {
                    hit.anchor = (x - l - col * (w / across) - (w / across - 82) / 2, y - t - 44 - j as i32 / across * z.m.pitch);
                    hit.item = Some(hit.pos)
                }
            }
            return Some(hit);
        }
        Some(hit)
    }
}
unsafe fn mask(h: HWND, p: &Pane) -> bool {
    let k = |n: i32| (n as f32 * p.s).round() as i32;
    let region = if p.editing || p.fly.is_some() || p.preview { CreateRectRgn(0, 0, k(p.w), k(p.h)) } else { CreateRoundRectRgn(k(p.left() - 6), k(4), k(p.left() + 332), k(62), k(46), k(46)) };
    if p.card() {
        let part = CreateRoundRectRgn(k(p.w - 338), k(4), k(p.w - 6), k(62), k(46), k(46));
        CombineRgn(Some(region), Some(region), Some(part), RGN_OR);
        let _ = DeleteObject(part.into());
    }
    for z in &p.zones {
        let (x, y, w, b) = p.section(z);
        let part = CreateRoundRectRgn(k(x - 6), k(y - 10), k(x + w + 6), k(y + b + 6), k(28), k(28));
        let merged = CombineRgn(Some(region), Some(region), Some(part), RGN_OR);
        let _ = DeleteObject(part.into());
        if merged.0 == 0 {
            let _ = DeleteObject(region.into());
            return false;
        }
    }
    if SetWindowRgn(h, Some(region), false) == 0 {
        let _ = DeleteObject(region.into());
        return false;
    }
    true
}
fn at(x: i32, y: i32) -> Option<Hit> {
    PANES.with(|v| v.borrow().values().find_map(|p| p.hit(x, y)))
}

struct Drag {
    owner: isize,
    hit: Hit,
    gesture: Gesture,
    ghost: Option<Ghost>,
}
struct Ghost {
    h: HWND,
    target: Option<DesktopWindowTarget>,
    source: windows::UI::Composition::ContainerVisual,
    host: windows::UI::Composition::ContainerVisual,
    parts: Vec<windows::UI::Composition::ContainerVisual>,
    origin: (i32, i32),
}
impl Drop for Ghost {
    fn drop(&mut self) {
        unsafe {
            for part in &self.parts {
                if let Ok(c) = self.host.Children() {
                    let _ = c.Remove(part);
                }
                if let Ok(c) = self.source.Children() {
                    let _ = c.InsertAtTop(part);
                }
            }
            let _ = DestroyWindow(self.h);
        }
    }
}
impl Ghost {
    // Temporarily reparent complete glass subtrees, including clips, icons and text. Keep the
    // original clip, z-order, target and input area throughout capture.
    unsafe fn new(id: isize, hit: &Hit) -> windows::core::Result<Self> {
        use windows_numerics::Vector3;
        let (source, items, base) = PANES
            .with(|v| {
                let panes = v.borrow();
                let p = panes.get(&id)?;
                let scene = p.scene.as_ref()?;
                let key = (hit.group?, hit.item.unwrap_or(usize::MAX));
                let items = scene
                    .tiles
                    .iter()
                    .filter(|t| t.key.is_some_and(|k| k == key || (hit.header && k.0 == key.0) || (p.selected.contains(&key) && p.selected.contains(&k))))
                    .map(|t| (t.glass.root.clone(), t.rest.rect))
                    .collect::<Vec<_>>();
                Some((scene.root.clone(), items, (p.x, p.y)))
            })
            .ok_or_else(windows::core::Error::from_thread)?;
        let c = source.Compositor()?;
        let root = c.CreateContainerVisual()?;
        let x = items.iter().map(|(_, r)| r.x as i32).min().unwrap_or(0);
        let y = items.iter().map(|(_, r)| r.y as i32).min().unwrap_or(0);
        let (mut w, mut b) = (1, 1);
        for (_, r) in &items {
            w = w.max((r.x + r.w).ceil() as i32 - x);
            b = b.max((r.y + r.h).ceil() as i32 - y);
        }
        root.SetOffset(Vector3 { X: -(x as f32), Y: -(y as f32), Z: 0. })?;
        let name = w!("MorphDragVisual");
        let instance = GetModuleHandleW(None)?.into();
        unsafe extern "system" fn passthrough(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            DefWindowProcW(h, m, w, l)
        }
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(passthrough), hInstance: instance, lpszClassName: name, ..Default::default() });
        let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_NOREDIRECTIONBITMAP, name, w!(""), WS_POPUP, 0, 0, w, b, None, None, Some(instance), None)?;
        let mut ghost = Self { source, host: root.clone(), parts: vec![], h, target: None, origin: (base.0 + x, base.1 + y) };
        let target = c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(h, false)?;
        target.SetRoot(&root)?;
        ghost.target = Some(target);
        for (part, _) in items {
            ghost.source.Children()?.Remove(&part)?;
            ghost.parts.push(part);
            root.Children()?.InsertAtTop(ghost.parts.last().unwrap())?;
        }
        Ok(ghost)
    }
}
unsafe fn mouse(h: HWND, l: LPARAM, screen: bool) -> (i32, i32) {
    let mut pt = POINT { x: l.0 as i16 as i32, y: (l.0 >> 16) as i16 as i32 };
    if !screen {
        let _ = ClientToScreen(h, &mut pt);
    }
    (pt.x, pt.y)
}
unsafe extern "system" fn edit_proc(e: HWND, m: u32, w: WPARAM, l: LPARAM, _: usize, owner: usize) -> LRESULT {
    if m == WM_KEYDOWN && matches!(w.0, 13 | 27) {
        let id = owner as isize;
        if w.0 == 27 {
            let _ = ShowWindow(e, SW_HIDE);
            QUEUE.with(|q| q.borrow_mut().push((id, Event::CancelEdit)));
        } else if let Some(hit) = PANES.with(|v| v.borrow().get(&id).and_then(|p| p.hit(p.x, p.y))) {
            QUEUE.with(|q| q.borrow_mut().push((id, Event::Click(hit, false))));
        }
        return LRESULT(0);
    }
    if m == WM_CHAR && matches!(w.0, 13 | 27) {
        return LRESULT(0);
    }
    DefSubclassProc(e, m, w, l)
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let id = util::id(h);
    let send = |e| QUEUE.with(|q| q.borrow_mut().push((id, e)));
    if fly_input(h, id, m, w) {
        return LRESULT(0);
    }
    match m {
        WM_PAINT => {
            let _ = ValidateRect(Some(h), None);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_CLOSE => return LRESULT(0),
        WM_ACTIVATE if w.0 & 0xffff == 0 => {
            let _ = SetWindowPos(h, Some(behind(h)), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MOUSEWHEEL => {
            let (x, y) = mouse(h, l, m == WM_MOUSEWHEEL);
            if let Some(mut hit) = at(x, y) {
                hit.ctrl = w.0 & 8 != 0;
                if m == WM_MOUSEWHEEL {
                    send(Event::Wheel(hit, if (w.0 >> 16) as i16 > 0 { -1 } else { 1 }))
                } else if m == WM_RBUTTONDOWN || hit.top >= 0 {
                    send(Event::Click(hit, m == WM_RBUTTONDOWN))
                } else {
                    use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
                    let dpi = GetDpiForWindow(h);
                    let threshold = (GetSystemMetricsForDpi(SM_CXDRAG, dpi), GetSystemMetricsForDpi(SM_CYDRAG, dpi));
                    SetCapture(h);
                    if windows::Win32::UI::Input::KeyboardAndMouse::GetCapture() == h {
                        pointer(id, Some(hit.clone()), true, (0, 0));
                        DRAG.with(|v| *v.borrow_mut() = Some(Drag { owner: id, hit, gesture: Gesture { start: (x, y), threshold, moving: false }, ghost: None }));
                    }
                }
            }
        }
        WM_MOUSEMOVE => {
            let pt = mouse(h, l, false);
            let active = DRAG.with(|v| v.borrow_mut().take());
            if let Some(mut d) = active {
                let delta = d.gesture.update(pt);
                if d.gesture.moving && d.hit.group.is_some() {
                    let first = d.ghost.is_none();
                    if first {
                        d.ghost = Ghost::new(id, &d.hit).ok();
                    }
                    if let Some(g) = &d.ghost {
                        let _ = SetWindowPos(g.h, Some(HWND_TOP), g.origin.0 + delta.0, g.origin.1 + delta.1, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE | if first { SWP_SHOWWINDOW } else { SWP_NOZORDER });
                    }
                }
                if windows::Win32::UI::Input::KeyboardAndMouse::GetCapture() == h {
                    DRAG.with(|v| *v.borrow_mut() = Some(d));
                } else {
                    pointer(id, None, false, (0, 0));
                }
            } else {
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut t);
                pointer(id, at(pt.0, pt.1), false, (0, 0));
            }
        }
        0x02A3 if DRAG.with(|v| v.borrow().is_none()) => pointer(id, None, false, (0, 0)),
        WM_LBUTTONDBLCLK => {
            let (x, y) = mouse(h, l, false);
            if let Some(hit) = at(x, y) {
                if hit.item.is_some() && w.0 & 8 == 0 {
                    send(Event::Open(hit));
                }
            }
        }
        WM_LBUTTONUP => {
            let start = DRAG.with(|v| v.borrow_mut().take());
            if let Some(mut d) = start {
                let (x, y) = mouse(h, l, false);
                d.gesture.update((x, y));
                let _ = ReleaseCapture();
                pointer(id, None, false, (0, 0));
                let a = d.hit;
                if !d.gesture.moving {
                    send(Event::Click(a, false))
                } else if let Some(mut b) = at(x, y).filter(|b| b.top < 0) {
                    if a.header {
                        if let Some(pt) = PANES.with(|v| v.borrow().values().find(|p| p.name == b.screen).map(|p| (local(x, p.x, p.s) - a.anchor.0, local(y, p.y, p.s) - a.anchor.1))) {
                            b.xy = pt;
                        }
                    } else {
                        if !b.loose && b.group == a.group && !b.header && a.item == b.item && a.group.is_some() {
                            return LRESULT(0);
                        }
                        if b.group.is_none() || b.loose {
                            b.xy = (b.xy.0 + 41 - a.anchor.0, b.xy.1 + 45 - a.anchor.1);
                        }
                    }
                    send(Event::Move(a, b));
                }
            }
        }
        WM_CAPTURECHANGED | WM_CANCELMODE | WM_KEYDOWN if m != WM_KEYDOWN || w.0 == 27 => {
            let old = DRAG.with(|v| v.borrow_mut().take_if(|d| d.owner == id));
            if old.is_some() {
                if m != WM_CAPTURECHANGED {
                    let _ = ReleaseCapture();
                }
                pointer(id, None, false, (0, 0));
            }
        }
        WM_DROPFILES => {
            let d = HDROP(w.0 as _);
            let mut pt = POINT::default();
            let _ = DragQueryPoint(d, &mut pt);
            let paths = smooth_platform::clipboard::dropped(d).into_iter().map(PathBuf::from).collect();
            DragFinish(d);
            let _ = ClientToScreen(h, &mut pt);
            if let Some(target) = at(pt.x, pt.y) {
                send(Event::Add(target, paths))
            }
        }
        WM_TIMER if w.0 == 1 => {
            let t = PANES.with(|v| v.borrow().get(&id).map(|p| p.start.elapsed().as_secs_f32()));
            if let Some(t) = t {
                let k = if t >= 0.48 {
                    let _ = KillTimer(Some(h), 1);
                    0.
                } else {
                    smooth_motion::Spring::new(19., 0.77).sample(1., 0., 0., t).0
                };
                PANES.with(|v| {
                    if let Some(p) = v.borrow_mut().get_mut(&id) {
                        p.k = k;
                    }
                });
                PANES.with(|v| {
                    if let Some(p) = v.borrow().get(&id) {
                        if DRAG.with(|v| v.borrow().is_none()) {
                            mask(h, p);
                        }
                    }
                });
            }
        }
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
fn close() {
    let panes = PANES.with(|v| std::mem::take(&mut *v.borrow_mut()));
    for (id, _) in panes {
        unsafe {
            let _ = DestroyWindow(util::hwnd(id));
        }
    }
    QUEUE.with(|q| q.borrow_mut().clear());
}
pub fn stop() {
    close();
    restore()
}
struct Flyout {
    hit: Hit,
    items: Vec<String>,
    layer: Layer,
    glass: Glass,
    x: i32,
    y: i32,
    rows: usize,
    offset: usize,
    hover: Option<usize>,
    scale: f32,
}
impl Flyout {
    fn paint(&self) -> windows::core::Result<()> {
        self.layer.paint(296., 16. + self.rows as f32 * 37., self.scale, |p| {
            for (row, name) in self.items.iter().skip(self.offset).take(self.rows).enumerate() {
                let y = 8. + row as f32 * 37.;
                let selected = self.hover == Some(self.offset + row);
                if selected {
                    p.fill(rect(7., y, 282., 36.), 12., rgb(0x65f0d4).alpha(0.18));
                }
                let color = if selected { rgb(0x84f8de) } else { rgb(0xf4f8fb) };
                p.text(name, rect(22., y, 252., 36.), TextStyle { size: 14., weight: 550, align: Align::Left, color, wrap: false });
            }
        })
    }
}
fn open_menu(gfx: &Rc<Gfx>, id: isize, hit: &Hit, items: &[String]) -> windows::core::Result<()> {
    let (cx, cy) = util::cursor();
    PANES.with(|v| -> windows::core::Result<()> {
        let mut panes = v.borrow_mut();
        let Some(p) = panes.get_mut(&id) else { return Ok(()) };
        let Some(scene) = &p.scene else { return Ok(()) };
        let s = p.s;
        let rows = items.len().min(((p.h - 40) / 37) as usize);
        let height = 16 + rows as i32 * 37;
        let x = (((cx - p.x) as f32 / s) as i32 - 48).clamp(8, p.w - 304);
        let y = (((cy - p.y) as f32 / s) as i32 + 8).clamp(8, p.h - height - 8);
        let glass = Glass::new(gfx, (p.w as f32 * s, p.h as f32 * s))?;
        let mut pal = p.pal;
        pal.tint = (rgb(0x233b44).alpha(0.89), rgb(0x101b24).alpha(0.94));
        glass.style(&GlassStyle::new(gfx, Backdrop::Live, s, 0.42)?, &pal)?;
        let holder = gfx.compositor.CreateContainerVisual()?;
        let layer = gfx.layer()?;
        holder.Children()?.InsertAtTop(&layer.visual)?;
        glass.above.Children()?.InsertAtTop(&holder)?;
        let w = 296. * s;
        let b = height as f32 * s;
        let end = Shape { rect: rect(x as f32 * s, y as f32 * s, w, b), radius: 19. * s };
        glass.move_to(Shape { rect: end.rect.offset(0., -9. * s), ..end }, None)?;
        glass.pin(&holder, w, b)?;
        glass.show()?;
        glass.move_to(end, scene.spring)?;
        let fly = Flyout { hit: hit.clone(), items: items.to_vec(), layer, glass, x, y, rows, offset: 0, hover: None, scale: s };
        fly.paint()?;
        scene.root.Children()?.InsertAtTop(&fly.glass.root)?;
        p.fly = Some(fly);
        Ok(())
    })?;
    let h = util::hwnd(id);
    unsafe {
        SetCapture(h);
        let _ = SetFocus(Some(h));
        PANES.with(|v| {
            if let Some(p) = v.borrow().get(&id) {
                mask(h, p);
            }
        });
    }
    Ok(())
}
unsafe fn fly_input(h: HWND, id: isize, m: u32, w: WPARAM) -> bool {
    if !matches!(m, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MOUSEMOVE | WM_MOUSEWHEEL | WM_CAPTURECHANGED | WM_KEYDOWN | WM_CANCELMODE) {
        return false;
    }
    let mut release = false;
    let handled = PANES.with(|v| {
        let Ok(mut panes) = v.try_borrow_mut() else { return false };
        let Some(p) = panes.get_mut(&id) else { return false };
        let Some(f) = p.fly.as_mut() else { return false };
        let (cx, cy) = util::cursor();
        let x = ((cx - p.x) as f32 / p.s) as i32 - f.x;
        let y = ((cy - p.y) as f32 / p.s) as i32 - f.y - 8;
        let row = ((0..296).contains(&x) && (0..f.rows as i32 * 37).contains(&y)).then(|| f.offset + (y / 37) as usize);
        if m == WM_MOUSEWHEEL {
            f.offset = f.offset.saturating_add_signed(if (w.0 >> 16) as i16 > 0 { -1 } else { 1 }).min(f.items.len() - f.rows);
            f.hover = None;
            let _ = f.paint();
            return true;
        }
        if m == WM_MOUSEMOVE {
            if f.hover != row {
                f.hover = row;
                let _ = f.paint();
            }
            return true;
        }
        if m == WM_KEYDOWN && matches!(w.0, 38 | 40) {
            let i = f.hover.map_or(0, |k| k.saturating_add_signed(if w.0 == 38 { -1 } else { 1 }).min(f.items.len() - 1));
            f.offset = f.offset.min(i).max((i + 1).saturating_sub(f.rows));
            f.hover = Some(i);
            let _ = f.paint();
            return true;
        }
        let choice = if m == WM_LBUTTONDOWN {
            row
        } else if m == WM_KEYDOWN && w.0 == 13 {
            f.hover
        } else {
            None
        };
        let mut f = p.fly.take().unwrap();
        if let Some(root) = p.scene.as_ref().and_then(|s| s.root.Children().ok()) {
            let _ = root.Remove(&f.glass.root);
        }
        if let Some(i) = choice {
            f.hit.choice = i + 1;
            QUEUE.with(|q| q.borrow_mut().push((id, Event::Click(f.hit, true))));
        }
        release = m != WM_CAPTURECHANGED;
        mask(h, p);
        true
    });
    if release {
        let _ = ReleaseCapture();
    }
    handled
}
fn desktop_files() -> Vec<PathBuf> {
    let mut paths = vec![];
    unsafe {
        for folder in [FOLDERID_Desktop, FOLDERID_PublicDesktop] {
            if let Ok(path) = SHGetKnownFolderPath(&folder, KF_FLAG_DONT_VERIFY, None) {
                let base = path.to_string();
                windows::Win32::System::Com::CoTaskMemFree(Some(path.0.cast()));
                if let Some(entries) = base.ok().and_then(|s| std::fs::read_dir(s).ok()) {
                    use std::os::windows::fs::MetadataExt;
                    paths.extend(entries.flatten().filter(|e| e.metadata().is_ok_and(|m| m.file_attributes() & 6 == 0)).map(|e| e.path()));
                }
            }
        }
    }
    paths.sort();
    paths.dedup();
    paths
}
fn bounds(m: &Monitor) -> (i32, i32, i32, i32, f32) {
    let (l, t, r, b) = smooth_platform::taskbar::work_area(m.id).unwrap_or((m.x, m.y, m.x + m.w, m.y + m.h));
    let gap = (m.scale * 60.) as i32;
    let s = m.scale.min((r - l) as f32 / 530.).min((b - t - 2 * gap) as f32 / 350.).max(0.5);
    (l, t + gap, ((r - l) as f32 / s) as i32, ((b - t - 2 * gap) as f32 / s) as i32, s)
}
fn seed(d: &mut Desk, screens: &[Monitor]) {
    if screens.is_empty() {
        return;
    }
    let mut types: [Vec<PathBuf>; 4] = Default::default();
    for p in desktop_files() {
        let i = if p.is_dir() {
            1
        } else {
            match p.extension().unwrap_or_default().to_string_lossy().to_lowercase().as_str() {
                "lnk" | "url" | "exe" | "appref-ms" => 0,
                "png" | "jpg" | "jpeg" | "webp" | "mp4" | "gif" => 2,
                _ => 3,
            }
        };
        types[i].push(p)
    }
    for (i, mode) in d.modes.iter_mut().enumerate() {
        let order = [[0, 1, 3, 2], [0, 2, 1, 3], [3, 1, 0, 2], [2, 0, 3, 1]][i % 4];
        for (j, &cat) in order.iter().filter(|&&k| !types[k].is_empty()).enumerate() {
            let m = &screens[j % screens.len()];
            let (_, _, w, h, _) = bounds(m);
            let grid = Grid::new(w, h);
            let n = j / screens.len();
            let count = grid.count();
            let slot = match i % 4 {
                0 => count - 1 - (n % count),
                1 => count - 1 - n % count,
                2 => grid.cols as usize - 1 + n * grid.cols as usize,
                _ => count / 2 + n,
            };
            let (x, y) = grid.origin(slot);
            let mut g = Group::new(m.name.clone(), x, y, ["Приложения", "Папки", "Медиа", "Документы"][cat]);
            g.items = types[cat].clone();
            mode.groups.push(g);
        }
    }
}
#[derive(Default)]
pub struct Controller {
    names: HashMap<PathBuf, String>,
    catalog: Vec<PathBuf>,

    icons: HashMap<(PathBuf, i32), Rc<Bitmap>>,
    pending: Option<(usize, PathBuf, std::sync::mpsc::Receiver<Option<String>>)>,
    data: Option<Desk>,
    editing: bool,
    pages: HashMap<usize, usize>,
    sheets: HashMap<String, usize>,
    ready: bool,
    previous: Option<usize>,
    selected: Vec<Key>,
}
impl Controller {
    pub fn measures(&self, gpu: bool) -> bool {
        self.ready && self.data.as_ref().is_some_and(|d| d.modes[d.active].groups.iter().any(|g| if gpu { g.card == 4 } else { (2..=4).contains(&g.card) }))
    }

    fn rebuild(&mut self, enabled: bool, replace: bool, cards: bool, reduced: bool, gfx: &Rc<Gfx>, palette: Palette, cfg: &smooth_core::config::SearchCfg) {
        let origins = PANES.with(|v| {
            v.borrow()
                .values()
                .flat_map(|p| {
                    p.zones.iter().map(move |z| {
                        let (x, y, _, _) = p.section(z);
                        ((p.name.clone(), z.title.clone()), (x, y))
                    })
                })
                .collect::<HashMap<_, _>>()
        });
        self.ready = false;
        if !enabled {
            close();
            restore();
            return;
        }
        let screens = util::monitors();
        if PANES.with(|v| {
            let panes = v.borrow();
            panes.len() != screens.len() || panes.values().any(|p| !screens.iter().any(|m| m.id == p.monitor && m.name == p.name))
        }) {
            close();
        }
        if let Some(drag) = DRAG.with(|v| v.borrow_mut().take()) {
            drop(drag);
            unsafe {
                let _ = ReleaseCapture();
            }
        }

        if self.data.is_none() {
            let mut d: Desk = if file().exists() {
                let Some(old) = std::fs::read(file()).ok().and_then(|b| serde_json::from_slice(&b).ok()) else {
                    restore();
                    return;
                };
                old
            } else {
                Desk::default()
            };
            d.repair();
            let initialized = crate::app::file("desktop-v3.flag");
            if !initialized.exists() {
                if d.modes.iter().all(|m| m.groups.iter().all(|g| g.items.is_empty())) && !screens.is_empty() {
                    for m in &mut d.modes {
                        m.groups.clear()
                    }
                    seed(&mut d, &screens);
                    if store::save(&file(), &d).is_ok() {
                        let _ = store::write_atomic(&initialized, b"3");
                    }
                } else if !screens.is_empty() {
                    let _ = store::write_atomic(&initialized, b"3");
                }
            }
            let migration = crate::app::file("desktop-v4.flag");
            if !migration.exists() && !screens.is_empty() {
                for (index, mode) in d.modes.iter_mut().enumerate() {
                    let old = std::mem::take(&mut mode.groups);
                    for g in old {
                        if g.title == "Приложения" && !g.loose {
                            for (j, path) in g.items.into_iter().enumerate() {
                                mode.groups.push(Group::tile(g.monitor.clone(), (10 + (j % 4) as i32 * 90, 80 + (j / 4) as i32 * 102), path));
                            }
                        } else {
                            mode.groups.push(g);
                        }
                    }
                    for (id, _) in SYSTEM {
                        if !mode.groups.iter().any(|g| g.items.contains(&PathBuf::from(id))) {
                            mode.groups.push(Group::tile(screens[0].name.clone(), (10, 80 + index as i32 * 102), id.into()));
                        }
                    }
                }
                if store::save(&file(), &d).is_ok() {
                    let _ = store::write_atomic(&migration, b"4");
                }
            }
            d.remember_links();
            self.data = Some(d);
        }
        let d = self.data.as_ref().unwrap();
        let active = d.active;
        let mode = &d.modes[active];
        let changed = self.previous != Some(active);
        self.previous = Some(active);
        if changed {
            self.selected.clear();
            self.pages.clear();
            self.sheets.clear()
        }
        let mut ok = !screens.is_empty();
        // An intentionally empty profile still has the visible editor and catalog.
        let mut has_items = mode.groups.iter().all(|g| g.items.is_empty());
        for m in &screens {
            let (mut x, mut y, mut ww, mut hh, scale) = bounds(m);
            if !replace {
                let inset = (ww / 9).min(((ww - 460) / 2).max(0));
                x += (inset as f32 * scale) as i32;
                ww -= 2 * inset;
                let top = (hh / 12).min(((hh - 360) / 2).max(0));
                y += (top as f32 * scale) as i32;
                hh -= 2 * top;
            }
            let factor = (cfg.tile_scale as f32 / 100.).clamp(0.70, 1.2).min(ww as f32 / 440.).min(hh as f32 / 335.);
            let (w, h, s) = ((ww as f32 / factor) as i32, (hh as f32 / factor) as i32, scale * factor);
            if w < 430 || h < 330 {
                ok = false;
                continue;
            }
            let grid = Grid::density(w, h, cfg.compact);
            let slots = mode.slots(&m.name, grid, self.editing);
            let loose = mode.tiles(&m.name, grid, &slots, cfg.tile_gap.min(24) as i32, cfg.snap);
            let pages = (slots.len() / grid.count()).max(loose.iter().map(|t| t.1 + 1).max().unwrap_or(1));
            let page = self.sheets.entry(m.name.clone()).or_default();
            *page = (*page).min(pages - 1);
            let mut zones = vec![];
            let groups = slots.iter().skip(*page * grid.count()).take(grid.count()).enumerate().filter_map(|(slot, &idx)| idx.map(|i| (slot, i, None)));
            let singles = loose.iter().filter(|t| t.1 == *page).map(|&(idx, _, x, y)| (0, idx, Some((x, y))));
            for (i, index, point) in groups.chain(singles) {
                let idx = Some(index);
                let mut z = Zone {
                    pos: grid.origin(i),
                    tint: 0,
                    note: String::new(),
                    m: Default::default(),
                    card: 0,
                    reading: String::new(),
                    point,
                    idx,
                    slot: i,
                    title: String::new(),
                    icons: vec![],
                    page: 0,
                    total: 1,
                    delta: (0, 0),
                };
                if let Some(idx) = idx {
                    let g = &mode.groups[idx];
                    z.m = g.metrics(grid);
                    z.card = g.card;
                    z.pos = g.position(grid, i);
                    z.tint = g.tint;
                    z.note = g.note.clone();
                    z.title = g.title.clone();
                    z.total = g.items.len().div_ceil(z.m.capacity).max(1);
                    let pg = self.pages.entry(idx).or_default();
                    *pg = (*pg).min(z.total - 1);
                    z.page = *pg;
                    for path in g.items.iter().skip(z.page * z.m.capacity).take(z.m.capacity) {
                        let shell = system(path);
                        if !path.is_absolute() && shell.is_none() && app_id(path).is_none() {
                            ok = false;
                            continue;
                        }
                        let label = if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk") || e.eq_ignore_ascii_case("url")) { path.file_stem() } else { path.file_name() };
                        let size = (s * z.m.icon.max(48) as f32).ceil() as i32;
                        let cover = mode.covers.get(path);
                        let key = (cover.map(PathBuf::from).unwrap_or_else(|| path.clone()), if cover.is_some() { -size } else { size });
                        let icon = self.icons.get(&key).cloned().or_else(|| {
                            let px = cover.and_then(|f| smooth_platform::image::local_preview(f)).or_else(|| smooth_platform::apps::icon(app_id(path).unwrap_or(&path.to_string_lossy()), size))?;
                            let pic = Bitmap::new(px.w, px.h, px.bgra);
                            if self.icons.len() >= 384 {
                                self.icons.clear();
                            }
                            self.icons.insert(key, pic.clone());
                            Some(pic)
                        });
                        has_items |= icon.is_some();
                        z.icons.push((self.names.get(path).cloned().or_else(|| shell.map(str::to_owned)).unwrap_or_else(|| label.unwrap_or(path.as_os_str()).to_string_lossy().into_owned()), icon));
                    }
                    if !reduced && changed {
                        let (l, t) = point.unwrap_or(z.pos);
                        z.delta = origins.get(&(m.name.clone(), z.title.clone())).map_or((0, 42), |(a, b)| (a - l, b - t));
                        if changed && z.delta == (0, 0) {
                            z.delta = (0, 32)
                        }
                    }
                }
                zones.push(z)
            }
            let mut pal = palette;
            let alpha = if !replace { 0.94 } else { (cfg.opacity as f32 / 100.).clamp(0.25, 0.95) };
            pal.tint = (rgb(0x293946).alpha(alpha), rgb(0x101b26).alpha(alpha));
            pal.rim = rgb(0xffffff).alpha(0.34);
            pal.accent = if pal.dark { pal.accent } else { rgb(0x9df5cf) };
            let p = Pane {
                fly: None,
                preview: !replace,
                pal,
                scene: None,
                reduced,
                selected: self.selected.clone(),
                name: m.name.clone(),
                monitor: m.id,
                x,
                y,
                w,
                h,
                s,
                grid,
                zones,
                title: mode.name.clone(),
                editing: self.editing,
                editor: None,
                cards,
                timer: "Фокус".into(),
                media: None,
                start: Instant::now(),
                k: 1.,

                page: *page,
                pages,
            };
            ok &= unsafe { show(p, gfx) };
        }
        self.ready = ok;
        if replace && ok && has_items && list_available() && crate::guard::alive() {
            hide();
            if unsafe { list().is_some_and(|l| !IsWindowVisible(l).as_bool()) } {
                return;
            }
        }
        restore();
        if replace {
            close();
            self.ready = false;
        }
    }
    pub fn clock(&self, media: Option<String>, text: &str) {
        let changed = PANES.with(|v| {
            v.borrow_mut()
                .iter_mut()
                .filter_map(|(h, p)| {
                    if p.cards && (p.timer != text || p.media != media) {
                        p.media = media.clone();
                        p.timer = text.into();
                        Some(*h)
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>()
        });
        for id in changed {
            {
                PANES.with(|v| {
                    let panes = v.borrow();
                    if let Some(p) = panes.get(&id) {
                        if p.card() {
                            if let Some(scene) = &p.scene {
                                let _ = p.widget(&scene.tiles[if p.preview { 2 } else { 1 }].layer);
                            }
                        }
                    }
                });
            }
        }
    }
}
unsafe fn show(mut p: Pane, gfx: &Rc<Gfx>) -> bool {
    let existing = PANES.with(|v| v.borrow().iter().find(|(_, a)| a.monitor == p.monitor).map(|(&id, a)| (id, a.scene.as_ref().map(|s| s._target.clone()), a.editor, (a.x, a.y, a.w, a.h, a.s))));
    if let Some((id, target, editor, geometry)) = existing {
        let h = util::hwnd(id);
        if let Some((e, _)) = editor {
            let _ = DestroyWindow(e);
        }
        let _ = KillTimer(Some(h), 1);
        if geometry != (p.x, p.y, p.w, p.h, p.s) && SetWindowPos(h, None, p.x, p.y, (p.w as f32 * p.s) as i32, (p.h as f32 * p.s) as i32, SWP_NOACTIVATE | SWP_NOZORDER).is_err() {
            return false;
        }
        let Ok(scene) = p.compose(h, gfx, target) else { return false };
        p.scene = Some(scene);
        let animate = p.zones.iter().any(|z| z.delta != (0, 0));
        if !mask(h, &p) {
            return false;
        }
        PANES.with(|v| v.borrow_mut().insert(id, p));
        if animate {
            SetTimer(Some(h), 1, 16, None);
        }
        return IsWindowVisible(h).as_bool() && windows::Win32::Graphics::Dwm::DwmFlush().is_ok();
    }
    let Ok(module) = GetModuleHandleW(None) else { return false };
    let wc = WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: module.into(), lpszClassName: CLASS, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
    RegisterClassW(&wc);
    let Ok(h) = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_ACCEPTFILES | WS_EX_NOREDIRECTIONBITMAP,
        CLASS,
        w!("Morph Desktop"),
        WS_POPUP | WS_CLIPCHILDREN,
        p.x,
        p.y,
        (p.w as f32 * p.s) as i32,
        (p.h as f32 * p.s) as i32,
        None,
        None,
        Some(module.into()),
        None,
    ) else {
        return false;
    };
    use windows::Win32::Graphics::Dwm::*;
    let on = 1u32;
    let _ = DwmSetWindowAttribute(h, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const _ as _, 4);
    if !mask(h, &p) {
        let _ = DestroyWindow(h);
        return false;
    }
    let Ok(scene) = p.compose(h, gfx, None) else {
        let _ = DestroyWindow(h);
        return false;
    };
    p.scene = Some(scene);
    let animate = p.zones.iter().any(|z| z.delta != (0, 0));
    PANES.with(|v| v.borrow_mut().insert(util::id(h), p));
    if SetWindowPos(h, Some(behind(h)), 0, 0, 0, 0, SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOMOVE).is_err() {
        return false;
    }
    if animate {
        SetTimer(Some(h), 1, 16, None);
    }
    let _ = InvalidateRect(Some(h), None, false);
    let _ = UpdateWindow(h);
    IsWindowVisible(h).as_bool() && windows::Win32::Graphics::Dwm::DwmFlush().is_ok()
}
fn ensure(mode: &mut Mode, b: &Hit) -> usize {
    if let Some(idx) = b.group {
        return idx;
    }
    mode.groups.push(Group::new(b.screen.clone(), b.xy.0, b.xy.1, "Новая зона"));
    mode.groups.len() - 1
}
fn shift(i: &mut usize, by: i32) {
    *i = i.saturating_add_signed(by as isize)
}
impl App {
    pub fn check_desktop(&mut self) {
        if !self.run.trial && self.st.cfg.search.hide_icons && self.st.cfg.search.desktop && self.desktop.ready {
            let intact = PANES.with(|v| {
                let panes = v.borrow();
                !panes.is_empty() && panes.iter().all(|(&id, p)| p.scene.is_some() && unsafe { IsWindowVisible(util::hwnd(id)).as_bool() })
            });
            if !intact {
                restore();
                self.st.cfg.search.hide_icons = false;
                self.desktop_refresh();
                return;
            }
            if unsafe { list().is_some_and(|l| IsWindowVisible(l).as_bool()) } && crate::guard::alive() {
                hide();
                if unsafe { list().is_some_and(|l| IsWindowVisible(l).as_bool()) } {
                    self.set(|c| c.search.hide_icons = false);
                }
            }
        }
    }
    pub fn refresh_cards(&mut self) {
        if DRAG.with(|d| d.borrow().is_some()) {
            return;
        }
        if let Some((index, path, rx)) = self.desktop.pending.take() {
            match rx.try_recv() {
                Ok(Some(pic)) => {
                    if let Some(d) = self.desktop.data.as_mut() {
                        if let Some(m) = d.modes.get_mut(index).filter(|m| m.groups.iter().any(|g| g.items.contains(&path))) {
                            m.covers.insert(path, pic);
                            if store::save(&file(), d).is_err() {
                                self.say("Morph", "Save failed");
                            }
                            self.desktop_refresh();
                        }
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => self.desktop.pending = Some((index, path, rx)),
                _ => {}
            }
        }
        let st = &self.st;
        PANES.with(|v| {
            for pane in v.borrow_mut().values_mut() {
                let Some(scene) = &pane.scene else { continue };
                for z in pane.zones.iter_mut().filter(|z| z.card > 0) {
                    let a = &st.stats;
                    let text = match z.card {
                        5 => format!("{:02}.{:02}.{} · {}", st.day.d, st.day.m, st.day.y, smooth_core::i18n::long_date(st.day)),
                        6 => {
                            if z.note.is_empty() {
                                duo("Нажмите для записи", "Click to write").into()
                            } else {
                                z.note.clone()
                            }
                        }
                        7 => st.timer.as_ref().map_or_else(|| duo("Начать", "Start").into(), |t| smooth_core::date::countdown(t.left().as_secs() as i64)),
                        8 => duo("Быстрые настройки", "Quick settings").into(),
                        1 => format!("{} · {}", st.clock(smooth_core::date::minutes(st.now)), smooth_core::i18n::long_date(st.day)),
                        2 if st.cpu.len() > 1 => format!("{:.0} %", 100. * a.cpu),
                        3 if a.mem_total > 0 => format!("{:.1} / {:.1} GB", a.mem_used as f64 / 1e9, a.mem_total as f64 / 1e9),
                        4 if a.gpu.is_some() => format!("{:.0} %", a.gpu.unwrap()),
                        _ => duo("Нет данных", "Unavailable").into(),
                    };
                    if z.reading == text {
                        continue;
                    }
                    if let Some(t) = scene.tiles.iter().find(|t| t.key == z.idx.map(|i| (i, usize::MAX))) {
                        let (w, h, _) = z.m.area;
                        let (w, h) = (w as f32, h as f32);
                        if t.layer
                            .paint(w, h, pane.s, |p| {
                                shade(p, z.tint, w, h);
                                let heading = if z.card == 5 { format!("{}  {:02}/{}", z.title, st.day.m, st.day.y) } else { z.title.clone() };
                                label(p, &heading, 8., 10., w - 16., 15., rgb(0xffffff));
                                if z.card == 5 {
                                    let first = smooth_core::date::Date::new(st.day.y, st.day.m, 1);
                                    let step = (h - 37.) / 6.;
                                    for n in 1..=first.month_len() {
                                        let k = first.weekday() + n as usize - 1;
                                        let dx = (w - 16.) / 7.;
                                        let x = 8. + (k % 7) as f32 * dx;
                                        let y = 32. + (k / 7) as f32 * step;
                                        if n == st.day.d {
                                            p.fill(rect(x, y, dx, step), 6., pane.pal.accent.alpha(0.4));
                                        }
                                        label(p, &n.to_string(), x, y, dx, step.min(14.) - 1., rgb(0xffffff));
                                    }
                                } else if z.card == 6 {
                                    p.text(&text, rect(14., 36., w - 28., h - 44.), TextStyle { size: 14., weight: 500, align: Align::Left, color: rgb(0xffffff), wrap: true });
                                } else if let Some((clock, date)) = text.split_once(" · ") {
                                    // Fixed contrast even on bright wallpaper or a dark system accent.
                                    let field = rect((w - 112.) / 2., h / 2. - 16., 112., 28.);
                                    p.fill(field, 12., rgb(0x061527).alpha(0.82));
                                    label(p, clock, 0., h / 2. - 13., w, 20., rgb(0xffffff));
                                    label(p, date, 0., h / 2. + 16., w, 12., rgb(0xffffff));
                                } else {
                                    label(p, &text, 0., h / 2. - 4., w, 19., pane.pal.accent);
                                }
                            })
                            .is_ok()
                        {
                            z.reading = text;
                        }
                    }
                }
            }
        });
    }
    pub fn desktop_refresh(&mut self) {
        self.dirty |= crate::views::topic::STATS;
        let cfg = &self.st.cfg.search;
        self.desktop.names = self.st.apps.iter().map(|a| (PathBuf::from(format!("morph-app:{}", a.id)), a.name.clone())).collect();
        self.desktop.rebuild(cfg.desktop, !self.run.trial && cfg.hide_icons, self.st.cfg.general.cards, self.motion.reduced, &self.gfx, self.st.pal, cfg);
        if cfg.desktop && !self.desktop.ready {
            self.st.cfg.search.hide_icons = false;
            self.say("Morph", "Не удалось подтвердить замену. Системные значки сохранены.");
        }
    }
    pub fn desktop_events(&mut self) {
        let batch = QUEUE.with(|q| std::mem::take(&mut *q.borrow_mut()));
        for (id, event) in batch {
            let Some((s, edit, w)) = PANES.with(|v| v.borrow().get(&id).map(|p| (p.s, p.editor, p.w))) else { continue };
            let Some(d) = self.desktop.data.as_mut() else { continue };
            let h = util::hwnd(id);
            let mut save = true;
            let start = Instant::now();
            let mut moved = false;
            let mut apply = None;
            match event {
                Event::CancelEdit => save = false,
                Event::Wheel(hit, n) => {
                    if hit.top >= 0 {
                        shift(self.desktop.sheets.entry(hit.screen).or_default(), n)
                    } else if let Some(i) = hit.group {
                        shift(self.desktop.pages.entry(i).or_default(), n)
                    }
                    save = false;
                }
                Event::Add(hit, paths) => {
                    if hit.top >= 0 || paths.is_empty() {
                        continue;
                    }
                    let mode = d.current();
                    if let Some(i) = hit.group.filter(|&i| !mode.groups[i].loose && mode.groups[i].card == 0) {
                        mode.groups[i].add(paths);
                        self.desktop.pages.insert(i, usize::MAX);
                    } else {
                        for path in paths.into_iter().filter(|p| p.is_absolute()) {
                            mode.groups.push(Group::tile(hit.screen.clone(), hit.xy, path));
                        }
                    }
                }
                Event::Move(a, b) => {
                    let Some(src) = a.group else { continue };
                    let mode = d.current();
                    let dst = b.group.filter(|&i| !mode.groups[i].loose && (a.header || mode.groups[i].card == 0));
                    if a.header {
                        moved = a.screen == b.screen;
                        let g = &mut mode.groups[src];
                        g.free = true;
                        g.monitor = b.screen;
                        g.x = b.xy.0;
                        g.y = b.xy.1;
                    } else if let Some(n) = a.item {
                        let mut keys = if self.desktop.selected.contains(&(src, n)) { self.desktop.selected.clone() } else { vec![(src, n)] };
                        keys.sort_unstable();
                        keys.dedup();

                        let positions = PANES.with(|v| {
                            v.borrow()
                                .values()
                                .filter(|p| p.page == 0 && (p.name == a.screen || p.name == b.screen))
                                .flat_map(|p| p.zones.iter().filter_map(|z| Some((z.idx?, z.point?.0, z.point?.1))))
                                .collect::<Vec<_>>()
                        });
                        if dst.is_none() && mode.relocate(&positions, &keys, src, b.group, &b.screen, b.xy) {
                            moved = a.screen == b.screen;
                        } else {
                            let mut paths = vec![];
                            for (i, j) in keys.into_iter().rev() {
                                if let Some(g) = mode.groups.get_mut(i) {
                                    if j < g.items.len() {
                                        paths.push(g.items.remove(j));
                                    }
                                }
                            }
                            if let Some(i) = dst {
                                let items = &mut mode.groups[i].items;
                                for path in paths {
                                    items.retain(|x| x != &path);
                                    items.insert(b.pos.min(items.len()), path);
                                }
                            } else {
                                for (j, path) in paths.into_iter().rev().enumerate() {
                                    mode.groups.push(Group::tile(b.screen.clone(), (b.xy.0 + j as i32 % 4 * 98, b.xy.1 + j as i32 / 4 * 110), path));
                                }
                            }
                        }
                    } else {
                        continue;
                    }
                }
                Event::Open(hit) => {
                    if !self.desktop.editing {
                        if let (Some(i), Some(j)) = (hit.group, hit.item) {
                            launch(&d.current().groups[i].items[j], &self.st.apps);
                        }
                    }
                    continue;
                }
                Event::Click(hit, right) => unsafe {
                    let menu = |_: HWND, items: &[String]| {
                        if hit.choice == 0 {
                            let _ = open_menu(&self.gfx, id, &hit, items);
                        }
                        hit.choice
                    };
                    if let Some((e, kind)) = edit {
                        let mut buf = [0; 256];
                        let n = GetWindowTextW(e, &mut buf) as usize;
                        let val = String::from_utf16_lossy(&buf[..n]).trim().to_owned();
                        if !val.is_empty() || kind >= 200000 {
                            match kind {
                                99999 => {
                                    d.current().bar = Some(self.st.cfg.bar.clone());
                                    d.duplicate(val);
                                    d.current().groups.clear();
                                    d.current().covers.clear();
                                }
                                0 => {
                                    d.current().bar = Some(self.st.cfg.bar.clone());
                                    d.duplicate(val)
                                }
                                i if i >= 200000 => d.current().groups[i - 200000].note = val,
                                i if i >= 100000 => {
                                    let a = val.split_whitespace().filter_map(|x| x.parse::<u16>().ok()).collect::<Vec<_>>();
                                    if let Ok(v) = <[u16; 5]>::try_from(a) {
                                        d.current().groups[i - 100000].sizes = v;
                                    } else {
                                        let _ = MessageBoxW(Some(h), w!("Icon · tile · gap · columns · rows\n92 104 12 3 2"), w!("Morph"), MB_OK);
                                    }
                                }
                                1 => d.current().name = val,
                                i => d.current().groups[i - 2].title = val,
                            }
                        }
                    } else {
                        let mut rename = None;
                        let show_catalog = |dest: Option<usize>, catalog: &mut Vec<PathBuf>, names: &HashMap<PathBuf, String>, desk: &Desk| {
                            let mut paths = desktop_files();
                            paths.extend(desk.library.iter().cloned());
                            paths.extend(SYSTEM.map(|(k, _)| PathBuf::from(k)));
                            paths.extend(names.keys().cloned());
                            for m in &desk.modes {
                                for g in &m.groups {
                                    paths.extend(g.items.iter().cloned());
                                }
                            }
                            paths.sort();
                            paths.dedup();
                            let title = |path: &PathBuf| {
                                names.get(path).cloned().or_else(|| system(path).map(str::to_owned)).unwrap_or_else(|| path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned())
                            };
                            paths.sort_by_cached_key(|k| title(k).to_lowercase());
                            let groups = &desk.modes[desk.active].groups;
                            let labels = paths
                                .iter()
                                .map(|k| {
                                    let on = groups.iter().enumerate().any(|(j, g)| dest.is_none_or(|i| i == j) && g.items.contains(k));
                                    format!("{}  {}", if on { "✓" } else { "＋" }, title(k))
                                })
                                .collect::<Vec<_>>();
                            *catalog = paths;
                            let mut next = hit.clone();
                            next.top = 912;
                            next.choice = 0;
                            next.group = dest;
                            let _ = open_menu(&self.gfx, id, &next, &labels);
                        };

                        if hit.top >= 0 {
                            let x = hit.top;
                            if x == 912 {
                                let Some(path) = self.desktop.catalog.get(hit.choice.wrapping_sub(1)).cloned() else { continue };
                                let mode = d.current();
                                if let Some(i) = hit.group {
                                    let Some(g) = mode.groups.get_mut(i).filter(|g| g.card == 0 && !g.loose) else { continue };
                                    if let Some(n) = g.items.iter().position(|x| x == &path) {
                                        g.items.remove(n);
                                    } else {
                                        g.items.push(path);
                                        self.desktop.pages.insert(i, usize::MAX);
                                    }
                                } else if mode.groups.iter().any(|g| g.items.contains(&path)) {
                                    for g in &mut mode.groups {
                                        g.items.retain(|p| p != &path);
                                    }
                                } else {
                                    mode.groups.push(Group::tile(hit.screen, (10, 80), path));
                                }
                            } else if x == 913 {
                                if !d.transfer(hit.group.unwrap(), hit.item.unwrap(), hit.choice - 1, hit.screen) {
                                    continue;
                                }
                            } else if x == 911 {
                                if let Some(g) = hit.group.and_then(|i| d.current().groups.get_mut(i)) {
                                    g.card = hit.choice as u8;
                                }
                            } else if x == 910 {
                                let names = [
                                    duo("Часы и дата", "Clock and date"),
                                    "CPU",
                                    duo("ОЗУ", "RAM"),
                                    "GPU",
                                    duo("Общение", "Communication"),
                                    duo("Проекты", "Projects"),
                                    duo("Игры", "Games"),
                                    duo("Документы", "Documents"),
                                    duo("Своя группа", "Custom group"),
                                    duo("Календарь", "Calendar"),
                                    duo("Заметка", "Note"),
                                    duo("Таймер", "Timer"),
                                    duo("Быстрые настройки", "Quick settings"),
                                ];
                                let Some(&title) = names.get(hit.choice.wrapping_sub(1)) else { continue };
                                let mut g = Group::new(hit.screen.clone(), 10, 84, title);
                                g.keep = true;
                                if hit.choice >= 10 {
                                    g.card = (hit.choice - 5) as u8;
                                } else if hit.choice <= 4 {
                                    g.card = hit.choice as u8;
                                } else {
                                    g.sizes = if hit.choice == 7 { [92, 104, 12, 3, 2] } else { [62, 76, 10, 3, 2] };
                                }
                                let mode = d.current();
                                mode.groups.push(g);
                                PANES.with(|v| {
                                    if let Some(p) = v.borrow().get(&id) {
                                        let slots = mode.slots(&hit.screen, p.grid, p.editing);
                                        if let Some(i) = slots.iter().position(|e| *e == Some(mode.groups.len() - 1)) {
                                            self.desktop.sheets.insert(hit.screen.clone(), i / p.grid.count());
                                        }
                                    }
                                });
                            } else if x < 254 {
                                let labels = d.modes.iter().map(|m| m.name.clone()).collect::<Vec<_>>();
                                let choice = menu(h, &labels);
                                if choice == 0 {
                                    continue;
                                }
                                d.current().bar = Some(self.st.cfg.bar.clone());
                                d.active = choice - 1;
                                apply = d.current().bar.clone();
                                self.desktop.pages.clear();
                            } else if x < 356 {
                                self.desktop.editing = !self.desktop.editing;
                                save = false
                            } else if x < 416 {
                                match menu(
                                    h,
                                    &[
                                        duo("Создать режим из текущего", "Duplicate profile").into(),
                                        duo("Переименовать режим", "Rename profile").into(),
                                        duo("Добавить объекты рабочего стола", "Import desktop").into(),
                                        duo("Удалить режим…", "Remove profile…").into(),
                                        duo("Вернуть значки Windows", "Restore Windows icons").into(),
                                        duo("Отключить рабочий стол Morph", "Disable Morph desktop").into(),
                                        duo("＋ Студия виджетов", "＋ Widget Studio").into(),
                                        duo("Каталог · показать / скрыть", "Catalog · show / hide").into(),
                                        duo("Новый пустой режим", "New blank profile").into(),
                                    ],
                                ) {
                                    8 => {
                                        show_catalog(None, &mut self.desktop.catalog, &self.desktop.names, d);
                                        continue;
                                    }
                                    9 => rename = Some(99999),
                                    7 => {
                                        let mut next = hit.clone();
                                        next.top = 910;
                                        next.choice = 0;
                                        let _ = open_menu(
                                            &self.gfx,
                                            id,
                                            &next,
                                            &[
                                                duo("Часы и дата", "Clock and date"),
                                                "CPU",
                                                duo("ОЗУ", "RAM"),
                                                "GPU",
                                                duo("Общение", "Communication"),
                                                duo("Проекты", "Projects"),
                                                duo("Игры", "Games"),
                                                duo("Документы", "Documents"),
                                                duo("Своя группа", "Custom group"),
                                                duo("Календарь", "Calendar"),
                                                duo("Заметка", "Note"),
                                                duo("Таймер", "Timer"),
                                                duo("Быстрые настройки", "Quick settings"),
                                            ]
                                            .map(String::from),
                                        );
                                        continue;
                                    }
                                    1 => rename = Some(0),
                                    2 => rename = Some(1),
                                    3 => {
                                        let mode = d.current();
                                        for path in desktop_files().into_iter().chain(SYSTEM.map(|(id, _)| PathBuf::from(id))) {
                                            if !mode.groups.iter().any(|g| g.items.contains(&path)) {
                                                mode.groups.push(Group::tile(hit.screen.clone(), (10, 80), path));
                                            }
                                        }
                                    }
                                    4 if d.modes.len() > 1 => {
                                        if MessageBoxW(Some(h), w!("Удалить режим? Файлы останутся на месте."), w!("Morph"), MB_YESNO | MB_DEFBUTTON2) != IDYES {
                                            continue;
                                        }
                                        d.modes.remove(d.active);
                                        d.repair();
                                        self.desktop.pages.clear();
                                    }
                                    5 => {
                                        self.set(|c| c.search.hide_icons = false);
                                        restore();
                                        continue;
                                    }
                                    6 => {
                                        self.set(|c| c.search.desktop = false);
                                        continue;
                                    }
                                    _ => continue,
                                }
                            } else if x < 490 {
                                shift(self.desktop.sheets.entry(hit.screen).or_default(), if right { -1 } else { 1 });
                                save = false
                            } else if w > 740 && !self.desktop.editing {
                                use smooth_platform::media::Cmd;
                                let action = if !self.st.cfg.general.cards {
                                    Act::Open(crate::state::What::Start)
                                } else if x < 666 {
                                    if self.st.timer.is_none() {
                                        Act::Focus
                                    } else if right {
                                        Act::TimerStop
                                    } else {
                                        Act::TimerPause
                                    }
                                } else if self.st.track.is_some() {
                                    Act::Media(if right { Cmd::Next } else { Cmd::Toggle })
                                } else {
                                    Act::Open(crate::state::What::Quick(crate::state::Quick::Main))
                                };
                                self.act(action, At { monitor: hit.monitor, slot: Slot::Sheet, from: Default::default(), x: 0., y: 0. });
                                continue;
                            } else {
                                continue;
                            }
                        } else if let Some(i) = hit.group {
                            let active = d.active;
                            let mode = d.current();
                            if let Some(n) = hit.item {
                                if right {
                                    match menu(
                                        h,
                                        &[
                                            "Убрать из профиля".into(),
                                            "Показать в Проводнике".into(),
                                            "В начало".into(),
                                            "Открыть".into(),
                                            "На свободное место".into(),
                                            duo("Выбрать обложку…", "Set cover…").into(),
                                            duo("Системная иконка", "System icon").into(),
                                            duo("Перенести в режим…", "Move to profile…").into(),
                                        ],
                                    ) {
                                        8 => {
                                            let mut next = hit.clone();
                                            next.top = 913;
                                            next.choice = 0;
                                            let labels = d.modes.iter().enumerate().map(|(idx, m)| format!("{}{}", if idx == active { "✓ " } else { "" }, m.name)).collect::<Vec<_>>();
                                            let _ = open_menu(&self.gfx, id, &next, &labels);
                                            continue;
                                        }
                                        6 => {
                                            let (tx, rx) = std::sync::mpsc::channel();
                                            self.desktop.pending = Some((active, mode.groups[i].items[n].clone(), rx));
                                            util::thread("cover", move || {
                                                let _ = tx.send(crate::pick::file());
                                            });
                                            continue;
                                        }
                                        7 => {
                                            mode.covers.remove(&mode.groups[i].items[n]);
                                        }
                                        4 => {
                                            launch(&mode.groups[i].items[n], &self.st.apps);
                                            continue;
                                        }
                                        5 => {
                                            let path = mode.groups[i].items.remove(n);
                                            mode.groups.push(Group::tile(hit.screen, (10, 80), path));
                                        }
                                        1 => {
                                            mode.groups[i].items.remove(n);
                                        }
                                        2 => {
                                            if let Some(p) = mode.groups[i].items[n].parent() {
                                                util::open(&p.to_string_lossy());
                                            }
                                            continue;
                                        }
                                        3 => {
                                            mode.move_item(i, n, i, 0);
                                            self.desktop.pages.insert(i, 0);
                                        }
                                        _ => continue,
                                    }
                                } else {
                                    let key = (i, n);
                                    if !hit.ctrl {
                                        self.desktop.selected.clear();
                                    }
                                    if let Some(j) = self.desktop.selected.iter().position(|&k| k == key) {
                                        self.desktop.selected.remove(j);
                                    } else {
                                        self.desktop.selected.push(key);
                                    }
                                    PANES.with(|v| {
                                        for p in v.borrow_mut().values_mut() {
                                            p.selected = self.desktop.selected.clone();
                                            if let Some(scene) = &p.scene {
                                                for t in &scene.tiles {
                                                    if let Some(k) = t.key {
                                                        let _ = t.mark.SetIsVisible(p.selected.contains(&k));
                                                    }
                                                }
                                            }
                                        }
                                    });
                                    continue;
                                }
                            } else if right {
                                let mut options = vec![duo("Название", "Rename"), duo("Убрать…", "Remove…"), duo("Компактно", "Compact"), duo("Средне", "Medium"), duo("Крупно", "Large")];
                                if mode.groups[i].card == 0 {
                                    options.extend([duo("Свои размеры…", "Custom sizes…"), duo("Каталог приложений…", "App catalog…")]);
                                }
                                if mode.groups[i].card > 0 {
                                    options.extend([duo("Изменить тип", "Change type"), duo("Сброс размера", "Reset size")]);
                                }
                                options.extend([duo("Стекло", "Glass"), duo("Нефрит", "Jade"), duo("Ирис", "Iris"), duo("Янтарь", "Amber")]);
                                match menu(h, &options.into_iter().map(String::from).collect::<Vec<_>>()) {
                                    1 => rename = Some(i + 2),
                                    8..=11 => mode.groups[i].tint = (hit.choice - 8) as u8,
                                    7 if mode.groups[i].card > 0 => mode.groups[i].sizes = [0; 5],
                                    6 if mode.groups[i].card > 0 => {
                                        let mut next = hit.clone();
                                        next.top = 911;
                                        next.choice = 0;
                                        let _ = open_menu(
                                            &self.gfx,
                                            id,
                                            &next,
                                            &[
                                                duo("Часы", "Clock"),
                                                "CPU",
                                                "RAM",
                                                "GPU",
                                                duo("Календарь", "Calendar"),
                                                duo("Заметка", "Note"),
                                                duo("Таймер", "Timer"),
                                                duo("Быстрые настройки", "Quick settings"),
                                            ]
                                            .map(String::from),
                                        );
                                        continue;
                                    }
                                    7 => {
                                        show_catalog(Some(i), &mut self.desktop.catalog, &self.desktop.names, d);
                                        continue;
                                    }
                                    3 => mode.groups[i].sizes = [38, 58, 8, 3, 2],
                                    4 => mode.groups[i].sizes = [62, 76, 10, 3, 2],
                                    5 => mode.groups[i].sizes = [92, 104, 12, 3, 2],
                                    6 => rename = Some(100000 + i),
                                    2 => {
                                        if MessageBoxW(Some(h), w!("Убрать зону без удаления файлов?"), w!("Morph"), MB_YESNO | MB_DEFBUTTON2) != IDYES {
                                            continue;
                                        }
                                        mode.groups.remove(i);
                                        self.desktop.pages.clear();
                                    }
                                    _ => continue,
                                }
                            } else if mode.groups[i].card == 6 {
                                rename = Some(200000 + i);
                            } else if matches!(mode.groups[i].card, 7 | 8) {
                                let action = if mode.groups[i].card == 8 {
                                    Act::Open(crate::state::What::Quick(crate::state::Quick::Main))
                                } else if self.st.timer.is_some() {
                                    Act::TimerPause
                                } else {
                                    Act::Focus
                                };
                                self.act(action, At { monitor: hit.monitor, slot: Slot::Sheet, from: Default::default(), x: 0., y: 0. });
                                continue;
                            } else if hit.header {
                                let pg = self.desktop.pages.entry(i).or_default();
                                let max = PANES.with(|v| v.borrow().get(&id).and_then(|p| p.zones.iter().find(|z| z.idx == Some(i))).map_or(1, |z| z.total));
                                if max <= 1 {
                                    continue;
                                }
                                *pg = (*pg + 1) % max;
                                save = false
                            } else {
                                continue;
                            }
                        } else if self.desktop.editing {
                            let idx = ensure(d.current(), &hit);
                            rename = Some(idx + 2);
                        }
                        if let Some(kind) = rename {
                            let px = |v: i32| (v as f32 * s) as i32;
                            if let Ok(e) = CreateWindowExW(
                                WS_EX_CLIENTEDGE,
                                w!("EDIT"),
                                w!(""),
                                WS_VISIBLE | WS_CHILD | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                                px((w - 302) / 2),
                                px(16),
                                px(302),
                                px(34),
                                Some(h),
                                None,
                                None,
                                None,
                            ) {
                                PANES.with(|v| {
                                    if let Some(p) = v.borrow_mut().get_mut(&id) {
                                        p.editor = Some((e, kind));
                                    }
                                });
                                if kind == 1 || (2..99999).contains(&kind) {
                                    let m = d.current();
                                    let old = if kind == 1 { &m.name } else { &m.groups[kind - 2].title };
                                    let _ = SetWindowTextW(e, &windows::core::HSTRING::from(old));
                                }
                                if kind >= 200000 {
                                    let _ = SetWindowTextW(e, &windows::core::HSTRING::from(&d.current().groups[kind - 200000].note));
                                } else if kind >= 100000 {
                                    let g = &d.current().groups[kind - 100000];
                                    let v = if g.sizes[1] == 0 { [38, 58, 8, 3, 2] } else { g.sizes };
                                    let _ = SetWindowTextW(e, &windows::core::HSTRING::from(v.map(|a| a.to_string()).join(" ")));
                                }
                                let _ = SetForegroundWindow(h);
                                let _ = SetWindowSubclass(e, Some(edit_proc), 1, id as usize);
                                let _ = SetFocus(Some(e));
                            }
                            continue;
                        }
                    }
                },
            }
            if save {
                d.remember_links();
                d.current().groups.retain(|g| !g.loose || !g.items.is_empty());
                self.desktop.selected.clear();
                self.desktop.pages.retain(|k, _| *k < d.modes[d.active].groups.len());
            }
            if save && store::save(&file(), d).is_err() {
                self.say("Morph", "Не удалось сохранить рабочий стол");
            }

            if let Some(bar) = apply {
                self.set(|c| c.bar = bar);
            }
            if moved && reposition(id, self.desktop.data.as_ref().unwrap(), &self.st.cfg.search) {
                if std::env::var_os("MORPH_TIMING").is_some() {
                    let _ = std::fs::write(crate::app::file("last-drop.txt"), format!("drop+save {} us", start.elapsed().as_micros()));
                }
                break;
            }
            self.desktop_refresh();
            break;
        }
    }
}

// Commit ordinary drags without recreating any HWND, painting, reading shell
// icons or reattaching visuals. Structural edits use the persistent target path.
fn reposition(id: isize, desk: &Desk, cfg: &smooth_core::config::SearchCfg) -> bool {
    PANES.with(|v| {
        let mut panes = v.borrow_mut();
        let Some(p) = panes.get_mut(&id) else { return false };
        let mode = &desk.modes[desk.active];
        let slots = mode.slots(&p.name, p.grid, p.editing);
        let points = mode.tiles(&p.name, p.grid, &slots, cfg.tile_gap.min(24) as i32, cfg.snap);
        let Some(scene) = &mut p.scene else { return false };
        if points.iter().filter(|t| t.1 == p.page).count() != p.zones.iter().filter(|z| z.point.is_some()).count() {
            return false;
        }
        for z in &mut p.zones {
            if z.point.is_none() {
                if z.idx.is_none() {
                    return false;
                }
                let Some(j) = slots.iter().position(|s| *s == z.idx) else { return false };
                if j / p.grid.count() != p.page {
                    return false;
                }
                let old = z.pos;
                z.slot = j % p.grid.count();
                let new = mode.groups[z.idx.unwrap()].position(p.grid, z.slot);
                z.pos = new;
                z.delta = (0, 0);
                for tile in scene.tiles.iter_mut().filter(|t| t.key.is_some_and(|k| Some(k.0) == z.idx)) {
                    tile.rest.rect.x += (new.0 - old.0) as f32 * p.s;
                    tile.rest.rect.y += (new.1 - old.1) as f32 * p.s;
                    if tile.glass.move_to(tile.rest, None).is_err() {
                        return false;
                    }
                }
                continue;
            }
            let Some(&(i, _, x, y)) = points.iter().find(|t| Some(t.0) == z.idx && t.1 == p.page) else { return false };
            let Some(t) = scene.tiles.iter_mut().find(|t| t.key == Some((i, 0))) else { return false };
            if z.point != Some((x, y)) {
                z.point = Some((x, y));
                z.delta = (0, 0);
                t.rest.rect.x = (x + 9) as f32 * p.s;
                t.rest.rect.y = (y + 2) as f32 * p.s;
                if t.glass.move_to(t.rest, None).is_err() {
                    return false;
                }
            }
        }
        for p in panes.values_mut() {
            p.selected.clear();
            if let Some(sc) = &p.scene {
                for t in &sc.tiles {
                    let _ = t.mark.SetIsVisible(false);
                }
            }
        }
        unsafe { mask(util::hwnd(id), &panes[&id]) }
    })
}
