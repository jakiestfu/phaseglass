use super::*;
use flow::{N, X, coord, sample};
pub(super) fn catalog(out: &mut Vec<Lab>) {
    for (id, name, hint) in [
        (
            "ink",
            "Ink garden",
            "Pull a ribbon through two dyes. Draw a wall to divert the flow.",
        ),
        (
            "ring",
            "Vortex rings",
            "Inject a counter-rotating pair into a cross-section of a smoke ring.",
        ),
        (
            "smoke",
            "Smoke column",
            "Carve vortices into a rising thermal jet.",
        ),
        (
            "jets",
            "Colliding jets",
            "Deflect opposing streams with a wall or an impulse.",
        ),
        (
            "rt",
            "Rayleigh–Taylor",
            "Disturb a dense layer above a lighter one. Follow the descending fingers.",
        ),
        (
            "shock",
            "Shock tube",
            "Release a pressure jump and resolve the shock, contact and expansion fan.",
        ),
        (
            "mirage",
            "Inferior mirage",
            "Bend a fan of grazing rays above a heated boundary.",
        ),
        (
            "shimmer",
            "Heat shimmer",
            "Pass a laser through a rising plume and paint a second heat source.",
        ),
        (
            "turbulence",
            "Turbulent path",
            "Stir the density field across the beam and compare the exit directions.",
        ),
    ] {
        let mut l = scene(id, name, hint);
        if matches!(id, "smoke" | "shimmer") {
            let mut jet = object("Jet", 0., 0.12, 1.2);
            jet.pos.y = 0.82;
            jet.yaw = -PI * 0.5;
            l.preset.objects.push(jet)
        }
        l.preset.links = match id {
            "mirage" | "shimmer" => vec![[0, 0]],
            "turbulence" => vec![[1, 0], [0, 0]],
            _ => vec![],
        };
        if id == "shock" {
            l.controls = vec![slider("Initial pressure ratio", 1., 30., 10.)];
            l.preset.values = vec![10.];
            l.tools = &["Pan"];
            l.kinds = &[];
            l.modes = &["Schlieren", "Gas"];
            l.model = "1D ideal gas Euler equations, γ = 1.4 · Rusanov flux with adaptive CFL. Restart to change the initial jump."
        }
        out.push(l)
    }
}
pub(super) fn scene(id: &str, name: &'static str, hint: &'static str) -> Lab {
    let mut l = lab(
        "Flow & atmosphere",
        &format!("gas-{id}"),
        name,
        hint,
        "Projected 2D flow · semi-Lagrangian transport with buoyancy. Ring section and density contrast are illustrative. Rays integrate the paraxial index gradient.",
        vec![
            slider("Drive", 0., 2., 1.),
            slider("Field coupling", 0., 3., 1.),
            slider("Laser · nm", 400., 700., 488.),
            slider(
                "Beam height",
                -0.9,
                0.9,
                if id == "mirage" { 0.51 } else { 0. },
            ),
            slider("Convergence", -0.6, 1., 0.),
        ],
    );
    l.tools = &[
        "Vortex", "Velocity", "Heat", "Ink", "Charge", "Index", "Wall", "Erase", "Move", "Pan",
    ];
    l.modes = &[
        "Dye",
        "Schlieren",
        "Velocity",
        "Temperature",
        "Index",
        "Optical power",
        "Charge",
        "Magnetic",
    ];
    l.kinds = &["Jet", "Heater", "Wall", "Coil", "Laser"];
    l
}
pub(super) fn init(w: &mut World) {
    if !w.key().starts_with("gas-") {
        return;
    }
    let key = &w.c.key[4..];
    for (i, c) in w.grid.iter_mut().enumerate() {
        *c = Cell::default();
        let q = coord(i);
        match key {
            "blank" | "bloom" | "chop" => (),
            "bottle" => {
                c.charge = (-(q.length_squared() * 4.)).exp();
                c.u = V::X * c.charge
            }
            "shock" => {
                let left = q.x < 0.;
                c.density = if left { 1. } else { 0.125 };
                c.heat = if left { w.c.values[0] } else { 1. }
            }
            "rt" => {
                c.density = 0.52 - 0.5 * ((q.y + 0.03 * (12. * q.x).cos()) * 38.).tanh();
                c.heat = 1. - 2. * c.density
            }
            "mirage" => {
                c.heat = 2. * (4. * (q.y - 1.)).exp();
                c.density = c.heat * 0.2
            }
            "jets" => {
                c.u.x = -q.x.signum() * 1.25 * (-55. * q.y * q.y).exp();
                c.density = c.u.x.abs();
                c.heat = c.u.x
            }
            "smoke" | "shimmer" => {
                c.density =
                    (-26. * (q.x - 0.09 * (9. * q.y).sin()).powi(2)).exp() * (q.y + 1.) * 0.72;
                c.heat = c.density;
                c.u.y = -c.density
            }
            "ring" => {
                for s in [-1., 1.] {
                    let r = q - v(-0.9, s * 0.31);
                    c.density += (-43. * r.length_squared()).exp();
                    c.u += s * r.perp() * 0.1 / (0.025 + r.length_squared());
                    c.heat += s * c.density * 0.4
                }
            }
            _ => {
                for j in 0..9 {
                    let r = q - v(noise(j + 55) * 3. - 1.5, noise(j + 71) * 1.5 - 0.75);
                    let f = (-7. * r.length_squared()).exp();
                    let sign = if j % 2 == 0 { 1. } else { -1. };
                    c.u += r.perp() * sign * f * 5.;
                    c.density += f * 0.72;
                    c.heat += f * sign;
                    c.charge += f * sign;
                }
            }
        }
    }
}
fn shock(w: &mut World) {
    let state = |c: Cell| {
        p(
            c.density,
            c.density * c.u.x,
            c.heat / 0.4 + 0.5 * c.density * c.u.x.powi(2),
        )
    };
    let flux = |c: Cell| {
        p(
            c.density * c.u.x,
            c.density * c.u.x.powi(2) + c.heat,
            (state(c).z + c.heat) * c.u.x,
        )
    };
    let speed = |c: Cell| c.u.x.abs() + (1.4 * c.heat / c.density).sqrt();
    let mut a = w.grid[..X].to_vec();
    let dt = 0.72 / a.iter().copied().map(speed).fold(0., f64::max);
    let face = |l: Cell, r: Cell| {
        0.5 * (flux(l) + flux(r) - (state(r) - state(l)) * speed(l).max(speed(r)))
    };
    for (i, c) in a.iter_mut().enumerate() {
        let l = w.grid[i.saturating_sub(1)];
        let r = w.grid[(i + 1).min(X - 1)];
        let q = state(*c) + dt * (face(l, *c) - face(*c, r));
        c.density = q.x.max(1e-6);
        c.u.x = q.y / c.density;
        c.heat = (0.4 * (q.z - 0.5 * q.y * c.u.x)).max(1e-6);
    }
    for row in w.grid.chunks_exact_mut(X) {
        row.copy_from_slice(&a)
    }
}
pub(super) fn step(w: &mut World) {
    if w.key() == "gas-shock" {
        shock(w);
        return;
    }
    let drive = w.c.values[0];
    for (i, c) in w.grid.iter_mut().enumerate() {
        let q = coord(i);
        if w.c.key == "gas-jets" && q.x.abs() > 1.79 {
            c.u.x = -q.x.signum() * 1.65 * drive * (-65. * q.y * q.y).exp();
            c.density = c.u.x.abs();
            c.heat = c.u.x
        }
        if w.c.key == "gas-mirage" && q.y > 0.82 {
            c.heat = (q.y - 0.8) * 12. * drive
        }
        if w.c.key == "gas-rt" {
            c.heat = (1. - 2. * c.density) * drive
        }
        c.wall = c.painted;
        c.magnetic = 0.;
        for o in &w.c.objects {
            let d = q - o.pos.truncate();
            let f = (-d.length_squared() / o.radius.powi(2)).exp();
            match o.kind.as_str() {
                "Jet" => {
                    c.u = c.u.lerp(V::from_angle(o.yaw) * o.power * drive, f);
                    c.heat += f * 0.22 * drive;
                    c.density += f * 0.18 * drive
                }
                "Heater" => c.heat += f * o.power * 0.16 * drive,
                "Wall" => {
                    if f > 0.368 {
                        c.wall = true
                    }
                }
                "Coil" => c.magnetic += f * o.power,
                _ => (),
            }
        }
        c.density = c.density.min(4.);
        c.heat = c.heat.clamp(-5., 5.);
        c.magnetic = c.magnetic.clamp(-4., 4.);
    }
    flow::step(w)
}
// Shape-preserving cubic display interpolation. Bound each pass
// by the adjacent samples to avoid bright or negative overshoot.
fn blend(a: Color, b: Color, c: Color, d: Color, t: f32) -> Color {
    let z =
        b + 0.5 * t * ((c - a) + t * ((2. * a - 5. * b + 4. * c - d) + t * (3. * (b - c) + d - a)));
    z.clamp(b.min(c), b.max(c))
}

// The camera's plane transform is separable. Compute each horizontal
// cubic once per grid row and display column, then interpolate vertically.
// The first/last cells and technical views retain the bilinear path.
fn draw_field(im: &mut Image, cam: Camera, colors: &[Color], linear: bool) {
    let column = |x: usize| {
        let q = cam.plane(v(x as f64 + 0.5, 0.)).x;
        let d = ((q + 2.) * 32. - 0.5).clamp(0., 126.999);
        (q.abs() <= 2., d as usize, d.fract() as f32)
    };
    let columns: Vec<_> = (0..WIDTH).map(column).collect();
    let mut rows = Vec::new();
    if !linear {
        rows.reserve(WIDTH * flow::Y);
        for row in colors.chunks_exact(X) {
            for &(_, i, fx) in &columns {
                rows.push(if (1..X - 2).contains(&i) {
                    blend(row[i - 1], row[i], row[i + 1], row[i + 2], fx)
                } else {
                    Color::ZERO
                });
            }
        }
    }
    im.map(|x, y| {
        let (visible, ix, fx) = columns[x as usize];
        let q = cam.plane(v(0., y + 0.5)).y;
        if !visible || q.abs() > 1. {
            return Color::ZERO;
        }
        let d = ((q + 1.) * 32. - 0.5).clamp(0., 62.999);
        let iy = d as usize;
        let fy = d.fract() as f32;
        if linear || !(1..X - 2).contains(&ix) || !(1..flow::Y - 2).contains(&iy) {
            let i = iy * X + ix;
            let row = |k: usize| colors[k].lerp(colors[k + 1], fx);
            return row(i).lerp(row(i + X), fy);
        }
        let i = iy * WIDTH + x as usize;
        blend(
            rows[i - WIDTH],
            rows[i],
            rows[i + WIDTH],
            rows[i + 2 * WIDTH],
            fy,
        )
    });
}

pub(super) fn render(w: &World, im: &mut Image) -> String {
    let cam = Camera::new(&w.c);
    let g = &w.grid;
    let shock = w.key() == "gas-shock";
    let colors: Vec<_> = g
        .iter()
        .enumerate()
        .map(|(i, c)| {
            if c.wall {
                return WHITE * 0.17;
            }
            let grad = |a: Cell, b: Cell| (a.heat - b.heat) * 0.45 + (a.density - b.density);
            let dx = grad(g[(i + 1).min(N - 1)], g[i.saturating_sub(1)]);
            let dy = grad(g[(i + X).min(N - 1)], g[i.saturating_sub(X)]);
            let edge = (dx * dx + dy * dy).sqrt() as f32;
            let ramp = |h: f64| ICE.lerp(GOLD, (0.5 + h * 0.62).clamp(0., 1.) as f32);
            let signed = |f: f64| ramp(f.signum()) * f.abs().min(2.) as f32;
            if shock {
                return if w.c.mode == 0 {
                    ICE * edge + GOLD * dx.max(0.) as f32 * 1.7 + WHITE * 0.025
                } else {
                    ramp(c.u.x - 0.55) * c.density as f32
                };
            }
            match w.c.mode {
                1 => signed(dx * 2.) + WHITE * edge * 0.55,
                2 => hue(c.u.to_angle() / TAU) * c.u.length() as f32 * 0.6,
                3 => signed(c.heat),
                4 => signed(c.index),
                5 => ICE * c.light as f32,
                6 => signed(c.charge),
                7 => signed(c.magnetic),
                _ => {
                    ramp(c.heat) * (c.density as f32 * 0.14 + edge * 0.36)
                        + signed(c.heat) * 0.046
                        + WHITE * edge.powi(2) * 0.33
                        + signed(c.index) * 0.19
                }
            }
        })
        .collect();
    draw_field(im, cam, &colors, w.technical || shock);
    if shock {
        for j in 0..3 {
            let at = |i: usize| {
                let c = g[i];
                let h = [c.density, c.u.x * 0.42, c.heat / w.c.values[0]][j];
                cam.screen(v(coord(i).x, 0.89 - h * 0.44))
            };
            for i in 1..X {
                im.line(at(i - 1), at(i), [WHITE, ICE, GOLD][j])
            }
        }
        return "Density · white    Velocity · blue    Pressure · amber".into();
    }
    if w.c.mode < 3 {
        for j in 1..1400 {
            let mut q = v(noise(j) * 4. - 2., noise(j + 1700) * 2. - 1.);
            for i in 0..9 {
                let u = sample(g, q).u;
                if u.length() < 0.025 {
                    break;
                }
                let a = q;
                q += u * 0.012;
                im.line(
                    cam.screen(a),
                    cam.screen(q),
                    WHITE * (0.015 + 0.011 * i as f32),
                )
            }
        }
    }
    format!("128 × 64 · {} field links", w.c.links.len())
}

#[test]
fn cached_rows_match_direct_field_sampling() {
    let mut c = scene("ink", "Ink", "").preset;
    c.camera = [0., 0., 0.88, 0.14, -0.03, 0.];
    let cam = Camera::new(&c);
    let colors: Vec<_> = (0..N).map(|i| hue(noise(i))).collect();
    for linear in [true, false] {
        let mut cached = Image::new();
        draw_field(&mut cached, cam, &colors, linear);
        let mut reference = Image::new();
        sampled(&mut reference, 1, |pix| {
            let q = cam.plane(pix);
            if q.x.abs() > 2. || q.y.abs() > 1. {
                return Color::ZERO;
            }
            let d = ((q + v(2., 1.)) * 32. - V::splat(0.5)).clamp(V::ZERO, v(126.999, 62.999));
            let i = d.x as usize + d.y as usize * X;
            let (fx, fy) = (d.x.fract() as f32, d.y.fract() as f32);
            if linear || i.is_multiple_of(X) || i % X >= X - 2 || !(X..N - 2 * X).contains(&i) {
                let row = |k: usize| colors[k].lerp(colors[k + 1], fx);
                return row(i).lerp(row(i + X), fy);
            }
            let row = |j: usize| blend(colors[j - 1], colors[j], colors[j + 1], colors[j + 2], fx);
            blend(row(i - X), row(i), row(i + X), row(i + 2 * X), fy)
        });

        assert!(
            cached
                .layers()
                .0
                .iter()
                .zip(reference.layers().0)
                .all(|(a, b)| a == b)
        );
    }
}
