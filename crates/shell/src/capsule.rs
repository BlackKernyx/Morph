//! Coordinates are monitor-local DIPs. Both page and control buttons are optional.
pub const PROFILE: i32 = 1;
pub const LAYOUT: i32 = 258;
pub const MORPH: i32 = 360;
pub const PROFILE_ACTIONS: i32 = 361;
pub const PAGE: i32 = 420;
pub const CATALOG: i32 = 914;
pub const CENTER: i32 = 915;
pub const CREATE: i32 = 916;
pub const SETTINGS: i32 = 917;
pub const CENTER_X: i32 = 243;

pub fn width(center: bool, pages: usize) -> i32 {
    CENTER_X + 7 + 34 * center as i32 + 45 * (pages > 1) as i32
}
pub fn button(x: i32, y: i32, center: bool, pages: usize) -> Option<i32> {
    if !(10..54).contains(&y) || !(0..width(center, pages) - 7).contains(&x) {
        return None;
    }
    Some(match x {
        0..62 => MORPH,
        62..211 => PROFILE,
        211..243 => CREATE,
        _ if center && x < CENTER_X + 34 => CENTER,
        _ if pages > 1 => PAGE,
        _ => return None,
    })
}

// A selected flyout item is dispatched by the desktop as a secondary click.
// Only a physical right click on the control itself may change pages.
pub fn next_page(secondary: bool, choice: usize) -> bool {
    secondary && choice == 0
}

pub fn key_target(key: usize, focus: Option<usize>, count: usize, cols: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    let by = match key {
        36 => return Some(0),
        35 => return Some(last),
        37 => -1,
        39 => 1,
        38 => -(cols as isize),
        40 => cols as isize,
        _ => return None,
    };
    Some(focus.map_or(if by < 0 { last } else { 0 }, |k| k.saturating_add_signed(by).min(last)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_keep_their_role_in_all_configurations() {
        for center in [false, true] {
            for pages in [1, 2, 12] {
                assert!(width(center, pages) <= 430);
                for (x, action) in [(23, MORPH), (111, PROFILE), (226, CREATE)] {
                    assert_eq!(button(x, 32, center, pages), Some(action));
                    assert_eq!(button(x, 9, center, pages), None);
                    assert_eq!(button(x, 54, center, pages), None);
                }
                let first = if center {
                    Some(CENTER)
                } else if pages > 1 {
                    Some(PAGE)
                } else {
                    None
                };
                assert_eq!(button(CENTER_X + 17, 32, center, pages), first);
                if pages > 1 {
                    assert_eq!(button(width(center, pages) - 22, 32, center, pages), Some(PAGE));
                }
                assert_eq!(button(width(center, pages), 32, center, pages), None);
            }
        }
    }
    #[test]
    fn selecting_control_never_pages() {
        assert!(next_page(true, 0));
        assert!(!next_page(false, 0));
        for choice in 1..=9 {
            assert!(!next_page(true, choice));
            assert!(!next_page(false, choice));
        }
    }
    #[test]
    fn keyboard_navigation_is_bounded() {
        assert_eq!(key_target(38, None, 9, 2), Some(8));
        assert_eq!(key_target(40, Some(2), 9, 2), Some(4));
        assert_eq!(key_target(40, Some(7), 9, 2), Some(8));
        assert_eq!(key_target(38, Some(0), 3, 1), Some(0));
        assert_eq!(key_target(40, None, 0, 2), None);
        assert_eq!(key_target(27, Some(1), 2, 1), None);
    }
}

/// The timer adds Stop dynamically. A new command must never abort the shell.
pub fn menu_glyph(index: usize) -> char {
    ['\u{E790}', '\u{E713}', '\u{E946}', '\u{E712}', '\u{E713}', '\u{E916}', '\u{E71A}'].get(index).copied().unwrap_or('\u{E712}')
}

#[test]
fn morph_menu_covers_quick_timer_stop_and_later_extensions() {
    for n in [6, 7, 12] {
        for row in 0..n {
            assert_ne!(menu_glyph(row), '\0');
        }
    }
    assert_eq!(menu_glyph(5), '\u{E916}');
    assert_eq!(menu_glyph(6), '\u{E71A}');
}
