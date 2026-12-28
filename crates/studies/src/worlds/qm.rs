use super::*;
use wave::{S, coord, fft2, frequency, phasor, sample};
const W: usize = 2 * S;
#[derive(Clone, Serialize, Deserialize, Default)]
pub(super) struct State {
    pub(super) psi: Vec<V>,
    potential: Vec<f64>,
}
impl State {
    pub fn valid(&self, c: &Config) -> bool {
        let len = if c.key.starts_with("qm-") && c.key != "qm-atom" {
            S * W
        } else {
            0
        };
        self.psi.len() == len
            && self.potential.len() == len
            && self.psi.iter().all(|a| a.length() < 1000.)
            && self.potential.iter().all(|a| a.abs() <= 20.)
    }
}
pub(super) fn catalog(out: &mut Vec<Lab>) {
    for (id, name, hint) in [
        (
            "tunnel",
            "Tunnel barrier",
            "Split a packet into reflected and transmitted waves. Draw a second barrier.",
        ),
        (
            "well",
            "Bound states",
            "Displace the ground state of a harmonic trap or add a second well.",
        ),
        (
            "slits",
            "Quantum slits",
            "Watch the two transmitted waves interfere. Close a slit with the brush.",
        ),
        (
            "scatter",
            "Crystal scattering",
            "Send a coherent packet through a lattice. Erase or add scatterers.",
        ),
        (
            "free",
            "Potential canvas",
            "Draw a landscape, then inject new packets anywhere in it.",
        ),
    ] {
        let mut l = lab(
            "Quantum",
            &format!("qm-{id}"),
            name,
            hint,
            "Split-step Schrödinger evolution · ℏ = m = Δx = 1, periodic domain. Each injection renormalizes the total state. Restart for a new launch.",
            vec![
                slider("Barrier scale", 0., 2., 0.62),
                slider("Width · cells", 1., 14., 3.),
                slider("Launch k", 0., 1.9, 0.86),
                slider("Time step", 0.04, 0.65, 0.44),
            ],
        );
        l.tools = &["Potential", "Erase", "Packet", "Pan"];
        l.modes = &["Phase", "Probability", "Current"];
        out.push(l)
    }
    let mut a = lab(
        "Quantum",
        "qm-atom",
        "Hydrogen clouds",
        "Orbit and cut through real 2p, 3d and 4f orbitals. Color encodes the sign of the wavefunction.",
        "Analytic hydrogenic orbitals up to normalization. Stationary density with a time-dependent global phase.",
        vec![slider("Radial scale", 0.5, 1.6, 1.)],
    );
    a.modes = &["2p · z", "3d · xy", "4f · xyz"];
    a.preset.camera[0] = 0.49;
    a.preset.camera[1] = 0.43;
    a.preset.mode = 2;
    out.push(a)
}
fn potential(w: &World, i: usize) -> f64 {
    let q = coord(i, W);
    let a = &w.c.values;
    let wall = q.x.abs() * 128. <= a[1];
    let b = match w.key() {
        "qm-tunnel" => wall,
        "qm-slits" => wall && (q.y.abs() - 0.21).abs() > 0.073,
        "qm-well" => return 2. * a[0] * q.length_squared() + w.qm.potential[i],
        "qm-scatter" => q.x.abs() < 0.55 && ((q * 4.).round() - q * 4.).length() < a[1] * 0.048,
        _ => false,
    };
    w.qm.potential[i] + if b { a[0] } else { 0. }
}
fn normalize(psi: &mut [V]) {
    let norm = psi
        .iter()
        .map(|a| a.length_squared())
        .sum::<f64>()
        .sqrt()
        .max(1e-24);
    for a in psi {
        *a /= norm
    }
}
pub(super) fn init(w: &mut World) {
    if !w.key().starts_with("qm-") || w.key() == "qm-atom" {
        return;
    }
    w.qm.potential = vec![0.; S * W];
    w.qm.psi = (0..S * W)
        .map(|i| {
            let q = coord(i, W);
            if w.key() == "qm-well" {
                V::X * (-64. * w.c.values[0].sqrt() * q.length_squared()).exp()
            } else {
                V::from_angle(q.x * 64. * w.c.values[2])
                    * (-14. * (q.x + 1.15).powi(2) - 3. * q.y * q.y).exp()
            }
        })
        .collect();
    normalize(&mut w.qm.psi)
}
pub(super) fn paint(w: &mut World, s: &Stroke) {
    if w.qm.psi.is_empty() {
        return;
    }
    wave::stroke(
        Camera::new(&w.c),
        s,
        V::ZERO,
        |i, f| match s.tool.as_str() {
            "Potential" => {
                w.qm.potential[i] = (w.qm.potential[i] + f * s.strength).clamp(-10., 10.)
            }
            "Erase" => w.qm.potential[i] = 0.,
            "Packet" => {
                w.qm.psi[i] +=
                    V::from_angle((i % W) as f64 * w.c.values[2]) * (f * f * 0.12 * s.strength)
            }
            _ => (),
        },
        W,
    );
    if s.tool == "Packet" {
        normalize(&mut w.qm.psi)
    }
}
pub(super) fn step(w: &mut World) {
    if w.qm.psi.is_empty() {
        return;
    }
    let dt = w.c.values[3];
    let phase: Vec<_> = (0..S * W)
        .map(|i| V::from_angle(-dt * 0.5 * potential(w, i)))
        .collect();
    // The free-particle propagator separates along x and y. Compute only
    // W + S trigonometric pairs per tick, shared by all three substeps.
    let px: [V; W] = std::array::from_fn(|x| V::from_angle(-0.5 * dt * frequency(x, W).x.powi(2)));
    let py: [V; S] =
        std::array::from_fn(|y| V::from_angle(-0.5 * dt * frequency(y * W, W).y.powi(2)));
    let z = &mut w.qm.psi;
    for _ in 0..3 {
        for (a, b) in z.iter_mut().zip(&phase) {
            *a = a.rotate(*b)
        }
        fft2(z, W, false);
        for (row, v) in z.chunks_exact_mut(W).zip(&py) {
            for (a, u) in row.iter_mut().zip(&px) {
                *a = a.rotate(u.rotate(*v));
            }
        }
        fft2(z, W, true);
        for (a, b) in z.iter_mut().zip(&phase) {
            *a = a.rotate(*b)
        }
    }
}
fn atom(w: &World, im: &mut Image, detail: usize) -> String {
    let cam = Camera::new(&w.c);
    let mode = w.c.mode;
    let scale = (mode + 2) as f64 * 2. / w.c.values[0];
    sampled(im, [4, 3, 2][detail], |pix| {
        let base = cam.unproject(pix);
        let mut rgb = Color::ZERO;
        let n = [32, 60, 110][detail];
        for k in 0..n {
            let u = base + cam.eye * (k as f64 * 2.6 / n as f64 - 1.3);
            if u.z > w.c.camera[5] {
                continue;
            }
            let q = u * scale;
            let r = q.length();
            let h = match mode {
                0 => q.z * 2.8,
                1 => q.x * q.y * 4.,
                _ => q.x * q.y * q.z * 4.5,
            } * (-r).exp();
            let alpha = (h * h * 10. / n as f64).min(1.) as f32;
            let color = if h < 0. { GOLD } else { ICE };
            rgb = rgb * (1. - alpha)
                + (color + WHITE * 0.34 * h.abs() as f32) * alpha * (h.abs() as f32 * 2.6)
        }
        rgb
    });
    format!("n = {} · stationary probability density", mode + 2)
}
pub(super) fn render(w: &World, im: &mut Image, detail: usize) -> String {
    if w.key() == "qm-atom" {
        return atom(w, im, detail);
    }
    let cam = Camera::new(&w.c);
    let z = &w.qm.psi;
    let peak = z.iter().map(|a| a.length_squared()).fold(1e-18, f64::max);
    let field: Vec<_> = (0..z.len())
        .map(|i| v(potential(w, i), z[i].length_squared()))
        .collect();
    sampled(im, 1, |pix| {
        let q = cam.plane(pix);
        if q.x.abs() > 2. || q.y.abs() > 1. {
            return Color::ZERO;
        }
        let a = sample(&field, q, W);
        let f = (a.y / peak) as f32;
        let col = if w.c.mode == 0 {
            phasor(sample(z, q, W))
        } else {
            ICE
        };
        col * (1.5 * f.sqrt())
            + WHITE * f * f * 0.87
            + (if a.x > 0. { GOLD } else { ICE }) * (a.x.abs().sqrt().min(1.) as f32 * 0.21)
    });
    if w.c.mode == 2 {
        for i in W..z.len() - W {
            if i % W % 4 != 2 || i / W % 4 != 2 {
                continue;
            }
            let j = v(
                z[i].perp_dot(z[i + 1] - z[i - 1]),
                z[i].perp_dot(z[i + W] - z[i - W]),
            ) * 0.5
                / peak;
            let a = cam.screen(coord(i, W));
            im.line(a, a + j * 25., GOLD * 2.)
        }
    }
    let right: f64 = z
        .iter()
        .enumerate()
        .filter(|(i, _)| i % W >= W / 2)
        .map(|(_, a)| a.length_squared())
        .sum();
    format!("Probability right of center · {:0.2}%", 100. * right)
}
