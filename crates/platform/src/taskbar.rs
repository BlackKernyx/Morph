//! Hiding the Windows taskbar, and always being able to bring it back.
//!
//! Before anything is hidden the original state is written to a file. As long as that file
//! exists the taskbar is ours to restore: on exit, by the guard process, or on the next start.
use crate::util::data_dir;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

fn note() -> PathBuf {
    data_dir().join("taskbar.txt")
}

/// Explorer's taskbars. The tray host of this app has the same class name and must not be touched.
pub fn explorer_bars() -> Vec<HWND> {
    let mut out = vec![];
    unsafe {
        for class in [w!("Shell_TrayWnd"), w!("Shell_SecondaryTrayWnd")] {
            let mut after = None;
            while let Ok(h) = FindWindowExW(None, after, class, None) {
                let mut pid = 0;
                GetWindowThreadProcessId(h, Some(&mut pid));
                if pid != GetCurrentProcessId() && crate::util::process_path(pid).is_some_and(|p| p.to_lowercase().ends_with("\\explorer.exe")) {
                    out.push(h);
                }
                after = Some(h);
            }
        }
    }
    out
}

// Commands of Explorer's taskbar. Microsoft does not document the numbers. The official ways look for the first taskbar and may find
// ours, or end in a message that no program can open this.
const RUN: usize = 401;
const SHOW_DESKTOP: usize = 407;

fn command(bar: HWND, id: usize) -> bool {
    unsafe { PostMessageW(Some(bar), WM_COMMAND, WPARAM(id), LPARAM(0)).is_ok() }
}
/// Hide all windows, or bring back those that were hidden. Explorer keeps track of them.
pub fn toggle_desktop() -> bool {
    explorer_bars().first().is_some_and(|b| command(*b, SHOW_DESKTOP))
}

// Explorer's 407 also hides our desktop windows. Track just the ordinary
// windows we asked to minimize, in front-to-back order, on the UI thread.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Parked {
    handle: isize,
    pid: u32,
    thread: u32,
    maximized: bool,
}
thread_local! {
    static PARKED: std::cell::Cell<Vec<Parked>> = const { std::cell::Cell::new(Vec::new()) };
}

fn ordinary_app(exe: &str, pid: u32, own: u32, style: WINDOW_STYLE, ex: WINDOW_EX_STYLE) -> bool {
    let name = exe.rsplit(['\\', '/']).next().unwrap_or_default().to_ascii_lowercase();
    pid > 4 && pid != own && style.contains(WS_MINIMIZEBOX) && !style.contains(WS_CHILD)
        && ex.0 & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE).0 == 0
        && !matches!(name.as_str(), "" | "morph.exe" | "morph-watchdog.exe" | "morph-guard.exe"
            | "shellexperiencehost.exe" | "startmenuexperiencehost.exe" | "searchhost.exe" | "searchapp.exe"
            | "textinputhost.exe" | "lockapp.exe" | "winlogon.exe" | "dwm.exe")
}

fn desktop_command(current: Parked, iconic: bool, restore: Option<&[Parked]>) -> Option<SHOW_WINDOW_CMD> {
    match restore {
        None => (!iconic).then_some(SW_SHOWMINNOACTIVE),
        Some(saved) => {
            let old = saved.iter().find(|w| w.handle == current.handle && w.pid == current.pid && w.thread == current.thread)?;
            iconic.then_some(if old.maximized { SW_SHOWMAXIMIZED } else { SW_RESTORE })
        }
    }
}

pub fn show_desktop(morph_active: bool) -> bool {
    let saved = PARKED.with(|v| v.take());
    if !morph_active {
        return toggle_desktop();
    }
    let restoring = !saved.is_empty();
    // Lister already filters cloaked windows, shell surfaces and hidden owners.
    let mut windows = crate::wins::Lister::default().list();
    if restoring {
        windows.retain(|w| saved.iter().any(|s| s.handle == w.hwnd));
        windows.sort_by_key(|w| std::cmp::Reverse(saved.iter().position(|s| s.handle == w.hwnd)));
    }
    let mut parked = Vec::new();
    let mut ok = true;
    for window in windows {
        let h = crate::util::hwnd(window.hwnd);
        unsafe {
            let mut pid = 0;
            let thread = GetWindowThreadProcessId(h, Some(&mut pid));
            let style = WINDOW_STYLE(GetWindowLongW(h, GWL_STYLE) as u32);
            let ex = WINDOW_EX_STYLE(GetWindowLongW(h, GWL_EXSTYLE) as u32);
            if thread == 0 || !ordinary_app(&window.exe, pid, GetCurrentProcessId(), style, ex)
                || !IsWindowVisible(h).as_bool() || h == GetShellWindow() || h == GetDesktopWindow() {
                continue;
            }
            let current = Parked { handle: window.hwnd, pid, thread, maximized: IsZoomed(h).as_bool() };
            let Some(cmd) = desktop_command(current, IsIconic(h).as_bool(), restoring.then_some(saved.as_slice())) else { continue };
            if !ShowWindowAsync(h, cmd).as_bool() {
                ok = false;
            } else if !restoring {
                parked.push(current);
            }
        }
    }
    PARKED.with(|v| v.set(parked));
    ok
}

#[test]
fn desktop_only_parks_ordinary_windows() {
    let eligible = |name, pid, style, ex| ordinary_app(name, pid, 50, style, ex);
    assert!(eligible("explorer.exe", 80, WS_OVERLAPPEDWINDOW, WS_EX_APPWINDOW));
    assert!(!eligible("other.exe", 50, WS_OVERLAPPEDWINDOW, WS_EX_APPWINDOW));
    assert!(!eligible("Morph.exe", 80, WS_OVERLAPPEDWINDOW, WS_EX_APPWINDOW));
    assert!(!eligible("SearchHost.exe", 80, WS_OVERLAPPEDWINDOW, WS_EX_APPWINDOW));
    assert!(!eligible("explorer.exe", 80, WS_POPUP, WS_EX_APPWINDOW));
    assert!(!eligible("other.exe", 80, WS_OVERLAPPEDWINDOW, WS_EX_TOOLWINDOW));
}

#[test]
fn desktop_restores_only_still_minimized_matching_windows() {
    let w = Parked { handle: 1, pid: 80, thread: 40, maximized: false };
    assert_eq!(desktop_command(w, true, None), None);
    assert_eq!(desktop_command(w, false, None), Some(SW_SHOWMINNOACTIVE));
    let saved = [w];
    for other in [Parked { pid: 90, ..w }, Parked { thread: 90, ..w }, Parked { handle: 2, ..w }] {
        assert_eq!(desktop_command(other, true, Some(&saved)), None);
    }
    assert_eq!(desktop_command(w, false, Some(&saved)), None);
    assert_eq!(desktop_command(w, true, Some(&saved)), Some(SW_RESTORE));
    assert_eq!(desktop_command(w, true, Some(&[Parked { maximized: true, ..w }])), Some(SW_SHOWMAXIMIZED));
}
/// Open the window that runs a command, and bring it to the front. Waits for it, so not for the interface.
pub fn run_dialog() -> bool {
    let Some(bar) = explorer_bars().first().copied() else { return false };
    let mut explorer = 0;
    unsafe { GetWindowThreadProcessId(bar, Some(&mut explorer)) };
    let dialogs = || {
        let (mut out, mut after) = (vec![], None);
        while let Ok(h) = unsafe { FindWindowExW(None, after, w!("#32770"), None) } {
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
            if pid == explorer && unsafe { IsWindowVisible(h) }.as_bool() {
                out.push(h);
            }
            after = Some(h);
        }
        out
    };
    let before = dialogs();
    if !command(bar, RUN) {
        return false;
    }
    for _ in 0..50 {
        std::thread::sleep(Duration::from_millis(20));
        if let Some(h) = dialogs().into_iter().find(|h| !before.contains(h)) {
            crate::util::foreground(h);
            return true;
        }
    }
    false
}

fn data(h: HWND) -> APPBARDATA {
    APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: h, ..Default::default() }
}
fn set_state(state: u32) {
    if let Some(h) = explorer_bars().first() {
        let mut d = data(*h);
        d.lParam = LPARAM(state as isize);
        unsafe { SHAppBarMessage(ABM_SETSTATE, &mut d) };
    }
}

/// Whoever asks Explorer for something waits for its answer, and on some computers that takes very long. So a thread
/// of its own does the asking, one thing after the other, and the interface never stands still for it.
fn ask(what: impl FnOnce() + Send + 'static) {
    type Job = Box<dyn FnOnce() + Send>;
    static ASKER: OnceLock<Sender<Job>> = OnceLock::new();
    let asker = ASKER.get_or_init(|| {
        let (tx, rx) = channel::<Job>();
        crate::util::thread("taskbar", move || rx.into_iter().for_each(|job| job()));
        tx
    });
    let _ = asker.send(Box::new(what));
}
/// Wait until all that was asked so far is done, but not for longer than that.
pub fn finish(time: Duration) -> bool {
    let (tx, rx) = channel();
    ask(move || {
        let _ = tx.send(());
    });
    let since = Instant::now();
    loop {
        match rx.recv_timeout(Duration::from_millis(5)) {
            Ok(()) => return true,
            Err(RecvTimeoutError::Timeout) if since.elapsed() < time => unsafe {
                // Explorer may be waiting for one of our windows itself. This lets them answer, and nothing else.
                let _ = PeekMessageW(&mut MSG::default(), None, 0, 0, PM_NOREMOVE | PM_QS_SENDMESSAGE);
            },
            Err(_) => return false,
        }
    }
}

/// It is being given back, so nobody may hide it again.
static RETURNED: AtomicBool = AtomicBool::new(false);

pub fn hidden() -> bool {
    note().exists()
}
static CAPTURING: AtomicBool = AtomicBool::new(false);
pub fn busy() -> bool {
    CAPTURING.load(SeqCst)
}
struct Capture;
impl Drop for Capture {
    fn drop(&mut self) {
        CAPTURING.store(false, SeqCst)
    }
}
pub fn hide() {
    if CAPTURING.swap(true, SeqCst) {
        return;
    }
    let capture = Capture;
    ask(move || {
        let _capture = capture;
        let state = (!hidden()).then(|| unsafe { SHAppBarMessage(ABM_GETSTATE, &mut data(HWND::default())) } as u32);
        // Preserve pre-existing hidden bars. Handles are matched only against the current Explorer's bars.
        if state.is_some_and(|s| {
            let mut saved = s.to_string();
            let bars = explorer_bars();
            if bars.is_empty() {
                return true;
            }
            for h in bars {
                if !unsafe { IsWindowVisible(h).as_bool() } {
                    saved.push_str(&format!("\n{}", h.0 as usize));
                }
            }
            smooth_core::store::write_atomic(&note(), saved.as_bytes()).is_err()
        }) {
            return;
        }
        RETURNED.store(false, SeqCst);
        // Out of sight first: that needs no answer.
        cover();
        set_state(ABS_AUTOHIDE);
        cover();
    });
}
/// Hide what Explorer has shown again.
pub fn cover() {
    if RETURNED.load(SeqCst) || !hidden() {
        return;
    }
    for h in explorer_bars() {
        unsafe {
            if IsWindowVisible(h).as_bool() {
                // Not waiting: if Explorer hangs, the bar must not hang with it.
                let _ = ShowWindowAsync(h, SW_HIDE);
            }
        }
    }
}
/// After Explorer restarted: its new taskbar knows nothing of the old one.
pub fn cover_again() {
    cover();
    ask(|| {
        if !RETURNED.load(SeqCst) && hidden() {
            set_state(ABS_AUTOHIDE);
            cover();
        }
    });
}
/// Put everything back, without waiting for Explorer longer than that. The guard does what is not done by then.
pub fn give_back(time: Duration) {
    ask(restore);
    if !time.is_zero() {
        finish(time);
    }
}
/// Put everything back. Safe to call at any time, from any process, but it waits for Explorer.
pub fn restore() {
    let Ok(t) = std::fs::read_to_string(note()) else { return };
    let bars = explorer_bars();
    if bars.is_empty() {
        // Explorer is not running; it will start with a visible taskbar and the note stays for later.
        return;
    }
    RETURNED.store(true, SeqCst);
    let mut lines = t.lines();
    let state = lines.next().and_then(|s| s.trim().parse().ok()).unwrap_or(ABS_ALWAYSONTOP);
    let hidden_before = lines.filter_map(|s| s.parse::<usize>().ok()).collect::<Vec<_>>();
    let show = || {
        for h in &bars {
            unsafe {
                let _ = ShowWindowAsync(*h, if hidden_before.contains(&(h.0 as usize)) { SW_HIDE } else { SW_SHOWNA });
            }
        }
    };
    show();
    set_state(state);
    // Not before Explorer has answered. If it never does, there still is something for the guard to go by.
    let _ = std::fs::remove_file(note());
    // Another copy that is still running may have hidden it in the meantime.
    show();
}

/// A taskbar that hides itself can come back stuck in view, until the pointer passes over it.
/// Called once things have calmed down after `restore`.
pub fn settle() {
    let stuck = || unsafe {
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        explorer_bars().into_iter().any(|h| {
            let mut r = RECT::default();
            let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let ok = IsWindowVisible(h).as_bool() && GetWindowRect(h, &mut r).is_ok() && GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m).as_bool();
            let s = m.rcMonitor;
            let inside = (r.right.min(s.right) - r.left.max(s.left)).max(0) * (r.bottom.min(s.bottom) - r.top.max(s.top)).max(0);
            // In use, or meant to be there: not stuck.
            ok && inside * 2 > (r.right - r.left) * (r.bottom - r.top) && !PtInRect(&r, p).as_bool()
        })
    };
    let state = unsafe { SHAppBarMessage(ABM_GETSTATE, &mut data(HWND::default())) } as u32;
    if state & ABS_AUTOHIDE != 0 && !hidden() && stuck() {
        set_state(ABS_ALWAYSONTOP);
        set_state(state);
    }
}

/// The screen-edge rectangle a strip reserves on `m`.
pub fn strip_rect(m: &crate::util::Monitor, top: bool, height: i32) -> RECT {
    let h = height.max(0);
    let (from, to) = if top { (m.y, m.y + h) } else { (m.y + m.h - h, m.y + m.h) };
    RECT { left: m.x, top: from, right: m.x + m.w, bottom: to }
}

/// Whether `work` (`left, top, right, bottom`) still overlaps the reserved edge strip.
pub fn strip_uncovered(work: (i32, i32, i32, i32), m: &crate::util::Monitor, top: bool, height: i32) -> bool {
    if height <= 0 {
        return false;
    }
    if top {
        work.1 < m.y + height
    } else {
        work.3 > m.y + m.h - height
    }
}

/// Current work area of `monitor` as `(left, top, right, bottom)`.
pub fn work_area(monitor: isize) -> Option<(i32, i32, i32, i32)> {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { GetMonitorInfoW(HMONITOR(monitor as _), &mut info).as_bool() }.then(|| {
        let r = info.rcWork;
        (r.left, r.top, r.right, r.bottom)
    })
}

/// Reserves a strip along the screen edge, so maximised windows do not go under the bar.
pub struct Strip {
    hwnd: isize,
}
impl Strip {
    pub fn new(hwnd: isize, message: u32) -> Strip {
        ask(move || {
            let mut d = data(crate::util::hwnd(hwnd));
            d.uCallbackMessage = message;
            unsafe { SHAppBarMessage(ABM_NEW, &mut d) };
        });
        Strip { hwnd }
    }
    pub fn set(&self, m: &crate::util::Monitor, top: bool, height: i32) {
        let rc = strip_rect(m, top, height);
        let edge = if top { ABE_TOP } else { ABE_BOTTOM };
        let hwnd = self.hwnd;
        ask(move || {
            let mut d = data(crate::util::hwnd(hwnd));
            d.uEdge = edge;
            d.rc = rc;
            // No ABM_QUERYPOS: the bar's place is fixed, only the reservation matters.
            unsafe { SHAppBarMessage(ABM_SETPOS, &mut d) };
        });
    }
}
impl Drop for Strip {
    fn drop(&mut self) {
        let h = self.hwnd;
        ask(move || {
            unsafe { SHAppBarMessage(ABM_REMOVE, &mut data(crate::util::hwnd(h))) };
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "shows the real desktop twice, run with Morph replacing the taskbar"]
    fn show_desktop_minimizes_and_restores_a_window() {
        unsafe {
            let h = CreateWindowExW(WS_EX_APPWINDOW, w!("STATIC"), w!("Morph test"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 80, 80, 240, 100, None, None, None, None).unwrap();
            let settle = || {
                let until = Instant::now() + Duration::from_millis(800);
                while Instant::now() < until {
                    let mut msg = MSG::default();
                    while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                        DispatchMessageW(&msg);
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
            };
            settle();
            for minimized in [true, false] {
                assert!(toggle_desktop());
                settle();
                assert_eq!(IsIconic(h).as_bool(), minimized);
            }
            DestroyWindow(h).unwrap();
        }
    }

    #[test]
    fn strip_rect_and_work_area_check_top_and_bottom() {
        let m = crate::util::Monitor { id: 1, name: String::new(), x: -1920, y: 120, w: 1920, h: 1200, scale: 1.0, primary: false };
        let bottom = strip_rect(&m, false, 60);
        assert_eq!((bottom.left, bottom.top, bottom.right, bottom.bottom), (-1920, 1260, 0, 1320));
        let top = strip_rect(&m, true, 60);
        assert_eq!((top.left, top.top, top.right, top.bottom), (-1920, 120, 0, 180));

        // Full monitor work area leaves the strip uncovered.
        assert!(strip_uncovered((-1920, 120, 0, 1320), &m, false, 60));
        assert!(strip_uncovered((-1920, 120, 0, 1320), &m, true, 60));
        // Exact reservation or extra space reserved by another bar is covered.
        assert!(!strip_uncovered((-1920, 120, 0, 1260), &m, false, 60));
        assert!(!strip_uncovered((-1920, 120, 0, 1200), &m, false, 60));
        assert!(!strip_uncovered((-1920, 180, 0, 1320), &m, true, 60));
        assert!(!strip_uncovered((-1920, 220, 0, 1320), &m, true, 60));
        assert!(!strip_uncovered((-1920, 120, 0, 1320), &m, false, 0));
    }
    #[test]
    #[ignore = "opens a window of Windows for a moment"]
    fn the_run_window_comes_to_the_front() {
        assert!(run_dialog());
        std::thread::sleep(Duration::from_millis(200));
        unsafe {
            let h = GetForegroundWindow();
            let mut name = [0; 20];
            let n = GetClassNameW(h, &mut name) as usize;
            assert_eq!(String::from_utf16_lossy(&name[..n]), "#32770");
            PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)).unwrap();
        }
    }
    #[test]
    fn nobody_waits_for_an_explorer_that_does_not_answer() {
        let (tx, rx) = channel::<()>();
        let (done, order) = channel();
        let first = done.clone();
        ask(move || {
            let _ = rx.recv();
            let _ = first.send(1);
        });
        ask(move || {
            let _ = done.send(2);
        });
        assert!(!finish(Duration::from_millis(30)), "it is still busy, and we go on");
        drop(tx);
        assert!(finish(Duration::from_secs(5)));
        assert_eq!(order.iter().collect::<Vec<_>>(), [1, 2]);
    }
}
