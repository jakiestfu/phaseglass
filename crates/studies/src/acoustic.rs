use super::*;
const W: usize = 240;
const H: usize = 120;
fn room(s: &Setup) -> (Vec<f64>, Vec<f64>) {
    let p = &s.values;
    let mut mask = vec![false; W * H];
    for m in &s.marks {
        paint(&m.path, W, H, 1, |i| mask[i] = true)
    }
    paint(&s.stroke, W, H, 1, |i| mask[i] = true);
    let mut a = vec![0.; W * H];
    let mut b = a.clone();
    let omega = TAU * p[1] * 0.6 * 0.02 / 343.;
    let src = (p[2] * 2.4) as usize + W * (p[3] * 1.2) as usize;
    // For an unpainted room the interior stencil has four known neighbors.
    // The original reflecting boundary rule still applies at the perimeter.
    let empty = !mask.contains(&true);
    for k in 0..p[0] as usize {
        for j in 1..H - 1 {
            let start = j * W + 1;
            let end = j * W + W - 1;
            let interior = empty && j > 1 && j + 2 < H;
            if interior {
                for i in start + 1..end - 1 {
                    let val = b[i];
                    let lap =
                        (b[i - 1] - val) + (b[i + 1] - val) + (b[i - W] - val) + (b[i + W] - val);
                    a[i] = val + (1. - p[4]) * (val - a[i]) + 0.36 * lap;
                }
            }
            let stride = if interior { end - start - 1 } else { 1 };
            for i in (start..end).step_by(stride) {
                if mask[i] {
                    continue;
                }
                let val = b[i];
                let mut lap = 0.;
                for n in [i - 1, i + 1, i - W, i + W] {
                    if !mask[n] && (W..W * (H - 1)).contains(&n) && n % W != 0 && n % W != W - 1 {
                        lap += b[n] - val
                    }
                }
                a[i] = val + (1. - p[4]) * (val - a[i]) + 0.36 * lap;
            }
        }
        if !mask[src] {
            a[src] += (k as f64 * omega).sin()
        }
        std::mem::swap(&mut a, &mut b);
    }
    let power = b
        .iter()
        .zip(&a)
        .enumerate()
        .map(|(i, (x, y))| {
            if mask[i] {
                -1.
            } else {
                x * x + ((x * omega.cos() - y) / omega.sin()).powi(2)
            }
        })
        .collect();
    (b, power)
}
fn delay(x: f64, y: f64, m: f64) -> f64 {
    (m * x + (x * x + (1. - m * m) * y * y).sqrt()) / (1. - m * m)
}
pub fn render(s: &Setup) -> Frame {
    let p = &s.values;
    let key = s.study.as_str();
    let phase = p[0].to_radians();
    let mut hz = p[1];
    let modal = matches!(key, "chladni" | "membrane" | "pipe" | "coupled");
    let (mut field, mut power) = if key == "room" {
        room(s)
    } else {
        (vec![0.; W * H], vec![0.; W * H])
    };
    if matches!(key, "chladni" | "membrane") {
        let r = (p[1] * p[1] + p[2] * p[2]) * 0.5;
        hz = 80. * if key == "chladni" { r } else { r.sqrt() }
    } else if key == "pipe" {
        hz = 343. * p[1] / (2. * p[2]);
    }
    let oscillator = |t: f64| {
        let a = (TAU * p[1] * t).cos();
        let b = (TAU * p[1] * (1. + 2. * p[2]).sqrt() * t).cos();
        v(a + b, a - b) * 0.5
    };
    if key != "room" {
        for j in 0..H {
            for i in 0..W {
                let x = (i as f64 - 120.) * 0.02;
                let y = (j as f64 - 60.) * 0.02;
                let k = TAU * hz / 343.;
                let a = match key {
                    "chladni" | "membrane" => {
                        let q = |u: f64, n: f64| {
                            if u.abs() <= 1.1 {
                                (n * PI * (u / 2.2 + 0.5)).sin()
                            } else {
                                0.
                            }
                        };
                        let (a, b) = p[3].to_radians().sin_cos();
                        V::X * (b * q(x, p[1]) * q(y, p[2]) + a * q(y, p[1]) * q(x, p[2]))
                    }
                    "pipe" => {
                        V::X * if x.abs() < 2. && y.abs() < 0.48 {
                            (PI * p[1] * (0.5 + 0.25 * x)).sin()
                        } else {
                            0.
                        }
                    }
                    "coupled" => V::ZERO,
                    "levitate" => V::X * (k * (x - p[2]) + p[3].to_radians() * 0.5).cos(),
                    "doppler" => {
                        let r = delay(x - p[3], y, p[2]);
                        V::from_angle(-k * r) / r.max(0.09).sqrt()
                    }
                    _ => {
                        let n = if key == "phased" { 12 } else { 2 };
                        let mut sum = V::ZERO;
                        for a in 0..n {
                            let z = (a as f64 - (n - 1) as f64 * 0.5) * p[2];
                            let r = (x + 1.52).hypot(y - z);
                            sum +=
                                V::from_angle(-k * (r + z * p[3].to_radians().sin())) / r.max(0.04)
                        }
                        sum / n as f64
                    }
                };
                field[j * W + i] = a.dot(V::from_angle(-phase));
                power[j * W + i] = a.length_squared();
            }
        }
    }
    let mut im = Image::new();
    let peak = power.iter().copied().fold(0., f64::max);
    let rms = (field.iter().map(|v| v * v).sum::<f64>() / field.len() as f64).sqrt();
    if key == "coupled" {
        let normal = s.mode == 1;
        let coordinates = |u: f64| {
            let q = oscillator(u);
            if normal { v(q.x + q.y, q.x - q.y) } else { q }
        };
        let point = |i: usize, t: f64| {
            v(
                180. + 600. * t,
                145. + 190. * i as f64 + 80. * coordinates(t * 0.6)[i],
            )
        };
        for j in 0..2 {
            let c = if j == 0 { ICE } else { GOLD };
            for n in 0..2400 {
                let t = n as f64 / 2400.;
                im.line(point(j, t), point(j, t + 1. / 2400.), c * 0.14)
            }
            let q = point(j, p[0] / 600.);
            im.light(q, 10., c * 4.);
            im.light(q, 30., c * 0.2)
        }
        let f = oscillator(p[0] * 0.001);
        return Frame::new(
            im,
            if normal {
                "Normal coordinates   ·   cyan A + B   ·   amber A − B"
            } else {
                "Two unit masses   ·   released from rest"
            },
            if normal {
                "Symmetric coordinate"
            } else {
                "Displacement A"
            },
            "0",
            "600 ms",
            sample(|u| coordinates(0.6 * u).x),
        )
        .marker(p[0] / 600.)
        .output("Frequency · Hz", hz)
        .output("A", f.x)
        .output("B", f.y)
        .metric("A / B", format!("{:.3} / {:.3}", f.x, f.y));
    }
    im.map(|x, y| {
        let a = interp(&field, W, H, x / 4., y / 4.);
        let b = interp(&power, W, H, x / 4., y / 4.);
        if b < 0. {
            return WHITE * 0.3;
        }
        if modal && ((x - 480.).abs() > 220. || (y - 240.).abs() > 220.) && key != "pipe" {
            return WHITE * 0.;
        }
        if key == "pipe" && ((x - 480.).abs() > 400. || (y - 240.).abs() > 96.) {
            return WHITE * 0.;
        }
        if modal && s.mode == 1 {
            return GOLD * (-40. * b).exp() as f32 + ICE * 0.013;
        }
        if s.mode == 1 {
            return ICE.lerp(GOLD, b.min(1.) as f32) * (b.sqrt() as f32);
        }
        (if a >= 0. { ICE } else { GOLD }) * (a * a * 1.7) as f32
    });
    let pitch = if key == "doppler" {
        hz / (1. - p[2])
    } else {
        hz
    };
    Frame::new(
        im,
        if modal {
            "Nodal lines remain stationary during playback"
        } else if key == "room" {
            "4.8 × 2.4 m   ·   rigid walls   ·   intensity proxy assumes harmonic motion"
        } else {
            "4.8 × 2.4 m   ·   cyan compression / amber rarefaction"
        },
        "Center cut · instantaneous",
        "Left",
        "Right",
        field[60 * W..61 * W].to_vec(),
    )
    .output("Frequency · Hz", pitch)
    .output("RMS amplitude", rms)
    .output("Peak squared amplitude", peak)
    .metric(
        if key == "doppler" {
            "Ahead"
        } else {
            "Frequency"
        },
        format!("{pitch:.1} Hz"),
    )
    .metric("RMS", format!("{rms:.4}"))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wavefronts() {
        assert!((delay(1., 0., 0.5) - 2.).abs() < 1e-10);
        assert!((delay(-1., 0., 0.5) - 2. / 3.).abs() < 1e-10);
    }
}
