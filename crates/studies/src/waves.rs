//! Complex phasors in Cartesian quadratures. Distances in this module are µm.
use super::*;
fn color(e: V, m: usize, c: Color) -> Color {
    let a = e.length_squared() as f32;
    match m {
        0 => c * a,
        1 => hue(e.y.atan2(e.x) / TAU) * a.sqrt(),
        _ => (if e.x > 0. { ICE } else { GOLD }) * e.x.abs() as f32,
    }
}
fn sinc(x: f64) -> f64 {
    if x.abs() < 1e-9 { 1. } else { x.sin() / x }
}
pub fn michelson(p: &[f64], m: usize) -> Frame {
    let phase = |r: f64| TAU * 2. * (p[1] * 1e6 + p[0]) * (r * 0.05).cos() / p[2];
    let value = |r: f64| 0.5 * (1. + p[3] * phase(r).cos());
    let c = spectrum(p[2]);
    let mut im = Image::new();
    im.map(|x, y| {
        let r = (v(x, y) - v(480., 240.)).length() / 240.;
        let e = (V::X + V::from_angle(phase(r))) * 0.5;
        if m == 0 {
            c * (value(r) * (-0.65 * r * r).exp()) as f32
        } else {
            color(e, m, c) * (-0.6 * r * r).exp() as f32
        }
    });
    Frame::new(
        im,
        if m == 0 {
            "Equal inclination    ·    central section"
        } else {
            "Coherent component    ·    complex amplitude"
        },
        "Detected fraction",
        "−50 mrad",
        "+50 mrad",
        sample(|x| value(2. * x - 1.)),
    )
    .output("On axis · %", 100. * value(0.))
    .metric("On axis", format!("{:.2}%", 100. * value(0.)))
    .metric("One fringe", format!("{:.1} nm", p[2] / 2.))
}
fn ports(a: f64, b: f64, phase: f64) -> [V; 4] {
    let u = V::from_angle(phase) * (1. - a).sqrt();
    let w = V::Y * a.sqrt();
    [
        u,
        w,
        u * (1. - b).sqrt() + w.perp() * b.sqrt(),
        u.perp() * b.sqrt() + w * (1. - b).sqrt(),
    ]
}
pub fn mach(p: &[f64], m: usize) -> Frame {
    let mut im = Image::new();
    let fields = |t: f64| ports(p[1] / 100., p[2] / 100., t);
    let [u, w, a, b] = fields(p[0].to_radians());
    let c = spectrum(p[3]);
    let (s, l, h, d) = (v(270., 365.), v(270., 145.), v(676., 365.), v(676., 145.));
    for (from, to, e) in [
        (v(42., 365.), s, V::X),
        (s, l, w),
        (s, h, u),
        (l, d, w),
        (h, d, u),
        (d, v(920., 145.), a),
        (d, v(676., 25.), b),
    ] {
        let col = color(e, m, c);
        im.beam(from, to, col * 2.);
        let n = (to - from).normalize().perp();
        for j in -10..=10 {
            let t = n * j as f64;
            im.line(from + t, to + t, col * (-0.07 * (j * j) as f32).exp());
        }
    }
    for pt in [s, d, h, l] {
        let e = v(34., -34.);
        im.beam(pt - e, pt + e, WHITE * 0.38);
    }
    for (pt, f) in [(v(920., 145.), a), (v(676., 25.), b)] {
        im.light(pt, 15., color(f, m, c) * 2.);
    }
    Frame::new(
        im,
        "Two coherent paths    ·    right and upper outputs",
        "Right port · power fraction",
        "0°",
        "360°",
        sample(|t| fields(TAU * t)[2].length_squared()),
    )
    .marker(p[0] / 360.)
    .output("Right port · %", a.length_squared() * 100.)
    .output("Upper port · %", b.length_squared() * 100.)
    .metric("Right port", format!("{:.2}%", a.length_squared() * 100.))
    .metric("Upper port", format!("{:.2}%", b.length_squared() * 100.))
}
pub fn vortex(p: &[f64], m: usize) -> Frame {
    let mut im = Image::new();
    let c = spectrum(p[3]);
    let l = p[0].abs();
    let peak = (l / 2.).sqrt();
    let amp = |r: f64| {
        if l == 0. {
            (-r * r).exp()
        } else {
            (r / peak).powi(l as i32) * (peak * peak - r * r).exp()
        }
    };
    im.map(|x, y| {
        let u = v(x - 480., 240. - y) / 88.;
        let f = V::from_angle(p[0] * u.y.atan2(u.x) + p[2].to_radians()) * amp(u.length());
        color(f, [1, 0, 2][m], c)
    });
    Frame::new(
        im,
        "Transverse mode    ·    phase winds around the optical axis",
        "Radial intensity",
        "Axis",
        "3w",
        sample(|x| amp(x * 3.).powi(2)),
    )
    .output("Ring radius · µm", peak * p[1])
    .metric("Ring radius", format!("{:.1} µm", peak * p[1]))
    .metric("Phase winding", format!("{:.0} × 2π", p[0]))
}
pub fn polarization(p: &[f64], m: usize) -> Frame {
    let mut im = Image::new();
    let axis = p[1].to_radians();
    let (slow, fast) = (p[3].to_radians() - axis).sin_cos();
    let e = V::from_angle(p[2].to_radians()) * slow;
    let pass = |a: f64| {
        let (s, c) = (a - axis).sin_cos();
        (V::X * (fast * c) + e * s).length_squared()
    };
    let vec = |t: f64| V::from_angle(axis).rotate(v(fast * t.cos(), e.dot(V::from_angle(-t))));
    let axis = V::from_angle(p[0].to_radians()) * v(1., -1.);
    let center = v(260., 240.);
    im.line(center - 220. * axis, center + 220. * axis, WHITE * 0.52);
    for i in 0..800 {
        let t = i as f64 / 800.;
        let u = vec(t * TAU) * v(1., -1.);
        im.light(center + u * 190., 1.8, ICE * 0.65);
        let x = 525. + t * 395.;
        if m == 0 {
            im.light(v(x, 240. - u.dot(axis) * 170.), 1.8, GOLD * 0.6);
        } else {
            im.light(v(x, 240. - u.x * 170.), 1.8, GOLD * 0.6);
            im.light(v(x, 240. + u.y * 170.), 1.8, ICE * 0.6);
        }
    }
    Frame::new(
        im,
        if m == 0 {
            "Polarization ellipse    ·    analyzer projection vs time"
        } else {
            "Polarization ellipse    ·    X (amber) and Y (blue) vs time"
        },
        "Transmission vs analyzer angle",
        "0°",
        "180°",
        sample(|x| pass(PI * x)),
    )
    .marker(p[0] / 180.)
    .output("Transmission · %", pass(p[0].to_radians()) * 100.)
    .metric(
        "Transmitted",
        format!("{:.2}%", pass(p[0].to_radians()) * 100.),
    )
}
// In-place radix-2 DFT with a normalized inverse.
pub fn fft(x: &mut [V], inverse: bool) {
    let n = x.len();
    assert!(n.is_power_of_two() && n > 1);
    for i in 0..n {
        let j = i.reverse_bits() >> (usize::BITS - n.trailing_zeros());
        if j > i {
            x.swap(i, j)
        }
    }
    let mut k = 2;
    while k <= n {
        let unit = V::from_angle(if inverse { TAU } else { -TAU } / k as f64);
        for group in x.chunks_exact_mut(k) {
            let mut w = V::X;
            for i in 0..k / 2 {
                let a = group[i];
                let b = w.rotate(group[i + k / 2]);
                group[i] = a + b;
                group[i + k / 2] = a - b;
                w = w.rotate(unit);
            }
        }
        k *= 2;
    }
    if inverse {
        for a in x {
            *a /= n as f64
        }
    }
}
const N: usize = 4096;
const DX: f64 = 0.5;
fn transfer(i: usize, lambda: f64, z: f64) -> V {
    let f = i.min(N - i) as f64 / (N as f64 * DX);
    let q = 1. / lambda.powi(2) - f * f;
    if q < 0. {
        V::X * (-TAU * z * (-q).sqrt()).exp()
    } else {
        V::from_angle(TAU * z * (q.sqrt() - 1. / lambda))
    }
}
fn propagate(field: &mut [V], lambda: f64, z: f64) {
    fft(field, false);
    for (i, u) in field.iter_mut().enumerate() {
        *u = transfer(i, lambda, z).rotate(*u)
    }
    fft(field, true);
}
pub fn grating(p: &[f64], m: usize) -> Frame {
    let pitch = p[0];
    let n = p[1] as usize;
    let w = p[2] * pitch / 100.;
    let lambda = p[3] * 0.001;
    let mut field = vec![V::ZERO; N];
    for (i, u) in field.iter_mut().enumerate() {
        let x = (i as f64 - N as f64 * 0.5) * DX;
        for j in 0..n {
            let dx = x - (j as f64 - (n - 1) as f64 * 0.5) * pitch;
            u.x += ((w * 0.5 - dx.abs()) / DX + 0.5).clamp(0., 1.);
        }
    }
    fft(&mut field, false);
    let step: Vec<_> = (0..N)
        .map(|i| transfer(i, lambda, p[4] * 1000. / 319.))
        .collect();
    let c = spectrum(p[3]);
    let mut im = Image::new();
    // Split the inverse transforms by propagation plane. Seed each group
    // using the same sequence of rotations as a serial propagation.
    let mut planes = vec![[V::ZERO; HEIGHT]; 320];
    std::thread::scope(|scope| {
        let step = &step;
        for block in planes.chunks_mut(40) {
            let mut local = field.clone();
            scope.spawn(move || {
                let mut line = vec![V::ZERO; N];
                for plane in block {
                    line.copy_from_slice(&local);
                    fft(&mut line, true);
                    for (j, e) in plane.iter_mut().enumerate() {
                        *e = line[N / 2 + j * 3 - 720];
                    }
                    for (u, w) in local.iter_mut().zip(step) {
                        *u = w.rotate(*u);
                    }
                }
            });
            for _ in 0..40 {
                for (u, w) in field.iter_mut().zip(step) {
                    *u = w.rotate(*u);
                }
            }
        }
    });
    // Interpolate in complex amplitude before converting to display color.
    im.map(|x, y| {
        let i = (x as usize * 319).div_ceil(959);
        if i == 0 {
            return color(planes[0][y as usize], m, c);
        }
        let x0 = (i - 1) * 959 / 319;
        let x1 = i * 959 / 319;
        let t = (x - x0 as f64) / (x1 - x0) as f64;
        color(
            planes[i - 1][y as usize].lerp(planes[i][y as usize], t),
            m,
            c,
        )
    });
    let far = |a: f64| {
        let f = a.sin() / lambda;
        let s = (0..n)
            .map(|i| V::from_angle(TAU * i as f64 * pitch * f))
            .sum::<V>()
            / n as f64;
        s.length_squared() * sinc(PI * w * f).powi(2)
    };
    Frame::new(
        im,
        "Propagation →    ·    720 µm transverse window",
        "Far-field intensity",
        "−6°",
        "+6°",
        sample(|t| far((12. * t - 6.).to_radians())),
    )
    .output("First order · °", (lambda / pitch).asin().to_degrees())
    .output("First order · relative", far((lambda / pitch).asin()))
    .metric(
        "First order",
        format!("{:.2}°", (lambda / pitch).asin().to_degrees()),
    )
}
pub fn hologram(p: &[f64], m: usize) -> Frame {
    let lambda = p[4] * 0.001;
    let depth = p[1] * 1000.;
    let mut im = Image::new();
    let c = spectrum(p[4]);
    let mut u = vec![V::ZERO; N];
    for (i, t) in u.iter_mut().enumerate() {
        let x = (i as f64 - N as f64 / 2.) * DX;
        let point =
            |offset: f64| V::from_angle(TAU / lambda * ((x - offset).hypot(depth) - depth)) * 0.45;
        let r = V::from_angle(TAU * x * p[3].to_radians().sin() / lambda);
        let transmission = (point(-p[2] / 2.) + point(p[2] / 2.) + r).length_squared() / 3.61;
        let pupil = (-((x / 390.).powi(8))).exp();
        *t = r * (transmission * pupil);
    }
    if m == 0 {
        propagate(&mut u, lambda, p[0] * 1000.);
    }
    let series: Vec<_> = u[N / 2 - 480..N / 2 + 480]
        .iter()
        .map(|e| e.length_squared())
        .collect();
    let peak = series.iter().copied().fold(1e-12, f64::max);
    im.map(|x, y| {
        c * (series[x as usize] / peak * 2. * (-((y - 240.) / 163.).powi(4)).exp()) as f32
    });
    Frame::new(
        im,
        if m == 0 {
            "Replayed intensity    ·    normalized to peak"
        } else {
            "Hologram    ·    squared amplitude transmittance"
        },
        "Relative intensity",
        "−240 µm",
        "+240 µm",
        series,
    )
    .output("Peak intensity · relative", peak)
    .output("Focus error · mm", p[0] - p[1])
    .metric("Focus error", format!("{:+.1} mm", p[0] - p[1]))
    .metric(
        "Carrier pitch",
        format!("{:.1} µm", lambda / p[3].to_radians().sin()),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn conservation() {
        for phase in [0., 1., PI] {
            let [_, _, a, b] = ports(0.4, 0.87, phase);
            assert!((a.length_squared() + b.length_squared() - 1.).abs() < 1e-12);
        }
        let mut x = vec![V::ZERO; N];
        x[5] = V::Y;
        propagate(&mut x, 0.55, 1300.);
        assert!((x.iter().map(|u| u.length_squared()).sum::<f64>() - 1.).abs() < 1e-9);
        propagate(&mut x, 0.55, -1300.);
        assert!(x[5].distance(V::Y) < 1e-9);
    }
}
