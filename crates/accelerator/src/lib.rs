//! Longitudinal phase space and linear transverse beam optics, independent of
//! the radiation solver. SI units except for electron energies in MeV.
use std::f64::consts::TAU;
pub const C: f64 = 299_792_458.;
pub const REST_MEV: f64 = 0.51099895;
pub const RF_HZ: f64 = 2.856e9;
const N: usize = 8192;

#[derive(Clone, Copy, Debug)]
pub struct Particle {
    /// Positive toward the head of the bunch, z = -c Δt.
    pub z: f64,
    pub kinetic: f64,
}
pub struct Bunch {
    pub particles: Vec<Particle>,
    pub charge: f64,
}
#[derive(Clone, Copy)]
pub struct Moments {
    pub z: f64,
    pub energy: f64,
    pub sigma_z: f64,
    pub sigma_e: f64,
    /// Slope of fractional momentum offset with longitudinal coordinate.
    pub chirp: f64,
}
fn momentum(e: f64) -> f64 {
    (e * (e + 2. * REST_MEV)).sqrt()
}
impl Bunch {
    /// Quiet start with exact first and second moments. Each radius has four
    /// equally spaced azimuths, avoiding spurious input chirp.
    pub fn gun(kinetic: f64, charge: f64, rms_time: f64, rms_energy: f64) -> Self {
        let mut samples = Vec::with_capacity(N);
        let mut sum = 0.;
        for i in 0..N / 4 {
            let r = (-2. * ((i as f64 + 0.5) / (N / 4) as f64).ln()).sqrt();
            let (a, b) = (i as f64 * 2.399963229728653).sin_cos();
            for (x, y) in [(a, b), (-a, -b), (b, -a), (-b, a)] {
                sum += (r * x).powi(2);
                samples.push(Particle {
                    z: r * x,
                    kinetic: r * y,
                });
            }
        }
        let scale = (N as f64 / sum).sqrt();
        for p in &mut samples {
            p.z *= rms_time * C * scale;
            p.kinetic = kinetic + p.kinetic * rms_energy * scale;
        }
        Self {
            particles: samples,
            charge,
        }
    }
    fn map(&self, f: impl Fn(Particle) -> Particle) -> Self {
        Self {
            particles: self.particles.iter().copied().map(f).collect(),
            charge: self.charge,
        }
    }
    pub fn rf(&self, mv: f64, phase_rad: f64) -> Self {
        self.map(|p| Particle {
            kinetic: p.kinetic + mv * (phase_rad - TAU * RF_HZ * p.z / C).cos(),
            ..p
        })
    }
    pub fn compressor(&self, r56: f64) -> Self {
        let reference = momentum(self.moments().energy);
        self.map(|p| Particle {
            z: p.z + r56 * (momentum(p.kinetic) / reference - 1.),
            ..p
        })
    }
    pub fn moments(&self) -> Moments {
        let n = self.particles.len() as f64;
        let z = self.particles.iter().map(|p| p.z).sum::<f64>() / n;
        let energy = self.particles.iter().map(|p| p.kinetic).sum::<f64>() / n;
        let mut zz = 0.;
        let mut ee = 0.;
        let mut ze = 0.;
        for p in &self.particles {
            zz += (p.z - z).powi(2);
            ee += (p.kinetic - energy).powi(2);
            ze += (p.z - z) * (p.kinetic - energy);
        }
        Moments {
            z,
            energy,
            sigma_z: (zz / n).sqrt(),
            sigma_e: (ee / n).sqrt(),
            chirp: if zz == 0. {
                0.
            } else {
                ze / zz * (energy + REST_MEV) / momentum(energy).powi(2)
            },
        }
    }
    /// Charge-conserving linear deposition on a headward grid. Local energy
    /// regression removes the resolved chirp before estimating slice spread.
    pub fn profile(&self, cells: usize) -> Profile {
        let radius = self
            .particles
            .iter()
            .map(|p| p.z.abs())
            .fold(1e-12, f64::max);
        let dz = 2. * radius / (cells - 3) as f64;
        let mut bins = vec![[0.; 6]; cells];
        let reference = self.moments().energy;
        for p in &self.particles {
            let u = (p.z + radius) / dz + 1.;
            let j = u.floor() as usize;
            let e = p.kinetic - reference;
            for (i, w) in [(j, 1. - u.fract()), (j + 1, u.fract())] {
                let d = u - i as f64;
                for (s, x) in bins[i].iter_mut().zip([1., e, e * e, d, d * d, d * e]) {
                    *s += w * x;
                }
            }
        }
        let current = self.charge * C / (self.particles.len() as f64 * dz);
        let slices = bins
            .into_iter()
            .map(|[w, e, ee, z, zz, ze]| {
                if w == 0. {
                    return Slice {
                        current: 0.,
                        energy: reference,
                        spread: 0.,
                    };
                }
                let var_z = zz / w - (z / w).powi(2);
                let cov = ze / w - z * e / (w * w);
                let var =
                    ee / w - (e / w).powi(2) - if var_z > 1e-12 { cov * cov / var_z } else { 0. };
                Slice {
                    current: current * w,
                    energy: reference + e / w,
                    spread: var.max(0.).sqrt(),
                }
            })
            .collect();
        Profile { dz, slices }
    }
}
#[derive(Debug, Clone, Copy)]
pub struct Slice {
    pub current: f64,
    pub energy: f64,
    pub spread: f64,
}
pub struct Profile {
    pub dz: f64,
    pub slices: Vec<Slice>,
}
impl Profile {
    pub fn peak(&self) -> Slice {
        *self
            .slices
            .iter()
            .max_by(|a, b| a.current.total_cmp(&b.current))
            .unwrap()
    }
}

/// First row maps (x,x') to position, second row to slope.
#[derive(Clone, Copy)]
struct Transfer([f64; 4]);
impl Transfer {
    fn drift(self, length: f64) -> Self {
        let [a, b, c, d] = self.0;
        Self([a + length * c, b + length * d, c, d])
    }
    fn kick(self, strength: f64) -> Self {
        let [a, b, c, d] = self.0;
        Self([a, b, c - a * strength, d - b * strength])
    }
}
pub struct Doublet {
    /// Two signed field gradients (T/m) with 0.10 m effective lengths.
    pub gradients: [f64; 2],
    pub gap: f64,
    pub drift: f64,
    pub normalized_emittance: f64,
    pub radius: f64,
}
impl Doublet {
    pub fn length(&self) -> f64 {
        0.35 + self.gap + self.drift
    }
    pub fn sizes(&self, energy: f64, s: f64) -> [f64; 2] {
        let p = momentum(energy);
        let rigidity = p / 299.792458;
        let divergence = self.normalized_emittance * REST_MEV / (p * self.radius);
        [1., -1.].map(|sign| {
            let mut matrix = Transfer([1., 0., 0., 1.]);
            let mut prev = 0.;
            for (pos, g) in [0.35, 0.35 + self.gap].into_iter().zip(self.gradients) {
                if pos > s {
                    break;
                }
                matrix = matrix.drift(pos - prev).kick(sign * 0.1 * g / rigidity);
                prev = pos;
            }
            let [a, b, ..] = matrix.drift(s - prev).0;
            (a * self.radius).hypot(b * divergence)
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rf_limits_and_sign() {
        let b = Bunch::gun(7., 120e-12, 1e-12, 0.02);
        let a = b.moments();
        assert!((a.sigma_z - C * 1e-12).abs() < 1e-15);
        assert!(a.chirp.abs() < 1e-9);
        let crest = b.rf(100., 0.).moments();
        let exact = 7. + 100. * (-0.5 * (TAU * RF_HZ * 1e-12).powi(2)).exp();
        assert!((crest.energy - exact).abs() < 1e-6);
        assert!(crest.chirp.abs() < 1e-9);
        assert!(b.rf(100., 0.25).moments().chirp > 0.);
        assert!(b.rf(100., -0.25).moments().chirp < 0.);
    }
    #[test]
    fn compression_and_charge() {
        let rf = Bunch::gun(8., 130e-12, 0.14e-12, 0.).rf(130., 0.3);
        let a = rf.moments();
        let b = rf.compressor(-0.035);
        let factor = b.moments().sigma_z / a.sigma_z;
        assert!((factor - (1. - 0.035 * a.chirp).abs()).abs() < 0.001);
        assert_eq!(a.energy, b.moments().energy);
        assert_eq!(rf.compressor(0.).moments().sigma_z, a.sigma_z);
        let profile = b.profile(96);
        let q = profile.slices.iter().map(|s| s.current).sum::<f64>() * profile.dz / C;
        assert!((q / rf.charge - 1.).abs() < 1e-11);
    }
    #[test]
    fn focusing_and_emittance() {
        let [a, b, c, d] = Transfer([1., 0., 0., 1.]).drift(0.4).kick(2.).drift(0.5).0;
        assert!((a * d - b * c - 1.).abs() < 1e-12);
        let mut line = Doublet {
            gradients: [3., -2.],
            gap: 0.4,
            drift: 0.6,
            normalized_emittance: 1e-6,
            radius: 120e-6,
        };
        let mut first = line.sizes(150., line.length());
        first.reverse();
        line.gradients = [-3., 2.];
        assert_eq!(first, line.sizes(150., line.length()));
    }
}

/// A horizontal centroid and the two transverse rms sizes at a lattice station.
#[derive(Clone, Copy, Debug)]
pub struct Station {
    pub s: f64,
    pub center: f64,
    pub radius: [f64; 2],
}

/// Alternating gradient channel, 10 cm effective magnetic lengths. The
/// first quadrupole is half a drift from the entrance. A misalignment in
/// the third magnet and an angular corrector in the fifth affect only x.
pub fn channel(energy: f64, spacing: f64, gradient: f64, offset: f64, kick: f64) -> Vec<Station> {
    let p = momentum(energy);
    let strength = 0.1 * gradient * 299.792458 / p;
    let radius = 0.00035;
    let divergence = 1.2e-6 * REST_MEV / (p * radius);
    let mut axes = [Transfer([1., 0., 0., 1.]); 2];
    let (mut x, mut slope) = (0., 0.);
    let dz = spacing / 64.;
    (0..=768)
        .map(|i| {
            if i > 0 {
                axes = axes.map(|a| a.drift(dz));
                x += slope * dz;
            }
            if i % 64 == 32 {
                let j = i / 64;
                let k = if j % 2 == 0 { strength } else { -strength };
                slope -= k * (x - if j == 2 { offset } else { 0. });
                if j == 4 {
                    slope += kick;
                }
                axes = [axes[0].kick(k), axes[1].kick(-k)];
            }
            Station {
                s: i as f64 * dz,
                center: x,
                radius: axes.map(|m| (m.0[0] * radius).hypot(m.0[1] * divergence)),
            }
        })
        .collect()
}

pub struct Ring {
    pub radius: f64,
    pub frequency: f64,
    pub loss_kev: f64,
}
/// Uniform bend, fixed energy with an ideal compensating RF system.
pub fn ring(total_gev: f64, tesla: f64) -> Ring {
    let gamma = total_gev * 1000. / REST_MEV;
    let beta = (1. - 1. / gamma.powi(2)).sqrt();
    let radius = beta * total_gev / (0.299792458 * tesla);
    Ring {
        radius,
        frequency: beta * C / (TAU * radius),
        loss_kev: 88.5 * total_gev.powi(4) / radius,
    }
}

#[cfg(test)]
mod lattice_tests {
    use super::*;
    #[test]
    fn steering_is_affine() {
        let clean = channel(150., 0.55, 5., 0., 0.);
        let offset = channel(150., 0.55, 5., 0.0005, 0.);
        assert!(clean.iter().all(|v| v.center == 0.));
        assert!(offset[220].center > 0.);
        for (a, b) in clean.iter().zip(offset) {
            assert_eq!(a.radius, b.radius)
        }
        let kicked = channel(150., 0.55, 0., 0., 0.001);
        assert!((kicked.last().unwrap().center - 0.001 * 7.5 * 0.55).abs() < 1e-12);
    }
    #[test]
    fn als_reference() {
        let r = ring(1.9, 1.9 / (0.299792458 * 4.2));
        assert!((r.loss_kev - 275.).abs() < 1.);
        assert!((r.radius - 4.2).abs() < 1e-5)
    }
}
