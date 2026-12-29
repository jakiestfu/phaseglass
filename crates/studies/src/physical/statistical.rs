use super::*;
fn normal(seed: u32) -> V {
    V::from_angle(TAU * noise(seed + 1)) * (-2. * noise(seed).max(1e-14).ln()).sqrt()
}
fn ensemble(
    n: usize,
    seed: u32,
    increment: impl Fn(u32) -> V,
    scale: f64,
    drift: f64,
    variation: f64,
    m: usize,
) -> (Image, Vec<f64>) {
    let mut im = Image::new();
    let mut msd = vec![0.; n + 1];
    for i in 0..192 {
        let mut x = V::ZERO;
        let mut path = vec![CENTER];
        for (j, mean) in msd.iter_mut().enumerate().skip(1) {
            x += increment(seed * 1000000 + i * 2000 + 2 * j as u32);
            *mean += x.length_squared() / 192.;
            if i == 0 {
                path.push(CENTER + x * scale);
            }
        }
        if i == 0 {
            trail(&mut im, &path, ICE);
            bead(&mut im, CENTER + x * scale, 5., GOLD);
        } else if m == 0 {
            im.light(CENTER + x * scale, 2.5, JADE * 0.55);
        }
    }
    ring(
        &mut im,
        CENTER + v(n as f64 * drift * scale, 0.),
        V::splat((n as f64 * variation).sqrt() * scale),
        WHITE * 0.37,
    );
    (im, msd)
}
pub fn brownian(p: &[f64], m: usize) -> Frame {
    let [t, r, temp, seed] = params(p);
    let d = 1.380649e-23 * temp / (6. * PI * 0.001 * r * 1e-6) * 1e12;
    let sigma = (2. * d * 0.02).sqrt();
    let (im, y) = ensemble(
        (50. * t).round() as usize,
        seed as u32,
        |s| normal(s) * sigma,
        38.,
        0.,
        2. * sigma * sigma,
        m,
    );
    graph(
        im,
        "Ring shows theoretical RMS radius · 192 paths",
        "Mean square displacement · µm²",
        ("Release", "Now"),
        y,
        &[("Diffusion · µm²/s", d), ("RMS · µm", (4. * d * t).sqrt())],
    )
}
pub fn walk(p: &[f64], m: usize) -> Frame {
    let [n, b, seed] = params(p);
    let drift = b * 0.5;
    let variance = 1. - drift * drift;
    let scale = 400. / (70. + drift.abs() * 600.);
    let (mut im, y) = ensemble(
        n as usize,
        seed as u32,
        |s| match noise(s) {
            x if x < 0.25 => V::Y,
            x if x < 0.5 => -V::Y,
            x if x < 0.75 + b * 0.25 => V::X,
            _ => -V::X,
        },
        scale,
        drift,
        variance,
        m,
    );
    // Marginal distribution of the horizontal coordinate, computed exactly
    // on the biased lattice. Binning only affects the drawn histogram.
    if m == 0 {
        let mut pmf = vec![1.];
        for _ in 0..n as usize {
            let mut next = vec![0.; pmf.len() + 2];
            for (i, x) in pmf.iter().enumerate() {
                next[i] += x * 0.25 * (1. - b);
                next[i + 1] += x * 0.5;
                next[i + 2] += x * 0.25 * (1. + b);
            }
            pmf = next;
        }
        let peak = pmf.iter().copied().fold(0., f64::max);
        for (j, prob) in pmf.iter().enumerate() {
            let x = 480. + (j as f64 - n) * scale;
            if *prob > peak * 0.001 {
                im.line(v(x, 450.), v(x, 450. - prob / peak * 73.), GOLD);
            }
        }
    }
    graph(
        im,
        "Ring follows mean drift · amber bars show exact horizontal probabilities",
        "Mean square displacement",
        ("Start", "Now"),
        y,
        &[
            ("Mean drift", drift * n),
            ("RMS spread", (variance * n).sqrt()),
        ],
    )
}
fn bounds(im: &mut Image) {
    let rect = [v(56., 28.), v(904., 28.), v(904., 452.), v(56., 452.)];
    for i in 0..4 {
        im.line(rect[i], rect[(i + 1) % 4], WHITE * 0.41);
    }
}
pub fn gas(p: &[f64], m: usize) -> Frame {
    let [t, s, r, seed] = params(p);
    let mut x: Vec<_> = (0..60)
        .map(|i| v((i % 10) as f64 * 1.6 + 0.8, (i / 10) as f64 * 1.3 + 0.75))
        .collect();
    let mut w: Vec<_> = (0..60)
        .map(|i| V::from_angle(noise(i + seed as u32 * 100) * TAU) * s)
        .collect();
    let view = |q: V| v(56., 28.) + q * 53.;
    let mut path = vec![view(x[0])];
    let mut series = vec![w[0].length()];
    let mut hits = 0;
    for _ in 0..(t * 100.).round() as usize {
        for i in 0..60 {
            x[i] += w[i] * 0.01;
            for (j, max) in [16. - r, 8. - r].into_iter().enumerate() {
                if x[i][j] < r || x[i][j] > max {
                    x[i][j] = 2. * x[i][j].clamp(r, max) - x[i][j];
                    w[i][j] *= -1.;
                }
            }
        }
        for i in 0..60 {
            for j in 0..i {
                let delta = x[i] - x[j];
                if delta.length_squared() >= 4. * r * r {
                    continue;
                }
                let n = delta.normalize_or_zero();
                let dv = (w[i] - w[j]).dot(n);
                let fix = n * (r - 0.5 * delta.length());
                x[i] += fix;
                x[j] -= fix;
                if dv < 0. {
                    hits += 1;
                    w[i] -= n * dv;
                    w[j] += n * dv;
                }
            }
        }
        path.push(view(x[0]));
        series.push(w[0].length());
    }
    let mut im = Image::new();
    bounds(&mut im);
    trail(&mut im, &path, GOLD);
    for i in 0..60 {
        let color = if i == 0 {
            GOLD
        } else {
            ICE.lerp(VIOLET, (w[i].length() / s * 0.42).min(1.) as f32)
        };
        bead(&mut im, view(x[i]), 53. * r, color);
        if m == 1 {
            im.arrow(view(x[i]), w[i] * 12., JADE);
        }
    }
    graph(
        im,
        "Gold marks the tracked disk · reflecting walls",
        "Tracked speed · m/s",
        ("0 s", "Now"),
        series,
        &[
            ("Collisions", hits as f64),
            (
                "Kinetic energy · J",
                w.iter().map(|u| 0.5 * u.length_squared()).sum(),
            ),
        ],
    )
}
fn distribution(x: f64) -> f64 {
    4. / PI.sqrt() * x * x * (-x * x).exp()
}
pub fn maxwellbolt(p: &[f64], m: usize) -> Frame {
    let [t, mass] = params(p);
    let peak = (2. * 8314.462618 * t / mass).sqrt();
    let mut im = Image::new();
    let max = 1050. + 2. * peak;
    let at = |x: f64| v(55. + 850. * x, 410. - 388. * distribution(x * max / peak));
    if m == 0 {
        for j in 0..420 {
            let u = j as f64 / 420.;
            let q = at(u);
            im.line(q, v(q.x, 410.), ICE.lerp(GOLD, u as f32) * 0.52);
        }
        curve(&mut im, 280, WHITE * 1.35, at);
        for (f, c) in [(1., ICE), (2. / PI.sqrt(), GOLD)] {
            let q = at(f * peak / max);
            im.beam(q, v(q.x, 410.), c * 0.6);
        }
    } else {
        for i in 1..=860 {
            let q = normal(5 * i);
            let z = normal(5 * i + 2).x;
            let speed = (q.length_squared() + z * z).sqrt() / 2f64.sqrt();
            let a = v(70. + noise(i * 5 + 4) * 800., 240. + z * 68.);
            im.line(
                a,
                a + q * peak * 0.025,
                ICE.lerp(GOLD, (speed / 2.5).min(1.) as f32),
            );
        }
    }
    graph(
        im,
        "Blue marks the peak · amber marks the mean · speed axis fits the gas",
        "Speed density · s/m",
        ("0 m/s", &format!("{max:.0} m/s")),
        sample(|u| distribution(u * max / peak) / peak),
        &[
            ("Most probable · m/s", peak),
            ("Mean · m/s", 2. * peak / PI.sqrt()),
            ("RMS · m/s", 1.5f64.sqrt() * peak),
        ],
    )
}
fn mixing_entropy(c: [usize; 2]) -> f64 {
    let n = (c[0] + c[1]) as f64;
    c.into_iter()
        .filter(|&v| v > 0)
        .map(|v| -(v as f64) * (v as f64 / n).ln())
        .sum()
}
pub fn mixing(p: &[f64], m: usize) -> Frame {
    let [t, s, b] = params(p);
    let mut im = Image::new();
    bounds(&mut im);
    let mut bins = vec![[0usize; 2]; b as usize];
    let reflect = |u: f64| 1. - (u.rem_euclid(2.) - 1.).abs();
    for i in 1..=3600u32 {
        let j = (i % 2) as usize;
        let d = normal(i * 4) * t * s;
        let x = reflect((noise(i * 4 + 2) + j as f64) * 0.5 + d.x / 8.);
        let y = reflect(noise(i * 4 + 3) + d.y / 4.);
        bins[((x * b) as usize).min(b as usize - 1)][j] += 1;
        if m == 0 {
            im.light(
                v(56. + 848. * x, 28. + 424. * y),
                1.7,
                [ICE, GOLD][j] * 0.86,
            );
        }
    }
    let fractions: Vec<_> = bins
        .iter()
        .map(|c| c[1] as f64 / (c[0] + c[1]).max(1) as f64)
        .collect();
    if m == 1 {
        for i in 0..848 {
            let f = fractions[i * b as usize / 848];
            let x = 56. + i as f64;
            let y = 452. - 424. * f;
            im.line(v(x, 28.), v(x, y), ICE * 0.4);
            im.line(v(x, y), v(x, 452.), GOLD * 0.4);
        }
    }
    let entropy = bins.into_iter().map(mixing_entropy).sum::<f64>() / 3600.;
    graph(
        im,
        "3,600 particles · entropy depends on the observation scale",
        "Gold fraction",
        ("Left", "Right"),
        fractions,
        &[
            ("Mixing entropy · kB/particle", entropy),
            ("Maximum · kB/particle", 2f64.ln()),
        ],
    )
}
pub fn diffusion(p: &[f64], m: usize) -> Frame {
    let [t, d, w] = params(p);
    let var = w * w + 2. * d * t;
    let peak = 1. / (TAU * var);
    let mut im = Image::new();
    im.map(|x, y| {
        let a = (v(x, y) - CENTER).length_squared() / (2. * var * 144.);
        let f = (-a).exp() as f32;
        ICE * f * f + VIOLET * f * 0.39 + WHITE * f.powi(5) * 0.75
    });
    if m == 1 {
        for i in 0..20 {
            let n = V::from_angle(TAU * i as f64 / 20.);
            for a in [0.6, 1.5, 2.5] {
                im.arrow(
                    CENTER + n * a * var.sqrt() * 12.,
                    n * 50. * a * (-0.5 * a * a).exp(),
                    GOLD,
                );
            }
        }
    }
    graph(
        im,
        "Normalized brightness · cross section through the center",
        "Density · mg/mm²",
        ("−40 mm", "+40 mm"),
        sample(|x| peak * (-(80. * x - 40.).powi(2) / (2. * var)).exp()),
        &[("Width σ · mm", var.sqrt()), ("Peak · mg/mm²", peak)],
    )
}
pub fn ising(p: &[f64], m: usize) -> Frame {
    let [s, t, h, seed] = params(p);
    const N: usize = 3200;
    let base = seed as u32 * 2000000;
    let mut spins = [0i8; N];
    for (i, v) in spins.iter_mut().enumerate() {
        *v = if noise(base + i as u32) < 0.5 { 1 } else { -1 };
    }
    let adjacent = |i: usize| {
        [
            if i.is_multiple_of(80) { i + 79 } else { i - 1 },
            if i % 80 == 79 { i - 79 } else { i + 1 },
            (i + 80) % N,
            (i + N - 80) % N,
        ]
    };
    let mut history = vec![];
    let probability = std::array::from_fn::<_, 2, _>(|a| {
        std::array::from_fn::<_, 5, _>(|j| {
            (-2. * (2. * a as f64 - 1.) * (2. * j as f64 - 4. + h) / t).exp()
        })
    });
    for j in 0..=s as usize {
        history.push(spins.iter().map(|&x| x as f64).sum::<f64>() / N as f64);
        if j == s as usize {
            break;
        }
        for k in 0..N {
            let id = base + N as u32 + ((j * N + k) * 2) as u32;
            let i = (noise(id) * N as f64) as usize;
            let sum: i8 = adjacent(i).map(|k| spins[k]).iter().sum();
            if noise(id + 1) < probability[usize::from(spins[i] > 0)][((sum + 4) / 2) as usize] {
                spins[i] *= -1;
            }
        }
    }
    let mut im = Image::new();
    for (i, &spin) in spins.iter().enumerate() {
        let q = v((i % 80) as f64 * 12. + 6., (i / 80) as f64 * 12. + 6.);
        if m == 0 {
            im.light(q, 5.5, if spin > 0 { GOLD } else { ICE });
        } else {
            let n = adjacent(i);
            if spins[n[1]] != spin {
                im.line(q + v(6., -6.), q + v(6., 6.), JADE);
            }
            if spins[n[3]] != spin {
                im.line(q + v(-6., 6.), q + v(6., 6.), JADE);
            }
        }
    }
    let mag = *history.last().unwrap();
    graph(
        im,
        "Blue and amber show opposite spins · periodic boundaries",
        "Magnetization per site",
        ("Initial", "Now"),
        history,
        &[("Magnetization", mag), ("Up fraction", (1. + mag) / 2.)],
    )
}
fn melt(q: f64) -> (f64, f64) {
    (
        q.min(0.) / 2.1 + (q - 334.).max(0.) / 4.18,
        (q / 334.).clamp(0., 1.),
    )
}
pub fn transition(p: &[f64], m: usize) -> Frame {
    let [q, mass] = params(p);
    let (temp, f) = melt(q / mass);
    let mut im = Image::new();
    if m == 0 {
        for j in 0..21 {
            for i in 0..42 {
                let id = (j * 42 + i) * 7;
                let x = 70. + 20. * i as f64;
                let y = 40. + 20. * j as f64;
                if ((id / 7) as f64) < 882. * f {
                    let a = q * 0.025 + noise(id) * TAU;
                    im.light(v(x, y) + V::from_angle(a) * 9., 6., ICE);
                } else {
                    let a = v(x, y);
                    bead(&mut im, a, 3.5, WHITE);
                    if i < 41 {
                        im.line(a, a + V::X * 20., JADE * 0.4);
                    }
                    if j < 20 {
                        im.line(a, a + V::Y * 20., JADE * 0.4);
                    }
                }
            }
        }
    } else {
        let at = |u: f64| {
            v(
                80. + 800. * u,
                300. - 1.95 * melt((800. * u - 100.) / mass).0,
            )
        };
        curve(&mut im, 400, ICE, at);
        bead(&mut im, at((q + 100.) / 800.), 9., GOLD);
    }
    graph(
        im,
        "Ice and liquid water · latent heat 334 kJ/kg",
        "Temperature · °C",
        ("−100 kJ", "700 kJ"),
        sample(|x| melt((800. * x - 100.) / mass).0),
        &[("Temperature · °C", temp), ("Liquid fraction", f)],
    )
    .marker((q + 100.) / 800.)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limits() {
        assert_eq!(melt(167.), (0., 0.5));
        assert_eq!(mixing_entropy([0, 6]), 0.);
        assert!((mixing_entropy([4, 4]) / 8. - 2f64.ln()).abs() < 1e-10);
        assert!(
            ((0..1000)
                .map(|i| distribution(i as f64 / 100.) / 100.)
                .sum::<f64>()
                - 1.)
                .abs()
                < 1e-9
        );
    }
}
