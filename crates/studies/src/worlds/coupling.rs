//! Coupling uses one frozen grid per step. Feedback is explicitly delayed.
use super::*;
use flow::{X, Y, coord};
pub(super) fn catalog(out: &mut Vec<Lab>) {
    for (id, name, hint, links) in [
        (
            "bloom",
            "Thermal blooming",
            "Raise the coupling and watch absorbed light defocus its own path.",
            vec![[4, 1], [0, 0]],
        ),
        (
            "chop",
            "Pulsed thermal blooming",
            "Shorten the duty cycle and watch the index relax between pulses. Compare the optical power and temperature displays.",
            vec![[4, 1], [0, 0]],
        ),
        (
            "adaptive",
            "Adaptive mirror",
            "Raise correction to pre-steer a ray fan through a changing index map.",
            vec![[0, 0], [1, 0]],
        ),
        (
            "trap",
            "Optical tweezers",
            "Move the beam height to pull a tracer cloud toward the focus.",
            vec![[4, 3]],
        ),
        (
            "bottle",
            "Magnetic bottle",
            "Paint charge in the coil field. Reverse a coil to change the transverse force.",
            vec![[3, 2], [2, 1]],
        ),
        (
            "stellar",
            "Stellar atmosphere",
            "Use convection to distort a sheet of starlight. Compare power and temperature.",
            vec![[0, 0], [1, 0], [0, 4]],
        ),
        (
            "blank",
            "Empty scene",
            "Build a new experiment with emitters, walls, coils and field links.",
            vec![],
        ),
    ] {
        let mut l = gas::scene(id, name, hint);
        l.group = "Coupled fields";
        l.preset.links = links;
        if id == "chop" {
            l.controls.extend([
                slider("Period · ticks", 8., 120., 48.),
                slider("Duty cycle", 0.05, 1., 0.32),
            ]);
            l.controls[5].step = 1.;
            l.preset.values.extend([48., 0.32]);
        }
        if id == "trap" {
            l.preset.values[4] = 0.56
        }
        if id == "adaptive" {
            l.controls.push(slider("Correction", 0., 1., 0.6));
            l.preset.values.push(0.6)
        }
        if id == "bottle" {
            for x in [-0.68, 0.68] {
                l.preset.objects.push(object("Coil", x, 0.42, 2.))
            }
            l.preset.mode = 6;
            l.model = "Planar charged flow · prescribed perpendicular magnetic field rotates velocity. This reduced model omits kinetic mirror trapping."
        }
        out.push(l)
    }
    for (id, name, hint) in [
        (
            "fel-path",
            "FEL beamline",
            "Sweep the RF phase, then adjust dispersion downstream of the undulator.",
        ),
        (
            "fel-chirp",
            "FEL pulse compressor",
            "Apply a quadratic phase to the FEL exit pulse. Match dispersion to concentrate its power and watch the peak gain.",
        ),
    ] {
        let mut l = lab(
            "Coupled fields",
            id,
            name,
            hint,
            "Tracked accelerator → time-dependent scaled 1D seeded FEL → envelope dispersion. Vertical axis is propagation through a normalized dispersive line.",
            vec![
                slider("RF phase · °", -25., 30., 14.),
                slider("Voltage · MV", 80., 210., 125.),
                slider("Compressor · mm", -95., 35., -49.),
                slider("Undulator K", 0.5, 2.4, 1.35),
                slider("Length · m", 0., 8., 3.8),
                slider("Dispersion", -160., 160., 50.),
            ],
        );
        if id == "fel-chirp" {
            l.controls
                .push(slider("Chirp · rad / 100 cells²", -2., 2., 0.8));
            l.preset.values.push(0.8);
            l.preset.values[5] = -60.;
            l.preset.mode = 1;
        }
        l.tools = &["Pan"];
        l.modes = &["Phase", "Power"];
        out.push(l);
    }
}
fn source(c: Cell, i: usize) -> f64 {
    [c.heat, c.density, c.charge, c.magnetic, c.light][i]
}
fn input(w: &World, i: usize, target: usize) -> f64 {
    w.c.links
        .iter()
        .filter(|p| p[1] == target)
        .map(|p| source(w.grid[i], p[0]) * if p == &[0, 0] { -1. } else { 1. })
        .sum::<f64>()
        * w.c.values[1]
}
fn index(w: &World, i: usize) -> f64 {
    let a = w.c.material;
    let nm = w.c.values[2];
    (a[0] + a[1] * ((550. / nm).powi(2) - 1.) + 0.034 * (w.grid[i].index + input(w, i, 0))).max(0.5)
}
fn gate(w: &World) -> f64 {
    if w.key() != "gas-chop" {
        return 1.;
    }
    let duration = w.c.values[5].round();
    let on = (w.tick as f64 % duration) < (duration * w.c.values[6]).round().max(1.);
    if on { w.c.values[0] } else { 0. }
}
fn fan(w: &World, mut ray: impl FnMut(usize, V, V, f64)) {
    let p = &w.c.values;
    let gradient = |x: usize, y: f64| {
        let k = x + X * (((y + 1.) * 32.) as usize).clamp(1, Y - 2);
        16. * (index(w, k + X) - index(w, k - X)) / index(w, k)
    };
    let laser =
        w.c.objects
            .iter()
            .filter(|o| o.kind == "Laser")
            .map(|o| (o.pos.x, o.pos.y, o.yaw, o.radius, o.power.max(0.)));
    let base =
        (!w.c.links.is_empty() && !matches!(w.key(), "gas-bottle" | "gas-blank")).then_some((
            -2.,
            p[3],
            0.,
            if w.key() == "gas-trap" { 0.42 } else { 0.18 },
            gate(w),
        ));
    for (x, y, yaw, r, power) in laser.chain(base) {
        if power <= 0. {
            continue;
        }
        for j in 0..56 {
            let h = (j as f64 - 27.5) / 28.;
            let mut q = v(x, y + r * h);
            let mut slope = yaw.tan().clamp(-2., 2.) - r * h * p[4];
            if w.key() == "gas-adaptive" {
                let aberration: f64 = (0..X)
                    .map(|k| gradient(k, q.y) * (X - k) as f64 / X as f64 / 32.)
                    .sum();
                slope -= p[5] * aberration
            }
            for k in (((x + 2.) * 32.) as usize)..X {
                if q.y.abs() >= 1. {
                    break;
                }
                let i = k + (((q.y + 1.) * 32.) as usize).min(Y - 1) * X;
                if w.grid[i].wall {
                    break;
                }
                slope += gradient(k, q.y) / 32.;
                let a = q;
                q += v(1., slope) / 32.;
                ray(i, a, q, (-1.7 * h * h).exp() * power)
            }
        }
    }
}
pub(super) fn step(w: &mut World) {
    if w.key() == "gas-shock" {
        return;
    }
    let mut light = vec![0.; N];
    fan(w, |i, _, _, g| light[i] += g * 0.14);
    let mut next = w.grid.clone();
    for (i, c) in next.iter_mut().enumerate() {
        c.light = light[i].min(20.);
        c.heat = (c.heat + 0.12 * input(w, i, 1) / w.c.material[5]).clamp(-4., 4.);
        c.u = c.u.rotate(V::from_angle(0.06 * c.charge * input(w, i, 2)));
        c.u.y -= input(w, i, 4) * 0.02;
        if i > X && i < N - X && i % X > 0 && i % X < X - 1 {
            let l = |k| input(w, k, 3);
            c.u += 0.18 * v(l(i + 1) - l(i - 1), l(i + X) - l(i - X)) / w.c.material[4];
        }
        c.u = c.u.clamp_length_max(3.);
    }
    w.grid = next;
}
pub(super) fn render(w: &World, im: &mut Image) -> String {
    let text = gas::render(w, im);
    if w.key() == "gas-shock" {
        return text;
    }
    let cam = Camera::new(&w.c);
    if w.c.mode == 0 {
        let c = spectrum(w.c.values[2]) + WHITE * 0.2;
        fan(w, |_, a, b, g| {
            im.line(cam.screen(a), cam.screen(b), c * g as f32 * 0.23)
        });
    }
    for o in &w.c.objects {
        let center = cam.screen(o.pos.truncate());
        let edge = |i: i32| center + V::from_angle(i as f64 * TAU / 80.) * o.radius * cam.zoom;
        for i in 0..80 {
            im.line(edge(i), edge(i + 1), WHITE * 0.26)
        }
        if matches!(o.kind.as_str(), "Jet" | "Laser") {
            im.line(
                center,
                center + V::from_angle(o.yaw) * o.radius * cam.zoom,
                WHITE * 0.72,
            )
        }
    }
    for (i, cell) in w.grid.iter().enumerate() {
        if w.c.mode == 4 {
            let d = index(w, i) - w.c.material[0];
            let a = coord(i);
            im.line(
                cam.screen(a),
                cam.screen(a + V::Y / 32.),
                if d > 0. { GOLD } else { ICE } * (d.abs() * 85.) as f32,
            )
        }
        if cell.density > 0.1 && w.key() == "gas-trap" {
            let a = coord(i) + v(noise(i) - 0.5, noise(i + 10000) - 0.5) / 32.;
            im.light(cam.screen(a), 1.3, GOLD * cell.density as f32)
        }
    }
    if w.key() == "gas-chop" {
        format!(
            "Gate {} · peak ΔT {:.2} · normalized",
            if gate(w) > 0. { "open" } else { "closed" },
            w.grid.iter().map(|c| c.heat).fold(0., f64::max)
        )
    } else {
        text
    }
}
pub(super) struct Source {
    line: line::Line,
    energy: f64,
    pulse: Vec<V>,
}
pub(super) fn beamline(w: &World, im: &mut Image, cache: &mut Option<Source>) -> String {
    let a = &w.c.values;
    let mut line = w.c.accelerator.clone().unwrap_or_default();
    line.values[1].copy_from_slice(&a[..2]);
    line.values[2][0] = a[2];
    line.values[5][0] = a[3];
    line.values[5][2] = a[4];
    // Dispersion and chirp are downstream of the accelerator and FEL.
    if cache.as_ref().is_none_or(|s| s.line != line) {
        let (drive, _) = line.track();
        let pulse = fel::output(&line::workspace(), &drive);
        *cache = Some(Source {
            line,
            energy: drive.energy,
            pulse,
        });
    }
    let Source {
        line,
        energy,
        pulse,
    } = cache.as_ref().unwrap();
    let mev = *energy;
    let peak = pulse
        .iter()
        .map(|a| a.length_squared())
        .fold(1e-16, f64::max);
    let mut spectrum = pulse.clone();
    if let Some(strength) = a.get(6) {
        let energy = spectrum.iter().map(|u| u.length_squared()).sum::<f64>();
        let center = spectrum
            .iter()
            .enumerate()
            .map(|(i, u)| i as f64 * u.length_squared())
            .sum::<f64>()
            / energy.max(1e-18);
        for (i, z) in spectrum.iter_mut().enumerate() {
            *z = z.rotate(V::from_angle(strength * (i as f64 - center).powi(2) / 100.))
        }
    }
    waves::fft(&mut spectrum, false);
    let mut rows = vec![];
    for j in 0..128 {
        let mut z = spectrum.clone();
        for (i, u) in z.iter_mut().enumerate() {
            let k = wave::frequency(i, 256).x;
            *u = u.rotate(V::from_angle(-a[5] * k * k * j as f64 / 127.))
        }
        waves::fft(&mut z, true);
        rows.extend(z)
    }
    let cam = Camera::new(&w.c);
    sampled(im, 1, |pix| {
        let q = cam.plane(pix);
        if q.x.abs() > 2. || q.y.abs() > 1. {
            return Color::ZERO;
        }
        let z = wave::sample(&rows, q, 256);
        let power = (z.length_squared() / peak) as f32;
        let c = if w.c.mode == 0 { wave::phasor(z) } else { ICE };
        c * power.sqrt() * 1.6 + WHITE * power * 0.43
    });
    if w.key() == "fel-chirp" {
        let gain = rows[rows.len() - 256..]
            .iter()
            .map(|z| z.length_squared())
            .fold(0., f64::max)
            / peak;
        return format!(
            "{:.1} MeV · {:.2} nm · exit peak gain {:.2}×",
            mev,
            fel::resonance_nm(mev, line.values[5][1], a[3], 0.),
            gain
        );
    }
    format!(
        "{:0.1} MeV · {:0.2} nm · peak {:0.3e}",
        mev,
        fel::resonance_nm(mev, line.values[5][1], a[3], 0.),
        peak
    )
}
