//! Shared Morph command links. Keep only the modal prompt above Explorer.
use windows::{
    core::{w, HRESULT, HSTRING, PCWSTR},
    Win32::{
        Foundation::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{Controls::*, WindowsAndMessaging::*},
    },
};
unsafe extern "system" fn ready(h: HWND, msg: TASKDIALOG_NOTIFICATIONS, _: WPARAM, _: LPARAM, _: isize) -> HRESULT {
    if msg == TDN_CREATED {
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW);
        let _ = SetForegroundWindow(h);
    }
    HRESULT(0)
}
pub fn choose(heading: &str, description: &str, yes: &str, no: &str) -> windows::core::Result<i32> {
    let title = HSTRING::from(format!("Morph   ·   {}", env!("CARGO_PKG_VERSION")));
    let heading = HSTRING::from(heading);
    let desc = HSTRING::from(description);
    let links = [HSTRING::from(yes), HSTRING::from(no)];
    let buttons = [TASKDIALOG_BUTTON { nButtonID: IDYES.0, pszButtonText: PCWSTR(links[0].as_ptr()) }, TASKDIALOG_BUTTON { nButtonID: IDNO.0, pszButtonText: PCWSTR(links[1].as_ptr()) }];
    unsafe {
        let instance = GetModuleHandleW(None)?.into();
        let config = TASKDIALOGCONFIG {
            cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
            hInstance: instance,
            dwFlags: TDF_USE_COMMAND_LINKS | TDF_ALLOW_DIALOG_CANCELLATION | TDF_CAN_BE_MINIMIZED,
            dwCommonButtons: TDCBF_CANCEL_BUTTON,
            pszWindowTitle: PCWSTR(title.as_ptr()),
            pszMainInstruction: PCWSTR(heading.as_ptr()),
            pszContent: PCWSTR(desc.as_ptr()),
            Anonymous1: TASKDIALOGCONFIG_0 { pszMainIcon: PCWSTR(1usize as *const u16) },
            pszFooter: w!("Morph    /    Windows 11    ·    GPL-3.0    ·    Smooth contributors"),
            cButtons: 2,
            pButtons: buttons.as_ptr(),
            nDefaultButton: IDCANCEL.0,
            pfCallback: Some(ready),
            cxWidth: 310,
            ..Default::default()
        };
        let mut selected = 0;
        TaskDialogIndirect(&config, Some(&mut selected), None, None)?;
        Ok(selected)
    }
}
