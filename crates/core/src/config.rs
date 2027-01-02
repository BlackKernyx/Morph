//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use crate::feeds::Town;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top });
choice!(
    /// Which open apps the bar of a screen shows, when there is one on every screen. `MainAndOwn`: all of them on the
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there; pins stay on the main one.
    AppsOn { Everywhere, MainAndOwn, Own }
);
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// Which limit of an account stands for all of them.
    Number { Fullest, Session, Week }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other, or also words.
    Detail { Rings, Numbers, Names }
);
choice!(
    /// Which news of the agents in T3 Code the pill tells: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Seat { Bar, Panel, Hidden }
);
choice!(
    /// What the disk island tells: the space that is left, or how busy the drive is.
    DiskShows { Free, Activity }
);
choice!(Glass { Live, Wallpaper, Solid });
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(Size { Normal, Small, Large, Larger });
choice!(Engine { Google, DuckDuckGo, Bing, Brave });

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    Apps,
    Memory,
    Cpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
    Tray,
    ShowDesktop,
    /// Transient Start control when the shared dock shows media or a notification.
    #[serde(skip)]
    Launcher,
    /// Floating notification. Not part of the user's persisted order.
    #[serde(skip)]
    Notice,
}

impl Island {
    pub const ALL: &'static [Island] = &[
        Island::Status,
        Island::Pill,
        Island::Apps,
        Island::Memory,
        Island::Cpu,
        Island::Disk,
        Island::Network,
        Island::Ai,
        Island::Github,
        Island::ScreenTime,
        Island::Wallpaper,
        Island::Tray,
        Island::ShowDesktop,
    ];
    /// The pill and the apps are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status | Island::Launcher)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub keys: Keys,
    pub look: Look,
    pub bar: Bar,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub feeds: Feeds,
    pub ai: Ai,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// `auto`, or the code of one of the languages in `i18n`.
    pub language: String,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub panel: bool,
    pub launcher: bool,
    pub quick: bool,
    pub cards: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    pub clock: Clock,
    pub week_starts_monday: bool,
    pub welcomed: bool,
    /// Ask GitHub for new versions.
    pub updates: bool,
    #[serde(default)]
    pub prereleases: bool,
}

/// Global shortcuts the shell asks Windows for: one string per binding in the `ctrl+alt+left`
/// shape, and an empty string for a binding that is off.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Keys {
    /// Whether the space shortcuts are taken at all; an old configuration starts without them.
    pub spaces: bool,
    /// Previous space.
    pub prev: String,
    /// Next space.
    pub next: String,
    /// Direct spaces by number; the first entry is space 1. Up to nine.
    pub direct: Vec<String>,
}

impl Default for Keys {
    fn default() -> Self {
        Self { spaces: false, prev: "ctrl+alt+left".into(), next: "ctrl+alt+right".into(), direct: vec![] }
    }
}

impl Keys {
    /// One binding as Windows takes it: modifier bits (alt 1, ctrl 2, shift 4, win 8) and a
    /// virtual-key code. None when it is not worth taking globally: something unknown in it,
    /// no key, no modifier to keep it away from typing, or a second key.
    pub fn combo(s: &str) -> Option<(u8, u16)> {
        let mut mods = 0;
        let mut key = None;
        for part in s.split('+').map(str::trim).filter(|p| !p.is_empty()) {
            match part.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => mods |= 2,
                "alt" => mods |= 1,
                "shift" => mods |= 4,
                "win" | "windows" => mods |= 8,
                _ => {
                    if key.is_some() {
                        return None;
                    }
                    key = Some(code(&part.to_ascii_lowercase())?);
                }
            }
        }
        if mods == 0 {
            return None;
        }
        Some((mods, key?))
    }
}

/// The virtual-key code of one word of a binding, or None when it names no key.
fn code(p: &str) -> Option<u16> {
    let b = p.as_bytes();
    if b.len() == 1 {
        return match b[0] {
            b'0'..=b'9' => Some(b[0] as u16),
            b'a'..=b'z' => Some((b[0] & 0xDF) as u16),
            _ => None,
        };
    }
    Some(match p {
        "space" => 0x20,
        "page up" | "pageup" | "pgup" => 0x21,
        "page down" | "pagedown" | "pgdn" => 0x22,
        "end" => 0x23,
        "home" => 0x24,
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        "insert" | "ins" => 0x2D,
        "delete" | "del" => 0x2E,
        _ => return p.strip_prefix('f')?.parse::<u8>().ok().filter(|n| (1..=12).contains(n)).map(|n| n as u16 + 0x6F),
    })
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub glass: Glass,
    /// 0.3 (clear) – 0.95 (nearly solid).
    pub tint: f32,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    pub font: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub marquee: bool,
    pub album_colour: bool,
}

/// Decoration only. Never put pinned paths, workspace names or commands in a shared theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Rail {
    /// 0 uses the original contour for the current surface.
    pub radius: u8,
    pub gap: u8,
    pub slot: u8,
    pub spread: u8,
    pub tint: Option<u32>,
    pub strength: u8,
    pub glass: u8,
    pub line: u8,
    pub seam: u8,
    pub inner: bool,
    pub shadow: bool,
    pub marker: Option<u32>,
    pub indicator: u8,
}
impl Default for Rail {
    fn default() -> Self {
        Self { radius: 0, gap: 8, slot: 42, spread: 45, tint: None, strength: 40, glass: 100, line: 1, seam: 1, inner: true, shadow: true, marker: None, indicator: 0 }
    }
}
impl Rail {
    pub fn valid(self) -> bool {
        self.radius <= 27
            && (4..=24).contains(&self.gap)
            && (38..=64).contains(&self.slot)
            && self.spread <= 90
            && self.strength <= 80
            && (25..=100).contains(&self.glass)
            && self.tint.is_none_or(|v| v <= 0xffffff)
            && self.marker.is_none_or(|v| v <= 0xffffff)
            && self.indicator <= 3
            && self.line <= 2
            && self.seam <= 2
    }
    pub fn contour(self, original: f32, h: f32) -> f32 {
        if self.radius == 0 {
            original
        } else {
            (self.radius as f32).min(h * 0.5)
        }
    }
    pub fn extra(self, screen: f32, room: f32) -> f32 {
        if self.spread == 0 {
            0.
        } else {
            room.clamp(0., (screen * (self.spread as f32 / 1000.)).clamp(12., 90.))
        }
    }
}
#[test]
fn appearance_isolated_between_bar_styles_and_validated() {
    let mut b: Bar = toml::from_str("unified=true").unwrap();
    assert_eq!(b.rail(), Rail::default());
    assert_eq!(b.rail().extra(2000., 100.), 90.);
    b.faces[0].gap = 15;
    b.faces[0].marker = Some(0xff9988);
    b.set_unified(false);
    assert_eq!(b.rail(), Rail::default());
    b.faces[1].radius = 3;
    let mut b: Bar = toml::from_str(&toml::to_string(&b).unwrap()).unwrap();
    assert_eq!(b.rail().contour(18., 40.), 3.);
    b.set_unified(true);
    assert_eq!(b.rail().gap, 15);
    assert_eq!(b.rail().marker, Some(0xff9988));
    b.faces[0].slot = 0;
    assert_eq!(b.rail(), Rail::default());
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub faces: [Rail; 2],
    pub unified: bool,
    pub panes: bool,
    pub ram: u8,
    pub show_search: bool,
    #[serde(skip)]
    pub selected_status: Option<u8>,
    pub status: Vec<u8>,
    pub hidden_status: Vec<u8>,
    pub other_status: Option<(Vec<u8>, Vec<u8>, Vec<Vec<String>>)>,
    pub alternate_order: Option<Vec<Island>>,
    pub edge: Edge,
    pub order: Vec<Island>,
    pub all_screens: bool,
    /// Only with a bar on every screen.
    pub apps_on: AppsOn,
    /// Open panels beside the bar without moving its islands.
    pub floating_panels: bool,
    pub hide: Hide,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    pub magnify: bool,
    pub middle_click_closes: bool,
    pub labels: bool,
    pub disk: DiskShows,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub start_pins: Option<Vec<String>>,
    /// Persistent notification icon identities, in the order they were pinned.
    pub tray_pins: Vec<String>,
}

impl Bar {
    pub fn rail(&self) -> Rail {
        let v = self.faces[(!self.unified) as usize];
        if v.valid() {
            v
        } else {
            Rail::default()
        }
    }
    /// Resolve the position at activation time. Repeated arrow presses must
    /// follow the original component, even if the visible row has changed.
    pub fn step_status(&mut self, key: u8, delta: isize) {
        let Some(i) = self.status.iter().position(|k| *k == key) else { return };
        if let Some(j) = i.checked_add_signed(delta).filter(|j| *j < self.status.len()) {
            self.status.swap(i, j);
        }
        self.selected_status = Some(key);
    }

    pub fn set_unified(&mut self, on: bool) {
        use Island::*;
        if self.unified == on {
            return;
        }
        let mut next = self.alternate_order.take().unwrap_or_else(|| if on { vec![Pill, Cpu, Memory, Apps, Tray, Status] } else { vec![Disk, Memory, Cpu, Status, Pill, Apps, Ai] });
        if !self.tray_pins.is_empty() && !next.contains(&Tray) {
            let at = next.iter().position(|k| *k == Status).unwrap_or(0);
            next.insert(at, Tray);
        }
        self.alternate_order = Some(std::mem::replace(&mut self.order, next));
        let old = (self.status.clone(), self.hidden_status.clone(), self.pins.clone().into_iter().collect());
        let (s, h, p) = self.other_status.replace(old.clone()).unwrap_or(old);
        self.status = s;
        self.hidden_status = h;
        self.pins = p.into_iter().next();
        self.unified = on;
        self.selected_status = None;
    }

    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
        } else {
            self.tray_pins.push(key.to_owned());
            if !self.order.contains(&Island::Tray) {
                let at = self.order.iter().position(|i| *i == Island::Status).unwrap_or(0);
                self.order.insert(at, Island::Tray);
            }
        }
    }
}

impl Bar {
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub focus_minutes: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    pub files: bool,
    pub recent: bool,
    pub history: bool,
    pub layout: bool,
    pub desktop: bool,
    pub hide_icons: bool,
    pub snap: bool,
    pub tile_scale: u8,
    pub compact: bool,
    pub tile_gap: u8,
    pub opacity: u8,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    pub in_pill: bool,
    pub codes: bool,
    pub seconds: u32,
    pub agents: Agents,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    pub muted: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    /// Read what the Claude app and Claude Code tell.
    pub claude: bool,
    pub codex: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    pub count: Count,
    pub detail: Detail,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: "ru".into(),
            name: String::new(),
            size: Size::Normal,
            replace_taskbar: true,
            panel: true,
            launcher: true,
            quick: true,
            cards: false,
            win_key: true,
            alt_tab: true,
            media_keys: true,
            clips_key: true,
            clock: Clock::Auto,
            week_starts_monday: true,
            welcomed: false,
            updates: false,
            prereleases: false,
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Auto,
            glass: Glass::Live,
            tint: 0.62,
            accent: String::new(),
            font: String::new(),
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            marquee: true,
            album_colour: true,
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            unified: true,
            faces: Default::default(),
            panes: true,
            ram: 0,
            show_search: true,
            selected_status: None,
            status: (0..7).collect(),
            hidden_status: vec![],
            other_status: None,
            alternate_order: None,
            edge: Edge::Bottom,
            order: vec![Pill, Cpu, Memory, Apps, Tray, Status],
            all_screens: true,
            apps_on: AppsOn::Everywhere,
            floating_panels: false,
            hide: Hide::Never,
            reserve_space: true,
            icon_size: 29.0,
            magnify: true,
            middle_click_closes: false,
            labels: false,
            disk: DiskShows::Free,
            pins: None,
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
            tray_pins: vec![],
        }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self { media: true, timer: true, stash: true, todo: true, notifications: true, calendar: true, focus_minutes: 25 }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self {
            engine: Engine::Google,
            files: true,
            recent: true,
            history: false,
            layout: true,
            desktop: false,
            hide_icons: false,
            snap: true,
            tile_scale: 100,
            compact: false,
            tile_gap: 8,
            opacity: 62,
            all_apps: true,
        }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self { do_not_disturb: false, in_pill: true, codes: true, seconds: 6, agents: Agents::Off, shots: true, muted: vec![] }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], clipboard: false }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self { t3: false, claude: false, codex: false, sources: vec![], number: Number::Fullest, count: Count::Left, detail: Detail::Rings, warn: true, accounts: BTreeMap::new() }
    }
}
impl Ai {
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
impl Config {
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest.
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let mut one = toml::Table::new();
                one.insert(key.clone(), val.clone());
                if toml::Value::Table(one).try_into::<T>().is_ok() {
                    good.insert(key.clone(), val.clone());
                }
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            keys: section(&t, "keys"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
        };
        c.repair();
        c
    }
    /// Does anything need the notifications of other programs? If not, nobody reads them.
    pub fn reads_notifications(&self) -> bool {
        self.home.notifications || self.alerts.in_pill || self.alerts.codes
    }
    pub fn repair(&mut self) {
        // A language this version does not have, from a newer one or a typo, follows the system.
        if crate::i18n::find(&self.general.language).is_none() {
            self.general.language = crate::i18n::AUTO.into();
        }
        let mut seen = std::collections::HashSet::new();
        let mut order = vec![];
        for v in self.bar.status.iter().copied().chain(0..7) {
            if v < 7 && !order.contains(&v) {
                order.push(v)
            }
        }
        self.bar.status = order;
        self.bar.order.retain(|i| seen.insert(*i));
        for (must, at) in [(Island::Pill, self.bar.order.len() / 2), (Island::Status, 0), (Island::Apps, usize::MAX)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.62 };
        self.bar.icon_size = if self.bar.icon_size.is_finite() { self.bar.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        assert!(!Config::parse("[bar]\nall_screens = false").bar.floating_panels);
        c.bar.floating_panels = true;
        assert!(!c.bar.order.contains(&Island::ShowDesktop));
        c.bar.order.push(Island::ShowDesktop);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn tray_pins_keep_their_order_and_their_place_on_the_bar() {
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]");
        assert!(c.bar.tray_pins.is_empty() && !c.bar.order.contains(&Island::Tray));
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("guid:2222");
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Tray, Island::Status]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.tray_pins, ["guid:2222"]);
        c.bar.order.rotate_left(1);
        c.bar.toggle_tray_pin("guid:2222");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.order.last(), Some(&Island::Tray));
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Tray).count(), 1);
    }
    #[test]
    fn languages_round_trip() {
        for lang in ["auto", "en", "pl", "ru"] {
            let c = Config::parse(&format!("[general]\nlanguage = \"{lang}\"\n"));
            assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
            assert_eq!(c.general.language, lang);
        }
        assert_eq!(Config::parse("[general]\nlanguage = \"unknown\"\n").general.language, "auto");
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.62, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", 2));
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }

    #[test]
    fn shortcuts_parse_strictly_and_default_to_off() {
        assert_eq!(Keys::combo(" Ctrl+Alt+Left "), Some((3, 0x25)));
        assert_eq!(Keys::combo("win+ctrl+f4"), Some((10, 0x73)));
        assert_eq!(Keys::combo("shift+pgdn"), Some((4, 0x22)));
        // Not worth taking globally: no key, no modifier, a second key, or nothing known.
        for bad in ["ctrl+alt", "left", "ctrl+alt+left+right", "ctrl+alt+print", "", "a"] {
            assert_eq!(Keys::combo(bad), None);
        }
        // An old configuration gets the shortcuts, but not switched on.
        assert!(!Config::parse("").keys.spaces);
        assert_eq!(Config::parse("").keys, Keys::default());
        let mut c = Config::default();
        c.keys.spaces = true;
        c.keys.direct = vec!["ctrl+alt+1".into(), String::new()];
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()).keys, c.keys);
        // One bad value costs that value, as everywhere else.
        assert_eq!(Config::parse("[keys]\nprev = 5\n").keys.prev, Keys::default().prev);
    }
}

#[test]
fn two_dock_styles_remember_order() {
    use Island::*;
    let mut c = Config::default();
    assert!(c.bar.unified);
    c.bar.order.push(Network);
    c.bar.pins = Some(vec!["a".into()]);
    c.bar.status.reverse();
    let saved = c.bar.order.clone();
    c.bar.set_unified(false);
    assert_eq!(c.bar.order, vec![Disk, Memory, Cpu, Status, Pill, Apps, Ai]);
    c.bar.pins = None;
    c.bar.status.rotate_left(1);
    c.bar.order.rotate_left(2);
    let islands = c.bar.order.clone();
    c.bar.set_unified(true);
    assert_eq!(saved, c.bar.order);
    assert_eq!(c.bar.pins, Some(vec!["a".into()]));
    assert_eq!(c.bar.status[0], 6);
    let mut c = Config::parse(&toml::to_string_pretty(&c).unwrap());
    c.bar.set_unified(false);
    assert_eq!(islands, c.bar.order);
}
#[test]
fn module_flags_and_pins_survive_save() {
    let mut cfg = Config::default();
    cfg.bar.pins = Some(vec!["sample-app".into()]);
    cfg.bar.start_pins = Some(vec!["other-app".into()]);
    cfg.bar.toggle_tray_pin("sample:tray");
    cfg.bar.order.push(Island::Network);
    cfg.general.language = "ru".into();
    cfg.search.tile_gap = 16;
    cfg.search.tile_scale = 70;
    let mut fields = toml::Table::try_from(&cfg).unwrap();
    let mut flags = 0;
    for (_, section) in fields.iter_mut() {
        for (_, field) in section.as_table_mut().unwrap().iter_mut() {
            if let toml::Value::Boolean(b) = field {
                *b = !*b;
                flags += 1;
            }
        }
    }
    assert!(flags >= 30);
    let changed: Config = toml::Value::Table(fields).try_into().unwrap();
    let dir = std::env::temp_dir().join(format!("morph-config-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("config.toml");
    changed.save(&path).unwrap();
    let read = Config::load(&path);
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(dir).unwrap();
    assert_eq!(changed, read);
}

/// Use stable identities and press-time coordinates, even while neighbours animate.
pub fn bar_drop(order: &[Island], zones: &[(Island, f32)], held: Island, center: f32) -> Vec<Island> {
    let mut out = order.to_vec();
    let Some(pos) = order.iter().position(|i| *i == held) else { return out };
    let Some((_, start)) = zones.iter().find(|v| v.0 == held) else { return out };
    let mut dst = pos;
    for &(key, x) in zones {
        let Some(j) = order.iter().position(|i| *i == key) else { continue };
        if center > *start && center >= x && x > *start {
            dst = dst.max(j)
        }
        if center < *start && center <= x && x < *start {
            dst = dst.min(j)
        }
    }
    out.remove(pos);
    out.insert(dst, held);
    out
}
#[test]
fn drop_across_hidden_modules_and_restore_styles() {
    use Island::*;
    let mut cfg = Config::parse("");
    let z = [(Status, 470.), (Apps, 300.), (Cpu, 105.), (Pill, 50.)];
    let a = [Pill, Cpu, Tray, Apps, Status];
    assert_eq!(bar_drop(&a, &z, Apps, 111.), a);
    cfg.bar.order = bar_drop(&a, &z, Apps, 70.);
    assert_eq!(cfg.bar.order, [Pill, Apps, Cpu, Tray, Status]);
    cfg.bar.set_unified(false);
    cfg.bar.order = bar_drop(&a, &z, Cpu, 501.);
    let path = std::env::temp_dir().join(format!("morph-order-{}.toml", std::process::id()));
    cfg.save(&path).unwrap();
    let mut c = Config::parse(&std::fs::read_to_string(&path).unwrap());
    std::fs::remove_file(path).unwrap();
    assert_eq!(c.bar.order.last(), Some(&Cpu));
    c.bar.set_unified(true);
    assert_eq!(c.bar.order, [Pill, Apps, Cpu, Tray, Status]);
}

#[test]
fn status_arrows_keep_identity_and_visibility_across_styles() {
    let mut c = Config::default();
    c.bar.set_unified(false);
    c.bar.hidden_status = vec![2];
    c.bar.step_status(5, -1);
    c.bar.step_status(5, -1);
    assert_eq!(c.bar.status, [0, 1, 2, 5, 3, 4, 6]);
    assert_eq!(c.bar.selected_status, Some(5));
    c.bar.step_status(0, -1);
    c.bar.step_status(6, 1);
    assert_eq!(c.bar.hidden_status, [2]);
    c.bar.set_unified(true);
    assert_eq!(c.bar.selected_status, None);
    c.bar.step_status(1, 1);
    let mut loaded = Config::parse(&toml::to_string_pretty(&c).unwrap());
    assert_eq!(loaded.bar.status, [0, 2, 1, 3, 4, 5, 6]);
    assert!(loaded.bar.hidden_status.is_empty());
    loaded.bar.set_unified(false);
    assert_eq!(loaded.bar.status, [0, 1, 2, 5, 3, 4, 6]);
    assert_eq!(loaded.bar.hidden_status, [2]);
}
