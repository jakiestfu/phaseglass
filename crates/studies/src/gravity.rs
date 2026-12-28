use super::*;
const STEP: f64 = 0.016;
const LIMIT: usize = 600;
const CRIT: f64 = 5.196152422706632;
struct Ray {
    u: [f32; LIMIT],
    stop: f64,
    escaped: bool,
}
fn trace(b: f64) -> Ray {
    let mut data = [0.; LIMIT];
    let (mut u, mut k) = (0., 1. / b.max(0.0001));
    let acc = |x: f64| x * (3. * x - 1.);
    for j in 1..LIMIT {
        let old = u;
        // Fourth-order Runge–Kutta on u = M/r with azimuth as independent variable.
        let a = acc(u);
        let v2 = k + STEP * a / 2.;
        let a2 = acc(u + STEP * k / 2.);
        let v3 = k + STEP * a2 / 2.;
        let a3 = acc(u + STEP * v2 / 2.);
        let v4 = k + STEP * a3;
        let a4 = acc(u + STEP * v3);
        u += STEP * (k + 2. * v2 + 2. * v3 + v4) / 6.;
        k += STEP * (a + 2. * a2 + 2. * a3 + a4) / 6.;
        data[j] = u as f32;
        if u <= 0. || u >= 0.5 {
            let t = ((if u <= 0. { 0. } else { 0.5 }) - old) / (u - old);
            return Ray {
                u: data,
                stop: STEP * (j as f64 - 1. + t),
                escaped: u <= 0.,
            };
        }
    }
    Ray {
        u: data,
        stop: (LIMIT - 1) as f64 * STEP,
        escaped: false,
    }
}
use crate::worlds::cosmos;
fn radial_table(step: f64) -> std::sync::Arc<Vec<Ray>> {
    use std::sync::{Arc, Mutex};
    type Table = Arc<Vec<Ray>>;
    static CACHE: Mutex<Option<(f64, Table)>> = Mutex::new(None);
    if let Some((scale, table)) = &*CACHE.lock().unwrap()
        && *scale == step
    {
        return table.clone();
    }
    let mut rays: Vec<_> = (0..=3920)
        .map(|_| Ray {
            u: [0.; LIMIT],
            stop: 0.,
            escaped: false,
        })
        .collect();
    std::thread::scope(|scope| {
        for (i, chunk) in rays.chunks_mut(512).enumerate() {
            scope.spawn(move || {
                for (j, ray) in chunk.iter_mut().enumerate() {
                    *ray = trace(((i * 512 + j) as f64 + 0.5) * step);
                }
            });
        }
    });
    let table = Arc::new(rays);
    *CACHE.lock().unwrap() = Some((step, table.clone()));
    table
}
/// Native renderer input. Preserve every RK4 sample, including those
/// beyond the first disk intersection. Each row starts with its stop angle.
pub fn radial_samples(height: f64, output: &mut [f32]) -> bool {
    if !(8.0..=35.0).contains(&height) || output.len() != 3921 * (LIMIT + 1) {
        return false;
    }
    for (row, ray) in output
        .chunks_exact_mut(LIMIT + 1)
        .zip(radial_table(height / 1750.).iter())
    {
        row[0] = ray.stop as f32;
        row[1..].copy_from_slice(&ray.u);
    }
    true
}
pub fn radial_readout(s: &Setup) -> Result<Frame, String> {
    let study = s.definition()?;
    if !matches!(study.key, "blackhole" | "accretion" | "geodesics") || s.mode != 0 {
        return Err("Invalid Schwarzschild study".into());
    }
    Ok(disk_readout(s, Image::new()))
}
fn disk(s: &Setup, technical: bool) -> Frame {
    let p = &s.values;
    let tilt = p[1].to_radians();
    let view = V::from_angle(p[0].to_radians());
    let scale = 240. / p[2];
    let mut im = Image::new();
    let center = v(480., 240.);
    if s.mode == 1 {
        for i in -40..=40 {
            let b = i as f64 / 40. * p[2];
            if b == 0. {
                im.line(v(0., 240.), center - V::X * (2. * scale), GOLD * 0.44);
                continue;
            }
            let r = trace(b.abs());
            // At small impact parameters the first angular step can be
            // inside the view. Start the incoming asymptote outside the frame.
            let mut prev = Some(v(-1., 240. + b * scale));
            for (j, &u) in r.u.iter().enumerate().skip(1) {
                let angle = j as f64 * STEP;
                if angle >= r.stop {
                    break;
                }
                let pt = center + v(-angle.cos(), angle.sin() * b.signum()) * scale / u as f64;
                if let Some(last) = prev {
                    im.line(last, pt, if r.escaped { ICE * 0.44 } else { GOLD * 0.44 })
                }
                prev = Some(pt)
            }
        }
        im.map(|x, y| {
            let r = (v(x, y) - center).length() / scale;
            GOLD * (-((r - 2.) * 14.).powi(2)).exp() as f32
        });
    } else {
        let step = p[2] / 1750.;
        // Orbit, tilt and emission never change the Schwarzschild trajectories.
        // Keep one immutable table per active field of view across workers.
        let rays = radial_table(step);
        let shade = |pix: V| {
            let d = (pix - center) / scale;
            let b = d.length();
            let q = d / b;
            let fi = (b / step - 0.5).max(0.);
            let ray = &rays[fi as usize];
            let next = &rays[fi as usize + 1];
            let t = fi.fract();
            let stop = ray.stop + (next.stop - ray.stop) * t;
            let mut col = if b > CRIT {
                let a = stop - PI;
                // Illustrative finite camera field of view. The observer
                // angle and gravitational deflection have opposite signs.
                let theta = b * 0.023 - a;
                let source = view.rotate(q * theta);
                let background = cosmos::sky(source);
                if s.study == "blackhole" {
                    // A slightly offset extended source reveals tangential
                    // magnification as well as the direct stellar image.
                    let target = source - v(0.088, -0.026);
                    let ring = if technical {
                        GOLD * (-250. * target.length_squared()).exp() as f32
                    } else {
                        cosmos::galaxy(target * 2.4, 0.2)
                    };
                    background + ring
                } else {
                    background * if technical { 0.46 } else { 0.55 }
                }
            } else {
                WHITE * 0.
            };
            let first = tilt.cos().atan2(q.y * tilt.sin());
            for phi in [first + PI, first] {
                if phi >= stop {
                    continue;
                }
                let u = phi / STEP;
                let i = u as usize;
                let radius =
                    |r: &Ray| r.u[i] as f64 * (1. - u.fract()) + r.u[i + 1] as f64 * u.fract();
                let inv = radius(ray) * (1. - t) + radius(next) * t;
                if !(1. / 22. ..=1. / 6.).contains(&inv) {
                    continue;
                }
                let r = 1. / inv;
                let theta = (q.y * phi.sin() * tilt.cos() + phi.cos() * tilt.sin())
                    .atan2(q.x * phi.sin())
                    + p[0].to_radians();
                let dop = (1. - 3. * inv).sqrt() / (1. + d.x * tilt.sin() * inv.powf(1.5));
                let model = cosmos::Disk {
                    inner: 6.,
                    outer: 22.,
                    time: 0.,
                    brightness: p[3] as f32,
                    technical,
                    redshift: false,
                };
                let light = model.emission(r as f32, theta as f32, 0., dop as f32);
                // The nearer intersection occludes the far image smoothly at the disk edges.
                let opacity = ((r - 6.) * 2.).min(1.) * ((22. - r) / 6.).min(1.) * p[3].min(1.);
                col = col * (1. - opacity as f32) + light;
            }
            col
        };
        crate::worlds::sampled(&mut im, 1, |pix| {
            let b = (pix - center).length() / scale;
            if (b - CRIT).abs() > 0.36 {
                return shade(pix);
            }
            let mut c = Color::ZERO;
            for j in -1..=1 {
                for i in -1..=1 {
                    c += shade(pix + v(i as f64, j as f64) / 3.)
                }
            }
            c / 9.
        });
    }
    disk_readout(s, im)
}
fn disk_readout(s: &Setup, im: Image) -> Frame {
    let p = &s.values;
    Frame::new(
        im,
        if s.mode == 0 {
            "Distant observer   ·   null geodesics   ·   illustrative radiance"
        } else {
            "Scattering plane   ·   amber captured / cyan escaping"
        },
        "Deflection outside shadow · rad",
        "5.20 M",
        "25 M",
        sample(|u| trace(5.20 + 19.8 * u).stop - PI),
    )
    .output("Critical impact · M", CRIT)
    .output("Shadow fraction", CRIT / p[2])
    .metric("Horizon", "2 M")
    .metric("Photon sphere", "3 M")
    .metric("Shadow radius", "5.196 M")
}
fn lens(s: &Setup, technical: bool) -> Frame {
    let p = &s.values;
    let c = v(p[0], p[1]);
    let r = p[2];
    let mut im = Image::new();
    let deflect = |d: V| {
        if s.mode == 0 {
            d - d * r * r / d.length_squared().max(1e-12)
        } else {
            d
        }
    };
    im.map(|x, y| {
        let d = (v(x, y) - v(480., 240.)) / 126.;
        let q = if s.study == "einstein" {
            deflect(d) - c
        } else {
            deflect(d - c) + c
        };
        cosmos::sky(q)
            + if technical {
                GOLD * (4. * (-q.length_squared() / p[3].powi(2)).exp()) as f32
            } else {
                cosmos::galaxy(q * (0.17 / p[3]), 0.)
            }
    });
    let sep = (c.length_squared() + 4. * r * r).sqrt();
    Frame::new(
        im,
        "Point mass   ·   drag across the sky",
        "Source position",
        "−3",
        "3",
        sample(|u| deflect(v(6. * u - 3., 0.)).x.clamp(-10., 10.)),
    )
    .output("Image separation", sep)
    .metric("Point separation", format!("{sep:.4}"))
}
fn orbit(s: &Setup, technical: bool) -> Frame {
    let p = &s.values;
    let a = p[1];
    let e = p[2];
    let rate = |t: f64| (a / (a - 6. - 2. * e * t.cos())).sqrt();
    let n = 720;
    let excess = (0..n)
        .map(|j| rate((j as f64 + 0.5) * TAU / n as f64) - 1.)
        .sum::<f64>()
        * 360.
        / n as f64;
    let mut im = Image::new();
    let center = v(480., 240.);
    let mut angle = 0.;
    let mut prev = center;
    let steps = (p[0] * n as f64) as usize;
    let mut kepler = center;
    for i in 0..=steps {
        let m = i as f64 * TAU / n as f64;
        if i > 0 {
            angle += TAU / n as f64 * rate(m - PI / n as f64)
        }
        let r = 208. * (1. - e) / (1. + e * m.cos());
        let pt = center + V::from_angle(angle) * r;
        let reference = center + V::from_angle(m) * r;
        if i > 0 {
            let progress = i as f32 / steps as f32;
            let trail = ICE.lerp(WHITE, 0.8 * progress.powi(16));
            im.line(prev, pt, trail * (0.36 + progress * 1.15));
            if s.mode == 1 && i <= n {
                im.line(kepler, reference, GOLD * 0.78);
            }
        }
        kepler = reference;
        prev = pt;
    }
    if !technical {
        cosmos::sun(&mut im, center, GOLD, 10., false);
    }
    im.light(center, 28., GOLD * 0.075);
    im.light(center, 9., GOLD * 2.1);
    im.light(center, 3.8, WHITE * 4.);
    im.light(prev, 9., ICE * 0.38);
    im.light(prev, 3.2, WHITE * 6.);
    Frame::new(
        im,
        "Schwarzschild orbit   ·   brighter toward present   ·   amber comparison is Keplerian",
        "Radius · M",
        "0",
        "2π",
        sample(|x| a / (1. + e * (TAU * x).cos())),
    )
    .output("Advance · °", excess)
    .metric("Per orbit", format!("{excess:.3}°"))
}
pub fn render(s: &Setup) -> Frame {
    render_style(s, false)
}
pub(crate) fn render_style(s: &Setup, technical: bool) -> Frame {
    match s.study.as_str() {
        "blackhole" | "accretion" | "geodesics" => return disk(s, technical),
        "precession" => return orbit(s, technical),
        "einstein" | "starlens" => return lens(s, technical),
        _ => {}
    }
    let p = &s.values;
    let gamma = 1. / (1. - p[1] * p[1]).sqrt();
    let factor = |theta: f64| gamma * (1. - p[1] * theta.cos());
    let observed = p[3] * factor(p[2].to_radians());
    let mut im = Image::new();
    let doppler = s.study == "reldoppler";
    if doppler {
        im.map(|x, y| {
            let d = v(x - 480., y - 240.);
            let k = factor(d.y.atan2(d.x));
            let color = if s.mode == 0 {
                spectrum((p[3] * k).clamp(400., 700.))
            } else {
                ICE
            };
            let phase = TAU * (d.length() / (28. * k) - p[0]);
            color
                * ((0.5 + 0.5 * phase.cos()).powi(4) / (k * k) * (1. - d.length() / 490.).max(0.))
                    as f32
        });
        im.arrow(
            v(480., 240.),
            V::from_angle(p[2].to_radians()) * 190.,
            WHITE,
        )
    } else if s.study == "relparticle" {
        for j in 0..2 {
            if j == 1 && s.mode == 0 {
                continue;
            }
            let g = if j == 0 { gamma } else { 1. };
            let r = 190. * p[1] * g / gamma;
            let at = |t: f64| v(480. - r, 240.) + V::from_angle(t / g) * r;
            let c = if j == 0 { ICE } else { GOLD };
            for i in 0..1200 {
                im.line(
                    at(i as f64 * p[0] / 1200.),
                    at((i + 1) as f64 * p[0] / 1200.),
                    c * (0.39 + 0.86 * (i as f32 / 1200.).powi(2)),
                )
            }
            im.light(at(p[0]), 6., c * 4.);
        }
    } else {
        for j in 0..2 {
            let q = v(265. + 430. * j as f64, 240.);
            let t = if j == 0 { p[0] } else { p[0] / gamma };
            let c = if j == 0 { GOLD } else { ICE };
            for i in 0..60 {
                let d = V::from_angle(TAU * i as f64 / 60.);
                im.line(
                    q + d * 155.,
                    q + d * if i % 5 == 0 { 130. } else { 147. },
                    c,
                )
            }
            im.beam(q, q + V::from_angle(TAU * (t / 6. - 0.25)) * 125., c);
            if s.mode == 1 {
                im.light(q, 115., c * 0.05)
            }
        }
    }
    let series = if doppler {
        sample(|u| p[3] * factor(PI * u))
    } else {
        sample(|u| 12. * u / gamma)
    };
    Frame::new(
        im,
        if doppler {
            "Wavelength palette clipped to visible range"
        } else if s.study == "dilation" {
            "Lab clock / moving clock   ·   six seconds per revolution"
        } else {
            "Same initial velocity   ·   equal magnetic field"
        },
        if doppler {
            "Observed wavelength · nm"
        } else {
            "Proper time · s"
        },
        "0",
        if doppler { "180°" } else { "12 s" },
        series,
    )
    .output("Lorentz factor", gamma)
    .output("Proper time · s", p[0] / gamma)
    .output("Observed · nm", observed)
    .metric("Lorentz factor", format!("{gamma:.4}"))
    .metric("Proper time", format!("{:.3} s", p[0] / gamma))
    .metric("Observed", format!("{observed:.1} nm"))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn capture() {
        assert!(!trace(CRIT - 0.05).escaped);
        assert!(trace(CRIT + 0.05).escaped);
        assert!((trace(1000.).stop - PI - 0.004).abs() < 0.00003)
    }
}
