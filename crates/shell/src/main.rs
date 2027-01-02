#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod acts;
mod app;
mod clips;
mod desktop;
mod drop;
mod guard;
mod icons;
mod input;
mod install;
mod jobs;
mod layout;
mod morph;
mod overlay;
mod pick;
mod prompt;
mod render;
mod search;
mod setup;
mod state;
mod surface;
mod take;
mod ui;
mod uia;
mod update;
mod views;
mod win;

use smooth_platform::{taskbar, util};
use std::time::{Duration, Instant};
use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
use windows::Win32::UI::HiDpi::*;

const HELP: &str = "morph [option]
  (nothing)     start with saved consent, preview on first launch
  --shell       enable configured shell modules
  --safe, --try start beside the Windows taskbar: nothing is hidden, no keys are taken
  --quit        end the running copy
  --restore     bring the Windows taskbar back
  --install     copy to your programs, with a shortcut
  --uninstall   remove that copy
  --version";

/// How long to wait for Explorer where there is nothing else to do.
const PATIENCE: Duration = Duration::from_secs(2);

fn setup_stem(name: &str) -> bool {
    let s = name.to_ascii_lowercase();
    s == "morph-setup" || s.strip_prefix("morph-setup (").and_then(|v| v.strip_suffix(')')).is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
}
static ENTRY: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
fn main() {
    ENTRY.get_or_init(Instant::now);
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).map_or("", |s| s.as_str());
    let first = arg(0);
    if matches!(first, "--render" | "--help" | "-h" | "/?" | "--version") {
        // A program without a console can still write to the one it was started from.
        let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }
    let end = |r: windows::core::Result<()>| {
        if let Err(e) = r {
            install::failed(&e);
            std::process::exit(1);
        }
    };
    if first == "--version" {
        println!("Morph {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if first == "--render" && args.iter().any(|a| a == "synthetic") {
        if let Err(e) = render::run(&args[1..]) {
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    smooth_core::i18n::set_language(util::system_look().language);
    match first {
        "" if std::env::current_exe().ok().is_some_and(|p| p.file_stem().is_some_and(|s| setup_stem(&s.to_string_lossy()))) => end(install::install()),
        "" | "--post-install" => run(!app::file("live-v4.flag").exists(), false),
        "--try" | "--safe" => run(true, true),
        "--shell" => run(false, false),
        "--render" => {
            if let Err(e) = render::run(&args[1..]) {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        "--guard" => guard::detach(arg(1).parse().unwrap_or(0)),
        "--watch" => guard::watch(arg(1).parse().unwrap_or(0)),
        "--handover" => eprintln!("Use Morph-Setup.exe for manual updates"),
        "--restore" => {
            if let Some(pid) = win::call(win::Call::Quit) {
                guard::ended(pid, Duration::from_secs(5));
            }
            let _ = std::fs::remove_file(app::file("live-v4.flag"));
            desktop::restore();
            taskbar::restore()
        }
        "--quit" => {
            // Come back only when it is gone, so that whatever follows can start a new one.
            if let Some(pid) = win::call(win::Call::Quit) {
                guard::ended(pid, Duration::from_secs(10));
            }
        }
        "--machine-install" => end(install::machine(arg(1))),
        "--install" => end(install::install()),
        "--uninstall" => end(install::uninstall()),
        "--morph-claude-statusline" => install::claude_line(),
        "--version" => println!("Morph {}", env!("CARGO_PKG_VERSION")),
        "--help" | "-h" | "/?" => println!("{HELP}"),
        other => {
            eprintln!("unknown option: {other}\n{HELP}");
            std::process::exit(2);
        }
    }
}

fn run(trial: bool, locked: bool) {
    let since = Instant::now();
    while !guard::alone() {
        if locked {
            return;
        }
        // The other copy may be about to end. Then this one takes its place.
        match win::call(if locked { win::Call::Quit } else { win::Call::Show }) {
            Some(pid) if !guard::ended(pid, Duration::from_millis(1500)) => return,
            _ if since.elapsed() > Duration::from_secs(5) => return,
            _ => std::thread::sleep(Duration::from_millis(50)),
        }
    }
    let var = |k: &str| std::env::var(k).ok();
    let screens = var("MORPH_SCREEN").map_or(0, |s| s.split(',').filter_map(|n| n.trim().parse::<u32>().ok()).filter(|n| *n < 32).fold(0, |bits, n| bits | 1 << n));
    let how = app::Run { trial, locked, retries: 0, hands_off: var("MORPH_TEST").is_some(), screens };
    if trial && !locked {
        desktop::restore();
        if taskbar::hidden() {
            taskbar::give_back(PATIENCE);
        }
    }
    if !trial {
        if unsafe { windows::Win32::UI::WindowsAndMessaging::FindWindowW(windows::core::w!("SmoothShellHost"), None).is_ok() } {
            install::failed(&windows::core::Error::new(windows::Win32::Foundation::E_FAIL, "Smooth уже работает. Для совместного просмотра используйте --safe."));
            return;
        }
        // A copy that did not end properly may have left the taskbar hidden.
        if taskbar::hidden() {
            taskbar::give_back(PATIENCE);
        }
        desktop::restore();
    }
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        let text = format!("{} {}\n{p}\n{}\n", smooth_core::APP, env!("CARGO_PKG_VERSION"), std::backtrace::Backtrace::force_capture());
        let _ = std::fs::write(util::data_dir().join("crash.txt"), text);
        before(p);
    }));
    match std::panic::catch_unwind(|| app::start(how)) {
        Ok(Ok(())) => {}
        Ok(Err(e)) => {
            desktop::restore();
            taskbar::give_back(PATIENCE);
            install::failed(&e);
            std::process::exit(1);
        }
        Err(_) => {
            desktop::restore();
            taskbar::give_back(PATIENCE);
            std::process::exit(guard::PANIC as i32);
        }
    }
}
