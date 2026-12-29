use super::*;
const R: f64 = 8.314462618;
const STEFAN: f64 = 5.670374419e-8;
fn piston(im: &mut Image, ratio: f64, heat: f64) {
    let bottom = 404.;
    let top = bottom - 330. * ratio;
    let color = ICE.lerp(GOLD, heat.clamp(0., 1.) as f32);
    for i in 0..=2 {
        let x = 117. + i as f64 * 108.;
        if i != 1 {
            im.beam(v(x, 50.), v(x, bottom), ICE * 0.32);
        }
    }
    im.beam(v(117., bottom), v(333., bottom), WHITE * 0.5);
    im.beam(v(117., top), v(333., top), color);
    im.beam(v(225., top), v(225., 32.), WHITE * 0.52);
    for i in 1..=720 {
        im.light(
            v(
                120. + noise(i) * 210.,
                top + noise(i + 1000) * (bottom - top),
            ),
            2.,
            color * 0.43,
        );
    }
}
// V in L and p in kPa, so the signed area of the loop is work in joules.
fn state(u: f64, h: f64, c: f64, r: f64, stirling: bool) -> (f64, f64, f64) {
    let d = if stirling { 1. } else { (h / c).powf(1.5) };
    let x = u * 4.;
    let (volume, t) = if x < 1. {
        (r.powf(x), h)
    } else if x < 2. {
        (r * d.powf(x - 1.), h * (c / h).powf(x - 1.))
    } else if x < 3. {
        (d * r.powf(3. - x), c)
    } else {
        (d.powf(4. - x), c * (h / c).powf(x - 3.))
    };
    (volume * 10., R * t / (10. * volume), t)
}
fn engine(p: &[f64], m: usize, stirling: bool) -> Frame {
    let [u, h, c, r] = params(&p[..4]);
    let recovery = p.get(4).copied().unwrap_or(100.) / 100.;
    let cycle = |x| state(x, h, c, r, stirling);
    let heat = R * (h * r.ln() + 1.5 * (h - c) * (1. - recovery));
    let work = R * (h - c) * r.ln();
    let (vol, pressure, temp) = cycle(u / 100.);
    let vmax = cycle(0.5).0;
    let mut im = Image::new();
    if m == 0 {
        piston(&mut im, vol / vmax, (temp - c) / (h - c));
    }
    let left = if m == 0 { 420. } else { 86. };
    let point = |u: f64| {
        let (v1, p1, _) = cycle(u);
        v(
            left + (870. - left) * (v1 - 10.) / (vmax - 10.),
            413. - 345. * p1 / cycle(0.).1,
        )
    };
    for i in 0..400 {
        let f = i as f64 / 400.;
        im.line(
            point(f),
            point(f + 0.0025),
            ICE.lerp(GOLD, ((cycle(f).2 - c) / (h - c)) as f32) * 2.,
        );
    }
    bead(&mut im, point(u / 100.), 7., WHITE);
    graph(
        im,
        "Pressure vs volume · enclosed area is work per cycle",
        "Temperature · K",
        ("Start", "One cycle"),
        sample(|x| cycle(x).2),
        &[
            ("Pressure · kPa", pressure),
            ("Work · J", work),
            ("Efficiency · %", 100. * work / heat),
            ("Heat in · J", heat),
        ],
    )
    .marker(u / 100.)
}
pub fn carnot(p: &[f64], m: usize) -> Frame {
    engine(p, m, false)
}
pub fn stirling(p: &[f64], m: usize) -> Frame {
    engine(p, m, true)
}
fn flows(cold: f64, power: f64, m: usize) -> Image {
    let mut im = Image::new();
    let part = cold / (power + cold);
    if m == 0 {
        for (x, c) in [(124., ICE), (836., GOLD)] {
            for i in 0..9 {
                ring(
                    &mut im,
                    v(x, 240.),
                    v(48. + i as f64 * 4., 109. + i as f64 * 5.),
                    c * (0.14 + i as f32 * 0.07),
                );
            }
            im.light(v(x, 240.), 70., c * 0.45);
        }
        for i in 0..80 {
            let a = i as f64 / 80.;
            let y = 240. + (a - 0.5) * 140.;
            let hot = a > part;
            let start = if hot {
                v(465. + 88. * a, 421.)
            } else {
                v(130., y)
            };
            if hot {
                curve(&mut im, 32, JADE * 0.36, |u| {
                    let end = v(490., y);
                    let control = v(start.x, y);
                    start.lerp(control, u).lerp(control.lerp(end, u), u)
                });
            } else {
                im.line(start, v(490., y), ICE * 0.37);
            }
            im.line(v(490., y), v(836., y), GOLD * 0.37);
        }
    } else {
        for (i, (w, c)) in [(part, ICE), (1. - part, JADE), (1., GOLD)]
            .into_iter()
            .enumerate()
        {
            for j in -24..=24 {
                let y = 118. + 122. * i as f64 + j as f64;
                im.line(v(100., y), v(100. + 760. * w, y), c * 0.52);
            }
        }
    }
    im
}
pub fn fridge(p: &[f64], m: usize) -> Frame {
    let [cold, hot, q, f] = params(p);
    let cop = |t: f64| f * t / (hot - t);
    let power = q / cop(cold);
    graph(
        flows(q, power, m),
        "Cooling + electrical input = heat rejected",
        "Cooling COP",
        ("230 K", "290 K"),
        sample(|u| cop(230. + 60. * u)),
        &[
            ("COP", cop(cold)),
            ("Input · W", power),
            ("Rejected · W", power + q),
        ],
    )
    .marker((cold - 230.) / 60.)
}
pub fn heatpump(p: &[f64], m: usize) -> Frame {
    let [t, air, w, loss] = params(p);
    let cop = 0.45 * 320. / (320. - air);
    let limit = air + w * cop / loss;
    let temp = |t: f64| limit + (290. - limit) * (-t * 3600. * loss / 3e6).exp();
    let mut im = flows(w * (cop - 1.), w, 1);
    if m == 0 {
        im = Image::new();
        let color = ICE.lerp(GOLD, ((temp(t) - 260.) / 55.).clamp(0., 1.) as f32);
        for i in 0..=28 {
            let q = |x: f64| {
                v(
                    100. + 760. * x,
                    115. + 9. * i as f64
                        + 48. * (x * PI).sin() * (t * 1.5 + TAU * x + 0.15 * i as f64).sin(),
                )
            };
            curve(&mut im, 170, color * 0.79, q);
        }
        for y in [66., 414.] {
            im.beam(v(100., y), v(860., y), ICE * 0.35);
        }
    }
    graph(
        im,
        "Room temperature · balance compares outdoor heat, electricity and delivery",
        "Room · K",
        ("0 h", "8 h"),
        sample(|u| temp(8. * u)),
        &[
            ("Temperature · K", temp(t)),
            ("Delivered · W", w * cop),
            ("Heating COP", cop),
        ],
    )
    .marker(t / 8.)
}
pub fn adiabatic(p: &[f64], m: usize) -> Frame {
    let [ratio, t, g] = params(p);
    let mut im = Image::new();
    let temp = t * ratio.powf(g - 1.);
    if m == 0 {
        piston(&mut im, 1. / ratio, (temp - t) / 600.);
    }
    let start = if m == 0 { 400. } else { 75. };
    let point = |x: f64| {
        v(
            start + (880. - start) * x,
            420. - 350. * (1. + 7. * x).powf(-g),
        )
    };
    curve(&mut im, 220, GOLD * 2., point);
    bead(&mut im, point((8. / ratio - 1.) / 7.), 7., ICE);
    graph(
        im,
        "Pressure vs volume · reversible work raises internal energy",
        "Temperature · K",
        ("1×", "8×"),
        sample(|u| t * (1. + 7. * u).powf(g - 1.)),
        &[
            ("Temperature · K", temp),
            ("Pressure · bar", ratio.powf(g)),
            ("Work in · J", R * (temp - t) / (g - 1.)),
        ],
    )
    .marker((ratio - 1.) / 7.)
}
fn planck(nm: f64, t: f64) -> f64 {
    let wavelength = nm * 1e-9;
    1.191042972e-22 / (wavelength.powi(5) * (0.01438776877 / (wavelength * t)).exp_m1())
}
pub fn blackbody(p: &[f64], m: usize) -> Frame {
    let [t, nm] = params(p);
    let peak = 2897772. / t;
    let mut im = Image::new();
    let scale = planck(peak, t);
    let color = (400..=700)
        .step_by(10)
        .map(|n| spectrum(n as f64) * planck(n as f64, t) as f32)
        .sum::<Color>();
    let color = color / color.max_element();
    if m == 0 {
        im.map(|x, y| {
            let r = (v(x, y) - v(205., 230.)).length() / 123.;
            color
                * (0.22 * (-(r - 1.).max(0.) * 4.).exp()
                    + if r < 1. { 0.98 - 0.24 * r * r } else { 0. }) as f32
        });
    }
    let l = if m == 0 { 378. } else { 65. };
    let point = |n: f64| {
        v(
            l + (897. - l) * (n / 150.).ln() / 40f64.ln(),
            410. - 340. * planck(n, t) / scale,
        )
    };
    for i in 0..900 {
        let w = 150. * 40f64.powf(i as f64 / 900.);
        let a = point(w);
        let c = if (400.0..=700.).contains(&w) {
            spectrum(w)
        } else {
            VIOLET * 0.27
        };
        im.line(a, v(a.x, 410.), c * 0.47);
    }
    curve(&mut im, 450, WHITE, |f| point(150. * 40f64.powf(f)));
    bead(&mut im, point(nm), 6., GOLD);
    graph(
        im,
        "Canvas wavelength is logarithmic · plot is linear",
        "Radiance · W/(m² sr µm)",
        ("150 nm", "6000 nm"),
        sample(|u| planck(150. + 5850. * u, t)),
        &[
            ("Peak · nm", peak),
            ("Probe · W/(m² sr µm)", planck(nm, t)),
            ("Exitance · W/m²", STEFAN * t.powi(4)),
        ],
    )
    .marker((nm - 150.) / 5850.)
}
pub fn equilibrium(p: &[f64], m: usize) -> Frame {
    let [r, a, l] = params(p);
    let flux = |r: f64| 1361. * l / (r * r);
    let temp = |r: f64| ((1. - a) * flux(r) / (4. * STEFAN)).powf(0.25);
    let x = 420. + r * 89.;
    let mut im = Image::new();
    im.map(|x1, y| {
        let s = v(x1 + 50., y - 240.).length() / 220.;
        let q = v(x1 - x, y - 240.) / 96.;
        let d = q.length();
        if d <= 1. {
            let f = (-q.x).max(0.).sqrt();
            return (ICE * (0.25 + a as f32) + WHITE * 0.16) * f as f32
                + ICE * (0.04 + 0.32 * d.powi(22)) as f32;
        }
        GOLD * ((1.2 * l.sqrt()) * (-5. * (s - 1.).max(0.)).exp()) as f32
            + ICE * (0.27 * (-18. * (d - 1.)).exp()) as f32
    });
    if m == 1 {
        for j in -5..=5 {
            let y = 240. + 16. * j as f64;
            im.arrow(v(195., y), v(x - 300., 0.), GOLD);
        }
        for j in 0..24 {
            let u = V::from_angle(TAU * j as f64 / 24.);
            im.arrow(v(x, 240.) + u * 99., u * 35., ICE);
        }
    }
    graph(
        im,
        "Global energy balance · distances and radii schematic",
        "Equilibrium temperature · K",
        ("0.3 AU", "4 AU"),
        sample(|u| temp(0.3 + 3.7 * u)),
        &[
            ("Temperature · K", temp(r)),
            ("Irradiance · W/m²", flux(r)),
            ("Absorbed · W/m²", flux(r) * (1. - a) / 4.),
        ],
    )
    .marker((r - 0.3) / 3.7)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cycle_integral() {
        for stirling in [true, false] {
            let pv = |i: usize| state(i as f64 / 4000., 600., 300., 2., stirling);
            let mut work = 0.;
            for i in 0..4000 {
                let (v, p, _) = pv(i);
                let (w, q, _) = pv(i + 1);
                work += 0.5 * (p + q) * (w - v);
            }
            assert!((work - R * 300. * 2f64.ln()).abs() < 0.01);
            assert_eq!(pv(0), pv(4000));
        }
    }
    #[test]
    fn wien() {
        let b = |x| planck(x, 5795.544);
        assert!(b(500.) > b(499.) && b(500.) > b(501.));
    }
}
