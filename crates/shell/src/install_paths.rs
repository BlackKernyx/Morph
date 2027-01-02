//! Local, single-purpose install destinations. No I/O or environment expansion.
pub fn valid(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() < 4 || !b[0].is_ascii_alphabetic() || &b[1..3] != b":\\" || s.encode_utf16().count() > 202 {
        return false;
    }
    s[3..].split('\\').all(|part| {
        let name = part.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
        !part.is_empty()
            && !part.ends_with(['.', ' '])
            && !part.contains([':', '/', '%', '!', '"', '*', '?', '<', '>', '|'])
            && !part.chars().any(char::is_control)
            && !matches!(name.as_str(), "CON" | "NUL" | "PRN" | "AUX" | "CONIN$" | "CONOUT$")
            && !["COM", "LPT"].iter().any(|prefix| name.strip_prefix(prefix).is_some_and(|n| n.chars().count() == 1 && n.contains(['0', '1', '2', '3', '4', '5', '6', '7', '8', '9', '¹', '²', '³'])))
    })
}
pub fn destination(input: &str) -> String {
    let path = input.trim().trim_end_matches(['\\', '/']).replace('/', "\\");
    if path.is_empty() || path.rsplit('\\').next().is_some_and(|v| v.eq_ignore_ascii_case("Morph")) {
        path
    } else {
        format!("{path}\\Morph")
    }
}
pub fn inside(child: &str, parent: &str) -> bool {
    child.to_lowercase().strip_prefix(&parent.to_lowercase()).is_some_and(|rest| rest.is_empty() || rest.starts_with('\\'))
}
/// Redirect only the exact command Morph writes. Never enable a disabled entry.
pub fn points_to(command: &str, path: &str) -> bool {
    let q = command.trim();
    let v = q.strip_prefix('"').and_then(|v| v.strip_suffix('"')).unwrap_or(q);
    v.to_lowercase() == path.to_lowercase()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paths_and_spaces() {
        assert_eq!(destination(r"D:\Мои приложения\"), r"D:\Мои приложения\Morph");
        assert_eq!(destination("D:/My Apps/Morph"), r"D:\My Apps\Morph");
        assert!(valid(&destination(r"D:\Мои приложения\")));
        assert!(inside(r"D:\MORPH\Settings", r"d:\Morph"));
        assert!(!inside(r"D:\Morph2\Settings", r"d:\Morph"));
    }
    #[test]
    fn no_indirection_or_devices() {
        for bad in [
            r"\\share\foo",
            r"\\?\C:\Morph",
            r"C:\a\..\Morph",
            r"C:\test.\Morph",
            r"D:\X:alternate",
            r"D:\nul.txt",
            r"C:\COM1",
            r"C:\a\%TEMP%",
            r"C:\..\Morph",
            r"C:\a\Lpt4.py",
            r"C:\a \Morph",
            "C:relative",
            "",
        ] {
            assert!(!valid(&destination(bad)), "{bad}");
        }
    }
    #[test]
    fn redirects_only_known_invocation() {
        let old = r"C:\My Apps\Morph\morph.exe";
        assert!(points_to(&format!("\"{old}\""), old));
        assert!(!points_to(&format!("\"{old}\" --custom"), old));
        assert!(!points_to("other", old));
    }
}

pub fn version_line(bytes: &[u8], version: &str) -> bool {
    let line = format!("Morph {version}");
    !version.is_empty() && bytes.windows(line.len() + 1).any(|s| s.starts_with(line.as_bytes()) && matches!(s[line.len()], b'\n' | b'\r' | 0))
}
#[test]
fn complete_version() {
    assert!(version_line(b"Morph 0.3.0-alpha.11\n", "0.3.0-alpha.11"));
    assert!(!version_line(b"Morph 0.3.0-alpha.11\n", "0.3.0-alpha.1"));
}
