//! A reusable fill and four single-pixel edges. No bitmap allocation on mouse move.
use super::*;
use smooth_core::selection::{membership, BoxPx};
use windows::UI::Composition::{Compositor, ContainerVisual, SpriteVisual};
use windows_numerics::{Vector2, Vector3};
pub(super) struct Marquee(Vec<SpriteVisual>);
impl Marquee {
    pub(super) fn new(c: &Compositor, root: &ContainerVisual) -> windows::core::Result<Self> {
        let mut parts = Vec::with_capacity(5);
        for i in 0..5 {
            let v = c.CreateSpriteVisual()?;
            v.SetBrush(&c.CreateColorBrushWithColor(windows::UI::Color { A: if i == 0 { 52 } else { 228 }, R: 255, G: 139, B: 121 })?)?;
            v.SetIsVisible(false)?;
            root.Children()?.InsertAtTop(&v)?;
            parts.push(v);
        }
        Ok(Self(parts))
    }
    fn show(&self, r: BoxPx, scale: f32) {
        let d = scale.round().max(1.).min(r.w).min(r.h);
        let BoxPx { x, y, w, h } = r;
        for (part, (a, b, u, v)) in self.0.iter().zip([(x, y, w, h), (x, y, w, d), (x, y + h - d, w, d), (x, y, d, h), (x + w - d, y, d, h)]) {
            let _ = part.SetSize(Vector2 { X: u, Y: v });
            let _ = part.SetOffset(Vector3 { X: a, Y: b, Z: 0. });
            let _ = part.SetIsVisible(true);
        }
    }
    fn hide(&self) {
        for part in &self.0 {
            let _ = part.SetIsVisible(false);
        }
    }
}
pub(super) fn apply(keys: &[Key]) {
    PANES.with(|panes| {
        let Ok(mut panes) = panes.try_borrow_mut() else { return };
        for p in panes.values_mut() {
            p.selected = keys.to_vec();
            if let Some(sc) = &p.scene {
                sc.marquee.hide();
                for t in &sc.tiles {
                    if let Some(k) = t.key {
                        let _ = t.mark.SetIsVisible(keys.contains(&k));
                    }
                }
            }
        }
    })
}
pub(super) fn preview(d: &Drag, end: (i32, i32), finish: bool) -> Vec<Key> {
    PANES.with(|panes| {
        let panes = panes.borrow();
        let Some(p) = panes.get(&d.owner) else { return vec![] };
        let Some(sc) = &p.scene else { return vec![] };
        let frame = BoxPx::between((p.x, p.y), (p.w as f32 * p.s, p.h as f32 * p.s), d.gesture.start, end);
        if finish {
            sc.marquee.hide()
        } else {
            sc.marquee.show(frame, p.s)
        }
        let mut keys = Vec::new();
        for t in &sc.tiles {
            let Some(k) = t.key.filter(|k| k.1 != usize::MAX) else { continue };
            let a = t.rest.rect;
            let hit = frame.intersects(a.x, a.y, a.w, a.h + 26. * p.s);
            let on = membership(p.selected.contains(&k), hit, d.hit.ctrl, d.hit.shift);
            let _ = t.mark.SetIsVisible(on);
            if on && finish {
                keys.push(k);
            }
        }
        keys
    })
}
pub(super) fn reset(id: isize) {
    PANES.with(|panes| {
        let Ok(panes) = panes.try_borrow() else { return };
        let Some(p) = panes.get(&id) else { return };
        if let Some(sc) = &p.scene {
            sc.marquee.hide();
            for t in &sc.tiles {
                if let Some(k) = t.key {
                    let _ = t.mark.SetIsVisible(p.selected.contains(&k));
                }
            }
        }
    })
}
