//! Selection operates on physical pixels within the owning monitor. Its origin
//! may be negative. Both clipping and hit testing consume the same rectangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxPx {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl BoxPx {
    pub fn between(origin: (i32, i32), extent: (f32, f32), a: (i32, i32), b: (i32, i32)) -> Self {
        let point = |(x, y): (i32, i32)| ((x as f32 - origin.0 as f32).clamp(0., extent.0), (y as f32 - origin.1 as f32).clamp(0., extent.1));
        let (x, y) = point(a);
        let (u, v) = point(b);
        Self { x: x.min(u), y: y.min(v), w: (x - u).abs().max(1.), h: (y - v).abs().max(1.) }
    }
    pub fn intersects(self, x: f32, y: f32, w: f32, h: f32) -> bool {
        self.x < x + w && self.x + self.w > x && self.y < y + h && self.y + self.h > y
    }
}
pub fn membership(was: bool, hit: bool, ctrl: bool, shift: bool) -> bool {
    if ctrl {
        was ^ hit
    } else {
        hit || (shift && was)
    }
}
#[test]
fn reverse_marquee_with_negative_origin_and_dpi() {
    let frame = |a, b| BoxPx::between((-1920, -240), (1920., 1080.), a, b);
    let a = (-1650, -160);
    let b = (-1800, 60);
    assert_eq!(frame(a, b), frame(b, a));
    let r = frame(a, b);
    assert!(r.intersects(178. * 1.5, 140. * 1.5, 64. * 1.5, 94. * 1.5));
    assert!(!r.intersects(180. * 1.5, 140. * 1.5, 64. * 1.5, 94. * 1.5));
    assert_eq!(frame((-2000, -280), (300, 2000)), BoxPx { x: 0., y: 0., w: 1920., h: 1080. });
}
#[test]
fn modifiers_use_original_state_not_previous_frame() {
    for previous in [false, true] {
        for hit in [false, true] {
            assert_eq!(membership(previous, hit, false, false), hit);
            assert_eq!(membership(previous, hit, true, false), hit != previous);
            assert_eq!(membership(previous, hit, false, true), hit || previous);
        }
    }
}
