//! SI units. Meridional fields and exact nonrelativistic proton motion.
use glam::{DVec2 as V, DVec3 as P, dvec2 as v, dvec3 as xyz};
use std::f64::consts::{PI, TAU};
pub const QM: f64 = 9.57883315e7; // proton charge / mass, C/kg
const K: f64 = 8.98755179e9;

/// Electric field and potential of a Plummer-softened point charge.
pub fn charge(r: V, q: f64, core: f64) -> (V, f64) {
    let u = (r.length_squared() + core * core).sqrt().recip();
    (r * (K * q * u.powi(3)), K * q * u)
}
/// A magnetic moment directed along the horizontal axis. The core
/// regularization derives from curl(m × r / (r² + a²)^(3/2)).
pub fn dipole(r: V, m: f64, core: f64) -> V {
    let rr = r.length_squared();
    (r * (3. * r.x) + V::X * (2. * core * core - rr)) * (1e-7 * m / (rr + core * core).powf(2.5))
}

/// Integrate the Biot–Savart law around each turn. Mirror points at
/// opposite azimuths have equal axial/radial and opposite out-of-plane B.
pub struct Coil {
    turns: Vec<f64>,
    arc: Vec<f64>,
    radius: f64,
    factor: f64,
}
impl Coil {
    pub fn new(n: usize, radius: f64, length: f64, current: f64) -> Self {
        let segments = 32;
        Self {
            turns: (0..n)
                .map(|i| length * ((i as f64 + 0.5) / n as f64 - 0.5))
                .collect(),
            arc: (0..segments)
                .map(|i| ((i as f64 + 0.5) * PI / segments as f64).cos())
                .collect(),
            radius,
            factor: 1e-7 * current * radius * TAU / segments as f64,
        }
    }
    pub fn field(&self, p: V) -> V {
        let r = self.radius;
        let mut out = V::ZERO;
        for x in &self.turns {
            let dx = p.x - x;
            let base = dx * dx + r * r + p.y * p.y;
            for &c in &self.arc {
                let d = base - 2. * r * p.y * c;
                out += v(r - p.y * c, dx * c) / (d * d.sqrt());
            }
        }
        self.factor * out
    }
}
/// Uniform B along +z. E along +y produces a drift along +x.
/// At t=0 the gyrocentre is at the origin and velocity is along +x.
pub fn orbit(b: f64, e: f64, speed: f64, parallel: f64, t: f64) -> P {
    let omega = QM * b;
    let drift = e / b;
    let radius = (speed - drift) / omega;
    let (s, c) = (omega * t).sin_cos();
    xyz(radius * s + drift * t, radius * c, parallel * t)
}
/// Ideal quadrupole potential with a uniform magnetic guide field.
pub struct Trap {
    pub fast: f64,
    pub slow: f64,
    pub axial: f64,
}
impl Trap {
    pub fn new(b: f64, volts: f64, d: f64) -> Option<Self> {
        let cyclotron = QM * b;
        let axial = (QM * volts).sqrt() / d;
        let delta = (cyclotron * cyclotron - 2. * axial * axial).sqrt();
        (delta > 0.).then_some(Self {
            fast: (cyclotron + delta) / 2.,
            slow: (cyclotron - delta) / 2.,
            axial,
        })
    }
    pub fn position(&self, t: f64, inner: f64, outer: f64, height: f64) -> P {
        let plane = V::from_angle(-self.fast * t) * inner + V::from_angle(-self.slow * t) * outer;
        plane.extend(height * (self.axial * t).sin())
    }
}
/// Flux linkage (Wb-turns) and induced open-circuit emf (V).
pub fn induction(b: f64, r: f64, turns: f64, hz: f64, t: f64) -> (f64, f64) {
    let w = TAU * hz;
    let a = b * PI * r * r * turns;
    (a * (w * t).cos(), a * w * (w * t).sin())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn field_checks() {
        let r = v(0.03, 0.05);
        let (field, _) = charge(r, 1e-9, 0.002);
        let phi = |x| charge(r + V::X * x, 1e-9, 0.002).1;
        assert!((field.x + (phi(1e-7) - phi(-1e-7)) / 2e-7).abs() < 1e-5);
        let b = Coil::new(1, 0.02, 0., 2.).field(V::ZERO);
        assert!((b.x - 2e-7 * PI * 2. / 0.02).abs() < 1e-15);
        assert!(dipole(r, 1., 0.004).distance(dipole(-r, 1., 0.004)) < 1e-12);
    }
    #[test]
    fn drift_and_trap() {
        let t = TAU / (QM * 0.1);
        let p = |t| orbit(0.1, 500., 70000., 100., t);
        assert!((p(t) - p(0.) - xyz(5000. * t, 0., 100. * t)).length() < 1e-13);
        let trap = Trap::new(0.1, 10., 0.01).unwrap();
        assert!(((trap.fast * trap.slow * 2.).sqrt() / trap.axial - 1.).abs() < 1e-12);
        assert!(Trap::new(0.001, 100., 0.01).is_none());
    }
    #[test]
    fn faraday() {
        let f = |t| induction(0.01, 0.04, 200., 50., t);
        assert!(((f(0.00300001).0 - f(0.00299999).0) / 2e-8 + f(0.003).1).abs() < 1e-9);
    }
}
