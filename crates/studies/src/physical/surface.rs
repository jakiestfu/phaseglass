use super::*;

// Axisymmetric surfaces reconstructed from a meridional radius function.
// The tangent gives the local normal for grazing highlights and thin films.
fn liquid(
    im: &mut Image,
    center: V,
    length: f64,
    radius: impl Fn(f64) -> f64,
    film: Option<f64>,
    wire: bool,
) {
    let mut last = None;
    for i in 0..=length.ceil() as usize {
        let x = (center.x - length * 0.5).round() + i as f64;
        let t = ((x - center.x) / length + 0.5).clamp(0., 1.);
        let r = radius(t);
        let a = (t - 0.001).max(0.);
        let b = (t + 0.001).min(1.);
        let slope = (radius(b) - radius(a)) / (length * (b - a));
        let normal = (1. + slope * slope).sqrt();
        if let Some((a, b)) = last {
            for s in [-1., 1.] {
                im.line(v(a, center.y + s * b), v(x, center.y + s * r), ICE * 1.24);
            }
        }
        last = Some((x, r));
        if wire {
            continue;
        }
        for j in -(r as i32)..=r as i32 {
            let y = j as f64 / r.max(0.01);
            let z = (1. - y * y).max(0.).sqrt() / normal;
            let f = 0.035 + 0.8 * (1. - z).powi(3);
            let spec = ((0.4 * slope - 0.55 * y) / normal + 0.733 * z)
                .clamp(0., 1.)
                .powi(55);
            let mut color = ICE * 0.27;
            if let Some(nm) = film {
                let phase = TAU * nm * (1.333_f64.powi(2) - 1. + z * z).sqrt();
                let light = |wave: f64| (phase / wave).sin().powi(2) as f32;
                color = glam::vec3(light(645.), light(540.), light(455.)) * 1.7;
            }
            im.add(
                x.round() as i32,
                center.y as i32 + j,
                color * (f + 0.09) as f32 + WHITE * spec as f32,
            );
        }
    }
    if wire {
        for j in -5..=5 {
            curve(im, 200, JADE * 0.58, |u| {
                center + v(length * (u - 0.5), radius(u) * j as f64 / 6.)
            });
        }
    }
}
fn sphere(im: &mut Image, center: V, rx: f64, ry: f64, film: Option<f64>, wire: bool) {
    liquid(
        im,
        center,
        rx * 2.,
        |t| ry * (4. * t * (1. - t)).max(0.).sqrt(),
        film,
        wire,
    );
}
pub fn droplets(p: &[f64], m: usize) -> Frame {
    let [t, s, r, g] = params(p);
    let merged = r * 2f64.cbrt();
    let omega = (8. * g * 1e-3 / (1000. * (merged * 1e-3).powi(3))).sqrt();
    let change = |ms: f64| 1. + 0.2 * s / 0.65 * (omega * ms * 0.001).cos() * (-ms / 25.).exp();
    let mut im = Image::new();
    let scale = 75_f64.min(450. / (2. * r + 6. * s));
    if t < 0. {
        for sign in [-1., 1.] {
            let center = CENTER + v(sign * (r - s * t / 2.) * scale, 0.);
            sphere(&mut im, center, r * scale, r * scale, None, m == 1);
            im.arrow(center, v(-sign * s * 80., 0.), GOLD);
        }
    } else {
        let a = change(t);
        sphere(
            &mut im,
            CENTER,
            scale * merged * a,
            scale * merged / a.sqrt(),
            None,
            m == 1,
        );
    }
    graph(
        im,
        "Contact at 0 ms · merger is instantaneous",
        "Axial radius after contact · mm",
        ("0 ms", "30 ms"),
        sample(|u| change(30. * u) * merged),
        &[
            ("Merged radius · mm", merged),
            ("Frequency · Hz", omega / TAU),
            ("Volume · µL", 8. * PI * r.powi(3) / 3.),
        ],
    )
    .marker(t / 30.)
}
pub fn capillary(p: &[f64], m: usize) -> Frame {
    let [r, a] = params(p);
    let rise = |r: f64| 2. * 72. * a.to_radians().cos() / (r * G);
    let h = rise(r);
    let w = 16. + 38. * r;
    let y = 240. - h * 1.8;
    let mut im = Image::new();
    im.map(|x, row| {
        let d = (x - 480.).abs();
        let inside = d < w;
        let level = if inside {
            y - (d / w).powi(4) * a.to_radians().cos() * 8.
        } else {
            240.
        };
        if row < level {
            return Color::ZERO;
        }
        let c = if m == 1 {
            GOLD * ((row - level) / 400.) as f32
        } else {
            ICE * (0.045 + 0.27 * (-(row - level) / 58.).exp()) as f32
        };
        c * ((1. - (x - 480.).abs() / 480.) * (1. - (row / 480.).powi(6))) as f32
    });
    for sign in [-1., 1.] {
        let x = 480. + sign * w;
        im.beam(v(x, 24.), v(x, 450.), WHITE * 0.33);
        im.line(v(x, 240.), v(480. + 400. * sign, 240.), ICE);
    }
    curve(&mut im, 140, JADE * 1.7, |t| {
        v(
            480. + (2. * t - 1.) * w,
            y - (2. * t - 1.).powi(4) * a.to_radians().cos() * 8.,
        )
    });
    im.arrow(v(320., 240.), v(0., -h * 1.8), GOLD);
    graph(
        im,
        "Gold arrow shows equilibrium displacement · pressure relative to local surface",
        "Rise · mm",
        ("0.15 mm", "2 mm"),
        sample(|x| rise(0.15 + 1.85 * x)),
        &[("Rise · mm", h), ("Pressure jump · Pa", h * G)],
    )
    .marker((r - 0.15) / 1.85)
}
// Solve 2u/cosh(u) = distance / radius below the fold u tanh(u) = 1.
fn waist(ratio: f64) -> f64 {
    let (mut lo, mut hi) = (0., 1.19967864);
    for _ in 0..50 {
        let u: f64 = (lo + hi) / 2.;
        if 2. * u / u.cosh() < ratio {
            lo = u
        } else {
            hi = u
        }
    }
    1. / hi.cosh()
}
pub fn film(p: &[f64], m: usize) -> Frame {
    let [d, nm, r] = params(p);
    let a = waist(d);
    let shape = |u: f64| a * ((u - 0.5) * d / a).cosh();
    let mut im = Image::new();
    liquid(
        &mut im,
        CENTER,
        208. * d,
        |u| 208. * shape(u),
        Some(nm),
        m == 1,
    );
    for sign in [-1., 1.] {
        ring(
            &mut im,
            CENTER + V::X * 104. * d * sign,
            v(14., 208.),
            WHITE * 0.65,
        );
    }
    graph(
        im,
        "Side view · ring radius sets the scale",
        "Film radius · mm",
        ("Left ring", "Right ring"),
        sample(|u| r * shape(u)),
        &[
            ("Neck · mm", r * a),
            ("Gap · mm", d * r),
            ("Area · mm²", PI * a * a * r * r * (d / a + (d / a).sinh())),
        ],
    )
}
pub fn tension(p: &[f64], m: usize) -> Frame {
    let [r, g] = params(p);
    let mut im = Image::new();
    let radius = 45. + 25. * r;
    let jump = |r: f64| if m == 0 { 4. * g / r } else { 2. * g / r };
    sphere(
        &mut im,
        CENTER,
        radius,
        radius,
        if m == 0 { Some(460.) } else { None },
        false,
    );
    for i in 0..16 {
        let n = V::from_angle(i as f64 * TAU / 16.);
        im.arrow(CENTER + n * radius * 0.62, n * radius * 0.31, WHITE * 0.65);
    }
    graph(
        im,
        "Inside minus outside pressure · radius exaggerated",
        if m == 0 {
            "Bubble pressure · Pa"
        } else {
            "Drop pressure · Pa"
        },
        ("0.25 mm", "6 mm"),
        sample(|x| jump(0.25 + 5.75 * x)),
        &[
            ("Bubble pressure · Pa", 4. * g / r),
            ("Drop pressure · Pa", 2. * g / r),
            ("Bubble energy · µJ", 8. * PI * r * r * g * 0.001),
            ("Drop energy · µJ", 4. * PI * r * r * g * 0.001),
        ],
    )
    .marker((r - 0.25) / 5.75)
}
fn cap_radius(angle: f64, vol: f64) -> f64 {
    let c = angle.cos();
    (3. * vol / (PI * (1. - c).powi(2) * (2. + c))).cbrt()
}
pub fn wetting(p: &[f64], m: usize) -> Frame {
    let [degrees, vol, g] = params(p);
    let a = degrees.to_radians();
    let r = cap_radius(a, vol);
    let height = 1. - a.cos();
    let scale = (340. / height).min(390. / a.min(PI / 2.).sin());
    let base = 240. + height * scale / 2.;
    let center = v(480., base + scale * a.cos());
    let mut im = Image::new();
    im.map(|x, y| {
        let q = (v(x, y) - center) / scale;
        if y > base || q.length_squared() > 1. {
            return Color::ZERO;
        }
        let z = (1. - q.length_squared()).sqrt();
        ICE * (0.05 + 0.55 * (1. - z).powi(3)) as f32
            + WHITE * (-100. * (q - v(-0.35, -0.83)).length_squared()).exp() as f32
    });
    im.beam(v(36., base), v(924., base), JADE * 0.6);
    curve(&mut im, 300, ICE * 1.6, |u| {
        center + V::from_angle((2. * u - 1.) * a - PI * 0.5) * scale
    });
    let contact = v(480. + scale * a.sin(), base);
    curve(&mut im, 120, GOLD, |u| {
        contact + V::from_angle(PI + u * a) * 68.
    });
    if m == 1 {
        im.beam(contact, contact - V::from_angle(a) * 126., GOLD * 0.5);
        im.line(center, contact, WHITE * 0.6);
    }
    graph(
        im,
        "Sessile drop · gold marks the contact angle",
        "Footprint radius · mm",
        ("15°", "165°"),
        sample(|x| {
            let b = (15. + 150. * x).to_radians();
            cap_radius(b, vol) * b.sin()
        }),
        &[
            ("Height · mm", r * height),
            ("Footprint · mm", r * a.sin()),
            ("Pressure · Pa", 2. * g / r),
        ],
    )
    .marker((degrees - 15.) / 150.)
}
fn growth(w: f64, g: f64) -> f64 {
    let k = TAU / w;
    500. * g * k * k * (1. - k * k)
}
pub fn plateau(p: &[f64], m: usize) -> Frame {
    let [ms, w, g] = params(p);
    let rate = growth(w, g);
    let amp = if rate > 0. {
        0.02 * (rate.sqrt() * ms * 0.001).exp()
    } else {
        0.02 * ((-rate).sqrt() * ms * 0.001).cos()
    };
    let profile = |x: f64| 1. + amp.min(0.2) * (TAU * 24. * x / w).cos();
    let mut im = Image::new();
    if m == 0 {
        liquid(&mut im, CENTER, 864., |u| 36. * profile(u), None, false);
        curve(&mut im, 500, ICE * 0.6, |u| {
            v(48. + 864. * u, 240. + 510. * (profile(u) - 1.))
        });
    } else {
        let at = |u: f64| {
            v(
                70. + 820. * u,
                400. - 300. * growth(4. + 14. * u, g).max(0.).sqrt() / (125. * g).sqrt(),
            )
        };
        curve(&mut im, 500, JADE, at);
        bead(&mut im, at((w - 4.) / 14.), 7., GOLD);
    }
    graph(
        im,
        if amp >= 0.2 {
            "Linear limit reached · held before breakup"
        } else {
            "1 mm jet · perturbation also shown at exaggerated scale"
        },
        "Radius · mm",
        ("0 mm", "24 mm"),
        sample(profile),
        &[
            ("Growth · s⁻¹", rate.max(0.).sqrt()),
            ("Amplitude · mm", amp.min(0.2)),
        ],
    )
}
pub fn marangoni(p: &[f64], m: usize) -> Frame {
    let [t, g, h, mu] = params(p);
    let flow = |z: f64| g * h * z * (3. * z - 2.) / (4. * mu);
    let mut im = Image::new();
    for i in 0..=48 {
        let z = i as f64 / 48.;
        let y = 410. - 340. * z;
        let u = flow(z);
        let c = if u > 0. { GOLD } else { ICE };
        if m == 0 {
            for j in 0..28 {
                let x = 60. + (noise(1 + i * 30 + j) * 840. + 32. * u * t).rem_euclid(840.);
                im.line(v(x, y), v(x + u * 7., y), c);
                im.light(v(x, y), 1.8, c * 0.5);
            }
        } else {
            im.arrow(v(480., y), v(95. * u, 0.), c);
        }
    }
    im.beam(v(55., 70.), v(905., 70.), JADE * 0.6);
    im.line(v(55., 410.), v(905., 410.), WHITE * 0.5);
    graph(
        im,
        "Increasing tension drives surface motion · return current below",
        "Velocity · mm/s",
        ("Floor", "Surface"),
        sample(flow),
        &[
            ("Surface · mm/s", flow(1.)),
            ("Return · mm/s", flow(1. / 3.)),
        ],
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limits() {
        for d in [0.2, 0.8, 1.32] {
            let a = waist(d);
            assert!((a * (d / (2. * a)).cosh() - 1.).abs() < 1e-10);
        }
        assert!(growth(5., 72.) < 0. && growth(8., 72.) > 0.);
        assert!((cap_radius(PI / 2., 2. * PI / 3.) - 1.).abs() < 1e-10);
    }
}
