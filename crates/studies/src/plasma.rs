use super::*;
use glam::{DVec3 as P, dvec3};
fn boris(u: P, b: P, e: P, h: f64) -> P {
    let a = u + e * h * 0.5;
    let t = b * h * 0.5;
    a + (a + a.cross(t)).cross(2. * t / (1. + t.length_squared())) + e * h * 0.5
}
// Camera-space residence histogram. The view transform is orthographic.
// Each cell integrates dwell time, independent of the integration step.
const VW: usize = 320;
const VH: usize = 160;
const DEPTH: usize = 64;
struct Volume(Vec<f32>);
impl Volume {
    fn deposit(&mut self, q: V, depth: f64, h: f64) {
        let z = ((depth / 8. + 0.5) * DEPTH as f64).floor();
        if !(0.0..DEPTH as f64).contains(&z) {
            return;
        }
        let uv = q / 3.;
        let base = uv.round().as_ivec2();
        for y in base.y - 2..=base.y + 2 {
            for x in base.x - 2..=base.x + 2 {
                if !(0..VW as i32).contains(&x) || !(0..VH as i32).contains(&y) {
                    continue;
                }
                let d = (uv - v(x as f64, y as f64)).length_squared();
                self.0[(y as usize * VW + x as usize) * DEPTH + z as usize] +=
                    (h * 1.6 * (-0.58 * d).exp()) as f32;
            }
        }
    }
    fn resolve(&self, im: &mut Image) {
        let palette: [Color; DEPTH] = std::array::from_fn(|i| {
            let t = i as f32 / DEPTH as f32;
            ICE.lerp(GOLD, (t * 3. - 1.).clamp(0., 1.)) + WHITE * 0.09
        });
        let rgb: Vec<Color> = self
            .0
            .chunks_exact(DEPTH)
            .map(|ray| {
                let mut color = Color::ZERO;
                for (&tau, &tint) in ray.iter().zip(&palette) {
                    if tau > 0. {
                        color = color.lerp(tint * (1. + tau.ln_1p()), 1. - (-tau).exp());
                    }
                }
                color
            })
            .collect();
        im.map(|x, y| {
            let u = (x / 3.).min((VW - 1) as f64);
            let v = (y / 3.).min((VH - 1) as f64);
            let i = u as usize + v as usize * VW;
            let j = (i + VW).min(rgb.len() - 1);
            let row = |i: usize| rgb[i].lerp(rgb[(i + 1).min(rgb.len() - 1)], u.fract() as f32);
            row(i).lerp(row(j), v.fract() as f32)
        });
    }
}
fn orbit(s: &Setup) -> Frame {
    let mut volume = (s.mode == 2).then(|| Volume(vec![0.; VW * VH * DEPTH]));
    let p = &s.values;
    let key = s.study.as_str();
    let (a, b) = (p[3].to_radians(), p[4].to_radians());
    let view = |r: P| {
        let q = V::from_angle(a).rotate(r.truncate());
        v(480., 240.)
            + v(q.x, q.y * b.sin() - r.z * b.cos())
                * match key {
                    "aurora" => 94.,
                    "mirrortrap" => 305.,
                    "exb" => 78.,
                    _ => 124.,
                }
    };
    let mag = |r: P| {
        let d = r.truncate().length().max(0.25);
        let phi = dvec3(-r.y, r.x, 0.) / d;
        let vec = match key {
            "tokamak" => {
                phi * 1.9 / d
                    + p[5] * 0.5 * (P::Z * (d - 1.9) - r.truncate().extend(0.) * r.z / d) / d
            }
            "mirrortrap" => dvec3(1. + p[5] * r.x * r.x, -p[5] * r.x * r.y, -p[5] * r.x * r.z),
            "aurora" => {
                let q = r.length().max(0.72);
                (3. * r * r.z / q.powi(2) - P::Z) * (1. + p[5]) / q.powi(3)
            }
            _ => P::X,
        };
        vec * p[1]
    };
    let e = if key == "exb" { P::Y * p[5] } else { P::ZERO };
    let mut im = Image::new();
    if key == "aurora" {
        im.map(|x, y| {
            let r = v(x - 480., y - 240.).length() / 72.;
            ICE * ((-((r - 1.) * 21.).powi(2)).exp() * 0.42 + if r < 1. { 0.025 } else { 0. })
                as f32
        });
    }
    let n = (p[0] * 64.).ceil() as usize;
    let h = p[0] / n.max(1) as f64;
    let mut mean = 0.;
    let mut curve = vec![];
    let mut visible = 0;
    for i in 0..96 {
        let phase = TAU * noise(i + 332);
        let pitch = p[2].to_radians() * (0.8 + noise(i + 99) * 0.4);
        let radius = 0.12 + noise(i + 1) * 0.38;
        let mut r = match key {
            "tokamak" => dvec3(1.9 + radius, 0., 0.),
            "aurora" => {
                let u = V::from_angle(phase) * (1.65 + radius);
                u.extend(0.)
            }
            _ => dvec3(
                if key == "helix" { -2.5 } else { 0. },
                radius * phase.cos() * 0.42,
                radius * phase.sin() * 0.42,
            ),
        };
        let axis = mag(r).normalize();
        let spin = axis.any_orthonormal_vector();
        let dir = if i % 2 == 0 && key != "helix" {
            -1.
        } else {
            1.
        };
        let mut u = (axis * dir * pitch.cos()
            + (spin * phase.cos() + axis.cross(spin) * phase.sin()) * pitch.sin())
            * (0.38 + 0.42 * noise(i + 52));
        let mut prev = view(r);
        for j in 0..=n {
            if j > 0 {
                u = boris(u, mag(r), e, h);
                r += u * h;
            }
            let q = view(r);
            if i == 0 {
                curve.push(r.length())
            }
            let t = j as f64 / n.max(1) as f64;
            let col = if s.mode == 1 {
                ICE.lerp(GOLD, (u.length_squared() * 1.4).min(1.) as f32)
            } else if key == "aurora" {
                hue(0.36 + 0.34 * radius)
            } else {
                ICE.lerp(Color::new(0.53, 0.18, 1.), (radius * 1.75) as f32)
            };
            if let Some(vol) = volume.as_mut() {
                let depth = V::from_angle(a).rotate(r.truncate()).y * b.cos() + r.z * b.sin();
                if j > 0 {
                    vol.deposit(q, depth, h);
                }
            } else {
                im.line(prev, q, col * (0.026 + 0.39 * t.powi(4)) as f32);
            }
            if j == n || (key == "aurora" && r.length() <= 0.77) {
                if volume.is_none() {
                    im.light(q, 1.65, col * 2.);
                    im.light(q, 6., col * 0.09);
                }
                visible += 1;
                break;
            }
            if r.length() > 7. {
                break;
            }
            prev = q;
        }
        mean += u.length_squared() / 192.;
    }
    if let Some(vol) = volume {
        vol.resolve(&mut im)
    }
    Frame::new(
        im,
        "Boris integration   ·   normalized units   ·   drag to orbit",
        "Particle 1 · radius",
        "0",
        format!("{:.2}", p[0]),
        curve,
    )
    .output("Mean kinetic energy", mean)
    .output("Retained samples", visible as f64)
    .metric("Mean kinetic", format!("{mean:.5}"))
    .metric("Retained", format!("{visible} / 96"))
}
const M: usize = 128;
const N: usize = 2048;
fn poisson(x: &[f64]) -> ([f64; M], [f64; M]) {
    let mut den = [0.; M];
    for &q in x {
        let j = q as usize % M;
        den[j] += (1. - q.fract()) * M as f64 / N as f64;
        den[(j + 1) % M] += q.fract() * M as f64 / N as f64;
    }
    let mut edges = [0.; M];
    let mut val = 0.;
    for (j, &density) in den.iter().enumerate() {
        val += (1. - density) * TAU / M as f64;
        edges[j] = val;
    }
    let avg = edges.iter().sum::<f64>() / M as f64;
    (
        std::array::from_fn(|j| 0.5 * (edges[j] + edges[(j + M - 1) % M]) - avg),
        den,
    )
}
fn pic(s: &Setup) -> Frame {
    let p = &s.values;
    let mut x = [0.; N];
    let mut u = [0.; N];
    for j in 0..N {
        let q = (j / 2) as f64 * 2. / N as f64;
        x[j] = ((q + p[3] * (TAU * q).sin() / TAU) * M as f64).rem_euclid(M as f64);
        u[j] = p[1] * if j % 2 == 0 { 1. } else { -1. }
            + p[2] * (noise(j as u32) - 0.5) * 12f64.sqrt();
    }
    let count = (p[0] * 20.).round() as usize;
    let mut history = vec![];
    let mut im = Image::new();
    let mut peak = 0.;
    let mut density = Vec::new();
    for k in 0..=count {
        let (field, den) = poisson(&x);
        history.push(field.iter().map(|q| q * q).sum::<f64>() / (2. * M as f64));
        if s.mode == 1 {
            // Include the periodic endpoint, then reconstruct in space and time.
            density.extend_from_slice(&den);
            density.push(den[0]);
        }
        if k == count {
            peak = den.into_iter().fold(0., f64::max);
            break;
        }
        for j in 0..N {
            let a = x[j] as usize % M;
            let force = field[a] + x[j].fract() * (field[(a + 1) % M] - field[a]);
            u[j] -= force * if k == 0 { 0.025 } else { 0.05 };
            x[j] = (x[j] + u[j] * 0.05 * M as f64 / TAU).rem_euclid(M as f64);
        }
    }
    if s.mode == 0 {
        for j in 0..N {
            let q = v(x[j] * 7.5, 240. - u[j] * 105.);
            let c = if j % 2 == 0 { ICE } else { GOLD };
            im.light(q, 1.6, c * 1.5);
            im.light(q, 6.5, c * 0.05);
        }
    } else {
        if count == 0 {
            density.extend_from_within(..);
        }
        im.map(|x, y| {
            let deviation = interp(
                &density,
                M + 1,
                count.max(1) + 1,
                x * M as f64 / WIDTH as f64,
                y * count as f64 / 479.,
            ) - 1.;
            let col = if deviation > 0. { GOLD } else { ICE };
            col * (1.8 * deviation.abs()) as f32
        });
    }
    let energy = *history.last().unwrap();
    Frame::new(
        im,
        if s.mode == 0 {
            "Position →   ·   velocity ↑   ·   color tracks the original streams"
        } else {
            "Position →   ·   time ↓   ·   amber above mean density"
        },
        "Mean field energy",
        "0",
        format!("{} ωₚ⁻¹", p[0]),
        history,
    )
    .output("Field energy", energy)
    .output("Peak n / n₀", peak)
    .metric("Field energy", format!("{energy:.6}"))
    .metric("Peak density", format!("{peak:.3} ×"))
}
pub fn render(s: &Setup) -> Frame {
    if s.study == "debye" {
        let d =
            (8.8541878128e-12 * s.values[0] / (1.602176634e-19 * s.values[1] * 1e16)).sqrt() * 1e6;
        let mut im = Image::new();
        let phi = |r: f64| (-r / d).exp() / r.max(1.);
        im.map(|x, y| {
            let r = v(x - 480., y - 240.).length();
            let c = if s.mode == 0 {
                phi(r) * 85.
            } else {
                (-r / d).exp()
            };
            ICE * c as f32 + GOLD * (-((r - d) / 1.5).powi(2)).exp() as f32
        });
        return Frame::new(
            im,
            "Gold circle at one Debye length   ·   960 µm wide",
            "Potential / bare potential",
            "0",
            "480 µm",
            sample(|u| (-480. * u / d).exp()),
        )
        .output("Debye length · µm", d)
        .metric("Debye length", format!("{d:.2} µm"));
    }
    if matches!(s.study.as_str(), "oscillation" | "twostream") {
        pic(s)
    } else {
        orbit(s)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn magnetic_work() {
        let mut u = P::X;
        for _ in 0..2000 {
            u = boris(u, P::Z * 7., P::ZERO, 0.02)
        }
        assert!((u.length() - 1.).abs() < 1e-12)
    }
    #[test]
    fn neutrality() {
        let (e, n) = poisson(&std::array::from_fn::<_, N, _>(|i| noise(i as u32) * 128.));
        assert!((n.iter().sum::<f64>() - 128.).abs() < 1e-9);
        assert!(e.iter().sum::<f64>().abs() < 1e-8);
    }
}
