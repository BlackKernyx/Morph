//! The catalogue keeps references. Only explicit "Export with background"
//! includes sanitized pixels. Imported images stay in RAM until Save.
use super::*;
use smooth_core::{
    config::Rail,
    studio::{StylePack, Texture, PACK_LIMIT},
};
fn slot(id: &str) -> Option<PathBuf> {
    let hex = id.strip_prefix("@theme-")?;
    if hex.len() != 32 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(crate::app::file(&format!("texture-{hex}.json")))
}
pub(in crate::desktop) fn cached(id: &str) -> Option<Texture> {
    let path = slot(id)?;
    let mut data = vec![];
    std::fs::File::open(path).ok()?.take(PACK_LIMIT as u64 + 1).read_to_end(&mut data).ok()?;
    Texture::read(&data)
}
impl Editor {
    pub(super) fn persist_images(&mut self) -> std::io::Result<()> {
        use std::io::{Error, ErrorKind};
        for key in self.imports.keys().cloned().collect::<Vec<_>>() {
            if !self.d.modes.iter().any(|m| m.texture == key) && !self.d.textures.values().any(|p| *p == key) {
                continue;
            }
            let data = self.imports[&key].encode().ok_or(Error::from(ErrorKind::InvalidData))?;
            let path = slot(&key).ok_or(Error::from(ErrorKind::InvalidInput))?;
            let mut f = std::fs::File::create_new(&path)?;
            if let Err(err) = f.write_all(&data).and_then(|_| f.sync_all()) {
                drop(f);
                let _ = std::fs::remove_file(&path); // Only our own incomplete create_new file.
                return Err(err);
            }
            self.imports.remove(&key);
        }
        Ok(())
    }
    pub(super) fn apply_faces(&mut self, faces: [Rail; 2]) {
        if faces.iter().all(|f| f.valid()) {
            let mut bar = self.active_bar();
            bar.faces = faces;
            self.d.current().bar = Some(bar);
        }
    }
    pub(super) fn import_style(&mut self, path: PathBuf) -> &'static str {
        let mut buf = vec![];
        if path.extension().is_none_or(|s| !s.eq_ignore_ascii_case("json")) || std::fs::File::open(path).and_then(|f| f.take(PACK_LIMIT as u64 + 1).read_to_end(&mut buf)).is_err() {
            return "Не удалось прочитать файл темы JSON";
        }
        let current = self.theme();
        if let Some(v) = StyleFile::read(&buf) {
            self.set_theme(v.appearance_on(current));
        } else if let Some(pack) = StylePack::read(&buf) {
            let mut token = None;
            if let Some(tx) = pack.background {
                if self.imports.len() >= 8 {
                    return "Сохраните или отмените черновик перед следующим импортом";
                }
                let key = format!("@theme-{:032x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos());
                if self.imports.contains_key(&key) || slot(&key).is_none_or(|p| p.exists()) {
                    return "Повторите импорт";
                }
                let (w, h, pixels) = tx.bgra();
                self.pictures.insert(key.clone(), Some(Bitmap::new(w, h, pixels)));
                self.imports.insert(key.clone(), tx);
                token = Some(key);
            }
            self.set_theme(pack.theme.appearance_on(current));
            self.apply_faces(pack.panels);
            if let Some(key) = token {
                self.d.current().texture = key;
            }
        } else {
            return "Повреждённая тема или неподдерживаемый формат";
        }
        self.palette.expanded = false;
        "Предпросмотр · сохраните или отмените"
    }
    pub(super) fn export_style(&self, path: PathBuf, photo: bool) -> &'static str {
        let tx = if photo {
            let key = &self.mode().texture;
            let img = self.imports.get(key).cloned().or_else(|| cached(key)).or_else(|| {
                let p = smooth_platform::image::local_preview(key)?;
                Texture::new(p.w, p.h, &p.bgra)
            });
            if img.is_none() {
                return "Локальный фон недоступен";
            }
            img
        } else {
            None
        };
        let t = self.theme().appearance_on(Theme::from_cfg(&smooth_core::config::Config::default().search));
        if path.extension().is_none_or(|e| !e.eq_ignore_ascii_case("json")) {
            return "Нужно имя с расширением .json";
        }
        let Some(buf) = StylePack::encode(t, self.active_bar().faces, tx) else { return "Проверьте параметры темы" };
        let Ok(mut f) = std::fs::File::create_new(&path) else { return "Укажите новое имя. Существующий файл сохранён" };
        if f.write_all(&buf).and_then(|_| f.sync_all()).is_err() {
            return "Ошибка записи. Файл не готов";
        }
        if photo {
            "Тема с изображением экспортирована"
        } else {
            "Стиль экспортирован без изображений"
        }
    }
}
