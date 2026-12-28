pub fn remember(ids: &mut Vec<String>, id: String) {
    ids.retain(|x| *x != id);
    ids.insert(0, id);
    ids.truncate(6);
}
#[cfg(windows)]
pub fn layout() -> String {
    use windows::Win32::UI::{Input::KeyboardAndMouse::GetKeyboardLayout, WindowsAndMessaging::*};
    unsafe {
        let tid = GetWindowThreadProcessId(GetForegroundWindow(), None);
        if tid == 0 {
            return "—".into();
        }
        language(GetKeyboardLayout(tid).0 as usize)
    }
}
fn language(id: usize) -> String {
    match id & 1023 {
        25 => "РУС".into(),
        9 => "ENG".into(),
        34 => "УКР".into(),
        0 => "—".into(),
        n => format!("{n:03X}"),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limited() {
        let mut v = vec![];
        for n in 0..10 {
            remember(&mut v, n.to_string())
        }
        remember(&mut v, "7".into());
        assert_eq!(v, ["7", "9", "8", "6", "5", "4"])
    }
    #[test]
    fn layouts() {
        assert_eq!(language(0x04190419), "РУС");
        assert_eq!(language(0x809), "ENG")
    }
}
