//! Interactive studies. Parameters are in the displayed units, converted
//! at solver boundaries. Each frame is deterministic and independently seekable.
use glam::{DVec2 as V, dvec2 as v};
use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, TAU};
pub mod acoustic;
pub mod analysis;
pub mod circuit;
mod em;
mod fel;
pub mod fluids;
mod focus;
mod gaussian;
pub mod gravity;
mod image;
mod lattice;
pub mod line;
mod matter;
pub mod maxwell;
mod physical;
pub use physical::light::Light;
pub mod plasma;
mod plates;
pub mod quantum;
mod spatial;
mod waves;
pub mod worlds;
use image::*;
pub use image::{HEIGHT, Image, WIDTH};

#[derive(Serialize)]
pub struct Control {
    pub name: &'static str,
    pub unit: &'static str,
    pub min: f64,
    pub max: f64,
    pub value: f64,
    pub step: f64,
}

#[derive(Serialize)]
pub struct Study {
    pub key: &'static str,
    pub group: &'static str,
    pub name: &'static str,
    pub symbol: &'static str,
    pub hint: &'static str,
    pub model: &'static str,
    pub controls: &'static [Control],
    pub modes: &'static [&'static str],
    /// Map horizontal and upward drags to the first two controls.
    pub drag_axes: bool,
    /// Source path used by the guide to link to this model.
    pub renderer: &'static str,
    #[serde(skip)]
    render: fn(&Setup) -> Frame,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Mark {
    pub tool: usize,
    pub path: Vec<[f64; 2]>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Setup {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub incident: Option<Light>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comparison: Option<Light>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<Mark>,
    pub study: String,
    pub values: Vec<f64>,
    pub mode: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<line::Line>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stroke: Vec<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<f64>,
    /// Normalized lattice position and selected phase-portrait sample.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follow: Option<[f64; 2]>,
}
impl Study {
    pub fn preset(&self) -> Setup {
        Setup {
            incident: None,
            comparison: None,
            study: self.key.into(),
            values: self.controls.iter().map(|c| c.value).collect(),
            mode: 0,
            line: None,
            stroke: vec![],
            marks: vec![],
            section: None,
            follow: None,
        }
    }
}
impl Setup {
    pub fn definition(&self) -> Result<&'static Study, String> {
        let s = ALL
            .iter()
            .find(|s| s.key == self.study)
            .ok_or("Unknown study")?;
        if !physical::light::validate(self)
            || (self.comparison.is_some() && !s.modes.contains(&"Spectrometer"))
        {
            return Err("Incompatible or invalid spectrum".into());
        }
        if self.mode >= s.modes.len()
            || self.values.len() != s.controls.len()
            || self
                .values
                .iter()
                .zip(s.controls)
                .any(|(&v, c)| !(c.min..=c.max).contains(&v) || (c.step >= 1. && v.fract() != 0.))
        {
            return Err("Invalid study parameters".into());
        }
        if self.marks.len() > 64
            || (!self.marks.is_empty()
                && !matches!(s.group, "Fluid dynamics" | "Maxwell fields")
                && s.key != "room")
            || self.marks.iter().any(|m| {
                m.tool
                    > match s.group {
                        "Fluid dynamics" => 4,
                        "Maxwell fields" => 2,
                        _ => 0,
                    }
                    || m.path.len() > 512
                    || m.path.iter().flatten().any(|v| !(0.0..=1.).contains(v))
            })
            || self.stroke.len() > 512
            || (!self.stroke.is_empty()
                && !matches!(
                    s.group,
                    "Thermodynamics" | "Maxwell fields" | "Fluid dynamics" | "Acoustics"
                ))
            || self
                .stroke
                .iter()
                .flatten()
                .any(|v| !(0.0..=1.0).contains(v))
            || self.section.is_some_and(|v| !(0.0..=1.0).contains(&v))
        {
            return Err("Invalid drawing or section".into());
        }
        if let Some([u, index]) = self.follow
            && (self.line.is_none()
                || !(0.0..=1.0).contains(&u)
                || !(0.0..631.0).contains(&index)
                || index.fract() != 0.)
        {
            return Err("Invalid accelerator cursor".into());
        }
        if let Some(line) = &self.line {
            line.validate(s.key)?;
        }
        Ok(s)
    }
    pub fn read(data: &str) -> Result<Self, String> {
        let settings: Self = ron::from_str(data).map_err(|e| e.to_string())?;
        settings.definition()?;
        Ok(settings)
    }
    pub fn write(&self) -> Result<String, String> {
        self.definition()?;
        ron::to_string(self).map_err(|e| e.to_string())
    }
    pub fn frame(&self) -> Result<Frame, String> {
        self.frame_style(false)
    }
    pub fn frame_style(&self, technical: bool) -> Result<Frame, String> {
        let s = self.definition()?;
        if let Some(line) = &self.line {
            let mut frame = line.frame(self);
            // Scans, system ports and serialized readouts share one output list.
            if let Some(beam) = &mut frame.beam {
                frame.outputs.splice(0..0, beam.outputs.drain(..));
            }
            return Ok(frame);
        }
        if self.section.is_some() && matches!(s.key, "camera" | "reflector" | "caustic") {
            return Ok(spatial::section(self));
        }
        if technical && s.group == "Relativity" {
            return Ok(gravity::render_style(self, true));
        }
        let mut frame = (s.render)(self);
        if s.key == "blackbody" {
            frame.spectrum = Some(Light::thermal(self.values[0], [150., 6000.]));
        }
        if s.key == "stellar"
            && let Some((_, t)) = frame.outputs.iter().find(|(k, _)| *k == "Temperature · K")
        {
            frame.spectrum = Some(Light::thermal(*t, [150., 6000.]));
        }
        Ok(frame)
    }
}

#[derive(Serialize)]
pub struct Frame {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spectrum: Option<Light>,
    #[serde(skip)]
    pub image: Image,
    pub outputs: Vec<(&'static str, f64)>,
    pub metrics: Vec<(&'static str, String)>,
    pub caption: String,
    pub plot: &'static str,
    pub left: String,
    pub right: String,
    pub series: Vec<f64>,
    pub cursor: Option<f64>,
    pub beam: Option<line::Summary>,
}
impl Frame {
    fn new(
        image: Image,
        caption: impl Into<String>,
        plot: &'static str,
        left: impl Into<String>,
        right: impl Into<String>,
        series: Vec<f64>,
    ) -> Self {
        Self {
            image,
            spectrum: None,
            metrics: vec![],
            outputs: vec![],
            caption: caption.into(),
            plot,
            left: left.into(),
            right: right.into(),
            series,
            cursor: None,
            beam: None,
        }
    }
    fn output(mut self, name: &'static str, value: f64) -> Self {
        self.outputs.push((name, value));
        self
    }
    fn metric(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.metrics.push((name, value.into()));
        self
    }
    fn marker(mut self, f: f64) -> Self {
        self.cursor = Some(f.clamp(0., 1.));
        self
    }
}
fn sample(f: impl Fn(f64) -> f64) -> Vec<f64> {
    (0..=400).map(|i| f(i as f64 / 400.)).collect()
}
fn interp(a: &[f64], w: usize, h: usize, x: f64, y: f64) -> f64 {
    let x = x.clamp(0., w as f64 - 1.);
    let y = y.clamp(0., h as f64 - 1.);
    let i = (x as usize).min(w - 2);
    let j = (y as usize).min(h - 2);
    let u = x - i as f64;
    let v = y - j as f64;
    let k = i + j * w;
    (a[k] * (1. - u) + a[k + 1] * u) * (1. - v) + (a[k + w] * (1. - u) + a[k + w + 1] * u) * v
}
fn paint(path: &[[f64; 2]], w: usize, h: usize, r: i32, mut set: impl FnMut(usize)) {
    let mut last = None;
    for &[x, y] in path {
        let b = v(x * (w - 1) as f64, y * (h - 1) as f64);
        let a = last.unwrap_or(b);
        let n = (b - a).length().ceil().max(1.) as i32;
        for m in 0..=n {
            let p = a.lerp(b, m as f64 / n as f64);
            for dy in -r..=r {
                for dx in -r..=r {
                    let x = p.x.round() as i32 + dx;
                    let y = p.y.round() as i32 + dy;
                    if x > 0 && y > 0 && x < w as i32 - 1 && y < h as i32 - 1 {
                        set(x as usize + w * y as usize)
                    }
                }
            }
        }
        last = Some(b)
    }
}
fn noise(mut x: u32) -> f64 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846ca68b);
    x ^= x >> 16;
    x as f64 / 4294967296.
}
macro_rules! renderer {
    (setup, $render:path) => {
        $render
    };
    (, $render:path) => {
        |s| $render(&s.values, s.mode)
    };
}
macro_rules! lab {
 ($key:ident,$group:literal,$name:literal,$icon:literal,$hint:literal, $model:literal,$render:path $(=> $kind:ident)?,[$($mode:literal),+],$(($n:literal,$u:literal,$a:expr,$b:expr,$v:expr,$s:expr)),+ $(,)?) => {
    Study {
        key: stringify!($key), group: $group, name: $name, symbol: $icon,
        hint: $hint, model: $model, drag_axes: false,
        renderer: stringify!($render),
        render: renderer!($($kind)? , $render),
        modes: &[$($mode),+],
        controls: &[$(Control {
            name: $n, unit: $u, min: $a as f64, max: $b as f64,
            value: $v as f64, step: $s as f64,
        }),+],
    }
 }
}
// These studies place the two canvas controls first in the inspector.
macro_rules! interactive {
    ($($spec:tt)*) => { Study { drag_axes: true, ..lab!($($spec)*) } }
}
pub static ALL: &[Study] = include!("catalog.rs");

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interactive_edits() {
        let get = |key| ALL.iter().find(|a| a.key == key).unwrap().preset();
        let mut scene = get("paint");
        scene.stroke = vec![[0.12, 0.2], [0.88, 0.2]];
        scene.section = Some(0.2);
        assert_eq!(Setup::read(&scene.write().unwrap()).unwrap(), scene);
        let hot = scene.frame().unwrap();
        scene.section = Some(0.9);
        let cool = scene.frame().unwrap();
        assert!(hot.series.iter().sum::<f64>() > cool.series.iter().sum::<f64>());
        assert_eq!(hot.metrics, cool.metrics);
        scene.stroke.push([1.1, 0.]);
        assert!(scene.frame().is_err());
        for key in ["camera", "reflector", "caustic"] {
            let mut s = get(key);
            let first = s.frame().unwrap();
            s.section = Some(0.5);
            let second = s.frame().unwrap();
            assert_eq!(first.metrics, second.metrics);
            assert_ne!(first.image.linear(), second.image.linear());
        }
        let mut s = line::workspace();
        s.follow = Some([0., 630.]);
        let injector = s.frame().unwrap();
        s.follow = Some([1., 630.]);
        let downstream = s.frame().unwrap();
        assert_eq!(injector.metrics[0], downstream.metrics[0]);
        assert_ne!(injector.metrics[1], downstream.metrics[1]);
        assert_eq!(injector.series, downstream.series);
        assert_eq!(downstream.metrics.last().unwrap().0, "Slice current");
        s.follow = Some([0., 631.]);
        assert!(s.frame().is_err());
    }
    #[test]
    fn layered_paint_survives_save_and_replay() {
        for key in ["channel", "waveguide", "room"] {
            let mut s = ALL.iter().find(|a| a.key == key).unwrap().preset();
            let before = s.frame().unwrap().series;
            s.marks.push(Mark {
                tool: 0,
                path: vec![[0.41, 0.], [0.41, 1.]],
            });
            s.marks.push(Mark {
                tool: if key == "room" { 0 } else { 1 },
                path: vec![[0.16, 0.35], [0.19, 0.55]],
            });
            let copy = Setup::read(&s.write().unwrap()).unwrap();
            assert_eq!(s, copy);
            assert_ne!(before, copy.frame().unwrap().series);
            s.marks[0].tool = 7;
            assert!(s.definition().is_err())
        }
    }
    #[test]
    fn sase_example_opens() {
        let setup = Setup::read(include_str!("../../../experiments/studies/sase.ron")).unwrap();
        assert_eq!(setup.definition().unwrap().modes[setup.mode], "Evolution");
    }
    #[test]
    fn presets_and_extremes() {
        let mut keys = std::collections::HashSet::new();
        for s in ALL {
            assert!(keys.insert(s.key));
            let mut p = s.preset();
            assert_eq!(Setup::read(&p.write().unwrap()).unwrap(), p);
            for mode in 0..s.modes.len() {
                p.mode = mode;
                for edge in 0..3 {
                    p.values = s
                        .controls
                        .iter()
                        .map(|c| [c.value, c.min, c.max][edge])
                        .collect();
                    let f = p.frame().unwrap();
                    assert!(
                        !f.outputs.is_empty() && f.outputs.iter().all(|(_, x)| x.is_finite()),
                        "{}",
                        s.name
                    );
                    assert_eq!(f.image.finish().len(), WIDTH * HEIGHT * 4);
                    assert!(
                        !f.series.is_empty() && f.series.iter().all(|v| v.is_finite()),
                        "{} {mode}",
                        s.name
                    );
                    assert!(
                        f.metrics
                            .iter()
                            .all(|(_, s)| !s.contains("NaN") && !s.contains("inf")),
                        "{}",
                        s.name
                    );
                }
            }
            p.values.clear();
            assert!(p.frame().is_err());
        }
    }
}
