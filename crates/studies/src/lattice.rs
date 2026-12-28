//! Fixed-scale diagrams for first-order transport and an ideal ring.
use super::*;
use crate::line::flight::housing;

pub fn channel(p: &[f64], mode: usize) -> Frame {
    let steering = p.len() == 6;
    let (offset, kick) = if steering {
        (p[4] * 0.001, p[5] * 0.001)
    } else {
        (0., 0.)
    };
    let rows = accelerator::channel(p[1], p[2], p[3], offset, kick);
    let mut im = Image::new();
    let scale = if steering { 24000. } else { 96000. }; // px/m
    let mut trace = Vec::new();
    let active = (p[0] * 0.01 * 768.).round() as usize;
    for i in 0..12 {
        let x = 96. + (i as f64 + 0.5) * 64.;
        let c = if i % 2 == 0 { ICE } else { GOLD };
        housing(&mut im, x, 21., 124., 68., c);
        if steering && (i == 2 || i == 4) {
            im.light(v(x, 43.), 7., if i == 2 { RED } else { ICE });
        }
    }
    for (i, r) in rows.iter().enumerate() {
        let x = i as f64 + 96.;
        let center = 240. - r.center * scale;
        let weight = if i > active { 0.22 } else { 1. };
        trace.push(1000. * if steering { r.center } else { r.radius[0] });
        for (axis, c) in [(0, ICE), (1, GOLD)] {
            if steering && axis == 1 {
                continue;
            }
            let w = r.radius[axis] * scale;
            if mode == 0 {
                for y in 0..480 {
                    let d = (y as f64 - center) / w;
                    im.add(
                        x as i32,
                        y,
                        c * (weight * 0.23 * (-0.5 * d * d).exp()) as f32,
                    );
                }
            }
            if i > 0 {
                let prev = &rows[i - 1];
                for sign in [-1., 1.] {
                    im.line(
                        v(
                            x - 1.,
                            240. - prev.center * scale + sign * prev.radius[axis] * scale,
                        ),
                        v(x, center + sign * w),
                        c * weight as f32,
                    );
                }
            }
        }
        if steering {
            im.add(x as i32, 240, ICE * 0.12);
            if i > 0 {
                im.line(
                    v(x - 1., 240. - rows[i - 1].center * scale),
                    v(x, center),
                    WHITE * weight as f32,
                );
            }
        }
    }
    let a = rows[active];
    let x = 96. + active as f64;
    im.line(v(x, 30.), v(x, 450.), WHITE * 0.28);
    im.light(v(x, 240. - scale * a.center), 4., WHITE * 3.);
    let end = rows.last().unwrap();
    Frame::new(
        im,
        if steering {
            "Red · Q3 offset    Blue · Q5 corrector    ±10 mm vertical span"
        } else {
            "RMS sizes    ·    blue X    ·    amber Y    ·    ±2.5 mm vertical span"
        },
        if steering {
            "Horizontal offset · mm"
        } else {
            "Horizontal RMS · mm"
        },
        "0 m",
        format!("{:.2} m", end.s),
        trace,
    )
    .marker(p[0] / 100.)
    .output("RMS X · mm", a.radius[0] * 1000.)
    .output("RMS Y · mm", a.radius[1] * 1000.)
    .output("Exit offset · mm", end.center * 1000.)
    .metric("Station", format!("{:.2} m", a.s))
    .metric(
        "RMS X / Y",
        format!("{:.2} / {:.2} mm", a.radius[0] * 1000., a.radius[1] * 1000.),
    )
    .metric("Exit offset", format!("{:+.3} mm", end.center * 1000.))
}
pub fn ring(p: &[f64], mode: usize) -> Frame {
    let r = accelerator::ring(p[1], p[2]);
    let t = p[0] / 360.;
    let tilt = if mode == 1 {
        1.
    } else {
        p[3].to_radians().sin()
    };
    let ax = if mode == 1 { 184. } else { 297. };
    let project = |a: V| v(480. + a.x * ax, 240. - a.y * ax * tilt);
    let mut im = Image::new();
    // Sample projected pole faces analytically. Radial strokes would bunch up
    // near the ends of the ellipse and leave stripes around the outer rim.
    im.map(|x, y| {
        let q = v((x - 480.) / ax, (240. - y) / (ax * tilt));
        let rho = q.length();
        if !(0.85..1.15).contains(&rho) {
            return Color::ZERO;
        }
        let sector = 24. * q.to_angle() / TAU;
        let phase = sector.rem_euclid(1.);
        let scale = ax * tilt;
        let radial = (rho - 1.).abs();
        let edge = ((0.044 - radial).max(radial - 0.133) * scale)
            .max(((phase - 0.5).abs() - 0.38) * TAU / 24. * rho * scale);
        let coverage = (0.5 - edge).clamp(0., 1.);
        let rim = (-((edge + 0.48) / 0.62).powi(2)).exp();
        let spec = (-((phase - 0.26 + 0.11 * q.x) / 0.145).powi(2)).exp();
        let face = (0.043 + 0.095 * spec + 0.06 * (1. - q.y)) * (1. - (radial - 0.044) * 6.);
        let shine = (0.5 - 0.28 * q.y - 0.2 * q.x).clamp(0., 1.);
        let band = 1. - 0.54 * (-((radial - 0.111) * 290.).powi(2)).exp();
        (ICE * (face * band) as f32 + WHITE * (rim * shine * 0.34 + 0.015 * spec) as f32)
            * coverage as f32
    });
    for i in 0..1700 {
        let f = i as f64 / 1700.;
        let z = V::from_angle(f * TAU);
        let a = project(z);
        let c = ICE.lerp(WHITE, (-4. * (t - f).rem_euclid(1.)).exp() as f32);
        im.line(a, project(V::from_angle((f + 1. / 1700.) * TAU)), c * 2.);
        if i % 4 == 0 {
            im.light(a, 6., c * 0.067);
        }
    }
    let z = V::from_angle(t * TAU);
    let start = project(z);
    for i in 0..780 {
        let u = i as f64 / 520.;
        let a = project(z + z.perp() * u);
        im.light(a, 1.8, GOLD * (0.38 * (-u).exp()) as f32);
        if i % 6 == 0 {
            im.light(a, 5. + 10. * u, GOLD * (0.083 * (-u).exp()) as f32);
        }
    }
    im.light(start, 29., GOLD * 0.32);
    im.light(start, 5., WHITE * 5.);
    Frame::new(
        im,
        "Uniform bend    ·    tangent emission    ·    orbit fitted to viewport",
        "Radiated energy along turn · keV",
        "0°",
        "360°",
        sample(|u| u * r.loss_kev),
    )
    .marker(t)
    .output("Radius · m", r.radius)
    .output("Revolution · MHz", r.frequency * 1e-6)
    .output("Loss per turn · keV", r.loss_kev)
    .metric("Radius", format!("{:.2} m", r.radius))
    .metric("Revolution", format!("{:.2} MHz", r.frequency * 1e-6))
    .metric("Loss per turn", format!("{:.2} keV", r.loss_kev))
    .metric("Elapsed", format!("{:.2} ns", 1e9 * t / r.frequency))
}
