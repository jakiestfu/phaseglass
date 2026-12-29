use super::*;
use crate::waves::fft;
pub(super) const S: usize = 128;
// Quantum packets and FEL rows retain their own 128-cell vertical grid.
const SIDE: usize = 256;
pub(super) const COUNT: usize = SIDE * SIDE;
const PITCH: f64 = 5e-6;
pub(super) fn catalog(out: &mut Vec<Lab>) {
    for (id, name, hint) in [
        (
            "iris",
            "Aperture studio",
            "Carve a new pupil into the left plane. Drag the detector on the right to refocus.",
        ),
        (
            "vortex",
            "Vortex light",
            "Change the winding number. Paint a phase defect to split a high-order vortex.",
        ),
        (
            "pair",
            "Vortex interference",
            "Superpose two beams with opposite winding. Slide their relative phase to rotate the petals or unbalance their amplitudes.",
        ),
        (
            "bessel",
            "Bessel needle",
            "An axicon turns a Gaussian into concentric rings. Block the core and move downstream.",
        ),
        (
            "airy",
            "Airy caustic",
            "A cubic phase plate forms an Airy pattern in the Fourier plane. Drag to defocus.",
        ),
        (
            "holo",
            "Off-axis hologram",
            "Recover two point sources from interference with a tilted reference wave.",
        ),
        (
            "scatter",
            "Speckle cinema",
            "Watch coherent grains shift as the random phase screen moves.",
        ),
        (
            "slm",
            "Phase modulator",
            "Program a phase grating on the left and resolve its diffraction orders on the right.",
        ),
    ] {
        let mut l = lab(
            "Wave optics",
            &format!("wave-{id}"),
            name,
            hint,
            "Scalar paraxial diffraction · 256² periodic grid. Left shows the complex pupil. Right shows relative intensity or phase, normalized per frame.",
            vec![
                slider(
                    "Plane · mm",
                    1.,
                    620.,
                    match id {
                        "airy" => 2.,
                        "holo" => 86.7,
                        "bessel" => 22.,
                        _ => 42.,
                    },
                ),
                slider("Wavelength · nm", 400., 700., 470.),
                slider("Pupil radius", 0.12, 0.95, 0.69),
                slider("Phase depth", 0., 4., 1.),
                slider("Winding", -8., 8., 3.),
                slider(
                    "Screen drift",
                    0.,
                    1.,
                    if id == "scatter" { 0.3 } else { 0. },
                ),
            ],
        );
        l.controls[4].step = 1.;
        l.tools = &["Block", "Open", "Phase", "Erase", "Pan"];
        l.modes = &["Fresnel", "Fraunhofer", "Phase"];
        if id == "pair" {
            l.controls.extend([
                slider("Relative phase · rad", -PI, PI, 0.),
                slider("Amplitude ratio", 0., 1., 1.),
            ]);
            l.preset.values.extend([0., 1.]);
            l.preset.values[5] = 0.15;
        }
        if matches!(id, "slm" | "vortex" | "pair") {
            l.preset.mode = 1
        }
        out.push(l)
    }
}
pub(crate) fn fft2(z: &mut [V], n: usize, inverse: bool) {
    for row in z.chunks_exact_mut(n) {
        fft(row, inverse)
    }
    let mut col = vec![V::ZERO; z.len() / n];
    for x in 0..n {
        for (y, a) in col.iter_mut().enumerate() {
            *a = z[y * n + x]
        }
        fft(&mut col, inverse);
        for (y, a) in col.iter().enumerate() {
            z[y * n + x] = *a
        }
    }
}
pub(super) fn coord(i: usize, n: usize) -> V {
    (v((i % n) as f64, (i / n) as f64) + V::splat(0.5) - v(n as f64, S as f64) * 0.5) / 64.
}
pub(super) fn frequency(i: usize, n: usize) -> V {
    let k = |i: usize, n: usize| ((i + n / 2) % n) as f64 / n as f64 - 0.5;
    v(k(i % n, n), k(i / n, S)) * TAU
}
pub(super) fn sample(g: &[V], q: V, n: usize) -> V {
    let d = (q * 64. + v(n as f64, S as f64) * 0.5 - V::splat(0.5))
        .clamp(V::ZERO, v(n as f64 - 1.001, S as f64 - 1.001));
    let i = d.x as usize + d.y as usize * n;
    let row = |k: usize| g[k].lerp(g[k + 1], d.x.fract());
    row(i).lerp(row(i + n), d.y.fract())
}
pub(super) fn stroke(cam: Camera, s: &Stroke, offset: V, mut f: impl FnMut(usize, f64), n: usize) {
    let a = cam.plane(CENTER + s.a * 240.) - offset;
    let d = cam.plane(CENTER + s.b * 240.) - offset - a;
    for i in 0..n * S {
        let q = coord(i, n) - a;
        let len =
            (q - d * (q.dot(d) / d.length_squared().max(1e-10)).clamp(0., 1.)).length() / s.radius;
        if len < 1. {
            f(i, 1. - len * len)
        }
    }
}
// Sample the swept brush as a capsule. Fractional transmission at its
// boundary prevents binary stair steps entering the propagated field.
pub(super) fn paint(w: &mut World, s: &Stroke) {
    let cam = Camera::new(&w.c);
    let a = cam.plane(CENTER + s.a * 240.) + V::X;
    let b = cam.plane(CENTER + s.b * 240.) + V::X;
    let d = b - a;
    let scale = SIDE as f64 * 0.5;
    let pad = V::splat(s.radius + 1. / scale);
    let lo = ((a.min(b) - pad + V::ONE) * scale).max(V::ZERO).as_uvec2();
    let hi = ((a.max(b) + pad + V::ONE) * scale)
        .ceil()
        .min(V::splat(SIDE as f64))
        .max(V::ZERO)
        .as_uvec2();
    for y in lo.y as usize..hi.y as usize {
        for x in lo.x as usize..hi.x as usize {
            let i = y * SIDE + x;
            let q = position(i) - a;
            let dist = (q - d * (q.dot(d) / d.length_squared().max(1e-18)).clamp(0., 1.)).length();
            let f = (0.5 + (s.radius - dist) * scale).clamp(0., 1.);
            if f == 0. {
                continue;
            }
            let m = &mut w.mask[i];
            match s.tool.as_str() {
                "Block" => m.x = m.x.min(-f),
                "Open" => m.x = m.x.max(f),
                "Phase" => {
                    m.y = (m.y + (1. - (dist / s.radius).powi(2)).max(0.) * s.strength)
                        .rem_euclid(TAU)
                }
                "Erase" => *m *= 1. - f,
                _ => (),
            }
        }
    }
}
fn position(i: usize) -> V {
    (v((i % SIDE) as f64, (i / SIDE) as f64) + V::splat(0.5)) * (2. / SIDE as f64) - V::ONE
}
pub(super) fn upgrade_mask(mask: &mut Vec<V>) {
    if mask.len() == S * S {
        *mask = (0..COUNT)
            .map(|i| mask[(i / SIDE / 2) * S + (i % SIDE) / 2])
            .collect();
    }
}
fn pupil(w: &World) -> Vec<V> {
    let p = &w.c.values;
    let t = w.tick as f64 * p[5] * 0.07;
    let rotation = V::from_angle(t);
    (0..COUNT)
        .map(|i| {
            let q = rotation.rotate(position(i));
            let r = q.length();
            let m = w.mask[i];
            if m.x <= -1. || m.x <= 0. && r > p[2] + 0.005 {
                return V::ZERO;
            }
            let aperture = ((p[2] - r) * (SIDE as f64 / 2.) + 0.5).clamp(0., 1.);
            let mut a = (-1.7 * r * r).exp() * (aperture * (1. - m.x.abs()) + m.x.max(0.));
            let phase = match w.key() {
                "wave-pair" => {
                    let angle = q.to_angle() * p[4];
                    let amplitude = a * (r / p[2]).min(1.).powf(p[4].abs() * 0.5);
                    let field = V::from_angle(angle) + p[7] * V::from_angle(p[6] - angle);
                    return field.rotate(V::from_angle(m.y + p[3] * r * r)) * amplitude;
                }
                "wave-vortex" => {
                    a *= r.powf(0.5 * p[4].abs());
                    p[4] * q.to_angle()
                }
                "wave-bessel" => -85. * r,
                "wave-airy" => 80. * (q.x.powi(3) + q.y.powi(3)),
                "wave-slm" => 2.4 * (42. * q.x + t).sin() * (28. * q.y).cos(),
                "wave-scatter" => 3. * (noise(i) * TAU + t * (0.5 + noise(i + 24000))).sin(),
                "wave-holo" => {
                    let reference = V::from_angle(72. * q.x);
                    let a1 = V::from_angle(-28. * (q - v(-0.16, 0.18)).length_squared());
                    let a2 = V::from_angle(-28. * (q - v(0.12, -0.14)).length_squared());
                    a *= (reference + 0.45 * (a1 + a2)).length_squared() * 0.25;
                    72. * q.x
                }
                _ => 0.,
            };
            V::from_angle(phase * p[3] + m.y) * a
        })
        .collect()
}
pub(super) fn propagate(input: &[V], factor: f64, far: bool) -> Vec<V> {
    let mut g = input.to_vec();
    if far {
        g.rotate_left(COUNT / 2);
        for row in g.chunks_exact_mut(SIDE) {
            row.rotate_left(SIDE / 2)
        }
    }
    fft2(&mut g, SIDE, false);
    if far {
        g.rotate_left(COUNT / 2);
        for row in g.chunks_exact_mut(SIDE) {
            row.rotate_left(SIDE / 2)
        }
    } else {
        for (i, z) in g.iter_mut().enumerate() {
            *z = z.rotate(V::from_angle(
                -factor * {
                    let k = |x: usize| TAU * (((x + SIDE / 2) % SIDE) as f64 / SIDE as f64 - 0.5);
                    k(i % SIDE).powi(2) + k(i / SIDE).powi(2)
                },
            ))
        }
        fft2(&mut g, SIDE, true)
    }
    g
}
pub(super) fn phasor(z: V) -> Color {
    hue(z.to_angle() / TAU + 0.54) * 0.84 + WHITE * 0.16
}
// Zero-padding samples the narrow central orders more densely. Shift the
// input to avoid a spurious alternating phase in complex interpolation.
fn fourier_crop(a: &[V]) -> Vec<V> {
    // Each pass reads columns and writes contiguous rows, transposing twice.
    // This keeps the 4x padded field, sample centres and FFT arithmetic intact.
    // No two workers write the same row.
    fn pass(input: &[V]) -> Vec<V> {
        const N: usize = 4 * SIDE;
        const STRIP: usize = SIDE / 8;
        let mut result = vec![V::ZERO; COUNT];
        std::thread::scope(|scope| {
            for (block, chunk) in result.chunks_mut(STRIP * SIDE).enumerate() {
                scope.spawn(move || {
                    let mut scratch = vec![V::ZERO; N];
                    for (i, dst) in chunk.chunks_exact_mut(SIDE).enumerate() {
                        let x = block * STRIP + i;
                        scratch.fill(V::ZERO);
                        for y in 0..SIDE {
                            scratch[(y + N - SIDE / 2) % N] = input[y * SIDE + x];
                        }
                        fft(&mut scratch, false);
                        dst[..SIDE / 2].copy_from_slice(&scratch[N - SIDE / 2..]);
                        dst[SIDE / 2..].copy_from_slice(&scratch[..SIDE / 2]);
                    }
                });
            }
        });
        result
    }
    pass(&pass(a))
}
// Interpolate complex amplitudes before phase, intensity or display mapping.
// A separable cubic avoids the repeated dark seams of linear interpolation.
fn reconstruct(grid: &[V], q: V) -> V {
    let uv = ((q + V::ONE) * (SIDE as f64 * 0.5) - V::splat(0.5))
        .clamp(V::ONE, V::splat(SIDE as f64 - 2.001));
    let index = uv.x as usize + SIDE * uv.y as usize;
    let cubic = |a: V, b: V, c: V, d: V, t: f64| {
        b + 0.5 * t * ((c - a) + t * ((2. * a - 5. * b + 4. * c - d) + t * (3. * (b - c) + d - a)))
    };
    let row = |i: usize| cubic(grid[i - 1], grid[i], grid[i + 1], grid[i + 2], uv.x.fract());
    cubic(
        row(index - SIDE),
        row(index),
        row(index + SIDE),
        row(index + 2 * SIDE),
        uv.y.fract(),
    )
}
// A continuous cyclic transfer function. Phase wraps at the same color.
fn phase_light(z: V) -> Color {
    let u = z.as_vec2().normalize_or_zero();
    let rgb = glam::vec3(
        0.5 + 0.5 * u.x,
        0.5 + 0.5 * (-0.5 * u.x + 0.8660254 * u.y),
        0.5 + 0.5 * (-0.5 * u.x - 0.8660254 * u.y),
    );
    rgb * rgb * glam::vec3(1.25, 1., 1.45) + glam::vec3(0.025, 0.035, 0.095)
}
pub(super) fn render(w: &World, im: &mut Image) -> String {
    let cam = Camera::new(&w.c);
    let p = &w.c.values;
    let a = pupil(w);
    let far = w.c.mode == 1;
    let mut b = if far && w.key() != "wave-slm" {
        fourier_crop(&a)
    } else {
        propagate(
            &a,
            p[0] * p[1] * 1e-12 / (2. * TAU * PITCH * PITCH),
            far || w.key() == "wave-airy",
        )
    };
    if w.key() == "wave-airy" && !far {
        b = propagate(&b, p[0] * p[1] * 1e-12 / (2. * TAU * PITCH * PITCH), false)
    }
    let peak = |a: &[V]| a.iter().map(|z| z.length_squared()).fold(1e-12, f64::max);
    let (ap, bp) = (peak(&a), peak(&b));
    let color = spectrum(p[1]);
    sampled(im, 1, |pix| {
        let q = cam.plane(pix);
        if q.x.abs() > 2. || q.y.abs() > 1. {
            return Color::ZERO;
        }
        if q.x < 0. {
            let z = reconstruct(&a, q + V::X);
            let amplitude = (z.length_squared() / ap).sqrt() as f32;
            if w.technical {
                phasor(z) * (0.32 * amplitude)
            } else {
                phase_light(z) * amplitude * 0.76
            }
        } else {
            let factor = if far && matches!(w.key(), "wave-vortex" | "wave-pair") {
                0.54
            } else {
                1.
            };
            // Doubling the pupil sampling leaves its physical width fixed.
            // Preserve the angular range of Fourier views and the full
            // physical extent of spatial Fresnel views.
            let extent = if far || w.key() == "wave-airy" {
                0.5
            } else {
                1.
            };
            let z = reconstruct(&b, (q - V::X) * (extent * factor));
            let f = (z.length_squared() / bp).max(0.) as f32;
            let col = if w.c.mode == 2 {
                if w.technical {
                    phasor(z)
                } else {
                    phase_light(z)
                }
            } else {
                color * 0.78 + ICE * 0.19 + WHITE * 0.08
            };
            if w.technical {
                col * f.powf(0.64) * 1.31 + WHITE * f.powi(2) * 1.6
            } else {
                col * f.powf(0.58) * 1.7 + WHITE * f.powi(2) * 2.
            }
        }
    });
    im.line(cam.screen(-V::Y), cam.screen(V::Y), WHITE * 0.24);
    format!(
        "Pupil  ·  {} nm      /      {}",
        p[1].round(),
        if far {
            "Fourier plane".into()
        } else {
            format!("{:0.0} mm", p[0])
        }
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cropped_transform_matches_direct_sums() {
        let input: Vec<_> = (0..COUNT)
            .map(|i| V::from_angle(3. * position(i).x))
            .collect();
        let crop = fourier_crop(&input);
        for (x, y) in [
            (0, 0),
            (SIDE / 2, SIDE / 2),
            (SIDE - 1, SIDE / 2 + 1),
            (79, 39),
        ] {
            let k = v(x as f64, y as f64) - V::splat(SIDE as f64 * 0.5);
            let exact: V = input
                .iter()
                .enumerate()
                .map(|(i, z)| {
                    let p = v((i % SIDE) as f64, (i / SIDE) as f64) - V::splat(SIDE as f64 * 0.5);
                    z.rotate(V::from_angle(-TAU * k.dot(p) / (4 * SIDE) as f64))
                })
                .sum();
            assert!(exact.distance(crop[x + y * SIDE]) < 1e-7);
        }
    }
}
