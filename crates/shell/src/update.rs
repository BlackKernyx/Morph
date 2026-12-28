//! Opt-in checks. Stage a verified installer for manual launch only.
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
    thread("update", move || link.send(Msg::Updated(stage(&link, &r, consent))));
}
fn stage(link: &Link, r: &Release, consent: bool) -> Result<PathBuf, String> {
    if !consent {
        return Err("Cancelled".into());
    }
    let manifest = web::fetch(&r.manifest, 65536, |_| {}).map_err(|e| e.message())?;
    let manifest = std::str::from_utf8(&manifest).map_err(|e| e.to_string())?;
    let mut told = 0;
    let b = web::fetch(&r.url, LARGEST as usize, |n| {
        let pct = (n as u64 * 100 / r.size.max(1)).min(100);
        if pct >= told + 2 {
            told = pct;
            link.send(Msg::Fetched(pct as f32 / 100.0));
        }
    })
    .map_err(|e| e.message())?;
    if !r.verified(manifest, b.len() as u64, &sha256(&b), consent) {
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
