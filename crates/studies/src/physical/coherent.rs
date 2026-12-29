use super::*;
use crate::worlds::fft2;
fn frequency(index: usize, n: usize) -> f64 {
    ((index + n / 2) % n) as f64 - n as f64 / 2.
}
fn position(index: usize, n: usize) -> V {
    v((index % n) as f64, (index / n) as f64) - V::splat((n as f64 - 1.) / 2.)
}
fn bilinear(field: &[V], n: usize, q: V) -> V {
    let q = q.clamp(V::ZERO, V::splat(n as f64 - 1.0001));
    let i = q.x as usize + n * q.y as usize;
    let row = |j: usize| field[j].lerp(field[j + 1], q.x.fract());
    row(i).lerp(row(i + n), q.y.fract())
}
const N: usize = 64;
const DX: f64 = 0.25;
fn norm(field: &[V]) -> f64 {
    field.iter().map(|z| z.length_squared()).sum::<f64>() * DX * DX
}
fn prepare(separation: f64, vortices: usize, phase: f64) -> Vec<V> {
    let mut psi = Vec::with_capacity(N * N);
    let mut cores = vec![];
    if vortices > 0 {
        cores.push(V::ZERO);
    }
    for j in 1..vortices {
        cores.push(V::from_angle(TAU * (j - 1) as f64 / (vortices - 1) as f64) * 1.65);
    }
    for i in 0..N * N {
        let q = position(i, N) * DX;
        let cloud = |sign: f64| {
            let local = q - V::X * sign * separation / 2.;
            let mut z = V::from_angle(-sign * separation * 0.55 * q.x)
                * (-local.length_squared() / 6.).exp();
            for core in &cores {
                let r = local - *core;
                z = z.rotate(r / (0.14 + r.length_squared()).sqrt());
            }
            z
        };
        let b = if separation == 0. {
            V::ZERO
        } else {
            cloud(-1.).rotate(V::from_angle(phase))
        };
        psi.push(cloud(1.) + b);
    }
    let amplitude = norm(&psi).sqrt();
    for z in &mut psi {
        *z /= amplitude;
    }
    psi
}
// Strang splitting. Each substep is unitary, including the local nonlinear
// phase kick. Each interval is at most 0.025 oscillator time units.
fn evolve(psi: &mut [V], time: f64, g: f64, trap: f64, rotation: f64) {
    if time == 0. {
        return;
    }
    let steps = (time / 0.025).ceil() as usize;
    let dt = time / steps as f64;
    let kinetic: Vec<_> = (0..N * N)
        .map(|i| {
            let k = v(frequency(i % N, N), frequency(i / N, N)) * TAU / (DX * N as f64);
            V::from_angle(-dt * 0.5 * k.length_squared())
        })
        .collect();
    // Express the rotating quadratic potential in its two angular
    // harmonics. Successive half kicks at each shared endpoint commute.
    let shape: Vec<_> = (0..N * N)
        .map(|i| {
            let q = position(i, N) * DX;
            (0.5 * trap * q.length_squared(), q.rotate(q) * (0.11 * trap))
        })
        .collect();
    for step in 0..=steps {
        let axis = V::from_angle(2. * rotation * step as f64 * dt);
        let h = if step == 0 || step == steps {
            dt * 0.5
        } else {
            dt
        };
        for (z, &(base, ellipse)) in psi.iter_mut().zip(&shape) {
            let potential = base + axis.dot(ellipse) + g * z.length_squared();
            *z = z.rotate(V::from_angle(-h * potential));
        }
        if step == steps {
            break;
        }
        fft2(psi, N, false);
        for (z, &phase) in psi.iter_mut().zip(&kinetic) {
            *z = z.rotate(phase);
        }
        fft2(psi, N, true);
    }
}
pub fn condensate(p: &[f64], mode: usize) -> Frame {
    let [time, sep, count, g, phase, trap, rotation] = params(p);
    let mut psi = prepare(sep, count as usize, phase.to_radians());
    evolve(&mut psi, time, g, trap, rotation);
    let peak = psi.iter().map(|z| z.length_squared()).fold(0., f64::max);
    let rms = (psi
        .iter()
        .enumerate()
        .map(|(i, z)| position(i, N).length_squared() * z.length_squared())
        .sum::<f64>()
        * DX.powi(4))
    .sqrt();
    let mut im = Image::new();
    let at = |x: f64, y: f64| (v(x, y) - CENTER) / 10. + V::splat(31.5);
    im.map(|x, y| {
        let q = at(x, y);
        if q.x < 0. || q.x >= 63. {
            return Color::ZERO;
        }
        let z = bilinear(&psi, N, q);
        let f = (z.length_squared() / peak) as f32;
        match mode {
            0 => {
                VIOLET * f.sqrt() * 0.4
                    + ICE * f * 0.68
                    + GOLD * f.powi(3) * 1.1
                    + WHITE * f.powi(8)
            }
            1 => hue(0.58 + z.to_angle() / TAU) * f.sqrt(),
            _ => ICE * f * 0.31,
        }
    });
    if mode == 2 {
        for j in (10..55).step_by(2) {
            for i in (2..62).step_by(2) {
                let k = j * N + i;
                let flux =
                    |stride: usize| psi[k].perp_dot(psi[k + stride] - psi[k - stride]) / (2. * DX);
                let current = v(flux(1), flux(N)) / peak;
                if current.length() > 0.02 {
                    im.arrow(
                        CENTER + position(k, N) * 10.,
                        current.clamp_length_max(2.) * 9.,
                        JADE,
                    );
                }
            }
        }
    }
    graph(
        im,
        "Prepared vortex cores · column density along the centerline",
        "Density · a₀⁻²",
        ("−8 a₀", "8 a₀"),
        sample(|u| bilinear(&psi, N, v(u * 63., 31.5)).length_squared()),
        &[
            ("Norm", norm(&psi)),
            ("RMS radius · a₀", rms),
            ("Peak density · a₀⁻²", peak),
        ],
    )
}
const SIDE: usize = 128;
// Synthetic calibration object. Regions carry relative proton density,
// longitudinal relaxation (ms), and effective transverse relaxation (ms).
const REGIONS: [[f64; 3]; 5] = [
    [0., 500., 20.],
    [0.9, 420., 34.],
    [0.69, 910., 48.],
    [1., 2600., 110.],
    [0.81, 650., 17.],
];
fn phantom(q: V) -> usize {
    let ellipse = |x, y, w, h| ((q - v(x, y)) / v(w, h)).length_squared() < 1.;
    if !ellipse(0., 0., 0.79, 0.94) {
        return 0;
    }
    if !ellipse(0., 0., 0.73, 0.87) {
        return 1;
    }
    if !ellipse(0., 0., 0.68, 0.82) {
        return 0;
    }
    if ellipse(-0.2, 0.11, 0.16, 0.36) || ellipse(0.2, 0.11, 0.16, 0.36) {
        return 3;
    }
    if ellipse(0., -0.49, 0.165, 0.12) || ellipse(0., 0.67, 0.27, 0.048) {
        return 4;
    }
    if q.y < -0.25 && q.y > -0.31 && q.x.abs() < 0.48 && (q.x * 111.).cos() > 0. {
        return 0;
    }
    2
}
fn echo([density, t1, t2]: [f64; 3], angle: f64, te: f64, tr: f64) -> f64 {
    let e = (-tr / t1).exp();
    density * angle.sin() * (1. - e) / (1. - angle.cos() * e) * (-te / t2).exp()
}
fn acquire(source: &[V], lines: usize, stride: usize) -> (Vec<V>, Vec<V>) {
    let mut k = source.to_vec();
    fft2(&mut k, SIDE, false);
    // ky = 0, +1, −1, +2, −2, ... . Undersampling leaves missing rows
    // at zero, with no interpolation or reconstruction prior.
    for (j, row) in k.chunks_mut(SIDE).enumerate() {
        let signed = frequency(j, SIDE) as i32;
        let ordinal = if signed > 0 {
            signed * 2 - 1
        } else if signed == -64 {
            127
        } else {
            -signed * 2
        };
        if ordinal as usize >= lines || !signed.unsigned_abs().is_multiple_of(stride as u32) {
            row.fill(V::ZERO);
        }
    }
    let mut reconstruction = k.clone();
    fft2(&mut reconstruction, SIDE, true);
    (k, reconstruction)
}
pub fn mri(p: &[f64], mode: usize) -> Frame {
    let [lines, deg, te, tr, field, stride] = params(p);
    let angle = deg.to_radians();
    let larmor = 42.577478 * field;
    let signals = REGIONS.map(|r| echo(r, angle, te, tr) * field / 3.);
    let source: Vec<_> = (0..SIDE * SIDE)
        .map(|i| V::X * signals[phantom(position(i, SIDE) / 64.)])
        .collect();
    let (k, img) = acquire(&source, lines as usize, stride as usize);
    let rms = (source
        .iter()
        .zip(&img)
        .map(|(x, y)| x.distance_squared(*y))
        .sum::<f64>()
        / source.len() as f64)
        .sqrt();
    let mut im = Image::new();
    im.map(|x, y| {
        let left = x < 480.;
        let q = (v(x % 480., y) - V::splat(240.)) / 3.38 + V::splat(63.5);
        if q.min_element() < 0. || q.max_element() >= 127. {
            return Color::ZERO;
        }
        if left && mode == 0 {
            let i = (q.x.round() as usize + 64) % 128 + 128 * ((q.y.round() as usize + 64) % 128);
            let amp = (k[i].length() * 2.).ln_1p() / 8.;
            ICE * (amp as f32).powi(2) + VIOLET * amp as f32 * 0.23 + WHITE * (amp as f32).powi(5)
        } else if left && mode == 2 {
            Color::ZERO
        } else {
            let f = bilinear(if left { &source } else { &img }, SIDE, q).length() as f32;
            WHITE.lerp(ICE, 0.13) * (4.2 * f)
        }
    });
    if mode == 2 {
        let origin = v(232., 230.);
        for i in 0..5 {
            ring(&mut im, origin, v(154., 34. + i as f64 * 26.), ICE * 0.18);
        }
        im.line(origin - 175. * V::Y, origin + 175. * V::Y, WHITE * 0.42);
        for i in 0..32 {
            let a = TAU * i as f64 / 32.;
            let phase = TAU * larmor * te * 1000. + a.sin() * (te / 25.);
            let tip = v(
                phase.cos() * angle.sin(),
                0.38 * phase.sin() * angle.sin() - angle.cos(),
            ) * 143.;
            im.arrow(origin + V::from_angle(a) * 23., tip, JADE * 0.6);
        }
    }
    let caption = [
        "Centered k-space · zero-filled reconstruction",
        "Fully sampled phantom · acquired reconstruction",
        "Illustrative spin fan at echo · acquired reconstruction",
    ][mode];
    graph(
        im,
        caption,
        "Center line · relative signal",
        ("Left", "Right"),
        (0..SIDE).map(|x| img[64 * SIDE + x].length()).collect(),
        &[
            ("Larmor · MHz", larmor),
            ("RMS error", rms),
            ("Contrast", signals[1] - signals[3]),
        ],
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reconstruction_round_trip() {
        let z: Vec<_> = (0..SIDE * SIDE).map(|i| v(noise(i as u32), 0.)).collect();
        let (_, full) = acquire(&z, 128, 1);
        let (_, missing) = acquire(&z, 128, 2);
        assert!(full.iter().zip(&z).all(|(a, b)| a.distance(*b) < 1e-11));
        assert!(missing.iter().zip(&z).any(|(a, b)| a.distance(*b) > 0.2));
    }
    #[test]
    fn unitary_flight() {
        let mut z = prepare(2., 3, 1.);
        evolve(&mut z, 1.2, 90., 0.5, 0.9);
        assert!((norm(&z) - 1.).abs() < 1e-11);
    }
}
