use super::*;
use glam::{DVec3, dvec3};
// Deep-layer normal-field dispersion. Scaling H by Hc removes the
// permeability factor. At onset the double root is kc = sqrt(ρg/σ).
fn growth(k: f64, ratio: f64, cap: f64) -> f64 {
    (2. * (G * cap).sqrt() * ratio * ratio * k * k - G * k - cap * k.powi(3))
        .max(0.)
        .sqrt()
}
fn sheen(n: DVec3) -> Color {
    let view = dvec3(0., 0.84, 0.542);
    let r = n * (2. * n.dot(view)) - view;
    let strip = |d: f64, width: f64| 1. / (1. + (d / width).powi(4)) as f32;
    let fresnel = (1. - view.dot(n).abs()).powi(4) as f32;
    let light = strip(r.x + 0.48 * r.z - 0.16, 0.116) * strip(r.y + 0.35, 0.48);
    let rim = strip(r.x - 0.7 * r.z + 0.6, 0.09);
    ICE * (0.026 + 0.27 * rim + 0.4 * fresnel)
        + WHITE * light * 1.23
        + VIOLET * 0.13 * strip(r.z - 0.94, 0.06)
        + GOLD * 0.65 * strip(r.y - 0.46, 0.065)
}
pub fn ferrofluid(p: &[f64], mode: usize) -> Frame {
    let [ratio, a, gamma, rho] = params(p);
    let cap = gamma * 0.001 / rho;
    let kc = (G / cap).sqrt();
    let lambda = TAU / kc;
    let amplitude = (ratio * ratio - 1.).max(0.).sqrt() * 0.72;
    let mut im = Image::new();
    let waves = std::array::from_fn::<_, 3, _>(|i| {
        V::from_angle(a.to_radians() + TAU * i as f64 / 3.) * kc / 10000.
    });
    // Orthographic projection. Precompute separable sinusoids; rasterize
    // front-to-back, showing the nearest intersection on each sight line.
    let axes = |axis: V, n: usize| -> Vec<[V; 3]> {
        (0..n)
            .map(|i| waves.map(|w| V::from_angle(w.dot(axis) * (i as f64 - n as f64 * 0.5))))
            .collect()
    };
    let xx = axes(V::X, 960);
    let yy = axes(V::Y, 644);
    // Occlusion is local to a screen column. Split the projection into
    // disjoint strips before transposing to the shared linear image.
    let mut columns = vec![[Color::ZERO; HEIGHT]; WIDTH];
    let render_column = |x: usize, column: &mut [Color; HEIGHT]| {
        let xs = &xx[x];
        let mut bottom = 480;
        for (j, ys) in yy.iter().enumerate().rev() {
            let mut wave = 0.;
            let mut slope = V::ZERO;
            for i in 0..3 {
                let z = xs[i].rotate(ys[i]);
                wave += z.x;
                slope -= waves[i] * z.y;
            }
            let h = (wave + 1.5) / 4.5;
            let height = amplitude * 10000. * lambda;
            let z = height * (h * h * h - 0.11);
            let row = if mode == 0 {
                (263. + 0.54 * (j as f64 - 322.) - 0.84 * z) as i32
            } else {
                j as i32 - 82
            };
            if row >= bottom {
                continue;
            }
            let gradient = slope * (height * 3. * h * h / 4.5);
            let normal = dvec3(-gradient.x, -gradient.y, 1.).normalize();
            let c = if mode == 0 {
                sheen(normal)
            } else {
                VIOLET * 0.13
                    + ICE * (h * h * amplitude) as f32
                    + GOLD * (h.powi(7) * amplitude) as f32
            };
            let edge = (1. - ((x as f32 - 480.) / 480.).powi(8)).max(0.)
                * (1. - ((j as f32 - 322.) / 322.).powi(8)).max(0.);
            let fade = 0.55 + 0.45 * ((x as f32 - 480.) / 220. + j as f32 / 330.).cos();
            if j + 1 < yy.len() {
                column[row.max(0) as usize..bottom as usize].fill(c * edge * fade);
            }
            bottom = row.max(0);
            if bottom == 0 {
                break;
            }
        }
    };
    std::thread::scope(|scope| {
        for (strip, part) in columns.chunks_mut(120).enumerate() {
            let render = &render_column;
            scope.spawn(move || {
                for (i, col) in part.iter_mut().enumerate() {
                    render(strip * 120 + i, col);
                }
            });
        }
    });
    im.map(|x, y| columns[x as usize][y as usize]);
    graph(
        im,
        if ratio <= 1. {
            "Stable surface · increase field ratio above 1"
        } else {
            "Normal-field instability · onset wavelength sets the lattice spacing"
        },
        "Linear growth · s⁻¹",
        ("0", "5 × critical wavenumber"),
        sample(|u| growth(5. * kc * u, ratio, cap)),
        &[
            ("Onset wavelength · mm", lambda * 1000.),
            ("Growth at onset wave · s⁻¹", growth(kc, ratio, cap)),
        ],
    )
}
fn lift(moment: f64, h: f64, screen: f64) -> f64 {
    3. * 1e-7 * moment * moment * screen / (8. * h.powi(4))
}
fn dipole(q: V) -> V {
    let r2 = q.length_squared().max(0.001);
    (q * (3. * q.y / r2) - V::Y) / (r2 * r2.sqrt())
}
pub fn meissner(p: &[f64], mode: usize) -> Frame {
    let [t, dx, m, mass, tc, pin] = params(p);
    let screen = (1. - (t / tc).powi(4)).max(0.);
    let weight = mass * 0.001 * G;
    let height = (lift(m, 1., screen) / weight).sqrt().sqrt().max(0.002);
    let vertical = lift(m, height, screen);
    let lateral = -pin * dx * 0.001 * screen;
    let mut im = Image::new();
    let origin = v(480., 350.);
    let center = v(dx, height * 1e3);
    let at = |q: V| origin + v(q.x, -q.y) * 7.5;
    let field = |q: V| dipole(q - center) - screen * dipole(q - v(dx, -center.y));
    let base = at(v(dx, 0.));
    let a = at(center);
    for j in 0..24 {
        let l = origin + v(0., j as f64 * 2.3);
        im.line(
            l - v(353., 0.),
            l + v(353., 0.),
            ICE * (0.04 + (0.42 * screen) as f32) * (-0.095 * j as f32).exp(),
        );
    }
    for sign in [-1., 1.] {
        for i in 1..=26 {
            let angle = i as f64 * PI / 55.;
            let mut q = center + v(sign * angle.sin(), angle.cos()) * 1.4;
            for step in 0..480 {
                let tangent = field(q).normalize_or_zero();
                let next = q + field(q + tangent * 0.13).normalize_or_zero() * 0.26;
                if (next - center).length() < 1.25 || next.x.abs() > 63. || next.y.abs() > 51. {
                    break;
                }
                let b = at(next);
                let c = if next.y < 0. {
                    ICE * (1. - screen) as f32
                } else {
                    ICE.lerp(
                        VIOLET,
                        0.45 * ((next - center).length() / 18.).min(1.) as f32,
                    )
                };
                if mode == 0 {
                    im.line(at(q), b, c * (0.18 + 0.85 * angle.sin() as f32));
                    if step == 34 || step == 128 {
                        im.arrow(at(q), (b - at(q)) * 2., WHITE * 0.46);
                    }
                }
                q = next;
            }
        }
    }
    for j in -12..=12 {
        im.line(
            a + v(-30., j as f64),
            a + v(30., j as f64),
            if j < 0 { GOLD } else { ICE } * (0.26 + 0.06 * (j as f32).abs()),
        );
    }
    ring(&mut im, a - v(0., 12.), v(30., 4.), WHITE * 0.8);
    im.light(base, 24., JADE * screen as f32 * 0.45);
    im.line(origin - v(358., 0.), origin + v(358., 0.), WHITE);
    if mode == 1 {
        im.arrow(a + v(-38., 0.), v(0., weight * 600.), GOLD);
        im.arrow(a + v(38., 0.), v(0., -vertical * 600.), JADE);
        im.arrow(a, v(1300. * lateral, 0.), VIOLET);
        im.line(origin, origin - v(0., 60.), WHITE * 0.3);
    }
    graph(
        im,
        if screen == 0. {
            "Normal state · magnet rests on the plane"
        } else {
            "Field cooling site at center · horizontal displacement imposed"
        },
        "Net vertical force · N",
        ("2 mm", "40 mm"),
        sample(|x| lift(m, 0.002 + 0.038 * x, screen) - weight),
        &[
            ("Center height · mm", height * 1000.),
            ("Lift · mN", vertical * 1000.),
            ("Restoring force · mN", lateral * 1000.),
        ],
    )
    .marker((height - 0.002) / 0.038)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn onset_and_equilibrium() {
        let c = 0.027 / 1200.;
        let k = (G / c).sqrt();
        assert!(growth(k, 1., c) < 1e-4 && growth(k, 1.1, c) > 0.);
        assert_eq!(lift(0.25, 0.01, 0.), 0.);
        let f = meissner(&[40., 0., 0.4, 5., 90., 1.], 1);
        assert!((f.outputs[1].1 - 5. * G).abs() < 1e-9);
    }
}
