use super::*;
use glam::{DVec3, DVec4, dvec3, dvec4};

// Absolute angles measured from downward vertical. Solve the two coupled
// torque equations before each Runge–Kutta stage, rather than alternating arms.
fn derivative(q: DVec4) -> DVec4 {
    let [a, b, w, u] = q.to_array();
    let (s, c) = (a - b).sin_cos();
    let x = -2. * G * a.sin() - s * u * u;
    let y = -G * b.sin() + s * w * w;
    let dw = (x - c * y) / (2. - c * c);
    dvec4(w, u, dw, y - c * dw)
}
fn step(q: DVec4, h: f64) -> DVec4 {
    let a = derivative(q);
    let b = derivative(q + a * h * 0.5);
    let c = derivative(q + b * h * 0.5);
    let d = derivative(q + c * h);
    q + (a + 2. * b + 2. * c + d) * (h / 6.)
}
fn energy(q: DVec4) -> f64 {
    let [a, b, w, u] = q.to_array();
    w * w + 0.5 * u * u + w * u * (a - b).cos() - G * (2. * a.cos() + b.cos())
}
pub fn pendulum(p: &[f64], m: usize) -> Frame {
    let [t, a, b] = params(p);
    let mut q = dvec4(a.to_radians(), b.to_radians(), 0., 0.);
    let initial = energy(q);
    // Integrate both releases on exactly the same grid in every view.
    let mut twin = q + DVec4::X * 0.1f64.to_radians();
    let mut alternate = vec![];
    let mut path = vec![];
    let mut series = vec![];
    let joint = |a: f64| v(a.sin(), a.cos()) * 98.;
    let end = |state: DVec4| CENTER + joint(state.x) + joint(state.y);
    let distance = |a, b| end(a).distance(end(b)) / 98.;
    let steps = (t * 500.).ceil() as usize;
    for i in 0..=steps {
        if i > 0 {
            let dt = if i == steps {
                t - (i - 1) as f64 / 500.
            } else {
                0.002
            };
            q = step(q, dt);
            twin = step(twin, dt);
        }
        if i % 4 == 0 || i == steps {
            if m == 2 {
                alternate.push(end(twin));
            }
            series.push(if m == 2 { distance(q, twin) } else { q.w });
            path.push(if m != 1 {
                CENTER + joint(q.x) + joint(q.y)
            } else {
                CENTER + v(360. * q.y.sin(), -12. * q.w)
            });
        }
    }
    let mut im = Image::new();
    trail(&mut im, &path, ICE);
    if m == 2 {
        trail(&mut im, &alternate, GOLD);
        for (state, color) in [(q, ICE), (twin, GOLD)] {
            let elbow = CENTER + joint(state.x);
            im.line(CENTER, elbow, color);
            im.line(elbow, end(state), color);
            bead(&mut im, end(state), 8., color);
        }
    } else if m == 0 {
        let a = CENTER + joint(q.x);
        let b = a + joint(q.y);
        im.beam(CENTER, a, WHITE * 0.4);
        im.beam(a, b, WHITE * 0.4);
        bead(&mut im, CENTER, 4., WHITE);
        bead(&mut im, a, 9., GOLD);
        bead(&mut im, b, 11., ICE);
    } else {
        bead(&mut im, CENTER + v(360. * q.y.sin(), -12. * q.w), 5., GOLD);
    }
    graph(
        im,
        if m == 0 {
            "Lower mass trajectory · equal rods"
        } else if m == 2 {
            "Amber starts 0.1° higher in angle · distance between lower masses"
        } else {
            "sin(lower angle) vs angular velocity"
        },
        if m == 2 {
            "Separation · m"
        } else {
            "Lower angular velocity · rad/s"
        },
        ("Release", "Now"),
        series,
        &[
            ("Energy · J", energy(q)),
            ("Drift · J", energy(q) - initial),
            ("Lower velocity · rad/s", q.w),
            ("Separation · m", distance(q, twin)),
        ],
    )
}

fn rotor(t: f64, tilt: f64, precession: f64, spin: f64, m: usize) -> Frame {
    let (s, c) = tilt.sin_cos();
    let mut im = Image::new();
    let project = |q: DVec3| CENTER + v(0., 55. * c) + 180. * v(q.x, 0.43 * q.y - 0.9 * q.z);
    let axis = |time: f64| {
        let (y, x) = (precession * time).sin_cos();
        dvec3(s * x, s * y, c)
    };
    let rim = |time: f64, a: f64| {
        let n = axis(time);
        let u = DVec3::Z.cross(n).normalize();
        let (y, x) = (a + spin * time).sin_cos();
        (u * x + n.cross(u) * y) * 0.62
    };
    let n = axis(t);
    let tip = |time| project(axis(time) + rim(time, 0.));
    let start = (t - TAU * (2. / precession).min(6. / spin.abs())).max(0.);
    trail(
        &mut im,
        &(0..=720)
            .map(|i| tip(start + (t - start) * i as f64 / 720.))
            .collect::<Vec<_>>(),
        GOLD * 0.7,
    );
    curve(&mut im, 180, ICE * 0.45, |f| {
        project(axis(f * TAU / precession))
    });
    im.beam(project(n * (-0.35)), project(n * 1.24), ICE * 0.66);
    if m == 0 {
        for i in 0..=12 {
            let h = i as f64 / 12.;
            curve(
                &mut im,
                120,
                ICE * if i % 12 == 0 { 1.2 } else { 0.16 },
                |f| project(n * (0.94 + 0.12 * h) + rim(t, f * TAU)),
            );
        }
        for i in 0..12 {
            im.line(
                project(n),
                project(n + rim(t, TAU * i as f64 / 12.)),
                WHITE * 0.35,
            );
        }
    } else {
        im.arrow(project(DVec3::ZERO), v(0., -190.), JADE);
    }
    bead(&mut im, tip(t), 5., GOLD);
    graph(
        im,
        "Amber tracks a point on the rim · blue traces the axis",
        "Axis projection",
        ("0 s", "6 s"),
        sample(|u| axis(u * 6.).x),
        &[
            ("Precession · rad/s", precession),
            ("Euler spin · rad/s", spin),
        ],
    )
}
pub fn gyro(p: &[f64], m: usize) -> Frame {
    let [t, w, a] = params(p);
    let rate = G * 0.12 / (0.01 * w);
    let tilt = a.to_radians();
    rotor(t, tilt, rate, w - rate * tilt.cos(), m)
}
pub fn top(p: &[f64], m: usize) -> Frame {
    let [t, w, a, k] = params(p);
    let tilt = a.to_radians();
    rotor(t, tilt, w * k / tilt.cos(), w * (1. - k), m)
        .output("Angular momentum · kg m²/s", 0.02 * k * w / tilt.cos())
}
fn ballistic(speed: f64, angle: f64, k: f64, time: f64) -> (V, V) {
    let u = V::from_angle(-angle) * speed;
    let travel = if k == 0. {
        time
    } else {
        -(-k * time).exp_m1() / k
    };
    let fall = if k * time < 1e-5 {
        time * time * (0.5 - k * time / 6.)
    } else {
        (time - travel) / k
    };
    (
        u * travel + V::Y * (G * fall),
        u * (-k * time).exp() + V::Y * (G * travel),
    )
}
pub fn projectile(p: &[f64], m: usize) -> Frame {
    let [f, a, s, k] = params(p);
    let shot = |t| ballistic(s, a.to_radians(), k, t);
    let mut l = 0.;
    let mut h = 2. * s / G;
    for _ in 0..50 {
        let mid = (l + h) * 0.5;
        if shot(mid).0.y < 0. { l = mid } else { h = mid }
    }
    let path: Vec<_> = (0..=200).map(|i| shot(h * i as f64 / 200.).0).collect();
    let view = fit(&path);
    let mut im = Image::new();
    im.line(
        view(V::ZERO) - V::X * 50.,
        view(shot(h).0) + V::X * 50.,
        WHITE * 0.35,
    );
    curve(&mut im, 200, ICE * 0.6, |u| view(shot(h * u).0));
    curve(&mut im, 200, GOLD, |u| view(shot(h * u * f / 100.).0));
    let (q, w) = shot(h * f / 100.);
    if m == 1 {
        for i in 0..=8 {
            let (x, u) = shot(h * i as f64 / 8.);
            im.arrow(view(x), u * 50. / s, JADE);
        }
    }
    bead(&mut im, view(q), 8., GOLD);
    graph(
        im,
        "Gold shows elapsed flight · blue predicts landing",
        "Altitude · m",
        ("Launch", "Landing"),
        sample(|u| -shot(h * u).0.y),
        &[
            ("Range · m", shot(h).0.x),
            ("Duration · s", h),
            ("Speed · m/s", w.length()),
        ],
    )
    .marker(f / 100.)
}
fn collide(a: f64, b: f64, u: f64) -> [f64; 2] {
    [(a - b) * u / (a + b), 2. * a * u / (a + b)]
}
pub fn elastic(p: &[f64], m: usize) -> Frame {
    let [t, b, a, u] = params(p);
    let w = collide(a, b, u);
    let pos = |i: usize, s: f64| {
        if s < 2. {
            if i == 0 { (s - 2.) * u } else { 0. }
        } else {
            w[i] * (s - 2.)
        }
    };
    let mut im = Image::new();
    for i in 0..2 {
        let speed = if t < 2. { [u, 0.][i] } else { w[i] };
        let mass = [a, b][i];
        let c = [ICE, GOLD][i];
        let q = |s| v(400. + (i as f64 - 0.5) * 60. + pos(i, s) * 130. / u, 240.);
        im.line(v(60., 271.), v(900., 271.), WHITE * 0.22);
        for j in 0..16 {
            let z = q(t * j as f64 / 16.);
            ring(&mut im, z, V::splat(30.), c * 0.07);
        }
        bead(&mut im, q(t), 30., c);
        im.arrow(
            q(t) - v(0., 60. + i as f64 * 32.),
            V::X * speed * 90. / u * if m == 1 { mass / a } else { 1. },
            c,
        );
    }
    graph(
        im,
        if m == 0 {
            "Velocity vectors · impact at 2 s"
        } else {
            "Momentum vectors · incident momentum sets scale"
        },
        "Incident position · m",
        ("0 s", "4 s"),
        sample(|s| pos(0, 4. * s)),
        &[
            ("Momentum · kg m/s", a * u),
            ("Kinetic energy · J", 0.5 * a * u * u),
            ("Target speed · m/s", if t < 2. { 0. } else { w[1] }),
        ],
    )
    .marker(t / 4.)
}
pub fn rolling(p: &[f64], m: usize) -> Frame {
    let [t, a, k] = params(p);
    let d = V::from_angle(a.to_radians());
    let n = -d.perp();
    let acc = G * d.y / (1. + k);
    let x = (0.5 * acc * t * t).min(5.);
    let scale = (750. / d.x).min(300. / d.y) / 5.;
    let start = CENTER - 2.5 * d * scale - n * 14.;
    let mut im = Image::new();
    im.beam(start, start + d * 5. * scale, ICE * 0.42);
    let point = |s: f64| {
        start + d * s * scale + 0.25 * scale * (n - n * (s * 4.).cos() - d * (s * 4.).sin())
    };
    let center = start + (d * x + n * 0.25) * scale;
    curve(&mut im, 300, GOLD * 0.68, |u| point(u * x));
    bead(&mut im, center, 0.25 * scale, ICE);
    im.beam(center, point(x), GOLD);
    if m == 0 {
        bead(
            &mut im,
            start + d * (x * (1. + k)).min(5.) * scale - n * 18.,
            10.,
            JADE,
        );
    }
    graph(
        im,
        "Gold traces the rim · green is a sliding reference",
        "Rolling distance · m",
        ("0 s", "4 s"),
        sample(|s| (8. * acc * s * s).min(5.)),
        &[
            ("Acceleration · m/s²", acc),
            ("Finish · s", (10. / acc).sqrt()),
            ("Distance · m", x),
        ],
    )
    .marker(t / 4.)
}
pub fn momentum(p: &[f64], m: usize) -> Frame {
    let [t, end, w] = params(p);
    let radius = |s: f64| 1. + (end - 1.) * s / 4.;
    let pos = |s: f64| V::from_angle(-w * s / radius(s)) * radius(s) * 133.;
    let mut im = Image::new();
    im.beam(CENTER - pos(t), CENTER + pos(t), WHITE * 0.45);
    for sign in [-1., 1.] {
        let c = if sign > 0. { GOLD } else { ICE };
        curve(&mut im, 700, c * 0.65, |u| CENTER + pos(t * u) * sign);
        let q = CENTER + pos(t) * sign;
        bead(&mut im, q, 10., c);
        if m == 1 {
            im.arrow(q, (pos(t + 0.0001) - pos(t)) * sign * 150. / w, c);
        }
    }
    let omega = |s: f64| w / radius(s).powi(2);
    graph(
        im,
        "Constant angular momentum · radial actuator does work",
        "Angular speed · rad/s",
        ("0 s", "4 s"),
        sample(|s| omega(4. * s)),
        &[
            ("Angular momentum · kg m²/s", 2. * w),
            ("Spin · rad/s", omega(t)),
            ("Radius · m", radius(t)),
        ],
    )
    .marker(t / 4.)
}
fn cycloid(a: f64) -> V {
    v(a - a.sin(), 1. - a.cos())
}
pub fn brachistochrone(p: &[f64], m: usize) -> Frame {
    let [t, a, g] = params(p);
    let end = cycloid(a);
    let ta = a / g.sqrt();
    let tb = (2. / (g * end.y)).sqrt() * end.length();
    let view = fit(&[V::ZERO, end, v(end.x, 1. - a.min(PI).cos())]);
    let mut im = Image::new();
    for (time, c, straight) in [(ta, ICE, false), (tb, GOLD, true)] {
        let point = |u: f64| {
            if straight {
                end * u * u
            } else {
                cycloid(u * a)
            }
        };
        curve(&mut im, 200, c, |u| view(point(u)));
        let f = (t / time).min(1.);
        bead(&mut im, view(point(f)), 8., c);
        if m == 1 {
            im.arrow(
                view(point(f)),
                (point(f + 0.001) - point(f)).normalize_or_zero()
                    * (2. * g * point(f).y).sqrt()
                    * 11.,
                c,
            );
        }
    }
    graph(
        im,
        "Blue cycloid · gold straight track",
        "Lead in vertical drop · m",
        ("Start", "Straight finish"),
        sample(|u| cycloid(a * (u * tb / ta).min(1.)).y - end.y * u * u),
        &[
            ("Cycloid · s", ta),
            ("Straight · s", tb),
            ("Time saved · s", tb - ta),
        ],
    )
    .marker(t / tb)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chaos_records_both_endpoints() {
        let frame = pendulum(&[3.17, 127., 37.], 2);
        let separation = 2. * (0.05f64.to_radians()).sin();
        assert!((frame.series[0] - separation).abs() < 1e-12);
        assert_eq!(*frame.series.last().unwrap(), frame.outputs[3].1);
    }
    #[test]
    fn invariants() {
        let mut q = dvec4(2.2, 0.8, 0., 0.);
        let e = energy(q);
        for _ in 0..6000 {
            q = step(q, 0.002);
        }
        assert!((energy(q) - e).abs() < 1e-5);
        let [x, y] = collide(2., 3., 5.);
        assert_eq!(2. * x + 3. * y, 10.);
        assert_eq!(2. * x * x + 3. * y * y, 50.);
        assert!(ballistic(10., PI / 4., 0., 10. * 2f64.sqrt() / G).0.y.abs() < 1e-10);
    }
}
