//! Reduced planar resistive MHD. B = curl(A z-hat); J_z = -laplacian(A).
use super::*;
use flow::{X, coord, sample};
pub(super) fn catalog(out: &mut Vec<Lab>) {
    for (id, name, hint) in [
        (
            "sheet",
            "Reconnection",
            "Perturb the reversing field. Raise resistivity to diffuse the current sheet.",
        ),
        (
            "flare",
            "Coronal arcade",
            "Shear two magnetic footpoints and trace the rising loop.",
        ),
        (
            "jet",
            "Magnetic jet",
            "Inject hot plasma along the guide field. Bend the jet with a vortex.",
        ),
        (
            "alfven",
            "Alfvén pulse",
            "Follow a transverse velocity pulse along a nearly uniform field.",
        ),
        (
            "pinch",
            "Current pinch",
            "Vary the inward force on a planar plasma column.",
        ),
        (
            "wind",
            "Magnetosphere",
            "Turn up the wind past a fixed dipole core and watch the tail form.",
        ),
    ] {
        let mut l = lab(
            "Magnetofluids",
            &format!("mhd-{id}"),
            name,
            hint,
            "Reduced 2D incompressible resistive MHD. Advected flux function, projected Lorentz force and passive emission. Normalized demonstrators, no quantitative solar forecast.",
            vec![
                slider("Lorentz force", 0., 1.4, 0.68),
                slider("Resistivity", 0.001, 0.16, 0.023),
                slider("Drive", 0., 2., 1.),
            ],
        );
        l.controls[1].step = 0.001;
        l.tools = &["Flux", "Vortex", "Velocity", "Ink", "Heat", "Erase", "Pan"];
        l.modes = &["Field lines", "Current", "Flow"];
        out.push(l)
    }
}
pub(super) fn init(w: &mut World) {
    if !w.key().starts_with("mhd-") {
        return;
    }
    for (i, c) in w.grid.iter_mut().enumerate() {
        *c = Cell::default();
        let q = coord(i);
        let (x, y) = (q.x, q.y);
        let r = q.length();
        let (a, u, d) = match &w.c.key[4..] {
            "flare" => (
                0.54 * (x * 3.).cos() * ((y - 1.) * 2.2).exp()
                    - 0.18 * (-18. * (q - v(0., 0.23)).length_squared()).exp(),
                v(0., -0.4 * (-9. * r * r).exp()),
                (-13. * (r - 0.45).powi(2)).exp(),
            ),
            "jet" => (y, v(1.2 * (-64. * y * y).exp(), 0.), (-60. * y * y).exp()),
            "alfven" => (
                y,
                v(0., 0.53 * (-20. * (x + 0.45).powi(2)).exp()),
                (-4. * y * y).exp(),
            ),
            "pinch" => (
                (x * x + 0.012).sqrt(),
                v(-0.2 * x, 0.),
                (-44. * x * x).exp(),
            ),
            "wind" => (
                0.19 * y / (r * r + 0.043) + 0.22 * y,
                V::X * 0.46,
                (-8. * y * y).exp(),
            ),
            _ => (
                (y * y + 0.005).sqrt() + 0.045 * (x * 5.).cos() * (-12. * y * y).exp(),
                v(0., -0.09 * y),
                (-38. * y * y).exp(),
            ),
        };
        c.magnetic = a * 19.;
        c.u = u;
        c.density = d;
    }
}
fn deriv(g: &[Cell], i: usize) -> (V, f64) {
    let a = |k: usize| g[k].magnetic;
    let grad = 0.5 * v(a(i + 1) - a(i - 1), a(i + X) - a(i - X));
    (grad, 4. * a(i) - a(i + 1) - a(i - 1) - a(i + X) - a(i - X))
}
pub(super) fn step(w: &mut World) {
    let a = &w.c.values;
    let grid = &w.grid;
    let mut next = grid.clone();
    for i in X + 1..N - X - 1 {
        if i % X == 0 || i % X == X - 1 {
            continue;
        }
        let q = coord(i);
        let c = grid[i];
        let (grad, j) = deriv(grid, i);
        let mut b = sample(grid, q - c.u * 0.0125);
        b.magnetic = (b.magnetic - a[1] * j).clamp(-80., 80.);
        b.u += a[0] * 0.34 * j * grad;
        b.heat = (b.heat * 0.981 + j * j * a[1] * 0.7).clamp(-3., 4.);
        match w.key() {
            "mhd-wind" if q.length() < 0.22 => {
                b.magnetic = c.magnetic;
                b.u = V::ZERO
            }
            "mhd-wind" if q.x < -1.8 => {
                b.u = V::X * a[2] * 0.67;
                b.density = 0.72
            }
            "mhd-jet" if q.x < -1.73 => {
                b.u = V::X * a[2] * (-69. * q.y * q.y).exp();
                b.density = b.u.x
            }
            "mhd-flare" if q.y > 0.83 => b.u.x = (q.x * 3.).sin() * a[2] * 0.24,
            "mhd-sheet" => b.u.y -= a[2] * q.y * 0.009,
            "mhd-pinch" => b.u.x -= a[2] * q.x * 0.007,
            "mhd-alfven" if q.x < -1.8 => b.u.y = a[2] * 0.4 * (w.tick as f64 * 0.1).sin(),
            _ => (),
        }
        b.u = b.u.clamp_length_max(1.6) * 0.997;
        next[i] = b;
    }
    flow::project(&mut next);
    w.grid = next;
}
pub(super) fn render(w: &World, im: &mut Image, _detail: usize) -> String {
    let cam = Camera::new(&w.c);
    let g = &w.grid;
    let mut fields = vec![V::ZERO; N];
    for (i, field) in fields.iter_mut().enumerate().take(N - X).skip(X) {
        let (d, j) = deriv(g, i);
        *field = v(d.length(), j)
    }
    sampled(im, 1, |pix| {
        let q = cam.plane(pix);
        if q.x.abs() > 1.97 || q.y.abs() > 0.96 {
            return Color::ZERO;
        }
        let c = sample(g, q);
        let d = (q + v(2., 1.)) * 32. - V::splat(0.5);
        let i = d.x as usize + d.y as usize * X;
        let row = |k: usize| fields[k].lerp(fields[k + 1], d.x.fract());
        let z = row(i).lerp(row(i + X), d.y.fract());
        let contour = (c.magnetic * 1.22).sin().abs() / (0.032 + 0.095 * z.x);
        let f = (-contour * contour).exp() as f32;
        let current = z.y as f32;
        let col = if current < 0. { ICE } else { GOLD };
        let fade = (((1.97 - q.x.abs()) * 4.).min((0.96 - q.y.abs()) * 7.) as f32).clamp(0., 1.);
        fade * match w.c.mode {
            1 => col * current.abs() * 2.,
            2 => hue(c.u.to_angle() / TAU) * c.u.length() as f32,
            0 if !w.technical => {
                // Distinguish narrow flux contours from diffuse emission.
                // Use the field gradient to keep the apparent width stable.
                let h = (c.density * 0.57 + c.heat.abs() * 0.62).clamp(0., 1.) as f32;
                let filament = (c.magnetic * 1.22).sin().abs() / (0.006 + 0.128 * z.x);
                let core = (-filament * filament).exp() as f32;
                let low = glam::vec3(0.035, 0.19, 0.61);
                let color = low.lerp(ICE, h).lerp(GOLD, h.powi(3));
                color * (0.009 + 0.25 * h * h + 0.22 * f)
                    + (color + WHITE * 0.48) * core * (0.48 + h)
                    + col * (0.37 * current.abs().sqrt() * current.abs())
            }
            _ => {
                let h = (c.density * 0.57 + c.heat.abs() * 0.62).min(1.) as f32;
                let color = ICE.lerp(GOLD, h);
                color * (0.045 + 0.53 * h + f * (0.57 + 1.2 * h))
                    + WHITE * (f * h * 0.56)
                    + col * current.abs() * 0.55
            }
        }
    });
    for j in 1..2200 {
        let q = v(noise(j) * 3.88 - 1.94, noise(j + 3400) * 1.87 - 0.935);
        let a = sample(g, q);
        if w.c.mode == 0 && a.density > 0.05 {
            if w.technical {
                im.line(
                    cam.screen(q),
                    cam.screen(q + a.u * 0.056),
                    WHITE * (a.density as f32 * 0.57),
                );
            } else {
                // Short, tapered streamlines integrate the instantaneous velocity.
                let mut x = q;
                let tint = ICE.lerp(GOLD, a.heat.abs().min(1.) as f32) + WHITE * 0.3;
                for k in 0..5 {
                    let u = sample(g, x).u;
                    let end = x + 0.022 * sample(g, x + 0.011 * u).u;
                    if end.x.abs() > 1.97 || end.y.abs() > 0.96 {
                        break;
                    }
                    let weight = (k as f32 + 1.) / 5.;
                    im.line(
                        cam.screen(x),
                        cam.screen(end),
                        tint * (a.density as f32 * 0.31 * weight * weight),
                    );
                    x = end;
                }
            }
        }
    }
    "Flux contours · current density · advected plasma".into()
}
