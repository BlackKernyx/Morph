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
mod render;
mod search;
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

fn main() {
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
        println!("Morph 0.1.0-rc.1");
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
        "" if std::env::current_exe().ok().is_some_and(|p| p.file_stem().is_some_and(|s| s.eq_ignore_ascii_case("Morph-Setup"))) => end(install::install()),
        "" => run(!app::file("live-v4.flag").exists(), false),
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
        "--handover" => eprintln!("Morph updates are disabled"),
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
        "--install" => end(install::install()),
        "--uninstall" => end(install::uninstall()),
        "--morph-claude-statusline" => install::claude_line(),
        "--version" => println!("Morph 0.1.0-rc.1"),
        "--help" | "-h" | "/?" => println!("{HELP}"),
        other => {
            eprintln!("unknown option: {other}\n{HELP}");
            std::process::exit(2);
        }
    }
}

fn run(mut trial: bool, locked: bool) {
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
    let mut activate = false;
    if !locked && trial && var("MORPH_TEST").is_none() {
        use windows::{
            core::w,
            Win32::UI::{Controls::*, WindowsAndMessaging::*},
        };
        let mut choice = 0;
        let result = unsafe {
            TaskDialog(None,None,w!("Morph · Режим запуска"),w!("Включить панель и рабочий стол Morph?"),w!("Да — заменить панель и значки Windows после проверки защиты. При выходе Windows вернётся.\n\nНет — открыть просмотр внутри отдельной области. Панель Windows и клавиши останутся доступны.\n\nОтмена — не запускать Morph."),TDCBF_YES_BUTTON|TDCBF_NO_BUTTON|TDCBF_CANCEL_BUTTON,TD_INFORMATION_ICON,Some(&mut choice))
        };
        if result.is_err() || (choice != IDYES.0 && choice != IDNO.0) {
            return;
        }
        activate = choice == IDYES.0;
        trial = !activate;
    }
    let how = app::Run { trial, locked, activate, retries: 0, hands_off: var("MORPH_TEST").is_some(), screens };
    if trial && !locked {
        desktop::restore();
        taskbar::give_back(PATIENCE);
    }
    if !trial {
        if unsafe { windows::Win32::UI::WindowsAndMessaging::FindWindowW(windows::core::w!("SmoothShellHost"), None).is_ok() } {
            install::failed(&windows::core::Error::new(windows::Win32::Foundation::E_FAIL, "Smooth уже работает. Для совместного просмотра используйте --safe."));
            return;
        }
        // A copy that did not end properly may have left the taskbar hidden.
        taskbar::give_back(PATIENCE);
        desktop::restore();
        if !guard::start() {
            install::failed(&windows::core::Error::new(windows::Win32::Foundation::E_FAIL, "Не удалось запустить защиту рабочего стола. Запустите Morph с --safe."));
            return;
        }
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
