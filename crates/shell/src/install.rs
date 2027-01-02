//! Everything written outside the data folder: starting with Windows, the installed copy, and
//! the connection to Claude Code. All of it belongs to the current user and can be undone.
use crate::win::{call, Call};
use smooth_core::i18n::tr;
use smooth_core::store::write_atomic;
use smooth_core::APP;
use smooth_platform::{apps, taskbar, util};
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use windows::core::{w, Error, HSTRING};
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use windows::Win32::UI::WindowsAndMessaging::*;

#[path = "install_paths.rs"]
mod paths;

type Done = windows::core::Result<()>;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Task Manager's switch for it.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const REMOVE: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Morph";

fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}
fn wrong(m: impl std::fmt::Display) -> Error {
    Error::new(E_FAIL, m.to_string())
}

pub fn autostart() -> bool {
    let off = util::reg_bytes(HKEY_CURRENT_USER, APPROVED, APP).is_some_and(|b| b.first().is_some_and(|b| b & 1 != 0));
    !off && util::reg_text(HKEY_CURRENT_USER, RUN, APP).is_some()
}
pub fn set_autostart(on: bool) -> Done {
    util::reg_delete(HKEY_CURRENT_USER, APPROVED, APP);
    if on {
        util::reg_set_text(HKEY_CURRENT_USER, RUN, APP, &format!("\"{}\"", exe().display()))
    } else {
        util::reg_delete(HKEY_CURRENT_USER, RUN, APP);
        Ok(())
    }
}

fn folder(var: &str, rest: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(var).unwrap_or_default()).join(rest)
}
use windows::core::PCWSTR;
use windows::Win32::System::Registry::{HKEY, HKEY_LOCAL_MACHINE};
use windows::Win32::UI::Shell::*;
fn known(id: &windows::core::GUID) -> PathBuf {
    unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok().map(util::take).map(PathBuf::from).unwrap_or_default() }
}
fn common() -> PathBuf {
    known(&FOLDERID_ProgramFiles).join("Morph")
}
fn registered(root: HKEY) -> Option<PathBuf> {
    util::reg_text(root, REMOVE, "InstallLocation")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute() && p.file_name().is_some_and(|s| s.eq_ignore_ascii_case("Morph")) && (root != HKEY_LOCAL_MACHINE || *p == common()))
}
fn home() -> PathBuf {
    registered(HKEY_CURRENT_USER).unwrap_or_else(|| folder("LOCALAPPDATA", r"Programs\Morph"))
}
fn link(shared: bool, desktop: bool) -> PathBuf {
    let id = match (shared, desktop) {
        (true, true) => FOLDERID_PublicDesktop,
        (true, false) => FOLDERID_CommonPrograms,
        (false, true) => FOLDERID_Desktop,
        _ => FOLDERID_Programs,
    };
    known(&id).join("Morph.lnk")
}
fn owned_link(file: &Path, target: &Path) -> bool {
    apps::link_target(&file.to_string_lossy()).is_some_and(|v| v.eq_ignore_ascii_case(&target.to_string_lossy()))
}
#[derive(Clone)]
pub struct Plan {
    pub dir: PathBuf,
    pub shared: bool,
    pub update: bool,
    pub existing: Option<PathBuf>,
    pub start: bool,
    pub desktop: bool,
}
impl Plan {
    pub fn moving(&self) -> bool {
        self.existing.as_ref().is_some_and(|old| !self.shared && !old.as_os_str().eq_ignore_ascii_case(self.dir.as_os_str()))
    }
    pub fn choose(&mut self, input: &str) {
        self.dir = PathBuf::from(paths::destination(input));
        if !self.moving() {
            if let Some(p) = &self.existing {
                self.dir = p.clone();
            }
        }
    }
    pub fn validate(&self) -> Done {
        let dir = self.location();
        check_path(&dir)?;
        if !self.shared && paths::inside(&dir.to_string_lossy(), &known(&FOLDERID_ProgramFiles).to_string_lossy()) {
            return Err(wrong("Выберите личную папку вне Program Files."));
        }
        if self.moving() {
            let old = self.existing.as_ref().unwrap();
            check_path(old)?;
            if paths::inside(&dir.to_string_lossy(), &old.to_string_lossy()) || paths::inside(&old.to_string_lossy(), &dir.to_string_lossy()) {
                return Err(wrong("Выберите отдельную папку вне текущей установки."));
            }
        }
        if (!self.update || self.moving()) && dir.try_exists().map_err(wrong)? && std::fs::read_dir(&dir).map_err(wrong)?.next().is_some() {
            return Err(wrong("Папка Morph не пуста. Выберите другую папку для установки."));
        }
        Ok(())
    }
    pub fn location(&self) -> PathBuf {
        if self.shared {
            common()
        } else {
            self.dir.clone()
        }
    }
}
pub fn install() -> Done {
    let mine = registered(HKEY_CURRENT_USER);
    let shared = mine.is_none() && registered(HKEY_LOCAL_MACHINE).is_some();
    let update = shared || mine.is_some();
    let dir = home();
    let target = if shared { common() } else { dir.clone() }.join("morph.exe");
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? }
    let enabled = |desktop| owned_link(&link(shared, desktop), &target);
    let plan = Plan { existing: if shared { Some(common()) } else { mine }, dir, shared, update, start: !update || enabled(false), desktop: update && enabled(true) };
    crate::setup::run(plan)
}
fn administrator() -> bool {
    unsafe { IsUserAnAdmin().as_bool() }
}
fn elevate(args: &str) -> Done {
    use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE};
    let file = HSTRING::from(exe().as_os_str());
    let params = HSTRING::from(args);
    unsafe {
        let mut info = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
            lpVerb: w!("runas"),
            lpFile: PCWSTR(file.as_ptr()),
            lpParameters: PCWSTR(params.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        ShellExecuteExW(&mut info)?;
        let mut code = 1;
        let ok = WaitForSingleObject(info.hProcess, INFINITE) == WAIT_OBJECT_0 && GetExitCodeProcess(info.hProcess, &mut code).is_ok() && code == 0;
        let _ = CloseHandle(info.hProcess);
        if ok {
            Ok(())
        } else {
            Err(wrong("Общая установка не завершена."))
        }
    }
}
// The elevated entry never accepts a path or executable from its caller.
pub fn machine(flags: &str) -> Done {
    if !administrator() {
        return Err(wrong("Для общей установки нужны права администратора"));
    }
    let flags = flags.parse::<u8>().ok().filter(|n| *n < 4).ok_or_else(|| wrong("Некорректные параметры"))?;
    let plan = Plan { existing: registered(HKEY_LOCAL_MACHINE), shared: true, update: registered(HKEY_LOCAL_MACHINE).is_some(), dir: common(), start: flags & 1 != 0, desktop: flags & 2 != 0 };
    apply(&plan, |_| {}).map(|_| ())
}
fn check_path(dir: &Path) -> Done {
    use std::os::windows::fs::MetadataExt;
    let s = dir.to_string_lossy();
    if !paths::valid(&s) || !dir.file_name().is_some_and(|v| v.eq_ignore_ascii_case("Morph")) || paths::inside(&s, &util::data_dir().to_string_lossy()) {
        return Err(wrong("Укажите путь на локальном диске до 202 символов, без переменных и переходов «..»."));
    }
    use windows::Win32::Storage::FileSystem::GetDriveTypeW;
    if unsafe { GetDriveTypeW(&HSTRING::from(&s[..3])) } != 3 {
        return Err(wrong("Выберите папку на локальном несъёмном диске."));
    }
    for path in dir.ancestors() {
        match path.symlink_metadata() {
            Ok(m) if !m.is_dir() || m.file_attributes() & 0x400 != 0 => return Err(wrong("Выберите папку без ссылок и перенаправлений.")),
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(wrong(e)),
            _ => {}
        }
    }
    Ok(())
}
fn space(dir: &Path, required: u64) -> Done {
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let mut free = 0u64;
    unsafe {
        GetDiskFreeSpaceExW(&HSTRING::from(dir.as_os_str()), Some(&mut free), None, None)?;
    }
    if free < required.saturating_add(1024 * 1024) {
        return Err(wrong("На диске недостаточно места для установки и резервной копии."));
    }
    Ok(())
}
fn register(root: HKEY, dir: &Path, version: &str, len: usize) -> Done {
    let path = dir.join("morph.exe");
    let path = path.to_string_lossy();
    for (k, v) in [("DisplayName", APP), ("DisplayVersion", version), ("Publisher", env!("CARGO_PKG_AUTHORS")), ("DisplayIcon", &*path), ("UninstallString", &format!("\"{path}\" --uninstall"))] {
        util::reg_set_text(root, REMOVE, k, v)?
    }
    for (k, v) in [("EstimatedSize", (len / 1024) as u32), ("NoModify", 1), ("NoRepair", 1)] {
        util::reg_set_u32(root, REMOVE, k, v)?
    }
    util::reg_set_text(root, REMOVE, "InstallLocation", &dir.to_string_lossy())
}

pub fn apply(plan: &Plan, step: impl Fn(u8)) -> windows::core::Result<Option<Previous>> {
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? }
    let shared = plan.shared;
    if shared && !administrator() {
        step(1);
        return elevate(&format!("--machine-install {}", plan.start as u8 + 2 * plan.desktop as u8)).map(|_| None);
    }
    let root = if shared { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER };
    let dir = plan.location();
    plan.validate()?;
    let from = exe();
    let moving = plan.moving();
    let old_dir = plan.existing.as_deref().unwrap_or(&dir);
    let installed = old_dir.join("morph.exe");
    let to = dir.join("morph.exe");
    if (!shared && dir == common())
        || from == to
        || registered(root) != plan.existing
        || plan.existing.is_some() != plan.update
        || installed.is_symlink()
        || (moving && (from == installed || !installed.is_file() || util::reg_text(root, REMOVE, "DisplayIcon").as_deref() != installed.to_str()))
        || (!plan.update && to.exists())
        || to.is_symlink()
    {
        return Err(wrong("Путь занят или установка изменилась. Выберите другую папку или перезапустите мастер."));
    }
    let links = [(link(shared, false), plan.start), (link(shared, true), plan.desktop)];
    for (file, on) in &links {
        if *on && (!file.is_absolute() || file.is_symlink() || file.exists() && !owned_link(file, &installed)) {
            return Err(wrong("Ярлык Morph уже занят. Снимите соответствующую галочку."));
        }
    }
    step(1);
    std::fs::create_dir_all(&dir).map_err(wrong)?;
    plan.validate()?;
    let next = dir.join(format!("Morph-{}-{}.installing", env!("CARGO_PKG_VERSION"), std::process::id()));
    let bytes = std::fs::read(&from).map_err(wrong)?;
    let old_len = if plan.update && !moving && installed.exists() { installed.metadata().map_err(wrong)?.len() } else { 0 };
    space(&dir, (bytes.len() as u64).saturating_add(old_len))?;
    let mut f = std::fs::File::create_new(&next).map_err(wrong)?;
    let mut previous = None;
    let mut replaced = false;
    let work = (|| -> Done {
        f.write_all(&bytes).and_then(|_| f.sync_all()).map_err(wrong)?;
        drop(f);
        if bytes.is_empty() || std::fs::read(&next).map_err(wrong)? != bytes {
            return Err(wrong("Ошибка проверки копии Morph"));
        }
        if plan.update && installed.exists() {
            let old = util::reg_text(root, REMOVE, "DisplayVersion")
                .filter(|s| s.len() <= 40 && s.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'.')))
                .unwrap_or_else(|| "previous".into());
            let backup = dir.join(format!("rollback-{old}-{}", util::now()));
            let metadata = installed.symlink_metadata().map_err(wrong)?;
            if !metadata.is_file() || !(1..=smooth_core::release::LARGEST).contains(&metadata.len()) {
                return Err(wrong("Не удалось сохранить установленную версию."));
            }
            let original = std::fs::read(&installed).map_err(wrong)?;

            if moving && (!smooth_core::release::x64_setup(&original) || !paths::version_line(&original, &old)) {
                return Err(wrong("Не удалось подтвердить предыдущую установку Morph."));
            }
            if !moving {
                std::fs::create_dir(&backup).map_err(wrong)?;
                write_new(&backup.join("Morph-Setup.exe"), &original)?;
            }
            if !shared {
                let migration = if moving { Some(Relocation::capture(&installed, &links)?) } else { None };
                previous = Some(Previous { image: original, version: old, links: [owned_link(&links[0].0, &installed), owned_link(&links[1].0, &installed)], migration });
            }
        }
        step(2);
        if moving && previous.is_none() {
            return Err(wrong("Предыдущая установка недоступна. Запустите мастер заново."));
        }
        stop(&installed)?;
        check_path(&dir)?;
        check_path(old_dir)?;
        if registered(root) != plan.existing || installed.is_symlink() || to.is_symlink() || previous.as_ref().is_some_and(|p| std::fs::read(&installed).ok().as_ref() != Some(&p.image)) {
            return Err(wrong("Старая установка изменилась. Перезапустите мастер."));
        }
        if taskbar::hidden() || crate::app::file("desktop-visible.flag").exists() {
            return Err(wrong("Не завершено восстановление Windows. Запустите Morph --restore."));
        }
        step(3);
        if plan.update && !moving {
            std::fs::rename(&next, &to).map_err(wrong)?;
        } else {
            // Do not replace an entry added concurrently, including hard links.
            unsafe {
                windows::Win32::Storage::FileSystem::MoveFileW(&HSTRING::from(next.as_os_str()), &HSTRING::from(to.as_os_str()))?;
            }
        }
        replaced = true;
        step(4);
        register(root, &dir, env!("CARGO_PKG_VERSION"), bytes.len())?;
        let path = to.to_string_lossy();
        if let Some(migration) = previous.as_mut().and_then(|p| p.migration.as_mut()) {
            return migration.redirect(&to, &links);
        }
        for (file, on) in links {
            if on && !file.exists() {
                apps::write_link(&file, &path, "", tr("A shell for Windows 11"))?
            } else if !on && plan.update && file.is_absolute() && !file.is_symlink() && owned_link(&file, &to) {
                std::fs::remove_file(file).map_err(wrong)?
            }
        }
        Ok(())
    })();
    if work.is_err() {
        let _ = std::fs::remove_file(&next);
    }
    if replaced && work.is_err() {
        if let Some(previous) = &previous {
            previous.restore(&to, &bytes)?
        }
    }
    work.map(|_| previous)
}

// Retain exact bytes in the wizard, not a path supplied by another process.
// The on-disk copy is for a later manual rollback only.
pub struct Previous {
    image: Vec<u8>,
    version: String,
    links: [bool; 2],
    migration: Option<Relocation>,
}
fn write_new(dest: &Path, bytes: &[u8]) -> Done {
    let mut file = std::fs::File::create_new(dest).map_err(wrong)?;
    file.write_all(bytes).and_then(|_| file.sync_all()).map_err(wrong)?;
    drop(file);
    if std::fs::read(dest).map_err(wrong)? != bytes {
        return Err(wrong("Не удалось проверить резервную копию."));
    }
    Ok(())
}
/// The old executable stays intact until startup is confirmed. Settings always
/// live in the per-user data directory, independently of the program location.
struct Relocation {
    original: PathBuf,
    startup: Option<String>,
    shortcuts: [Option<Vec<u8>>; 2],
    changed: [bool; 2],
    installed: [Option<Vec<u8>>; 2],
}
fn shortcut_bytes(file: &Path) -> windows::core::Result<Option<Vec<u8>>> {
    if !file.is_absolute() || file.is_symlink() {
        return Err(wrong("Невозможно проверить путь ярлыка."));
    }
    if !file.try_exists().map_err(wrong)? {
        return Ok(None);
    }
    if file.metadata().map_err(wrong)?.len() > 1024 * 1024 {
        return Err(wrong("Проверьте ярлык Morph вручную."));
    }
    std::fs::read(file).map(Some).map_err(wrong)
}
/// Retain the original arguments, custom icon, description and hotkey.
fn redirect_shortcut(file: &Path, temp: &Path, original: &Path, target: &Path) -> Done {
    use windows::core::Interface;
    use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ};
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let persist = link.cast::<IPersistFile>()?;
        persist.Load(&HSTRING::from(file.as_os_str()), STGM_READ)?;
        let mut prop = vec![0u16; 32768];
        if let (Some(old), Some(new)) = (original.parent(), target.parent()) {
            if link.GetWorkingDirectory(&mut prop).is_ok() && paths::points_to(&util::text(&prop), &old.to_string_lossy()) {
                link.SetWorkingDirectory(&HSTRING::from(new.as_os_str()))?;
            }
        }
        prop.fill(0);
        let mut index = 0;
        if link.GetIconLocation(&mut prop, &mut index).is_ok() && paths::points_to(&util::text(&prop), &original.to_string_lossy()) {
            link.SetIconLocation(&HSTRING::from(target.as_os_str()), index)?;
        }
        link.SetPath(&HSTRING::from(target.as_os_str()))?;
        persist.Save(&HSTRING::from(temp.as_os_str()), true)
    }
}
impl Relocation {
    fn capture(original: &Path, links: &[(PathBuf, bool); 2]) -> windows::core::Result<Self> {
        let startup = util::reg_text(HKEY_CURRENT_USER, RUN, APP).filter(|v| paths::points_to(v, &original.to_string_lossy()));
        Ok(Self { original: original.to_owned(), startup, shortcuts: [shortcut_bytes(&links[0].0)?, shortcut_bytes(&links[1].0)?], changed: [false; 2], installed: [None, None] })
    }
    fn redirect(&mut self, to: &Path, links: &[(PathBuf, bool); 2]) -> Done {
        for (i, (file, on)) in links.iter().enumerate() {
            let owned = owned_link(file, &self.original);
            if !on && !owned {
                continue;
            }
            if self.shortcuts[i] != shortcut_bytes(file)? || (file.exists() && !owned) {
                return Err(wrong("Ярлык Morph изменился. Перезапустите мастер."));
            }
            if *on {
                let tmp = file.with_extension(format!("{}.{}.lnk", std::process::id(), util::now()));
                if tmp.try_exists().map_err(wrong)? || tmp.is_symlink() {
                    return Err(wrong("Временный ярлык занят."));
                }
                if owned {
                    redirect_shortcut(file, &tmp, &self.original, to)?;
                } else {
                    apps::write_link(&tmp, &to.to_string_lossy(), "", tr("A shell for Windows 11"))?;
                }
                self.installed[i] = shortcut_bytes(&tmp)?;
                if self.installed[i].is_none() || !owned_link(&tmp, to) {
                    let _ = std::fs::remove_file(&tmp);
                    return Err(wrong("Не удалось проверить адрес нового ярлыка."));
                }
                if self.shortcuts[i] != shortcut_bytes(file)? {
                    let _ = std::fs::remove_file(&tmp);
                    return Err(wrong("Ярлык изменился во время переноса."));
                }
                let result = std::fs::rename(&tmp, file);
                if result.is_err() {
                    let _ = std::fs::remove_file(&tmp);
                }
                result.map_err(wrong)?;
            } else {
                std::fs::remove_file(file).map_err(wrong)?;
            }
            self.changed[i] = true;
        }
        if self.startup.is_some() && self.startup == util::reg_text(HKEY_CURRENT_USER, RUN, APP) {
            util::reg_set_text(HKEY_CURRENT_USER, RUN, APP, &format!("\"{}\"", to.display()))?;
        }
        Ok(())
    }
    fn restore(&self, prev: &Previous, to: &Path, candidate: &[u8]) -> Done {
        let old = self.original.parent().ok_or_else(|| wrong("Нет исходной папки Morph."))?;
        check_path(old)?;
        let root = HKEY_CURRENT_USER;
        let registered = registered(root);
        if (registered.as_deref() != to.parent() && registered.as_deref() != Some(old)) || self.original.is_symlink() || std::fs::read(&self.original).map_err(wrong)? != prev.image {
            return Err(wrong("Установка изменилась. Проверьте исходную папку Morph."));
        }
        register(root, old, &prev.version, prev.image.len())?;
        if let Some(command) = &self.startup {
            if util::reg_text(root, RUN, APP).is_some_and(|v| paths::points_to(&v, &to.to_string_lossy())) {
                util::reg_set_text(root, RUN, APP, command)?;
            }
        }
        let mut conflict = false;
        for i in 0..2 {
            if !self.changed[i] {
                continue;
            }
            let file = link(false, i == 1);
            if shortcut_bytes(&file)? != self.installed[i] {
                conflict = true;
                continue;
            }
            if let Some(bytes) = &self.shortcuts[i] {
                let tmp = file.with_extension(format!("{}.{}.restore", std::process::id(), util::now()));
                write_new(&tmp, bytes)?;
                std::fs::rename(tmp, file).map_err(wrong)?;
            } else if file.exists() {
                std::fs::remove_file(file).map_err(wrong)?;
            }
        }
        check_path(to.parent().ok_or_else(|| wrong("Папка Morph не найдена"))?)?;
        if !to.is_symlink() && to.exists() && std::fs::read(to).map_err(wrong)? == candidate {
            for _ in 0..80 {
                if std::fs::OpenOptions::new().write(true).open(to).is_ok() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            check_path(to.parent().ok_or_else(|| wrong("Папка Morph не найдена"))?)?;
            if !to.is_symlink() && std::fs::read(to).map_err(wrong)? == candidate {
                std::fs::remove_file(to).map_err(wrong)?;
            }
        }
        if conflict {
            return Err(wrong("Регистрация Morph восстановлена. Изменённый ярлык оставлен без изменений."));
        }
        Ok(())
    }
}
impl Previous {
    pub fn finish(&self, plan: &Plan) -> Done {
        let Some(m) = &self.migration else { return Ok(()) };
        let old = m.original.parent().ok_or_else(|| wrong("Нет исходной папки Morph."))?;
        check_path(old)?;
        let target = plan.location();
        let to = target.join("morph.exe");
        check_path(&target)?;
        if to.is_symlink() || std::fs::read(&to).map_err(wrong)? != std::fs::read(exe()).map_err(wrong)? {
            m.restore(self, &to, &std::fs::read(exe()).map_err(wrong)?)?;
            return Err(wrong("Новая копия изменилась. Восстановлена исходная установка."));
        }
        if registered(HKEY_CURRENT_USER) != Some(plan.location()) || m.original.is_symlink() || std::fs::read(&m.original).map_err(wrong)? != self.image {
            return Err(wrong("Перенос выполнен. Исходная копия изменилась и оставлена на месте."));
        }
        let backup = old.join(format!("rollback-{}-{}", self.version, util::now()));
        std::fs::create_dir(&backup).map_err(wrong)?;
        unsafe { windows::Win32::Storage::FileSystem::MoveFileW(&HSTRING::from(m.original.as_os_str()), &HSTRING::from(backup.join("Morph-Setup.exe").as_os_str())) }
    }
    fn restore(&self, to: &Path, candidate: &[u8]) -> Done {
        let dir = to.parent().ok_or_else(|| wrong("Папка Morph не найдена"))?;
        if let Some(migration) = &self.migration {
            return migration.restore(self, to, candidate);
        }
        check_path(dir)?;
        if registered(HKEY_CURRENT_USER).as_deref() != Some(dir) || to.is_symlink() {
            return Err(wrong("Путь изменился. Проверьте установку Morph вручную."));
        }
        // Never terminate a process here. Give the watchdog time to finish, then
        // refuse to replace an open file or a concurrent installation.
        for _ in 0..80 {
            if !to.exists() || std::fs::OpenOptions::new().write(true).open(to).is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let present = to.try_exists().map_err(wrong)?;
        if present && (std::fs::OpenOptions::new().write(true).open(to).is_err() || std::fs::read(to).map_err(wrong)? != candidate) {
            return Err(wrong("Копия Morph занята или изменена. Для отката используйте резервный Morph-Setup.exe."));
        }
        let temp = dir.join(format!("Morph-{}.recovering", std::process::id()));
        write_new(&temp, &self.image)?;
        let result = if present { std::fs::rename(&temp, to) } else { std::fs::hard_link(&temp, to) };
        if !present || result.is_err() {
            let _ = std::fs::remove_file(&temp);
        }
        result.map_err(wrong)?;
        util::reg_set_text(HKEY_CURRENT_USER, REMOVE, "DisplayVersion", &self.version)?;
        util::reg_set_u32(HKEY_CURRENT_USER, REMOVE, "EstimatedSize", (self.image.len() / 1024) as u32)?;
        for (i, on) in self.links.iter().enumerate() {
            let file = link(false, i == 1);
            if !file.is_absolute() || file.is_symlink() {
                continue;
            }
            if *on && !file.exists() {
                apps::write_link(&file, &to.to_string_lossy(), "", tr("A shell for Windows 11"))?
            } else if !*on && owned_link(&file, to) {
                std::fs::remove_file(&file).map_err(wrong)?
            }
        }
        Ok(())
    }
}

fn event_name(pid: u32) -> HSTRING {
    HSTRING::from(format!(r"Local\MorphSetupReady-{}", pid))
}
// Setup can observe this handle only while the verified candidate is alive.
pub struct Started(windows::Win32::Foundation::HANDLE);
impl Drop for Started {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(self.0);
        }
    }
}
pub fn supervised() -> bool {
    std::env::args_os().nth(1).is_some_and(|a| a == "--post-install")
}
pub fn mark_started() -> windows::core::Result<Started> {
    unsafe { windows::Win32::System::Threading::CreateEventW(None, true, true, &event_name(std::process::id())).map(Started) }
}
pub fn launch(plan: &Plan, previous: Option<Previous>) -> Done {
    use std::os::windows::fs::OpenOptionsExt;
    use windows::Win32::System::Threading::{OpenEventW, EVENT_MODIFY_STATE};
    let dir = plan.location();
    check_path(&dir)?;
    let file = dir.join("morph.exe");
    let expected = std::fs::read(exe()).map_err(wrong)?;
    let supervised = previous.is_some();
    let start = || -> windows::core::Result<std::process::Child> {
        if file.is_symlink() {
            return Err(wrong("Неверный путь программы"));
        }
        let mut lock = std::fs::OpenOptions::new().read(true).share_mode(1).open(&file).map_err(wrong)?;
        let mut data = Vec::new();
        (&mut lock).take(smooth_core::release::LARGEST + 1).read_to_end(&mut data).map_err(wrong)?;
        if data != expected {
            return Err(wrong("Файл программы изменился после установки."));
        }
        let mut cmd = Command::new(&file);
        if supervised {
            cmd.arg("--post-install");
        }
        cmd.spawn().map_err(wrong)
    };
    let launched = start();
    let Some(old) = previous else { return launched.map(|_| ()) };
    if let Ok(mut child) = launched {
        let key = event_name(child.id());
        for _ in 0..400 {
            if child.try_wait().map_err(wrong)?.is_some() {
                break;
            }
            if let Ok(event) = unsafe { OpenEventW(EVENT_MODIFY_STATE, false, &key) } {
                unsafe {
                    let _ = windows::Win32::Foundation::CloseHandle(event);
                }
                return old.finish(plan);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        if child.try_wait().map_err(wrong)?.is_none() {
            return Err(wrong("За 20 секунд запуск не подтверждён. Процесс работает. Исходная версия сохранена в прежней папке или в rollback."));
        }
    }
    old.restore(&file, &expected)?;
    Err(wrong(format!("Новая версия не запустилась. Восстановлена версия {}. Запустите Morph снова.", old.version)))
}

/// Ask the running copy to leave, and wait until its file is free.
fn stop(file: &Path) -> Done {
    if let Some(pid) = call(Call::Quit) {
        if !crate::guard::ended(pid, Duration::from_secs(5)) {
            return Err(wrong(tr("Morph is still running")));
        }
    }
    for _ in 0..60 {
        if !file.exists() || std::fs::OpenOptions::new().write(true).open(file).is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(wrong(tr("Morph is still running")))
}

/// After an update: *Installed apps* in Windows should show the version that is there now.
pub fn refresh() {
    let to = home().join("morph.exe");
    if exe() != to || util::reg_text(HKEY_CURRENT_USER, REMOVE, "DisplayVersion").is_none() {
        return;
    }
    let size = to.metadata().map(|m| m.len() / 1024).unwrap_or(0) as u32;
    let _ = util::reg_set_text(HKEY_CURRENT_USER, REMOVE, "DisplayVersion", env!("CARGO_PKG_VERSION"));
    let _ = util::reg_set_u32(HKEY_CURRENT_USER, REMOVE, "EstimatedSize", size);
}

/// Undo all of it. Settings and lists are deleted only when the user says so.
pub fn uninstall() -> Done {
    // The running desktop may still own the foreground when Apps invokes
    // --uninstall. Keep only the question above it until the user decides.
    let ask = |text: &str, kind| unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(APP), kind | MB_SETFOREGROUND | MB_TOPMOST) };
    if ask(tr("Remove Morph from this computer?"), MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) != IDYES {
        return Ok(());
    }
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? }
    let shared = exe() == common().join("morph.exe");
    let root = if shared { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER };
    let dir = registered(root).ok_or_else(|| wrong("Не найдена зарегистрированная установка Morph"))?;
    check_path(&dir)?;
    let to = dir.join("morph.exe");
    if exe() != to {
        return Err(wrong("Запустите удаление через список установленных приложений."));
    }
    if shared && !administrator() {
        return elevate("--uninstall");
    }
    if let Some(pid) = call(Call::Quit) {
        if !crate::guard::ended(pid, Duration::from_secs(8)) {
            return Err(wrong(tr("Morph is still running")));
        }
    }
    crate::desktop::restore();
    taskbar::restore();
    if taskbar::hidden() || crate::app::file("desktop-visible.flag").exists() {
        return Err(wrong("Восстановление Windows ещё не завершилось. Повторите --restore и удаление после запуска Проводника."));
    }
    let _ = std::fs::remove_file(crate::app::file("live-v4.flag"));
    if !shared && claude_ready() && claude_undo().is_ok() {
        // Both were only there to give the status line back.
        for f in [earlier_line(), before_us(&claude_settings())] {
            let _ = std::fs::remove_file(f);
        }
    }
    if !shared && util::reg_text(HKEY_CURRENT_USER, RUN, APP).is_some_and(|s| paths::points_to(&s, &to.to_string_lossy())) {
        set_autostart(false)?;
    }
    crate::desktop::restore();
    for file in [link(shared, true), link(shared, false)] {
        if file.is_absolute() && !file.is_symlink() && owned_link(&file, &to) {
            let _ = std::fs::remove_file(file);
        }
    }

    util::reg_delete_tree(root, REMOVE);
    // A folder chosen by a variable may hold more than our files.
    let ours = !shared && std::env::var_os("MORPH_HOME").is_none() && util::data_dir().exists();
    if ours && ask(tr("Delete your settings, notes and lists too?"), MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) == IDYES {
        let _ = std::fs::remove_dir_all(util::data_dir());
    }
    ask(tr("Morph has been removed."), MB_OK | MB_ICONINFORMATION);
    if exe() == to {
        // A running program cannot delete itself, so a command does it a moment later:
        // this one file, and its folder if nothing else is in it.
        let line = format!("/C ping -n 4 127.0.0.1 >nul & del /q \"{}\" & rmdir \"{}\"", to.display(), dir.display());
        Command::new("cmd.exe").raw_arg(line).current_dir(std::env::temp_dir()).creation_flags(CREATE_NO_WINDOW.0).spawn().map_err(wrong)?;
    } else {
        let _ = std::fs::remove_file(&to);
        let _ = std::fs::remove_dir(dir);
    }
    Ok(())
}

pub fn failed(e: &Error) {
    if supervised() || std::env::var_os("MORPH_TEST").is_some() {
        return eprintln!("{e}");
    }
    unsafe {
        MessageBoxW(None, &HSTRING::from(e.message()), w!("Morph"), MB_OK | MB_ICONERROR);
    }
}

// Claude Code tells its status line command how much of the limits is used. Being that command
// is the documented way to know, and needs no access to the user's account.

const FLAG: &str = "--morph-claude-statusline";

fn claude_settings() -> PathBuf {
    std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap_or_else(|| folder("USERPROFILE", ".claude")).join("settings.json")
}
/// How the settings of Claude Code were before Morph first changed them.
fn before_us(settings: &Path) -> PathBuf {
    settings.with_extension("json.before-morph")
}
/// The status line the user had before, which keeps working.
fn earlier_line() -> PathBuf {
    util::data_dir().join("claude-line.txt")
}
fn read_settings() -> Result<serde_json::Map<String, serde_json::Value>, String> {
    let p = claude_settings();
    match std::fs::read_to_string(&p) {
        Ok(t) if t.trim().is_empty() => Ok(Default::default()),
        Ok(t) => match serde_json::from_str(t.trim_start_matches('\u{feff}')) {
            Ok(serde_json::Value::Object(m)) => Ok(m),
            // Better not to touch a file we do not understand.
            _ => Err(format!("{}: {}", tr("This file cannot be read"), p.display())),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
        Err(e) => Err(e.to_string()),
    }
}
fn write_settings(m: serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
    let text = serde_json::to_string_pretty(&serde_json::Value::Object(m)).map_err(|e| e.to_string())?;
    write_atomic(&claude_settings(), (text + "\n").as_bytes()).map_err(|e| e.to_string())
}
fn line_of(m: &serde_json::Map<String, serde_json::Value>) -> Option<&str> {
    m.get("statusLine")?.get("command")?.as_str()
}
/// Connected, and to a copy of Morph that is still there: whoever moves or deletes it can connect again.
pub fn claude_ready() -> bool {
    read_settings().is_ok_and(|m| line_of(&m).is_some_and(|l| l.contains(FLAG) && copy(l).is_none_or(|p| p.is_file())))
}
/// Which copy of Morph a status line runs. `None` if that is not plain to see: whoever has put a command of their own around it knows better.
fn copy(line: &str) -> Option<&Path> {
    let before = line.split_once(FLAG)?.0.trim();
    let p = before.strip_prefix('"').and_then(|p| p.strip_suffix('"')).unwrap_or(before);
    (Path::new(p).is_absolute() && !p.contains('"') && p.matches(':').count() == 1).then_some(Path::new(p))
}
/// Called only when the user asks for it.
pub fn claude_setup() -> Result<(), String> {
    let mut m = read_settings()?;
    let p = claude_settings();
    if !p.parent().is_some_and(|d| d.is_dir()) {
        return Err(tr("Claude Code was not found on this computer").into());
    }
    match line_of(&m) {
        Some(c) if c.contains(FLAG) => {}
        Some(c) => write_atomic(&earlier_line(), c.as_bytes()).map_err(|e| e.to_string())?,
        None => {
            let _ = std::fs::remove_file(earlier_line());
        }
    }
    let copy = before_us(&p);
    if p.exists() && !copy.exists() {
        std::fs::copy(&p, &copy).map_err(|e| e.to_string())?;
    }
    // Runs in whatever shell Claude Code uses: forward slashes work in all of them.
    let path = util::short_path(&exe()).replace('\\', "/");
    let path = if path.contains(' ') { format!("\"{path}\"") } else { path };
    let mut line = m.get("statusLine").and_then(|l| l.as_object()).cloned().unwrap_or_default();
    line.insert("type".into(), "command".into());
    line.insert("command".into(), format!("{path} {FLAG}").into());
    m.insert("statusLine".into(), line.into());
    write_settings(m)
}
/// Give the user their own status line back, and forget what Claude Code told.
pub fn claude_undo() -> Result<(), String> {
    let _ = std::fs::remove_file(crate::jobs::claude_file());
    let mut m = read_settings()?;
    if !line_of(&m).is_some_and(|c| c.contains(FLAG)) {
        return Ok(());
    }
    match std::fs::read_to_string(earlier_line()) {
        Ok(c) => m["statusLine"]["command"] = c.into(),
        Err(_) => {
            m.shift_remove("statusLine");
        }
    }
    write_settings(m)
}

/// Windows would look in its own folder first and find the `bash` of its Linux subsystem there.
fn git_bash() -> Option<PathBuf> {
    let windows = std::env::var("SystemRoot").unwrap_or("C:\\Windows".into()).to_lowercase();
    let path = std::env::var_os("PATH")?;
    let told = std::env::var_os("CLAUDE_CODE_GIT_BASH_PATH").map(PathBuf::from);
    let found = std::env::split_paths(&path).filter(|d| {
        let d = d.to_string_lossy().to_lowercase();
        !d.starts_with(&windows) && !d.contains("windowsapps")
    });
    told.into_iter().chain(found.map(|d| d.join("bash.exe"))).find(|p| p.is_file())
}

/// The status line itself: remember the limits, then print what the user's own line prints.
pub fn claude_line() {
    let mut json = String::new();
    let _ = std::io::stdin().read_to_string(&mut json);
    let plan = smooth_core::usage::claude(&json, util::now());
    if plan.is_some() {
        let _ = write_atomic(&crate::jobs::claude_file(), json.as_bytes());
    }
    if let Ok(line) = std::fs::read_to_string(earlier_line()) {
        let bash = (std::env::var_os("MSYSTEM").is_some() || std::env::var_os("SHELL").is_some()).then(git_bash).flatten();
        let args = if bash.is_some() { &["-c"][..] } else { &["-NoProfile", "-Command"][..] };
        let mut c = Command::new(bash.unwrap_or("powershell.exe".into()));
        c.args(args).arg(line).stdin(Stdio::piped()).creation_flags(CREATE_NO_WINDOW.0);
        if let Ok(mut p) = c.spawn() {
            if let Some(mut i) = p.stdin.take() {
                let _ = i.write_all(json.as_bytes());
            }
            let _ = p.wait();
            return;
        }
    }
    let v: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
    let ai = smooth_core::config::Config::load(&crate::app::file("config.toml")).ai;
    let left = if ai.count == smooth_core::config::Count::Left { " left" } else { "" };
    let mut out = v.pointer("/model/display_name").and_then(|m| m.as_str()).unwrap_or("Claude").to_string();
    for w in plan.iter().flat_map(|p| &p.windows) {
        out += &format!(" · {} {:.0}%{left}", if w.length < 86400 { "5h" } else { "7d" }, ai.shown(w.used / 100.0) * 100.0);
    }
    println!("{out}");
}

#[cfg(test)]
mod tests {
    use super::copy;
    use std::path::Path;

    #[test]
    fn knows_which_copy_a_status_line_runs() {
        assert_eq!(copy("C:/Apps/morph.exe --morph-claude-statusline"), Some(Path::new("C:/Apps/morph.exe")));
        assert_eq!(copy("\"C:/My Apps/morph.exe\" --morph-claude-statusline"), Some(Path::new("C:/My Apps/morph.exe")));
        for own in [
            "bash -c 'C:/Apps/morph.exe --morph-claude-statusline | head -1'",
            "& \"C:/Apps/morph.exe\" --morph-claude-statusline",
            "C:/wrap.exe C:/Apps/morph.exe --morph-claude-statusline",
            "~/morph.exe --morph-claude-statusline",
            "ccusage statusline",
        ] {
            assert_eq!(copy(own), None, "{own}");
        }
    }
}
