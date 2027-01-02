//! Opt-in checks. Staging and launch are separate consent steps.
use crate::jobs::{Link, Msg};
use smooth_core::release::{self, Release, LARGEST, REPO};
use smooth_platform::{
    util::{sha256, thread},
    web,
};
use std::path::PathBuf;
/// What came of looking for a new version.
pub enum Answer {
    Newest(Release),
    /// There is no release, or none this program could use.
    Nothing,
    Silence,
}

/// What is remembered between two runs.
pub fn memory_file() -> PathBuf {
    crate::app::file("update.json")
}

pub fn look(link: &Link, preview: bool) {
    let link = link.clone();
    thread("update", move || {
        let result = web::get(&format!("https://api.github.com/repos/{REPO}/releases?per_page=30")).ok().and_then(|s| release::latest(&s, preview));
        link.send(Msg::Release(
            preview,
            match result {
                Some(Some(r)) => Answer::Newest(r),
                Some(None) => Answer::Nothing,
                None => Answer::Silence,
            },
        ));
    });
}
pub fn fetch(link: &Link, r: Release, consent: bool) {
    let link = link.clone();
    thread("update", move || link.send(Msg::Updated(stage(&link, &r, consent).map(|p| (p, r)))));
}
fn stage(link: &Link, r: &Release, consent: bool) -> Result<PathBuf, String> {
    if !consent {
        return Err("Cancelled".into());
    }
    let manifest = web::fetch(&r.manifest, 65536, |_| {}).map_err(|e| e.message())?;
    let manifest = std::str::from_utf8(&manifest).map_err(|e| e.to_string())?;
    if !r.accepts_manifest(manifest) {
        return Err("Контрольная сумма установщика не совпадает с данными GitHub.".into());
    }
    let mut told = 0;
    let b = web::fetch(&r.url, r.size as usize, |n| {
        let pct = (n as u64 * 100 / r.size.max(1)).min(100);
        if pct >= told + 2 {
            told = pct;
            link.send(Msg::Fetched(pct as f32 / 100.0));
        }
    })
    .map_err(|e| e.message())?;
    if !release::x64_setup(&b) || !r.verified(manifest, b.len() as u64, &sha256(&b), consent) {
        return Err("SHA-256 / SHA256SUMS mismatch".into());
    }
    let dir = crate::app::file(&format!("Update-{}-{}", r.version, smooth_platform::util::now()));
    if !dir.is_absolute() {
        return Err("Invalid update path".into());
    }
    std::fs::create_dir(&dir).map_err(|e| e.to_string())?;
    use std::io::Write;
    let part = dir.join("setup.part");
    let mut f = std::fs::File::create_new(&part).map_err(|e| e.to_string())?;
    f.write_all(&b).and_then(|_| f.sync_all()).map_err(|e| e.to_string())?;
    drop(f);
    std::fs::rename(part, dir.join("Morph-Setup.exe")).map_err(|e| e.to_string())?;
    Ok(dir)
}

/// Re-read the saved payload under a read-only sharing lock before starting Setup.
/// Never ask the existing shell to quit here. Setup coordinates the handover.
pub fn launch(dir: &std::path::Path, r: &Release) -> Result<(), String> {
    use std::{io::Read, os::windows::fs::OpenOptionsExt};
    let path = dir.join("Morph-Setup.exe");
    if !path.is_absolute() || dir.parent() != Some(smooth_platform::util::data_dir().as_path()) || r.version <= release::Version::own() {
        return Err("Invalid update".into());
    }
    use std::os::windows::fs::MetadataExt;
    for p in [dir, path.as_path()] {
        if std::fs::symlink_metadata(p).map_err(|e| e.to_string())?.file_attributes() & 0x400 != 0 {
            return Err("Путь обновления перенаправлен".into());
        }
    }
    let mut file = std::fs::OpenOptions::new().read(true).share_mode(1).open(&path).map_err(|e| e.to_string())?;
    let mut data = Vec::new();
    (&mut file).take(LARGEST + 1).read_to_end(&mut data).map_err(|e| e.to_string())?;
    if data.len() as u64 != r.size || !release::x64_setup(&data) || sha256(&data) != r.sum {
        return Err("SHA-256 mismatch".into());
    }
    std::process::Command::new(&path).arg("--install").spawn().map_err(|e| e.to_string())?;
    drop(file);
    Ok(())
}
