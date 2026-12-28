//! Cubic nonlinear Schrödinger envelope, periodic time window.
use super::*;
const L: usize = 512;
pub(super) fn catalog(out: &mut Vec<Lab>) {
    for (id, name, beta, gamma, chirp, third) in [
        ("spm", "Kerr broadening", 0., 4., 0., 0.),
        ("soliton", "Bright soliton", -1., 1., 0., 0.),
        ("compress", "Pulse compression", -1., 0.35, 2.8, 0.),
        ("continuum", "Continuum onset", -0.4, 7., 0., 0.065),
        ("mix", "Four-wave mixing", -0.08, 2., 0., 0.),
        ("focus", "Kerr self-focusing", -1., 3., 0., 0.),
    ] {
        let mut l = lab(
            "Nonlinear optics",
            &format!("pulse-{id}"),
            name,
            if id == "focus" {
                "Compare a transverse beam slice and its angular spectrum. Drag vertically to move along the medium."
            } else {
                "Time on the left, spectrum on the right. Drag vertically to inspect a propagation distance."
            },
            "Symmetric split-step cubic NLSE. Normalized length, β₂ and β₃. Instantaneous Kerr response, no Raman, loss or shock term. Spatial case uses one transverse dimension.",
            vec![
                slider("Distance", 0.1, 6., 3.),
                slider("Dispersion β₂", -2., 2., beta),
                slider("Nonlinearity", 0., 9., gamma),
                slider("Chirp", -4., 4., chirp),
                slider("Third order", -0.15, 0.15, third),
                slider("Width · fs", 10., 150., 50.),
                slider("Section", 0., 1., 0.85),
            ],
        );
        l.tools = &["Section", "Pan"];
        l.modes = &["Power", "Phase"];
        out.push(l)
    }
}
fn kick(z: &mut [V], g: f64) {
    for a in z {
        *a = a.rotate(V::from_angle(g * a.length_squared()))
    }
}
pub(super) fn evolve(c: &Config, steps: usize) -> Vec<Vec<V>> {
    let a = &c.values;
    let dz = a[0] / steps as f64;
    let scale = 50. / a[5];
    let dt = 32. / L as f64;
    let mut psi: Vec<_> = (0..L)
        .map(|i| {
            let t = (i as f64 - L as f64 * 0.5) * dt * scale;
            let mut z = V::from_angle(-a[3] * t * t * 0.5) / t.cosh();
            if c.key == "pulse-mix" {
                z = z.rotate(V::from_angle(3. * t) + V::from_angle(-3. * t)) * 0.66
            }
            z
        })
        .collect();
    let phase: Vec<_> = (0..L)
        .map(|i| {
            let k = TAU * (((i + L / 2) % L) as f64 / L as f64 - 0.5) / dt;
            V::from_angle(dz * (a[1] * k * k * 0.5 + a[4] * k.powi(3) / 6.))
        })
        .collect();
    let mut rows = vec![psi.clone()];
    for _ in 0..steps {
        kick(&mut psi, dz * a[2] * 0.5);
        waves::fft(&mut psi, false);
        for (p, f) in psi.iter_mut().zip(&phase) {
            *p = p.rotate(*f)
        }
        waves::fft(&mut psi, true);
        kick(&mut psi, dz * a[2] * 0.5);
        rows.push(psi.clone())
    }
    rows
}
// Moving the cross-section, changing the display or panning does not
// change the underlying solution. Keep one solution outside rewind history.
pub(super) struct Propagation {
    key: String,
    parameters: Vec<f64>,
    rows: Vec<Vec<V>>,
    spectra: Vec<Vec<V>>,
    peaks: [f64; 2],
}
fn solve(c: &Config) -> Propagation {
    let rows = evolve(c, 256);
    let spectra: Vec<_> = rows
        .iter()
        .map(|a| {
            let mut u = a.clone();
            u.rotate_left(L / 2);
            waves::fft(&mut u, false);
            u.rotate_left(L / 2);
            u
        })
        .collect();
    let max = |g: &[Vec<V>]| {
        g.iter()
            .flatten()
            .map(|a| a.length_squared())
            .fold(1e-15, f64::max)
    };
    let peaks = [max(&rows), max(&spectra)];
    Propagation {
        key: c.key.clone(),
        parameters: c.values[..6].to_vec(),
        rows,
        spectra,
        peaks,
    }
}
pub(super) fn render(
    w: &World,
    im: &mut Image,
    detail: usize,
    cache: &mut Option<Propagation>,
) -> String {
    let cam = Camera::new(&w.c);
    if cache
        .as_ref()
        .is_none_or(|p| p.key != w.c.key || p.parameters != w.c.values[..6])
    {
        *cache = Some(solve(&w.c));
    }
    let Propagation {
        rows,
        spectra,
        peaks,
        ..
    } = cache.as_ref().unwrap();
    let n = rows.len() - 1;
    let section = w.c.values[6];
    let k = (section * n as f64) as usize;
    let get = |x: f64, j: usize| {
        let side = usize::from(x > 0.);
        let row = if side == 0 { &rows[j] } else { &spectra[j] };
        let i = 256. + (x + 1. - 2. * side as f64) * if side == 0 { 156. } else { 95. };
        let z = row[i as usize].lerp(row[i as usize + 1], i.fract());
        let power = (z.length_squared() / peaks[side]) as f32;
        let color = if w.c.mode == 1 {
            wave::phasor(z)
        } else if side == 0 {
            ICE.lerp(WHITE, power.sqrt())
        } else {
            hue(0.6 - (x - 1.) * 0.64) + WHITE * 0.12
        };
        (power, color)
    };
    sampled(im, [2, 1, 1][detail], |pix| {
        let q = cam.plane(pix);
        if q.x.abs() >= 2. || q.y.abs() >= 1. {
            return Color::ZERO;
        }
        let t = (q.y + 1.) * 0.5 * n as f64;
        let shade = |j| {
            let (f, c) = get(q.x, j);
            c * f.powf(0.32) * 1.75 + WHITE * f * f * 0.78
        };
        shade(t as usize).lerp(shade((t as usize + 1).min(n)), t.fract() as f32)
    });
    for i in 0..960 {
        let at = |j: f64| {
            let x = j / 240. - 2.;
            let (f, _) = get(x, k);
            cam.screen(v(x, section * 2. - 1. - 0.29 * f.sqrt() as f64))
        };
        im.line(at(i as f64), at(i as f64 + 1.), WHITE * 0.8)
    }
    let peak = rows[k]
        .iter()
        .map(|a| a.length_squared())
        .fold(0., f64::max);
    format!(
        "z = {:0.2} · peak {:0.3} · normalized power",
        section * w.c.values[0],
        peak
    )
}
