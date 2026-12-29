use super::*;

fn cloud(im: &mut Image, origin: V, angle: f64) {
    // Line-of-sight integral of the 2p density estimated with seeded
    // importance samples. r^4 exp(-r/a) is a gamma distribution.
    let axis = V::from_angle(angle);
    for i in 1..26001 {
        let r = -(0..5)
            .map(|j| noise(10 * i + j).max(1e-9).ln())
            .sum::<f64>()
            * 14.;
        let u = (2. * noise(i * 10 + 5) - 1.).cbrt();
        let p = origin
            + r * (axis * u + axis.perp() * (1. - u * u).sqrt() * (TAU * noise(10 * i + 6)).sin());
        im.stellar(p, if u > 0. { ICE * 0.17 } else { VIOLET * 0.21 });
    }
    im.light(origin, 15., GOLD * 0.34);
    im.stellar(origin, WHITE * 6.);
}
fn gas(im: &mut Image, element: usize, absorb: bool, power: f64) {
    let lines = library(element).1;
    let c = lines
        .iter()
        .map(|&(nm, k)| tint(nm) * k as f32)
        .sum::<Color>();
    let col = c / c.max_element();
    for i in 0..3 {
        let p = v(286. + 194. * i as f64, 220.);
        ring(im, p, v(29., 130.), ICE * 0.4);
        ring(im, p, v(31., 133.), WHITE * 0.18);
    }
    for y in [90., 350.] {
        im.line(v(285., y), v(674., y), ICE * 0.36);
    }
    for i in 1..1900 {
        let t = TAU * noise(3 * i);
        let p = v(
            286. + 388. * noise(3 * i + 1) + 28. * t.cos(),
            220. + 127. * t.sin() * noise(3 * i + 2),
        );
        im.stellar(p, col * (0.03 + power as f32 * 0.45));
    }
    if absorb {
        im.beam(v(24., 220.), v(284., 220.), WHITE * 1.5);
    } else {
        im.beam(v(284., 220.), v(674., 220.), col * power as f32);
    }
    for i in 0..180 {
        let nm = 380. + i as f64 * 2.;
        let gain = if absorb {
            1. - power
                * lines
                    .iter()
                    .map(|(n, a)| a * gauss((nm - n) / 4.))
                    .sum::<f64>()
                    .min(1.)
        } else {
            0.
        };
        im.line(
            v(675., 220.),
            v(918., 42. + i as f64 * 2.),
            tint(nm) * gain as f32 * 0.45,
        );
    }
    if !absorb {
        for &(l, a) in lines {
            im.beam(
                v(675., 220.),
                v(918., 42. + l - 380.),
                tint(l) * (a * power) as f32,
            );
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
        "transitionh" => {
            let [t, n] = params(p);
            let energy = 13.598287 * (0.25 - 1. / n.powi(2));
            let nm = HC / energy;
            if let Some(im) = im {
                cloud(im, v(236., 211.), -1.02);
                for k in 2..=9 {
                    let y = 55. + 1190. / (k * k) as f64;
                    let c = if n == k as f64 || k == 2 {
                        tint(nm) * 1.8
                    } else {
                        ICE * 0.36
                    };
                    im.line(v(425., y), v(561., y), c);
                }
                let from = 55. + 1190. / n.powi(2);
                im.beam(v(495., from), v(495., 352.5), tint(nm) * 0.42);
                im.stellar(
                    v(495., from + (352.5 - from) * (t / 35.).min(1.)),
                    WHITE * 5.,
                );
                let end = v(570. + 330. * t / 100., 225.);
                photon(im, end - v(156., 0.), end, tint(nm), t / 26.);
            }
            ResultLight::new(
                Light::single(nm, 0.23, 1., 32.),
                format!("Hydrogen · {n} → 2 · vacuum"),
                &[("Wavelength · nm", nm), ("Photon energy · eV", energy)],
            )
        }
        "emission" | "absorption" => {
            let absorption = key == "absorption";
            let (element, width, gain) = if absorption {
                (p[1] as usize, p[2] / 1000., p[0])
            } else {
                (p[0] as usize, p[1], p[2] / 100.)
            };
            let (name, lines) = library(element);
            let mut s = if absorption {
                input
                    .cloned()
                    .unwrap_or_else(|| Light::thermal(0., VISIBLE))
            } else {
                Light::emission(VISIBLE)
            };
            if absorption {
                filter(&mut s, lines, gain, width);
            } else {
                for &(n, a) in lines {
                    s.line(n, width, gain * a);
                }
            }
            let max = lines.iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0;
            if let Some(im) = im {
                gas(
                    im,
                    element,
                    absorption,
                    if absorption { 1. - (-gain).exp() } else { gain },
                );
            }
            ResultLight::new(
                s,
                name,
                &[
                    ("Strongest line · nm", max),
                    if absorption {
                        ("Line transmission · %", 100. * (-gain).exp())
                    } else {
                        ("Peak strength", gain)
                    },
                ],
            )
        }
        "photoelectric" => {
            let [nm, work, bias, mw] = params(p);
            let s = input
                .cloned()
                .unwrap_or_else(|| Light::single(nm, 0.001, 1., 50.));
            let current = if input.is_none() {
                if HC / nm > work + bias {
                    mw * nm / HC
                } else {
                    0.
                }
            } else {
                mw * s.integrate(|l| if HC / l > work + bias { l / HC } else { 0. })
                    / s.source_power().max(1e-24)
            };
            if let Some(im) = im {
                for x in [330., 790.] {
                    for j in 0..20 {
                        im.line(
                            v(x + j as f64, 58.),
                            v(x + j as f64, 384.),
                            ICE * (0.15 + gauss((j as f64 - 4.) / 4.) as f32),
                        );
                    }
                }
                for i in 0..4 {
                    let y = 105. + 72. * i as f64;
                    photon(
                        im,
                        v(40., y - 45.),
                        v(327., y),
                        if input.is_some() { WHITE } else { tint(nm) } * (mw / 5.) as f32,
                        i as f64 * 0.2,
                    );
                }
                for i in 1..=(current * 52.).min(500.) as u32 {
                    let p = v(350. + 440. * noise(i * 2), 100. + 236. * noise(i * 2 + 1));
                    im.line(p - v(19., 0.), p, ICE);
                    im.stellar(p, ICE * 3.);
                }
            }
            ResultLight::new(
                s,
                "Incident light · ideal collection",
                &[
                    ("Cutoff · nm", HC / (work + bias)),
                    ("Current · mA", current),
                ],
            )
        }
        _ => {
            let magnetic = key == "zeeman";
            let field = p[0];
            let (energy, delta, sigma, a) = if magnetic {
                (
                    HC / p[2],
                    5.7883818e-5 * field,
                    0.005,
                    p[1].to_radians().cos().powi(2),
                )
            } else {
                (
                    13.598287 * 0.75,
                    3. * 5.2917721e-11 * field * 1e6,
                    p[1] * 0.001,
                    0.,
                )
            };
            let mid = HC / energy;
            let half = if magnetic { 0.48 } else { 0.22 };
            let mut s = Light::emission([mid - half, mid + half]);
            for k in -1..=1 {
                let w = if k == 0 {
                    0.5 * (1. - a)
                } else {
                    0.25 * (1. + a)
                };
                s.line(HC / (energy + k as f64 * delta), sigma, w);
            }
            if let Some(im) = im {
                let strength = field / if magnetic { 12. } else { 60. };
                for j in -7..=7 {
                    let y = j as f64 * 21.;
                    curve(im, 60, ICE * (0.1 + strength as f32 * 0.4), |u| {
                        v(
                            45. + 335. * u,
                            210. + y * if magnetic {
                                1. + 0.25 * (TAU * u).cos()
                            } else {
                                1.
                            },
                        )
                    });
                }
                cloud(
                    im,
                    v(212., 210.),
                    if magnetic { p[1].to_radians() } else { 0. },
                );
                for (i, &[n, _, w]) in s.lines.iter().enumerate() {
                    let y = 208. + (i as f64 - 1.) * strength * 142.;
                    let c = tint(n) * (w as f32 + 0.22);
                    im.line(v(435., 208.), v(607., y), c);
                    im.beam(v(607., y), v(870., y), c);
                }
            }
            ResultLight::new(
                s,
                if magnetic {
                    "Normal triplet"
                } else {
                    "Hydrogen · linear Stark splitting"
                },
                &[
                    ("Shift · µeV", delta * 1e6),
                    (
                        "Separation · pm",
                        1e3 * (HC / (energy - delta) - HC / (energy + delta)),
                    ),
                ],
            )
        }
    }
}
