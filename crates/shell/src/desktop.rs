//! Morph desktop. Native tool windows, managed by the shell's own STA.
//! Window callbacks enqueue edits so no borrow of App crosses a Win32 callback.
use crate::ui::duo;
use crate::{acts::At, app::App, overlay::Slot, state::Act};
use smooth_core::{
    desktop::{local, Desk, Gesture, Group},
    store,
};
use smooth_platform::util::{self, Monitor};
use std::{
    cell::RefCell,
    collections::HashMap,
    path::PathBuf,
    time::{Duration, Instant},
};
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
// When the activated workspace is above an ordinary window, transparent
// pixels still eat its clicks. Reorder only our own HWNDs, and only if an
// actual window separates them from the desktop host.
pub(crate) fn repair_stack() {
    let ids = PANES.with(|v| v.try_borrow().map(|m| m.keys().copied().collect::<Vec<_>>()).unwrap_or_default());
    if ids.is_empty() {
        return;
    }
    unsafe {
        let Some(view) = list() else { return };
        let host = GetAncestor(view, GA_ROOT);
        if host.is_invalid() {
            return;
        }
        for &id in &ids {
            let surface = util::hwnd(id);
            if IsIconic(surface).as_bool() {
                let _ = ShowWindow(surface, SW_SHOWNOACTIVATE);
            }
        }
        let mut node = host;
        let mut remaining = ids.len();
        let mut conflict = false;
        let mut move_back = Vec::new();
        for _ in 0..512 {
            let Ok(prev) = GetWindow(node, GW_HWNDPREV) else { break };
            node = prev;
            if ids.contains(&util::id(node)) {
                if conflict {
                    move_back.push(node);
                }
                remaining -= 1;
                if remaining == 0 {
                    break;
                }
            } else if IsWindowVisible(node).as_bool() && !IsIconic(node).as_bool() {
                conflict = true;
            }
        }
        for h in move_back {
            let Ok(after) = GetWindow(host, GW_HWNDPREV) else { break };
            if after != h {
                let _ = SetWindowPos(h, Some(after), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER);
            }
        }
    }
}

thread_local! {static NATIVE_MENU: std::cell::Cell<Option<HWND>> = const {std::cell::Cell::new(None)};}
// Only dismiss the desktop menu we explicitly asked the shell view to open.
// Do not send input, release another process's capture or close any window.
unsafe fn finish_native_menu() {
    let Some(owner) = NATIVE_MENU.take() else { return };
    if list().and_then(|v| GetParent(v).ok()) != Some(owner) {
        return;
    }
    let tid = GetWindowThreadProcessId(owner, None);
    let mut info = GUITHREADINFO { cbSize: std::mem::size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    if tid != 0 && GetGUIThreadInfo(tid, &mut info).is_ok() && info.hwndMenuOwner == owner {
        let _ = PostMessageW(Some(owner), WM_CANCELMODE, WPARAM(0), LPARAM(0));
    }
}

// Existing safe route to Explorer's own desktop background menu. Never use
// it as a replacement for a shortcut's or file's context menu.
unsafe fn request_desktop_menu(point: Option<(i32, i32)>) -> bool {
    let Some(l) = list() else { return false };
    let Ok(parent) = GetParent(l) else { return false };
    let (x, y) = point.unwrap_or_else(|| util::cursor());
    let point = (x as u16 as usize) | ((y as u16 as usize) << 16);
    let shell = GetShellWindow();
    if !shell.is_invalid() && GetWindowThreadProcessId(shell, None) == GetWindowThreadProcessId(parent, None) {
        let _ = SetForegroundWindow(shell);
    }
    if PostMessageW(Some(parent), WM_CONTEXTMENU, WPARAM(l.0 as usize), LPARAM(point as isize)).is_ok() {
        NATIVE_MENU.set(Some(parent));
        true
    } else {
        false
    }
}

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
#[path = "widget_art.rs"]
mod widget_art;
struct Zone {
    design: Option<smooth_core::design::Design>,
    picture: Option<Rc<Bitmap>>,
    shots: widget_art::Shots,
    m: smooth_core::desktop::Metrics,
    card: u8,
    pos: (i32, i32),
    tint: u8,
    color: Option<u32>,
    opacity: u8,
    note: String,
    reading: String,
    idx: Option<usize>,
    slot: usize,
    title: String,
    point: Option<(i32, i32)>,
    cells: Vec<smooth_core::desktop::Cell>,
    views: Vec<(Option<[u8; 4]>, Option<u32>)>,
    icons: Vec<(String, Option<Rc<Bitmap>>, Option<[u8; 2]>)>,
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
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_HOVER, TME_LEAVE, TRACKMOUSEEVENT};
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
#[path = "marquee.rs"]
mod marquee;
// Only the mark springs on hover, never the entire desktop surface.
struct Logo {
    layer: Layer,
    zoom: std::cell::Cell<f32>,
    spring: Option<smooth_motion::Spring>,
}
impl Logo {
    fn scale(&self, zoom: f32) {
        if self.zoom.replace(zoom) != zoom {
            let _ = smooth_compose::glass::scale(&self.layer.visual, None, zoom, self.spring, std::time::Duration::ZERO);
        }
    }
}
struct Scene {
    logo: Logo,
    hint: Layer,
    hint_for: std::cell::Cell<i32>,
    marquee: marquee::Marquee,
    root: windows::UI::Composition::ContainerVisual,
    _target: DesktopWindowTarget,
    tiles: Vec<Tile>,
    spring: Option<smooth_motion::Spring>,
}
impl Scene {
    fn clear_hint(&self) {
        if self.hint_for.replace(-1) != -1 {
            let _ = self.hint.visual.SetIsVisible(false);
        }
    }
    fn show_hint(&self, p: &Pane, button: i32, at: i32) -> windows::core::Result<()> {
        if p.fly.is_some() || p.editor.is_some() || self.hint_for.get() == button {
            return Ok(());
        }
        let title: &str = match button {
            MORPH => duo("Меню Morph", "Morph menu"),
            PROFILE => &p.spaces[p.active_space],
            CREATE => duo("Создать пространство", "Create space"),
            SETTINGS => duo("Настройки Morph", "Morph settings"),
            LAYOUT if p.editing => duo("Завершить разметку", "Finish editing"),
            LAYOUT => duo("Разметка зон рабочего стола", "Edit desktop zones"),
            CENTER => duo("Центр управления", "Control Center"),
            PAGE => duo("Следующая страница", "Next page"),
            _ => return Ok(()),
        };
        let w = (title.chars().count() as f32 * 8. + 28.).clamp(122., 338.);
        let x = (at as f32 - w * 0.5).clamp(6., (p.w as f32 - w - 6.).max(6.));
        self.hint.paint(w, 32., p.s, |draw| {
            draw.fill(rect(0., 0., w, 32.), 15., rgb(0x201e20).alpha(0.96));
            draw.stroke(rect(0.5, 0.5, w - 1., 31.), 15., 1., p.accent().alpha(0.35));
            label(draw, title, 9., 5., w - 18., 12., rgb(0xfffafa));
        })?;
        self.hint.visual.SetOffset(windows_numerics::Vector3 { X: x * p.s, Y: 61. * p.s, Z: 0. })?;
        self.hint.visual.SetIsVisible(true)?;
        self.hint_for.set(button);
        Ok(())
    }
}
fn shade(p: &Painter, tint: u8, color: Option<u32>, opacity: u8, w: f32, h: f32, base: u32) {
    let col = color.unwrap_or(match tint {
        1 => 0x074945,
        2 => 0x393161,
        3 => 0x54351f,
        _ => base,
    });
    let a = opacity.clamp(10, 100) as f32 / 100.;
    p.fill_gradient(rect(0., 0., w, h), 22., &[(0., rgb(col).alpha(0.42 * a)), (1., rgb(col).mix(rgb(0), 0.28).alpha(0.60 * a))], false);
    p.stroke(rect(1., 1., w - 2., h - 2.), 21., 1., rgb(0xeaffff).alpha(0.19));
}
fn label(p: &Painter, text: &str, x: f32, y: f32, w: f32, size: f32, color: smooth_core::color::Color) {
    let style = TextStyle { size, weight: 600, align: Align::Center, color, wrap: false };
    let shadow = if color.luminance() < 0.2 { rgb(0xffffff) } else { rgb(0) };
    p.text(text, rect(x, y + 1., w, 22.), TextStyle { color: shadow.alpha(0.88), ..style });
    p.text(text, rect(x, y, w, 22.), style);
}
const SPACE_MARKS: [char; 8] = ['\u{E80F}', '\u{E943}', '\u{E7FC}', '\u{E736}', '\u{E768}', '\u{E734}', '\u{E8B7}', '\u{E91B}'];
fn picture_file(path: &str) -> Option<Rc<Bitmap>> {
    if path.starts_with("@theme-") {
        let p = studio::portable_style::cached(path)?;
        let (w, h, pixels) = p.bgra();
        return Some(Bitmap::new(w, h, pixels));
    }
    if path.len() < 4 {
        return None;
    }
    let px = smooth_platform::image::local_preview(path)?;
    Some(Bitmap::new(px.w, px.h, px.bgra))
}
type SpaceMark = (char, Option<Rc<Bitmap>>);
fn space_icon(name: &str, mark: &str) -> char {
    mark.chars().next().filter(|c| SPACE_MARKS.contains(c)).unwrap_or_else(|| profile_glyph(name))
}
fn draw_mark(p: &Painter, icon: char, pic: Option<&Bitmap>, r: smooth_core::Rect, size: f32, accent: smooth_core::color::Color) {
    if let Some(b) = pic {
        p.image_fit(b, r, 1.)
    } else {
        p.icon(icon, r, size, accent)
    }
}
fn profile_glyph(name: &str) -> char {
    match name {
        "Разработка" | "Development" => '\u{E943}',
        "Игры" | "Games" => '\u{E7FC}',
        "Учёба" | "Study" => '\u{E736}',
        "Отдых" | "Rest" => '\u{E768}',
        _ => '\u{E80F}',
    }
}
#[path = "capsule.rs"]
mod capsule;
use capsule::{CATALOG, CENTER, CENTER_X, CREATE, LAYOUT, MORPH, PAGE, PROFILE, PROFILE_ACTIONS, SETTINGS};
const FLY_TIMER: usize = 2;
const LINK_GRID: i32 = 919;
const LINK_SPACES: i32 = 920;
const LINK_SHAPE: i32 = 921;
const WIDGET_SIZE: i32 = 922;
const WIDGET_TINT: i32 = 923;
const WIDGET_GRID: i32 = 924;

// Flyout IDs are one-based; zero is dismissal. Resolve the item before
// changing membership, since hiding a loose item also removes its group.
fn shortcut_choice(d: &mut Desk, group: usize, item: usize, screen: &str, menu: i32, choice: usize) -> bool {
    let Some(path) = d.modes.get(d.active).and_then(|m| m.groups.get(group)).and_then(|g| g.items.get(item)).cloned() else { return false };
    match (menu, choice) {
        (LINK_GRID, 1) => {
            d.current().tile_snap.remove(&path);
        }
        (LINK_GRID, 2 | 3) => {
            d.current().tile_snap.insert(path, choice == 2);
        }
        (LINK_SHAPE, 1..=3) => {
            d.current().tile_view.entry(path).or_insert([44, 17, 100, 1])[0] = [32, 44, 56][choice - 1];
        }
        (LINK_SHAPE, 4..=7) => {
            d.current().spans.insert(path, SHAPE_SPANS[choice - 4]);
        }
        (LINK_SPACES, n) if (1..=d.modes.len()).contains(&n) => {
            d.visible_link(n - 1, &path, screen, !d.contains_link(n - 1, &path), None);
        }
        _ => return false,
    }
    true
}

#[test]
fn shortcut_flyout_preserves_unrelated_settings_and_other_spaces() {
    let mut d = Desk::default();
    let path = PathBuf::from("Demo.lnk");
    d.visible_link(0, &path, "A", true, None);
    d.current().tile_view.insert(path.clone(), [44, 255, 85, 0]);
    let original = d.clone();
    for (menu, choice) in [(LINK_GRID, 0), (LINK_GRID, 4), (LINK_SHAPE, 8), (LINK_SPACES, 0), (LINK_SPACES, 5)] {
        assert!(!shortcut_choice(&mut d, 0, 0, "A", menu, choice));
    }
    assert_eq!(d, original);
    for (choice, expected) in [(2, Some(true)), (3, Some(false)), (1, None)] {
        assert!(shortcut_choice(&mut d, 0, 0, "A", LINK_GRID, choice));
        assert_eq!(d.current().tile_snap.get(&path).copied(), expected);
    }
    assert!(shortcut_choice(&mut d, 0, 0, "A", LINK_SHAPE, 3));
    assert!(shortcut_choice(&mut d, 0, 0, "A", LINK_SHAPE, 5));
    assert_eq!(d.current().tile_view[&path], [56, 255, 85, 0]);
    assert_eq!(d.current().span(&path), [2, 1]);
    assert!(shortcut_choice(&mut d, 0, 0, "A", LINK_SPACES, 2));
    assert!(d.contains_link(0, &path) && d.contains_link(1, &path));
    assert!(shortcut_choice(&mut d, 0, 0, "A", LINK_SPACES, 1));
    assert!(!d.contains_link(0, &path) && d.contains_link(1, &path));
    assert!(!shortcut_choice(&mut d, 0, 0, "A", LINK_GRID, 2));
    assert_eq!(d.modes[1].span(&path), [1, 1]);
}

#[test]
fn shape_menu_geometry_and_mapping() {
    for (i, c) in (0..7).map(|i| (i, shape_cell(i))) {
        assert!(c.x >= 8. && c.w > 20. && c.x + c.w <= MENU_W as f32 - 8.);
        assert!(c.h > 40.);
        let hit = shape_hit(c.cx() as i32, c.cy() as i32);
        assert_eq!(hit, Some(i));
        assert_eq!(hit.map(|row| row + 1), Some(i + 1));
    }
    let (sizes, tiles) = (shape_cell(0), shape_cell(3));
    assert!(tiles.y >= sizes.y + sizes.h);
    assert_eq!(shape_hit(MENU_W / 2, sizes.y as i32 + sizes.h as i32 + 6), None);
    for (tile, span) in SHAPE_TILES.iter().zip(SHAPE_SPANS) {
        assert_eq!(tile.0, span[0] as f32 * 11.);
        assert_eq!(tile.1, span[1] as f32 * 11.);
    }
}

impl Pane {
    fn accent(&self) -> smooth_core::color::Color {
        let shade = rgb(0x302b2d);
        let c = self.capsule;
        if c.contrast(shade) >= 4.5 {
            c
        } else {
            c.mix(rgb(0xffffff), 0.68)
        }
    }
    fn strip(&self) -> i32 {
        capsule::width(self.center, self.pages)
    }
    fn left(&self) -> i32 {
        (self.w - self.strip()) / 2
    }
    fn caption(&self, layer: &Layer) -> windows::core::Result<()> {
        layer.paint(self.strip() as f32, 44., self.s, |p| {
            let white = rgb(0xf6faff);
            let accent = self.accent();
            let a = rect(0., 0., self.strip() as f32, 44.);
            p.fill_gradient(a, 22., &[(0., rgb(0x292628).alpha(0.78)), (1., rgb(0x171416).alpha(0.63))], true);
            p.stroke(a.inset(0.8, 0.8), 21., 1., white.alpha(0.22));
            let name = &self.spaces[self.active_space];
            let (glyph, image) = &self.marks[self.active_space];
            p.icon('\u{E700}', rect(38., 8., 20., 28.), 13., white);
            let chip = rect(62., 5., 142., 34.);
            p.fill(chip, 17., accent.alpha(0.16));
            p.stroke(chip, 17., 1., accent.alpha(0.32));
            draw_mark(p, *glyph, image.as_deref(), rect(68., 10., 22., 24.), 15., accent);
            label(p, name, 91., 11., 88., 13., white);
            p.icon('\u{E70D}', rect(180., 10., 18., 24.), 11., accent);
            p.icon('\u{E710}', rect(211., 7., 30., 30.), 15., white);
            if self.center {
                p.icon('\u{E9E9}', rect(CENTER_X as f32 + 2., 7., 32., 30.), 16., white)
            }
            if self.pages > 1 {
                label(p, &format!("{}/{}", self.page + 1, self.pages), self.strip() as f32 - 40., 11., 36., 11., white)
            }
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
            let r = if r < 0. {
                (-r).min(w.min(b) as f32 / 2.)
            } else if key.is_some() && self.radius > 0. {
                self.radius.min(w.min(b) as f32 / 2.)
            } else {
                r
            };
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
        // No background card: the pane is the whole desktop and stays
        // transparent, whether or not the native icons are hidden.
        self.caption(make(None, self.left(), 10, self.strip(), 44, 22., (0, 0))?.as_ref())?;
        let logo = Logo { layer: gfx.layer()?, zoom: std::cell::Cell::new(1.), spring: (!self.reduced).then(|| smooth_motion::Spring::new(29., 0.76)) };
        logo.layer.paint(30., 30., s, |p| crate::setup::mark(p, rect(4., 4., 22., 22.), self.accent()))?;
        logo.layer.visual.SetCenterPoint(windows_numerics::Vector3 { X: 15. * s, Y: 15. * s, Z: 0. })?;
        logo.layer.visual.SetOffset(windows_numerics::Vector3 { X: (self.left() + 8) as f32 * s, Y: 17. * s, Z: 0. })?;
        root.Children()?.InsertAtTop(&logo.layer.visual)?;
        let delta = if self.reduced { 0 } else { self.old_space.cmp(&self.active_space) as i32 * 16 };
        make(None, self.left() + 92, 48, 39, 2, 1., (delta, 0))?.paint(39., 2., s, |p| p.fill(rect(0., 0., 39., 2.), 1., self.accent()))?;
        for z in &self.zones {
            let (ax, ay, w, b) = self.section(z);
            let (x, y) = (ax - (self.k * z.delta.0 as f32) as i32, ay - (self.k * z.delta.1 as f32) as i32);
            let loose = z.point.is_some();
            if !loose {
                let layer = make(z.idx.map(|i| (i, usize::MAX)), x, y, w, b, z.design.as_ref().map_or(24., |d| d.radius as f32 * (w as f32 / d.width as f32)), z.delta)?;
                layer.paint(w as f32, b as f32, s, |p| {
                    if z.card == 0 {
                        if let Some(pic) = self.texture.as_deref() {
                            p.image(pic, rect(0., 0., w as f32, b as f32), 22., 1.);
                        }
                    }
                    shade(p, z.tint, z.color, z.opacity, w as f32, b as f32, self.group_rgb);
                    let width = if z.total > 1 { w - 95 } else { w - 24 };
                    label(p, &z.title, 12., 9., width as f32, 15., self.pal.text);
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
            for (j, (name, icon, cover)) in z.icons.iter().enumerate() {
                let cell = z.cells[j];
                let (dx, dy, width, height) = if loose { (9, 2, z.m.area.0 - 18, z.m.area.1 - 30) } else { cell.bounds(z.m) };
                let (style, tint) = z.views[j];
                let [size, radius, alpha, caption] = style.unwrap_or([44, 17, 100, 1]);
                let opacity = alpha.clamp(40, 100) as f32 / 100.;
                let curve = if style.is_some() { -if radius == 255 { width.min(height) as f32 * 0.5 } else { (radius.clamp(1, 32) as f32).min(width.min(height) as f32 * 0.5) } } else { 17. };
                let layer = make(z.idx.map(|i| (i, cell.item)), x + dx, y + dy, width, height, curve, z.delta)?;
                let (a, b) = (width as f32, height as f32);
                let caption_h = if loose { 32. } else { (z.m.pitch - z.m.side).clamp(26, 32) as f32 };
                layer.paint(a, b + caption_h, s, |p| {
                    if let Some(color) = tint {
                        let radius = if style.is_some() { -curve } else { a.min(b).min(42.) * 0.32 };
                        p.fill(rect(0., 0., a, b), radius, rgb(color).alpha(0.7 * opacity));
                    }
                    if let Some(icon) = icon {
                        if let Some(crop) = cover {
                            p.image_at(icon, rect(0., 0., a, b), if style.is_some() { -curve } else { a.min(b).min(42.) * 0.32 }, opacity, *crop);
                        } else {
                            let u = if loose {
                                (size.clamp(28, 56) as f32 * a.min(b) / 64.).min(128.)
                            } else if style.is_some() {
                                (size.clamp(28, 56) as f32).min(a.min(b) - 4.)
                            } else {
                                (z.m.icon as f32 / z.m.side as f32 * a.min(b)).min(128.)
                            };
                            p.image_fit(icon, rect((a - u) / 2., (b - u) / 2., u, u), opacity);
                        }
                    } else {
                        label(p, "?", 0., b / 2. - 11., a, 16., rgb(0xffffff));
                    }
                    if caption == 0 {
                        return;
                    }
                    if p.shared().measure(name, 12., 600, None).0 <= a {
                        label(p, name, 0., b + 2., a, 12., self.pal.text);
                    } else {
                        let style = TextStyle { size: if caption_h >= 30. { 11. } else { 10. }, weight: 600, align: Align::Center, color: self.pal.text, wrap: true };
                        let shadow = if self.pal.text.luminance() < 0.2 { rgb(0xffffff) } else { rgb(0) };
                        p.text(name, rect(0., b + 1., a, caption_h - 1.), TextStyle { color: shadow.alpha(0.94), ..style });
                        p.text(name, rect(0., b, a, caption_h - 1.), style);
                    }
                })?;
            }
        }
        let hint = gfx.layer()?;
        hint.visual.SetIsVisible(false)?;
        root.Children()?.InsertAtTop(&hint.visual)?;
        let marquee = marquee::Marquee::new(c, &root)?;
        target.SetRoot(&root)?;
        Ok(Scene { logo, hint, hint_for: std::cell::Cell::new(-1), marquee, root, _target: target, tiles, spring })
    }
}
fn pointer(id: isize, hit: Option<Hit>, down: bool, offset: (i32, i32)) {
    let top = hit.as_ref().map_or(-1, |h| h.top);
    let key = hit.and_then(|a| Some((a.group?, a.item.unwrap_or(usize::MAX))));
    PANES.with(|v| {
        let Ok(panes) = v.try_borrow() else { return };
        let Some(p) = panes.get(&id) else { return };
        let Some(sc) = &p.scene else { return };
        if down || sc.hint_for.get() != top {
            sc.clear_hint();
        }
        sc.logo.scale(if top == MORPH { 1.12 } else { 1. });
        for tile in &sc.tiles {
            let Some(k) = tile.key else { continue };
            let hot = Some(k) == key;
            let moved = down && (hot || key.is_some_and(|i| (i.1 == usize::MAX && i.0 == k.0) || (p.selected.contains(&i) && p.selected.contains(&k))));
            let _ = tile.glass.press(moved, sc.spring);
            let animate = !p.zones.iter().any(|z| z.idx == Some(k.0) && z.design.as_ref().is_some_and(|d| !d.animate));
            let _ = tile.glass.lift(if animate && hot && !down { -4. * p.s } else { 0. }, sc.spring);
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
    capsule: smooth_core::color::Color,
    leaving: Option<Glass>,
    /// The window a leaving menu fades out in, until `FLY_TIMER` takes it back.
    leaving_host: Option<FlyHost>,
    center: bool,
    large: bool,
    radius: f32,
    group_rgb: u32,
    fly: Option<Flyout>,
    fly_child: Option<Flyout>,
    /// Native Explorer icons share this desktop instead of being hidden:
    /// they stay visible through the transparent pane.
    shared: bool,
    name: String,
    monitor: isize,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    s: f32,
    grid: Grid,
    zones: Vec<Zone>,
    spaces: Vec<String>,
    marks: Vec<SpaceMark>,
    texture: Option<Rc<Bitmap>>,
    active_space: usize,
    old_space: usize,
    editing: bool,
    editor: Option<(HWND, usize)>,
    start: Instant,
    k: f32,
    scene: Option<Scene>,
    reduced: bool,
    /// The motion the pane animates by: Style, Speed and reduced motion.
    motion: smooth_motion::Motion,
    selected: Vec<Key>,
    page: usize,
    pages: usize,
    pal: Palette,
}
#[derive(Clone)]
struct Hit {
    // Screen pixels, independent of drag offsets and per-zone layout.
    press: Option<(i32, i32)>,
    loose: bool,
    ctrl: bool,
    shift: bool,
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
#[path = "studio.rs"]
pub(crate) mod studio;
enum Event {
    Mark(Vec<Key>),
    Selection(Box<studio::Draft>),
    CancelEdit,
    Open(Hit),
    Click(Hit, bool),
    Move(Hit, Hit),
    Add(Hit, Vec<PathBuf>),
    Wheel(Hit, i32),
    WidgetPalette(usize, u32, u8),
}
thread_local! {
 static PANES:RefCell<HashMap<isize,Pane>>=RefCell::new(HashMap::new());
 static QUEUE:RefCell<Vec<(isize,Event)>>=const{RefCell::new(Vec::new())};
 static DRAG:RefCell<Option<Drag>>=const{RefCell::new(None)};
}
impl Pane {
    fn section(&self, z: &Zone) -> (i32, i32, i32, i32) {
        if let Some((x, y)) = z.point {
            return (x + (self.k * z.delta.0 as f32) as i32, y + (self.k * z.delta.1 as f32) as i32, z.m.area.0, z.m.area.1);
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
            press: Some((px, py)),
            loose: false,
            ctrl: false,
            shift: false,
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
        if let Some(action) = capsule::button(x - self.left(), y, self.center, self.pages) {
            hit.top = action;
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
                hit.pos = z.cells.last().map_or(0, |c| c.item + 1);
                for c in &z.cells {
                    let (dx, dy, a, b) = c.bounds(z.m);
                    if (dx..dx + a).contains(&(x - l)) && (dy..dy + b + (z.m.pitch - z.m.side).min(32)).contains(&(y - t)) {
                        hit.pos = c.item;
                        hit.item = Some(c.item);
                        hit.anchor = (x - l - dx - ((a - 82) / 2), y - t - dy - ((b - 64) / 2));
                        break;
                    }
                }
            }
            return Some(hit);
        }
        Some(hit)
    }
}
// An HWND clipped to icons never receives button-down in the gaps.
// The transparent composition target owns its work area; Explorer handles the
// background context menu. Keep the same region while animating and capturing.
unsafe fn mask(h: HWND, _p: &Pane) -> bool {
    IsWindow(Some(h)).as_bool()
}
fn at(x: i32, y: i32) -> Option<Hit> {
    PANES.with(|v| v.borrow().values().find_map(|p| p.hit(x, y)))
}
/// Where a capsule menu's frame unfolds from, in the pane's physical pixels:
/// the press that opened it, or the owning button's place when there was no
/// press. The capsule sits above the menu, so the point may lie above the
/// frame's top edge; it is only kept near the frame, never far to the side.
fn unfold(pressed: Option<(f32, f32)>, menu: (f32, f32), w: f32, scale: f32, button: (f32, f32)) -> (f32, f32) {
    let near = 64. * scale;
    let (x, y) = pressed.unwrap_or(button);
    (((x - menu.0) * scale).clamp(-near, w * scale + near), ((y - menu.1) * scale).clamp(-near, near))
}
#[test]
fn capsule_menus_unfold_from_the_press_not_the_frame() {
    // The ＋ chip: its menu opens under the capsule it belongs to.
    assert_eq!(unfold(Some((111., 30.)), (-37., 64.), MENU_W as f32, 1.5, (111., 64.)), (148. * 1.5, -34. * 1.5));
    // The Morph logo: the frame grows out of the press, above the menu's top.
    assert_eq!(unfold(Some((23., 32.)), (0., 64.), MENU_W as f32, 1., (23., 64.)), (23., -32.));
    // Without a press the owning button's place unfolds instead.
    assert_eq!(unfold(None, (0., 64.), MENU_W as f32, 1.25, (148., 64.)), (185., 0.));
    // A press far outside still unfolds out of the frame, never from afar.
    assert_eq!(unfold(Some((-4000., 9000.)), (0., 64.), MENU_W as f32, 1., (148., 64.)), (-64., 64.));
}

struct Drag {
    owner: isize,
    hit: Hit,
    gesture: Gesture,
    ghost: Option<Ghost>,
    marquee: bool,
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
            if self.target.is_none() {
                if let Ok(c) = self.source.Children() {
                    let _ = c.Remove(&self.host);
                }
                PANES.with(|v| {
                    if let Ok(panes) = v.try_borrow() {
                        if let Some(p) = panes.get(&(self.h.0 as isize)) {
                            mask(self.h, p);
                        }
                    }
                });
            } else {
                let _ = DestroyWindow(self.h);
            }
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
        // One display: move a single parent visual, no transient window or target.
        if PANES.with(|v| v.borrow().len() == 1) {
            let h = util::hwnd(id);
            let mut ghost = Self { source, host: root.clone(), parts: vec![], h, target: None, origin: (0, 0) };
            ghost.source.Children()?.InsertAtTop(&root)?;
            SetWindowRgn(h, None, false);
            for (part, _) in items {
                ghost.source.Children()?.Remove(&part)?;
                ghost.parts.push(part);
                root.Children()?.InsertAtTop(ghost.parts.last().unwrap())?;
            }
            return Ok(ghost);
        }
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
        let target = match c.cast::<ICompositorDesktopInterop>().and_then(|v| v.CreateDesktopWindowTarget(h, false)) {
            Ok(t) => t,
            Err(e) => {
                let _ = DestroyWindow(h);
                return Err(e);
            }
        };
        ghost.target = Some(target);
        ghost.target.as_ref().unwrap().SetRoot(&root)?;
        for (part, _) in items {
            ghost.source.Children()?.Remove(&part)?;
            ghost.parts.push(part);
            root.Children()?.InsertAtTop(ghost.parts.last().unwrap())?;
        }
        Ok(ghost)
    }
}
/// A menu out in the open: one temporary window shaped to the menu and its
/// shadow, so it shows above ordinary windows. It never activates and is
/// transparent to input; the pane keeps the capture, the focus and every
/// hit-test while it exists. Not topmost — it goes away with the menu.
struct FlyHost {
    h: HWND,
    _target: DesktopWindowTarget,
    root: windows::UI::Composition::ContainerVisual,
}
impl Drop for FlyHost {
    fn drop(&mut self) {
        unsafe {
            if IsWindow(Some(self.h)).as_bool() {
                let _ = DestroyWindow(self.h);
            }
        }
    }
}
impl FlyHost {
    /// `at`: the menu's place on the screen, grown by the reach of its shadow.
    /// `shift`: the menu's origin in the pane's pixels, subtracted from the
    /// visual so it lands in the window exactly where it lay on the pane.
    unsafe fn new(gfx: &Rc<Gfx>, at: (i32, i32, i32, i32), shift: (f32, f32)) -> windows::core::Result<Self> {
        use windows_numerics::Vector3;
        let name = w!("MorphMenuVisual");
        let root = gfx.compositor.CreateContainerVisual()?;
        root.SetOffset(Vector3 { X: -shift.0, Y: -shift.1, Z: 0. })?;
        let interop = gfx.compositor.cast::<ICompositorDesktopInterop>()?;
        let instance = GetModuleHandleW(None)?.into();
        unsafe extern "system" fn passthrough(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            if m == WM_NCHITTEST {
                return LRESULT(HTTRANSPARENT as isize);
            }
            DefWindowProcW(h, m, w, l)
        }
        let _ = RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(passthrough), hInstance: instance, lpszClassName: name, ..Default::default() });
        let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_NOREDIRECTIONBITMAP, name, w!(""), WS_POPUP, at.0, at.1, at.2, at.3, None, None, Some(instance), None)?;
        // Live blur of what the window stands on, as the pane itself does.
        let on = 1u32;
        let _ = windows::Win32::Graphics::Dwm::DwmSetWindowAttribute(h, windows::Win32::Graphics::Dwm::DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const _ as _, 4);
        let target = match interop.CreateDesktopWindowTarget(h, false) {
            Ok(t) => t,
            Err(e) => {
                let _ = DestroyWindow(h);
                return Err(e);
            }
        };
        let host = Self { h, _target: target, root };
        host._target.SetRoot(&host.root)?;
        // Above the windows on the screen now, never above what is topmost.
        SetWindowPos(h, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW)?;
        Ok(host)
    }
    /// Take the whole menu, glass and all, into the window.
    fn adopt(&self, glass: &windows::UI::Composition::ContainerVisual) -> windows::core::Result<()> {
        self.root.Children()?.InsertAtTop(glass)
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
    if (m == WM_KEYDOWN && matches!(w.0, 13 | 27)) || (m == WM_KILLFOCUS && IsWindowVisible(e).as_bool()) {
        let id = owner as isize;
        // A deactivation raised by DestroyWindow must not cancel a later editor.
        if !PANES.with(|v| v.try_borrow().is_ok_and(|p| p.get(&id).and_then(|x| x.editor).is_some_and(|(h, _)| h == e))) {
            return LRESULT(0);
        }
        if m == WM_KILLFOCUS || w.0 == 27 {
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
    if matches!(m, WM_LBUTTONDOWN | WM_RBUTTONDOWN) {
        finish_native_menu();
    }
    if fly_input(h, id, m, w, l) {
        return LRESULT(0);
    }
    if matches!(m, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_KILLFOCUS | WM_CANCELMODE) {
        PANES.with(|v| {
            if let Ok(panes) = v.try_borrow() {
                if let Some(sc) = panes.get(&id).and_then(|p| p.scene.as_ref()) {
                    sc.clear_hint();
                    sc.logo.scale(1.);
                }
            }
        });
    }
    match m {
        WM_NCHITTEST if windows::Win32::UI::Input::KeyboardAndMouse::GetCapture() != h => {
            // In shared mode the space between Morph controls belongs to
            // Explorer. A popup or an active gesture still owns its capture.
            let (x, y) = mouse(h, l, true);
            let pass = PANES.with(|v| v.try_borrow().is_ok_and(|panes| panes.get(&id).is_some_and(|p| {
                p.shared && p.fly.is_none() && p.editor.is_none()
                    && p.hit(x, y).is_none_or(|hit| hit.top < 0 && hit.group.is_none())
            })));
            if pass {
                return LRESULT(HTTRANSPARENT as isize);
            }
            return DefWindowProcW(h, m, w, l);
        }
        WM_PAINT => {
            let _ = ValidateRect(Some(h), None);
        }
        WM_ERASEBKGND => return LRESULT(1),
        // Show Desktop should minimise applications, never the desktop surface.
        WM_SYSCOMMAND if (w.0 as u32 & 0xfff0) == SC_MINIMIZE => return LRESULT(0),
        WM_CLOSE => return LRESULT(0),
        // A click on a transparent background still activates the top-level HWND.
        // Restore its place once Windows has finished the foreground transaction.
        // Keep keyboard focus for Escape and use capture only for the gesture.
        WM_ACTIVATE => {
            let _ = PostMessageW(Some(h), WM_APP + 41, WPARAM(0), LPARAM(0));
        }
        msg if msg == WM_APP + 41 => {
            let _ = SetWindowPos(h, Some(behind(h)), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
        // Wait for button-up before delegating. Explorer must own the whole
        // menu loop and cannot race the remainder of a press on our surface.
        WM_RBUTTONUP => {
            let (x, y) = mouse(h, l, false);
            if at(x, y).is_some_and(|hit| hit.top < 0 && hit.group.is_none()) && PANES.with(|v| v.borrow().get(&id).is_some_and(|p| p.editor.is_none() && !p.shared)) {
                let _ = request_desktop_menu(Some((x, y)));
            }
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MOUSEWHEEL => {
            let (x, y) = mouse(h, l, m == WM_MOUSEWHEEL);
            if let Some(mut hit) = at(x, y) {
                hit.ctrl = w.0 & 8 != 0;
                hit.shift = w.0 & 4 != 0;
                let empty = hit.top < 0 && hit.group.is_none() && PANES.with(|v| v.borrow().get(&id).is_some_and(|p| p.editor.is_none()));
                if empty && m == WM_RBUTTONDOWN && PANES.with(|v| v.borrow().get(&id).is_some_and(|p| !p.shared)) {
                    return LRESULT(0);
                }
                if m == WM_MOUSEWHEEL {
                    send(Event::Wheel(hit, if (w.0 >> 16) as i16 > 0 { -1 } else { 1 }))
                } else if m == WM_RBUTTONDOWN || hit.top >= 0 {
                    if matches!(hit.top, MORPH | PROFILE) && m == WM_RBUTTONDOWN {
                        hit.top = PROFILE_ACTIONS;
                    }
                    send(Event::Click(hit, m == WM_RBUTTONDOWN))
                } else {
                    use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
                    let dpi = GetDpiForWindow(h);
                    let threshold = (GetSystemMetricsForDpi(SM_CXDRAG, dpi), GetSystemMetricsForDpi(SM_CYDRAG, dpi));
                    let _ = SetFocus(Some(h));
                    SetCapture(h);
                    if windows::Win32::UI::Input::KeyboardAndMouse::GetCapture() == h {
                        pointer(id, Some(hit.clone()), true, (0, 0));
                        DRAG.with(|v| *v.borrow_mut() = Some(Drag { owner: id, marquee: empty, hit, gesture: Gesture { start: (x, y), threshold, moving: false }, ghost: None }));
                    }
                }
            }
        }
        WM_MOUSEMOVE => {
            let pt = mouse(h, l, false);
            let active = DRAG.with(|v| v.borrow_mut().take());
            if let Some(mut d) = active {
                let delta = d.gesture.update(pt);
                if d.gesture.moving && d.marquee {
                    marquee::preview(&d, pt, false);
                } else if d.gesture.moving && d.hit.group.is_some() {
                    let first = d.ghost.is_none();
                    if first {
                        d.ghost = Ghost::new(id, &d.hit).ok();
                    }
                    if let Some(g) = &d.ghost {
                        if g.target.is_none() {
                            let _ = g.host.SetOffset(windows_numerics::Vector3 { X: delta.0 as f32, Y: delta.1 as f32, Z: 0. });
                        } else {
                            let _ =
                                SetWindowPos(g.h, Some(HWND_TOP), g.origin.0 + delta.0, g.origin.1 + delta.1, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE | if first { SWP_SHOWWINDOW } else { SWP_NOZORDER });
                        }
                    }
                }
                if windows::Win32::UI::Input::KeyboardAndMouse::GetCapture() == h {
                    DRAG.with(|v| *v.borrow_mut() = Some(d));
                } else {
                    marquee::reset(id);
                    pointer(id, None, false, (0, 0));
                }
            } else {
                let hit = at(pt.0, pt.1);
                let flags = if hit.as_ref().is_some_and(|h| h.top >= 0) { TME_HOVER | TME_LEAVE } else { TME_LEAVE };
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: flags, hwndTrack: h, dwHoverTime: 520 };
                let _ = TrackMouseEvent(&mut t);
                pointer(id, hit, false, (0, 0));
            }
        }
        windows::Win32::UI::Controls::WM_MOUSEHOVER => {
            if DRAG.with(|v| v.borrow().is_none()) {
                let (x, y) = util::cursor();
                PANES.with(|v| {
                    let Ok(panes) = v.try_borrow() else { return };
                    let Some(p) = panes.get(&id) else { return };
                    let Some(hit) = p.hit(x, y) else { return };
                    if let Some(sc) = &p.scene {
                        let _ = sc.show_hint(p, hit.top, local(x, p.x, p.s));
                    }
                });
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
                if d.marquee && d.gesture.moving {
                    let keys = marquee::preview(&d, (x, y), true);
                    send(Event::Mark(keys));
                    return LRESULT(0);
                }
                if d.marquee && !d.hit.ctrl && !d.hit.shift && !PANES.with(|v| v.borrow().get(&id).is_some_and(|p| p.editing)) {
                    send(Event::Mark(vec![]));
                    return LRESULT(0);
                }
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
        WM_CAPTURECHANGED | WM_CANCELMODE | WM_KILLFOCUS | WM_KEYDOWN if m != WM_KEYDOWN || w.0 == 27 => {
            let old = DRAG.with(|v| v.borrow_mut().take_if(|d| d.owner == id));
            if old.is_some() {
                marquee::reset(id);
                if m != WM_CAPTURECHANGED && windows::Win32::UI::Input::KeyboardAndMouse::GetCapture() == h {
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
        WM_TIMER if w.0 == FLY_TIMER => {
            let _ = KillTimer(Some(h), FLY_TIMER);
            PANES.with(|v| {
                let Ok(mut panes) = v.try_borrow_mut() else { return };
                let Some(p) = panes.get_mut(&id) else { return };
                // The leaving menu's own window goes with its last frame.
                let host = p.leaving_host.take();
                let leaving = p.leaving.take();
                if let (Some(old), Some(root)) = (&leaving, p.scene.as_ref().and_then(|s| s.root.Children().ok())) {
                    let _ = root.Remove(&old.root);
                }
                drop(leaving);
                drop(host);
            });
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
    studio::close();
    let panes = PANES.with(|v| std::mem::take(&mut *v.borrow_mut()));
    for (id, _) in panes {
        unsafe {
            let _ = DestroyWindow(util::hwnd(id));
        }
    }
    QUEUE.with(|q| q.borrow_mut().clear());
}
thread_local! {static AWAKE:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
fn awake(on: bool) -> bool {
    use windows::Win32::System::Power::*;
    if AWAKE.with(|s| s.get()) == on {
        return true;
    }
    let request = if on { ES_CONTINUOUS | ES_DISPLAY_REQUIRED } else { ES_CONTINUOUS };
    if unsafe { SetThreadExecutionState(request) }.0 == 0 {
        return false;
    }
    AWAKE.with(|s| s.set(on));
    true
}
pub fn stop() {
    awake(false);
    close();
    restore()
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum ChromeKind {
    #[default]
    Plain,
    Shortcut,
    Widget,
}
#[derive(Default, Clone)]
struct MenuChrome {
    title: Option<String>,
    groups: Vec<usize>,
    submenus: Vec<usize>,
    commands: Vec<usize>,
    dispatch: Vec<usize>,
    kind: ChromeKind,
}
fn submenu_rows(commands: &[usize], menus: &[usize]) -> Vec<usize> {
    commands.iter().enumerate().filter_map(|(row, command)| menus.contains(command).then_some(row)).collect()
}
fn shortcut_commands(windows: bool) -> Vec<usize> {
    let mut commands = vec![1, 2, 3, 4, 5, 6, 7, 13];
    if windows {
        commands.push(15);
    }
    commands
}
fn shortcut_chrome(path: &std::path::Path, windows: bool) -> MenuChrome {
    let commands = shortcut_commands(windows);
    MenuChrome {
        title: path.file_name().map(|v| v.to_string_lossy().into_owned()),
        groups: vec![3, 7],
        submenus: submenu_rows(&commands, &[4, 5, 6, 7]),
        commands,
        dispatch: Vec::new(),
        kind: ChromeKind::Shortcut,
    }
}
fn widget_chrome(title: &str, widget: bool) -> MenuChrome {
    let commands: Vec<usize> = (1..=8).collect();
    let mut menus = vec![3, 5, 8];
    if widget {
        menus.push(4);
    }
    menus.sort_unstable();
    MenuChrome {
        title: Some(title.to_owned()),
        groups: vec![5],
        submenus: submenu_rows(&commands, &menus),
        commands,
        dispatch: Vec::new(),
        kind: ChromeKind::Widget,
    }
}
fn shortcut_spaces_chrome(modes: usize) -> MenuChrome {
    let mut commands: Vec<usize> = (1..=modes).collect();
    let mut dispatch = Vec::new();
    for command in [8, 9, 12] {
        dispatch.push(commands.len());
        commands.push(command);
    }
    MenuChrome {
        title: None,
        groups: vec![modes],
        submenus: vec![modes + 2],
        commands,
        dispatch,
        kind: ChromeKind::Plain,
    }
}
fn shortcut_appearance_chrome(has_cover: bool) -> MenuChrome {
    let mut commands = vec![16, 10, 11];
    let mut submenus = Vec::new();
    if has_cover {
        commands.push(14);
        submenus.push(3);
    }
    MenuChrome { title: None, groups: vec![1], submenus, commands, dispatch: Vec::new(), kind: ChromeKind::Shortcut }
}
fn has_windows_file_menu(path: &std::path::Path) -> bool {
    path.is_absolute() && system(path).is_none() && app_id(path).is_none() && path.exists()
}
// Bind to the item itself, never Explorer's desktop background or current selection.
unsafe fn windows_file_menu(h: HWND, path: &std::path::Path) -> windows::core::Result<()> {
    use windows::core::{Error, HSTRING, PCSTR};
    let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None)?;
    let context: IContextMenu = item.BindToHandler(None, &BHID_SFUIObject)?;
    let popup = CreatePopupMenu()?;
    let status = context.QueryContextMenu(popup, 0, 1, 0x7fff, CMF_NORMAL);
    if status.is_err() || GetMenuItemCount(Some(popup)) <= 0 {
        let _ = DestroyMenu(popup);
        return Err(Error::new(E_FAIL, "No shell commands for this item"));
    }
    let (x, y) = util::cursor();
    let _ = SetForegroundWindow(h);
    let command = TrackPopupMenu(popup, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY, x, y, Default::default(), h, None).0;
    let _ = DestroyMenu(popup);
    if !(1..=0x7fff).contains(&command) {
        return Ok(());
    }
    // Shell verbs are offsets from idCmdFirst; zero is the first verb, not cancellation.
    context.InvokeCommand(&CMINVOKECOMMANDINFO {
        cbSize: std::mem::size_of::<CMINVOKECOMMANDINFO>() as u32,
        hwnd: h,
        lpVerb: PCSTR((command - 1) as usize as *const u8),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    })
}
fn menu_action_glyph(kind: ChromeKind, command: usize) -> char {
    match (kind, command) {
        (ChromeKind::Shortcut, 1) => '\u{E8E5}',
        (ChromeKind::Shortcut, 2) => '\u{E70F}',
        (ChromeKind::Shortcut, 3) => '\u{E8B7}',
        (ChromeKind::Shortcut, 4) => '\u{E71D}',
        (ChromeKind::Shortcut, 5) => '\u{E7F4}',
        (ChromeKind::Shortcut, 6) => '\u{E771}',
        (ChromeKind::Shortcut, 7) => '\u{E707}',
        (ChromeKind::Shortcut, 8) => '\u{E70E}',
        (ChromeKind::Shortcut, 9) => '\u{E8A7}',
        (ChromeKind::Shortcut, 10) => '\u{E8B9}',
        (ChromeKind::Shortcut, 11) => '\u{E713}',
        (ChromeKind::Shortcut, 12) => '\u{E77B}',
        (ChromeKind::Shortcut, 13) => '\u{E74D}',
        (ChromeKind::Shortcut, 14) => '\u{E8B9}',
        (ChromeKind::Shortcut, 15) => '\u{E8A7}',
        (ChromeKind::Shortcut, 16) => '\u{E771}',
        (ChromeKind::Widget, 1) => '\u{E70F}',
        (ChromeKind::Widget, 2) => '\u{E70F}',
        (ChromeKind::Widget, 3) => '\u{E7F4}',
        (ChromeKind::Widget, 4) => '\u{E71D}',
        (ChromeKind::Widget, 5) => '\u{E771}',
        (ChromeKind::Widget, 6) => '\u{E8C8}',
        (ChromeKind::Widget, 7) => '\u{E74D}',
        (ChromeKind::Widget, 8) => '\u{E70F}',
        _ => '\u{E712}',
    }
}
const WIDGET_GLYPHS: [char; 11] = ['\u{E823}', '\u{E950}', '\u{E7F4}', '\u{E7F8}', '\u{E787}', '\u{E70B}', '\u{E916}', '\u{E713}', '\u{E9D9}', '\u{E8D6}', '\u{E790}'];
struct Flyout {
    title_mark: SpaceMark,
    marks: Vec<SpaceMark>,
    accent: smooth_core::color::Color,
    active: Option<usize>,
    cols: usize,
    step: i32,
    hit: Hit,
    items: Vec<String>,
    layer: Layer,
    glass: Glass,
    /// The temporary window this menu is shown in, above ordinary windows.
    host: Option<FlyHost>,
    x: i32,
    y: i32,
    rows: usize,
    offset: usize,
    hover: Option<usize>,
    scale: f32,
    submenus: Vec<usize>,
    commands: Vec<usize>,
    dispatch: Vec<usize>,
    title: Option<String>,
    groups: Vec<usize>,
    kind: ChromeKind,
    active_child: Option<usize>,
    picker: Option<studio::WidgetPicker>,
    cards: Vec<studio::WidgetCard>,
    gallery_my: bool,
    /// The gallery search: what has been typed, whether its field holds the
    /// keyboard, and the rows of the open tab that survive the filter —
    /// indices into `items`, so the choices they carry stay stable.
    query: String,
    search: bool,
    matches: Vec<usize>,
}
const MENU_W: i32 = 296;
const MENU_MARGIN: i32 = 8;
const MENU_TITLE_H: i32 = 32;
const MENU_STEP_COMPACT: i32 = 34;
const GALLERY_TABS_H: i32 = 30;
const GALLERY_ROWS: usize = 4;
const PICKER_H: i32 = 348;
const PICKER_X: f32 = 14.;
const PICKER_W: f32 = 268.;
const PICKER_SV_Y: f32 = 46.;
const PICKER_SV_H: f32 = 116.;
const PICKER_HUE_Y: f32 = 176.;
const PICKER_HUE_H: f32 = 12.;
const PICKER_HEX_Y: f32 = 204.;
const PICKER_HEX_W: f32 = 104.;
const PICKER_HEX_H: f32 = 30.;
const PICKER_SWATCH_Y: f32 = 219.;
const PICKER_OPACITY_Y: f32 = 274.;
const PICKER_BUTTON_Y: f32 = 304.;
const PICKER_BUTTON_H: f32 = 32.;
const SHAPE_H: i32 = 148;
const SHAPE_SIZES: [f32; 3] = [18., 26., 34.];
const SHAPE_TILES: [(f32, f32); 4] = [(11., 11.), (22., 11.), (11., 22.), (22., 22.)];
const SHAPE_SPANS: [[u8; 2]; 4] = [[1, 1], [2, 1], [1, 2], [2, 2]];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FlyKey {
    Stay,
    Back,
    CloseAll,
    Select(usize),
    Choose(usize),
    Open(usize),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FlyClick {
    Outside,
    KeepChild(usize),
    ChildRow(usize),
    ParentOpen(usize),
    ParentChoose(usize),
}
fn menu_row(x: i32, y: i32, cols: usize, step: i32, rows: usize, offset: usize, count: usize, title_h: i32) -> Option<usize> {
    if cols == 0 || step <= 0 || !(0..MENU_W).contains(&x) {
        return None;
    }
    let y = y - 8 - title_h;
    if y < 0 {
        return None;
    }
    let local = (y / step) as usize * cols + x as usize * cols / MENU_W as usize;
    if local >= rows {
        return None;
    }
    let item = local + offset;
    (item < count).then_some(item)
}
// LINK_SHAPE child geometry: one row of three size previews (choices 1..=3),
// a separator, then a row of four shape tiles (choices 4..=7). The same cells
// drive drawing and hit-testing, so mouse, hover and keyboard stay in sync.
fn shape_cell(i: usize) -> smooth_core::Rect {
    let (x0, gap) = (12., 8.);
    let inner = MENU_W as f32 - 2. * x0;
    if i < 3 {
        let w = (inner - 2. * gap) / 3.;
        rect(x0 + i as f32 * (w + gap), 8., w, 66.)
    } else {
        let w = (inner - 3. * gap) / 4.;
        rect(x0 + (i - 3) as f32 * (w + gap), 90., w, 48.)
    }
}
fn shape_hit(x: i32, y: i32) -> Option<usize> {
    let (x, y) = (x as f32, y as f32);
    (0..7).find(|&i| {
        let c = shape_cell(i);
        x >= c.x && x < c.x + c.w && y >= c.y && y < c.y + c.h
    })
}
/// The rows of a gallery tab that survive the search: indices into the tab's
/// rows, so the choices they carry stay stable while their places shift.
fn gallery_filter(items: &[String], query: &str) -> Vec<usize> {
    let q = query.trim().to_lowercase();
    items.iter().enumerate().filter(|(_, name)| name.to_lowercase().contains(&q)).map(|(i, _)| i).collect()
}
fn child_origin(row: (i32, i32, i32, i32), pane: (i32, i32), child: (i32, i32)) -> (i32, i32) {
    let (row_x, row_y, row_w, _) = row;
    let (pane_w, pane_h) = pane;
    let (child_w, child_h) = child;
    let max_x = (pane_w - child_w - MENU_MARGIN).max(MENU_MARGIN);
    let right = row_x + row_w;
    let left = row_x - child_w;
    let x = if right <= max_x {
        right.max(MENU_MARGIN)
    } else if left >= MENU_MARGIN {
        left
    } else {
        let preferred = if row_x + row_w / 2 > pane_w / 2 { left } else { right };
        preferred.clamp(MENU_MARGIN, max_x)
    };
    let max_y = (pane_h - child_h - MENU_MARGIN).max(MENU_MARGIN);
    (x, row_y.clamp(MENU_MARGIN, max_y))
}
fn fly_key(key: usize, focus: Option<usize>, count: usize, cols: usize, submenus: &[usize], has_child: bool) -> FlyKey {
    if count == 0 {
        return FlyKey::CloseAll;
    }
    if key == 27 {
        return if has_child { FlyKey::Back } else { FlyKey::CloseAll };
    }
    if key == 37 {
        if has_child {
            return FlyKey::Back;
        }
        if cols == 1 {
            return FlyKey::CloseAll;
        }
    }
    if matches!(key, 13 | 32) {
        return match focus {
            Some(i) if i < count && submenus.contains(&i) => FlyKey::Open(i),
            Some(i) if i < count => FlyKey::Choose(i),
            _ => FlyKey::Stay,
        };
    }
    if key == 39 {
        if let Some(i) = focus.filter(|i| *i < count && submenus.contains(i)) {
            return FlyKey::Open(i);
        }
    }
    match capsule::key_target(key, focus, count, cols) {
        Some(i) => FlyKey::Select(i),
        None => FlyKey::Stay,
    }
}
fn fly_click(has_child: bool, root_row: Option<usize>, child_row: Option<usize>, submenus: &[usize], active_child: Option<usize>) -> FlyClick {
    if has_child {
        if let Some(r) = child_row {
            return FlyClick::ChildRow(r);
        }
        if let Some(r) = root_row {
            if submenus.contains(&r) {
                return if active_child == Some(r) { FlyClick::KeepChild(r) } else { FlyClick::ParentOpen(r) };
            }
            return FlyClick::ParentChoose(r);
        }
        return FlyClick::Outside;
    }
    match root_row {
        Some(r) if submenus.contains(&r) => FlyClick::ParentOpen(r),
        Some(r) => FlyClick::ParentChoose(r),
        None => FlyClick::Outside,
    }
}
fn fly_row(f: &Flyout, p: &Pane, cx: i32, cy: i32) -> Option<usize> {
    if f.picker.is_some() {
        return None;
    }
    let x = ((cx - p.x) as f32 / p.s) as i32 - f.x;
    let y = ((cy - p.y) as f32 / p.s) as i32 - f.y;
    if f.hit.top == LINK_SHAPE && f.items.len() == 7 {
        return shape_hit(x, y);
    }
    menu_row(x, y, f.cols, f.step, f.rows, f.offset, f.listed(), f.title_h())
}
fn fly_contains(f: &Flyout, p: &Pane, cx: i32, cy: i32) -> bool {
    let x = ((cx - p.x) as f32 / p.s) as i32 - f.x;
    let y = ((cy - p.y) as f32 / p.s) as i32 - f.y;
    (0..MENU_W).contains(&x) && y >= 0 && y < f.height()
}
fn fly_picker_point(f: &Flyout, p: &Pane, cx: i32, cy: i32) -> (f32, f32) {
    (((cx - p.x) as f32 / p.s) - f.x as f32, ((cy - p.y) as f32 / p.s) - f.y as f32)
}
fn picker_swatch_hit(x: f32, y: f32) -> Option<usize> {
    if (PICKER_SWATCH_Y - 10. ..= PICKER_SWATCH_Y + 10.).contains(&y) {
        for i in 0..studio::WidgetPicker::swatches().len() {
            let cx = PICKER_X + 117. + i as f32 * 20.;
            if (x - cx).abs() <= 10. {
                return Some(i);
            }
        }
    }
    None
}
fn child_hit(root: &Flyout, child: &Flyout, row: usize) -> Hit {
    let mut hit = if child.dispatch.contains(&row) { root.hit.clone() } else { child.hit.clone() };
    // A gallery row is a place in the filtered list; the choice it carries is
    // read through the row behind that place, which the filtering never moves.
    let row = if child.hit.top == 911 && !child.cards.is_empty() { child.matches.get(row).copied().unwrap_or(row) } else { row };
    hit.choice = child.command(row);
    hit
}
fn fly_dismiss_on_loss(message: u32, target: usize, self_window: usize) -> bool {
    match message {
        // WM_KILLFOCUS carries the new focus HWND in wParam; WM_CAPTURECHANGED
        // carries the new capture HWND in lParam. Null or another window means
        // the menu really lost ownership.
        WM_CAPTURECHANGED | WM_KILLFOCUS => target != self_window,
        WM_CANCELMODE => true,
        _ => false,
    }
}
fn dismiss_child(p: &mut Pane) {
    if let Some(child) = p.fly_child.take() {
        if let Some(scene) = &p.scene {
            if let Ok(root) = scene.root.Children() {
                let _ = root.Remove(&child.glass.root);
            }
        }
    }
    if let Some(parent) = p.fly.as_mut() {
        parent.active_child = None;
    }
}
unsafe fn dismiss_root(p: &mut Pane, h: HWND) {
    dismiss_child(p);
    let Some(f) = p.fly.take() else { return };
    if let Some(scene) = &p.scene {
        scene.logo.scale(1.);
        // Collapse on the way out: `content_out` fades the frame away and
        // the timer takes the menu's window back once the fade has played.
        // Reduced motion collapses at once and never arms the timer.
        let out = p.motion.content_out();
        let back = (out.as_millis() as u32).saturating_add(24);
        if !out.is_zero() && f.glass.pop_out(out).is_ok() && SetTimer(Some(h), FLY_TIMER, back, None) != 0 {
            // The fade plays out in the menu's own window, which stays
            // until `FLY_TIMER` takes both back.
            p.leaving = Some(f.glass);
            p.leaving_host = f.host;
            return;
        }
        drop(f.host);
        if let Ok(root) = scene.root.Children() {
            let _ = root.Remove(&f.glass.root);
        }
    }
    let _ = mask(h, p);
}
fn submenu_state(item: &str) -> (bool, &str) {
    if let Some(label) = item.strip_prefix("✓  ") {
        (true, label)
    } else {
        (false, item.strip_prefix("    ").unwrap_or(item))
    }
}
#[test]
fn submenu_rows_keep_space_names() {
    assert_eq!(submenu_state("✓  Work"), (true, "Work"));
    assert_eq!(submenu_state("    ✓ Work"), (false, "✓ Work"));
    assert_eq!(submenu_state("✓   Work"), (true, " Work"));
    assert_eq!(submenu_state(""), (false, ""));
}
#[test]
fn gallery_search_keeps_stable_ids() {
    let items: Vec<String> = ["Часы", "Погода", "Календарь"].into_iter().map(String::from).collect();
    // Without a query every row of the tab is a candidate.
    assert_eq!(gallery_filter(&items, ""), [0, 1, 2]);
    // The match ignores case and spacing; the result is the row's original
    // place, which is the identity its choice is read through.
    assert_eq!(gallery_filter(&items, "по"), [1]);
    assert_eq!(gallery_filter(&items, "ПО"), [1]);
    assert_eq!(gallery_filter(&items, "  кал  "), [2]);
    assert!(gallery_filter(&items, "нет такова").is_empty());
}
impl Flyout {
    fn title_h(&self) -> i32 {
        if self.title.is_some() {
            if self.hit.top == 911 && !self.cards.is_empty() {
                MENU_TITLE_H + GALLERY_TABS_H
            } else {
                MENU_TITLE_H
            }
        } else {
            0
        }
    }
    fn height(&self) -> i32 {
        if self.picker.is_some() {
            PICKER_H
        } else if self.hit.top == LINK_SHAPE && self.items.len() == 7 {
            SHAPE_H
        } else {
            16 + self.title_h() + self.rows.div_ceil(self.cols) as i32 * self.step
        }
    }
    fn command(&self, row: usize) -> usize {
        self.commands.get(row).copied().filter(|c| *c > 0).unwrap_or(row + 1)
    }
    /// How many rows the list holds. The gallery folds the filtered-out ones
    /// away, so scrolling and the keyboard only ever see what is shown.
    fn listed(&self) -> usize {
        if self.hit.top == 911 && !self.cards.is_empty() {
            self.matches.len()
        } else {
            self.items.len()
        }
    }
    fn set_gallery_tab(&mut self, personal: bool) -> bool {
        let visible = self
            .cards
            .iter()
            .filter(|c| (c.choice >= 11) == personal)
            .map(|c| (c.title.clone(), c.choice))
            .collect::<Vec<_>>();
        if visible.is_empty() {
            return false;
        }
        self.gallery_my = personal;
        self.items = visible.iter().map(|(title, _)| title.clone()).collect();
        self.commands = visible.iter().map(|(_, choice)| *choice).collect();
        self.groups.clear();
        self.offset = 0;
        self.hover = Some(0);
        self.refilter();
        true
    }
    /// Re-apply the search to the rows of the open tab. The query outlives a
    /// switch of tab; the page always starts over.
    fn refilter(&mut self) {
        self.matches = gallery_filter(&self.items, &self.query);
    }
    fn scroll(&mut self, delta: i32) -> bool {
        let max = self.listed().saturating_sub(self.rows);
        let next = self.offset.saturating_add_signed(delta as isize).min(max);
        if next == self.offset {
            return false;
        }
        self.offset = next;
        self.hover = None;
        let _ = self.paint();
        true
    }
    fn indicator(&self, p: &Painter, i: usize, on: bool, selected: bool, row: smooth_core::Rect) {
        let accent = self.accent;
        let ink = if on || selected { accent } else { rgb(0xf9f5f3).alpha(0.65) };
        let glyph = rect(row.x + 13., row.y, 26., row.h);
        let (x, y) = (glyph.cx(), glyph.cy());
        if on && !selected {
            p.fill(row.inset(5., 0.), 12., accent.alpha(0.13));
        }
        match self.hit.top {
            LINK_GRID | WIDGET_GRID => {
                p.stroke(glyph.center(16., 16.), 8., 1.6, ink);
                if on {
                    p.circle(x, y, 4.5, accent);
                }
            }
            LINK_SPACES => {
                if let Some((mark, pic)) = self.marks.get(i) {
                    let check = rect(row.right() - 33., y - 8.5, 17., 17.);
                    if on {
                        p.fill(check, 4., accent);
                        p.icon('\u{E73E}', check, 11., rgb(0x211c1b));
                    } else {
                        p.stroke(check, 4., 1.4, ink);
                    }
                    draw_mark(p, *mark, pic.as_deref(), glyph.center(24., 24.), 16., ink);
                } else if i < self.commands.len() {
                    p.icon(menu_action_glyph(ChromeKind::Shortcut, self.command(i)), glyph, 16., ink);
                }
            }
            LINK_SHAPE | WIDGET_SIZE if i < 3 => {
                let side = [10., 14., 18.][i];
                p.stroke(glyph.center(side, side), 3., 1.6, ink);
            }
            LINK_SHAPE => {
                let (w, h) = [(9., 9.), (18., 9.), (9., 18.), (18., 18.)][(i - 3).min(3)];
                p.stroke(glyph.center(w, h), 3., 1.6, ink);
                if w > 9. {
                    p.fill(rect(x - 0.5, y - h / 2., 1., h), 0., ink);
                }
                if h > 9. {
                    p.fill(rect(x - w / 2., y - 0.5, w, 1.), 0., ink);
                }
            }
            WIDGET_SIZE => p.icon('\u{E70F}', glyph, 15., ink),
            WIDGET_TINT => {
                if let Some(&tint) = [0x28262a, 0x1d3936, 0x302e44, 0x4e3230].get(i) {
                    p.circle(x, y, 9., rgb(tint));
                    p.stroke(glyph.center(21., 21.), 10.5, 1.5, ink);
                }
            }
            911 => {
                if let Some(&icon) = WIDGET_GLYPHS.get(i) {
                    p.icon(icon, glyph, 16., ink);
                }
            }
            _ => {}
        }
    }
    fn paint_shape(&self, p: &Painter) {
        let fg = rgb(0xf9f5f3);
        let accent = self.accent;
        p.fill(rect(12., 80., (MENU_W - 24) as f32, 1.), 0., fg.alpha(0.12));
        for i in 0..7 {
            let c = shape_cell(i);
            let (on, label) = submenu_state(&self.items[i]);
            let hovered = self.hover == Some(i);
            if on {
                p.stroke(c, 12., 1.6, accent);
            }
            if hovered {
                p.fill(c, 12., accent.alpha(0.12));
            }
            let ink = if on || hovered { accent } else { fg.alpha(0.68) };
            if i < 3 {
                let side = SHAPE_SIZES[i];
                draw_mark(p, self.title_mark.0, self.title_mark.1.as_deref(), rect(c.cx() - side / 2., c.y + 24. - side / 2., side, side), side, ink);
                p.text(label, rect(c.x, c.y + 48., c.w, 16.), TextStyle { size: 11.5, weight: 600, align: Align::Center, color: ink, wrap: false });
            } else {
                let (w, h) = SHAPE_TILES[i - 3];
                p.stroke(rect(c.cx() - w / 2., c.y + 13. - h / 2., w, h), 3., 1.5, ink);
                if w > 11. {
                    p.fill(rect(c.cx() - 0.5, c.y + 13. - h / 2., 1., h), 0., ink);
                }
                if h > 11. {
                    p.fill(rect(c.cx() - w / 2., c.y + 12.5, w, 1.), 0., ink);
                }
                let span = SHAPE_SPANS[i - 3];
                p.text(&format!("{} × {}", span[0], span[1]), rect(c.x, c.y + 30., c.w, 15.), TextStyle { size: 11., weight: 600, align: Align::Center, color: ink, wrap: false });
            }
        }
    }
    fn paint_picker(&self, p: &Painter, picker: &studio::WidgetPicker) {
        let fg = rgb(0xf9f5f3);
        let dim = fg.alpha(0.62);
        let accent = self.accent;
        let s = picker.spectrum();
        let plane = rect(PICKER_X, PICKER_SV_Y, PICKER_W, PICKER_SV_H);
        p.fill_gradient(plane, 10., &[(0., rgb(0xffffff)), (1., smooth_core::color::Color::from_hsl(s.h * 360., 1., 0.5))], true);
        p.fill_gradient(plane, 10., &[(0., rgb(0).alpha(0.)), (1., rgb(0))], false);
        p.stroke(plane, 10., 1., fg.alpha(0.22));
        let mx = PICKER_X + PICKER_W * s.s;
        let my = PICKER_SV_Y + PICKER_SV_H * (1. - s.v);
        p.circle(mx, my, 8., rgb(0).alpha(0.55));
        p.circle(mx, my, 6.5, rgb(0xffffff));
        p.circle(mx, my, 4.8, rgb(picker.color));
        let stops = [0xff0000, 0xffff00, 0x00ff00, 0x00ffff, 0x0000ff, 0xff00ff, 0xff0000];
        let spectrum: Vec<_> = stops.iter().enumerate().map(|(i, c)| (i as f32 / 6., rgb(*c))).collect();
        p.fill_gradient(rect(PICKER_X, PICKER_HUE_Y, PICKER_W, PICKER_HUE_H), 6., &spectrum, true);
        let hx = PICKER_X + PICKER_W * s.h;
        p.circle(hx, PICKER_HUE_Y + PICKER_HUE_H * 0.5, 7., rgb(0));
        p.circle(hx, PICKER_HUE_Y + PICKER_HUE_H * 0.5, 5., rgb(0xffffff));
        let field = rect(PICKER_X, PICKER_HEX_Y, PICKER_HEX_W, PICKER_HEX_H);
        let editing = picker.hex_active();
        p.fill(field, 8., if editing { accent.alpha(0.18) } else { rgb(0x120f10).alpha(0.55) });
        p.stroke(field, 8., 1., if editing { accent } else { fg.alpha(0.22) });
        p.text(&picker.hex_display(), field.inset(9., 0.), TextStyle { size: 13., weight: 600, align: Align::Left, color: fg, wrap: false });
        for (i, &c) in studio::WidgetPicker::swatches().iter().enumerate() {
            let x = PICKER_X + 117. + i as f32 * 20.;
            p.circle(x, PICKER_SWATCH_Y, 7.5, fg.alpha(0.25));
            p.circle(x, PICKER_SWATCH_Y, 6.5, rgb(c));
            if c == picker.color {
                p.stroke(rect(x - 8.5, PICKER_SWATCH_Y - 8.5, 17., 17.), 8.5, 1.4, accent);
            }
        }
        p.text(&duo("Прозрачность", "Opacity"), rect(PICKER_X, 246., 150., 18.), TextStyle { size: 12., weight: 600, align: Align::Left, color: dim, wrap: false });
        let pct = format!("{} %", picker.opacity);
        p.text(&pct, rect(196., 246., 86., 18.), TextStyle { size: 12., weight: 650, align: Align::Right, color: accent, wrap: false });
        p.fill(rect(PICKER_X, PICKER_OPACITY_Y, PICKER_W, 6.), 3., fg.alpha(0.16));
        let ratio = (picker.opacity.saturating_sub(10) as f32) / 90.;
        let amount = PICKER_W * ratio;
        p.fill(rect(PICKER_X, PICKER_OPACITY_Y, amount.max(1.), 6.), 3., accent);
        let kx = PICKER_X + amount;
        p.circle(kx, PICKER_OPACITY_Y + 3., 7., rgb(0));
        p.circle(kx, PICKER_OPACITY_Y + 3., 5.5, accent);
        let apply = rect(PICKER_X, PICKER_BUTTON_Y, 126., PICKER_BUTTON_H);
        let cancel = rect(PICKER_X + 140., PICKER_BUTTON_Y, 128., PICKER_BUTTON_H);
        p.fill(apply, 10., accent);
        p.text(&duo("Применить", "Apply"), apply, TextStyle { size: 13., weight: 650, align: Align::Center, color: rgb(0x211c1b), wrap: false });
        p.fill(cancel, 10., rgb(0xcfffff).alpha(0.10));
        p.stroke(cancel, 10., 1., fg.alpha(0.22));
        p.text(&duo("Отмена", "Cancel"), cancel, TextStyle { size: 13., weight: 550, align: Align::Center, color: fg, wrap: false });
    }
    fn paint(&self) -> windows::core::Result<()> {
        self.layer.paint(MENU_W as f32, self.height() as f32, self.scale, |p| {
            let title_h = self.title_h() as f32;
            if let Some(title) = &self.title {
                draw_mark(p, self.title_mark.0, self.title_mark.1.as_deref(), rect(16., 11., 20., 20.), 17., self.accent);
                p.text(title, rect(46., 7., 220., 28.), TextStyle { size: 16., weight: 650, align: Align::Left, color: rgb(0xf9f5f3), wrap: false });
                p.fill(rect(12., 37., (MENU_W - 24) as f32, 1.), 0., rgb(0xcfffff).alpha(0.12));
            }
            if let Some(picker) = &self.picker {
                self.paint_picker(p, picker);
                return;
            }
            if self.hit.top == 911 && !self.cards.is_empty() {
                let fg = rgb(0xf9f5f3);
                let accent = self.accent;
                let tab_w = 90.;
                for (idx, (label, personal)) in [("Библиотека", false), ("Мои", true)].into_iter().enumerate() {
                    let tr = rect(12. + idx as f32 * tab_w, 40., tab_w, 23.);
                    let active = self.gallery_my == personal;
                    p.fill(tr, 9., if active { accent.alpha(0.18) } else { rgb(0xcfffff).alpha(0.05) });
                    if active {
                        p.fill(rect(tr.x + 18., tr.bottom() - 2., tr.w - 36., 2.), 1., accent);
                    }
                    p.text(label, tr, TextStyle { size: 12.5, weight: 600, align: Align::Center, color: if active { accent } else { fg.alpha(0.64) }, wrap: false });
                }
                let field = rect(200., 40., (MENU_W as f32 - 24.) - 188., 23.);
                p.fill(field, 8., if self.search { accent.alpha(0.16) } else { rgb(0xcfffff).alpha(0.06) });
                p.stroke(field, 8., 1., if self.search { accent } else { fg.alpha(0.22) });
                p.icon('\u{E721}', rect(field.x + 7., field.y, 18., field.h), 12., fg.alpha(0.6));
                if self.query.is_empty() {
                    p.text(&duo("Поиск", "Search"), rect(field.x + 26., field.y, field.w - 32., field.h), TextStyle { size: 11.5, weight: 500, align: Align::Left, color: fg.alpha(0.5), wrap: false });
                } else {
                    p.text(&self.query, rect(field.x + 26., field.y, field.w - 32., field.h), TextStyle { size: 12., weight: 550, align: Align::Left, color: fg, wrap: false });
                }
                for (row, &i) in self.matches.iter().skip(self.offset).take(self.rows).enumerate() {
                    let choice = self.command(i);
                    let Some(card) = self.cards.iter().find(|c| c.choice == choice) else { continue };
                    let name = &self.items[i];
                    let y = 8. + title_h + row as f32 * self.step as f32;
                    let r = rect(8., y, (MENU_W - 16) as f32, self.step as f32 - 6.);
                    let hovered = self.hover == Some(self.offset + row);
                    p.fill(r, 13., if hovered { accent.alpha(0.18) } else { rgb(0xcfffff).alpha(0.06) });
                    if card.selected {
                        p.stroke(r, 13., 1.3, accent);
                    }
                    let face = rect(r.x + 8., r.y + 8., 60., r.h - 16.);
                    studio::paint_widget_preview(p, card, face, accent);
                    let title_color = if hovered || card.selected { accent } else { fg };
                    p.text(name, rect(r.x + 78., r.y + 8., r.w - 106., 21.), TextStyle { size: 13.5, weight: 600, align: Align::Left, color: title_color, wrap: false });
                    p.text(card.subtitle, rect(r.x + 78., r.y + 30., r.w - 106., 18.), TextStyle { size: 11.5, weight: 450, align: Align::Left, color: fg.alpha(0.58), wrap: false });
                    if card.selected {
                        p.icon('\u{E73E}', rect(r.right() - 26., r.y + (r.h - 18.) * 0.5, 18., 18.), 12., accent);
                    }
                }
                if self.matches.is_empty() {
                    p.text(duo("Ничего не найдено", "No matches"), rect(12., 8. + title_h, MENU_W as f32 - 24., 44.),
                        TextStyle { size: 13., weight: 450, align: Align::Center, color: fg.alpha(0.65), wrap: false });
                }
                return;
            }
            if self.hit.top == LINK_SHAPE && self.items.len() == 7 {
                self.paint_shape(p);
                return;
            }
            for (row, name) in self.items.iter().skip(self.offset).take(self.rows).enumerate() {
                let i = self.offset + row;
                let y = 8. + title_h + (row / self.cols) as f32 * self.step as f32;
                let width = MENU_W as f32 / self.cols as f32;
                let x = (row % self.cols) as f32 * width;
                let height = self.step as f32 - 4.;
                if self.groups.contains(&i) && row > 0 {
                    p.fill(rect(12., y - 2., (MENU_W - 24) as f32, 1.), 0., rgb(0xcfffff).alpha(0.10));
                }
                if self.cols > 1 {
                    p.fill(rect(x + 4., y, width - 8., height), 16., rgb(0xcfffff).alpha(0.09));
                }
                let selected = self.hover == Some(i);
                let submenu = matches!(self.hit.top, LINK_GRID | LINK_SPACES | LINK_SHAPE | WIDGET_SIZE | WIDGET_TINT | WIDGET_GRID | 911);
                let (on, name) = if submenu { submenu_state(name) } else { (false, name.as_str()) };
                if selected {
                    p.fill(rect(x + 5., y, width - 10., height), 12., self.accent.alpha(0.18));
                }
                let color = if selected { self.accent } else { rgb(0xf9f5f3) };
                let ink = if selected { self.accent } else { rgb(0xf9f5f3).alpha(0.65) };
                let inset = if self.hit.top == MORPH {
                    let cmd = self.command(i);
                    if cmd == 8 {
                        let (ox, oy) = (x + 26., y + height * 0.5);
                        for (dx, dy) in [(-4., -4.), (4., -4.), (-4., 4.), (4., 4.)] {
                            p.fill(rect(ox + dx - 3., oy + dy - 3., 6., 6.), 1., self.accent);
                        }
                    } else {
                        p.icon(capsule::menu_glyph(cmd.saturating_sub(1)), rect(x + 13., y, 26., height), 16., self.accent);
                    }
                    if self.submenus.contains(&i) || cmd == 4 {
                        p.icon('\u{E76C}', rect(x + width - 40., y, 28., height), 13., self.accent)
                    }
                    46.
                } else if self.hit.top == PROFILE {
                    let active = self.active == Some(i);
                    if active && !selected {
                        p.fill(rect(x + 5., y, width - 10., height), 12., self.accent.alpha(0.13))
                    }
                    if let Some((glyph, pic)) = self.marks.get(i) {
                        draw_mark(p, *glyph, pic.as_deref(), rect(x + 13., y + (height - 24.) * 0.5, 24., 24.), 16., self.accent);
                    }
                    if active {
                        p.icon('\u{E73E}', rect(x + width - 40., y, 28., height), 15., self.accent)
                    }
                    46.
                } else if submenu {
                    self.indicator(p, i, on, selected, rect(x, y, width, height));
                    46.
                } else if self.kind != ChromeKind::Plain {
                    p.icon(menu_action_glyph(self.kind, self.command(i)), rect(x + 13., y, 26., height), 16., ink);
                    46.
                } else {
                    12.
                };
                if self.submenus.contains(&i) && self.hit.top != MORPH {
                    p.icon('\u{E76C}', rect(x + width - 40., y, 28., height), 13., ink);
                }
                let trailing = if self.kind != ChromeKind::Plain || self.submenus.contains(&i) || matches!(self.hit.top, PROFILE | MORPH | LINK_SPACES) { 45. } else { 8. };
                p.text(
                    name,
                    rect(x + inset, y, width - inset - trailing, height),
                    TextStyle { size: 14., weight: 550, align: Align::Left, color, wrap: false },
                );
            }
        })
    }
}
fn open_menu(gfx: &Rc<Gfx>, id: isize, hit: &Hit, items: &[String]) -> windows::core::Result<()> {
    open_root_menu(gfx, id, hit, items, MenuChrome::default())
}
fn open_root_menu(gfx: &Rc<Gfx>, id: isize, hit: &Hit, items: &[String], chrome: MenuChrome) -> windows::core::Result<()> {
    open_menu_at(gfx, id, hit, items, chrome, false, None, Vec::new())
}
fn open_child_menu(gfx: &Rc<Gfx>, id: isize, hit: &Hit, items: &[String]) -> windows::core::Result<()> {
    open_child_menu_chrome(gfx, id, hit, items, MenuChrome::default())
}
fn open_child_menu_chrome(gfx: &Rc<Gfx>, id: isize, hit: &Hit, items: &[String], chrome: MenuChrome) -> windows::core::Result<()> {
    open_menu_at(gfx, id, hit, items, chrome, true, None, Vec::new())
}
fn open_child_gallery(gfx: &Rc<Gfx>, id: isize, hit: &Hit, items: &[String], chrome: MenuChrome, cards: Vec<studio::WidgetCard>) -> windows::core::Result<()> {
    open_menu_at(gfx, id, hit, items, chrome, true, None, cards)
}
fn open_child_picker(gfx: &Rc<Gfx>, id: isize, hit: &Hit, picker: studio::WidgetPicker) -> windows::core::Result<()> {
    let mut chrome = MenuChrome::default();
    chrome.title = Some(duo("Цвет и прозрачность", "Colour and opacity").into());
    let items = [String::new()];
    open_menu_at(gfx, id, hit, &items, chrome, true, Some(picker), Vec::new())
}
fn open_menu_at(gfx: &Rc<Gfx>, id: isize, hit: &Hit, items: &[String], chrome: MenuChrome, child: bool, picker: Option<studio::WidgetPicker>, cards: Vec<studio::WidgetCard>) -> windows::core::Result<()> {
    if items.is_empty() && picker.is_none() {
        return Ok(());
    }
    let (cx, cy) = util::cursor();
    let mut opened = false;
    PANES.with(|v| -> windows::core::Result<()> {
        let mut panes = v.borrow_mut();
        let Some(p) = panes.get_mut(&id) else { return Ok(()) };
        if child && p.fly.is_none() {
            return Ok(());
        }
        let Some(scene) = &p.scene else { return Ok(()) };
        let s = p.s;
        let parent_row = if child {
            let row = p.fly.as_ref().map_or(0, |f| f.hover.or(f.active_child).unwrap_or(0));
            if let Some(old) = p.fly_child.take() {
                if let Ok(root) = scene.root.Children() {
                    let _ = root.Remove(&old.glass.root);
                }
            }
            if let Some(parent) = p.fly.as_mut() {
                parent.active_child = None;
            }
            Some(row)
        } else {
            let old_leaving = p.leaving.take();
            let old_leaving_host = p.leaving_host.take();
            let old_child = p.fly_child.take();
            let old_fly = p.fly.take();
            if let Ok(root) = scene.root.Children() {
                if let Some(old) = old_leaving {
                    let _ = root.Remove(&old.root);
                }
                if let Some(old) = &old_child {
                    let _ = root.Remove(&old.glass.root);
                }
                if let Some(old) = &old_fly {
                    let _ = root.Remove(&old.glass.root);
                }
            }
            // Their windows go before the new menu is built, as the visuals
            // used to leave the pane here.
            drop(old_leaving_host);
            drop(old_child);
            drop(old_fly);
            None
        };
        let compact = !child && chrome.kind != ChromeKind::Plain;
        let (cols, step) = match hit.top {
            CENTER => (2, if p.large { 76 } else { 54 }),
            MORPH => (1, 38),
            PROFILE => (1, 43),
            911 if child => (1, 64),
            _ if compact => (1, MENU_STEP_COMPACT),
            _ => (1, 37),
        };
        let gallery = hit.top == 911 && child && !cards.is_empty();
        let title_h = if chrome.title.is_some() {
            if gallery { MENU_TITLE_H + GALLERY_TABS_H } else { MENU_TITLE_H }
        } else {
            0
        };
        let shape = hit.top == LINK_SHAPE && child && items.len() == 7;
        let rows = if picker.is_some() { 0 } else if shape { items.len() } else if gallery { GALLERY_ROWS } else { items.len().min((((p.h - 92 - title_h) / step).max(1) as usize) * cols) };
        let height = if picker.is_some() { PICKER_H } else if shape { SHAPE_H } else { 16 + title_h + rows.div_ceil(cols) as i32 * step };
        let active = (hit.top == PROFILE).then_some(p.active_space);
        let offset = active.map_or(0, |i| i.saturating_sub(rows / 2).min(items.len().saturating_sub(rows)));
        let (x, y) = if let Some(row) = parent_row {
            let Some(parent) = p.fly.as_ref() else { return Ok(()) };
            let local = row.saturating_sub(parent.offset).min(parent.rows.saturating_sub(1));
            let pcols = parent.cols.max(1);
            let row_w = MENU_W / pcols as i32;
            let row_x = parent.x + (local % pcols) as i32 * row_w;
            let row_y = parent.y + 8 + parent.title_h() + (local / pcols) as i32 * parent.step;
            child_origin((row_x, row_y, row_w, parent.step - 4), (p.w, p.h), (MENU_W, height))
        } else {
            let x = (match hit.top {
                PROFILE => p.left() + 111 - 148,
                MORPH | PROFILE_ACTIONS => p.left(),
                CENTER => p.left() + CENTER_X + 17 - 148,
                _ => ((cx - p.x) as f32 / s) as i32 - 48,
            })
            .clamp(MENU_MARGIN, (p.w - MENU_W - MENU_MARGIN).max(MENU_MARGIN));
            let y = (if matches!(hit.top, PROFILE | CENTER | MORPH | PROFILE_ACTIONS) { 64 } else { ((cy - p.y) as f32 / s) as i32 + 8 })
                .clamp(MENU_MARGIN, (p.h - height - MENU_MARGIN).max(MENU_MARGIN));
            (x, y)
        };
        let glass = Glass::new(gfx, (p.w as f32 * s, p.h as f32 * s))?;
        let mut pal = p.pal;
        pal.tint = (rgb(0x302d2f).alpha(0.89), rgb(0x1b191c).alpha(0.94));
        glass.style(&GlassStyle::new(gfx, Backdrop::Live, s, 0.42)?, &pal)?;
        let holder = gfx.compositor.CreateContainerVisual()?;
        let layer = gfx.layer()?;
        holder.Children()?.InsertAtTop(&layer.visual)?;
        glass.above.Children()?.InsertAtTop(&holder)?;
        let w = MENU_W as f32 * s;
        let b = height as f32 * s;
        let end = Shape { rect: rect(x as f32 * s, y as f32 * s, w, b), radius: 19. * s };
        glass.move_to(end, None)?;
        glass.pin(&holder, w, b)?;
        glass.show()?;
        if !p.motion.reduced {
            if child {
                let _ = smooth_compose::glass::fade(&glass.root, Some(0.32), 1., p.motion.content_out(), Duration::ZERO);
            } else {
                // The frame unfolds from the press that opened it; without
                // one, from the owning button's place. `popover` paces the
                // fade, `panel` the growth, both out of the pane's Motion.
                let button = match hit.top {
                    MORPH | PROFILE_ACTIONS => 23.,
                    _ => 148.,
                };
                let pressed = hit.press.map(|(px, py)| ((px - p.x) as f32 / s, (py - p.y) as f32 / s));
                let (ax, ay) = unfold(pressed, (x as f32, y as f32), MENU_W as f32, s, (x as f32 + button, y as f32));
                // Glass positions its body, not its root, within the full pane.
                glass.root.SetCenterPoint(windows_numerics::Vector3 { X: end.rect.x + ax, Y: end.rect.y + ay, Z: 0. })?;
                smooth_compose::glass::fade(&glass.root, Some(0.28), 1., p.motion.popover(), Duration::ZERO)?;
                let start = if matches!(hit.top, MORPH | PROFILE | CENTER | PROFILE_ACTIONS) { 0.18 } else { 0.956 };
                smooth_compose::glass::scale(&glass.root, Some(start), 1., p.motion.panel(), Duration::ZERO)?;
            }
        }
        let mut title = chrome.title;
        let mut title_mark = ('\u{E8A5}', None);
        if title.is_some() || matches!(hit.top, LINK_SHAPE) {
            if let Some(zone) = p.zones.iter().find(|z| z.idx == hit.group) {
                if let Some(item) = hit.item {
                    if let Some((name, icon, _)) = zone.cells.iter().position(|c| c.item == item).and_then(|i| zone.icons.get(i)) {
                        if title.is_some() {
                            title = Some(name.clone());
                        }
                        title_mark.1 = icon.clone();
                    }
                } else if title.is_some() && zone.card > 0 {
                    title_mark.0 = WIDGET_GLYPHS.get(zone.card as usize - 1).copied().unwrap_or('\u{E790}');
                }
            }
        }
        let mut fly = Flyout {
            title_mark,
            marks: p.marks.clone(),
            accent: p.accent(),
            cols,
            step,
            hit: hit.clone(),
            items: items.to_vec(),
            layer,
            glass,
            host: None,
            x,
            y,
            rows,
            offset,
            hover: if child { Some(0) } else { None },
            scale: s,
            submenus: chrome.submenus,
            commands: chrome.commands,
            dispatch: chrome.dispatch,
            title,
            groups: chrome.groups,
            kind: chrome.kind,
            active_child: None,
            picker,
            cards,
            gallery_my: false,
            query: String::new(),
            search: false,
            matches: Vec::new(),
            active,
        };
        if fly.hit.top == 911 && !fly.cards.is_empty() {
            let personal = fly.cards.iter().any(|c| c.selected && c.choice >= 11);
            let _ = fly.set_gallery_tab(personal);
        }
        fly.paint()?;
        // The pane keeps capture and focus. Only the menu and its shadow
        // move into the temporary window, with the pane's physical origin.
        let margin = (34. * s).ceil() as i32;
        let dx = (x as f32 * s).floor() as i32 - margin;
        let dy = (y as f32 * s).floor() as i32 - margin;
        let at = (p.x + dx, p.y + dy, w.ceil() as i32 + margin * 2, b.ceil() as i32 + margin * 2);
        if let Ok(host) = unsafe { FlyHost::new(gfx, at, (dx as f32, dy as f32)) } {
            if host.adopt(&fly.glass.root).is_ok() {
                fly.host = Some(host);
            }
        }
        if fly.host.is_none() {
            scene.root.Children()?.InsertAtTop(&fly.glass.root)?;
        }
        if let Some(row) = parent_row {
            if let Some(parent) = p.fly.as_mut() {
                parent.active_child = Some(row);
            }
            p.fly_child = Some(fly);
        } else {
            scene.clear_hint();
            scene.logo.scale(if matches!(hit.top, MORPH | PROFILE_ACTIONS) { 0.89 } else { 1. });
            p.fly = Some(fly);
        }
        opened = true;
        Ok(())
    })?;
    if !opened {
        return Ok(());
    }
    let h = util::hwnd(id);
    unsafe {
        let _ = KillTimer(Some(h), FLY_TIMER);
        // Opening a child must not reacquire capture/focus already held by the
        // root menu: doing so can emit loss notifications that dismiss both.
        if windows::Win32::UI::Input::KeyboardAndMouse::GetCapture() != h {
            let _ = SetCapture(h);
        }
        if windows::Win32::UI::Input::KeyboardAndMouse::GetFocus() != h {
            let _ = SetFocus(Some(h));
        }
        PANES.with(|v| {
            if let Some(p) = v.borrow().get(&id) {
                mask(h, p);
            }
        });
    }
    Ok(())
}
unsafe fn fly_input(h: HWND, id: isize, m: u32, w: WPARAM, l: LPARAM) -> bool {
    let picker_message = matches!(m, WM_CHAR | WM_LBUTTONUP)
        && PANES.with(|v| {
            v.borrow().get(&id).is_some_and(|p| {
                p.fly_child
                    .as_ref()
                    .and_then(|f| f.picker.as_ref())
                    .is_some_and(|k| if m == WM_CHAR { k.hex_active() } else { k.drag.is_some() })
            })
        });
    // Only the gallery's own field lets plain typing in; any other WM_CHAR is
    // not ours and passes on to whatever it belongs to.
    let search_message = m == WM_CHAR
        && PANES.with(|v| {
            v.borrow().get(&id).is_some_and(|p| {
                p.fly_child.as_ref().is_some_and(|f| f.hit.top == 911 && !f.cards.is_empty() && f.search)
            })
        });
    if !matches!(m, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MOUSEMOVE | WM_MOUSEWHEEL | WM_CAPTURECHANGED | WM_KEYDOWN | WM_CANCELMODE | WM_KILLFOCUS) && !picker_message && !search_message {
        return false;
    }
    let mut release = false;
    let mut pending: Option<Event> = None;
    let handled = PANES.with(|v| {
        let Ok(mut panes) = v.try_borrow_mut() else { return false };
        let Some(p) = panes.get_mut(&id) else { return false };
        if p.fly.is_none() {
            return false;
        }
        let (cx, cy) = if matches!(m, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MOUSEMOVE) { mouse(h, l, false) } else { util::cursor() };
        if p.fly_child.as_ref().is_some_and(|f| f.picker.is_some()) && matches!(m, WM_LBUTTONDOWN | WM_MOUSEMOVE | WM_MOUSEWHEEL | WM_LBUTTONUP | WM_KEYDOWN | WM_CHAR) {
            let (lx, ly) = fly_picker_point(p.fly_child.as_ref().unwrap(), p, cx, cy);
            let mut cancel = false;
            let mut commit = None;
            let mut redraw = false;
            {
                let child = p.fly_child.as_mut().unwrap();
                let target = child.hit.group;
                let picker = child.picker.as_mut().unwrap();
                match m {
                    WM_LBUTTONDOWN => {
                        if lx < 0. || lx >= MENU_W as f32 || ly < 0. || ly >= PICKER_H as f32 {
                            cancel = true;
                        } else if (PICKER_X..PICKER_X + 126.).contains(&lx) && (PICKER_BUTTON_Y..PICKER_BUTTON_Y + PICKER_BUTTON_H).contains(&ly) {
                            if picker.finish_hex() {
                                if let Some(group) = target {
                                    commit = Some((group, picker.color, picker.opacity));
                                } else {
                                    cancel = true;
                                }
                            } else {
                                redraw = true;
                            }
                        } else if (PICKER_X + 140. ..PICKER_X + 268.).contains(&lx) && (PICKER_BUTTON_Y..PICKER_BUTTON_Y + PICKER_BUTTON_H).contains(&ly) {
                            cancel = true;
                        } else if (PICKER_X..PICKER_X + PICKER_W).contains(&lx) && (PICKER_SV_Y..PICKER_SV_Y + PICKER_SV_H).contains(&ly) {
                            picker.set_sv((lx - PICKER_X) / PICKER_W, 1. - (ly - PICKER_SV_Y) / PICKER_SV_H);
                            picker.drag = Some(studio::WidgetDrag::Plane);
                            redraw = true;
                        } else if (PICKER_X..PICKER_X + PICKER_W).contains(&lx) && (PICKER_HUE_Y - 8. ..PICKER_HUE_Y + PICKER_HUE_H + 8.).contains(&ly) {
                            picker.set_hue((lx - PICKER_X) / PICKER_W);
                            picker.drag = Some(studio::WidgetDrag::Hue);
                            redraw = true;
                        } else if (PICKER_X..PICKER_X + PICKER_W).contains(&lx) && (PICKER_OPACITY_Y - 12. ..PICKER_OPACITY_Y + 18.).contains(&ly) {
                            let ratio = ((lx - PICKER_X) / PICKER_W).clamp(0., 1.);
                            picker.set_opacity((10. + ratio * 90.).round() as u8);
                            picker.drag = Some(studio::WidgetDrag::Opacity);
                            redraw = true;
                        } else if (PICKER_X..PICKER_X + PICKER_HEX_W).contains(&lx) && (PICKER_HEX_Y..PICKER_HEX_Y + PICKER_HEX_H).contains(&ly) {
                            picker.begin_hex();
                            redraw = true;
                        } else if let Some(i) = picker_swatch_hit(lx, ly) {
                            picker.set_color(studio::WidgetPicker::swatches()[i]);
                            redraw = true;
                        }
                    }
                    WM_MOUSEMOVE => {
                        if let Some(drag) = picker.drag {
                            match drag {
                                studio::WidgetDrag::Plane => picker.set_sv((lx - PICKER_X) / PICKER_W, 1. - (ly - PICKER_SV_Y) / PICKER_SV_H),
                                studio::WidgetDrag::Hue => picker.set_hue((lx - PICKER_X) / PICKER_W),
                                studio::WidgetDrag::Opacity => {
                                    let ratio = ((lx - PICKER_X) / PICKER_W).clamp(0., 1.);
                                    picker.set_opacity((10. + ratio * 90.).round() as u8);
                                }
                            }
                            redraw = true;
                        }
                    }
                    WM_LBUTTONUP => {
                        if picker.drag.take().is_some() {
                            redraw = true;
                        }
                    }
                    WM_MOUSEWHEEL => {}
                    WM_KEYDOWN => {
                        if w.0 == 27 {
                            cancel = true;
                        } else if w.0 == 13 {
                            // Enter confirms the draft, including a typed HEX once it is valid.
                            if !picker.hex_active() || picker.finish_hex() {
                                if let Some(group) = target {
                                    commit = Some((group, picker.color, picker.opacity));
                                } else {
                                    cancel = true;
                                }
                            } else {
                                redraw = true;
                            }
                        }
                    }
                    WM_CHAR if picker.hex_active() => {
                        match w.0 {
                            8 => picker.hex_backspace(),
                            13 | 27 => {}
                            v => {
                                if let Some(ch) = char::from_u32(v as u32) {
                                    picker.hex_char(ch);
                                }
                            }
                        }
                        redraw = true;
                    }
                    _ => {}
                }
            }
            if redraw {
                if let Some(child) = p.fly_child.as_ref() {
                    let _ = child.paint();
                }
            }
            if cancel || commit.is_some() {
                dismiss_root(p, h);
                release = true;
                if let Some((group, color, opacity)) = commit {
                    pending = Some(Event::WidgetPalette(group, color, opacity));
                }
            }
            return true;
        }
        if m == WM_CHAR {
            if let Some(child) = p.fly_child.as_mut() {
                if child.hit.top == 911 && !child.cards.is_empty() && child.search {
                    match w.0 {
                        8 => {
                            child.query.pop();
                        }
                        13 | 27 => {}
                        v => {
                            if let Some(c) = char::from_u32(v as u32).filter(|c| !c.is_control()) {
                                if child.query.chars().count() < 24 {
                                    child.query.push(c);
                                }
                            }
                        }
                    }
                    // A changed query always starts the list from the top.
                    child.offset = 0;
                    child.hover = None;
                    child.refilter();
                    let _ = child.paint();
                    return true;
                }
            }
        }
        if m == WM_LBUTTONDOWN {
            if let Some(child) = p.fly_child.as_ref().filter(|f| f.hit.top == 911 && !f.cards.is_empty()) {
                let (lx, ly) = fly_picker_point(child, p, cx, cy);
                if (40. ..=63.).contains(&ly) && lx >= 12. && lx <= 192. {
                    let personal = lx >= 102.;
                    if let Some(child) = p.fly_child.as_mut() {
                        if child.gallery_my != personal && child.set_gallery_tab(personal) {
                            child.search = false;
                            let _ = child.paint();
                        }
                    }
                    return true;
                }
                if (40. ..=63.).contains(&ly) && lx >= 200. && lx <= MENU_W as f32 - 12. {
                    if let Some(child) = p.fly_child.as_mut() {
                        if !child.search {
                            child.search = true;
                            let _ = child.paint();
                        }
                    }
                    return true;
                }
            }
        }
        let root_row = p.fly.as_ref().and_then(|f| fly_row(f, p, cx, cy));
        let child_row = p.fly_child.as_ref().and_then(|f| fly_row(f, p, cx, cy));
        match m {
            WM_CAPTURECHANGED | WM_CANCELMODE | WM_KILLFOCUS => {
                let target = if m == WM_CAPTURECHANGED { l.0 as usize } else { w.0 };
                // Ignore self-targeted/stale loss notices; real focus/capture
                // transfers and cancel mode still dismiss immediately.
                if fly_dismiss_on_loss(m, target, h.0 as usize) {
                    dismiss_root(p, h);
                    release = m != WM_CAPTURECHANGED;
                }
            }
            WM_RBUTTONDOWN => {
                dismiss_root(p, h);
                release = true;
            }
            WM_MOUSEWHEEL => {
                let delta = if (w.0 >> 16) as i16 > 0 { -1 } else { 1 };
                let over_child = p.fly_child.as_ref().is_some_and(|f| fly_contains(f, p, cx, cy));
                let over_root = p.fly.as_ref().is_some_and(|f| fly_contains(f, p, cx, cy));
                if p.fly_child.is_some() && (over_child || !over_root) {
                    if let Some(child) = p.fly_child.as_mut() {
                        child.scroll(delta);
                    }
                } else {
                    let changed = match p.fly.as_mut() {
                        Some(root) => root.scroll(delta),
                        None => false,
                    };
                    if changed && p.fly_child.is_some() {
                        dismiss_child(p);
                    }
                }
            }
            WM_MOUSEMOVE => {
                if p.fly_child.is_some() {
                    if let Some(r) = child_row {
                        let changed = match p.fly_child.as_mut() {
                            Some(child) if child.hover != Some(r) => {
                                child.hover = Some(r);
                                true
                            }
                            _ => false,
                        };
                        if changed {
                            if let Some(child) = p.fly_child.as_ref() {
                                let _ = child.paint();
                            }
                        }
                    } else if let Some(r) = root_row {
                        let mut changed = false;
                        let mut close_child = false;
                        if let Some(root) = p.fly.as_mut() {
                            if root.hover != Some(r) {
                                root.hover = Some(r);
                                changed = true;
                            }
                            if root.active_child != Some(r) {
                                close_child = true;
                            }
                        }
                        if changed {
                            if let Some(root) = p.fly.as_ref() {
                                let _ = root.paint();
                            }
                        }
                        if close_child {
                            dismiss_child(p);
                        }
                    }
                } else if let Some(root) = p.fly.as_mut() {
                    if root.hover != root_row {
                        root.hover = root_row;
                        let _ = root.paint();
                    }
                }
            }
            WM_LBUTTONDOWN => {
                let has_child = p.fly_child.is_some();
                let click = match p.fly.as_ref() {
                    Some(root) => fly_click(has_child, root_row, child_row, &root.submenus, root.active_child),
                    None => FlyClick::Outside,
                };
                match click {
                    FlyClick::Outside => {
                        dismiss_root(p, h);
                        release = true;
                    }
                    FlyClick::KeepChild(r) => {
                        if let Some(root) = p.fly.as_mut() {
                            root.hover = Some(r);
                            let _ = root.paint();
                        }
                    }
                    FlyClick::ChildRow(r) => {
                        let open_picker = match (p.fly_child.as_ref(), p.fly.as_ref()) {
                            (Some(child), Some(_)) => child.picker.is_none() && child.hit.top == WIDGET_TINT && matches!(child.command(r), 5 | 6),
                            _ => false,
                        };
                        let (hit, nested) = match (p.fly_child.as_ref(), p.fly.as_ref()) {
                            (Some(child), Some(root)) => (Some(child_hit(root, child, r)), child.submenus.contains(&r)),
                            _ => (None, false),
                        };
                        if open_picker {
                            if let Some(hit) = hit {
                                pending = Some(Event::Click(hit, true));
                            }
                        } else {
                            if nested {
                                dismiss_child(p);
                            } else {
                                dismiss_root(p, h);
                                release = true;
                            }
                            if let Some(hit) = hit {
                                pending = Some(Event::Click(hit, true));
                            }
                        }
                    }
                    FlyClick::ParentOpen(r) => {
                        if has_child {
                            dismiss_child(p);
                        }
                        let hit = match p.fly.as_mut() {
                            Some(root) => {
                                let mut hit = root.hit.clone();
                                hit.choice = root.command(r);
                                root.hover = Some(r);
                                Some(hit)
                            }
                            None => None,
                        };
                        if let Some(hit) = hit {
                            if let Some(root) = p.fly.as_ref() {
                                let _ = root.paint();
                            }
                            pending = Some(Event::Click(hit, true));
                        }
                    }
                    FlyClick::ParentChoose(r) => {
                        let hit = match p.fly.as_ref() {
                            Some(root) => {
                                let mut hit = root.hit.clone();
                                hit.choice = root.command(r);
                                Some(hit)
                            }
                            None => None,
                        };
                        dismiss_root(p, h);
                        if let Some(hit) = hit {
                            pending = Some(Event::Click(hit, true));
                        }
                        release = true;
                    }
                }
            }
            WM_KEYDOWN => {
                if let Some(child) = p.fly_child.as_mut() {
                    if child.hit.top == 911 && !child.cards.is_empty() && child.search {
                        // While the field holds the keyboard: Escape clears what
                        // is typed or lets the field go, Enter lets it go, and
                        // the backspace waits for its WM_CHAR. Arrows and
                        // everything else belong to the list, not the field.
                        if w.0 == 27 {
                            if child.query.is_empty() {
                                child.search = false;
                            } else {
                                child.query.clear();
                                child.offset = 0;
                                child.hover = None;
                                child.refilter();
                            }
                            let _ = child.paint();
                            return true;
                        }
                        if w.0 == 13 {
                            child.search = false;
                            let _ = child.paint();
                            return true;
                        }
                        // fly_key closes an empty list. Keep accepting characters
                        // while the query has no matches, including after a tab change.
                        if w.0 == 8 || (child.matches.is_empty() && w.0 != 9) {
                            return true;
                        }
                    }
                }
                if w.0 == 9 {
                    if let Some(child) = p.fly_child.as_mut() {
                        if child.hit.top == 911 && !child.cards.is_empty() {
                            let personal = !child.gallery_my;
                            if child.set_gallery_tab(personal) {
                                child.search = false;
                                let _ = child.paint();
                            }
                            return true;
                        }
                    }
                }
                let has_child = p.fly_child.is_some();
                let (focus, count, cols, submenus) = if let Some(child) = p.fly_child.as_ref() {
                    (child.hover.or(child.active), child.listed(), child.cols, child.submenus.clone())
                } else if let Some(root) = p.fly.as_ref() {
                    (root.hover.or(root.active), root.listed(), root.cols, root.submenus.clone())
                } else {
                    (None, 0, 1, Vec::new())
                };
                match fly_key(w.0, focus, count, cols, &submenus, has_child) {
                    FlyKey::Stay => {}
                    FlyKey::Back => {
                        if has_child {
                            dismiss_child(p);
                        } else {
                            dismiss_root(p, h);
                            release = true;
                        }
                    }
                    FlyKey::CloseAll => {
                        dismiss_root(p, h);
                        release = true;
                    }
                    FlyKey::Select(i) => {
                        if has_child {
                            if let Some(child) = p.fly_child.as_mut() {
                                child.offset = child.offset.min(i).max((i + 1).saturating_sub(child.rows));
                                child.hover = Some(i);
                                let _ = child.paint();
                            }
                        } else if let Some(root) = p.fly.as_mut() {
                            root.offset = root.offset.min(i).max((i + 1).saturating_sub(root.rows));
                            root.hover = Some(i);
                            let _ = root.paint();
                        }
                    }
                    FlyKey::Open(i) => {
                        if has_child {
                            let hit = match (p.fly_child.as_ref(), p.fly.as_ref()) {
                                (Some(child), Some(root)) if child.submenus.contains(&i) => Some(child_hit(root, child, i)),
                                _ => None,
                            };
                            if hit.is_some() {
                                dismiss_child(p);
                                pending = hit.map(|hit| Event::Click(hit, true));
                            }
                        } else if let Some(root) = p.fly.as_mut() {
                            root.offset = root.offset.min(i).max((i + 1).saturating_sub(root.rows));
                            root.hover = Some(i);
                            let _ = root.paint();
                            let mut hit = root.hit.clone();
                            hit.choice = root.command(i);
                            pending = Some(Event::Click(hit, true));
                        }
                    }
                    FlyKey::Choose(i) => {
                        let hit = if has_child {
                            match (p.fly_child.as_ref(), p.fly.as_ref()) {
                                (Some(child), Some(root)) => Some(child_hit(root, child, i)),
                                _ => None,
                            }
                        } else {
                            p.fly.as_ref().map(|root| {
                                let mut hit = root.hit.clone();
                                hit.choice = root.command(i);
                                hit
                            })
                        };
                        dismiss_root(p, h);
                        if let Some(hit) = hit {
                            pending = Some(Event::Click(hit, true));
                        }
                        release = true;
                    }
                }
            }
            _ => {}
        }
        if let Some(Event::Click(hit, _)) = &mut pending {
            hit.press = matches!(m, WM_LBUTTONDOWN | WM_RBUTTONDOWN).then_some((cx, cy));
        }
        true
    });
    if let Some(event) = pending {
        QUEUE.with(|q| q.borrow_mut().push((id, event)));
    }
    if release && windows::Win32::UI::Input::KeyboardAndMouse::GetCapture() == h {
        let _ = ReleaseCapture();
    }
    handled
}
#[test]
fn flyout_rows_preserve_selection_across_scroll_and_grid() {
    assert_eq!(menu_row(20, 8 + MENU_TITLE_H + 5, 1, 38, 3, 0, 3, MENU_TITLE_H), Some(0));
    assert_eq!(menu_row(20, 8 + MENU_TITLE_H + 38 + 5, 1, 38, 3, 0, 3, MENU_TITLE_H), Some(1));
    assert_eq!(menu_row(20, 8 + MENU_TITLE_H + 2 * 38 + 5, 1, 38, 2, 0, 3, MENU_TITLE_H), None);
    assert_eq!(menu_row(20, 8 + 5, 1, 37, 4, 2, 10, 0), Some(2));
    assert_eq!(menu_row(200, 8 + 5, 2, 54, 9, 0, 9, 0), Some(1));
    assert_eq!(menu_row(200, 8 + 54 + 5, 2, 54, 9, 0, 9, 0), Some(3));
    assert_eq!(menu_row(200, 8 + 4 * 54 + 5, 2, 54, 9, 0, 9, 0), None);
    assert_eq!(menu_row(-1, 10, 1, 37, 4, 0, 4, 0), None);
}
#[test]
fn child_menu_opens_beside_row_or_clamped_to_edges() {
    let pane = (1000, 700);
    let child = (MENU_W, 200);
    assert_eq!(child_origin((100, 100, MENU_W, 34), pane, child), (396, 100));
    assert_eq!(child_origin((500, 100, MENU_W, 34), pane, child), (204, 100));
    assert_eq!(child_origin((100, 650, MENU_W, 34), pane, child), (396, 492));
    let narrow = (430, 330);
    let (x, y) = child_origin((60, 300, MENU_W, 34), narrow, (MENU_W, 120));
    assert_eq!(x, 430 - MENU_W - MENU_MARGIN);
    assert_eq!(y, 330 - 120 - MENU_MARGIN);
    assert!((MENU_MARGIN..=430 - MENU_W - MENU_MARGIN).contains(&x));
    assert!((MENU_MARGIN..=330 - 120 - MENU_MARGIN).contains(&y));
}
#[test]
fn flyout_keys_go_back_confirm_or_close() {
    let subs = [2usize, 4];
    assert_eq!(fly_key(27, Some(1), 5, 1, &subs, true), FlyKey::Back);
    assert_eq!(fly_key(37, Some(1), 5, 1, &subs, true), FlyKey::Back);
    assert_eq!(fly_key(27, Some(1), 5, 1, &subs, false), FlyKey::CloseAll);
    assert_eq!(fly_key(37, Some(1), 5, 1, &subs, false), FlyKey::CloseAll);
    assert_eq!(fly_key(39, Some(2), 5, 1, &subs, false), FlyKey::Open(2));
    assert_eq!(fly_key(13, Some(2), 5, 1, &subs, false), FlyKey::Open(2));
    assert_eq!(fly_key(13, Some(3), 5, 1, &subs, false), FlyKey::Choose(3));
    assert_eq!(fly_key(40, Some(0), 5, 1, &subs, false), FlyKey::Select(1));
    assert_eq!(fly_key(39, Some(0), 9, 2, &[], false), FlyKey::Select(1));
    assert_eq!(fly_key(37, Some(1), 9, 2, &[], false), FlyKey::Select(0));
    assert_eq!(fly_key(13, None, 5, 1, &subs, false), FlyKey::Stay);
}
#[test]
fn widget_tint_child_rows_open_picker_while_root_stays() {
    let rows = [4usize, 5];
    assert_eq!(fly_key(13, Some(4), 6, 1, &rows, true), FlyKey::Open(4));
    assert_eq!(fly_key(39, Some(5), 6, 1, &rows, true), FlyKey::Open(5));
    assert_eq!(fly_key(13, Some(3), 6, 1, &rows, true), FlyKey::Choose(3));
}
#[test]
fn widget_palette_draft_cancel_and_apply_target_selected_group() {
    let mut selected = Group::new(String::new(), 8, 82, "Selected");
    selected.card = 5;
    let mut other = Group::new(String::new(), 8, 300, "Other");
    other.card = 5;
    let before_selected = (selected.tint, selected.widget_color, selected.widget_opacity);
    let before_other = (other.tint, other.widget_color, other.widget_opacity);

    let mut draft = studio::new_widget_picker(&selected);
    assert_eq!((draft.color, draft.opacity), (0x28262a, 100));
    draft.set_color(0x123456);
    draft.set_opacity(44);
    // Escape/cancel drops the draft without mutating any widget.
    drop(draft);
    assert_eq!((selected.tint, selected.widget_color, selected.widget_opacity), before_selected);
    assert_eq!((other.tint, other.widget_color, other.widget_opacity), before_other);

    // Opacity-only apply preserves the tint and leaves the other widget alone.
    let mut picker = studio::new_widget_picker(&selected);
    picker.set_opacity(55);
    assert!(studio::apply_widget_palette(&mut selected, picker.color, picker.opacity));
    assert_eq!((selected.tint, selected.widget_color, selected.widget_opacity), (before_selected.0, None, Some(55)));
    assert_eq!((other.tint, other.widget_color, other.widget_opacity), before_other);

    picker.set_color(0x123456);
    assert!(studio::apply_widget_palette(&mut selected, picker.color, picker.opacity));
    assert_eq!((selected.tint, selected.widget_color, selected.widget_opacity), (before_selected.0, Some(0x123456), Some(55)));
    assert_eq!((other.tint, other.widget_color, other.widget_opacity), before_other);

    // Canvas commits go to design only, leaving suspended built-in overrides untouched.
    let original = smooth_core::design::Design::preset(2);
    let mut canvas = Group::new(String::new(), 8, 460, "Canvas");
    canvas.card = 11;
    canvas.design = Some(original.clone());
    let mut canvas_picker = studio::new_widget_picker(&canvas);
    canvas_picker.set_opacity(40);
    assert!(studio::apply_widget_palette(&mut canvas, canvas_picker.color, canvas_picker.opacity));
    let design = canvas.design.as_ref().unwrap();
    assert_eq!(design.opacity, 40);
    assert_eq!(design.fill, original.fill);
    assert_eq!(canvas.widget_color, None);
    assert_eq!(canvas.widget_opacity, None);
}
#[test]
fn only_one_child_is_active_and_parent_switch_replaces_it() {
    let subs = [2usize, 4];
    assert_eq!(fly_click(false, Some(2), None, &subs, None), FlyClick::ParentOpen(2));
    assert_eq!(fly_click(false, Some(3), None, &subs, None), FlyClick::ParentChoose(3));
    assert_eq!(fly_click(false, None, None, &subs, None), FlyClick::Outside);
    assert_eq!(fly_click(true, Some(4), None, &subs, Some(2)), FlyClick::ParentOpen(4));
    assert_eq!(fly_click(true, Some(2), None, &subs, Some(2)), FlyClick::KeepChild(2));
    assert_eq!(fly_click(true, Some(3), None, &subs, Some(2)), FlyClick::ParentChoose(3));
    assert_eq!(fly_click(true, None, Some(1), &subs, Some(2)), FlyClick::ChildRow(1));
    assert_eq!(fly_click(true, None, None, &subs, Some(2)), FlyClick::Outside);
}
#[test]
fn shortcut_root_chrome_orders_commands_groups_and_submenus() {
    let path = std::path::Path::new("Demo.lnk");
    let plain = shortcut_chrome(path, false);
    assert_eq!(plain.commands, vec![1, 2, 3, 4, 5, 6, 7, 13]);
    assert_eq!(plain.groups, vec![3, 7]);
    assert_eq!(plain.submenus, vec![3, 4, 5, 6]);
    assert_eq!(plain.title.as_deref(), Some("Demo.lnk"));
    assert_eq!(plain.kind, ChromeKind::Shortcut);
    let native = shortcut_chrome(path, true);
    assert_eq!(native.commands, vec![1, 2, 3, 4, 5, 6, 7, 13, 15]);
    assert_eq!(native.groups, vec![3, 7]);
    assert_eq!(native.submenus, vec![3, 4, 5, 6]);
}
#[test]
fn widget_root_chrome_maps_widget_only_submenu() {
    let plain = widget_chrome("Battery", false);
    assert_eq!(plain.commands, vec![1, 2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(plain.groups, vec![5]);
    assert_eq!(plain.submenus, vec![2, 4, 7]);
    assert_eq!(plain.title.as_deref(), Some("Battery"));
    assert_eq!(plain.kind, ChromeKind::Widget);
    let widget = widget_chrome("Clock", true);
    assert_eq!(widget.groups, vec![5]);
    assert_eq!(widget.submenus, vec![2, 3, 4, 7]);
}
#[test]
fn child_chrome_moves_extras_and_uses_studio_proxy() {
    let spaces = shortcut_spaces_chrome(3);
    assert_eq!(spaces.commands, vec![1, 2, 3, 8, 9, 12]);
    assert_eq!(spaces.groups, vec![3]);
    assert_eq!(spaces.submenus, vec![5]);
    assert_eq!(spaces.dispatch, vec![3, 4, 5]);
    let appearance = shortcut_appearance_chrome(false);
    assert_eq!(appearance.commands, vec![16, 10, 11]);
    assert_eq!(appearance.groups, vec![1]);
    assert!(appearance.submenus.is_empty());
    assert_eq!(appearance.kind, ChromeKind::Shortcut);
    let cover = shortcut_appearance_chrome(true);
    assert_eq!(cover.commands, vec![16, 10, 11, 14]);
    assert_eq!(cover.submenus, vec![3]);
    assert_eq!(menu_action_glyph(ChromeKind::Shortcut, 16), menu_action_glyph(ChromeKind::Shortcut, 6));
}
#[test]
fn child_open_loss_notices_only_dismiss_when_ownership_is_gone() {
    let own = 0x100usize;
    let other = 0x200usize;
    for message in [WM_CAPTURECHANGED, WM_KILLFOCUS] {
        assert!(!fly_dismiss_on_loss(message, own, own));
        assert!(fly_dismiss_on_loss(message, other, own));
        assert!(fly_dismiss_on_loss(message, 0, own));
    }
    assert!(fly_dismiss_on_loss(WM_CANCELMODE, own, own));
    assert!(!fly_dismiss_on_loss(WM_LBUTTONDOWN, other, own));
}
fn desktop_files() -> Vec<PathBuf> {
    desktop_paths().0
}
fn desktop_paths() -> (Vec<PathBuf>, Vec<(PathBuf, PathBuf)>) {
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
    let mut links = HashMap::<String, PathBuf>::new();
    let mut aliases = Vec::new();
    paths.retain(|path| {
        if path.extension().is_some_and(|v| v.eq_ignore_ascii_case("lnk")) {
            let name = path.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
            if let Some(first) = links.get(&name) {
                if smooth_platform::apps::same_link(first, path) {
                    aliases.push((path.clone(), first.clone()));
                    return false;
                }
            } else {
                links.insert(name, path.clone());
            }
        }
        true
    });
    paths.sort();
    paths.dedup();
    (paths, aliases)
}
fn bounds(m: &Monitor) -> (i32, i32, i32, i32, f32) {
    let area = smooth_platform::taskbar::work_area(m.id).unwrap_or((m.x, m.y, m.x + m.w, m.y + m.h));
    area_bounds(area, m.scale)
}
fn area_bounds((l, t, r, b): (i32, i32, i32, i32), scale: f32) -> (i32, i32, i32, i32, f32) {
    let gap = (scale * 60.) as i32;
    let s = scale.min((r - l) as f32 / 530.).min((b - t - 2 * gap) as f32 / 350.).max(0.5);
    (l, t + gap, ((r - l) as f32 / s) as i32, ((b - t - 2 * gap) as f32 / s) as i32, s)
}
// Icon visibility must never choose a smaller workspace or change its origin.
fn desktop_frame((x, y, ww, hh, scale): (i32, i32, i32, i32, f32), percent: f32) -> (i32, i32, i32, i32, f32) {
    let factor = (percent / 100.).clamp(0.70, 1.2).min(ww as f32 / 440.).min(hh as f32 / 335.);
    if factor <= 0. {
        return (x, y, 0, 0, scale);
    }
    (x, y, (ww as f32 / factor) as i32, (hh as f32 / factor) as i32, scale * factor)
}
/// Explorer owns all shortcuts in shared mode, including mixed groups and
/// system icons. Keep the original indices for widget gestures and persistence.
fn shared_layout(mode: &smooth_core::desktop::Mode) -> smooth_core::desktop::Mode {
    let mut layout = mode.clone();
    for group in &mut layout.groups {
        if group.card == 0 {
            // Neither a slot (even while editing) nor a loose tile.
            group.loose = true;
            group.items.clear();
        }
    }
    layout
}
/// Hiding the native icons is the last, guarded step of a replacement:
/// panes ready, usable content, Explorer's list and the recovery guard.
fn may_replace(replace: bool, ok: bool, has_items: bool, native_list: impl FnOnce() -> bool, alive: impl FnOnce() -> bool) -> bool {
    replace && ok && has_items && native_list() && alive()
}
/// The glass density of the desktop tiles, bounded at both ends: the pane
/// carries no background of its own, so no setting makes it a solid card.
fn pane_alpha(opacity: u8) -> f32 {
    (opacity as f32 / 100.).clamp(0.25, 0.95)
}

#[test]
fn shared_layout_keeps_widget_indices_without_shortcut_slots_or_pages() {
    let mut mode = smooth_core::desktop::Mode::default();
    let mut mixed = Group::new("S".into(), 10, 80, "Mixed");
    mixed.items = vec!["C:/d/App.lnk".into(), "morph-app:clock".into()];
    mode.groups.push(mixed);
    mode.groups.push(Group::tile("S".into(), (10, 80), "shell:RecycleBinFolder".into()));
    let mut widget = Group::new("S".into(), 300, 90, "Clock");
    widget.card = 5;
    widget.keep = true;
    mode.groups.push(widget);
    let shared = shared_layout(&mode);
    let grid = shared.grid_for("S", 1200, 800, false);
    for editing in [false, true] {
        let slots = shared.slots("S", grid, editing);
        assert_eq!(slots.len(), grid.count());
        assert_eq!(slots.iter().flatten().copied().collect::<Vec<_>>(), vec![2]);
        assert!(shared.tiles("S", grid, &slots, 8, true).is_empty());
    }
    assert_eq!(mode.groups[0].items.len(), 2);
    assert_eq!(mode.groups[1].items.len(), 1);
    assert_eq!(shared.groups[2], mode.groups[2]);
}

#[test]
fn replacement_hides_native_icons_only_behind_every_guard() {
    assert!(may_replace(true, true, true, || true, || true));
    // Each guard alone fails closed: the native icons stay.
    assert!(!may_replace(false, true, true, || unreachable!(), || unreachable!()));
    assert!(!may_replace(true, false, true, || true, || true));
    assert!(!may_replace(true, true, false, || true, || true));
    assert!(!may_replace(true, true, true, || false, || true));
    assert!(!may_replace(true, true, true, || true, || false));
}

#[test]
fn shared_desktop_stays_a_transparent_full_frame_never_a_card() {
    // The pane covers the work area whatever the icon policy …
    let (x, y, w, h, s) = desktop_frame(area_bounds((0, 0, 2048, 1154), 1.), 100.);
    assert_eq!((x, y), (0, 60));
    assert!((w as f32 * s - 2048.).abs() <= 4.);
    assert!((y as f32 + h as f32 * s - (1154. - 60.)).abs() <= 4.);
    // … and its glass never turns opaque: no setting brings a card back.
    for opacity in [0, 38, 62, 85, 100, 255] {
        assert!((0.25..=0.95).contains(&pane_alpha(opacity)), "{opacity}");
    }
}

#[test]
fn desktop_frame_follows_monitor_not_studio_or_icon_policy() {
    for (area, dpi) in [((0, 0, 2048, 1154), 1_f32), ((0, 0, 2048, 1154), 1.25), ((-1536, -80, 0, 784), 1.5), ((2048, 0, 5888, 2160), 2.)] {
        for percent in [70., 100., 120.] {
            let (x, y, w, h, s) = desktop_frame(area_bounds(area, dpi), percent);
            let gap = (60. * dpi) as i32;
            assert_eq!((x, y), (area.0, area.1 + gap));
            // Logical bounds and scaled grid units are both rounded down.
            assert!((area.2 - x - (w as f32 * s) as i32).abs() <= 4);
            assert!((area.3 - gap - y - (h as f32 * s) as i32).abs() <= 4);
        }
    }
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
    pub(crate) ready: bool,
    icons_paused: bool,
    previous: Option<usize>,
    selected: Vec<Key>,
}
impl Controller {
    pub fn measures(&self, gpu: bool) -> bool {
        studio::needs_stats(gpu)
            || self.ready
                && self.data.as_ref().is_some_and(|d| {
                    d.modes[d.active].groups.iter().any(|g| g.active_design().is_some_and(|d| d.needs_stats(gpu)) || g.card == 9 || if gpu { g.card == 4 } else { (2..=4).contains(&g.card) })
                })
    }

    // The editor lives independently of desktop composition. Reuse migration
    // and validation when entered via the tray or a second launch.
    fn load_spaces(&mut self, screens: &[Monitor]) -> bool {
        if self.data.is_none() {
            let mut d: Desk = if file().exists() {
                let Some(old) = std::fs::read(file()).ok().and_then(|b| serde_json::from_slice(&b).ok()) else {
                    return false;
                };
                old
            } else {
                Desk::default()
            };
            d.repair();
            if file().exists() {
                // In-memory references only. No file deletion or rename, no forced save.
                for (alias, path) in desktop_paths().1 {
                    d.merge_desktop_alias(&alias, &path);
                }
            }
            let initialized = crate::app::file("desktop-v3.flag");
            if !initialized.exists() {
                if d.modes.iter().all(|m| m.groups.iter().all(|g| g.items.is_empty())) && !screens.is_empty() {
                    for m in &mut d.modes {
                        m.groups.clear()
                    }
                    seed(&mut d, screens);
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
        true
    }
    fn rebuild(&mut self, enabled: bool, replace: bool, cards: bool, motion: smooth_motion::Motion, gfx: &Rc<Gfx>, palette: Palette, cfg: &smooth_core::config::SearchCfg) {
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
            awake(false);
            if PANES.with(|v| !v.borrow().is_empty()) {
                close();
            }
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
        let interrupted = DRAG.with(|v| v.borrow_mut().take());
        if let Some(drag) = interrupted {
            drop(drag);
            unsafe {
                let _ = ReleaseCapture();
            }
        }

        if !self.load_spaces(&screens) {
            restore();
            return;
        }
        let d = self.data.as_ref().unwrap();
        let active = d.active;
        let mode = &d.modes[active];
        let theme = mode.theme.or(d.theme).filter(|t| t.valid());
        let mut effective = cfg.clone();
        let mut palette = palette;
        let mut reduced = motion.reduced;
        if let Some(t) = theme {
            t.apply(&mut effective);
            palette.accent = rgb(t.accent);
            reduced |= t.light;
        }
        let cfg = &effective;
        let old_space = self.previous.unwrap_or(active);
        let changed = self.previous != Some(active);
        if changed || !theme.is_some_and(|t| t.center && t.tiles.contains(&7)) {
            awake(false);
        }
        self.previous = Some(active);
        if changed {
            self.selected.clear();
            self.pages.clear();
            self.sheets.clear()
        }
        let mut ok = !screens.is_empty();
        // An intentionally empty profile still has the visible editor and catalog.
        let mut has_items = mode.groups.iter().all(|g| g.items.is_empty());
        let shared = (!replace).then(|| shared_layout(mode));
        let layout = shared.as_ref().unwrap_or(mode);
        for m in &screens {
            let (x, y, w, h, s) = desktop_frame(bounds(m), cfg.tile_scale as f32);
            if w < 430 || h < 330 {
                ok = false;
                continue;
            }
            let grid = layout.grid_for(&m.name, w, h, cfg.compact);
            let mut slots = layout.slots(&m.name, grid, self.editing);
            if !cards && !self.editing {
                for slot in &mut slots {
                    if slot.is_some_and(|i| mode.groups[i].card != 0) {
                        *slot = None;
                    }
                }
            }
            let placements = layout.placements(grid, &slots);
            let loose = layout.tiles(&m.name, grid, &slots, cfg.tile_gap.min(24) as i32, cfg.snap);
            let pages = (slots.len() / grid.count()).max(loose.iter().map(|t| t.1 + 1).max().unwrap_or(1));
            let page = self.sheets.entry(m.name.clone()).or_default();
            *page = (*page).min(pages - 1);
            let mut zones = vec![];
            let groups = slots.iter().skip(*page * grid.count()).take(grid.count()).enumerate().filter_map(|(slot, &idx)| idx.map(|i| (slot, i, None)));
            let singles = loose.iter().filter(|t| t.1 == *page).map(|&(idx, _, x, y)| (0, idx, Some((x, y))));
            for (i, index, point) in groups.chain(singles) {
                let idx = Some(index);
                let mut z = Zone {
                    views: vec![],
                    design: None,
                    picture: None,
                    shots: Default::default(),
                    pos: grid.origin(i),
                    tint: 0,
                    color: None,
                    opacity: 100,
                    note: String::new(),
                    m: Default::default(),
                    card: 0,
                    reading: String::new(),
                    point,
                    idx,
                    slot: i,
                    title: String::new(),
                    cells: vec![],
                    icons: vec![],
                    page: 0,
                    total: 1,
                    delta: (0, 0),
                };
                if let Some(idx) = idx {
                    let g = &mode.groups[idx];
                    z.m = mode.tile_metrics_with_gap(g, grid, cfg.tile_gap.min(24) as i32);
                    z.card = g.card;
                    if let Some(design) = g.active_design() {
                        z.picture = widget_art::picture(design);
                        z.shots = widget_art::shots_for(design);
                        z.design = Some(design.clone());
                    }
                    z.pos = if point.is_none() { placements[*page * grid.count() + i] } else { g.position(grid, i) };
                    z.tint = g.tint;
                    z.color = if z.design.is_some() { None } else { g.widget_color };
                    z.opacity = if z.design.is_some() { 100 } else { g.widget_opacity.unwrap_or(100) };
                    z.note = g.note.clone();
                    z.title = g.title.clone();
                    let cells = mode.cells(g, z.m);
                    z.total = cells.last().map_or(1, |c| c.page + 1);
                    let pg = self.pages.entry(idx).or_default();
                    *pg = (*pg).min(z.total - 1);
                    z.page = *pg;
                    for cell in cells.into_iter().filter(|c| c.page == z.page) {
                        let path = &g.items[cell.item];
                        let shell = system(path);
                        if !path.is_absolute() && shell.is_none() && app_id(path).is_none() {
                            ok = false;
                            continue;
                        }
                        let label = if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk") || e.eq_ignore_ascii_case("url")) { path.file_stem() } else { path.file_name() };
                        let size = (s * z.m.icon.max(48) as f32).ceil() as i32;
                        let cover = mode.covers.get(path);
                        let picture = cover.or_else(|| d.custom_icons.get(path));
                        let key = (picture.map(PathBuf::from).unwrap_or_else(|| path.clone()), if picture.is_some() { -size } else { size });
                        let mut covered = cover.is_some();
                        let icon = self.icons.get(&key).cloned().or_else(|| {
                            let mut custom = picture.is_some();
                            let px = picture.and_then(|f| smooth_platform::image::local_preview(f)).or_else(|| {
                                custom = false;
                                covered = false;
                                smooth_platform::apps::icon(app_id(path).unwrap_or(&path.to_string_lossy()), size)
                            })?;
                            let pic = Bitmap::new(px.w, px.h, px.bgra);
                            if self.icons.len() >= 384 {
                                self.icons.clear();
                            }
                            if picture.is_none() || custom {
                                self.icons.insert(key, pic.clone());
                            }
                            Some(pic)
                        });
                        has_items |= icon.is_some();
                        z.cells.push(cell);
                        z.views.push((mode.tile_view.get(path).copied(), mode.tile_color.get(path).copied()));
                        z.icons.push((
                            d.aliases
                                .get(path)
                                .or_else(|| self.names.get(path))
                                .cloned()
                                .or_else(|| shell.map(str::to_owned))
                                .unwrap_or_else(|| label.unwrap_or(path.as_os_str()).to_string_lossy().into_owned()),
                            icon,
                            covered.then(|| mode.crop.get(path).copied().unwrap_or([50, 50])),
                        ));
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
            let alpha = pane_alpha(cfg.opacity);
            let tint = rgb(theme.map_or(0x222124, |t| t.glass_rgb()));
            pal.tint = (tint.mix(rgb(0xfff9f6), 0.07).alpha(alpha), tint.mix(rgb(0), 0.18).alpha(alpha));
            pal.solid = tint;
            pal.text = rgb(theme.map_or(0xffffff, |t| t.caption_rgb()));
            pal.rim = rgb(0xffffff).alpha(0.34);
            pal.accent = if pal.dark || theme.is_some() { pal.accent } else { rgb(0x9df5cf) };
            let p = Pane {
                capsule: theme.map_or(rgb(0xffab90), |t| rgb(t.accent)),
                leaving: None,
                leaving_host: None,
                center: theme.is_some_and(|t| t.center),
                large: theme.is_some_and(|t| t.large),
                radius: theme.map_or(0., |t| t.radius as f32),
                group_rgb: theme.map_or(0x222124, |t| t.group_rgb()),
                fly: None,
                fly_child: None,
                shared: !replace,
                motion,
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
                marks: d.modes.iter().map(|m| (space_icon(&m.name, &m.badge), picture_file(&m.badge))).collect(),
                texture: picture_file(&d.modes[active].texture),
                spaces: d.modes.iter().map(|m| m.name.clone()).collect(),
                active_space: active,
                old_space,
                editing: self.editing,
                editor: None,
                start: Instant::now(),
                k: 1.,

                page: *page,
                pages,
            };
            ok &= unsafe { show(p, gfx) };
        }
        self.ready = ok;
        if may_replace(replace, ok, has_items, list_available, crate::guard::alive) {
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
}
unsafe fn show(mut p: Pane, gfx: &Rc<Gfx>) -> bool {
    let existing = PANES.with(|v| v.borrow().iter().find(|(_, a)| a.monitor == p.monitor).map(|(&id, a)| (id, a.scene.as_ref().map(|s| s._target.clone()), a.editor, (a.x, a.y, a.w, a.h, a.s))));
    if let Some((id, target, editor, geometry)) = existing {
        let h = util::hwnd(id);
        // A rebuilt pane has no flyout. Capture must not outlive the old one.
        if windows::Win32::UI::Input::KeyboardAndMouse::GetCapture() == h {
            let _ = ReleaseCapture();
        }
        let _ = KillTimer(Some(h), FLY_TIMER);
        if let Some((e, _)) = editor {
            PANES.with(|v| {
                if let Some(p) = v.borrow_mut().get_mut(&id) {
                    p.editor = None;
                }
            });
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
        if !self.run.trial && !self.desktop.icons_paused && self.st.cfg.search.hide_icons && self.st.cfg.search.desktop && self.desktop.ready {
            let intact = PANES.with(|v| {
                let panes = v.borrow();
                !panes.is_empty() && panes.iter().all(|(&id, p)| p.scene.is_some() && unsafe { IsWindowVisible(util::hwnd(id)).as_bool() })
            });
            if !intact {
                restore();
                self.desktop.icons_paused = true;
                self.desktop_refresh();
                return;
            }
            if unsafe { list().is_some_and(|l| IsWindowVisible(l).as_bool()) } && crate::guard::alive() {
                hide();
                if unsafe { list().is_some_and(|l| IsWindowVisible(l).as_bool()) } {
                    self.desktop.icons_paused = true;
                    restore();
                    self.desktop_refresh();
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
                            m.crop.remove(&path);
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
        let mut live = None;
        PANES.with(|v| {
            studio::update(st);
            for pane in v.borrow_mut().values_mut() {
                let Some(scene) = &pane.scene else { continue };
                for z in pane.zones.iter_mut().filter(|z| z.card > 0) {
                    let a = &st.stats;
                    let text = match z.card {
                        11 => format!(
                            "{}-{}-{:?}",
                            if z.design.as_ref().is_some_and(|d| d.needs_stats(false)) { st.sample } else { 0 },
                            smooth_core::date::minutes(st.now),
                            st.track.as_ref().map(|v| &v.title)
                        ),
                        9 => format!("{}-{}", st.sample, smooth_core::date::minutes(st.now)),
                        10 => st.track.as_ref().map_or_else(
                            || "empty".to_string(),
                            |t| format!("{}|{}|{}|{}|{}|{:p}", t.title, t.artist, t.playing, t.can_next, t.can_prev, st.cover.as_ref().map_or(std::ptr::null(), |v| Rc::as_ptr(&v.1))),
                        ),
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
                                if let Some(d) = &z.design {
                                    widget_art::draw_shots(p, d, rect(0., 0., w, h), live.get_or_insert_with(|| Live::read(st)), z.picture.as_deref(), &z.shots);
                                    return;
                                }
                                shade(p, z.tint, z.color, z.opacity, w, h, pane.group_rgb);
                                if matches!(z.card, 9 | 10) {
                                    let l = live.get_or_insert_with(|| Live::read(st));
                                    l.draw(p, z.card, rect(0., 0., w, h), pane.pal.accent);
                                    return;
                                }
                                let heading = if z.card == 5 { format!("{}  {:02}/{}", z.title, st.day.m, st.day.y) } else { z.title.clone() };
                                label(p, &heading, 8., 10., w - 16., 15., rgb(0xffffff));
                                if z.card == 5 {
                                    let first = smooth_core::date::Date::new(st.day.y, st.day.m, 1);
                                    let step = (h - 40.) / 6.;
                                    for n in 1..=first.month_len() {
                                        let k = first.weekday() + n as usize - 1;
                                        let dx = (w - 16.) / 7.;
                                        let x = 8. + (k % 7) as f32 * dx;
                                        let y = 32. + (k / 7) as f32 * step;
                                        if n == st.day.d {
                                            p.fill(rect(x, y, dx, step), 6., pane.pal.accent.alpha(0.4));
                                        }
                                        label(p, &n.to_string(), x, y + (step - 22.) / 2., dx, step.min(14.) - 1., rgb(0xffffff));
                                    }
                                } else if z.card == 6 {
                                    p.text(&text, rect(14., 36., w - 28., h - 44.), TextStyle { size: 14., weight: 500, align: Align::Left, color: rgb(0xffffff), wrap: true });
                                } else if let Some((clock, date)) = text.split_once(" · ") {
                                    // Fixed contrast even on bright wallpaper or a dark system accent.
                                    let field = rect((w - 132.) / 2., h / 2. - 20., 132., 38.);
                                    p.fill(field, 12., rgb(0x061527).alpha(0.82));
                                    p.text(clock, field, TextStyle { size: 27., weight: 630, align: Align::Center, color: rgb(0xffffff), wrap: false });
                                    label(p, date, 0., h / 2. + 22., w, 13., rgb(0xffffff));
                                } else {
                                    let level = match z.card {
                                        2 if st.cpu.len() > 1 => Some(a.cpu as f32),
                                        3 if a.mem_total > 0 => Some(a.mem_used as f32 / a.mem_total as f32),
                                        4 => a.gpu.map(|v| v as f32 / 100.),
                                        _ => None,
                                    };
                                    label(p, &text, 0., h / 2. - 9., w, 19., rgb(0xf4fbff));
                                    if let Some(value) = level {
                                        let track = rect(24., h - 26., w - 48., 6.);
                                        p.fill(track, 3., rgb(0xffffff).alpha(0.2));
                                        p.fill(rect(track.x, track.y, track.w * value.clamp(0., 1.), 6.), 3., pane.pal.accent.mix(rgb(0xffffff), 0.38))
                                    }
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
        if !cfg.hide_icons {
            self.desktop.icons_paused = false;
        }
        self.desktop.rebuild(
            cfg.desktop && !self.desktop.icons_paused && !self.st.suspended,
            !self.run.trial && cfg.hide_icons,
            self.st.cfg.general.cards,
            self.motion,
            &self.gfx,
            self.st.pal,
            cfg,
        );
        self.shown.light = self.desktop.data.as_ref().and_then(|d| d.modes[d.active].theme.or(d.theme)).is_some_and(|t| t.valid() && t.light);
        if cfg.desktop && !self.desktop.ready {
            restore();
            self.say("Morph", "Не удалось подтвердить замену. Системные значки сохранены.");
        }
    }
    pub fn studio_settings(&mut self, monitor: Option<isize>) -> bool {
        if self.desktop.data.is_none() && !self.desktop.load_spaces(&util::monitors()) {
            return false;
        }
        let Some((id, screen, scale)) = PANES
            .with(|p| {
                let pane = p.try_borrow().ok()?;
                pane.iter().find(|(_, v)| Some(v.monitor) == monitor).or_else(|| pane.iter().next()).map(|(&k, v)| (k, v.name.clone(), v.s))
            })
            .or_else(|| {
                self.screens
                    .iter()
                    .find(|s| Some(s.m.id) == monitor)
                    .or_else(|| self.screens.iter().find(|s| s.m.primary))
                    .or_else(|| self.screens.first())
                    .map(|s| (s.show, s.m.name.clone(), s.m.scale))
            })
        else {
            return false;
        };
        let Some(d) = self.desktop.data.as_ref() else { return false };
        if unsafe { studio::open(id, &screen, d, &self.desktop.names, &self.st, scale, &self.gfx, false, self.motion, None) }.is_err() {
            return false;
        }
        studio::open_tab(4);
        true
    }
    /// Switch to another space the way its menu does, for the global shortcuts: keep the bar on
    /// the space being left, take the one the new space had for itself, save, then refresh with
    /// its theme. `to` names a space; otherwise `delta` steps around the circle. False when
    /// there is nothing to switch: the desktop is off or not up, the shell is suspended, or
    /// there is nowhere to go.
    pub(crate) fn switch_space(&mut self, to: Option<usize>, delta: isize) -> bool {
        if self.st.suspended || self.run.trial || self.run.hands_off || self.run.locked || !self.st.cfg.search.desktop || !self.desktop.ready {
            return false;
        }
        let Some(d) = self.desktop.data.as_ref() else { return false };
        let len = d.modes.len();
        if len < 2 {
            return false;
        }
        let next = to.unwrap_or_else(|| wrap(d.active, delta, len));
        if next >= len || next == d.active {
            return false;
        }
        // The same steps as the menu: keep this bar on the old space, move, tidy, and hand
        // the bar the new space kept for itself back to the shell.
        let apply = match self.desktop.data.as_mut() {
            Some(d) => {
                d.current().bar = Some(self.st.cfg.bar.clone());
                d.active = next;
                d.remember_links();
                d.current().groups.retain(|g| !g.loose || !g.items.is_empty());
                d.current().bar.clone()
            }
            None => return false,
        };
        self.desktop.sheets.clear();
        self.desktop.selected.clear();
        self.desktop.pages.clear();
        let Some(d) = self.desktop.data.as_ref() else { return false };
        if store::save(&file(), d).is_err() {
            self.say("Morph", "Не удалось сохранить рабочий стол");
        }
        if let Some(bar) = apply {
            self.set(|c| c.bar = bar);
        }
        self.desktop_refresh();
        true
    }
    pub fn desktop_events(&mut self) {
        studio::embedded::pump(self);
        let batch = QUEUE.with(|q| std::mem::take(&mut *q.borrow_mut()));
        for (id, event) in batch {
            let Some((s, edit, w)) = PANES.with(|v| v.borrow().get(&id).map(|p| (p.s, p.editor, p.w))).or_else(|| matches!(&event, Event::Selection(_)).then_some((1., None, 0))) else { continue };
            let Some(d) = self.desktop.data.as_mut() else { continue };
            let h = util::hwnd(id);
            let mut save = true;
            let start = Instant::now();
            let mut moved = false;
            let mut apply = None;
            let mut modules = None;
            match event {
                Event::Mark(keys) => {
                    self.desktop.selected = keys;
                    marquee::apply(&self.desktop.selected);
                    continue;
                }
                Event::Selection(draft) => {
                    if *d != draft.original {
                        self.say("Morph", "Режим изменился. Откройте редактор ещё раз.");
                        continue;
                    }
                    let next = draft.next;
                    if store::save(&file(), &next).is_err() {
                        self.say("Morph", "Не удалось сохранить режим");
                        continue;
                    }
                    modules = Some((draft.changes, draft.prefs));
                    if draft.original.active != next.active || draft.original.modes[draft.original.active].bar != next.modes[next.active].bar {
                        apply = next.modes[next.active].bar.clone();
                    }
                    *d = next;
                    save = false;
                    self.desktop.pages.clear();
                    self.desktop.sheets.clear();
                    self.desktop.selected.clear();
                }
                Event::CancelEdit => save = false,
                Event::WidgetPalette(group, color, opacity) => {
                    let Some(g) = d.current().groups.get_mut(group).filter(|g| !g.loose && g.card > 0) else { continue };
                    let _ = studio::apply_widget_palette(g, color, opacity);
                }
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
                    let inherited_snap = d.modes[d.active].theme.or(d.theme).filter(|t| t.valid()).map_or(self.st.cfg.search.snap, |t| t.snap);
                    let mode = d.current();
                    let dst = b.group.filter(|&i| !mode.groups[i].loose && (a.header || mode.groups[i].card == 0));
                    if a.header {
                        moved = a.screen == b.screen;
                        // Preserve the rendered positions of untouched cards.
                        // Reassigning a slot must not nudge a neighbouring card.
                        PANES.with(|v| {
                            for pane in v.borrow().values().filter(|p| p.name == a.screen || p.name == b.screen) {
                                for z in pane.zones.iter().filter(|z| z.point.is_none()) {
                                    if let Some(g) = z.idx.and_then(|i| mode.groups.get_mut(i)) {
                                        g.free = true;
                                        (g.x, g.y) = z.pos;
                                    }
                                }
                            }
                        });
                        let grid = PANES.with(|v| v.borrow().values().find(|p| p.name == b.screen).map(|p| p.grid));
                        let g = &mut mode.groups[src];
                        let snap = g.snap_enabled(inherited_snap);
                        g.monitor = b.screen;
                        if snap {
                            let (x, y) = grid.map(|grid| grid.origin(grid.slot(b.xy.0, b.xy.1).unwrap_or(0))).unwrap_or(b.xy);
                            g.free = false;
                            g.x = x;
                            g.y = y;
                        } else {
                            g.free = true;
                            g.x = b.xy.0;
                            g.y = b.xy.1;
                        }
                    } else if let Some(n) = a.item {
                        let mut keys = if self.desktop.selected.contains(&(src, n)) { self.desktop.selected.clone() } else { vec![(src, n)] };
                        keys.sort_unstable();
                        keys.dedup();

                        let positions = PANES.with(|v| {
                            v.borrow()
                                .values()
                                .filter(|p| p.name == a.screen || p.name == b.screen)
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
                                    d.create_space(val);
                                }
                                0 => {
                                    d.current().bar = Some(self.st.cfg.bar.clone());
                                    d.duplicate(val)
                                }
                                i if i >= 300000 => {
                                    let a = val.split_whitespace().filter_map(|x| x.parse::<u16>().ok()).collect::<Vec<_>>();
                                    if let Ok([w, h]) = <[u16; 2]>::try_from(a) {
                                        if let Some(g) = d.current().groups.get_mut(i - 300000) {
                                            let _ = g.resize_widget_size(i32::from(w), i32::from(h));
                                        }
                                    } else {
                                        let _ = MessageBoxW(Some(h), w!("Ширина и высота\n400 200"), w!("Morph"), MB_OK);
                                    }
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
                            if x == MORPH {
                                let mut items =
                                    vec!["Morph Studio".to_string(), duo("Настройки", "Settings").into(), duo("О приложении", "About").into(), duo("Действия пространства", "Space actions").into()];
                                items.push(duo("Быстрые настройки", "Quick settings").into());
                                items.push(if let Some(t) = &self.st.timer {
                                    format!("{} · {}", if t.paused.is_some() { duo("Продолжить", "Resume") } else { duo("Пауза", "Pause") }, smooth_core::date::countdown(t.left().as_secs() as i64))
                                } else {
                                    format!("{} · {} min", duo("Фокус", "Focus"), self.st.cfg.home.focus_minutes)
                                });
                                if self.st.timer.is_some() {
                                    items.push(duo("Остановить таймер", "Stop timer").into());
                                }
                                match menu(h, &items) {
                                    1 => {
                                        if studio::open(id, &hit.screen, d, &self.desktop.names, &self.st, s, &self.gfx, false, self.motion, hit.press).is_err() {
                                            self.say("Morph", "Не удалось открыть редактор")
                                        } else {
                                            studio::open_tab(0)
                                        }
                                    }
                                    i @ 5..=7 => {
                                        let action = match i {
                                            5 => Act::Open(crate::state::What::Quick(crate::state::Quick::Main)),
                                            7 => Act::TimerStop,
                                            _ if self.st.timer.is_some() => Act::TimerPause,
                                            _ => Act::Focus,
                                        };
                                        self.act(action, At { monitor: hit.monitor, slot: Slot::Sheet, from: Default::default(), x: 0., y: 0. });
                                    }
                                    2 => {
                                        self.studio_settings(Some(hit.monitor));
                                    }
                                    3 => {
                                        if self.studio_settings(Some(hit.monitor)) {
                                            studio::about();
                                        }
                                    }
                                    4 => {
                                        let mut next = hit;
                                        next.choice = 0;
                                        next.top = PROFILE_ACTIONS;
                                        QUEUE.with(|q| q.borrow_mut().push((id, Event::Click(next, false))));
                                        let _ = PostMessageW(Some(h), WM_NULL, WPARAM(0), LPARAM(0));
                                    }
                                    _ => {}
                                }
                                continue;
                            } else if x == SETTINGS {
                                self.studio_settings(Some(hit.monitor));
                                continue;
                            } else if x == CENTER && capsule::next_page(right, hit.choice) {
                                let pages = PANES.with(|v| v.borrow().get(&id).map_or(1, |p| p.pages.max(1)));
                                let i = self.desktop.sheets.entry(hit.screen.clone()).or_default();
                                *i = (*i + 1) % pages;
                                save = false;
                            } else if x == CENTER {
                                let Some(t) = d.modes[d.active].theme.or(d.theme).filter(|t| t.valid() && t.center) else { continue };
                                let actions = [
                                    (duo("Яркость", "Brightness"), "ms-settings:display"),
                                    (duo("Звук", "Sound"), "ms-settings:sound"),
                                    ("Wi-Fi", "ms-settings:network-wifi"),
                                    ("Bluetooth", "ms-settings:bluetooth"),
                                    (duo("Ночной свет", "Night light"), "ms-settings:nightlight"),
                                    (duo("Сон и питание", "Screen timeout"), "ms-settings:powersleep"),
                                    (if AWAKE.with(|s| s.get()) { duo("✓ Не гасить", "✓ Keep awake") } else { duo("Не гасить", "Keep awake") }, ""),
                                    (duo("Сменить пространство", "Switch profile"), ""),
                                    (duo("Каталог", "Catalog"), ""),
                                ];
                                let tiles = t.tiles.into_iter().filter_map(|n| n.checked_sub(1).map(|i| i as usize)).collect::<Vec<_>>();
                                if tiles.is_empty() {
                                    self.say("Morph", duo("Выберите плитки в настройках Studio", "Choose tiles in Studio settings"));
                                    continue;
                                }
                                let names = tiles.iter().map(|&i| format!("{}  {}", if i < 6 { "↗" } else { "›" }, actions[i].0)).collect::<Vec<_>>();
                                let Some(&index) = tiles.get(menu(h, &names).wrapping_sub(1)) else { continue };
                                if index == 6 {
                                    if !awake(!AWAKE.with(|s| s.get())) {
                                        self.say("Morph", "Windows отклонила запрос")
                                    }
                                } else if index < 6 {
                                    if !util::open(actions[index].1) {
                                        self.say("Morph", "Страница параметров Windows недоступна")
                                    }
                                } else {
                                    let mut next = hit.clone();
                                    next.top = if index == 7 { PROFILE } else { CATALOG };
                                    next.choice = 0;
                                    QUEUE.with(|q| q.borrow_mut().push((id, Event::Click(next, false))));
                                    let _ = PostMessageW(Some(h), WM_NULL, WPARAM(0), LPARAM(0));
                                }
                                continue;
                            } else if x == 912 {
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
                            } else if matches!(x, LINK_GRID | LINK_SPACES | LINK_SHAPE) {
                                let Some((group, item)) = hit.group.zip(hit.item) else { continue };
                                if !shortcut_choice(d, group, item, &hit.screen, x, hit.choice) {
                                    continue;
                                }
                                if x == LINK_SPACES {
                                    self.desktop.pages.clear();
                                }
                            } else if matches!(x, WIDGET_SIZE | WIDGET_TINT | WIDGET_GRID) {
                                let Some(gi) = hit.group else { continue };
                                let Some(g) = d.current().groups.get_mut(gi).filter(|g| !g.loose) else { continue };
                                if x == WIDGET_GRID {
                                    match hit.choice {
                                        1 => g.snap = None,
                                        2 => g.snap = Some(true),
                                        3 => g.snap = Some(false),
                                        _ => continue,
                                    }
                                } else if x == WIDGET_TINT {
                                    let Some(n) = hit.choice.checked_sub(1).filter(|&n| n < 6) else { continue };
                                    if n < 4 {
                                        studio::tint_widget(g, n);
                                    } else if g.card > 0 {
                                        let picker = studio::new_widget_picker(g);
                                        let _ = open_child_picker(&self.gfx, id, &hit, picker);
                                        continue;
                                    } else {
                                        continue;
                                    }
                                } else {
                                    let Some(n) = hit.choice.checked_sub(1).filter(|&n| n < 5) else { continue };
                                    if g.card > 0 {
                                        if n < 4 {
                                            studio::resize_widget(g, n);
                                        } else {
                                            rename = Some(300000 + gi);
                                        }
                                    } else if n == 3 {
                                        rename = Some(100000 + gi);
                                    } else if n < 3 {
                                        studio::resize_widget(g, n);
                                    } else {
                                        continue;
                                    }
                                }
                            } else if x == 918 {
                                let mode = d.current();
                                let Some(path) = hit.group.and_then(|i| mode.groups.get(i)).and_then(|g| hit.item.and_then(|j| g.items.get(j))) else { continue };
                                let Some(idx) = hit.choice.checked_sub(1).filter(|&n| n < 9) else { continue };
                                if !mode.covers.contains_key(path) {
                                    continue;
                                }
                                if idx == 4 {
                                    mode.crop.remove(path);
                                } else {
                                    mode.crop.insert(path.clone(), [(idx % 3 * 50) as u8, (idx / 3 * 50) as u8]);
                                }
                            } else if x == 913 {
                                if !d.transfer(hit.group.unwrap(), hit.item.unwrap(), hit.choice - 1, hit.screen) {
                                    continue;
                                }
                            } else if x == 911 {
                                let template = hit.choice.checked_sub(12).and_then(|i| d.templates.get(i)).filter(|v| v.valid() && !v.layers.is_empty()).cloned();
                                if hit.choice >= 12 && template.is_none() {
                                    continue;
                                }
                                let Some(g) = hit.group.and_then(|i| d.current().groups.get_mut(i)).filter(|g| !g.loose && g.card > 0) else { continue };
                                let previous = if g.card == 11 {
                                    g.design.as_ref().map(|d| d.title.clone())
                                } else {
                                    studio::widget_type_title(g.card).map(str::to_owned)
                                };
                                let replace_title = g.title.is_empty() || previous.as_deref() == Some(g.title.as_str());
                                match hit.choice {
                                    1..=10 => {
                                        if replace_title {
                                            if let Some(title) = studio::widget_type_title(hit.choice as u8) {
                                                g.title = title.to_owned();
                                            }
                                        }
                                        g.card = hit.choice as u8;
                                    }
                                    11 if g.design.as_ref().is_some_and(|v| v.valid()) => {
                                        if replace_title {
                                            if let Some(title) = g.design.as_ref().map(|d| d.title.clone()) {
                                                g.title = title;
                                            }
                                        }
                                        g.card = 11;
                                    }
                                    _ => {
                                        let Some(design) = template else { continue };
                                        if replace_title && !design.title.is_empty() {
                                            g.title = design.title.clone();
                                        }
                                        g.design = Some(design);
                                        g.card = 11;
                                    }
                                }
                            } else if x == CATALOG || x == CREATE {
                                self.desktop.names.extend(self.st.apps.iter().map(|a| (PathBuf::from(format!("morph-app:{}", a.id)), a.name.clone())));
                                if studio::open(id, &hit.screen, d, &self.desktop.names, &self.st, s, &self.gfx, x == CREATE, self.motion, hit.press).is_err() {
                                    self.say("Morph", "Не удалось открыть редактор")
                                } else if x == CATALOG {
                                    studio::open_tab(1);
                                }
                                continue;
                            } else if x == PROFILE {
                                let labels = d.modes.iter().map(|m| m.name.clone()).collect::<Vec<_>>();
                                let choice = menu(h, &labels);
                                if choice == 0 || choice > d.modes.len() {
                                    continue;
                                }
                                d.current().bar = Some(self.st.cfg.bar.clone());
                                d.active = choice - 1;
                                apply = d.current().bar.clone();
                                self.desktop.sheets.clear();
                                self.desktop.selected.clear();
                                self.desktop.pages.clear();
                            } else if x == LAYOUT {
                                self.desktop.editing = !self.desktop.editing;
                                save = false
                            } else if x == PROFILE_ACTIONS {
                                match menu(
                                    h,
                                    &[
                                        duo("Дублировать пространство", "Duplicate profile").into(),
                                        duo("Переименовать пространство", "Rename profile").into(),
                                        duo("Добавить объекты рабочего стола", "Import desktop").into(),
                                        duo("Удалить пространство…", "Remove profile…").into(),
                                        duo("Вернуть значки Windows", "Restore Windows icons").into(),
                                        duo("Отключить рабочий стол Morph", "Disable Morph desktop").into(),
                                        duo("Виджеты в Morph Studio", "Widgets in Morph Studio").into(),
                                        duo("Ярлыки в Morph Studio", "Shortcuts in Morph Studio").into(),
                                        duo("Новое пустое пространство", "New blank profile").into(),
                                        (if self.desktop.editing {
                                            duo("Завершить разметку", "Finish layout")
                                        } else {
                                            duo("Показать пустые группы", "Show empty groups")
                                        })
                                        .into(),
                                    ],
                                ) {
                                    10 => {
                                        self.desktop.editing = !self.desktop.editing;
                                        save = false;
                                    }
                                    2 | 7 | 8 | 9 => {
                                        if studio::open(id, &hit.screen, d, &self.desktop.names, &self.st, s, &self.gfx, hit.choice == 9, self.motion, hit.press).is_err() {
                                            self.say("Morph", "Не удалось открыть редактор")
                                        } else {
                                            match hit.choice {
                                                2 => studio::rename_space(),
                                                7 => studio::open_tab(2),
                                                8 => studio::open_tab(1),
                                                _ => {}
                                            }
                                        }
                                        continue;
                                    }
                                    1 => {
                                        d.current().bar = Some(self.st.cfg.bar.clone());
                                        let base = d.current().name.clone();
                                        let mut name = format!("{base} · копия");
                                        let mut n = 2;
                                        while d.modes.iter().any(|v| v.name == name) {
                                            name = format!("{base} · копия {n}");
                                            n += 1;
                                        }
                                        d.duplicate(name);
                                        self.desktop.pages.clear();
                                        self.desktop.sheets.clear();
                                    }
                                    3 => {
                                        let mode = d.current();
                                        for path in desktop_files().into_iter().chain(SYSTEM.map(|(id, _)| PathBuf::from(id))) {
                                            if !mode.groups.iter().any(|g| g.items.contains(&path)) {
                                                mode.groups.push(Group::tile(hit.screen.clone(), (10, 80), path));
                                            }
                                        }
                                    }
                                    4 => {
                                        if MessageBoxW(Some(h), w!("Удалить пространство? Файлы останутся на месте."), w!("Morph"), MB_YESNO | MB_DEFBUTTON2) != IDYES
                                        {
                                            continue;
                                        }
                                        d.clear_current(true);
                                        apply = d.current().bar.clone();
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
                            } else if x == PAGE {
                                shift(self.desktop.sheets.entry(hit.screen).or_default(), if right { -1 } else { 1 });
                                save = false
                            } else {
                                continue;
                            }
                        } else if let Some(i) = hit.group {
                            let active = d.active;
                            let mode = d.current();
                            let Some(group) = mode.groups.get(i) else { continue };
                            if let Some(n) = hit.item {
                                let Some(path) = group.items.get(n) else { continue };
                                if right {
                                    let has_windows = has_windows_file_menu(path);
                                    let mut options: Vec<String> = vec![
                                        duo("Открыть", "Open").into(),
                                        duo("Переименовать в Morph…", "Rename in Morph…").into(),
                                        duo("Открыть расположение", "Open file location").into(),
                                        duo("Пространства", "Spaces").into(),
                                        duo("Размер и форма", "Size and shape").into(),
                                        duo("Оформление", "Appearance").into(),
                                        duo("Привязка к сетке", "Snap to grid").into(),
                                        duo("Убрать из пространства", "Remove from space").into(),
                                    ];
                                    if has_windows {
                                        options.push(duo("Меню Windows", "Windows menu").into());
                                    }
                                    if hit.choice == 0 {
                                        let chrome = shortcut_chrome(path, has_windows);
                                        let _ = open_root_menu(&self.gfx, id, &hit, &options, chrome);
                                        continue;
                                    }
                                    match hit.choice {
                                        2 | 16 => {
                                            if studio::open(id, &hit.screen, d, &self.desktop.names, &self.st, s, &self.gfx, false, self.motion, hit.press).is_ok() {
                                                studio::focus_item(d.current(), i, Some(n), hit.choice == 2);
                                            } else {
                                                self.say("Morph", "Не удалось открыть редактор");
                                            }
                                            continue;
                                        }
                                        4 => {
                                            let mut next = hit.clone();
                                            next.choice = 0;
                                            next.top = LINK_SPACES;
                                            let checked = |on: bool, text: &str| format!("{}  {text}", if on { "✓" } else { "  " });
                                            let path = path.clone();
                                            let mut labels: Vec<String> = d.modes.iter().enumerate().map(|(j, m)| checked(d.contains_link(j, &path), &m.name)).collect();
                                            labels.push(duo("В начало", "Move to front").into());
                                            labels.push(duo("На свободное место", "Move to desktop").into());
                                            labels.push(duo("Перенести в режим…", "Move to profile…").into());
                                            let chrome = shortcut_spaces_chrome(d.modes.len());
                                            let _ = open_child_menu_chrome(&self.gfx, id, &next, &labels, chrome);
                                            continue;
                                        }
                                        5 | 7 => {
                                            let mut next = hit.clone();
                                            next.choice = 0;
                                            let checked = |on: bool, text: &str| format!("{}  {text}", if on { "✓" } else { "  " });
                                            let labels: Vec<String> = match hit.choice {
                                                5 => {
                                                    next.top = LINK_SHAPE;
                                                    let size = mode.tile_view.get(path).map_or(44, |v| v[0]);
                                                    let span = mode.span(path);
                                                    let mut labels = vec![
                                                        checked(size == 32, duo("Малый", "Small")),
                                                        checked(size == 44, duo("Средний", "Medium")),
                                                        checked(size == 56, duo("Большой", "Large")),
                                                    ];
                                                    for [w, h] in [[1, 1], [2, 1], [1, 2], [2, 2]] {
                                                        labels.push(checked([w, h] == span, &format!("{w} × {h}  ·  {}", duo("в группе", "in group"))));
                                                    }
                                                    labels
                                                }
                                                _ => {
                                                    next.top = LINK_GRID;
                                                    let snap = mode.tile_snap.get(path).copied();
                                                    vec![
                                                        checked(snap.is_none(), duo("Как по умолчанию", "Use default")),
                                                        checked(snap == Some(true), duo("По сетке", "Snap to grid")),
                                                        checked(snap == Some(false), duo("Свободно", "Free")),
                                                    ]
                                                }
                                            };
                                            let _ = open_child_menu(&self.gfx, id, &next, &labels);
                                            continue;
                                        }
                                        6 => {
                                            let mut next = hit.clone();
                                            next.choice = 0;
                                            let has_cover = mode.covers.contains_key(path);
                                            let mut labels: Vec<String> = vec![
                                                duo("Оформление в Studio…", "Appearance in Studio…").into(),
                                                duo("Выбрать обложку…", "Set cover…").into(),
                                                duo("Системная иконка", "System icon").into(),
                                            ];
                                            if has_cover {
                                                labels.push(duo("Положение обложки…", "Cover position…").into());
                                            }
                                            let chrome = shortcut_appearance_chrome(has_cover);
                                            let _ = open_child_menu_chrome(&self.gfx, id, &next, &labels, chrome);
                                            continue;
                                        }
                                        14 => {
                                            let mut next = hit.clone();
                                            next.top = 918;
                                            next.choice = 0;
                                            let current = mode.crop.get(path).copied().unwrap_or([50, 50]);
                                            let labels = [
                                                duo("↖ Слева сверху", "↖ Top left"),
                                                duo("↑ Сверху", "↑ Top"),
                                                duo("↗ Справа сверху", "↗ Top right"),
                                                duo("← Слева", "← Left"),
                                                duo("По центру · Сбросить", "Center · Reset"),
                                                duo("→ Справа", "→ Right"),
                                                duo("↙ Слева снизу", "↙ Bottom left"),
                                                duo("↓ Снизу", "↓ Bottom"),
                                                duo("↘ Справа снизу", "↘ Bottom right"),
                                            ]
                                            .into_iter()
                                            .enumerate()
                                            .map(|(j, label)| {
                                                let pos = [(j % 3 * 50) as u8, (j / 3 * 50) as u8];
                                                format!("{}{}", if current == pos { "✓ " } else { "" }, label)
                                            })
                                            .collect::<Vec<_>>();
                                            let _ = open_child_menu(&self.gfx, id, &next, &labels);
                                            continue;
                                        }
                                        12 => {
                                            let mut next = hit.clone();
                                            next.top = 913;
                                            next.choice = 0;
                                            let labels = d.modes.iter().enumerate().map(|(idx, m)| format!("{}{}", if idx == active { "✓ " } else { "" }, m.name)).collect::<Vec<_>>();
                                            let _ = open_child_menu(&self.gfx, id, &next, &labels);
                                            continue;
                                        }
                                        10 => {
                                            let (tx, rx) = std::sync::mpsc::channel();
                                            self.desktop.pending = Some((active, mode.groups[i].items[n].clone(), rx));
                                            util::thread("cover", move || {
                                                let _ = tx.send(crate::pick::file());
                                            });
                                            continue;
                                        }
                                        11 => {
                                            mode.crop.remove(path);
                                            mode.covers.remove(path);
                                        }
                                        1 => {
                                            launch(&mode.groups[i].items[n], &self.st.apps);
                                            continue;
                                        }
                                        9 => {
                                            let path = mode.groups[i].items.remove(n);
                                            mode.groups.push(Group::tile(hit.screen, (10, 80), path));
                                        }
                                        13 => {
                                            let path = mode.groups[i].items.remove(n);
                                            d.library.insert(path);
                                            self.desktop.pages.clear();
                                        }
                                        15 => {
                                            if windows_file_menu(h, path).is_err() {
                                                self.say("Morph", duo("Меню Windows недоступно", "Windows menu unavailable"));
                                            }
                                            continue;
                                        }
                                        3 => {
                                            if let Some(p) = mode.groups[i].items[n].parent() {
                                                util::open(&p.to_string_lossy());
                                            }
                                            continue;
                                        }
                                        8 => {
                                            mode.move_item(i, n, i, 0);
                                            self.desktop.pages.insert(i, 0);
                                        }
                                        _ => continue,
                                    }
                                } else {
                                    let key = (i, n);
                                    if !hit.ctrl && !hit.shift {
                                        self.desktop.selected.clear();
                                    }
                                    if let Some(j) = self.desktop.selected.iter().position(|&k| k == key) {
                                        if hit.ctrl {
                                            self.desktop.selected.remove(j);
                                        }
                                    } else {
                                        self.desktop.selected.push(key);
                                    }
                                    marquee::apply(&self.desktop.selected);
                                    continue;
                                }
                            } else if right {
                                let widget = mode.groups[i].card > 0;
                                let options = [
                                    duo("Редактировать в Studio…", "Edit in Studio…"),
                                    duo("Переименовать", "Rename"),
                                    duo("Размер", "Size"),
                                    if widget { duo("Тип виджета", "Widget type") } else { duo("Каталог приложений…", "App catalog…") },
                                    duo("Оформление", "Appearance"),
                                    duo("Дублировать", "Duplicate"),
                                    duo("Убрать…", "Remove…"),
                                    duo("Привязка к сетке", "Snap to grid"),
                                ];
                                let options = options.map(String::from);
                                if hit.choice == 0 {
                                    let chrome = widget_chrome(&mode.groups[i].title, widget);
                                    let _ = open_root_menu(&self.gfx, id, &hit, &options, chrome);
                                    continue;
                                }
                                match hit.choice {
                                    1 => {
                                        if studio::open(id, &hit.screen, d, &self.desktop.names, &self.st, s, &self.gfx, false, self.motion, hit.press).is_ok() {
                                            studio::focus_item(d.current(), i, None, false);
                                        } else {
                                            self.say("Morph", "Не удалось открыть редактор");
                                        }
                                        continue;
                                    }
                                    2 => rename = Some(i + 2),
                                    3 | 5 => {
                                        let mut next = hit.clone();
                                        next.choice = 0;
                                        let g = &mode.groups[i];
                                        let (labels, selected) = if hit.choice == 3 {
                                            next.top = WIDGET_SIZE;
                                            let labels = if widget {
                                                vec![duo("Компактно", "Compact"), duo("Средне", "Medium"), duo("Крупно", "Large"), duo("Сброс размера", "Reset size"), duo("Свой размер…", "Custom size…")]
                                            } else {
                                                vec![duo("Компактно", "Compact"), duo("Средне", "Medium"), duo("Крупно", "Large"), duo("Свои размеры…", "Custom sizes…")]
                                            };
                                            (labels, Some(studio::widget_size(g)))
                                        } else {
                                            next.top = WIDGET_TINT;
                                            let mut labels = vec![duo("Стекло", "Glass"), duo("Нефрит", "Jade"), duo("Ирис", "Iris"), duo("Янтарь", "Amber")];
                                            if g.card > 0 {
                                                labels.push(duo("Свой цвет…", "Custom color…"));
                                                labels.push(duo("Прозрачность…", "Opacity…"));
                                            }
                                            (labels, Some(studio::widget_tint(g)))
                                        };
                                        let items = labels.iter().enumerate().map(|(n, text)| format!("{}  {text}", if selected == Some(n) { "✓" } else { "  " })).collect::<Vec<_>>();
                                        let mut chrome = MenuChrome::default();
                                        if next.top == WIDGET_TINT && g.card > 0 {
                                            chrome.submenus = vec![4, 5];
                                        }
                                        let _ = open_child_menu_chrome(&self.gfx, id, &next, &items, chrome);
                                        continue;
                                    }
                                    4 if widget => {
                                        let mut next = hit.clone();
                                        next.top = 911;
                                        next.choice = 0;
                                        let g = mode.groups[i].clone();
                                        let templates = d.templates.clone();
                                        let cards = studio::widget_gallery(
                                            &hit.screen,
                                            &templates,
                                            &g,
                                            Rc::new(Live::read(&self.st)),
                                            Rc::new(studio::metrics(&self.st)),
                                        );
                                        let items = cards.iter().map(|c| c.title.clone()).collect::<Vec<_>>();
                                        let mut chrome = MenuChrome::default();
                                        chrome.title = Some("Morph Studio".into());
                                        let _ = open_child_gallery(&self.gfx, id, &next, &items, chrome, cards);
                                        continue;
                                    }
                                    4 => {
                                        show_catalog(Some(i), &mut self.desktop.catalog, &self.desktop.names, d);
                                        continue;
                                    }
                                    6 => {
                                        let mut copy = mode.groups[i].clone();
                                        copy.title.push_str(duo(" · копия", " · copy"));
                                        copy.free = false;
                                        copy.keep = true;
                                        mode.groups.push(copy);
                                    }
                                    7 => {
                                        if MessageBoxW(Some(h), w!("Убрать зону без удаления файлов?"), w!("Morph"), MB_YESNO | MB_DEFBUTTON2) != IDYES {
                                            continue;
                                        }
                                        mode.groups.remove(i);
                                        self.desktop.pages.clear();
                                    }
                                    8 => {
                                        let mut next = hit.clone();
                                        next.top = WIDGET_GRID;
                                        next.choice = 0;
                                        let snap = mode.groups[i].snap;
                                        let checked = |on: bool, text: &str| format!("{}  {text}", if on { "✓" } else { "  " });
                                        let labels = vec![
                                            checked(snap.is_none(), duo("Как по умолчанию", "Use default")),
                                            checked(snap == Some(true), duo("По сетке", "Snap to grid")),
                                            checked(snap == Some(false), duo("Свободно", "Free")),
                                        ];
                                        let _ = open_child_menu(&self.gfx, id, &next, &labels);
                                        continue;
                                    }
                                    _ => continue,
                                }
                            } else if let Some(d) = mode.groups[i].active_design() {
                                use smooth_core::design::Tap;
                                let action = match d.tap {
                                    Tap::Quick => Act::Open(crate::state::What::Quick(crate::state::Quick::Main)),
                                    Tap::Timer if self.st.timer.is_some() => Act::TimerPause,
                                    Tap::Timer => Act::Focus,
                                    Tap::Media if can_play(&self.st) => Act::Media(smooth_platform::media::Cmd::Toggle),
                                    _ => continue,
                                };
                                self.act(action, At { monitor: hit.monitor, slot: Slot::Sheet, from: Default::default(), x: 0., y: 0. });
                                continue;
                            } else if mode.groups[i].card == 10 {
                                use smooth_platform::media::Cmd;
                                let Some(track) = &self.st.track else { continue };
                                let Some((w, h, _)) = PANES.with(|p| p.borrow().get(&id)?.zones.iter().find(|z| z.idx == Some(i)).map(|z| z.m.area)) else { continue };
                                let (x, y) = hit.anchor;
                                if (h - 48..h - 8).contains(&y) {
                                    let cmd = match x - w / 2 {
                                        -64..=-24 if track.can_prev => Cmd::Prev,
                                        -20..=20 if can_play(&self.st) => Cmd::Toggle,
                                        24..=64 if track.can_next => Cmd::Next,
                                        _ => continue,
                                    };
                                    self.act(Act::Media(cmd), At { monitor: hit.monitor, slot: Slot::Sheet, from: Default::default(), x: 0., y: 0. });
                                }
                                continue;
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
                            // GDI children are obscured by a no-redirection composition
                            // target. Use an owned edit popup next to the actual card.
                            let (ex, ey) = PANES.with(|v| {
                                let panes = v.borrow();
                                let p = &panes[&id];
                                let index = match kind {
                                    300000.. => kind - 300000,
                                    200000.. => kind - 200000,
                                    100000.. => kind - 100000,
                                    2..=99998 => kind - 2,
                                    _ => usize::MAX,
                                };
                                let (x, y) = p
                                    .zones
                                    .iter()
                                    .find(|z| z.idx == Some(index))
                                    .map(|z| {
                                        let (x, y, _, _) = p.section(z);
                                        (x, y + 4)
                                    })
                                    .unwrap_or(((w - 302) / 2, 78));
                                (p.x + px(x.clamp(4, (w - 306).max(4))), p.y + px(y.clamp(4, (p.h - 38).max(4))))
                            });
                            if let Ok(e) = CreateWindowExW(
                                WS_EX_TOOLWINDOW | WS_EX_CLIENTEDGE,
                                w!("EDIT"),
                                w!(""),
                                WS_POPUP | WS_BORDER | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                                ex,
                                ey,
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
                                if kind >= 300000 {
                                    let (w, h) = d.current().groups[kind - 300000].widget_dimensions();
                                    let _ = SetWindowTextW(e, &windows::core::HSTRING::from(format!("{w} {h}").as_str()));
                                } else if kind >= 200000 {
                                    let _ = SetWindowTextW(e, &windows::core::HSTRING::from(&d.current().groups[kind - 200000].note));
                                } else if kind >= 100000 {
                                    let g = &d.current().groups[kind - 100000];
                                    let v = if g.sizes[1] == 0 { [38, 58, 8, 3, 2] } else { g.sizes };
                                    let _ = SetWindowTextW(e, &windows::core::HSTRING::from(v.map(|a| a.to_string()).join(" ")));
                                }
                                let _ = SetWindowSubclass(e, Some(edit_proc), 1, id as usize);
                                let _ = ShowWindow(e, SW_SHOW);
                                let _ = SetForegroundWindow(e);
                                let _ = SetFocus(Some(e));
                                let _ = SendMessageW(e, 0x00b1, Some(WPARAM(0)), Some(LPARAM(-1)));
                                // EM_SETSEL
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

            if let Some(((before, now), changes)) = modules {
                self.set(|c| {
                    if let Some(bar) = apply.take() {
                        c.bar = bar;
                    }
                    for change in changes {
                        change(c);
                    }
                    now.apply(before, c);
                });
                // Applying an all-Windows choice must not reopen legacy settings.
                // Studio remains accessible through the tray and second launch.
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
        let mut effective = cfg.clone();
        if let Some(t) = mode.theme.or(desk.theme).filter(|t| t.valid()) {
            t.apply(&mut effective)
        }
        let cfg = &effective;
        let slots = mode.slots(&p.name, p.grid, p.editing);
        let positions = mode.placements(p.grid, &slots);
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
                let new = positions[j];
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

fn can_play(st: &crate::state::State) -> bool {
    st.track.as_ref().is_some_and(|t| st.players.iter().find(|v| v.app == t.app).is_some_and(|v| v.can_play_pause))
}
/// Both the inspector and the desktop display one snapshot of Windows data.
pub(crate) struct Live {
    minute: i64,
    time: String,
    date: String,
    series: [Vec<f32>; 3],
    levels: [Option<f32>; 3],
    song: Option<(String, String, bool, [bool; 3])>,
    art: Option<Rc<Bitmap>>,
    sample: u64,
    timer_total: Option<i64>,
}
impl Live {
    fn read(st: &crate::state::State) -> Self {
        let a = &st.stats;
        let series = |q: &std::collections::VecDeque<f32>| q.iter().skip(q.len().saturating_sub(30)).copied().collect();
        Self {
            minute: smooth_core::date::minutes(st.now),
            time: st.clock(smooth_core::date::minutes(st.now)),
            date: format!("{:02}.{:02}.{}", st.day.d, st.day.m, st.day.y),
            sample: st.sample,
            timer_total: st.timer.as_ref().map(|t| t.total),
            series: [series(&st.cpu), series(&st.memory_graph), series(&st.gpu_graph)],
            levels: [(st.cpu.len() > 1).then_some(a.cpu), (a.mem_total > 0).then(|| a.mem_used as f32 / a.mem_total as f32), a.gpu.map(|v| v as f32 / 100.)],
            song: st.track.as_ref().map(|t| (t.title.clone(), t.artist.clone(), t.playing, [t.can_prev, can_play(st), t.can_next])),
            art: st.cover.as_ref().map(|v| v.1.clone()),
        }
    }
    fn draw(&self, p: &Painter, card: u8, r: smooth_core::Rect, accent: smooth_core::color::Color) {
        let (x, y, w, h) = (r.x, r.y, r.w, r.h);
        let fg = rgb(0xf3fbff);
        let c = accent.mix(rgb(0xbbfff1), 0.46);
        let text = |s: &str, a, size, color| p.text(s, a, TextStyle { size, weight: 600, align: Align::Left, color, wrap: false });
        if card == 9 {
            let wide = w >= 240.;
            let start = if wide { w * 0.365 } else { 0. };
            if wide {
                label(p, &self.time, x + 4., y + h / 2. - 23., start - 8., (w * 0.095).min(31.), fg);
                label(p, &self.date, x + 3., y + h / 2. + 9., start - 6., 13., fg.alpha(0.86));
                p.fill(rect(x + start, y + 16., 1., h - 32.), 0., fg.alpha(0.18));
            }
            let pad = if wide { 18. } else { 9. };
            for (i, value) in self.levels.iter().enumerate() {
                let cy = y + pad + (i as f32 + 0.5) * (h - pad * 2.) / 3.;
                let left = x + start + 12.;
                let available = w - start - 24.;
                let desc = match value {
                    Some(f) => format!("{}  {:.0}%", ["ЦП", "ОЗУ", "GPU"][i], f.clamp(0., 1.) * 100.),
                    None => format!("{}   —", ["ЦП", "ОЗУ", "GPU"][i]),
                };
                text(&desc, rect(left, cy - 11., 76., 22.), 13., fg);
                let bar = rect(left + 78., cy - 2., available - 78., 4.);
                if let Some(f) = value {
                    let hist = &self.series[i];
                    if hist.len() > 1 {
                        p.chart(rect(bar.x, cy - 11., bar.w, 14.), hist, 1.6, c, true);
                    }
                    p.fill(rect(bar.x, cy + 6., bar.w, 4.), 2., fg.alpha(0.13));
                    p.fill(rect(bar.x, cy + 6., bar.w * f.clamp(0., 1.), 4.), 2., c);
                } else {
                    text("Нет данных", rect(bar.x, cy - 11., bar.w, 22.), 11., fg.alpha(0.78));
                }
            }
        } else if let Some((title, artist, playing, enabled)) = &self.song {
            let side = (h - 74.).min(72.);
            let a = rect(x + 13., y + 13., side, side);
            if let Some(pic) = &self.art {
                p.image(pic, a, 12., 1.)
            } else {
                p.icon('\u{E8D6}', a, 24., c)
            }
            text(title, rect(a.right() + 11., a.cy() - 23., w - side - 36., 25.), 15., fg);
            text(artist, rect(a.right() + 11., a.cy() + 2., w - side - 36., 22.), 13., fg.alpha(0.8));
            for (i, glyph) in ['\u{E892}', if *playing { '\u{E769}' } else { '\u{E768}' }, '\u{E893}'].into_iter().enumerate() {
                let a = rect(r.cx() - 64. + i as f32 * 44., r.bottom() - 48., 40., 40.);
                p.fill(a, 20., if i == 1 { c.alpha(0.19) } else { fg.alpha(0.07) });
                p.icon(glyph, a, 17., fg.alpha(if enabled[i] { 1. } else { 0.3 }));
            }
        } else {
            p.icon('\u{E8D6}', rect(r.cx() - 18., r.cy() - 39., 36., 36.), 25., c);
            label(p, "Нет воспроизведения", x, r.cy() + 2., w, 14., fg);
            label(p, "Откройте плеер Windows", x, r.cy() + 23., w, 12., fg.alpha(0.74));
        }
    }
}

/// The space `delta` steps away, in a circle; `delta` may jump either way.
fn wrap(active: usize, delta: isize, len: usize) -> usize {
    ((active as isize + delta).rem_euclid(len.max(1) as isize)) as usize
}

#[test]
fn space_shortcuts_step_around_the_circle() {
    assert_eq!(wrap(0, -1, 3), 2);
    assert_eq!(wrap(2, 1, 3), 0);
    assert_eq!(wrap(1, 4, 3), 2);
    assert_eq!(wrap(0, 0, 3), 0);
}
