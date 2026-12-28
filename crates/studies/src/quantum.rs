use super::*;
fn chsh(x: f64) -> f64 {
    3. * (2. * x).cos() - (6. * x).cos()
}
fn counts(n: usize, k: usize, kind: &str) -> f64 {
    let a = n as f64;
    let poisson = (0..k).fold((-a).exp(), |q, i| q * a / (i + 1) as f64);
    match kind {
        "coherent" => poisson,
        "thermalstate" => (a / (1. + a)).powi(k as i32) / (1. + a),
        "numberstate" => {
            if n == k {
                1.
            } else {
                0.
            }
        }
        _ => {
            if k.is_multiple_of(2) {
                2. * poisson / (1. + (-2. * a).exp())
            } else {
                0.
            }
        }
    }
}
fn transmitted(n: usize, k: usize, eta: f64, key: &str) -> f64 {
    match key {
        "numberstate" if k > n => 0.,
        "numberstate" => {
            let choose = (0..k).fold(1., |x, j| x * (n - j) as f64 / (j + 1) as f64);
            choose * eta.powi(k as i32) * (1. - eta).powi((n - k) as i32)
        }
        "thermalstate" => {
            let mean = n as f64 * eta;
            (mean / (1. + mean)).powi(k as i32) / (1. + mean)
        }
        _ => counts(n, k, key),
    }
}
fn state(s: &Setup) -> Frame {
    let n = s.values[0] as usize;
    let a = n as f64;
    let eta = if matches!(s.study.as_str(), "numberstate" | "thermalstate") {
        s.values[1] * 0.01
    } else {
        1.
    };
    let bins: Vec<_> = (0..=40).map(|k| transmitted(n, k, eta, &s.study)).collect();
    let dir = V::from_angle(s.values[1].to_radians());
    let d = dir * a.sqrt();
    let f = |q: V| {
        let u = q.length_squared();
        let z = match s.study.as_str() {
            "coherent" => (-2. * (q - d).length_squared()).exp(),
            "thermalstate" => (-2. * u / (1. + 2. * a * eta)).exp() / (1. + 2. * a * eta),
            "numberstate" => {
                let (mut l, mut b) = (1., 0.);
                let mut sum = bins[0];
                for (i, &weight) in bins.iter().enumerate().take(n + 1).skip(1) {
                    let j = i as f64;
                    let next = ((2. * j - 1. - 4. * u) * l - (j - 1.) * b) / j;
                    b = l;
                    l = next;
                    sum += weight * l * if i.is_multiple_of(2) { 1. } else { -1. };
                }
                sum * (-2. * u).exp()
            }
            _ => {
                ((-2. * (q - d).length_squared()).exp()
                    + (-2. * (q + d).length_squared()).exp()
                    + 2. * (-2. * u).exp() * (4. * q.perp_dot(d)).cos())
                    / (2. * (1. + (-2. * a).exp()))
            }
        };
        2. * z / PI
    };
    let mut im = Image::new();

    let mean = if s.study == "wigner" {
        a * a.tanh()
    } else {
        a * eta
    };
    if s.mode == 0 {
        im.map(|x, y| {
            let q = v(x - 480., 240. - y) / 55.;
            let w = f(q);
            let base = if w < 0. { GOLD } else { ICE };
            base * (w.abs() * 5.) as f32
                + WHITE
                    * if q.x.abs().min(q.y.abs()) < 0.01 {
                        0.07
                    } else {
                        0.
                    }
        })
    } else {
        let peak = bins.iter().copied().fold(0., f64::max);
        for (i, k) in bins.iter().enumerate() {
            let x = 40. + i as f64 * 22.;
            for j in -7i32..=7 {
                let t = x + j as f64;
                im.line(
                    v(t, 438.),
                    v(t, 438. - 385. * k / peak),
                    ICE * (0.22 + 0.6 * (1. - j.abs() as f32 / 8.)),
                )
            }
        }
    }
    let origin = f(V::ZERO);
    Frame::new(
        im,
        if s.mode == 0 {
            "Complex amplitude   ·   cyan positive / amber negative"
        } else {
            "Photon probabilities   ·   normalized display height"
        },
        "Photon probability",
        "0",
        "40",
        bins,
    )
    .output("Mean count", mean)
    .output("Wigner at origin", origin)
    .metric("Mean photons", format!("{mean:.3}"))
    .metric("W(0)", format!("{origin:.4}"))
}
fn bloch(s: &Setup) -> Frame {
    let p = &s.values;
    let t = p[0].to_radians();
    let a = p[1].to_radians();
    let r = p[2] / 100.;
    let project = |x, y, z| v(480. + 190. * x, 240. - 190. * (0.94 * z - 0.34 * y));
    let mut im = Image::new();
    let q = project(r * t.sin() * a.cos(), r * t.sin() * a.sin(), r * t.cos());
    for i in 0..18 {
        let lon = TAU * i as f64 / 18.;
        for j in 0..500 {
            let u = TAU * j as f64 / 500.;
            im.light(
                project(u.sin() * lon.cos(), u.sin() * lon.sin(), u.cos()),
                1.,
                ICE * 0.043,
            );
            let lat = i as f64 / 9. - 1.;
            let w = (1. - lat * lat).sqrt();
            im.light(project(w * u.cos(), w * u.sin(), lat), 1., ICE * 0.06);
        }
    }
    im.beam(v(480., 240.), q, GOLD);
    im.light(q, 5., WHITE * 3.);
    if s.mode == 1 {
        im.beam(q, project(0., 0., r * t.cos()), ICE)
    }
    let prob = (1. + r * t.cos()) * 0.5;
    Frame::new(
        im,
        "Bloch vector   ·   north is |0⟩",
        "P(0) vs polar angle",
        "0°",
        "180°",
        sample(|u| 0.5 * (1. + r * (PI * u).cos())),
    )
    .marker(t / PI)
    .output("P(0)", prob)
    .output("Purity", (1. + r * r) * 0.5)
    .metric("P(0)", format!("{prob:.4}"))
    .metric("Purity", format!("{:.4}", (1. + r * r) * 0.5))
}
pub fn render(s: &Setup) -> Frame {
    let key = s.study.as_str();
    if key == "bloch" {
        return bloch(s);
    }
    if s.values.len() == 2 {
        return state(s);
    }
    let p = &s.values;
    let count = p[2] as usize;
    let vis = p[1] * 0.01;
    let mut im = Image::new();
    if matches!(key, "photon" | "eraser") {
        let tagged = key == "eraser";
        let split = tagged && s.mode != 2;
        let t = p[3] / 100.;
        let c = vis
            * if tagged {
                (2. * p[3].to_radians()).sin()
            } else {
                2. * (t * (1. - t)).sqrt()
            };
        let intensity = |x: f64, sign: f64| {
            let envelope = (-((x - 0.5) * 3.4).powi(2)).exp();
            0.5 * envelope * (1. + sign * c * (TAU * 10. * x + p[0].to_radians()).cos())
        };
        let sign = if s.mode == 2 { 0. } else { 1. };
        if s.mode == 0 {
            // Sample the joint outcome and screen position from a single CDF.
            let mut total = 0.;
            let mut cdf = Vec::new();
            for i in 0..if split { 1920 } else { 960 } {
                total += intensity((i % 960) as f64 / 960., if i < 960 { 1. } else { -1. });
                cdf.push(total)
            }
            for i in 0..count as u32 {
                let bin = cdf.partition_point(|q| *q < noise(23 + i * 3) * total);
                let dy = (-2. * noise(24 + i * 3).max(1e-10).ln()).sqrt()
                    * (TAU * noise(25 + i * 3)).cos();
                let y = if split {
                    if bin < 960 { 120. } else { 360. }
                } else {
                    240.
                };
                let pos = v((bin % 960) as f64, y + dy * if split { 32. } else { 72. });
                im.light(pos, 1.6, if bin < 960 { ICE * 2. } else { GOLD * 2. });
            }
        } else {
            im.map(|x, y| {
                let second = split && y >= 240.;
                let col = if second { GOLD } else { ICE };
                let z = if split {
                    (y % 240. - 120.) / 32.
                } else {
                    (y - 240.) / 72.
                };
                col * (intensity(x / 960., if second { -1. } else { sign })
                    * 2.
                    * (-0.5 * z * z).exp()) as f32
            })
        }
        return Frame::new(
            im,
            if split {
                "Orthogonal outcomes   ·   fringes above, complementary fringes below"
            } else if tagged {
                "Outcomes summed   ·   no interference"
            } else {
                "Single photons   ·   Gaussian screen envelope"
            },
            if split {
                "Top outcome · relative intensity"
            } else {
                "Expected relative intensity"
            },
            "Left",
            "Right",
            sample(|x| intensity(x, sign)),
        )
        .output("Visibility · %", 100. * sign * c.abs())
        .output("On axis", intensity(0.5, sign))
        .metric("Visibility", format!("{:.2}%", 100. * sign * c.abs()));
    }
    let (lo, hi) = match key {
        "hom" => (-6., 6.),
        "antibunch" => (-15., 15.),
        "bell" => (0., 90.),
        _ => (0., 180.),
    };
    let expected = |x: f64| match key {
        "hom" => 0.5 * (1. - vis * (-0.5 * (x / p[3]).powi(2)).exp()),
        "antibunch" => 1. - vis * (-x.abs() / p[3]).exp(),
        "bell" => 0.5 * (1. - vis * (2. * x.to_radians()).cos()),
        _ => 0.5 * (1. - vis * (2. * (x - p[3]).to_radians()).cos()),
    };
    let chance = expected(p[0]);
    let mut hits = 0;
    let seed = if key == "bell" {
        p[3] as u32 * 100000
    } else {
        33
    };
    for i in 0..count as u32 {
        let hit = noise(i * 3 + seed) < chance;
        if hit {
            hits += 1
        }
        if s.mode == 0 {
            let q = v(240. + if hit { 480. } else { 0. }, 240.)
                + V::from_angle(TAU * noise(i * 3 + seed + 1))
                    * 174.
                    * noise(i * 3 + seed + 2).sqrt();
            im.light(q, 1.25, if hit { ICE } else { GOLD });
        }
    }
    if s.mode == 1 {
        im.map(|x, y| {
            let a = if x < 480. { 1. - chance } else { chance };
            let col = if x < 480. { GOLD } else { ICE };
            // Radial falloff reaches zero before the two detector panels meet.
            let r = (x % 480. - 240.).hypot(y - 240.);
            let t = ((232. - r) / 52.).clamp(0., 1.);
            col * (2. * a * (-(r / 114.).powi(2)).exp() * t * t * (3. - 2. * t)) as f32
        })
    }
    let rate = hits as f64 / count as f64;
    let mut f = Frame::new(
        im,
        match key {
            "hom" => "Bunched / split pairs",
            "antibunch" => "No coincidence / coincidence   ·   normalized trials",
            _ => "Unlike / like polarization results",
        },
        "Expected fraction",
        format!("{lo}"),
        format!("{hi}"),
        sample(|u| expected(lo + (hi - lo) * u)),
    )
    .marker((p[0] - lo) / (hi - lo))
    .output("Expected fraction", chance)
    .output("Sampled fraction", rate)
    .metric("Expected", format!("{chance:.4}"))
    .metric("Sampled", format!("{rate:.4}"));
    if key == "bell" {
        let b = vis * chsh(p[0].to_radians()).abs();
        f = f
            .output("CHSH |S|", b)
            .metric("CHSH |S|", format!("{b:.4}"))
    }
    f
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn loss_and_complementary_channels() {
        for key in ["numberstate", "thermalstate"] {
            let mean = (0..400)
                .map(|k| k as f64 * transmitted(5, k, 0.4, key))
                .sum::<f64>();
            assert!((mean - 2.).abs() < 1e-10)
        }
        let mut s = ALL.iter().find(|l| l.key == "eraser").unwrap().preset();
        s.mode = 2;
        let sum = render(&s).series;
        s.values[0] = 120.;
        assert_eq!(sum, render(&s).series);
        s.mode = 1;
        assert_ne!(sum, render(&s).series);
    }
    #[test]
    fn limits() {
        assert!((chsh(PI / 8.) - 8f64.sqrt()).abs() < 1e-12);
        for key in ["wigner", "numberstate", "thermalstate", "coherent"] {
            assert!(((0..400).map(|k| counts(3, k, key)).sum::<f64>() - 1.).abs() < 1e-10)
        }
    }
}
