//! New versions: what GitHub says about the newest one, and what is remembered from one run to the next.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;

/// Where releases come from.
pub const REPO: &str = "BlackKernyx/Morph";
/// The file of a release that is the program.
const FILE: &str = "Morph-Setup.exe";
/// Nothing this program has a reason to be bigger than.
pub const LARGEST: u64 = 64 << 20;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub semver::Version);
impl Version {
    pub fn parse(s: &str) -> Option<Self> {
        let mut v = semver::Version::parse(s.strip_prefix('v').unwrap_or(s)).ok()?;
        v.build = semver::BuildMetadata::EMPTY;
        Some(Self(v))
    }
    pub fn own() -> Self {
        let manifest = include_str!("../../shell/Cargo.toml");
        Self::parse(manifest.lines().find_map(|line| line.strip_prefix("version = ")).unwrap().trim_matches('"')).unwrap()
    }
}
impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        self.0.fmt(f)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Note {
    Head(String),
    Item(String),
    Text(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: Version,
    pub notes: Vec<Note>,
    /// Fixed release URLs for installer and checksums.
    pub url: String,
    pub manifest: String,
    pub size: u64,
    /// SHA-256 in small hexadecimal letters.
    pub sum: String,
    pub page: String,
}

pub fn latest(json: &str, preview: bool) -> Option<Option<Release>> {
    let rows: Value = serde_json::from_str(json).ok()?;
    Some(rows.as_array()?.iter().filter_map(|v| parse(v, preview)).filter(|r| r.version > Version::own()).max_by(|a, b| a.version.cmp(&b.version)))
}
impl Release {
    pub fn verified(&self, manifest: &str, size: u64, hash: &str, consent: bool) -> bool {
        consent && self.accepts_manifest(manifest) && size == self.size && self.sum == hash
    }
    /// Validate the release and all manifest rows before downloading the installer.
    /// Exactly one canonical installer row must agree with GitHub's asset digest.
    pub fn accepts_manifest(&self, manifest: &str) -> bool {
        if self.version <= Version::own() || !(1..=LARGEST).contains(&self.size) || manifest.len() > 65536 {
            return false;
        }
        let mut found = false;
        for row in manifest.strip_prefix('\u{feff}').unwrap_or(manifest).lines().filter(|s| !s.is_empty()) {
            let Some((sum, name)) = row.split_once("  ") else { return false };
            if sum.len() != 64 || !sum.bytes().all(|b| b.is_ascii_hexdigit()) || name.is_empty() || name.trim() != name || name.contains(['/', '\\', '\0']) {
                return false;
            }
            if name.eq_ignore_ascii_case(FILE) {
                if found || name != FILE || !sum.eq_ignore_ascii_case(&self.sum) {
                    return false;
                }
                found = true;
            }
        }
        found
    }
}
/// Fast rejection of accidental HTML/error bodies, other architectures and
/// truncated headers. This is not signature verification.
pub fn x64_setup(bytes: &[u8]) -> bool {
    if !bytes.starts_with(b"MZ") || bytes.len() < 64 || bytes.len() as u64 > LARGEST {
        return false;
    }
    let offset = u32::from_le_bytes(bytes[60..64].try_into().unwrap()) as usize;
    offset >= 64 && bytes.get(offset..).is_some_and(|coff| coff.len() >= 26 && coff.starts_with(b"PE\0\0\x64\x86") && coff[24..26] == [0x0b, 0x02])
}
fn parse(v: &Value, preview: bool) -> Option<Release> {
    let tag = v["tag_name"].as_str()?;
    let version = Version::parse(tag)?;
    if tag != format!("v{version}") || v["draft"].as_bool()? || (!preview && (v["prerelease"].as_bool()? || !version.0.pre.is_empty())) {
        return None;
    }
    let base = format!("https://github.com/{REPO}/releases/download/{tag}");
    let assets = v["assets"].as_array()?;
    let asset = |name: &str| {
        let mut rows = assets.iter().filter(|a| a["name"] == name);
        let row = rows.next()?;
        (rows.next().is_none() && row["browser_download_url"] == format!("{base}/{name}")).then_some(row)
    };
    let manifest = ["SHA256SUMS.txt", "SHA256SUMS"].into_iter().find(|name| asset(name).is_some())?;
    let file = asset(FILE)?;
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let digest = text(file, "digest").to_lowercase();
    let r = Release {
        version,
        notes: notes(&text(v, "body")),
        url: text(file, "browser_download_url"),
        manifest: format!("{base}/{manifest}"),
        size: file.get("size")?.as_u64()?,
        sum: digest.strip_prefix("sha256:")?.into(),
        page: text(v, "html_url"),
    };
    let ours = r.page == format!("https://github.com/{REPO}/releases/tag/{tag}");
    let whole = r.sum.len() == 64 && r.sum.bytes().all(|b| b.is_ascii_hexdigit()) && (1..=LARGEST).contains(&r.size);
    (ours && whole).then_some(r)
}

/// The Markdown of a release as plain lines.
fn notes(md: &str) -> Vec<Note> {
    let mut v: Vec<Note> = vec![];
    // Whether the next line still belongs to the last one.
    let mut on = false;
    for l in md.lines().map(str::trim) {
        if l.is_empty() || l.starts_with("<!--") {
            on = false;
        } else if l.starts_with('#') {
            v.push(Note::Head(plain(l.trim_start_matches('#'))));
            on = false;
        } else if let Some(t) = l.strip_prefix("- ").or(l.strip_prefix("* ")) {
            v.push(Note::Item(plain(t)));
            on = true;
        } else if let (true, Some(Note::Item(t) | Note::Text(t))) = (on, v.last_mut()) {
            *t = format!("{t} {}", plain(l));
        } else {
            v.push(Note::Text(plain(l)));
            on = true;
        }
    }
    v.retain(|n| !matches!(n, Note::Head(t) | Note::Item(t) | Note::Text(t) if t.is_empty()));
    v.truncate(60);
    v
}
/// Without the signs that make words bold, and with links reduced to their words.
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(a) = rest.find('[') {
        let Some((b, c)) = rest[a..].find("](").and_then(|b| Some((a + b, a + b + rest[a + b..].find(')')?))) else { break };
        out += &rest[..a];
        out += &rest[a + 1..b];
        rest = &rest[c + 1..];
    }
    out += rest;
    out.replace("**", "").replace('`', "").trim().chars().take(400).collect()
}

/// Kept in `update.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    /// The version that ran last.
    pub ran: String,
    /// The newest one the user was told about.
    pub told: String,
    /// One that did not start and was taken back.
    pub failed: String,
}
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    Updated,
    Failed(String),
}
impl Memory {
    /// Called once at every start: is there something to say about the version now running?
    pub fn begin(&mut self, own: Version) -> Option<News> {
        let was = Version::parse(&std::mem::replace(&mut self.ran, own.to_string()));
        match std::mem::take(&mut self.failed) {
            f if !f.is_empty() => Some(News::Failed(f)),
            _ => was.filter(|w| *w < own).map(|_| News::Updated),
        }
    }
    /// Whether this version is still news. It is only once.
    pub fn tell(&mut self, v: Version) -> bool {
        let new = Version::parse(&self.told).is_none_or(|t| t < v);
        if new {
            self.told = v.to_string();
        }
        new
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(change: impl Fn(&mut Value)) -> Option<Release> {
        let mut v = serde_json::json!({
            "tag_name": "v0.3.1", "draft": false, "prerelease": false, "html_url": "https://github.com/BlackKernyx/Morph/releases/tag/v0.3.1",
            "body": "## New\r\n\r\n- **Updates** from the [program](https://x.y/z) itself,\r\n  with `notes`\r\n* Second\r\n\r\nThanks!\r\n",
            "assets": [{
                "name": "Morph-Setup.exe", "size": 3000000, "digest": "sha256:BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD",
                "url": "https://api.github.com/repos/BlackKernyx/Morph/releases/assets/1",
                "browser_download_url": "https://github.com/BlackKernyx/Morph/releases/download/v0.3.1/Morph-Setup.exe",
            },{"name":"SHA256SUMS","browser_download_url":"https://github.com/BlackKernyx/Morph/releases/download/v0.3.1/SHA256SUMS"}],
        });
        change(&mut v);
        parse(&v, false)
    }

    #[test]
    fn manifests() {
        let actual = answer(|v| {
            let a = &mut v["assets"][1];
            a["name"] = "SHA256SUMS.txt".into();
            a["browser_download_url"] = format!("{}.txt", a["browser_download_url"].as_str().unwrap()).into();
        })
        .unwrap();
        assert!(actual.manifest.ends_with("/SHA256SUMS.txt"));
        assert!(answer(|v| v["assets"][1]["browser_download_url"] = "https://example.org/SHA256SUMS".into()).is_none());
        assert!(Version::parse("0.2.0-rc.2") < Some(Version::own()));
    }
    #[test]
    fn checks() {
        let r = answer(|_| {}).unwrap();
        let m = format!("{}  Morph-Setup.exe", r.sum);
        assert!(r.verified(&m, r.size, &r.sum, true));
        assert!(!r.verified(&m, r.size, &r.sum, false));
        assert!(!r.verified(&m, r.size, "wrong", true));
        assert!(!r.verified("invalid", r.size, &r.sum, true));
        assert!(!r.verified(&format!("{m}\n{m}"), r.size, &r.sum, true));
        assert!(Version::parse("0.2.0-rc.10") > Version::parse("0.2.0-rc.2"));
        assert!(Version::parse("0.3.1") > Some(Version::own()));
        assert!(Version::parse("0.3.0-alpha.16") < Some(Version::own()));
        assert_eq!(Version::parse("1.0.0+x"), Version::parse("1.0.0"));
    }
    #[test]
    fn rejects_ambiguous_or_truncated_setup() {
        let r = answer(|_| {}).unwrap();
        let valid = format!("{}  Morph-Setup.exe", r.sum);
        assert!(r.accepts_manifest(&format!("\u{feff}{valid}\r\n{}  Morph-Portable.zip\r\n", r.sum)));
        assert!(!r.accepts_manifest(&format!("{valid}\ninvalid")));
        assert!(!r.accepts_manifest(&format!("{valid}\n{}  morph-setup.exe", r.sum)));
        assert!(!r.accepts_manifest(&format!("{valid}\n{}  ../Morph-Setup.exe", r.sum)));
        assert!(!r.verified(&valid, r.size - 1, &r.sum, true));
        assert!(answer(|v| {
            let other = v["assets"][0].clone();
            v["assets"].as_array_mut().unwrap().push(other)
        })
        .is_none());
        let mut bytes = [0u8; 160];
        assert!(!x64_setup(b"<html>"));
        bytes[..2].copy_from_slice(b"MZ");
        bytes[60] = 80;
        bytes[80..86].copy_from_slice(b"PE\0\0\x64\x86");
        bytes[104..106].copy_from_slice(&[0x0b, 0x02]);
        assert!(x64_setup(&bytes));
        assert!(!x64_setup(&bytes[..105]));
        bytes[84] = 0;
        assert!(!x64_setup(&bytes));
        bytes[60..64].fill(255);
        assert!(!x64_setup(&bytes));
    }
    #[test]
    fn channels() {
        let _ = answer(|v| {
            let stable = format!("[{v}]");
            assert_eq!(latest(&stable.replace("v0.3.1", "v0.3.0"), false), Some(None));
            let data = stable.replace("v0.3.1", "v0.3.1-rc.2");
            assert_eq!(latest(&data, false), Some(None));
            assert!(latest(&data, true).unwrap().is_some());
            assert_eq!(latest(&data.replace("v0.3", "v0.1"), true), Some(None));
        });
    }
    #[test]
    fn versions() {
        let v = |s| Version::parse(s);
        assert_eq!(v("v0.2.10"), Some(Version::parse("0.2.10").unwrap()));
        assert!(v("0.2.10") > v("0.2.9") && v("1.0.0") > v("0.99.99"));
        for bad in ["", "v", "1.2", "1.2.3.4", "0.3.0-01", "1.+2.3", "1.2.99999999999999999999999999"] {
            assert_eq!(v(bad), None, "{bad}");
        }
        assert_eq!(Version::own().to_string(), "0.3.0");
        assert!(v("0.3.0-alpha.14.1") > v("0.3.0-alpha.14"));
    }
    #[test]
    fn a_release() {
        let r = answer(|_| {}).unwrap();
        assert_eq!((r.version, r.size), (Version::parse("0.3.1").unwrap(), 3_000_000));
        assert!(r.sum.starts_with("ba7816bf"));
        assert_eq!(r.notes, [Note::Head("New".into()), Note::Item("Updates from the program itself, with notes".into()), Note::Item("Second".into()), Note::Text("Thanks!".into())]);
    }
    /// Whatever cannot be checked, or comes from somewhere else, is not offered.
    #[test]
    fn not_a_release() {
        assert_eq!(answer(|v| v["prerelease"] = true.into()), None);
        assert_eq!(answer(|v| v["assets"][0]["name"] = "smooth-arm64.exe".into()), None);
        assert_eq!(answer(|v| v["assets"][0]["digest"] = Value::Null), None);
        assert_eq!(answer(|v| v["assets"][0]["digest"] = "sha256:12".into()), None);
        assert_eq!(answer(|v| v["assets"][0]["size"] = (1u64 << 40).into()), None);
        assert_eq!(answer(|v| v["assets"][0]["browser_download_url"] = "https://github.com/BlackKernyx/Morph-shell/releases/download/v0.3.1/Morph-Setup.exe".into()), None);
        assert_eq!(answer(|v| v["assets"][0]["browser_download_url"] = "http://github.com/BlackKernyx/Morph/releases/download/v0.3.1/Morph-Setup.exe".into()), None);
        assert_eq!(latest(r#"{"message": "Not Found"}"#, false), None);
    }
    #[test]
    fn told_once() {
        let mut m = Memory::default();
        assert!(m.tell(Version::parse("0.3.0").unwrap()) && !m.tell(Version::parse("0.3.0").unwrap()) && !m.tell(Version::parse("0.2.9").unwrap()) && m.tell(Version::parse("0.3.1").unwrap()));
    }
    #[test]
    fn after_an_update() {
        let mut m = Memory::default();
        // The very first start is no update.
        assert_eq!(m.begin(Version::parse("0.2.0").unwrap()), None);
        assert_eq!(m.begin(Version::parse("0.3.0").unwrap()), Some(News::Updated));
        assert_eq!(m.begin(Version::parse("0.3.0").unwrap()), None);
        // Back to an old one by hand.
        assert_eq!(m.begin(Version::parse("0.2.0").unwrap()), None);
        m.failed = "0.3.1".into();
        assert_eq!(m.begin(Version::parse("0.2.0").unwrap()), Some(News::Failed("0.3.1".into())));
        assert_eq!(m.begin(Version::parse("0.2.0").unwrap()), None);
    }
}
