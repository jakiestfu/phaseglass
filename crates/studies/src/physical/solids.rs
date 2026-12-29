use super::*;

// Kirsch solution in polar coordinates. q = (a/r)^2. Retardance depends
// on the principal difference, invariant to the rotation of the basis.
fn principal(q: f64, cos2: f64, sin2: f64) -> f64 {
    (-q + (1. - 2. * q + 3. * q * q) * cos2).hypot((1. + 2. * q - 3. * q * q) * sin2)
}
// Ideal dark-field circular polariscope. Optical path difference in nm.
fn fringes(delay: f64) -> Color {
    let light = |nm: f64| (PI * delay / nm).sin().powi(2) as f32;
    glam::vec3(light(645.), light(535.), light(455.)) * 0.63
}

// Leading mode-I principal stress difference K |sin θ| / sqrt(2πr).
// The caller supplies local distances in metres, K in MPa sqrt(m).
fn tip_difference(k: f64, local: V) -> f64 {
    let r = local.length();
    if r == 0. {
        return 0.;
    }
    k * (local.y / r).abs() / (TAU * r).sqrt()
}
pub fn stress(p: &[f64], m: usize) -> Frame {
    let [load, r, h, a] = params(p);
    let axis = V::from_angle(-a.to_radians());
    let mut im = Image::new();
    im.map(|x, y| {
        let u = v(axis.x, -axis.y).rotate((v(x, y) - CENTER) / 8.);
        let d = u.length_squared();
        if d < r * r {
            return Color::ZERO;
        }
        let q = r * r / d;
        let angle = v(u.x * u.x - u.y * u.y, 2. * u.x * u.y) / d;
        let delta = load.abs() * principal(q, angle.x, angle.y);
        let illumination = if m == 2 {
            // Rotate (σrr − σθθ, 2τrθ) back into the fixed analyzer basis.
            let polar = v(
                -q + (1. - 2. * q + 3. * q * q) * angle.x,
                -(1. + 2. * q - 3. * q * q) * angle.y,
            );
            let lab = axis.rotate(axis).rotate(angle.rotate(polar));
            let transmission = lab.y.powi(2) / lab.length_squared().max(1e-18);
            fringes(60. * h * delta) * transmission as f32
        } else if m == 0 {
            fringes(60. * h * delta)
        } else {
            let f = (delta / 55.).min(1.) as f32;
            ICE * f + GOLD * f.powi(2) * 1.9
        };
        illumination
            * ((460. - (x - 480.).abs()).min(225. - (y - 240.).abs()) / 34.).clamp(0., 1.) as f32
    });
    ring(&mut im, CENTER, V::splat(8. * r), WHITE * 0.64);
    for sign in [-1., 1.] {
        im.arrow(
            CENTER + sign * axis * (r * 8. + 12. + (-load).max(0.) * 1.95),
            axis * sign * (load * 1.95),
            WHITE,
        );
    }
    graph(
        im,
        "Principal stress difference · transverse cut from the hole edge",
        "Stress difference · MPa",
        ("Edge", "30 mm"),
        sample(|f| load.abs() * principal((r / (r + f * (30. - r))).powi(2), -1., 0.)),
        &[
            ("Transverse hoop · MPa", 3. * load),
            ("Far strain · µε", load * 1e3 / 3.),
            ("Peak delay · nm", 60. * h * 3. * load.abs()),
        ],
    )
}
fn beam_grid(
    deflection: impl Fn(f64) -> f64,
    depth: f64,
    stress: impl Fn(f64, f64) -> f64,
) -> Image {
    let mut im = Image::new();
    let point = |x, y| v(98. + 764. * x, 174. + deflection(x) + y * depth);
    for i in -22i32..=22 {
        let y = i as f64 / 22.;
        for j in 0..48 {
            let x = j as f64 / 48.;
            let s = stress(x, y);
            let color = if s < 0. { ICE } else { GOLD };
            im.line(
                point(x, y),
                point(x + 1. / 48., y),
                (WHITE * 0.11 + color * s.abs() as f32) * if i.abs() == 22 { 1.5 } else { 0.4 },
            );
        }
    }
    for j in 0..=28 {
        let x = j as f64 / 28.;
        im.line(point(x, -1.), point(x, 1.), WHITE * 0.16);
    }
    im
}
pub fn bending(p: &[f64], m: usize) -> Frame {
    let [force, h, e] = params(p);
    let moment = 0.04 * (h * 0.001).powi(3) / 12.;
    let tip = force / (3. * e * 1e9 * moment);
    let stress = force * h * 0.0005 / moment / 1e6;
    let shape = |x: f64| x * x * (3. - x) * 0.5;
    let mut im = beam_grid(
        |x| tip * 3900. * shape(x),
        h * 1.4,
        |x, y| {
            if m == 1 {
                -y * (1. - x) * stress / 60.
            } else {
                -0.6
            }
        },
    );
    let arrow = v(0., force * 0.44);
    im.arrow(v(862., 168. + 3900. * tip - h * 1.4) - arrow, arrow, GOLD);
    graph(
        im,
        "Cantilever · displacement magnified about 5×",
        "Deflection · mm",
        ("Clamp", "Free end"),
        sample(|x| tip * 1e3 * shape(x)),
        &[("Tip · mm", tip * 1e3), ("Root stress · MPa", stress)],
    )
}
pub fn buckling(p: &[f64], m: usize) -> Frame {
    let [f, b, e] = params(p);
    let critical = PI * PI * e * 1e9 * 0.015_f64.powi(4) / 12.;
    let amp = b / (1. - f);
    let shape = |u: f64| (PI * u).sin();
    let mut im = beam_grid(|x| 1.55 * amp * shape(x), 20., |x, y| y * f * shape(x));
    if m == 1 {
        curve(&mut im, 100, JADE, |x| {
            v(98. + 764. * x, 174. + 1.55 * b * shape(x))
        });
    }
    for s in [-1., 1.] {
        im.arrow(v(480. + s * 455., 174.), v(-s * 69. * f, 0.), GOLD);
    }
    graph(
        im,
        "Pinned column · first mode only",
        "Midpoint bow · mm",
        ("Unloaded", "99% critical"),
        sample(|x| b / (1. - 0.99 * x)),
        &[
            ("Euler load · N", critical),
            ("Load · N", critical * f),
            ("Bow · mm", amp),
        ],
    )
    .marker(f / 0.99)
}
pub fn fracture(p: &[f64], m: usize) -> Frame {
    let [cycles, s, a0, kc] = params(p);
    let initial = a0 * 0.001;
    let critical = (kc / s).powi(2) / PI;
    let rate = 0.5e-10 * (s * PI.sqrt()).powi(3);
    let life = ((1. / initial.sqrt() - 1. / critical.sqrt()) / rate).max(0.);
    let length = |n: f64| (1. / initial.sqrt() - rate * n.min(life)).powi(-2);
    let a = length(cycles * 1000.);
    let k = s * (PI * a).sqrt();
    let mut im = Image::new();
    let scale = 360. / (a + 0.01);
    let w = a * scale;
    im.map(|x, y| {
        if m == 1 {
            // 1 µm per sample, restrict to the near field. Average four
            // subpixel rays where fringe spacing falls below one sample.
            let local = v(x, y) - CENTER;
            let distance = local.length();
            let window = ((200. - distance) / 45.).clamp(0., 1.) as f32;
            if window == 0. || (local.x < 0. && local.y.abs() < 1.) {
                return Color::ZERO;
            }
            let color = |q: V| fringes(1.5 * tip_difference(k, q * 1e-6));
            if distance < 32. {
                return [
                    v(-0.25, -0.25),
                    v(-0.25, 0.25),
                    v(0.25, -0.25),
                    v(0.25, 0.25),
                ]
                .into_iter()
                .map(|d| color(local + d))
                .sum::<Color>()
                    * 0.25;
            }
            return color(local) * window;
        }
        let d = (v(x, y) - CENTER).abs();
        let q = d - v(w, 0.);
        let r = (q.length() / 80.).max(0.005);
        let cos = ((1. + q.x / q.length().max(0.001)) * 0.5).sqrt();
        let intensity = (k / kc * cos / r.sqrt()) as f32;
        if d.x < w && d.y < 1. + (1. - (d.x / w).powi(2)).sqrt() * k * 0.35 {
            return Color::ZERO;
        }
        let f = (-r).exp() as f32;
        ICE * 0.09 * f + GOLD * intensity * intensity * f * 0.34
    });
    if m == 0 {
        for sign in [-1., 1.] {
            im.beam(
                CENTER + v(sign * initial * scale, 0.),
                CENTER + v(sign * w, 0.),
                GOLD * 0.5,
            );
        }
    }
    graph(
        im,
        if cycles * 1000. >= life {
            "Critical toughness reached · growth stopped"
        } else if m == 1 {
            "Right crack tip · leading elastic field within 200 µm"
        } else {
            "Center crack under cyclic tension · opening exaggerated"
        },
        "Half length · mm",
        ("0", "100 kcycles"),
        sample(|x| length(x * 1e5) * 1e3),
        &[
            ("Half length · mm", a * 1e3),
            ("Intensity · MPa√m", k),
            ("Critical cycles", life),
        ],
    )
    .marker(cycles / 100.)
}
pub fn blockshear(p: &[f64], m: usize) -> Frame {
    let [s, g, h] = params(p);
    let strain = s / g;
    let mut im = Image::new();
    let depth = 1.55 * h;
    let map = |x: f64, y: f64| CENTER + v(x - y * 20. * strain, y);
    for j in -12..=12 {
        let f = j as f64 / 12.;
        im.line(map(f * 240., -depth), map(f * 240., depth), ICE * 0.65);
        im.line(map(-240., f * depth), map(240., f * depth), JADE * 0.47);
    }
    if m == 1 {
        ring(&mut im, CENTER, V::splat(0.78 * depth), WHITE * 0.45);
    }
    curve(&mut im, 220, GOLD * 1.6, |t| {
        let p = V::from_angle(t * TAU) * (0.78 * depth);
        map(p.x, p.y)
    });
    graph(
        im,
        "Midplane fixed · amber circle deforms with the block",
        "Displacement · mm",
        ("Base", "Top"),
        sample(|u| strain * h * (u - 0.5)),
        &[("Shear strain", strain), ("Offset · mm", strain * h)],
    )
}
pub fn torsion(p: &[f64], m: usize) -> Frame {
    let [torque, r, g] = params(p);
    let j = PI * (r / 1000.).powi(4) / 2.;
    let twist = torque / (g * 1e9 * j);
    let stress = torque * r * 1e-9 / j;
    let mut im = Image::new();
    let map = |u: f64, a: f64| {
        let q = V::from_angle(a + twist * u * 8.);
        if m == 0 {
            CENTER + v(670. * (u - 0.5) + 45. * q.x, q.y * r * 7.)
        } else {
            CENTER + q * (u * r * 10.)
        }
    };
    for i in 0..=32 {
        curve(&mut im, 120, ICE * 0.26, |u| map(i as f64 / 32., TAU * u));
    }
    for i in 0..24 {
        curve(
            &mut im,
            140,
            if i == 0 { GOLD * 2. } else { JADE * 0.6 },
            |u| map(u, i as f64 * TAU / 24.),
        );
    }
    graph(
        im,
        if m == 0 {
            "Surface generators · 8× twist"
        } else {
            "Nested sections along the shaft · 8× twist"
        },
        "Shear stress · MPa",
        ("Center", "Surface"),
        sample(|u| stress * u),
        &[
            ("Twist · °", twist.to_degrees()),
            ("Surface stress · MPa", stress),
        ],
    )
}
fn spring(im: &mut Image, x: f64) {
    im.beam(v(90., 130.), v(90., 350.), WHITE * 0.55);
    curve(im, 720, ICE, |u| {
        let a = TAU * u * 13.;
        v(96. + u * (x - 96.) + 5. * a.cos(), 240. + 46. * a.sin())
    });
    im.beam(v(x, 150.), v(x, 330.), JADE * 0.75);
    bead(im, v(x + 61., 240.), 60., GOLD);
}
pub fn impact(p: &[f64], m: usize) -> Frame {
    let [f, s, mass, k] = params(p);
    let w = (k * 1000. / mass).sqrt();
    let phase = PI * f / 100.;
    let x = s * phase.sin() / w;
    let e = 0.5 * mass * s * s;
    let mut im = Image::new();
    spring(&mut im, 730. - x * 1950.);
    if m == 1 {
        let bar = v(95. + 760. * phase.sin().powi(2), 400.);
        im.beam(v(95., 400.), bar, ICE);
        im.beam(bar, v(855., 400.), GOLD);
    }
    graph(
        im,
        "Impact · blue elastic energy and gold kinetic energy in Energy view",
        "Contact force · N",
        ("Touch", "Release"),
        sample(|u| s * w * mass * (PI * u).sin()),
        &[
            ("Compression · mm", x * 1000.),
            ("Elastic energy · J", e * phase.sin().powi(2)),
            ("Contact · ms", 1000. * PI / w),
        ],
    )
    .marker(f / 100.)
}
pub fn oscillator(p: &[f64], m: usize) -> Frame {
    let [f, z, n, a] = params(p);
    let response = |hz: f64| v(1. - (hz / n).powi(2), 2. * z * hz / n);
    let amp = |hz: f64| 1. / ((TAU * n).powi(2) * response(hz).length());
    let lag = response(f).to_angle();
    let phase = a.to_radians();
    let mut im = Image::new();
    // Show the response over two periods, with a common displacement scale.
    let gain = 1080. * amp(f);
    let point = |u: f64| v(75. + u * 810., 240. - gain * (2. * TAU * u - lag).cos());
    curve(&mut im, 360, ICE * 0.7, |u| {
        v(75. + u * 810., 240. - 45. * (2. * TAU * u).cos())
    });
    curve(&mut im, 360, GOLD * 1.6, point);
    let now = point(phase / (2. * TAU));
    im.line(v(now.x, 48.), v(now.x, 432.), WHITE * 0.35);
    bead(&mut im, now, 7., GOLD);
    if m == 1 {
        let c = v(800., 115.);
        ring(&mut im, c, V::splat(70.), WHITE * 0.24);
        im.arrow(c, V::from_angle(phase) * 70., ICE);
        im.arrow(c, V::from_angle(phase - lag) * 70., GOLD);
    }
    graph(
        im,
        "Blue drive · gold displacement over two cycles",
        "Amplitude · mm",
        ("0 Hz", "8 Hz"),
        sample(|u| amp(8. * u) * 1e3),
        &[
            ("Amplitude · mm", amp(f) * 1e3),
            ("Lag · °", lag.to_degrees()),
        ],
    )
    .marker(f / 8.)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tip_fringe_scaling() {
        let diff = |q| tip_difference(12., q);
        assert_eq!(diff(V::X * 1e-4), 0.);
        assert!((diff(V::Y * 1e-5) / diff(V::Y * 4e-5) - 2.).abs() < 1e-10);
    }
    #[test]
    fn crossed_polarizers_extinguish_on_axis() {
        let frame = stress(&[12., 9., 3., 0.], 2);
        let (pixels, _) = frame.image.layers();
        assert_eq!(pixels[240 * WIDTH + 620], Color::ZERO);
        assert!(pixels[290 * WIDTH + 620].max_element() > 0.);
    }
    #[test]
    fn kirsch_boundary() {
        assert_eq!(principal(1., -1., 0.), 3.);
        assert_eq!(principal(1., 1., 0.), 1.);
        assert_eq!(principal(0., 0., 1.), 1.);
    }
}
