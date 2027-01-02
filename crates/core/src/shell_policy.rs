//! Runtime state is separate from persistent permission to replace the taskbar.
#[derive(Debug, PartialEq)]
pub enum Cover {
    Wait,
    Capture,
    Reassert,
    Healthy,
    Suspend,
}
pub fn cover(bars: bool, recorded: bool, visible: bool, busy: bool, attempts: u8) -> Cover {
    if busy || !bars {
        return Cover::Wait;
    }
    if recorded && !visible {
        return Cover::Healthy;
    }
    if attempts >= 4 {
        return Cover::Suspend;
    }
    if !recorded {
        Cover::Capture
    } else {
        Cover::Reassert
    }
}
pub fn normalize(panel: bool, replace: bool, old_panel: bool, old_replace: bool) -> bool {
    if replace != old_replace {
        replace
    } else if panel != old_panel {
        panel
    } else {
        panel && replace
    }
}
pub fn show(panel: bool, replace: bool, preview: bool, welcomed: bool, suspended: bool) -> bool {
    !suspended && panel && (replace || preview || !welcomed)
}
/// Desktop-only mode may be live (not a trial), but Explorer still owns its bar.
pub fn owns_taskbar(panel: bool, replace: bool, trial: bool, suspended: bool) -> bool {
    panel && replace && !trial && !suspended
}
#[test]
fn explorer_events_require_live_panel_ownership() {
    assert!(owns_taskbar(true, true, false, false));
    assert!(!owns_taskbar(false, false, false, false));
    assert!(!owns_taskbar(false, true, false, false));
    assert!(!owns_taskbar(true, false, false, false));
    assert!(!owns_taskbar(true, true, true, false));
    assert!(!owns_taskbar(true, true, false, true));
}
#[test]
fn delayed_explorer() {
    assert_eq!(cover(false, false, false, false, 0), Cover::Wait);
    assert_eq!(cover(true, false, true, false, 0), Cover::Capture);
    assert_eq!(cover(true, true, true, true, 1), Cover::Wait);
    assert_eq!(cover(true, true, true, false, 1), Cover::Reassert);
    assert_eq!(cover(true, true, false, false, 4), Cover::Healthy);
    assert_eq!(cover(true, true, true, false, 4), Cover::Suspend);
}
#[test]
fn recovery_and_opt_out() {
    assert!(!show(true, false, false, true, false));
    assert!(show(true, false, true, true, false));
    assert!(show(true, false, false, false, false));
    assert!(!show(true, true, false, true, true));
    assert!(show(true, true, false, true, false));
    assert!(!normalize(true, false, true, true));
    assert!(!normalize(true, false, true, false));
    assert!(normalize(true, false, false, false));
    assert!(normalize(false, true, false, false));
}
