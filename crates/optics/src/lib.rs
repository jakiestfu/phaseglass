//! Solver-independent optical benches. Positions are metres, +y down.
//! Angles are clockwise radians. A component's local +x is its optical axis.
pub use glam::{DVec2 as V, dvec2 as v};
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

macro_rules! quantities {
    ($($name:ident),*) => {$(
        #[derive(Clone,Copy,Debug,PartialEq,Serialize,Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub f64);
    )*}
}
quantities!(Metres, Watts, Joules, Seconds, Hertz, Radians);

#[derive(Deserialize)]
pub struct Glass {
    pub name: String,
    terms: Vec<(f64, f64)>,
}
pub static GLASSES: LazyLock<Vec<Glass>> = LazyLock::new(|| {
    ron::from_str(include_str!("../../../materials/glass.ron")).expect("glass catalogue")
});

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Material {
    Glass(String),
    Constant(f64),
}

impl Material {
    pub fn index(&self, wavelength: Metres) -> f64 {
        match self {
            Self::Constant(n) => *n,
            Self::Glass(name) => {
                let glass = GLASSES
                    .iter()
                    .find(|g| g.name == *name)
                    .expect("validated glass");
                let l2 = (wavelength.0 * 1e6).powi(2);
                (1.0 + glass
                    .terms
                    .iter()
                    .map(|&(b, c)| b * l2 / (l2 - c))
                    .sum::<f64>())
                .sqrt()
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Spectrum {
    Line(Metres),
    White,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Drive {
    Continuous(Watts),
    Pulse {
        energy: Joules,
        duration: Seconds,
        rate: Hertz,
    },
}
impl Drive {
    pub fn average(self) -> Watts {
        match self {
            Self::Continuous(p) => p,
            Self::Pulse { energy, rate, .. } => Watts(energy.0 * rate.0),
        }
    }
    /// Rectangular pulses, no temporal overlap.
    pub fn peak(self) -> Watts {
        match self {
            Self::Continuous(p) => p,
            Self::Pulse {
                energy, duration, ..
            } => Watts(energy.0 / duration.0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Beam {
    pub spectrum: Spectrum,
    pub drive: Drive,
    pub diameter: Metres,
    pub half_angle: Radians,
    pub samples: usize,
    /// User-defined fluence reference in J/m² at the emitter.
    #[serde(default = "default_threshold")]
    pub threshold: f64,
}

pub fn default_threshold() -> f64 {
    1e4
}
impl Beam {
    /// Circular uniform beam at the emitter. Ray density is not an area estimate.
    pub fn area(&self) -> f64 {
        std::f64::consts::PI * (self.diameter.0 / 2.0).powi(2)
    }
    pub fn fluence(&self) -> Option<f64> {
        match self.drive {
            Drive::Pulse { energy, .. } => Some(energy.0 / self.area()),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum OpenSlits {
    Left,
    #[default]
    Both,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Slits {
    pub width: Metres,
    /// Centre-to-centre distance.
    pub spacing: Metres,
    pub open: OpenSlits,
    pub distinguishability: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Part {
    Source(Beam),
    Prism(Material),
    Guide {
        material: Material,
        thickness: Metres,
    },
    Mirror,
    Lens {
        focal: Metres,
    },
    Splitter {
        reflectance: f64,
    },
    Aperture {
        opening: Metres,
    },
    DoubleSlit(Slits),
    Detector,
}

impl Part {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Source(Beam {
                drive: Drive::Pulse { .. },
                ..
            }) => "Pulsed laser",
            Self::Source(Beam {
                spectrum: Spectrum::White,
                ..
            }) => "White light",
            Self::Source(_) => "Laser",
            Self::Prism(_) => "Prism",
            Self::Guide { .. } => "Light guide",
            Self::Mirror => "Mirror",
            Self::Lens { .. } => "Thin lens",
            Self::Splitter { .. } => "Splitter",
            Self::Aperture { .. } => "Aperture",
            Self::DoubleSlit(_) => "Double slit",
            Self::Detector => "Detector",
        }
    }
    pub fn material(&self) -> Option<&Material> {
        match self {
            Self::Prism(m) | Self::Guide { material: m, .. } => Some(m),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Element {
    pub at: V,
    pub angle: Radians,
    /// Prism side, guide length, or transverse dimension of a flat element.
    pub size: Metres,
    pub part: Part,
}
impl Element {
    pub fn axis(&self) -> V {
        V::from_angle(self.angle.0)
    }
    pub fn local(&self, p: V) -> V {
        V::from_angle(-self.angle.0).rotate(p - self.at)
    }
    /// Shared boundary geometry for picking, tracing and drawing.
    pub fn vertices(&self) -> Vec<V> {
        let h = self.size.0 * 0.5;
        let points = match self.part {
            Part::Prism(_) => {
                let k = h / 3.0_f64.sqrt();
                vec![v(0., -2. * k), v(h, k), v(-h, k)]
            }
            Part::Guide {
                thickness: Metres(t),
                ..
            } => vec![v(-h, -t / 2.), v(h, -t / 2.), v(h, t / 2.), v(-h, t / 2.)],
            Part::Source(b) => vec![v(0., -b.diameter.0 / 2.), v(0., b.diameter.0 / 2.)],
            _ => vec![v(0., -h), v(0., h)],
        };
        points
            .into_iter()
            .map(|p| self.at + self.axis().rotate(p))
            .collect()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Bench {
    pub elements: Vec<Element>,
}
impl Bench {
    pub fn read(s: &str) -> Result<Self, String> {
        let bench: Self = ron::from_str(s).map_err(|e| e.to_string())?;
        bench.validate()?;
        Ok(bench)
    }
    pub fn write(&self) -> Result<String, String> {
        self.validate()?;
        ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
            .map_err(|e| e.to_string())
    }
    pub fn is_wave(&self) -> bool {
        self.elements
            .iter()
            .any(|e| matches!(e.part, Part::DoubleSlit(_)))
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.elements.len() > 128 {
            return Err("Limit of 128 elements per bench".into());
        }
        for (i, e) in self.elements.iter().enumerate() {
            let valid = match &e.part {
                Part::Source(b) => {
                    let spectrum = match b.spectrum {
                        Spectrum::Line(l) => (399.999e-9..=700.001e-9).contains(&l.0),
                        Spectrum::White => true,
                    };
                    let power = match b.drive {
                        Drive::Pulse {
                            energy,
                            duration,
                            rate,
                        } => {
                            (1e-12..=100.).contains(&energy.0)
                                && (1e-15..=1e-3).contains(&duration.0)
                                && (0.01..=1e9).contains(&rate.0)
                                && rate.0 * duration.0 <= 1.0
                        }
                        Drive::Continuous(p) => (1e-9..=1e7).contains(&p.0),
                    };
                    spectrum
                        && power
                        && b.threshold.is_finite()
                        && b.threshold > 0.
                        && (1..=101).contains(&b.samples)
                        && (0.00001..=0.5).contains(&b.diameter.0)
                        && (0.0..=0.5).contains(&b.half_angle.0)
                }
                Part::DoubleSlit(s) => {
                    (5e-6..=30e-6).contains(&s.width.0)
                        && (40e-6..=160e-6).contains(&s.spacing.0)
                        && (0.0..=1.0).contains(&s.distinguishability)
                }
                Part::Guide { thickness, .. } => (0.001..=1.).contains(&thickness.0),
                Part::Splitter { reflectance: r } => (0.0..=1.0).contains(r),
                Part::Lens { focal: f } => (0.001..=10.).contains(&f.0.abs()),
                Part::Aperture { opening: d } => (0.0..=e.size.0).contains(&d.0),
                _ => true,
            };
            let material = match e.part.material() {
                Some(Material::Constant(n)) => (1.0..=3.0).contains(n),
                Some(Material::Glass(name)) => GLASSES.iter().any(|g| g.name == *name),
                None => true,
            };
            if !valid
                || !material
                || !(0.001..=5.).contains(&e.size.0)
                || !e.at.is_finite()
                || e.at.abs().max_element() > 100.
                || !e.angle.0.is_finite()
            {
                return Err(format!("Invalid {} at position {}", e.part.name(), i + 1));
            }
        }
        // A dedicated aligned lab. Reject unsupported layouts before editing or saving.
        if self.is_wave() {
            let valid = matches!(&self.elements[..], [
                Element { part: Part::Source(Beam {
                    spectrum: Spectrum::Line(_), drive: Drive::Continuous(_),
                    diameter, half_angle, ..
                }), at, .. },
                Element { part: Part::DoubleSlit(_), at: mask, size, .. },
                Element { part: Part::Detector, at: screen, size: span, .. }
            ] if at.x < 0. && at.y == 0. && *mask == V::ZERO
                && (0.5..=2.).contains(&screen.x) && screen.y == 0.
                && (0.01..=0.12).contains(&span.0) && half_angle.0 == 0.
                && (0.0002..=size.0).contains(&diameter.0))
                && self.elements.iter().all(|e| e.angle.0 == 0.);
            if !valid {
                return Err("Double slit requires an aligned laser, mask at the origin and screen 0.5–2 m away.".into());
            }
        }
        Ok(())
    }
}
