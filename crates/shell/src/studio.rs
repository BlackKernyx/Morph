//! Studio is a separate composition target on the shell STA. Only Save commits.
use super::*;
#[path = "embedded.rs"]
pub(super) mod embedded;
use smooth_core::studio::Modules;
use smooth_core::{color::Color, desktop::Theme, studio::StyleFile, Rect};
use std::io::{Read, Write};
use windows::core::PCWSTR;
use windows::Win32::UI::Controls::Dialogs::*;
#[path = "catalog.rs"]
mod library;
#[path = "gallery.rs"]
mod gallery;
#[path = "palette.rs"]
mod palette;
pub(super) use palette::{WidgetDrag, WidgetPicker};
pub(super) use gallery::WidgetCard;
#[path = "portable_style.rs"]
pub(super) mod portable_style;
#[path = "backup.rs"]
mod backup;
#[path = "portable_space.rs"]
mod portable_space;
#[path = "rail_editor.rs"]
mod rail_editor;
use rail_editor::Control;
#[path = "workshop.rs"]
mod workshop;
use workshop::{Board, Tool};
const SIDE: f32 = 186.;
const FULL: f32 = SIDE + W;
const QUICK: f32 = 504.;
const ACCENTS: [u32; 6] = [0xffab90, 0xf1cd82, 0xbbdfaa, 0x95dfd5, 0xd0b6ff, 0xffaac9];
const GLASS: [u32; 4] = [0x222124, 0x302522, 0x1c2b26, 0x252132];
const W: f32 = 1056.;
const H: f32 = 690.;
const LABELS: [&str; 5] = ["Пространства", "Ярлыки", "Виджеты", "Темы", "Настройки"];
const SYMBOLS: [char; 5] = ['\u{E80F}', '\u{E71D}', '\u{ECA5}', '\u{E790}', '\u{E713}'];
// Keep the persisted tab indices. Canvas is an entry into the editor, not a
// sixth page that could accidentally reach the Settings or Themes dispatch.
const RAIL: [Action; 6] = [Action::Tab(0), Action::Tab(1), Action::Tab(2), Action::CanvasEntry, Action::Tab(3), Action::Tab(4)];
fn rail_y(row: usize) -> f32 {
    if row == RAIL.len() - 1 { H - 75. } else { 88. + row as f32 * 54. }
}
fn category_labels() -> [&'static str; 4] {
    [duo("Все категории", "All categories"), duo("Часы", "Clocks"), duo("Группы", "Groups"), duo("Данные", "Data")]
}
const WIDGETS: [&str; 15] = ["Своя группа", "Часы", "ЦП", "ОЗУ", "GPU", "Календарь", "Заметка", "Таймер", "Быстрые настройки", "Проекты", "Игры", "Документы", "Общение", "Система", "Медиа"];
const GLYPHS: [char; 15] =
    ['\u{E8B7}', '\u{E823}', '\u{E950}', '\u{E7F4}', '\u{E7F8}', '\u{E787}', '\u{E70B}', '\u{E916}', '\u{E713}', '\u{E821}', '\u{E7FC}', '\u{E8A5}', '\u{E8BD}', '\u{E9D9}', '\u{E8D6}'];
const CONTROLS: [&str; 10] = ["Скрыто", "Яркость", "Звук", "Wi-Fi", "Bluetooth", "Ночной свет", "Сон и питание", "Не гасить", "Пространства", "Каталог"];
const TXT: u32 = 0xfff9f6;
const MUTED: u32 = 0xccc7c5;
pub(super) struct Draft {
    pub original: Desk,
    pub next: Desk,
    pub changes: (Modules, Modules),
    pub prefs: Vec<crate::state::Change>,
}
#[derive(Clone, Copy, PartialEq)]
enum Action {
    TileView(usize),
    TileSlider(usize),
    TileColor(Option<u32>),
    StyleName,
    Badge(usize),
    Texture(bool),
    StylePick(usize),
    StylePage(i32),
    StyleClose,
    ThemeMore,
    ThemePreview,
    ThemeMotion,
    ThemeMotionPick(usize),
    GalleryFilter,
    GalleryCategory(usize),
    CanvasEntry,
    Browse(usize),
    WidgetFont,
    Art(Tool),
    Compact,
    Colour(palette::Choice),
    Drop(usize),
    Dismiss,
    ShowAll,
    Order(bool),
    Empty,
    Detail(usize),
    Pick(usize),
    Unpick,
    BatchIcon(bool),
    Module(usize),
    Scope(bool),
    Designer,
    Rail(Control),
    Prefs(bool),
    Section(usize),
    PrefRow(usize),
    SpaceKeys,
    Swap(usize, usize),
    Inspect(usize),
    Tick(usize),
    Member(usize),
    Alias,
    Icon,
    DefaultIcon,
    Scroll(bool),
    Next(i32),
    Source(bool),
    Filter(usize),

    Refresh,
    Frame,
    Span(u8, u8),
    Bump(usize, i8),
    Grip,
    Framing([u8; 2]),
    Corners(u8),
    Columns,
    Cover,
    Uncover,
    Tab(usize),
    Save,
    Cancel,
    Undo,
    Reset,
    Mode(usize),
    New,
    Duplicate,
    Rename,
    Move(i32),
    Delete,
    Input,
    Confirm,
    All,
    Path,
    Link(usize),
    Hide(usize),
    Copy(usize),
    Page(i32),
    Right(i32),
    Group(usize),
    Template(usize),
    Ready(usize),
    Opacity(i16),
    GalleryOpacity(Option<u8>),
    Size(usize),
    Tint,
    Remove,
    Clone,
    Note,
    Name,
    Target,
    Theme(usize),
    Toggle(usize),
    Step(usize, i32),
    Export,
    ExportPicture,
    Import,
    BackupSpace,
    PortableSpace,
    Restore,
    ImportScheme,
    Tile(usize),
    Shift(i32),
    Visibility,
    EmptySpace,
    Clear,
    Back,
    Appearance,
}
#[derive(Clone, Copy, PartialEq)]
enum Field {
    RailColor(bool),
    Pref(crate::state::Field),
    Style,
    Alias,
    BoardTitle,
    LayerText,
    LayerName,
    LayerInk,
    Search,
    Create,
    Rename,
    Name,
    Note,
}
struct Editor {
    prefs: embedded::Prefs,
    palette: palette::Picker,
    board: Option<Board>,
    personal: bool,
    gallery_filter: usize,
    // Not part of Desk or its undo history until Add or a desktop drop.
    sample: Option<(usize, Group)>,
    tpage: usize,
    library: library::Library,
    closing: bool,
    minimizing: bool,
    compact: bool,
    dragging: Option<(usize, f32, f32)>,
    width: f32,
    home: RECT,
    imports: HashMap<String, smooth_core::studio::Texture>,
    pictures: HashMap<String, Option<Rc<Bitmap>>>,
    owner: isize,
    h: HWND,
    screen: String,
    scale: f32,
    chrome: Layer,
    layer: Layer,
    _target: DesktopWindowTarget,
    _glass: Glass,
    original: Desk,
    d: Desk,
    history: Vec<(Desk, Modules, Vec<crate::state::Change>)>,
    modules: Modules,
    initial: Modules,
    designer: bool,
    theme_more: bool,
    theme_preview: usize,
    theme_motion: bool,
    behavior: bool,
    base: Theme,
    rows: Vec<(PathBuf, String)>,
    icons: HashMap<usize, Option<Rc<Bitmap>>>,
    tab: usize,
    field: Option<Field>,
    buffer: String,
    all: bool,
    apps: bool,
    descending: bool,
    category: usize,
    kinds: Vec<usize>,
    resize: Option<(f32, f32, [u8; 2])>,
    focused: Option<Action>,
    reduced: bool,
    /// Every spring and duration of the studio, with the pane switch and the
    /// system's "Animation effects" folded into `reduced`.
    motion: smooth_motion::Motion,
    /// The point the frame grows out of and folds back into: the opening click,
    /// already in client pixels. It stays a point of the frame when it moves.
    anchor: (f32, f32),
    live: Live,
    page: usize,
    right: usize,
    group: Option<usize>,
    selected: Option<usize>,
    tile: usize,
    copy_page: usize,
    global: bool,
    advanced: bool,
    confirm: bool,
    message: String,
    hot: Option<Action>,
    down: Option<Action>,
    buttons: Vec<(Rect, Action)>,
    readings: [String; 9],
}
thread_local! {static EDIT:RefCell<Option<Editor>>=const{RefCell::new(None)};}
struct Canvas<'a> {
    p: &'a Painter<'a>,
    hits: Vec<(Rect, Action)>,
    accent: Color,
    hover: Option<Action>,
    pressed: Option<Action>,
}
impl Canvas<'_> {
    fn text(&self, s: &str, a: Rect, size: f32, c: Color, bold: bool) {
        self.p.text(s, a, TextStyle { size, weight: if bold { 610 } else { 450 }, align: Align::Left, color: c, wrap: false })
    }
    fn box_at(&self, a: Rect, r: f32) {
        self.p.fill_gradient(a, r, &[(0., rgb(0xf7fbff).alpha(0.048)), (1., rgb(0xebf5fa).alpha(0.016))], false);
        self.p.stroke(a, r, 1., rgb(0xf7fbff).alpha(0.13))
    }
    fn primary(&mut self, act: Action, s: &str, a: Rect) {
        let face = if self.pressed == Some(act) { a.inset(1., 1.) } else { a };
        let color = self.accent.mix(rgb(0xffdac5), if self.hover == Some(act) { 0.38 } else { 0.10 });
        self.p.fill(face, 9., color);
        self.p.text(s, face, TextStyle { size: 14., weight: 650, align: Align::Center, color: rgb(0x211c1b), wrap: false });
        self.hits.push((a, act))
    }
    fn button(&mut self, act: Action, s: &str, a: Rect, on: bool) {
        let hot = self.hover == Some(act);
        let original = a;
        let color = if on { self.accent } else { rgb(TXT) };
        let a = if self.pressed == Some(act) { a.inset(1., 1.) } else { a };
        self.p.fill(
            a,
            12.,
            color.alpha(if on {
                0.18
            } else if hot {
                0.14
            } else {
                0.067
            }),
        );
        self.p.stroke(a, 12., 1., color.alpha(if on || hot { 0.36 } else { 0.07 }));
        self.p.text(s, a.inset(5., 0.), TextStyle { size: 13., weight: 600, align: Align::Center, color, wrap: false });
        self.hits.push((original, act))
    }
    fn arrow(&mut self, act: Action, x: f32, y: f32, up: bool) {
        self.button(act, if up { "↑" } else { "↓" }, rect(x, y, 32., 30.), false)
    }
}
fn picker(h: HWND, save: bool, link: bool) -> Option<PathBuf> {
    unsafe {
        let mut buf = [0u16; 1024];
        let mut o = OPENFILENAMEW {
            lStructSize: size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: h,
            lpstrFile: windows::core::PWSTR(buf.as_mut_ptr()),
            nMaxFile: 1024,
            lpstrFilter: if link { w!("Все файлы\0*.*\0\0") } else { w!("Morph (*.json)\0*.json\0\0") },
            lpstrDefExt: if link { PCWSTR::null() } else { w!("json") },
            Flags: OFN_NODEREFERENCELINKS | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST | if save { OFN_OVERWRITEPROMPT } else { OFN_FILEMUSTEXIST },
            ..Default::default()
        };
        let ok = if save { GetSaveFileNameW(&mut o) } else { GetOpenFileNameW(&mut o) };
        ok.as_bool().then(|| PathBuf::from(PCWSTR(buf.as_ptr()).to_string().unwrap_or_default())).filter(|p| p.is_absolute() && !p.to_string_lossy().starts_with(r"\\"))
    }
}
impl Editor {
    fn mode(&self) -> &Mode {
        &self.d.modes[self.d.active]
    }
    fn theme(&self) -> Theme {
        self.mode().theme.or(self.d.theme).filter(|t| t.valid()).unwrap_or(self.base)
    }
    fn cancel_size(&mut self) {
        if self.resize.take().is_some() {
            if let Some((old, m, changes)) = self.history.pop() {
                self.prefs.restore(changes);
                self.d = old;
                self.modules = m;
            }
        }
    }
    fn remember(&mut self) {
        if self.history.len() >= 16 {
            self.history.remove(0);
        }
        self.history.push((self.d.clone(), self.modules, self.prefs.changes.clone()))
    }
    fn set_center(&mut self, t: Theme) {
        if !t.valid() {
            self.message = "Оставьте хотя бы одну видимую плитку".into();
            return;
        }
        self.remember();
        let update = |v: &mut Theme| {
            v.tiles = t.tiles;
            v.center = t.center;
            v.large = t.large;
        };
        update(self.d.theme.get_or_insert(self.base));
        for m in &mut self.d.modes {
            if let Some(v) = m.theme.as_mut() {
                update(v);
            }
        }
    }
    fn set_theme(&mut self, t: Theme) {
        if t.valid() {
            self.remember();
            if self.global && self.tab == 3 {
                let base = t.appearance_on(self.d.theme.unwrap_or(self.base));
                self.d.theme = Some(base);
                self.d.current().theme = (base != t).then_some(t)
            } else {
                self.d.current().theme = Some(t)
            }
        }
    }
    fn reset_selection(&mut self) {
        self.library.select_all = false;
        self.library = Default::default();
        self.board = None;
        self.sample = None;
        self.palette = palette::Picker::default();
        self.theme_more = false;
        self.theme_motion = false;
        self.theme_preview = 0;
        self.icons.clear();
        self.field = None;
        self.focused = None;
        self.hot = None;
        self.buffer.clear();
        self.group = None;
        self.selected = None;
        self.page = 0;
        self.right = 0;
        self.confirm = false
    }
    /// Reset the compositor after minimizing without losing the draft.
    fn restore_frame(&mut self) {
        self.minimizing = false;
        let root = &self._glass.root;
        let _ = smooth_compose::glass::scale(root, None, 1., None, std::time::Duration::ZERO);
        let _ = smooth_compose::glass::fade(root, None, 1., std::time::Duration::ZERO, std::time::Duration::ZERO);
    }

    fn transition(&self) {
        if self.reduced {
            return;
        }
        use smooth_compose::glass::{fade, scale};
        use std::time::Duration;
        let v = &self.layer.visual;
        let _ = v.SetCenterPoint(windows_numerics::Vector3 { X: self.width * self.scale / 2., Y: H * self.scale / 2., Z: 0. });
        let _ = scale(v, Some(0.992), 1., self.motion.follow(), Duration::ZERO);
        let _ = fade(v, Some(0.84), 1., self.motion.content_in(), Duration::ZERO);
    }
    fn write_chars(&mut self, s: &str) {
        let search = self.field == Some(Field::Search);
        let max: usize = if matches!(self.field, Some(Field::Pref(_))) {
            1024
        } else if matches!(self.field, Some(Field::Note | Field::LayerText | Field::LayerName)) {
            200
        } else {
            64
        };
        let value = if search {
            self.library.inspect = None;
            &mut self.library.query
        } else {
            &mut self.buffer
        };
        if self.library.select_all {
            value.clear();
            self.library.select_all = false
        }
        if s == "\u{8}" {
            value.pop();
        } else {
            let remaining = max.saturating_sub(value.chars().count());
            value.extend(s.chars().filter(|c| !c.is_control()).take(remaining));
        }
        self.focused = None;
        self.page = 0;
    }
    fn refresh_catalog(&mut self) {
        let apps = self.rows.iter().filter(|v| app_id(&v.0).is_some()).cloned().collect();
        self.replace_catalog(&apps);
        self.page = 0;
        self.right = 0;
    }
    fn replace_catalog(&mut self, names: &HashMap<PathBuf, String>) {
        let rows = catalog(&self.d, names);
        // A background app scan can insert or reorder rows while Studio is open.
        self.library.inspect = self.library.inspect.and_then(|i| self.rows.get(i)).and_then(|(path, _)| rows.iter().position(|v| &v.0 == path));
        self.rows = rows;
        self.kinds = classify(&self.rows);
        self.icons.clear();
        self.library.hint = None;
        self.hot = None;
        self.focused = None;
    }
    fn filtered(&self) -> Vec<usize> {
        let q = self.library.query.trim().to_lowercase();
        let used: std::collections::HashSet<_> = if self.all { Default::default() } else { self.mode().groups.iter().flat_map(|g| g.items.iter()).collect() };
        let mut indices = self
            .rows
            .iter()
            .enumerate()
            .filter(|(i, (path, name))| {
                if app_id(path).is_some() != self.apps || (!self.apps && self.category != 0 && self.kinds[*i] != self.category) {
                    return false;
                }
                (self.all || !used.contains(path))
                    && (q.is_empty() || self.display(*i).to_lowercase().contains(&q) || name.to_lowercase().contains(&q) || path.to_string_lossy().to_lowercase().contains(&q))
            })
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        if !self.d.aliases.is_empty() {
            indices.sort_by_cached_key(|i| self.display(*i).to_lowercase());
        }
        if self.descending {
            indices.reverse();
        }
        indices
    }
    fn visible(&self) -> Vec<usize> {
        let used: std::collections::HashSet<_> = self.mode().groups.iter().flat_map(|g| g.items.iter()).collect();
        self.rows.iter().enumerate().filter(|(_, v)| used.contains(&v.0)).map(|(i, _)| i).collect()
    }
    fn groups(&self) -> Vec<usize> {
        self.mode().groups.iter().enumerate().filter(|(_, g)| !g.loose).map(|(i, _)| i).collect()
    }
    fn icon(&mut self, i: usize) -> Option<Rc<Bitmap>> {
        let p = &self.rows[i].0;
        let cover = self.d.modes[self.d.active].covers.get(p).or_else(|| self.d.custom_icons.get(p));
        self.icons
            .entry(i)
            .or_insert_with(|| {
                let pic = cover.and_then(|v| smooth_platform::image::local_preview(v)).or_else(|| smooth_platform::apps::icon(app_id(p).unwrap_or(&p.to_string_lossy()), 64))?;
                Some(Bitmap::new(pic.w, pic.h, pic.bgra))
            })
            .clone()
    }
    fn paint(&mut self) -> windows::core::Result<()> {
        let t = self.palette.preview(self.theme());
        let accent = smooth_core::color::readable(rgb(t.studio_accent()));
        let compact = self.compact && self.tab < 2 && self.selected.is_none() && self.field.is_none_or(|f| f == Field::Search);
        // Live Canvas is a standalone screen: no rail, the full window is the editor.
        let edit = self.board.is_some();
        let width = if compact && !edit { QUICK } else { FULL };
        let side = if edit { 0. } else if compact { 60. } else { SIDE };
        if width != self.width {
            let a = self.home;
            let s = self.scale;
            let (ww, hh) = ((width * s).ceil(), (H * s).ceil());
            self._glass.resize_overlay(ww, hh)?;
            self._glass.move_to(Shape { rect: rect(0., 0., ww, hh), radius: 26. * s }, None)?;
            unsafe {
                SetWindowPos(
                    self.h,
                    None,
                    if compact { a.left + (18. * s) as i32 } else { a.left + (a.right - a.left - ww as i32) / 2 },
                    a.top + (a.bottom - a.top - hh as i32) / 2,
                    ww as i32,
                    hh as i32,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                )?;
            }
            self.width = width
        }
        let available = if self.tab < 2 { self.filtered() } else { vec![] };
        let selected = if self.tab < 2 && !compact { self.visible() } else { vec![] };
        let groups = self.groups();
        let cards = self.tab == 2;
        let links = self.tab == 1;
        self.library.entries = available.len();
        self.library.members = selected.len();
        let count = library::ROWS;
        if self.tab == 2 {
            self.page = self.page.min(self.widget_entries().len().div_ceil(3).saturating_sub(3));
        } else {
            self.page = self.page.min(available.len().saturating_sub(count));
        }
        let left: Vec<_> = available.iter().copied().skip(self.page).take(count).collect();
        self.right = self.right.min(if cards { groups.len().saturating_sub(1) } else { selected.len().saturating_sub(library::MEMBERS) });
        let tiles: Vec<_> = if self.tab == 0 { selected.iter().copied().skip(self.right).take(library::MEMBERS).collect() } else { vec![] };
        if self.tab < 2 {
            for i in left.iter().chain(tiles.iter()) {
                self.icon(*i);
            }
            if links && !compact {
                if self.library.inspect.is_none_or(|i| !available.contains(&i)) {
                    self.library.inspect = left.first().copied();
                }
                if let Some(i) = self.library.inspect {
                    self.icon(i);
                }
            }
        }
        if cards && self.board.is_none() {
            if let Some(n) = self.group.and_then(|i| groups.iter().position(|&x| x == i)) {
                self.right = n;
            }
            self.group = self.group.filter(|&k| groups.get(self.right) == Some(&k));
            self.sync_sample();
            let needed = groups.iter().skip(self.right).take(1).flat_map(|&k| self.mode().groups[k].items.iter().take(24)).filter_map(|p| self.rows.iter().position(|v| v.0 == *p)).collect::<Vec<_>>();
            for i in needed {
                self.icon(i);
            }
        }
        if let Some(i) = self.selected {
            self.icon(i);
        }

        if cards && self.board.is_none() {
            if self.personal {
                for d in self.d.templates.iter().skip(self.tpage * 6).take(6) {
                    widget_art::warm_shots(&mut self.pictures, d);
                    if let Some(path) = &d.cover {
                        self.pictures.entry(path.clone()).or_insert_with(|| widget_art::picture(d));
                    }
                }
            }
            let group = groups.get(self.right).and_then(|i| self.d.modes[self.d.active].groups[*i].active_design());
            let sample = self.sample.as_ref().and_then(|(_, g)| g.active_design());
            for d in group.into_iter().chain(sample) {
                widget_art::warm_shots(&mut self.pictures, d);
                if let Some(path) = &d.cover {
                    self.pictures.entry(path.clone()).or_insert_with(|| widget_art::picture(d));
                }
            }
        }
        if self.tab != 4 || self.prefs.studio {
            for key in self.d.modes.iter().map(|m| &m.badge).chain(std::iter::once(&self.d.modes[self.d.active].texture)) {
                if key.len() > 3 {
                    self.pictures.entry(key.clone()).or_insert_with(|| picture_file(key));
                }
            }
        }
        if self.tab == 3 && !self.designer {
            if let Some(key) = self.d.styles.keys().nth(self.palette.offset).and_then(|name| self.d.textures.get(name)).filter(|key| !key.is_empty()) {
                self.pictures.entry(key.clone()).or_insert_with(|| picture_file(key));
            }
        }
        let modal = self.library.menu.is_some() || self.selected.is_some() || self.field.is_some_and(|f| f != Field::Search) || self.board.is_some();
        let mut hits = vec![];
        self.chrome.paint(width, H, self.scale, |p| {
            let mut bg = rgb(t.glass_rgb());
            // Preserve readable controls even if the custom desktop glass is nearly white.
            while bg.luminance() > 0.095 {
                bg = bg.mix(rgb(0x0f0d10), 0.18);
            }
            let fg = rgb(TXT);
            let density = 0.84 + t.opacity as f32 * 0.0016;
            bg = bg.mix(rgb(0x171b1d), 0.52);
            let radius = t.radius.max(12) as f32;
            p.fill_gradient(rect(0., 0., width, H), radius, &[(0., bg.mix(fg, 0.045).alpha(density)), (0.53, bg.alpha(density)), (1., bg.mix(rgb(0), 0.16).alpha(density))], true);
            p.stroke(rect(0.8, 0.8, width - 1.6, H - 1.6), radius, 1., fg.alpha(0.29));
            // The rail exists only outside the Live Canvas editor.
            if side > 0. {
                p.fill(rect(side, 18., 1., H - 36.), 0., fg.alpha(0.11));
                crate::setup::mark(p, rect(17., 23., 27., 27.), accent);
                if !compact {
                    p.text("Morph Studio", rect(52., 15., 128., 44.), TextStyle { size: 17., weight: 650, align: Align::Left, color: fg, wrap: false });
                }
                for (row, action) in RAIL.into_iter().enumerate() {
                    let (title, symbol) = match action {
                        Action::Tab(i) => (LABELS[i], SYMBOLS[i]),
                        _ => ("Live Canvas", '\u{E70F}'),
                    };
                    let y = rail_y(row);
                    let a = rect(9., y, side - 18., 43.);
                    let active = action == Action::Tab(self.tab);
                    let hover = self.hot == Some(action);
                    if active || hover {
                        p.fill(a, 13., accent.alpha(if active { 0.19 } else { 0.085 }));
                        p.stroke(a, 13., 1., accent.alpha(0.27))
                    }
                    let col = if active { accent } else { fg };
                    p.icon(symbol, rect(18., y + 10., 24., 23.), 17., col);
                    if !compact {
                        p.text(title, rect(50., y, 126., 43.), TextStyle { size: 14., weight: if active { 640 } else { 500 }, align: Align::Left, color: col, wrap: false })
                    }
                    if !modal {
                        if self.focused == Some(action) {
                            p.stroke(a, 13., 2., fg)
                        }
                        hits.push((a, action))
                    }
                }
            }
        })?;
        self.layer.paint(width, H, self.scale, |p| {
            let fg = rgb(TXT);
            p.inner(rect(side, 0., width - side, H), |p| {
                let mut u = Canvas { p, hits: vec![], accent, hover: self.hot, pressed: self.down };
                if let Some(b) = &self.board {
                    b.draw(self, &mut u)
                } else {
                    let edge = if compact { 422. } else { 1030. };
                    let heading = if self.tab == 3 { duo("Темы", "Themes") } else { LABELS[self.tab] };
                    u.text(heading, rect(27., 12., if compact { 174. } else { 390. }, 47.), if compact { 22. } else { 27. }, fg, true);
                    u.button(Action::Cancel, "×", rect(edge - 36., 18., 36., 33.), false);
                    if self.tab == 0 {
                        u.button(
                            Action::Compact,
                            if compact { "Раскрыть" } else { "Свернуть к краю" },
                            rect(edge - if compact { 161. } else { 231. }, 18., if compact { 116. } else { 185. }, 33.),
                            false,
                        )
                    }
                    if cards {
                        u.button(Action::Next(-1), "‹", rect(318., 18., 34., 34.), false);
                        draw_mark(p, space_icon(&self.mode().name, &self.mode().badge), self.pictures.get(&self.mode().badge).and_then(|i| i.as_deref()), rect(369., 24., 22., 22.), 17., accent);
                        u.text(&self.mode().name, rect(401., 16., 209., 38.), 15., fg, true);
                        u.button(Action::Next(1), "›", rect(627., 18., 34., 34.), false);
                        u.primary(Action::Art(Tool::Start(0)), "＋   Создать свой", rect(792., 16., 186., 38.))
                    }
                    p.fill(rect(24., 69., edge - 24., 1.), 0., fg.alpha(0.13));
                    if self.tab == 0 && !compact {
                        let first = self.d.active.saturating_sub(3).min(self.d.modes.len().saturating_sub(5));
                        if first > 0 {
                            u.button(Action::Mode(first - 1), "‹", rect(17., 87., 25., 33.), false)
                        }
                        for (i, m) in self.d.modes.iter().enumerate().skip(first).take(5) {
                            let x = 46. + (i - first) as f32 * 149.;
                            let active = i == self.d.active;
                            let tile = rect(x, 85., 142., 37.);
                            u.button(Action::Mode(i), "", tile, active);
                            let color = if active { u.accent } else { fg };
                            draw_mark(p, space_icon(&m.name, &m.badge), self.pictures.get(&m.badge).and_then(|i| i.as_deref()), rect(x + 8., 94., 19., 19.), 14., color);
                            u.text(&m.name, rect(x + 34., 85., 103., 37.), 13., color, true);
                        }
                        if first + 5 < self.d.modes.len() {
                            u.button(Action::Mode(first + 5), "›", rect(793., 87., 28., 33.), false)
                        }
                        u.button(Action::New, "＋ Пространство", rect(846., 85., 183., 37.), true);
                    } else if cards {
                        u.button(Action::Frame, "Импорт виджета (JSON)", rect(439., 85., 222., 35.), false);
                        if !groups.is_empty() {
                            u.button(Action::Right(0), &format!("На столе  ·  {}", groups.len()), rect(681., 85., 350., 35.), self.group.is_some());
                        }
                    } else if (self.tab != 4 || self.prefs.studio) && (self.tab != 3 || self.designer) {
                        u.button(Action::Next(-1), "‹", rect(25., 86., 33., 35.), false);
                        draw_mark(p, space_icon(&self.mode().name, &self.mode().badge), self.pictures.get(&self.mode().badge).and_then(|i| i.as_deref()), rect(70., 92., 23., 23.), 17., accent);
                        u.text(&self.mode().name, rect(102., 84., 211., 39.), 17., fg, true);
                        u.button(Action::Next(1), "›", rect(325., 86., 33., 35.), false);
                        if compact {
                            u.button(Action::New, "＋", rect(369., 86., 50., 35.), false)
                        } else if links {
                            u.text("Оформление отдельных ярлыков", rect(389., 82., 410., 42.), 15., rgb(MUTED), false);
                            u.primary(Action::Path, "＋   Добавить ярлык", rect(827., 85., 202., 37.));
                        }
                    }
                    if self.tab == 4 {
                        self.settings(&mut u)
                    } else if self.tab == 3 {
                        u.button(Action::Appearance, duo("Оформление", "Appearance"), rect(373., 15., 162., 39.), !self.designer);
                        u.button(Action::Designer, duo("Дизайнер панели", "Panel designer"), rect(542., 15., 210., 39.), self.designer);
                        if self.designer {
                            self.draw_rail(&mut u)
                        } else {
                            // Always reachable: the palette and its HEX field stay open while a theme is saved.
                            u.primary(Action::StyleName, duo("✓ Сохранить тему", "✓ Save theme"), rect(794., 15., 188., 39.));
                            self.appearance(&mut u)
                        }
                    } else if cards {
                        self.widgets(&mut u, &groups)
                    } else {
                        self.catalog_view(&mut u, &left, &tiles, compact)
                    }
                    if compact {
                        u.text(if self.message.is_empty() { "Перетащите на стол для сохранения всех правок" } else { &self.message }, rect(28., 598., 395., 29.), 13., rgb(MUTED), false);
                        u.button(Action::Undo, "↶", rect(25., 633., 44., 36.), false);
                        u.button(Action::Cancel, "Отмена", rect(77., 633., 130., 36.), false);
                        u.button(Action::Save, "Сохранить", rect(216., 633., 202., 36.), true)
                    } else {
                        u.button(Action::Undo, "↶  Назад", rect(27., 625., 99., 38.), false);
                        u.button(Action::Reset, "Сбросить", rect(137., 625., 100., 38.), false);
                        u.text(&self.message, rect(255., 623., 495., 42.), 13., rgb(MUTED), false);
                        u.button(Action::Cancel, "Отмена", rect(768., 625., 110., 38.), false);
                        u.primary(Action::Save, "Сохранить", rect(889., 625., 140., 38.));
                    }
                }
                if let Some(f) = self.field.filter(|v| *v != Field::Search) {
                    // Shade and dialog follow the real content width; W would leave the
                    // full-width Live Canvas (side = 0) partly unshaded.
                    let cw = width - side;
                    p.fill(rect(0., 0., cw, H), 25., rgb(0x100f11).alpha(0.73));
                    u.hits.clear();
                    let a = rect((cw - 496.) / 2., 230., 496., 210.);
                    p.fill(a, 24., rgb(0x2b292b));
                    u.box_at(a, 24.);
                    u.text(
                        match f {
                            Field::Pref(_) => "Изменить значение",
                            Field::RailColor(dot) => {
                                if dot {
                                    "Индикатор  ·  #RRGGBB"
                                } else {
                                    "Стекло  ·  #RRGGBB"
                                }
                            }
                            Field::Style => duo("Название темы", "Theme name"),
                            Field::Alias => "Подпись в Morph",
                            Field::Create => "Новое пространство",
                            Field::Note => "Текст заметки",
                            Field::LayerText => "Текст слоя",
                            Field::BoardTitle => "Название виджета",
                            Field::LayerName => "Имя слоя",
                            Field::LayerInk => "Цвет слоя  ·  #RRGGBB",
                            _ => "Название",
                        },
                        rect(a.x + 28., 245., 395., 44.),
                        20.,
                        rgb(TXT),
                        true,
                    );
                    if self.library.select_all && !self.buffer.is_empty() {
                        p.fill(rect(a.x + 25., 304., p.measure(&self.buffer, 17., 450).min(434.) + 6., 38.), 7., accent.alpha(0.21));
                    }
                    u.text(&format!("{}│", self.buffer), rect(a.x + 28., 296., 440., 54.), 17., accent, false);
                    u.text(&self.message, rect(a.x + 28., 341., 439., 26.), 13., accent, false);
                    u.button(Action::Back, "Отмена", rect(a.x + 213., 371., 110., 38.), false);
                    u.button(Action::Confirm, "Готово", rect(a.x + 337., 371., 129., 38.), true);
                }
                if let Some(i) = self.selected {
                    p.fill(rect(0., 0., W, H), 25., rgb(0x100f11).alpha(0.72));
                    u.hits.clear();
                    let a = rect(128., 68., 800., 554.);
                    p.fill(a, 28., rgb(0x272628).alpha(0.96));
                    u.box_at(a, 28.);
                    let path = &self.rows[i].0;
                    let [cols, rows] = self.mode().span(path);
                    u.text(self.display(i), rect(156., 85., 730., 45.), 20., rgb(TXT), true);
                    u.text(duo("Размер плитки", "Tile size"), rect(157., 141., 340., 30.), 15., accent, true);
                    let img = rect(166., 189., cols as f32 * 52., rows as f32 * 51.);
                    u.box_at(rect(154., 178., 348., 229.), 18.);
                    for n in 0..6 {
                        for j in 0..4 {
                            p.circle(191. + n as f32 * 52., 214. + j as f32 * 51., 2., rgb(TXT).alpha(0.2))
                        }
                    }
                    let shape = self.mode().tile_view.get(path).map(|v| v[1]).unwrap_or(17);
                    let round = if shape == 255 { img.w.min(img.h) * 0.5 } else { shape as f32 * 0.5 };
                    u.box_at(img, round);
                    if let Some(Some(pic)) = self.icons.get(&i) {
                        if self.mode().covers.contains_key(path) {
                            p.image_at(pic, img, round, 1., self.mode().framing(path))
                        } else {
                            p.image_fit(pic, img.inset(7., 7.), 1.)
                        }
                    }
                    p.stroke(img, round, 1.5, accent);
                    let grip = rect(img.right() - 14., img.bottom() - 14., 28., 28.);
                    p.circle(grip.cx(), grip.cy(), 8., accent);
                    u.hits.push((grip, Action::Grip));
                    for (n, (w, h)) in [(1, 1), (2, 1), (1, 2), (2, 2)].into_iter().enumerate() {
                        u.button(Action::Span(w, h), &format!("{w} × {h}"), rect(155. + n as f32 * 88., 417., 81., 32.), [w, h] == [cols, rows])
                    }
                    for (k, v) in [cols, rows].into_iter().enumerate() {
                        let x = 155. + 178. * k as f32;
                        u.button(Action::Bump(k, -1), "−", rect(x, 460., 31., 32.), false);
                        u.text(&format!("{}  {v}", ["Ширина", "Высота"][k]), rect(x + 42., 457., 92., 37.), 13., rgb(TXT), true);
                        u.button(Action::Bump(k, 1), "＋", rect(x + 133., 460., 31., 32.), false);
                    }
                    u.button(Action::Cover, "Выбрать обложку", rect(155., 503., 188., 34.), false);
                    u.button(Action::Uncover, "Значок файла", rect(352., 503., 145., 34.), false);
                    if self.tab == 0 {
                        u.text("Видимость в пространствах", rect(531., 141., 345., 30.), 15., accent, true);
                        for (n, m) in self.d.modes.iter().enumerate().skip(self.copy_page * 7).take(7) {
                            let used = self.d.contains_link(n, path);
                            u.button(Action::Copy(n), &format!("{} {}", if used { "✓" } else { "＋" }, m.name), rect(529., 179. + (n % 7) as f32 * 43., 364., 37.), used);
                        }
                        if self.d.modes.len() > 7 {
                            u.arrow(Action::Page(-1), 530., 498., true);
                            u.arrow(Action::Page(1), 574., 498., false);
                        }
                    } else {
                        let mode = self.mode();
                        let bounds = self.shortcut_preview(&u, i, rect(539., 189., 344., 180.));
                        let title = bounds.map_or_else(|| "Пример в группе".into(), |(w, h)| format!("В группе  ·  {w} × {h}"));
                        u.text(&title, rect(530., 142., 362., 38.), 16., accent, true);
                        let frame = mode.framing(path);
                        let has = mode.covers.contains_key(path);
                        for (j, (name, v)) in [("Прямые", 1), ("Скруглить", 17), ("Капсула", 255)].into_iter().enumerate() {
                            u.button(Action::Corners(v), name, rect(529. + j as f32 * 123., 388., 116., 33.), v == shape);
                        }
                        if has {
                            let fit = frame == [255, 255];
                            u.button(Action::Framing([255, 255]), "Вписать целиком", rect(529., 438., 207., 38.), fit);
                            u.button(Action::Framing([50, 50]), "Заполнить", rect(529., 486., 207., 38.), !fit);
                            for (j, name) in ["↖", "↑", "↗", "←", "●", "→", "↙", "↓", "↘"].into_iter().enumerate() {
                                let (x, y) = (j % 3, j / 3);
                                let pair = [x as u8 * 50, y as u8 * 50];
                                u.button(Action::Framing(pair), name, rect(756. + x as f32 * 46., 431. + y as f32 * 36., 42., 32.), frame == pair);
                            }
                        } else {
                            u.text("Выберите обложку для настройки кадрирования.", rect(530., 435., 350., 82.), 14., rgb(MUTED), false);
                        }
                    }
                    u.text(duo("Потяните за точку или используйте стрелки.", "Drag the handle or use the arrow keys."), rect(155., 550., 591., 47.), 13., rgb(MUTED), false);
                    u.button(Action::Back, "Готово", rect(756., 553., 137., 39.), true)
                }
                if compact {
                    if let Some(row) = RAIL.iter().position(|a| Some(*a) == self.hot.or(self.focused)) {
                        let y = rail_y(row) + 1.;
                        let r = rect(1., y, 161., 40.);
                        p.fill(r, 13., rgb(0x201e20));
                        p.stroke(r, 13., 1., accent.alpha(0.6));
                        let title = match RAIL[row] { Action::Tab(i) => LABELS[i], _ => "Live Canvas" };
                        u.text(title, r.inset(14., 0.), 14., rgb(TXT), true);
                    }
                }
                if let Some(n) = self.library.menu {
                    if self.tab == 2 && n == 9 {
                        u.hits.clear();
                        u.hits.push((rect(0., 0., W, H), Action::Dismiss));
                        let menu = rect(398., 180., 179., 150.);
                        p.fill(menu, 13., rgb(0x282628));
                        p.stroke(menu, 13., 1., fg.alpha(0.18));
                        for (i, title) in category_labels().into_iter().enumerate() {
                            u.button(Action::GalleryCategory(i), title, rect(404., 186. + 35. * i as f32, 167., 33.), self.gallery_filter == i);
                        }
                    } else {
                        self.drop_menu(&mut u, n);
                    }
                }
                if let Some(act) = self.focused {
                    if let Some((r, _)) = u.hits.iter().find(|(_, x)| *x == act) {
                        p.stroke(r.inset(-1., -1.), 12., 2., rgb(0xf0ffff));
                    }
                }
                hits.extend(u.hits.into_iter().map(|(r, a)| (r.offset(side, 0.), a)));
            });
        })?;
        self.prefs.dirty = true;
        if !self.main_prefs() {
            let _ = self.prefs.layer.visual.SetIsVisible(false);
        } else {
            // Preserve controls during a single Win32 mouse message batch until the STA repaints.
            hits.extend(self.buttons.iter().filter(|(_, a)| matches!(a, Action::PrefRow(_))).copied());
        }
        self.buttons = hits;
        Ok(())
    }

    fn widget_label(i: usize) -> String {
        if i < 4 {
            smooth_core::design::Design::preset(i + 1).title
        } else {
            WIDGETS[i - 4].into()
        }
    }
    fn widget_entries(&self) -> Vec<usize> {
        let q = self.library.query.trim().to_lowercase();
        [1, 0, 17, 3, 9, 11, 10, 2, 18, 4, 5, 6, 7, 8, 12, 13, 14, 15, 16].into_iter()
            .filter(|&i| {
                let cat = match i {
                    0 | 1 | 5 | 9 => 1,
                    4 | 13..=16 => 2,
                    _ => 3,
                };
                (self.gallery_filter == 0 || self.gallery_filter == cat) && Self::widget_label(i).to_lowercase().contains(&q)
            })
            .collect()
    }
    // Recompute the packing grid from the draft, not the last committed grid.
    // Adding a poster or resizing a tile can change the required cell size.
    fn draft_grid(&self, monitor: &str) -> Grid {
        let (w, h) = PANES.with(|p| p.try_borrow().ok()?.values().find(|p| p.name == monitor).map(|p| (p.w, p.h))).unwrap_or((1280, 720));
        self.mode().grid_for(monitor, w, h, self.theme().compact)
    }
    pub(super) fn enable_widget_layer(&mut self) {
        if self.modules.0[2] {
            return;
        }
        let old = self.modules;
        self.modules.0[2] = true;
        let next = self.modules;
        next.apply(old, &mut self.prefs.cfg);
        self.prefs.changes.push(Rc::new(move |c| next.apply(old, c)));
    }
    fn widgets(&self, u: &mut Canvas, groups: &[usize]) {
        let fg = rgb(TXT);
        let muted = rgb(MUTED);
        for (personal, title, x) in [(false, "Библиотека", 26.), (true, "Мои шаблоны", 168.)] {
            let a = rect(x, 82., 136., 40.);
            let act = Action::Art(Tool::Library(personal));
            let selected = personal == self.personal;
            u.text(title, a.inset(12., 0.), 15., if selected || self.hot == Some(act) { fg } else { muted }, selected);
            if selected {
                u.p.fill(rect(x, 122., 130., 3.), 1.5, u.accent);
            }
            u.hits.push((a, act));
        }
        if self.personal {
            u.text("Сохранённые в Live Canvas", rect(28., 139., 365., 36.), 15., muted, false);
            if self.d.templates.is_empty() {
                u.text("Сохраните свой первый шаблон в Live Canvas", rect(28., 205., 567., 38.), 16., muted, false);
            }
            u.arrow(Action::Art(Tool::Prev(-1)), 588., 139., true);
            u.arrow(Action::Art(Tool::Prev(1)), 629., 139., false);
        } else {
            let search = rect(26., 139., 363., 36.);
            let category = rect(398., 139., 179., 36.);
            for (r, action, active) in [(search, Action::Input, self.field == Some(Field::Search)), (category, Action::GalleryFilter, self.library.menu == Some(9))] {
                u.p.fill(r, 11., rgb(0xffffff).alpha(if self.hot == Some(action) { 0.09 } else { 0.045 }));
                u.p.stroke(r, 11., 1., if active { u.accent } else { rgb(TXT).alpha(0.16) });
                u.hits.push((r, action));
            }
            u.p.icon('\u{E721}', rect(36., 139., 22., 36.), 15., muted);
            let empty = self.library.query.is_empty();
            u.text(if empty { duo("Найти виджет…", "Find a widget…") } else { &self.library.query }, rect(66., 139., 310., 36.), 14., if empty { muted } else { rgb(TXT) }, false);
            u.text(category_labels()[self.gallery_filter], rect(411., 139., 132., 36.), 14., rgb(TXT), false);
            u.p.icon('\u{E70D}', rect(545., 139., 24., 36.), 12., muted);
            u.arrow(Action::Page(-1), 588., 139., true);
            u.arrow(Action::Page(1), 629., 139., false);
        }
        let entries = self.gallery_page();
        if entries.is_empty() && !self.personal {
            u.text("Нет совпадений. Измените запрос или категорию.", rect(28., 204., 624., 40.), 15., muted, false);
        }
        for (j, i) in entries.into_iter().enumerate() {
            self.gallery_card(u, j, i);
        }
        if self.group.is_none() {
            self.gallery_inspector(u, groups.is_empty());
            return;
        }
        u.box_at(rect(681., 138., 350., 464.), 20.);
        u.text(&format!("На столе  ·  {} из {}", if groups.is_empty() { 0 } else { self.right + 1 }, groups.len()), rect(700., 150., 224., 35.), 16., fg, true);
        if groups.len() > 1 {
            u.arrow(Action::Right(-1), 930., 150., true);
            u.arrow(Action::Right(1), 972., 150., false);
        }
        for &k in groups.iter().skip(self.right).take(1) {
            let g = &self.mode().groups[k];
            let x = 697.;
            let y = 196.;
            let r = rect(x, y, 318., 118.);
            let c = rgb([self.theme().studio_accent(), 0x86dec3, 0xae86fc, 0xffaf73][g.tint.min(3) as usize]);
            u.p.fill_gradient(r, 20., &[(0., c.alpha(0.19)), (1., c.alpha(0.025))], true);
            u.box_at(r, 20.);
            if self.group == Some(k) || self.hot == Some(Action::Group(k)) {
                u.p.stroke(r, 20., 1.6, u.accent)
            }
            u.hits.push((r, Action::Group(k)));
            if let Some(d) = g.active_design() {
                let pic = d.cover.as_ref().and_then(|k| self.pictures.get(k)).and_then(|v| v.as_deref());
                widget_art::draw_shots(u.p, d, r.inset(4., 4.), &self.live, pic, &self.pictures);
                continue;
            }
            if matches!(g.card, 9 | 10) {
                self.live.draw(u.p, g.card, r, c);
                continue;
            }
            u.p.icon(
                GLYPHS[match g.card {
                    9 => 13,
                    10 => 14,
                    _ => g.card.min(8) as usize,
                }],
                rect(x + 14., y + 13., 24., 24.),
                18.,
                c,
            );
            u.text(&g.title, rect(x + 44., y + 10., 252., 31.), 14., rgb(TXT), true);
            if g.card == 0 {
                if g.items.is_empty() {
                    u.text("Выберите группу и добавьте ярлыки", rect(x + 18., y + 49., 288., 45.), 14., rgb(MUTED), false)
                }
                let scale = self.draft_grid(&g.monitor);
                let metrics = self.mode().tile_metrics(g, scale);
                let cells = self.mode().cells(g, metrics);
                let ratio = (64. / (metrics.area.1 - 48).max(1) as f32).min(272. / metrics.area.0 as f32);
                for cell in cells.iter().take_while(|v| v.page == 0) {
                    let path = &g.items[cell.item];
                    let (l, t, w, h) = cell.bounds(metrics);
                    let area = rect(x + 13. + l as f32 * ratio, y + 44. + (t - 46) as f32 * ratio, w as f32 * ratio, h as f32 * ratio);
                    let corner = self.mode().corners(path, w, h) * ratio;
                    u.box_at(area, corner);
                    if let Some(Some(pic)) = self.rows.iter().position(|v| &v.0 == path).and_then(|i| self.icons.get(&i)) {
                        if self.mode().covers.contains_key(path) {
                            u.p.image_at(pic, area, corner, 1., self.mode().framing(path))
                        } else {
                            u.p.image_fit(pic, area.inset(2., 2.), 1.)
                        }
                    }
                }
                if !cells.is_empty() {
                    u.text(&format!("{} шт.", cells.len()), rect(x + 240., y + 12., 65., 26.), 12., rgb(MUTED), false);
                }
            } else if g.card == 6 && g.note.is_empty() {
                u.text("Добавьте текст заметки", rect(x + 15., y + 42., 286., 58.), 15., rgb(MUTED), false);
            } else {
                u.text(if g.card == 6 { &g.note } else { &self.readings[g.card.min(8) as usize] }, rect(x + 15., y + 42., 288., 58.), if g.card == 1 { 30. } else { 16. }, rgb(TXT), true)
            }
        }
        if let Some(g) = self.group.and_then(|k| self.mode().groups.get(k)) {
            u.button(Action::Name, &format!("{}   ✎", g.title), rect(699., 326., 314., 35.), false);
            let chosen = gallery::size_index(g);
            for (i, label) in ["Малый", "Средний", "Крупный"].iter().enumerate() {
                u.button(Action::Size(i), label, rect(699. + i as f32 * 107., 374., 100., 34.), chosen == i);
            }
            u.button(Action::Tint, "Цвет  ›", rect(699., 421., 103., 34.), false);
            if let Some(d) = g.active_design() {
                u.button(Action::Opacity(-5), "−", rect(815., 421., 39., 34.), false);
                u.text(&format!("Фон {}%", d.opacity), rect(866., 421., 100., 34.), 14., fg, false);
                u.button(Action::Opacity(5), "＋", rect(973., 421., 40., 34.), false);
            }
            if g.card == 0 {
                u.button(Action::Columns, &format!("Столбцы  ·  до {}  ›", g.sizes[3].clamp(2, 6)), rect(815., 421., 198., 34.), false);
            }
            if matches!(g.card, 1 | 9 | 10 | 11) {
                u.button(Action::Art(Tool::Edit), "Открыть в Live Canvas", rect(699., 471., 314., 42.), true);
            } else if matches!(g.card, 0 | 6) {
                u.button(Action::Note, if g.card == 6 { "Текст заметки" } else { "Добавить ярлыки" }, rect(699., 471., 314., 42.), true);
            }
            u.button(Action::Clone, "Дублировать", rect(699., 540., 152., 38.), false);
            u.button(Action::Remove, "Убрать", rect(861., 540., 152., 38.), false);
        }
    }
    fn settings(&self, u: &mut Canvas) {
        self.navigate(u);
        if !self.prefs.studio {
            return;
        }
        u.button(Action::Scope(false), "Модули", rect(410., 85., 147., 36.), !self.behavior);
        u.button(Action::Scope(true), "Пространство и центр управления", rect(565., 85., 365., 36.), self.behavior);
        if !self.behavior {
            u.text("Общие для всех пространств", rect(32., 134., 465., 39.), 17., rgb(TXT), true);

            for (i, (title, hint)) in [
                ("Заменить панель Windows", "При отключении останется штатная панель"),
                ("Рабочий стол Morph", "При включении заменяет значки Windows"),
                ("Виджеты и группы", "На рабочем столе Morph"),
                ("Пуск и поиск", "Меню приложений на панели Morph"),
                ("Быстрые настройки", "Сеть, звук, питание и устройства"),
                ("Переключатель окон", "Открывать Morph по Alt + Tab"),
                ("Уведомления", "Показывать уведомления в Morph"),
                ("Клавиша Windows", "Открывать Пуск Morph"),
                ("Клавиши мультимедиа", "Обрабатывать команды воспроизведения"),
                ("Игровой режим", "Скрывать панель в полноэкранных играх"),
            ]
            .into_iter()
            .enumerate()
            {
                let on = self.modules.0[i];
                let x = 25. + (i % 2) as f32 * 510.;
                let y = 185. + (i / 2) as f32 * 83.;
                let r = rect(x, y, 495., 74.);
                let action = Action::Module(i);
                u.box_at(r, 16.);
                if self.hot == Some(action) {
                    u.p.stroke(r, 16., 1., u.accent.alpha(0.6));
                }
                u.text(title, rect(x + 17., y + 8., 392., 28.), 16., rgb(TXT), true);
                u.text(hint, rect(x + 17., y + 35., 400., 29.), 13., rgb(MUTED), false);
                u.p.fill(rect(x + 424., y + 24., 50., 26.), 13., if on { u.accent } else { rgb(TXT).alpha(0.21) });
                u.p.circle(x + if on { 461. } else { 437. }, y + 37., 9., if on { rgb(0x282427) } else { rgb(TXT) });
                u.hits.push((r, action));
            }
            return;
        }
        let t = self.theme();
        u.box_at(rect(24., 140., 492., 456.), 20.);
        u.text(&format!("Только здесь · {}", self.mode().name), rect(47., 161., 410., 46.), 19., rgb(TXT), true);
        for (i, (title, on, desc)) in [
            ("Компактно", t.compact, "Уменьшить расстояния между группами"),
            ("По сетке", t.snap, "Выравнивать ярлыки после перемещения"),
            ("Лёгкий режим", t.light, "Отключить переходы для этого пространства"),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 222. + 107. * i as f32;
            u.button(Action::Toggle(i), if on { "Вкл" } else { "Выкл" }, rect(391., y, 95., 38.), on);
            u.text(title, rect(49., y, 310., 38.), 16., rgb(TXT), true);
            u.text(desc, rect(49., y + 37., 433., 38.), 14., rgb(MUTED), false)
        }
        u.box_at(rect(534., 140., 498., 456.), 20.);
        u.text("Центр управления · все пространства", rect(556., 156., 420., 45.), 19., rgb(TXT), true);
        u.button(Action::Toggle(3), if t.center { "Включён" } else { "Выключен" }, rect(556., 215., 205., 40.), t.center);
        u.button(Action::Toggle(4), "Крупные кнопки", rect(772., 215., 239., 40.), t.large);
        u.text("Перетащите плитку или используйте стрелки", rect(556., 280., 452., 38.), 14., rgb(MUTED), false);
        for (i, &key) in t.tiles.iter().enumerate() {
            u.button(Action::Tile(i), CONTROLS[key as usize], rect(552. + (i % 3) as f32 * 156., 333. + (i / 3) as f32 * 50., 148., 43.), self.tile == i)
        }
        u.button(Action::Shift(-1), "←", rect(554., 515., 62., 41.), false);
        u.button(Action::Shift(1), "→", rect(624., 515., 62., 41.), false);
        u.button(Action::Visibility, "Скрыть / вернуть", rect(695., 515., 313., 41.), false);
    }
    fn change(&mut self, a: Action) -> bool {
        use Action::*;
        let idx = self.d.active;
        let k = self.group.filter(|&i| i < self.mode().groups.len());
        let tile = self.selected.or(self.library.inspect.filter(|_| self.tab == 1)).filter(|&i| i < self.rows.len());
        let mut t = self.theme();
        if a != ThemeMotion {
            self.theme_motion = false;
        }
        self.library.hint = None;
        self.library.menu = None;
        if a != Input && self.field == Some(Field::Search) {
            self.field = None;
        }
        let question = match a {
            Delete if self.d.modes.len() == 1 => "Удалить последнее? Останется пустое пространство.",
            Delete => "Удалить пространство?",
            EmptySpace => "Убрать все ярлыки и виджеты? Файлы сохранятся.",
            _ => "Скрыть все ярлыки?",
        };
        let confirmed = self.confirm && self.message == question;
        self.confirm = false;
        self.message.clear();
        match a {
            Art(t) => {
                self.focused = None;
                self.art(t)
            }
            Texture(_) | Badge(_) => {
                let value = match a {
                    Badge(i) if i < SPACE_MARKS.len() => SPACE_MARKS[i].to_string(),
                    Badge(8) | Texture(false) => String::new(),
                    _ => {
                        let Some(path) = picker(self.h, false, true) else { return false };
                        let file = path.to_string_lossy().to_string();
                        let Some(pic) = picture_file(&file) else {
                            self.message = "Выберите локальное изображение до 32 МБ".into();
                            return false;
                        };
                        self.pictures.insert(file.clone(), Some(pic));
                        file
                    }
                };
                self.remember();
                if matches!(a, Texture(_)) {
                    self.d.current().texture = value;
                } else {
                    self.d.current().badge = value;
                }
            }
            Compact => self.compact = !self.compact,
            Drop(n) => {
                self.library.menu = Some(n);
                self.focused = None;
            }
            Dismiss | Scroll(_) => {}
            Empty => {
                self.library.query.clear();
                self.page = 0;
                self.field = Some(Field::Search)
            }
            ShowAll => {
                self.library.query.clear();
                self.category = 0;
                self.all = true;
                self.page = 0;
            }
            Unpick => {
                self.library.picks.clear();
                self.library.anchor = None;
            }
            Pick(i) => {
                let path = self.rows[i].0.clone();
                let list = self.filtered();
                let range = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState(16) < 0 };
                let a = self.library.anchor.as_ref().and_then(|p| list.iter().position(|&j| self.rows[j].0 == *p));
                let b = list.iter().position(|&j| j == i);
                if let Some((a, b)) = a.zip(b).filter(|_| range) {
                    for &j in &list[a.min(b)..=a.max(b)] {
                        self.library.picks.insert(self.rows[j].0.clone());
                    }
                } else {
                    if !self.library.picks.remove(&path) {
                        self.library.picks.insert(path.clone());
                    }
                    self.library.anchor = Some(path);
                }
                self.library.inspect = Some(i);
                self.compact = false;
                self.library.offset = 0;
            }
            BatchIcon(add) => {
                let icon = if add {
                    let Some(path) = picker(self.h, false, true) else { return false };
                    let file = path.to_string_lossy().into_owned();
                    if smooth_platform::image::local_preview(&file).is_none() {
                        self.message = "Выберите локальное изображение".into();
                        return false;
                    }
                    Some(file)
                } else {
                    None
                };
                self.remember();
                for path in &self.library.picks {
                    if let Some(file) = &icon {
                        self.d.custom_icons.insert(path.clone(), file.clone());
                    } else {
                        self.d.custom_icons.remove(path);
                    }
                }
                self.icons.clear();
            }
            Inspect(i) => {
                if self.tab == 0 && unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState(16) < 0 || windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState(17) < 0 } {
                    return self.change(Pick(i));
                }
                self.library.picks.clear();
                self.library.anchor = Some(self.rows[i].0.clone());
                self.library.inspect = Some(i);
                self.compact = false;
                self.library.offset = 0;
            }
            Detail(i) => {
                self.selected = Some(i);
                self.copy_page = 0;
            }
            Tick(i) => return self.change(Link(i)),
            Member(n) => {
                if !self.library.picks.is_empty() {
                    self.remember();
                    self.d.assign(n, &self.library.picks, &self.screen);
                    if n == idx {
                        self.group = None;
                    }
                } else if let Some(i) = self.library.inspect {
                    self.remember();
                    let p = &self.rows[i].0;
                    self.d.visible_link(n, p, &self.screen, !self.d.contains_link(n, p), None);
                    self.group = None;
                }
            }
            Alias => {
                if let Some(i) = self.library.inspect {
                    self.buffer = self.display(i).into();
                    self.field = Some(Field::Alias);
                    self.library.select_all = true;
                }
            }
            Icon | DefaultIcon => {
                if let Some(i) = self.library.inspect {
                    let p = self.rows[i].0.clone();
                    if a == DefaultIcon {
                        self.remember();
                        self.d.custom_icons.remove(&p);
                        self.d.aliases.remove(&p);
                    } else if let Some(image) = picker(self.h, false, true) {
                        let file = image.to_string_lossy().into_owned();
                        if smooth_platform::image::local_preview(&file).is_some() {
                            self.remember();
                            self.d.custom_icons.insert(p.clone(), file);
                            self.d.library.insert(p.clone());
                            if self.mode().covers.contains_key(&p) {
                                self.message = "Собственная обложка пространства имеет приоритет".into();
                            }
                        } else {
                            self.message = "Нужно локальное изображение до 32 МБ".into();
                        }
                    }
                    self.icons.remove(&i);
                }
            }
            Colour(c) => self.choose_color(c),
            Next(delta) => {
                let j = (idx as i32 + delta).rem_euclid(self.d.modes.len() as i32);
                self.change(Mode(j as usize));
            }
            Cancel => return true,
            Module(i) => {
                self.remember();
                let old = self.modules;
                self.modules.0[i] ^= true;
                let next = self.modules;
                next.apply(old, &mut self.prefs.cfg);
                self.prefs.changes.push(Rc::new(move |c| next.apply(old, c)));
            }
            Scope(b) => self.behavior = b,
            Designer => {
                self.tab = 3;
                self.reset_selection();
                self.designer = true;
                self.prefs.lang = false;
                self.focused = None;
            }
            Rail(cmd) => self.rail_control(cmd),
            Prefs(studio) => {
                self.prefs.cfg.bar.set_unified(self.active_bar().unified);
                self.designer = false;
                self.prefs.studio = studio;
                self.prefs.spkeys = false;
                self.prefs.scroll = 0.;
                self.prefs.lang = false;
                self.focused = None;
            }
            Section(i) => {
                self.prefs.page = crate::state::Page::ALL[i];
                self.prefs.spkeys = false;
                self.prefs.lang = false;
                self.prefs.scroll = 0.;
            }
            SpaceKeys => {
                self.prefs.spkeys = !self.prefs.spkeys;
                self.prefs.dirty = true;
                self.focused = None;
            }
            PrefRow(i) => self.pref_action(i),
            Save => {
                if self.persist_images().is_err() {
                    self.message = "Не удалось записать фон темы. Повторите сохранение.".into();
                    return false;
                }
                QUEUE.with(|q| {
                    q.borrow_mut().push((
                        self.owner,
                        Event::Selection(Box::new(Draft { original: self.original.clone(), next: self.d.clone(), changes: (self.initial, self.modules), prefs: self.prefs.changes.clone() })),
                    ))
                });
                return true;
            }
            Undo => {
                if let Some((d, modules, changes)) = self.history.pop() {
                    self.prefs.restore(changes);
                    self.d = d;
                    self.prefs.cfg.bar.set_unified(self.active_bar().unified);
                    self.modules = modules;
                    self.reset_selection()
                }
            }
            Reset => {
                if self.designer {
                    self.rail_control(Control::Preset(0));
                } else if self.tab == 3 {
                    self.set_theme(self.base.appearance_on(t))
                } else if self.tab == 4 && (!self.prefs.studio || !self.behavior) {
                    self.remember();
                    self.prefs.restore(Vec::new());
                    self.modules = self.initial;
                } else if self.tab == 4 {
                    t.compact = self.base.compact;
                    t.snap = self.base.snap;
                    t.light = self.base.light;
                    self.set_theme(t)
                } else {
                    self.remember();
                    self.d = self.original.clone();
                    self.reset_selection()
                }
            }
            CanvasEntry => {
                if self.board.is_none() {
                    self.change(Tab(2));
                    self.art(Tool::Start(0));
                }
            }
            Tab(i) => {
                self.designer = false;
                self.tab = i;
                self.behavior = false;
                self.compact = false;
                self.prefs.lang = false;
                self.personal = false;
                self.tpage = 0;
                self.reset_selection();
            }
            Appearance => {
                self.designer = false;
                self.tab = 3;
                self.reset_selection()
            }
            Mode(i) => {
                self.d.active = i;
                self.reset_selection();
            }
            New | Rename | Name | Note => {
                if a == Note && k.is_some_and(|i| self.mode().groups[i].card == 0) {
                    self.tab = 0;
                    self.all = true;
                    self.message = "Выберите ярлык слева, чтобы поместить его в группу".into();
                } else {
                    self.buffer = match a {
                        Rename => self.mode().name.clone(),
                        Name => self.mode().groups[k.unwrap()].title.clone(),
                        Note => self.mode().groups[k.unwrap()].note.clone(),
                        _ => String::new(),
                    };
                    self.library.select_all = true;
                    self.field = Some(match a {
                        Rename => Field::Rename,
                        Name => Field::Name,
                        Note => Field::Note,
                        _ => Field::Create,
                    })
                }
            }
            Confirm => {
                let val = self.buffer.trim().to_owned();
                if matches!(self.field, Some(Field::Rename | Field::Create)) && self.d.name_used(&val, self.field == Some(Field::Create)) {
                    self.message = "Такое пространство уже существует".into();
                    return false;
                }
                if let Some(Field::Pref(f)) = self.field.take_if(|f| matches!(f, Field::Pref(_))) {
                    use crate::state::Field as F;
                    match f {
                        F::Name => self.pref_change(Rc::new(move |c| c.general.name = val.clone())),
                        F::Github => self.pref_change(Rc::new(move |c| c.feeds.github = val.clone())),
                        F::Font => self.pref_change(Rc::new(move |c| c.look.font = val.clone())),
                        _ => self.prefs.submitted = Some((f, val)),
                    }
                    return false;
                }
                if let Some(Field::RailColor(marker)) = self.field {
                    let hex = val.strip_prefix('#').unwrap_or(&val);
                    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                        self.message = "Нужны шесть цифр HEX, например FF9870".into();
                        return false;
                    }
                    self.rail_control(Control::Ink(marker, u32::from_str_radix(hex, 16).ok()));
                    self.field = None;
                    self.buffer.clear();
                    self.library.select_all = false;
                    return false;
                }
                if val.is_empty() && self.field != Some(Field::Note) {
                    self.message = "Введите непустое название".into();
                    return false;
                }
                if self.field == Some(Field::Style) && (self.d.styles.len() >= 32 || val.chars().count() > 36 || self.d.styles.keys().any(|k| k.to_lowercase() == val.to_lowercase())) {
                    self.message = "Выберите уникальное имя до 36 знаков. Максимум 32 темы.".into();
                    return false;
                }
                if matches!(self.field, Some(Field::LayerText | Field::BoardTitle | Field::LayerName | Field::LayerInk)) {
                    if self.field == Some(Field::LayerInk) && (val.len() != 6 || !val.bytes().all(|c| c.is_ascii_hexdigit())) {
                        self.message = "Цвет слоя в формате RRGGBB, например ffac8c".into();
                        return false;
                    }
                    if let Some(b) = &mut self.board {
                        b.input(self.field.unwrap(), val)
                    }
                    self.field = None;
                    return false;
                }
                self.remember();
                match self.field {
                    Some(Field::Create) => {
                        self.d.create_space(val);
                        self.reset_selection()
                    }
                    Some(Field::Style) => {
                        self.d.skins.insert(val.clone(), self.active_bar().faces);
                        self.d.textures.insert(val.clone(), self.mode().texture.clone());
                        self.d.styles.insert(val.clone(), self.theme());
                        self.palette.offset = self.d.styles.keys().position(|name| name == &val).unwrap_or(0);
                        self.message = duo("Тема добавлена в черновик · нажмите «Сохранить»", "Theme added to draft · click Save").into();
                    }
                    Some(Field::Alias) => {
                        if let Some(i) = self.library.inspect {
                            let p = self.rows[i].0.clone();
                            self.d.library.insert(p.clone());
                            self.d.aliases.insert(p, val);
                        }
                    }
                    Some(Field::Rename) => self.d.current().name = val,
                    Some(Field::Note) => self.d.current().groups[k.unwrap()].note = val,
                    Some(Field::Name) => self.d.current().groups[k.unwrap()].title = val,
                    _ => {}
                }
                self.field = None;
            }
            Back => {
                if self.field == Some(Field::Search) {
                    self.library.query.clear();
                    self.page = 0;
                }
                self.field = None;
                self.selected = None;
                self.buffer.clear()
            }
            Duplicate => {
                self.remember();
                let base = format!("{} · копия", self.mode().name);
                let mut title = base.clone();
                let mut n = 1;
                while self.d.modes.iter().any(|m| m.name == title) {
                    n += 1;
                    title = format!("{base} {n}")
                }
                self.d.duplicate(title);
                self.reset_selection()
            }
            Move(delta) => {
                let to = idx.saturating_add_signed(delta as isize).min(self.d.modes.len() - 1);
                self.remember();
                self.d.modes.swap(idx, to);
                self.d.active = to
            }
            Clear | Delete | EmptySpace => {
                if !confirmed {
                    self.confirm = true;
                    self.library.menu = Some(3);
                    self.message = question.into()
                } else {
                    self.remember();
                    if a == Clear {
                        self.d.choose(&Default::default(), &self.screen)
                    } else {
                        self.d.clear_current(a == Delete);
                    }
                    self.reset_selection();
                    self.message = "Изменение в проекте · можно отменить до сохранения".into();
                }
            }
            Corners(..) | Framing(..) => {
                if let Some(i) = self.selected {
                    let path = self.rows[i].0.clone();
                    self.remember();
                    let m = self.d.current();
                    match a {
                        Corners(r) => m.tile_view.entry(path).or_insert([44, 17, 100, 1])[1] = r,
                        Framing([50, 50]) => {
                            m.crop.remove(&path);
                        }
                        Framing(f) => {
                            m.crop.insert(path, f);
                        }
                        _ => {}
                    }
                }
            }
            Bump(..) | Span(..) => {
                if let Some(i) = tile {
                    let path = self.rows[i].0.clone();
                    let mut size = self.mode().span(&path);
                    match a {
                        Bump(k, n) => size[k] = size[k].saturating_add_signed(n).clamp(1, [6, 4][k]),
                        Span(w, h) => size = [w, h],
                        _ => {}
                    }
                    if size != self.mode().span(&path) {
                        self.remember();
                        self.d.current().spans.insert(path, size);
                    }
                }
            }
            Cover | Uncover => {
                if let Some(i) = tile {
                    let path = self.rows[i].0.clone();
                    if a == Uncover {
                        self.remember();
                        self.d.current().crop.remove(&path);
                        self.d.current().covers.remove(&path);
                    } else if let Some(f) = picker(self.h, false, true) {
                        let f = f.to_string_lossy().into_owned();
                        if smooth_platform::image::local_preview(&f).is_some() {
                            self.remember();
                            self.d.current().crop.remove(&path);
                            self.d.current().covers.insert(path, f);
                        } else {
                            self.message = "Выберите локальное изображение до 32 МБ".into();
                        }
                    }
                    self.icons.remove(&i);
                    self.icon(i);
                }
            }
            Source(apps) => {
                self.library.inspect = None;
                self.apps = apps;
                self.page = 0;
            }
            Filter(n) => {
                self.library.inspect = None;
                self.category = n;
                self.page = 0;
            }
            Order(value) => {
                self.descending = value;
                self.page = 0;
            }
            Frame => {
                if let Some(f) = picker(self.h, false, false) {
                    let bytes = local_widget(&f);
                    if let Some(item) = bytes.as_deref().and_then(smooth_core::frame_widget::convert) {
                        let template = match item.card {
                            9 => 13,
                            10 => 14,
                            n => n as usize,
                        };
                        self.change(Template(template));
                        if let Some(i) = self.group {
                            let g = &mut self.d.current().groups[i];
                            g.title = item.title;
                            g.note = item.credit;
                            g.sizes = [[38, 58, 8, 3, 2], [62, 76, 10, 3, 2], [92, 104, 12, 2, 2]][item.size];
                            self.message = "Предпросмотр в стиле Morph · отмена через «Назад»".into();
                        }
                    } else {
                        self.message = "Нужен локальный widget.json с одним совместимым элементом".into();
                    }
                }
            }
            Refresh => self.refresh_catalog(),
            All => {
                self.all = !self.all;
                self.page = 0
            }
            Input => {
                self.library.select_all = true;
                self.field = Some(Field::Search);
                self.page = 0
            }
            Path => {
                if let Some(path) = picker(self.h, false, true) {
                    let i = self.rows.iter().position(|v| v.0 == path).unwrap_or_else(|| {
                        self.kinds.push(smooth_core::studio::category(&path, path.is_dir()));
                        self.rows.push((path.clone(), path.file_name().unwrap_or_default().to_string_lossy().into_owned()));
                        self.rows.len() - 1
                    });
                    if self.tab == 1 {
                        self.library.inspect = Some(i);
                        self.library.query.clear();
                        self.apps = app_id(&path).is_some();
                        self.category = 0;
                        self.all = true;
                        self.page = self.filtered().iter().position(|&n| n == i).unwrap_or(0);
                    }
                    if !self.d.contains_link(idx, &path) {
                        self.change(Link(i));
                    } else if self.tab != 1 {
                        self.selected = Some(i)
                    }
                }
            }
            Copy(m) => {
                if let Some(i) = self.selected {
                    self.remember();
                    let path = &self.rows[i].0;
                    self.d.visible_link(m, path, &self.screen, !self.d.contains_link(m, path), None);
                    self.group = None
                } else {
                    self.selected = self.visible().first().copied();
                    self.copy_page = 0
                }
            }
            Link(i) | Hide(i) => {
                if self.tab == 0 && !self.compact && unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState(16) < 0 || windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState(17) < 0 } {
                    return self.change(Pick(i));
                }
                self.remember();
                let path = &self.rows[i].0;
                let on = !self.d.contains_link(idx, path);
                let moving = a == Link(i) && !on && k.is_some_and(|j| self.mode().groups.get(j).is_some_and(|g| !g.loose && g.card == 0 && !g.items.contains(path)));
                if moving {
                    let dest = k.unwrap();
                    for g in &mut self.d.current().groups {
                        g.items.retain(|p| p != path);
                    }
                    self.d.current().groups[dest].items.push(path.clone());
                    let gone = self.mode().groups[..dest].iter().filter(|g| g.loose && g.items.is_empty()).count();
                    self.d.current().groups.retain(|g| !g.loose || !g.items.is_empty());
                    self.group = Some(dest - gone);
                    self.message = "Ярлык перенесён в группу · исходный файл сохранён".into();
                    return false;
                }
                self.d.visible_link(idx, path, &self.screen, on, k);
                if !on {
                    self.group = None
                }
                if on {
                    self.right = self.visible().iter().position(|v| *v == i).unwrap_or_default();
                }
                self.message =
                    if on { "Добавлено · ПКМ для размера и выбора пространств" } else { "Скрыто только здесь · файл сохранён" }.into()
            }
            Page(n) => {
                if self.selected.is_some() {
                    self.copy_page = self.copy_page.saturating_add_signed(n as isize).min((self.d.modes.len() - 1) / 7)
                } else {
                    self.page = self.page.saturating_add_signed(n as isize)
                }
            }
            Right(n) => {
                if self.tab == 0 && !self.library.picks.is_empty() {
                    self.library.offset = self.library.offset.saturating_add_signed(n as isize).min(self.d.modes.len().saturating_sub(library::INSPECT_COUNT));
                    return false;
                }
                self.right = self.right.saturating_add_signed(n as isize);
                if self.tab == 2 {
                    let groups = self.groups();
                    self.right = self.right.min(groups.len().saturating_sub(1));
                    self.group = groups.get(self.right).copied();
                }
            }
            Target => {
                let choices = self.groups().into_iter().filter(|&i| self.mode().groups[i].card == 0).collect::<Vec<_>>();
                self.group = choices.get(k.and_then(|i| choices.iter().position(|v| *v == i)).map_or(0, |j| j + 1)).copied();
                if choices.is_empty() {
                    self.message = "Создайте группу на вкладке «Виджеты»".into()
                }
            }
            Group(i) => {
                self.group = Some(i);
                let g = &self.mode().groups[i];
                if g.card != 6 && g.note.starts_with("Frame Rust · ") {
                    self.message = g.note.clone();
                }
            }
            Browse(i) => {
                self.group = None;
                if self.sample.as_ref().is_none_or(|(id, _)| *id != i) {
                    self.sample = self.widget_sample(i).map(|g| (i, g));
                }
            }
            Ready(i) => {
                let Some(g) = self.sample.as_ref().filter(|(id, _)| *id == i).map(|(_, g)| g.clone()).or_else(|| self.widget_sample(i)) else { return false };
                if g.design.as_ref().is_some_and(|d| !d.valid() || d.layers.is_empty()) {
                    self.message = "Добавьте хотя бы один слой в Live Canvas".into();
                    return false;
                }
                self.add_widget(g);
                self.enable_widget_layer();
                self.message = "Добавлено · перетаскивание на стол сохраняет все правки".into();
            }
            Template(i) => {
                if let Some(g) = self.widget_sample(i + 4) {
                    self.add_widget(g);
                }
            }
            Clone => {
                if let Some(k) = k {
                    let mut g = self.mode().groups[k].clone();
                    g.title.push_str(crate::ui::duo(" · копия", " · copy"));
                    g.free = false;
                    self.add_widget(g);
                }
            }
            Remove => {
                if let Some(i) = k {
                    self.remember();
                    self.d.remember_links();
                    self.d.current().groups.remove(i);
                    self.group = None;
                }
            }
            GalleryOpacity(_) => {} // Pointer capture updates the gallery draft only.
            Size(_) | Tint | Columns | Opacity(_) | WidgetFont => {
                if let Some(i) = k {
                    self.remember();
                    gallery::adjust(&mut self.d.current().groups[i], a);
                } else if let Some((_, g)) = &mut self.sample {
                    gallery::adjust(g, a);
                }
            }
            ThemeMore => {
                self.theme_more = !self.theme_more;
                self.palette.expanded = false;
            }
            ThemePreview => self.theme_preview = (self.theme_preview + 1) % 3,
            ThemeMotion => {
                self.palette.expanded = false;
                self.theme_motion = !self.theme_motion;
            }
            ThemeMotionPick(i) => {
                use smooth_core::config::MotionStyle;
                let style = if i == 0 { MotionStyle::Calm } else { MotionStyle::Springy };
                if self.prefs.cfg.look.style != style {
                    self.remember();
                    self.prefs.cfg.look.style = style;
                    self.prefs.changes.push(Rc::new(move |cfg| cfg.look.style = style));
                    self.prefs.dirty = true;
                }
            }
            Theme(3) => {
                // Light colours are appearance data, independent of the low-effects flag.
                t.surface = Some(0xe4e8ee);
                t.backing = Some(0xf1f3f6);
                t.ink = Some(0x20232b);
                t.accent = 0xe87858;
                t.studio_rgb = Some(t.accent);
                t.radius = 16;
                t.opacity = 82;
                self.set_theme(t)
            }
            Theme(i) => {
                t.accent = [0x5ae2bd, 0xffab90, 0xc19dff][i];
                t.surface = None;
                t.backing = None;
                t.studio_rgb = Some(t.accent);
                t.ink = None;
                t.glass = [2, 0, 3][i];
                t.highlight = [3, 0, 4][i];
                t.radius = [19, 9, 24][i];
                t.opacity = [67, 89, 57][i];
                self.set_theme(t)
            }
            Toggle(5) => self.global = !self.global,
            Toggle(6) => self.advanced = !self.advanced,
            Toggle(i) => {
                let v = match i {
                    0 => &mut t.compact,
                    1 => &mut t.snap,
                    2 => &mut t.light,
                    3 => &mut t.center,
                    _ => &mut t.large,
                };
                *v = !*v;
                if i >= 3 {
                    self.set_center(t)
                } else {
                    self.set_theme(t)
                }
            }
            Step(i, n) => {
                let v = match i {
                    0 => &mut t.scale,
                    1 => &mut t.gap,
                    2 => &mut t.opacity,
                    _ => &mut t.radius,
                };
                *v = v.saturating_add_signed((n * if i == 0 || i == 2 { 5 } else { 1 }) as i8);
                self.set_theme(t)
            }
            Swap(i, j) => {
                t.tiles.swap(i, j);
                self.tile = j;
                self.set_center(t);
                self.focused = Some(Tile(j));
            }
            Tile(i) => self.tile = i,
            Shift(n) => {
                let j = self.tile.saturating_add_signed(n as isize).min(8);
                t.tiles.swap(self.tile, j);
                self.tile = j;
                self.focused = Some(Tile(j));
                self.set_center(t)
            }
            Visibility => {
                t.tiles[self.tile] = if t.tiles[self.tile] > 0 { 0 } else { (1..=9).find(|key| !t.tiles.contains(key)).unwrap_or(0) };
                self.set_center(t)
            }
            StyleName => {
                self.field = Some(Field::Style);
                self.buffer.clear();
            }
            TileColor(color) => {
                if let Some(i) = tile {
                    self.remember();
                    let path = &self.rows[i].0;
                    if let Some(c) = color {
                        self.d.current().tile_color.insert(path.clone(), c);
                    } else {
                        self.d.current().tile_color.remove(path);
                    }
                }
            }
            TileView(n) => {
                if let Some(i) = self.library.inspect {
                    let path = self.rows[i].0.clone();
                    self.remember();
                    if n == 4 {
                        self.d.current().tile_view.remove(&path);
                        self.d.current().tile_color.remove(&path);
                    } else {
                        let v = self.d.current().tile_view.entry(path).or_insert([44, 17, 100, 1]);
                        v[n] = match n {
                            0..=2 => library::step_value(n, v[n]),
                            _ => 1 - v[3].min(1),
                        };
                    }
                }
            }
            StyleClose => self.palette.expanded = false,
            StylePage(i) => self.palette.offset = self.palette.offset.saturating_add_signed(i as isize).min(self.d.styles.len().saturating_sub(1)),
            StylePick(i) => {
                if let Some((name, v)) = self.d.styles.iter().nth(i) {
                    let path = self.d.textures.get(name).cloned().unwrap_or_default();
                    let skins = self.d.skins.get(name).copied();
                    let style = v.appearance_on(t);
                    if style.valid() {
                        self.set_theme(style);
                        self.d.current().texture = path;
                        if let Some(faces) = skins {
                            self.apply_faces(faces);
                        }
                    }
                }
            }
            GalleryFilter => {
                self.library.menu = Some(9);
                self.focused = None;
            }
            GalleryCategory(i) => {
                self.gallery_filter = i;
                self.page = 0;
            }
            Import | Export | ExportPicture => {
                if let Some(path) = picker(self.h, a != Import, false) {
                    self.message = match a {
                        Import => self.import_style(path),
                        _ => self.export_style(path, a == ExportPicture),
                    }
                    .into();
                }
            }
            BackupSpace => {
                if let Some(path) = picker(self.h, true, false) {
                    self.message = self.backup_space(path).into();
                }
            }
            // Reading back is explicit and local only. The copy and the
            // scheme land in the draft as data; Save stays the only commit.
            Restore => {
                if let Some(path) = picker(self.h, false, false) {
                    self.message = self.restore_space(path).into();
                }
            }
            ImportScheme => {
                if let Some(path) = picker(self.h, false, false) {
                    self.message = self.import_scheme(path).into();
                }
            }
            // «Схема» exports the layout only, without files or text.
            PortableSpace => self.export_portable_space(),
            _ => {}
        }
        false
    }
}

pub(super) fn about() {
    open_tab(4);
    EDIT.with(|q| {
        if let Some(e) = q.borrow_mut().as_mut() {
            e.prefs.page = crate::state::Page::About;
            e.prefs.scroll = 0.;
            let _ = e.paint();
        }
    });
}
pub(super) fn open_tab(tab: usize) {
    EDIT.with(|q| {
        if let Ok(mut current) = q.try_borrow_mut() {
            if let Some(e) = current.as_mut().filter(|e| !e.closing && tab < LABELS.len()) {
                e.change(Action::Tab(tab));
                if tab == 4 {
                    e.prefs.studio = false;
                }
                let _ = e.paint();
                e.transition();
            }
        }
    })
}
/// A context menu must not replace an in-progress Canvas edit or select a
/// different object after an unsaved change of space.
pub(super) fn focus_item(mode: &Mode, group: usize, item: Option<usize>, rename: bool) {
    EDIT.with(|q| {
        let Ok(mut current) = q.try_borrow_mut() else { return };
        let Some(e) = current.as_mut() else { return };
        // Opening Studio seeds the draft bar from Config, so comparing whole
        // modes would reject a fresh editor when the saved bar was None.
        let same_target = e.original.modes.get(e.original.active) == Some(mode) && e.d.active == e.original.active && e.mode().groups == mode.groups;
        if e.board.is_some() || e.field.is_some_and(|f| f != Field::Search) || e.selected.is_some() || !same_target {
            e.message = "Сначала завершите текущее редактирование".into();
        } else if let Some(g) = mode.groups.get(group) {
            if let Some(n) = item {
                let Some(path) = g.items.get(n) else { return };
                let Some(i) = e.rows.iter().position(|v| &v.0 == path) else { return };
                e.change(Action::Tab(1));
                e.apps = app_id(path).is_some();
                e.category = 0;
                e.all = true;
                e.page = e.filtered().iter().position(|&n| n == i).unwrap_or(0);
                e.change(Action::Inspect(i));
                if rename {
                    e.change(Action::Alias);
                }
            } else if !g.loose {
                e.change(Action::Tab(2));
                e.change(Action::Group(group));
            }
        }
        let _ = e.paint();
    });
}

pub(super) fn resize_widget(g: &mut Group, index: usize) {
    gallery::adjust(g, Action::Size(index));
}
pub(super) fn widget_size(g: &Group) -> usize {
    gallery::size_index(g)
}
pub(super) fn tint_widget(g: &mut Group, index: usize) {
    gallery::tint(g, index);
}
pub(super) fn widget_tint(g: &Group) -> usize {
    gallery::tint_index(g)
}
pub(super) fn set_widget_color(g: &mut Group, text: &str) -> bool {
    let Some(color) = gallery::parse_color(text) else { return false };
    gallery::set_color(g, color)
}
pub(super) fn set_widget_opacity(g: &mut Group, text: &str) -> bool {
    let Some(opacity) = gallery::parse_opacity(text) else { return false };
    gallery::set_opacity(g, opacity)
}
pub(super) fn widget_gallery(screen: &str, templates: &[smooth_core::design::Design], g: &Group, live: Rc<Live>, readings: Rc<[String; 9]>) -> Vec<WidgetCard> {
    gallery::widget_gallery(screen, templates, g, live, readings)
}
pub(super) fn widget_type_title(card: u8) -> Option<&'static str> {
    gallery::widget_type_title(card)
}
pub(super) fn paint_widget_preview(p: &smooth_compose::Painter, card: &WidgetCard, r: Rect, accent: Color) {
    gallery::paint_preview(p, card, r, accent)
}
pub(super) fn new_widget_picker(g: &Group) -> WidgetPicker {
    WidgetPicker::new(gallery::widget_color(g), gallery::widget_opacity(g))
}
pub(super) fn apply_widget_palette(g: &mut Group, color: u32, opacity: u8) -> bool {
    let mut ok = true;
    if gallery::widget_color(g) != color {
        ok &= set_widget_color(g, &gallery::format_color(color));
    }
    if gallery::widget_opacity(g) != opacity {
        ok &= set_widget_opacity(g, &format!("{opacity}%"));
    }
    ok
}
pub(super) fn rename_space() {
    EDIT.with(|q| {
        if let Some(e) = q.borrow_mut().as_mut() {
            e.reset_selection();
            e.tab = 0;
            e.change(Action::Rename);
            let _ = e.paint();
        }
    })
}
pub(super) fn close() {
    if let Some(h) = EDIT.with(|q| q.try_borrow().ok()?.as_ref().map(|e| e.h)) {
        unsafe {
            let _ = DestroyWindow(h);
        }
    }
}
// Use the very same window-space hit list as the click handler, including
// the rail offset. Windows supplies physical client pixels after ScreenToClient.
fn studio_caption(px: i32, py: i32, scale: f32, width: f32, buttons: &[(Rect, Action)]) -> bool {
    let (x, y) = (px as f32 / scale, py as f32 / scale);
    (0. ..width).contains(&x) && (0. ..65.).contains(&y) && !buttons.iter().any(|(r, _)| r.contains(x, y))
}

fn studio_scale(dpi_scale: f32, r: RECT) -> f32 {
    dpi_scale.min((r.right - r.left) as f32 / (FULL + 22.)).min((r.bottom - r.top) as f32 / (H + 22.))
}
/// The frame unfolds from the click at a tenth of its size, so the pill it came
/// from is roughly what the first frame shows.
const SEED: f32 = 0.1;
/// Where the studio grows from: the opening click, in screen pixels, as a point
/// of the frame — its middle without one. Both sides of the difference are
/// physical, so a monitor to the left with negative coordinates needs no special
/// case, and a click outside the frame waits at the nearest edge.
fn anchor_point(anchor: Option<(i32, i32)>, at: (i32, i32), w: i32, h: i32) -> (f32, f32) {
    let (x, y) = anchor.map_or((w as f32 / 2., h as f32 / 2.), |(x, y)| ((x - at.0) as f32, (y - at.1) as f32));
    (x.clamp(0., w as f32), y.clamp(0., h as f32))
}

#[test]
fn studio_frame_fits_a_secondary_display_with_negative_origin() {
    let monitor = RECT { left: -1536, top: -128, right: 0, bottom: 736 };
    let scale = studio_scale(1.5, monitor);
    assert!((FULL * scale).ceil() <= 1536. && (H * scale).ceil() <= 864.);
    assert_eq!(studio_scale(1., monitor), 1.);
    assert!(matches!(RAIL[3], Action::CanvasEntry) && matches!(RAIL[4], Action::Tab(3)) && matches!(RAIL[5], Action::Tab(4)));
}

#[test]
fn studio_free_header_moves_but_controls_do_not() {
    let buttons = [(rect(SIDE + 318., 18., 34., 34.), Action::Next(-1)), (rect(FULL - 62., 18., 36., 33.), Action::Cancel)];
    for scale in [1_f32, 1.25, 1.5, 2.] {
        let hit = |x: f32, y: f32| studio_caption((x * scale) as i32, (y * scale) as i32, scale, FULL, &buttons);
        assert!(hit(770., 32.) && hit(90., 32.));
        assert!(!hit(SIDE + 322., 30.) && !hit(FULL - 44., 29.));
        assert!(!hit(770., 72.) && !hit(-10., 20.));
    }
    assert!(!studio_caption(400, 26, 1., QUICK, &[(rect(360., 18., 114., 33.), Action::Compact)]));
}

#[test]
fn studio_anchor_uses_physical_screen_pixels_and_bounds() {
    assert_eq!(anchor_point(None, (100, 50), 1000, 600), (500., 300.));
    assert_eq!(anchor_point(Some((-1200, -60)), (-1336, -128), 1056, 690), (136., 68.));
    assert_eq!(anchor_point(Some((-2000, -400)), (-1336, -128), 1056, 690), (0., 0.));
    assert_eq!(anchor_point(Some((900, 900)), (100, 50), 1000, 600), (800., 600.));
}

const STUDIO_CLOSE_TIMER: usize = 311;

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    if m == WM_NCHITTEST {
        let mut pt = POINT { x: l.0 as i16 as i32, y: (l.0 >> 16) as i16 as i32 };
        if ScreenToClient(h, &mut pt).as_bool() && EDIT.with(|q| {
            q.try_borrow().is_ok_and(|cell| cell.as_ref().is_some_and(|e| {
                e.h == h && !e.closing && e.down.is_none() && e.library.menu.is_none()
                    && e.board.as_ref().is_none_or(|b| b.menu.is_none())
                    && e.field.is_none_or(|f| f == Field::Search)
                    && studio_caption(pt.x, pt.y, e.scale, e.width, &e.buttons)
            }))
        }) {
            return LRESULT(HTCAPTION as isize);
        }
        return DefWindowProcW(h, m, w, l);
    }
    if m == WM_DESTROY {
        let _ = KillTimer(Some(h), STUDIO_CLOSE_TIMER);
        EDIT.with(|q| {
            if let Ok(mut e) = q.try_borrow_mut() {
                if e.as_ref().is_some_and(|editor| editor.h == h) {
                    e.take();
                }
            }
        });
        return LRESULT(0);
    }
    if m == WM_ERASEBKGND {
        return LRESULT(1);
    }
    let mut exit = false;
    let minimize = m == WM_SYSCOMMAND && (w.0 & 0xfff0) == SC_MINIMIZE as usize;
    let mut finish_minimize = false;
    let handled = EDIT.with(|q| {
        let Ok(mut cell) = q.try_borrow_mut() else { return false };
        let Some(e) = cell.as_mut().filter(|e| e.h == h) else { return false };
        if e.closing || e.minimizing {
            if m == WM_TIMER && w.0 == STUDIO_CLOSE_TIMER {
                let _ = KillTimer(Some(h), STUDIO_CLOSE_TIMER);
                finish_minimize = e.minimizing;
                exit = e.closing;
                return true;
            }
            if minimize {
                return true;
            }
            return (WM_MOUSEFIRST..=WM_MOUSELAST).contains(&m) || m == WM_KEYDOWN || m == WM_CHAR;
        }
        let x = l.0 as i16 as f32 / e.scale;
        let y = (l.0 >> 16) as i16 as f32 / e.scale;
        let hit = e.buttons.iter().rev().find(|v| v.0.contains(x, y)).map(|v| v.1);
        if e.tab == 3 && !e.designer && e.palette_event(m, w, hit, x, y) {
            return true;
        }
        let act = match m {
            WM_CLOSE => {
                exit = true;
                None
            }
            WM_SYSCOMMAND if minimize => None,
            WM_EXITSIZEMOVE => {
                // Only the Studio frame follows a move. Its draft destination,
                // desktop owner and pane geometry belong to the space, not this HWND.
                let id = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST).0 as isize;
                if let Some(mon) = util::monitors().into_iter().find(|m| m.id == id) {
                    let r = RECT { left: mon.x, top: mon.y, right: mon.x + mon.w, bottom: mon.y + mon.h };
                    e.home = r;
                    let next = studio_scale(mon.scale, r);
                    let mut pos = RECT::default();
                    if (e.scale - next).abs() > 0.001 && GetWindowRect(h, &mut pos).is_ok() {
                        let (ww, hh) = ((e.width * next).ceil() as i32, (H * next).ceil() as i32);
                        let x = pos.left.clamp(r.left, (r.right - ww).max(r.left));
                        let y = pos.top.clamp(r.top, (r.bottom - hh).max(r.top));
                        if SetWindowPos(h, None, x, y, ww, hh, SWP_NOZORDER | SWP_NOACTIVATE).is_ok() {
                            e.scale = next;
                            let _ = e._glass.resize_overlay(ww as f32, hh as f32);
                            let _ = e._glass.move_to(Shape { rect: rect(0., 0., ww as f32, hh as f32), radius: 26. * next }, None);
                        }
                    }
                }
                None
            }
            WM_TIMER if w.0 == 312 => {
                let _ = KillTimer(Some(h), 312);
                if let Some(Action::Link(i) | Action::Hide(i) | Action::Inspect(i)) = e.hot.filter(|_| e.down.is_none() && e.tab < 2 && e.library.menu.is_none() && e.selected.is_none()) {
                    if i < e.rows.len() {
                        e.library.hint = Some(i);
                    }
                }
                None
            }
            WM_MOUSEMOVE => {
                if matches!(e.down, Some(Action::GalleryOpacity(_))) {
                    e.track_gallery_opacity(x);
                    let _ = e.paint();
                    return true;
                }
                if let Some(Action::TileSlider(n)) = e.down {
                    e.track_tile(n, x);
                    let _ = e.paint();
                    return true;
                }
                if let Some(Action::Rail(Control::Drag(n))) = e.down {
                    e.track_rail(n, x);
                    let _ = e.paint();
                    return true;
                }
                if let Some((right, _)) = e.library.dragging {
                    e.track(right, y, false);
                    let _ = e.paint();
                    return true;
                }
                if hit != e.hot {
                    e.library.hint = None;
                    let _ = KillTimer(Some(h), 312);
                    if matches!(hit, Some(Action::Inspect(_) | Action::Link(_) | Action::Hide(_))) {
                        SetTimer(Some(h), 312, 580, None);
                    }
                }
                if let Some(Action::Art(Tool::Slide)) = e.down {
                    if let Some(b) = &mut e.board {
                        b.slide_opacity(x);
                        let _ = e.paint();
                    }
                    return true;
                }
                if let Some(b) = &mut e.board {
                    if b.moving(x, y) {
                        let _ = e.paint();
                        return true;
                    }
                }
                if let Some((_, a, b)) = e.dragging {
                    if (a - x).abs() + (b - y).abs() > 6. {
                        if let Ok(c) = LoadCursorW(None, IDC_HAND) {
                            SetCursor(Some(c));
                        }
                        return true;
                    }
                }

                if let Some((ox, oy, initial)) = e.resize {
                    if let Some(i) = e.selected {
                        let path = e.rows[i].0.clone();
                        let next = [(initial[0] as i32 + ((x - ox) / 52.).round() as i32).clamp(1, 6) as u8, (initial[1] as i32 + ((y - oy) / 51.).round() as i32).clamp(1, 4) as u8];
                        if next == e.mode().span(&path) {
                            return true;
                        }
                        e.d.current().spans.insert(path, next);
                        let _ = e.paint();
                    }
                    return true;
                }
                if hit == e.hot {
                    return true;
                }
                e.hot = hit;
                None
            }
            WM_LBUTTONDOWN => {
                e.focused = None;
                if let Some(Action::Art(Tool::Drag(i) | Tool::Resize(i))) = hit {
                    if let Some(b) = &mut e.board {
                        b.begin(i, x, y, matches!(hit, Some(Action::Art(Tool::Resize(_)))))
                    }
                }
                if hit == Some(Action::Art(Tool::Slide)) {
                    if let Some(b) = &mut e.board {
                        b.begin_slide();
                        b.slide_opacity(x)
                    }
                }
                if let Some(Action::Scroll(right)) = hit {
                    e.track(right, y, true);
                }
                e.library.hint = None;
                if let Some(Action::Link(i) | Action::Hide(i) | Action::Inspect(i)) = hit {
                    e.dragging = Some((i, x, y))
                } else if let Some(Action::Ready(i) | Action::Browse(i)) = hit {
                    e.dragging = Some((usize::MAX - i, x, y))
                }
                if let Some(Action::Rail(Control::Drag(n))) = hit {
                    e.remember();
                    e.track_rail(n, x);
                }
                if matches!(hit, Some(Action::GalleryOpacity(_))) {
                    e.track_gallery_opacity(x);
                }
                if let Some(Action::TileSlider(n)) = hit {
                    e.remember();
                    e.field = None;
                    e.track_tile(n, x);
                }
                if hit == Some(Action::Grip) {
                    if let Some(i) = e.selected {
                        e.remember();
                        e.resize = Some((x, y, e.mode().span(&e.rows[i].0)));
                    }
                }
                SetCapture(h);
                e.down = hit;
                None
            }
            WM_LBUTTONUP => {
                e.library.dragging = None;
                e.resize = None;
                let a = e.down.take();
                let _ = ReleaseCapture();
                if let Some(b) = &mut e.board {
                    b.end(false);
                    b.finish_slide()
                }
                e.prefs.pointer = x;
                if matches!(a, Some(Action::GalleryOpacity(_))) {
                    e.track_gallery_opacity(x);
                    None
                } else if let Some(Action::TileSlider(n)) = a {
                    e.track_tile(n, x);
                    None
                } else if let Some(Action::Rail(Control::Drag(n))) = a {
                    e.track_rail(n, x);
                    None
                } else if let (Some(Action::PrefRow(i)), Some(Action::PrefRow(j))) = (a, hit) {
                    if i == j {
                        Some(Action::PrefRow(i))
                    } else {
                        e.reorder(i, j);
                        None
                    }
                } else if let (Some(Action::Tile(i)), Some(Action::Tile(j))) = (a, hit) {
                    Some(if i == j { Action::Tile(i) } else { Action::Swap(i, j) })
                } else if let Some((i, ox, oy)) = e.dragging.take().filter(|(_, a, b)| (a - x).abs() + (b - y).abs() > 6.) {
                    let mut pt = POINT::default();
                    let dst = if (x < 0. || x >= e.width || y < 0. || y >= H) && GetCursorPos(&mut pt).is_ok() {
                        let under = WindowFromPoint(pt);
                        PANES.with(|v| {
                            let m = v.try_borrow().ok()?;
                            m.iter().find_map(|(&id, p)| {
                                let (a, b) = (local(pt.x, p.x, p.s), local(pt.y, p.y, p.s));
                                (under == util::hwnd(id) && a >= 0 && a < p.w && b >= 70 && b < p.h).then(|| (p.name.clone(), (a - 41).max(8), (b - 35).max(76)))
                            })
                        })
                    } else {
                        None
                    };
                    if let Some((screen, dx, dy)) = dst {
                        if i >= e.rows.len() {
                            let old = e.mode().groups.len();
                            e.change(Action::Ready(usize::MAX - i));
                            if e.mode().groups.len() != old + 1 {
                                return true;
                            }
                            let g = &mut e.d.current().groups[old];
                            g.monitor = screen;
                            g.x = dx;
                            g.y = dy;
                            g.free = true;
                        } else {
                            e.d.place_link(&e.rows[i].0, &screen, dx, dy);
                        }
                        Some(Action::Save)
                    } else {
                        let _ = (ox, oy);
                        e.message = "Отпустите на свободном месте стола Morph".into();
                        None
                    }
                } else {
                    a.filter(|v| Some(*v) == hit)
                }
            }
            WM_CAPTURECHANGED | WM_CANCELMODE | WM_KILLFOCUS => {
                if GetCapture() == h {
                    let _ = ReleaseCapture();
                }
                e.library.dragging = None;
                if let Some(b) = &mut e.board {
                    b.end(true);
                }
                e.dragging = None;
                let lost = e.down.take();
                if let Some(Action::GalleryOpacity(old)) = lost {
                    e.restore_gallery_opacity(old);
                }
                if matches!(lost, Some(Action::Rail(Control::Drag(_)) | Action::TileSlider(_))) {
                    e.change(Action::Undo);
                }
                if matches!(lost, Some(Action::Art(Tool::Slide))) {
                    if let Some(b) = &mut e.board {
                        b.cancel_slide();
                    }
                }
                e.cancel_size();
                None
            }
            WM_RBUTTONUP => {
                if let Some(Action::Link(i) | Action::Hide(i) | Action::Inspect(i) | Action::Tick(i)) = hit {
                    e.selected = Some(i);
                    e.copy_page = 0
                }
                None
            }
            WM_MOUSEWHEEL => {
                if e.board.is_some() || e.library.menu.is_some() {
                    return true;
                }
                if e.field.is_some_and(|f| f != Field::Search) {
                    return true;
                }
                let n = if (w.0 >> 16) as i16 > 0 { -1 } else { 1 };
                let mut pt = POINT { x: l.0 as i16 as i32, y: (l.0 >> 16) as i16 as i32 };
                let _ = ScreenToClient(h, &mut pt);
                if e.main_prefs() {
                    e.scroll_prefs(n as f32 * 96.);
                    None
                } else if e.tab == 2 && (pt.x as f32) < (SIDE + 682.) * e.scale {
                    Some(if e.personal { Action::Art(Tool::Prev(n as _)) } else { Action::Page(n as _) })
                } else {
                    Some(if e.width > QUICK && pt.x as f32 > (SIDE + 494.) * e.scale && e.selected.is_none() { Action::Right(n) } else { Action::Page(if e.selected.is_some() { n } else { n * 2 }) })
                }
            }
            WM_KEYDOWN => match w.0 {
                27 if e.prefs.lang => {
                    e.prefs.lang = false;
                    None
                }
                33 | 34 if e.main_prefs() => {
                    e.scroll_prefs(if w.0 == 33 { -420. } else { 420. });
                    None
                }
                27 if e.library.menu.is_some() => Some(Action::Dismiss),
                27 if e.tab == 3 && !e.designer && e.field.is_none() && e.theme_motion => Some(Action::ThemeMotion),
                27 if e.tab == 3 && !e.designer && e.field.is_none() && e.theme_more && !e.palette.expanded && e.down.is_none() => Some(Action::ThemeMore),
                27 if e.down.is_some() => {
                    e.library.dragging = None;
                    let lost = e.down.take();
                    if let Some(Action::GalleryOpacity(old)) = lost {
                        e.restore_gallery_opacity(old);
                    }
                    if matches!(lost, Some(Action::Rail(Control::Drag(_)) | Action::TileSlider(_))) {
                        e.change(Action::Undo);
                    }
                    if matches!(lost, Some(Action::Art(Tool::Slide))) {
                        if let Some(b) = &mut e.board {
                            b.cancel_slide();
                        }
                    }
                    e.dragging = None;
                    e.cancel_size();
                    if let Some(b) = &mut e.board {
                        b.end(true);
                    }
                    let _ = ReleaseCapture();
                    None
                }
                _ if e.down.is_some() => return true,
                65 if GetKeyState(17) < 0 && e.field.is_some() => {
                    e.library.select_all = true;
                    None
                }
                86 if GetKeyState(17) < 0 && e.field.is_some() && e.selected.is_none() => {
                    if let Some(smooth_platform::clipboard::Clip::Text(s)) = smooth_platform::clipboard::read(h.0 as isize) {
                        e.write_chars(&s);
                    }
                    None
                }
                33 | 34 if e.tab < 2 && e.library.menu.is_none() && e.field.is_none_or(|f| f == Field::Search) => Some(Action::Page(if w.0 == 33 { -7 } else { 7 })),
                38 | 40 if e.tab < 2 && e.library.menu.is_none() && e.selected.is_none() && e.field.is_none_or(|f| f == Field::Search) => {
                    let list = e.filtered();
                    let pos = e.focused.and_then(|v| list.iter().position(|&i| matches!(v,Action::Inspect(j)|Action::Link(j) if i==j)));
                    let n = pos.map_or(e.page, |n| if w.0 == 38 { n.saturating_sub(1) } else { (n + 1).min(list.len().saturating_sub(1)) });
                    if let Some(&i) = list.get(n) {
                        e.page = e.page.min(n).max((n + 1).saturating_sub(library::ROWS));
                        e.focused = Some(if e.tab == 1 { Action::Inspect(i) } else { Action::Link(i) });
                    }
                    None
                }
                27 if e.board.as_ref().is_some_and(|b| b.menu.is_some()) => Some(Action::Art(Tool::Dismiss)),
                37..=40 | 90 if e.board.as_ref().is_some_and(|b| b.menu.is_some()) => return true,
                70 if GetKeyState(17) < 0 && e.tab <= 2 && e.board.is_none() && e.selected.is_none() && e.field.is_none_or(|f| f == Field::Search) => Some(Action::Input),
                27 if e.board.is_some() && e.field.is_none() => {
                    Some(Action::Art(if e.board.as_ref().is_some_and(|b| b.previewing()) { Tool::Show } else { Tool::Close }))
                }
                37..=40 if e.board.is_some() && e.field.is_none() => Some(Action::Art(Tool::Step(if w.0 % 2 == 1 { 0 } else { 1 }, if w.0 <= 38 { -1 } else { 1 }))),
                90 if GetKeyState(17) < 0 && e.field.is_none() && e.board.is_some() => Some(Action::Art(Tool::Undo)),
                89 if GetKeyState(17) < 0 && e.field.is_none() && e.board.is_some() => Some(Action::Art(Tool::Redo)),
                9 if !e.buttons.is_empty() => {
                    // Mirrored actions (e.g. '+' and Add) must not send Tab
                    // back to the same entry indefinitely.
                    let mut order = Vec::new();
                    for &(_, action) in &e.buttons {
                        if !order.contains(&action) {
                            order.push(action);
                        }
                    }
                    let len = order.len();
                    let backwards = GetKeyState(16) < 0;
                    let pos = order.iter().position(|a| Some(*a) == e.focused).map_or(if backwards { len - 1 } else { 0 }, |i| (i + if backwards { len - 1 } else { 1 }) % len);
                    e.focused = Some(order[pos]);
                    None
                }
                37..=40 if e.selected.is_some() => Some(Action::Bump(if w.0 % 2 == 1 { 0 } else { 1 }, if w.0 == 37 || w.0 == 38 { -1 } else { 1 })),
                13 if e.focused.is_some() && e.buttons.iter().any(|(_, a)| Some(*a) == e.focused) => e.focused,
                27 => Some(if e.field.is_some() || e.selected.is_some() { Action::Back } else { Action::Cancel }),
                13 if e.field.is_some_and(|f| f != Field::Search) => Some(Action::Confirm),
                90 if GetKeyState(17) < 0 && e.field.is_none() => Some(Action::Undo),
                _ => return false,
            },
            WM_CHAR if e.field.is_some() && e.selected.is_none() => {
                if w.0 == 8 {
                    e.write_chars("\u{8}");
                } else if let Some(c) = char::from_u32(w.0 as u32).filter(|c| !c.is_control()) {
                    e.write_chars(&c.to_string());
                }
                None
            }
            _ => return false,
        };
        if let Some(a) = act {
            if matches!(a, Action::Input | Action::Rename | Action::Note | Action::Name | Action::Back | Action::New | Action::Link(_) | Action::Confirm) {
                e.focused = None;
            }
            exit = e.change(a);
            if matches!(
                a,
                Action::Designer
                    | Action::Appearance
                    | Action::Prefs(_)
                    | Action::Section(_)
                    | Action::Mode(_)
                    | Action::Tab(_)
                    | Action::CanvasEntry
                    | Action::Source(_)
                    | Action::Template(_)
                    | Action::Art(Tool::Start(_) | Tool::Preview)
            ) {
                e.transition();
            }
        }
        if (exit || minimize) && !e.reduced {
            // Fold back into the point it came from, through the compositor, while
            // a timer — a message, never a blocking wait — comes back to destroy the
            // window. A timer that refuses to start leaves the close instant.
            let span = (e.motion.content_out() + std::time::Duration::from_millis(30)).as_millis().clamp(1, 1000) as u32;
            if SetTimer(Some(h), STUDIO_CLOSE_TIMER, span, None) != 0 {
                e.closing = exit;
                e.minimizing = minimize;
                let root = &e._glass.root;
                let _ = root.SetCenterPoint(windows_numerics::Vector3 { X: e.anchor.0, Y: e.anchor.1, Z: 0. });
                // Shrinking never overshoots: retreat() is critically damped.
                let _ = smooth_compose::glass::scale(root, None, SEED, e.motion.retreat(), std::time::Duration::ZERO);
                let _ = smooth_compose::glass::fade(root, None, 0., e.motion.content_out(), std::time::Duration::ZERO);
                exit = false;
                return true;
            }
        }
        if minimize {
            return false; // Native minimize for reduced motion or timer failure.
        }
        if !exit {
            let _ = e.paint();
        }
        true
    });
    if finish_minimize {
        // Release the EDIT borrow before ShowWindow sends synchronous messages.
        let _ = ShowWindow(h, SW_MINIMIZE);
        EDIT.with(|q| {
            if let Some(e) = q.borrow_mut().as_mut().filter(|e| e.h == h) {
                e.restore_frame();
            }
        });
    } else if exit {
        let _ = DestroyWindow(h);
    }
    if handled {
        LRESULT(0)
    } else {
        DefWindowProcW(h, m, w, l)
    }
}
pub(super) fn metrics(st: &crate::state::State) -> [String; 9] {
    let a = &st.stats;
    [
        String::new(),
        st.clock(smooth_core::date::minutes(st.now)),
        if st.cpu.len() > 1 { format!("{:.0} %", 100. * a.cpu) } else { "Нет данных".into() },
        if a.mem_total > 0 { format!("{:.1} / {:.1} GB", a.mem_used as f64 / 1e9, a.mem_total as f64 / 1e9) } else { "Нет данных".into() },
        a.gpu.map_or("Нет данных".into(), |v| format!("{v:.0} %")),
        smooth_core::i18n::long_date(st.day),
        String::new(),
        st.timer.as_ref().map_or_else(|| format!("Начать · {} мин", st.cfg.home.focus_minutes), |t| smooth_core::date::countdown(t.left().as_secs() as i64)),
        "Настройки".into(),
    ]
}
pub(super) fn needs_stats(gpu: bool) -> bool {
    EDIT.with(|q| {
        q.try_borrow().is_ok_and(|v| {
            v.as_ref().is_some_and(|e| {
                e.tab == 2
                    && (if let Some(b) = &e.board {
                        b.d.needs_stats(gpu)
                    } else {
                        !gpu || e.mode().groups.iter().any(|g| matches!(g.card, 4 | 9) || g.active_design().is_some_and(|d| d.needs_stats(gpu)))
                    })
            })
        })
    })
}
pub(super) fn update(st: &crate::state::State) {
    EDIT.with(|q| {
        if let Ok(mut cell) = q.try_borrow_mut() {
            if let Some(e) = cell.as_mut().filter(|e| e.tab == 2) {
                let next = metrics(st);
                let live = Live::read(st);
                let repaint = if let Some(board) = &e.board {
                    let d = &board.d;
                    (d.needs_stats(false) && e.live.sample != live.sample) || e.live.time != live.time || e.live.date != live.date || e.live.song != live.song
                } else {
                    next != e.readings || e.live.timer_total != live.timer_total || e.live.sample != live.sample || e.live.song != live.song
                };
                if repaint {
                    e.live = live;
                    e.readings = next;
                    let _ = e.paint();
                }
            }
        }
    })
}
fn local_widget(path: &std::path::Path) -> Option<Vec<u8>> {
    use std::os::windows::fs::MetadataExt;
    use windows::Win32::Storage::FileSystem::GetDriveTypeW;
    if !path.file_name()?.eq_ignore_ascii_case("widget.json") {
        return None;
    }
    let root = path.to_str()?.get(..3)?;
    if !root.ends_with(":\\") || unsafe { GetDriveTypeW(&windows::core::HSTRING::from(root)) } != 3 {
        return None;
    }
    for p in path.ancestors() {
        if std::fs::symlink_metadata(p).ok()?.file_attributes() & (0x400 | 0x1000 | 0x40000 | 0x400000) != 0 {
            return None;
        }
    }
    let mut data = vec![];
    std::fs::File::open(path).ok()?.take(16385).read_to_end(&mut data).ok()?;
    Some(data)
}
pub(crate) fn apps_changed(apps: &[smooth_platform::apps::App]) {
    EDIT.with(|q| {
        if let Ok(mut cell) = q.try_borrow_mut() {
            if let Some(e) = cell.as_mut().filter(|e| e.selected.is_none() && e.down.is_none() && e.field != Some(Field::Alias)) {
                let names = apps.iter().map(|a| (PathBuf::from(format!("morph-app:{}", a.id)), a.name.clone())).collect();
                e.replace_catalog(&names);
                let _ = e.paint();
            }
        }
    });
}
fn classify(rows: &[(PathBuf, String)]) -> Vec<usize> {
    rows.iter().map(|(p, _)| if app_id(p).is_some() || system(p).is_some() { 2 } else { smooth_core::studio::category(p, p.is_dir()) }).collect()
}
fn catalog(d: &Desk, names: &HashMap<PathBuf, String>) -> Vec<(PathBuf, String)> {
    let mut paths = d.library.clone();
    paths.retain(|p| app_id(p).is_none() || names.contains_key(p));
    paths.extend(desktop_files());
    paths.extend(SYSTEM.map(|(p, _)| PathBuf::from(p)));
    paths.extend(names.keys().cloned());
    for mode in &d.modes {
        paths.extend(mode.groups.iter().flat_map(|g| g.items.iter().cloned()))
    }
    let mut rows = paths
        .into_iter()
        .map(|p| {
            let source = if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk") || e.eq_ignore_ascii_case("url")) { p.file_stem() } else { p.file_name() };
            let name = names.get(&p).cloned().or_else(|| system(&p).map(str::to_owned)).unwrap_or_else(|| source.unwrap_or(p.as_os_str()).to_string_lossy().into_owned());
            (p, name)
        })
        .collect::<Vec<_>>();
    rows.sort_by_cached_key(|v| (v.1.to_lowercase(), v.0.clone()));
    let mut seen = std::collections::HashSet::new();
    rows.retain(|v| seen.insert(v.0.to_string_lossy().to_lowercase()));
    rows
}
pub(super) unsafe fn open(owner: isize, screen: &str, d: &Desk, names: &HashMap<PathBuf, String>, st: &crate::state::State, scale: f32, gfx: &Rc<Gfx>, new: bool, motion: smooth_motion::Motion, anchor: Option<(i32, i32)>) -> windows::core::Result<()> {
    finish_native_menu();
    let surface = util::hwnd(owner);
    if windows::Win32::UI::Input::KeyboardAndMouse::GetCapture() == surface {
        let _ = ReleaseCapture();
    }
    if EDIT.with(|q| q.try_borrow().is_ok_and(|e| e.as_ref().is_some_and(|v| v.closing))) {
        close();
    }
    if let Some(h) = EDIT.with(|q| {
        let mut c = q.try_borrow_mut().ok()?;
        let e = c.as_mut()?;

        if e.minimizing {
            let _ = KillTimer(Some(e.h), STUDIO_CLOSE_TIMER);
            e.restore_frame();
        }
        if new {
            e.reset_selection();
            e.tab = 0;
            e.change(Action::New);
            let _ = e.paint();
        }
        Some(e.h)
    }) {
        if IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        let _ = SetForegroundWindow(h);
        return Ok(());
    }
    let rows = catalog(d, names);
    let kinds = classify(&rows);
    let class = w!("MorphWorkspaceStudio");
    let instance = GetModuleHandleW(None)?.into();
    RegisterClassW(&WNDCLASSW { hInstance: instance, lpszClassName: class, lpfnWndProc: Some(proc), hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() });
    let mut r = RECT::default();
    if let Some(m) = util::monitors().into_iter().find(|m| m.name == screen) {
        r = RECT { left: m.x, top: m.y, right: m.x + m.w, bottom: m.y + m.h };
    }
    if r.right <= r.left {
        GetWindowRect(util::hwnd(owner), &mut r)?;
    }
    let s = studio_scale(scale, r);
    let (w, b) = ((FULL * s).ceil(), (H * s).ceil());
    let (x, y) = (r.left + (r.right - r.left - w as i32) / 2, r.top + (r.bottom - r.top - b as i32) / 2);
    let h = CreateWindowExW(
        WS_EX_APPWINDOW | WS_EX_NOREDIRECTIONBITMAP,
        class,
        w!("Morph Studio"),
        WS_POPUP,
        x,
        y,
        w as i32,
        b as i32,
        None,
        None,
        Some(instance),
        None,
    )?;
    // Where the frame grows from: the opening click brought into the frame's own
    // pixels, the middle without one. The window itself is made at full size.
    let (ax, ay) = anchor_point(anchor, (x, y), w as i32, b as i32);
    let render = || -> windows::core::Result<Editor> {
        let target = gfx.compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(h, false)?;
        let glass = Glass::new(gfx, (w, b))?;
        glass.style(&GlassStyle::new(gfx, Backdrop::Live, s, 0.29)?, &st.pal)?;
        let chrome = gfx.layer()?;
        glass.above.Children()?.InsertAtTop(&chrome.visual)?;
        let layer = gfx.layer()?;
        glass.above.Children()?.InsertAtTop(&layer.visual)?;
        glass.move_to(Shape { rect: rect(0., 0., w, b), radius: 26. * s }, None)?;
        glass.show()?;
        target.SetRoot(&glass.root)?;
        let panel = gfx.layer()?;
        panel.visual.SetIsVisible(false)?;
        glass.above.Children()?.InsertAtTop(&panel.visual)?;
        let mut next = d.clone();
        next.templates.retain(|d| d.valid());
        next.current().bar = Some(st.cfg.bar.clone());
        // Pane.reduced also suppresses light-theme tile effects, not Studio.
        let reduced = motion.reduced || !util::system_look().animations;
        let mut e = Editor {
            prefs: embedded::Prefs::new(panel, &st.cfg),
            palette: palette::Picker::default(),
            board: None,
            personal: false,
            gallery_filter: 0,
            sample: None,
            tpage: 0,
            library: Default::default(),
            closing: false,
            minimizing: false,
            compact: false,
            dragging: None,
            width: FULL,
            home: r,
            imports: HashMap::new(),
            pictures: HashMap::new(),
            owner,
            h,
            screen: screen.into(),
            scale: s,
            chrome,
            layer,
            _target: target,
            _glass: glass,
            original: d.clone(),
            d: next,
            history: vec![],
            modules: Modules::read(&st.cfg),
            initial: Modules::read(&st.cfg),
            designer: false,
            theme_more: false,
            theme_preview: 0,
            theme_motion: false,
            behavior: false,
            base: Theme::from_cfg(&st.cfg.search),
            rows,
            icons: HashMap::new(),
            tab: 0,
            field: new.then_some(Field::Create),
            buffer: String::new(),
            all: true,
            apps: false,
            category: 0,
            descending: false,
            kinds,
            focused: None,
            resize: None,
            reduced,
            motion: smooth_motion::Motion { reduced, ..motion },
            anchor: (ax, ay),
            live: Live::read(st),
            page: 0,
            right: 0,
            group: None,
            selected: None,
            tile: 0,
            copy_page: 0,
            global: false,
            advanced: false,
            confirm: false,
            message: String::new(),
            hot: None,
            down: None,
            buttons: vec![],
            readings: metrics(st),
        };
        e.paint()?;
        e.transition();
        // The frame unfolds out of the click before it is ever shown. The tokens
        // carry motion being off — that arrives at once — and an error here only
        // skips the fanfare: the window still comes up whole.
        let _ = e._glass.root.SetCenterPoint(windows_numerics::Vector3 { X: e.anchor.0, Y: e.anchor.1, Z: 0. });
        let _ = smooth_compose::glass::scale(&e._glass.root, Some(SEED), 1., e.motion.panel(), std::time::Duration::ZERO);
        let _ = smooth_compose::glass::fade(&e._glass.root, Some(0.), 1., e.motion.content_in(), std::time::Duration::ZERO);
        Ok(e)
    };
    let e = match render() {
        Ok(e) => e,
        Err(err) => {
            let _ = DestroyWindow(h);
            return Err(err);
        }
    };
    EDIT.with(|q| *q.borrow_mut() = Some(e));
    let _ = ShowWindow(h, SW_SHOW);
    let _ = SetForegroundWindow(h);
    Ok(())
}
