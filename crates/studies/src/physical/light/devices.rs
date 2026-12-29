use super::*;
pub(crate) fn bands(p: &[f64], mode: usize) -> Frame {
    let [a, n, gap] = params(p);
    let hop = 0.53 * (-1.35 * (a - 2.5)).exp();
    let levels = |u: f64| 2. * hop * (PI * u).cos();
    let edge = levels(1. / (n + 1.));
    let scale = 38.;
    let mut im = Image::new();
    for (sign, c) in [(1., ICE), (-1., GOLD)] {
        let y = 240. - sign * gap * 0.5 * scale;
        if mode == 0 {
            for i in 1..=n as usize {
                let end = y + scale * levels(i as f64 / (n + 1.));
                curve(&mut im, 62, c, |t| {
                    v(168. + 614. * t, y + (end - y) * t.powi(3))
                });
                im.line(v(782., end), v(900., end), c);
            }
            im.beam(v(52., y), v(168., y), c);
        } else {
            curve(&mut im, 360, c * 2., |u| {
                v(62. + 836. * u, y + scale * levels(u * 2. - 1.))
            });
            for i in 1..=n as usize {
                let k = i as f64 / (n + 1.);
                for u in [-k, k] {
                    im.stellar(v(480. + 418. * u, y + scale * levels(u)), WHITE * 3.);
                }
            }
        }
    }
    graph(
        im,
        "Lower and upper manifolds · independent orbitals",
        "Lower band · eV",
        ("0", "π/a"),
        sample(|t| levels(t) - gap * 0.5),
        &[
            ("Hopping · eV", hop),
            ("Gap · eV", (gap - 2. * edge).max(0.)),
            ("Bandwidth · eV", 2. * edge),
        ],
    )
}
pub(crate) fn pnjunction(p: &[f64], mode: usize) -> Frame {
    let [bias, na, nd] = params(p);
    let (a, d) = (na * 1e22, nd * 1e22);
    let built = KB * 300. * (a * d / 1e32).ln();
    let width =
        (2. * 11.7 * 8.8541878128e-12 / 1.602176634e-19 * (1. / a + 1. / d) * (built - bias))
            .sqrt();
    let peak = 2. * (built - bias) / width;
    let xp = width * d / (a + d);
    let xn = width - xp;
    let field = |x: f64| {
        if x < 0. {
            (1. + x / xp).max(0.)
        } else {
            (1. - x / xn).max(0.)
        }
    };
    let scale = 0.55e-6_f64.max(width * 1.26);
    let mut im = Image::new();
    let xcoord = |x: f64| 480. + 395. * x / scale;
    for i in 0..48 {
        let x = (i as f64 - 23.5) / 24. * scale;
        let col = if x < 0. { GOLD } else { ICE };
        let depleted = x >= -xp && x <= xn;
        for j in 0..12 {
            let p = v(xcoord(x), 105. + 24. * j as f64);
            if mode == 1 {
                im.stellar(p, col * 0.11);
            } else if depleted {
                im.line(p - v(4., 0.), p + v(4., 0.), col);
                if x > 0. {
                    im.line(p - v(0., 4.), p + v(0., 4.), col);
                }
            } else if x < 0. {
                ring(&mut im, p, V::splat(4.), GOLD * 0.55);
            } else {
                bead(&mut im, p, 3., ICE);
            }
        }
    }
    for lim in [-xp, xn] {
        im.beam(v(xcoord(lim), 55.), v(xcoord(lim), 425.), WHITE * 0.32);
    }
    if mode == 1 {
        curve(&mut im, 520, WHITE * 2., |t| {
            v(85. + 790. * t, 84. + 315. * field((t * 2. - 1.) * scale))
        });
    }
    graph(
        im,
        "p side · depletion region · n side",
        "Electric field magnitude · MV/m",
        (
            &format!("−{:.2} µm", scale * 1e6),
            &format!("{:.2} µm", scale * 1e6),
        ),
        sample(|t| peak * 1e-6 * field((t * 2. - 1.) * scale)),
        &[
            ("Built-in · V", built),
            ("Width · µm", width * 1e6),
            ("Peak field · MV/m", peak * 1e-6),
        ],
    )
}
fn slab(im: &mut Image, c: Color, intensity: f64, laser: bool, receive: bool) {
    let bright = intensity.clamp(0., 1.) as f32;
    let right = if laser { 660. } else { 775. };
    let left = if laser { 85. } else { 185. };
    for (i, (y, tint)) in [(185., ICE), (244., c), (261., GOLD)]
        .into_iter()
        .enumerate()
    {
        let h = if i == 1 { 17 } else { 59 };
        for j in 0..h {
            let p = v(left, y + j as f64);
            let col = tint
                * if i == 1 {
                    0.09 + bright * 0.49
                } else {
                    0.04 + 0.26 * (1. - j as f32 / 59.).powi(4)
                };
            im.line(p, p + v(right - left, 0.), col);
            im.line(
                p + v(right - left, 0.),
                p + v(right - left + 77., -38.),
                col * 1.4,
            );
        }
    }
    for j in 0..78 {
        let p = v(left + j as f64, 185. - j as f64 * 0.49);
        im.line(p, p + v(right - left, 0.), ICE * 0.04);
    }
    for i in 1..=190 {
        let p = v(
            left + noise(2 * i) * (right - left),
            195. + 39. * noise(i * 2 + 1),
        );
        im.stellar(p, ICE * 1.6);
        ring(im, p + v(0., 80.), V::splat(2.6), GOLD * 0.9);
        if i % 6 == 0 {
            im.light(v(p.x, 252.), 11., c * bright * 0.74);
        }
    }
    if laser {
        for x in [left, right] {
            im.beam(v(x, 182.), v(x, 319.), WHITE * 0.46);
        }
        im.beam(v(left, 252.), v(944., 252.), c * bright * 2.);
        for i in 1..=24 {
            im.line(v(right, 252.), v(952., 240. + i as f64), c * bright * 0.34);
        }
        im.light(v(right, 252.), 36., c * bright);
    } else {
        for j in 0..7 {
            let x = 231. + 80. * j as f64;
            let a = v(x, 181.);
            let b = v(x + (x - 480.) * 0.32, 35.);
            let (a, b) = if receive { (b, a) } else { (a, b) };
            photon(im, a, b, c * bright, j as f64 / 9.);
        }
    }
}
pub(super) fn solve(
    key: &str,
    p: &[f64],
    im: Option<&mut Image>,
    input: Option<&Light>,
) -> ResultLight {
    match key {
        "led" => {
            let [gap, current, qe] = params(p);
            let nm = HC / gap;
            let power = gap * current * qe * 0.01;
            if let Some(im) = im {
                slab(im, tint(nm), power / 50., false, false);
            }
            ResultLight::new(
                Light::single(nm, 0.02 * nm, power, 0.25 * nm),
                "LED · direct gap",
                &[("Wavelength · nm", nm), ("Power · mW", power)],
            )
        }
        "diodelaser" => {
            let [drive, threshold, length, peak] = params(p);
            let order = (2. * 3.5 * length * 1000. / peak).round();
            let nm = 2. * 3.5 * length * 1000. / order;
            let power = (drive - threshold).max(0.) * 0.52 * HC / nm;
            let mut s = Light::single(peak, 7., drive.min(threshold) * 0.002, 28.);
            s.line(nm, 0.015, power * 100.);
            if let Some(im) = im {
                slab(im, tint(nm), power / 40., true, false);
                let waves = length * 1000. / peak * 7.;
                curve(im, 540, WHITE * (power / 80.).min(1.) as f32, |t| {
                    v(85. + 575. * t, 252. + 6. * (PI * t * waves.min(96.)).sin())
                });
            }
            ResultLight::new(
                s,
                "Laser · spontaneous background and stimulated line",
                &[
                    ("Wavelength · nm", nm),
                    ("Power · mW", power),
                    ("Mode order", order),
                ],
            )
            .chart(
                "Stimulated output · mW",
                "0",
                "150 mA",
                sample(|t| (150. * t - threshold).max(0.) * 0.52 * HC / nm),
            )
        }
        _ => {
            let solar = key == "solarcell";
            let s = input.cloned().unwrap_or_else(|| {
                if solar {
                    Light::thermal(p[2], [180., 4000.])
                } else {
                    Light::single(p[0], 0.05, 1., 70.)
                }
            });
            let (eg, eff, power) = if solar {
                (1.12, 0.85, p[1] * 0.1)
            } else {
                (p[1], p[3] * 0.01, p[2])
            };
            let cutoff = HC / eg;
            let flux = s.source_power();
            let response =
                eff * s.integrate(|nm| if nm <= cutoff { nm / HC } else { 0. }) / flux.max(1e-24);
            let ma = response * power;
            if let Some(im) = im {
                slab(
                    im,
                    if solar || input.is_some() {
                        WHITE
                    } else {
                        tint(p[0])
                    },
                    (power / 80.).sqrt(),
                    false,
                    true,
                );
                for i in 1..=(ma * 4.).min(250.) as u32 {
                    let pt = v(136. + 676. * noise(2 * i), 371. + 18. * noise(i * 2 + 1));
                    im.line(pt, pt + v(16., 0.), ICE);
                    im.stellar(pt, ICE * 1.5);
                }
            }
            if solar {
                let voltage = p[0];
                let vt = KB * 300.;
                let current = |v: f64| ma - 1e-9 * (v / vt).exp_m1();
                let voc = vt * (ma * 1e9).ln_1p();
                ResultLight::new(
                    s,
                    "Solar cell · negative power indicates consumption",
                    &[
                        ("Open circuit · V", voc),
                        ("Short circuit · mA", ma),
                        ("Current · mA", current(voltage)),
                        ("Power · mW", current(voltage) * voltage),
                    ],
                )
                .chart(
                    "Power · mW",
                    "0 V",
                    format!("{voc:.3} V"),
                    sample(|u| u * voc * current(u * voc)),
                )
            } else {
                ResultLight::new(
                    s,
                    "Photodiode · incident spectrum",
                    &[
                        ("Cutoff · nm", cutoff),
                        ("Responsivity · A/W", response),
                        ("Current · mA", ma),
                    ],
                )
            }
        }
    }
}
