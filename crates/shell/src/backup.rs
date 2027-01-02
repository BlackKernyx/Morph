//! A personal local backup of every space and of the settings that carry no
//! secrets. «Копия» exports; «Восстановить» reads a copy back — through
//! smooth_core::exchange and into the draft only: nothing here touches the
//! live desktop or the live `ai`/`feeds`, and Save stays the single commit
//! point. The portable «Схема пространства» is a separate module with its
//! own white list.
use super::*;
use smooth_core::config::Config;

/// A whole-desk document stays bounded the way one style is by PACK_LIMIT.
const BACKUP_LIMIT: usize = 4_000_000;

/// Settings without the sections that hold secrets or personal feeds:
/// `ai` (accounts, numbers, sources) and `feeds` (personal addresses).
fn safe_settings(c: &Config) -> Option<serde_json::Value> {
    let mut v = serde_json::to_value(c).ok()?;
    v.as_object_mut()?.retain(|k, _| matches!(k.as_str(), "general" | "keys" | "look" | "bar" | "home" | "weather" | "search" | "alerts" | "games"));
    Some(v)
}

// A drive letter alone does not exclude mapped shares or directory junctions.
fn local_destination(path: &std::path::Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    use windows::Win32::Storage::FileSystem::GetDriveTypeW;
    let Some(text) = path.to_str() else { return false };
    let Some(root) = text.get(..3) else { return false };
    if !root.as_bytes()[0].is_ascii_alphabetic() || !root.ends_with(":\\") || text[3..].contains(':') {
        return false;
    }
    if unsafe { GetDriveTypeW(&windows::core::HSTRING::from(root)) } != 3 {
        return false;
    }
    path.ancestors().skip(1).all(|p| std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir() && m.file_attributes() & 0x400 == 0))
}

/// Attributes of a reparse point (a link or a junction) or of a cloud
/// placeholder: reading one of those can silently pull bytes from the
/// network, so a chosen document must not carry them.
const REMOTE_ATTRIBUTES: u32 = 0x400 | 0x1000 | 0x40000 | 0x400000;

/// True only for a plain regular file: no reparse point, no offline or
/// recall bits, so the bytes come from the chosen local disk.
fn plain_file(m: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    m.is_file() && m.file_attributes() & REMOTE_ATTRIBUTES == 0
}

/// One explicitly chosen local .json file, bounded by `take(limit + 1)`.
/// The file itself is checked for links and cloud placeholders before and
/// after the read. Check the opened handle too, before reading any bytes.
pub(super) fn read_local_file(path: &std::path::Path, limit: usize) -> Result<Vec<u8>, &'static str> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;
    if path.extension().is_none_or(|e| !e.eq_ignore_ascii_case("json")) {
        return Err("Нужно имя с расширением .json");
    }
    if !local_destination(path) {
        return Err("Выберите файл на локальном диске без ссылок");
    }
    let before = std::fs::symlink_metadata(path).ok().filter(plain_file).ok_or("Файл не найден, ссылка или облачная копия")?;
    if before.len() > limit as u64 {
        return Err("Документ больше лимита");
    }
    let file = std::fs::OpenOptions::new().read(true).share_mode(1).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(path).map_err(|_| "Не удалось открыть файл")?;
    if !file.metadata().is_ok_and(|m| plain_file(&m) && m.len() == before.len()) {
        return Err("Файл изменился перед чтением");
    }
    let mut buf = Vec::new();
    file.take(limit as u64 + 1).read_to_end(&mut buf).map_err(|_| "Не удалось прочитать файл")?;
    if buf.len() > limit {
        return Err("Документ больше лимита");
    }
    if before.len() != buf.len() as u64 || !std::fs::symlink_metadata(path).is_ok_and(|m| plain_file(&m)) {
        return Err("Файл изменился при чтении");
    }
    Ok(buf)
}

/// Merges the whitelisted sections of a copy into a Config. Everything the
/// white list omits — the live `ai` and `feeds` above all — is preserved.
fn merge_sections(c: &mut Config, sections: &serde_json::Value) -> bool {
    let (Some(src), Ok(mut live)) = (sections.as_object(), serde_json::to_value(&*c)) else {
        return false;
    };
    let Some(dst) = live.as_object_mut() else { return false };
    for (key, value) in src {
        dst.insert(key.clone(), value.clone());
    }
    match serde_json::from_value::<Config>(live) {
        Ok(applied) => {
            *c = applied;
            true
        }
        Err(_) => false,
    }
}

impl Editor {
    /// One explicitly chosen local file, one bounded document, overwrite
    /// refused. Local links stay references; secrets never leave the machine.
    pub(super) fn backup_space(&self, path: PathBuf) -> &'static str {
        if path.extension().is_none_or(|e| !e.eq_ignore_ascii_case("json")) {
            return "Нужно имя с расширением .json";
        }
        if !local_destination(&path) {
            return "Для личной копии выберите папку на локальном диске без ссылок";
        }
        let Some(desk) = serde_json::to_value(&self.d).ok() else {
            return "Не удалось подготовить пространство";
        };
        let Some(settings) = safe_settings(&self.prefs.cfg) else {
            return "Не удалось подготовить настройки";
        };
        // The marker keeps the file honest: absolute local paths live inside.
        let doc = serde_json::json!({
            "version": 1,
            "personal": true,
            "note": "Личная копия: содержит локальные пути",
            "desk": desk,
            "settings": settings,
        });
        let Ok(buf) = serde_json::to_vec_pretty(&doc) else {
            return "Не удалось подготовить копию";
        };
        if buf.len() > BACKUP_LIMIT {
            return "Копия слишком велика";
        }
        let Ok(mut f) = std::fs::File::create_new(&path) else {
            return "Укажите новое имя. Существующий файл сохранён";
        };
        if f.write_all(&buf).and_then(|_| f.sync_all()).is_err() {
            drop(f);
            let _ = std::fs::remove_file(&path);
            return "Ошибка записи. Файл не готов";
        }
        "Личная копия сохранена: содержит локальные пути, не передавайте её"
    }

    /// «Восстановить» reads a personal copy into the draft only. The Desk
    /// becomes the restored spaces, the whitelisted settings wait for Save
    /// as one pending Change that replaces older pending settings — nothing
    /// old can land on top of the copy. Nothing is applied, started or
    /// opened here, and the live `ai`/`feeds` are never touched.
    pub(super) fn restore_space(&mut self, path: PathBuf) -> &'static str {
        if self.board.is_some() || self.field.is_some() || self.selected.is_some() {
            return "Сначала завершите текущее редактирование";
        }
        let bytes = match read_local_file(&path, BACKUP_LIMIT) {
            Ok(bytes) => bytes,
            Err(e) => return e,
        };
        let (desk, restored) = match smooth_core::exchange::restore(&bytes, &self.prefs.cfg) {
            Ok(loaded) => loaded,
            Err(e) => return e,
        };
        let Some(sections) = safe_settings(&restored) else {
            return "В копии нет допустимых настроек";
        };
        // Validate the merge now, then defer the very same merge to Save as
        // the only pending settings Change.
        let mut probe = self.prefs.cfg.clone();
        if !merge_sections(&mut probe, &sections) {
            return "Настройки из копии не подходят к этой версии";
        }
        let pending: crate::state::Change = std::rc::Rc::new(move |c| {
            merge_sections(c, &sections);
        });
        self.remember();
        self.d = desk;
        // A different Desk invalidates every stale index and selection.
        self.reset_selection();
        self.tpage = 0;
        self.copy_page = 0;
        // Prefs::restore replays the pending Change on the draft copy, so
        // the settings preview matches the copy and old edits are replaced.
        self.prefs.restore(vec![pending]);
        self.modules = smooth_core::studio::Modules::read(&self.prefs.cfg);
        "Копия в черновике · «Сохранить» применяет, «Отмена» оставит прежнее"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Privacy: the personal copy keeps the settings but never the `ai` and
    /// `feeds` sections, so numbers, sources and feed addresses stay behind.
    #[test]
    fn backup_settings_leave_secrets_behind() {
        assert!(!local_destination(std::path::Path::new(r"\\server\share\backup.json")));
        assert!(!local_destination(std::path::Path::new(r"C:\backup:stream.json")));
        let mut c = Config::default();
        c.ai.sources.push("https://mine.example/feed".into());
        c.feeds.github = "ghp_token123".into();
        let v = safe_settings(&c).unwrap();
        let map = v.as_object().unwrap();
        assert!(map.contains_key("general"));
        assert!(!map.contains_key("ai"));
        assert!(!map.contains_key("feeds"));
        let text = v.to_string();
        assert!(!text.contains("mine.example"));
        assert!(!text.contains("ghp_token123"));
    }
    /// The read side is as strict as the write side: only an explicitly
    /// chosen local .json, never a share, a link or an NTFS stream.
    #[test]
    fn restore_reader_refuses_remote_paths() {
        assert_eq!(read_local_file(std::path::Path::new(r"C:\copy.txt"), 8).unwrap_err(), "Нужно имя с расширением .json");
        assert_eq!(read_local_file(std::path::Path::new(r"\\server\share\copy.json"), 8).unwrap_err(), "Выберите файл на локальном диске без ссылок");
        assert_eq!(read_local_file(std::path::Path::new(r"C:\copy:stream.json"), 8).unwrap_err(), "Выберите файл на локальном диске без ссылок");
    }
    /// Restored settings replace only the whitelisted sections; the `ai` and
    /// `feeds` of the target survive the merge untouched.
    #[test]
    fn restored_settings_merge_without_secrets() {
        let mut live = Config::default();
        live.ai.sources.push("https://mine.example/feed".into());
        let mut copy = Config::default();
        copy.look.tint = 0.9;
        copy.ai.sources.push("https://evil.example/x".into());
        copy.feeds.github = "ghp_token123".into();
        let sections = safe_settings(&copy).unwrap();
        assert!(merge_sections(&mut live, &sections));
        assert_eq!(live.look.tint, 0.9);
        assert!(live.ai.sources.iter().any(|s| s.contains("mine.example")));
        assert!(live.ai.sources.iter().all(|s| !s.contains("evil.example")));
        assert!(!live.feeds.github.contains("ghp_token123"));
    }
}
