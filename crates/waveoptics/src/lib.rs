//! Scalar, paraxial Fraunhofer optics for a one-dimensional transverse field.
//! Coordinates and powers are SI. The detector integrates power per unit length.
use optics::*;
use std::f64::consts::{PI, TAU};

/// Complex field in Cartesian quadratures. Add fields before taking the intensity.
#[derive(Clone, Copy, Debug, Default)]
pub struct Field(pub V);

impl Field {
    pub fn polar(amplitude: f64, phase: Radians) -> Self {
        Self(V::from_angle(phase.0) * amplitude)
    }
    pub fn intensity(self) -> f64 {
        self.0.length_squared()
    }
    /// Real overlap of path-marker states, from orthogonal to identical.
    pub fn interfere(self, other: Self, overlap: f64) -> f64 {
        let coherent = Self(self.0 + other.0).intensity();
        overlap * coherent + (1. - overlap) * (self.intensity() + other.intensity())
    }
}

/// Fourier transform of a uniformly illuminated rectangular aperture.
/// Frequency is in cycles per metre. The phase retains the aperture offset.
pub fn slit_field(width: Metres, center: Metres, frequency: f64) -> Field {
    let u = PI * width.0 * frequency;
    let sinc = if u.abs() < 1e-8 { 1. } else { u.sin() / u };
    Field::polar(width.0 * sinc, Radians(-TAU * center.0 * frequency))
}

/// Equal priors and pure path markers, saturating D² + V² = 1.
pub fn visibility(distinguishability: f64) -> f64 {
    (1. - distinguishability.powi(2)).max(0.).sqrt()
}

#[derive(Clone, Copy)]
pub struct DoubleSlit {
    pub mask: Slits,
    pub wavelength: Metres,
    pub distance: Metres,
    pub incident_density: f64,
    pub screen_width: Metres,
}
impl DoubleSlit {
    pub fn from_bench(bench: &Bench) -> Result<Self, String> {
        bench.validate()?;
        let [source, mask, screen] = &bench.elements[..] else {
            return Err("Expected three components".into());
        };
        let (Part::Source(beam), Part::DoubleSlit(mask)) = (&source.part, &mask.part) else {
            return Err("Expected a laser and double slit".into());
        };
        let Spectrum::Line(wavelength) = beam.spectrum else {
            return Err("Expected a monochromatic source".into());
        };
        Ok(Self {
            mask: *mask,
            wavelength,
            distance: Metres(screen.at.x),
            incident_density: beam.drive.average().0 / beam.diameter.0,
            screen_width: screen.size,
        })
    }
    pub fn period(self) -> Metres {
        Metres(self.wavelength.0 * self.distance.0 / self.mask.spacing.0)
    }
    pub fn transmitted(self) -> Watts {
        let count = if self.mask.open == OpenSlits::Both {
            2.
        } else {
            1.
        };
        Watts(count * self.incident_density * self.mask.width.0)
    }
    /// Linear power density on the screen (W/m).
    pub fn density(self, position: Metres) -> f64 {
        let scale = self.wavelength.0 * self.distance.0;
        let f = position.0 / scale;
        let half = self.mask.spacing.0 / 2.;
        let slit = |center| slit_field(self.mask.width, Metres(center), f);
        let value = match self.mask.open {
            OpenSlits::Left => slit(-half).intensity(),
            OpenSlits::Right => slit(half).intensity(),
            OpenSlits::Both => {
                slit(-half).interfere(slit(half), visibility(self.mask.distinguishability))
            }
        };
        self.incident_density * value / scale
    }
    pub fn measure(self, bins: usize) -> Profile {
        Profile::integrate(self.screen_width, bins, |x| self.density(x))
    }
}

/// Power integrated over each pixel and its cumulative distribution.
/// The CDF is conditional on a detection within this finite screen.
pub struct Profile {
    powers: Vec<Watts>,
    cumulative: Vec<f64>,
}
impl Profile {
    /// Midpoint quadrature with subpixel sampling to reduce aliasing.
    pub fn integrate(width: Metres, bins: usize, density: impl Fn(Metres) -> f64) -> Self {
        assert!(bins > 0 && width.0 > 0.);
        let step = width.0 / bins as f64;
        let mut cumulative = Vec::with_capacity(bins);
        let mut total = 0.;
        let powers = (0..bins)
            .map(|i| {
                let x = (i as f64 - bins as f64 / 2.) * step;
                let p = (0..4)
                    .map(|j| density(Metres(x + step * (j as f64 + 0.5) / 4.)))
                    .sum::<f64>()
                    * step
                    / 4.;
                total += p;
                cumulative.push(total);
                Watts(p)
            })
            .collect();
        Self { powers, cumulative }
    }
    pub fn powers(&self) -> &[Watts] {
        &self.powers
    }
    pub fn detected(&self) -> Watts {
        Watts(*self.cumulative.last().unwrap())
    }
    /// Inverse transform sampling with a uniform variate in [0, 1).
    pub fn sample(&self, uniform: f64) -> Option<usize> {
        let total = self.detected().0;
        if total <= 0. || !(0.0..1.0).contains(&uniform) {
            return None;
        }
        let target = (uniform * total).min(total.next_down());
        Some(self.cumulative.partition_point(|&x| x <= target))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn setup() -> DoubleSlit {
        let b = Bench::read(include_str!("../../../experiments/double-slit.ron")).unwrap();
        assert_eq!(b, Bench::read(&b.write().unwrap()).unwrap());
        DoubleSlit::from_bench(&b).unwrap()
    }
    #[test]
    fn fringe_scale_envelope_and_path_markers() {
        let mut a = setup();
        let p = a.period().0;
        assert!((p - 0.00532).abs() < 1e-12);
        let center = a.density(Metres(0.));
        assert!(a.density(Metres(p / 2.)) < center * 1e-20);
        let null = a.wavelength.0 * a.distance.0 / a.mask.width.0;
        assert!(a.density(Metres(null)) < center * 1e-20);
        a.mask.distinguishability = 0.6;
        assert!((a.density(Metres(0.)) / center - 0.9).abs() < 1e-12);
        a.mask.distinguishability = 1.;
        for x in [0., p / 2., p, -p * 2.] {
            let both = a.density(Metres(x));
            a.mask.open = OpenSlits::Left;
            let left = a.density(Metres(x));
            a.mask.open = OpenSlits::Right;
            let right = a.density(Metres(x));
            assert!((both - left - right).abs() < 1e-15 && left == right);
            a.mask.open = OpenSlits::Both;
        }
    }
    #[test]
    fn finite_detector_converges_and_conserves_power() {
        let mut a = setup();
        for d in [0., 0.7, 1.] {
            a.mask.distinguishability = d;
            let coarse = a.measure(480);
            let fine = a.measure(1920);
            assert!((coarse.detected().0 / fine.detected().0 - 1.).abs() < 1e-6);
            assert!(fine.detected().0 < a.transmitted().0);
            let wide = Profile::integrate(Metres(2.), 10000, |x| a.density(x));
            assert!((wide.detected().0 / a.transmitted().0 - 1.).abs() < 0.005);
        }
    }
    #[test]
    fn sampling_uses_only_illuminated_pixels() {
        let p = Profile::integrate(Metres(3.), 3, |x| {
            if x.0 < -0.5 {
                1.
            } else if x.0 > 0.5 {
                3.
            } else {
                0.
            }
        });
        assert_eq!(p.sample(0.), Some(0));
        assert_eq!(p.sample(0.25), Some(2));
        assert_eq!(p.sample(0.999), Some(2));
        assert_eq!(Profile::integrate(Metres(1.), 8, |_| 0.).sample(0.), None);
    }
}
