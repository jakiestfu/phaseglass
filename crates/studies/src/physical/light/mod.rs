//! Analytic spectral packets are independent of the display grid. Wavelengths
//! and Gaussian sigmas are in nm. Intensities are relative spectral densities.
use super::*;
mod atomic;
mod devices;
mod molecules;
mod sky;
pub(crate) use devices::{bands, pnjunction};
mod optics;
#[cfg(test)]
mod tests;
use optics::*;
const HC: f64 = 1239.841984;
const KB: f64 = 8.617333262e-5;
const C: f64 = 299792.458;
const VISIBLE: [f64; 2] = [380., 760.];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Light {
    pub range: [f64; 2],
    /// Wavelength-independent attenuation. Additive continuum deficits
    /// combine unresolved sources before any foreground filters.
    pub throughput: f64,
    pub deficits: Vec<[f64; 3]>,
    /// Zero for flat illumination, negative for lines alone, otherwise kelvin.
    pub temperature: f64,
    /// nm, sigma, relative peak. Negative peaks denote fractional absorption.
    pub lines: Vec<[f64; 3]>,
}
impl Light {
    pub fn thermal(temperature: f64, range: [f64; 2]) -> Self {
        Self {
            temperature,
            range,
            throughput: 1.,
            deficits: vec![],
            lines: vec![],
        }
    }
    fn emission(range: [f64; 2]) -> Self {
        Self::thermal(-1., range)
    }
    pub(crate) fn single(nm: f64, sigma: f64, amp: f64, span: f64) -> Self {
        let mut s = Self::emission([(nm - span).max(nm * 0.1), nm + span]);
        s.line(nm, sigma, amp);
        s
    }
    fn line(&mut self, nm: f64, sigma: f64, amp: f64) {
        self.lines.push([nm, sigma, amp]);
    }
    pub(crate) fn valid(&self) -> bool {
        let [a, b] = self.range;
        a >= 0.00001
            && b <= 1e9
            && b - a >= b * 1e-9
            && (0.0..=1.).contains(&self.throughput)
            && self.deficits.len() <= 16
            && self.deficits.iter().all(|&[x, w, d]| {
                (1e-6..=1e10).contains(&x) && (1e-10..=1e9).contains(&w) && (0.0..=1.).contains(&d)
            })
            && (-1.0..=1e7).contains(&self.temperature)
            && self.lines.len() <= 128
            && self.lines.iter().all(|&[x, w, h]| {
                (1e-6..=1e10).contains(&x)
                    && (1e-10..=1e9).contains(&w)
                    && (-1.0..=1e5).contains(&h)
            })
    }
    fn shift(&mut self, f: f64) {
        self.range = self.range.map(|x| x * f);
        if self.temperature > 0. {
            self.temperature /= f;
        }
        for l in self.lines.iter_mut().chain(&mut self.deficits) {
            l[0] *= f;
            l[1] *= f;
        }
    }
    fn background(&self, x: f64) -> f64 {
        if self.temperature < 0. {
            return 0.;
        }
        if self.temperature == 0. {
            return 1.;
        }
        let y = 1.438776877e7 / (x * self.temperature);
        if y > 700. {
            0.
        } else {
            y.powi(5) / (21.201435 * y.exp_m1())
        }
    }
    fn transmission(&self, x: f64) -> f64 {
        let blend = self
            .deficits
            .iter()
            .map(|&[n, w, d]| d * gauss((x - n) / w))
            .sum::<f64>();
        self.throughput
            * (1. - blend).max(0.)
            * self
                .lines
                .iter()
                .filter(|l| l[2] < 0.)
                .map(|&[n, w, h]| 1. + h * gauss((x - n) / w))
                .product::<f64>()
    }
    // Integrate smooth background separately from narrow lines. Linked detectors
    // use the source spectrum, never the screen resolution or display exposure.
    fn source_power(&self) -> f64 {
        let mut source = self.clone();
        source.deficits.clear();
        source.throughput = 1.;
        source.lines.retain(|line| line[2] >= 0.);
        source.integrate(|_| 1.)
    }
    fn integrate(&self, response: impl Fn(f64) -> f64) -> f64 {
        let [a, b] = self.range;
        let f = |x| self.transmission(x) * response(x);
        let mut total = 0.;
        if self.temperature >= 0. {
            let dx = (b - a) / 2048.;
            for i in 0..2048 {
                let x = a + (i as f64 + 0.5) * dx;
                total += dx * self.background(x) * f(x);
            }
        }
        for &[n, w, h] in &self.lines {
            if h <= 0. {
                continue;
            }
            for i in -32..32 {
                let t = (i as f64 + 0.5) / 6.;
                let x = n + w * t;
                if (a..=b).contains(&x) {
                    total += h * gauss(t) * f(x) * w / 6.;
                }
            }
        }
        total
    }
}
fn gauss(t: f64) -> f64 {
    if t.abs() > 8. {
        0.
    } else {
        (-0.5 * t * t).exp()
    }
}
fn tint(nm: f64) -> Color {
    if nm < 380. {
        VIOLET
    } else if nm > 760. {
        RED.lerp(GOLD, 0.32)
    } else {
        spectrum(nm.clamp(400., 700.))
    }
}
fn doppler(kms: f64) -> f64 {
    ((1. + kms / C) / (1. - kms / C)).sqrt()
}
fn photon(im: &mut Image, a: V, b: V, col: Color, phase: f64) {
    if col.max_element() <= 0. {
        return;
    }
    let axis = (b - a).normalize_or_zero().perp();
    curve(im, 220, col * 2., |t| {
        a.lerp(b, t) + axis * (TAU * (7. * t - phase)).sin() * 10. * (PI * t).sin()
    });
    im.beam(a, b, col * 0.33);
    im.stellar(b, col * 4. + WHITE * (2. * col.max_element()).min(2.));
}
fn dust(im: &mut Image, count: u32) {
    for i in 1..=count {
        let p = v(960. * noise(i * 3), 480. * noise(i * 3 + 1));
        let k = noise(i * 3 + 2).powi(10) as f32;
        let c = WHITE.lerp(if i % 3 == 0 { GOLD } else { ICE }, 0.34);
        im.stellar(p, c * (0.05 + 1.25 * k));
        if k > 0.945 {
            im.light(p, 6., c * 0.075);
            im.stellar(p, c * 5.);
        }
    }
}
pub(crate) fn validate(s: &Setup) -> bool {
    (s.incident.is_none()
        || matches!(
            s.study.as_str(),
            "absorption"
                | "infrared"
                | "redshift"
                | "exosphere"
                | "photodiode"
                | "solarcell"
                | "photoelectric"
        ))
        && s.incident
            .iter()
            .chain(s.comparison.iter())
            .all(Light::valid)
}
pub(crate) fn render(s: &Setup) -> Frame {
    let (p, settings) = s.values.split_at(s.values.len() - 4);
    let mut im = Image::new();
    let scene = s.mode == 0;
    let key = s.study.as_str();
    let draw = scene.then_some(&mut im);
    let input = s.incident.as_ref();
    let result = match key {
        "transitionh" | "emission" | "absorption" | "photoelectric" | "zeeman" | "stark" => {
            atomic::solve(key, p, draw, input)
        }
        "vibrations" | "infrared" | "raman" | "fluorescence" | "afterglow" | "rotationco" => {
            molecules::solve(key, p, draw, input)
        }
        "fingerprint" | "binaryspec" | "transit" | "exosphere" | "nebula" | "redshift" => {
            sky::solve(key, p, draw, input)
        }
        _ => devices::solve(key, p, draw, input),
    };
    instrument(im, result, settings, s)
}
struct ResultLight {
    light: Light,
    name: String,
    metrics: Vec<(&'static str, f64)>,
    plot: Option<(&'static str, String, String, Vec<f64>)>,
}
impl ResultLight {
    fn new(light: Light, name: impl Into<String>, metrics: &[(&'static str, f64)]) -> Self {
        Self {
            light,
            name: name.into(),
            metrics: metrics.to_vec(),
            plot: None,
        }
    }
    fn chart(
        mut self,
        title: &'static str,
        a: impl Into<String>,
        b: impl Into<String>,
        data: Vec<f64>,
    ) -> Self {
        self.plot = Some((title, a.into(), b.into(), data));
        self
    }
}
