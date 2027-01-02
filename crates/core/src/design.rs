//! Morph widget data. Only a closed set of sources and click actions, never commands.
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Source {
    Text,
    Clock,
    Date,
    Cpu,
    Ram,
    Gpu,
    Song,
    Graph,
    RamGraph,
    GpuGraph,
    Shape,
    Dial,
    Image,
}
pub use Source::*;
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Tap {
    None,
    Quick,
    Timer,
    Media,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub source: Source,
    pub text: String,
    pub x: i16,
    pub y: i16,
    pub w: i16,
    pub h: i16,
    pub ink: u32,
    pub size: u8,
    pub font: u8,
    pub opacity: u8,
    /// Live Canvas 0.3. Old templates stay readable: each new field has a serde
    /// default, so `deny_unknown_fields` still accepts files saved without them.
    #[serde(default = "visible_by_default")]
    pub visible: bool,
    #[serde(default)]
    pub lock: bool,
    /// 0 left, 1 center, 2 right.
    #[serde(default)]
    pub align: u8,
    #[serde(default)]
    pub name: Option<String>,
    /// Like `cover`, this references a local file; its bytes are not embedded.
    /// A missing file draws nothing; the import checks stay in the shell.
    #[serde(default)]
    pub file: Option<String>,
}
fn visible_by_default() -> bool {
    true
}
impl Part {
    pub fn new(source: Source, x: i16, y: i16, w: i16, h: i16, size: u8, ink: u32) -> Self {
        Self { source, text: "Новый слой".into(), x, y, w, h, size, ink, font: 0, opacity: 100, visible: true, lock: false, align: 0, name: None, file: None }
    }
    /// Resize around the top left corner. Keeping the anchor fixed also prevents
    /// a jump if the pointer reaches a card boundary and reverses direction.
    pub fn stretch(&mut self, w: i16, h: i16, width: i16, height: i16) {
        self.w = w.clamp(24, (width - self.x).max(24));
        self.h = h.clamp(16, (height - self.y).max(16))
    }
    pub fn fit(&mut self, width: i16, height: i16) {
        self.w = self.w.clamp(24, width);
        self.h = self.h.clamp(16, height);
        self.x = self.x.clamp(0, width - self.w);
        self.y = self.y.clamp(0, height - self.h);
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Design {
    pub title: String,
    pub width: i16,
    pub height: i16,
    pub radius: u8,
    pub fill: u32,
    pub opacity: u8,
    pub tap: Tap,
    pub animate: bool,
    pub cover: Option<String>,
    pub layers: Vec<Part>,
}
impl Design {
    pub fn preset(k: usize) -> Self {
        let white = 0xfffaf8;
        let coral = 0xffaa89;
        let mut layers = match k {
            0 => vec![],
            2 => vec![Part::new(Dial, 15, 12, 124, 124, 20, coral), Part::new(Clock, 154, 33, 148, 48, 35, white), Part::new(Date, 156, 80, 145, 32, 17, coral)],
            3 => vec![Part::new(Clock, 20, 12, 275, 58, 42, white), Part::new(Graph, 20, 75, 275, 50, 15, coral), Part::new(Cpu, 20, 76, 200, 30, 16, white)],
            4 => vec![Part::new(Song, 20, 20, 278, 55, 23, white), Part::new(Text, 20, 86, 278, 35, 16, coral)],
            _ => vec![Part::new(Date, 20, 14, 280, 35, 18, coral), Part::new(Clock, 18, 42, 280, 90, 64, white)],
        };
        if k == 4 {
            layers[1].text = "▶   Воспроизведение / пауза".into()
        }
        Self {
            title: ["Мой виджет", "Рассвет", "Циферблат", "Пульс", "Сейчас играет"][k.min(4)].into(),
            width: 320,
            height: 148,
            radius: 24,
            fill: 0x252326,
            opacity: 76,
            tap: if k == 4 { Tap::Media } else { Tap::None },
            animate: true,
            cover: None,
            layers,
        }
    }
    pub fn valid(&self) -> bool {
        (160..=480).contains(&self.width)
            && (80..=300).contains(&self.height)
            && self.radius <= 40
            && self.opacity <= 100
            && self.fill <= 0xffffff
            && self.title.chars().count() <= 80
            && !self.title.trim().is_empty()
            && self.layers.len() <= 12
            && self.layers.iter().all(|v| {
                v.x >= 0
                    && v.y >= 0
                    && v.w >= 24
                    && v.h >= 16
                    && i32::from(v.x) + i32::from(v.w) <= i32::from(self.width)
                    && i32::from(v.y) + i32::from(v.h) <= i32::from(self.height)
                    && v.font < 4
                    && (10..=96).contains(&v.size)
                    && v.opacity <= 100
                    && v.ink <= 0xffffff
                    && v.text.chars().count() <= 200
                    && v.align <= 2
                    && v.name.as_ref().is_none_or(|n| n.chars().count() <= 48)
                    && v.file.as_ref().is_none_or(|f| f.chars().count() <= 260)
            })
    }
    pub fn resize(&mut self, w: i16, h: i16) {
        self.width = w.clamp(160, 480);
        self.height = h.clamp(80, 300);
        for l in &mut self.layers {
            l.fit(self.width, self.height)
        }
    }
    pub fn needs_stats(&self, gpu: bool) -> bool {
        self.layers.iter().any(|l| matches!(l.source, Gpu | GpuGraph) || !gpu && matches!(l.source, Cpu | Graph | Ram | RamGraph))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::{Desk, Group};
    #[test]
    fn templates_restart() {
        let mut desk = Desk::default();
        for i in 0..=4 {
            let mut d = Design::preset(i);
            assert!(d.valid());
            d.resize(10, 500);
            assert!(d.valid());
            desk.templates.push(d)
        }
        let mut g = Group::new("A".into(), 0, 0, "Widget");
        g.card = 11;
        g.design = Some(desk.templates[1].clone());
        desk.current().groups.push(g);
        desk.templates[1].layers.reverse();
        let next: Desk = serde_json::from_slice(&serde_json::to_vec(&desk).unwrap()).unwrap();
        assert_eq!(desk, next);
        assert_ne!(next.modes[0].groups[0].design.as_ref(), Some(&next.templates[1]));
    }
    #[test]
    fn reject_unknown_action_and_invalid_layers() {
        let mut d = Design::preset(3);
        let mut raw = serde_json::to_value(&d).unwrap();
        raw["tap"] = "Run".into();
        assert!(serde_json::from_value::<Design>(raw).is_err());
        d.layers[0].x = i16::MAX;
        assert!(!d.valid());
        assert!(d.needs_stats(false));
        assert!(!d.needs_stats(true));
    }
    #[test]
    fn pre_canvas_layers_load_with_defaults() {
        // A template saved before Live Canvas 0.3 has none of the new layer fields.
        let old = r#"{"source":"Text","text":"Метка","x":4,"y":6,"w":120,"h":30,"ink":16711422,"size":20,"font":0,"opacity":100}"#;
        let p: Part = serde_json::from_str(old).unwrap();
        assert!(p.visible && !p.lock && p.align == 0 && p.name.is_none() && p.file.is_none());
        let mut d = Design::preset(1);
        d.layers = vec![p];
        assert!(d.valid());
        let restored: Design = serde_json::from_slice(&serde_json::to_vec(&d).unwrap()).unwrap();
        assert_eq!(restored, d)
    }
    #[test]
    fn image_layer_binds_a_local_file() {
        let mut p = Part::new(Source::Image, 8, 14, 128, 96, 18, 0xffffff);
        p.file = Some(r"C:\Pictures\card.png".into());
        let mut d = Design::preset(1);
        d.layers = vec![p];
        assert!(d.valid());
        let restored: Design = serde_json::from_slice(&serde_json::to_vec(&d).unwrap()).unwrap();
        assert_eq!(restored, d);
        d.layers[0].file = Some(format!("C:\\{}", "x".repeat(260)));
        assert!(!d.valid())
    }
}

#[test]
fn anchored_resize_graph_reload_and_bounds() {
    let mut d = Design::preset(3);
    let l = &mut d.layers[1];
    let anchor = (l.x, l.y);
    l.stretch(2000, 2000, d.width, d.height);
    assert_eq!((l.x + l.w, l.y + l.h), (d.width, d.height));
    l.stretch(-22, 0, d.width, d.height);
    assert_eq!((l.x, l.y, l.w, l.h), (anchor.0, anchor.1, 24, 16));
    l.source = GpuGraph;
    assert!(d.needs_stats(true));
    d.layers[1].source = RamGraph;
    assert!(!d.needs_stats(true));
    assert!(d.needs_stats(false));
    let restored: Design = serde_json::from_slice(&serde_json::to_vec(&d).unwrap()).unwrap();
    assert_eq!(restored, d);
    assert!(restored.valid())
}
