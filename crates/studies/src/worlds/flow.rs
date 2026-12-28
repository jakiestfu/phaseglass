use super::*;
pub(super) const X: usize = 128;
pub(super) const Y: usize = 64;
pub(super) const N: usize = X * Y;
#[derive(Clone, Copy, Default, Serialize, Deserialize)]
pub(super) struct Cell {
    pub u: V,
    pub heat: f64,
    pub density: f64,
    pub charge: f64,
    pub index: f64,
    pub wall: bool,
    pub painted: bool,
    pub light: f64,
    pub magnetic: f64,
}
impl Cell {
    pub fn valid(&self) -> bool {
        self.u.length() < 100.
            && [
                self.heat,
                self.density,
                self.charge,
                self.index,
                self.light,
                self.magnetic,
            ]
            .iter()
            .all(|a| a.abs() < 1000.)
    }
    fn blend(self, b: Self, t: f64) -> Self {
        let mix = |x: f64, y: f64| x + t * (y - x);
        Self {
            u: self.u.lerp(b.u, t),
            heat: mix(self.heat, b.heat),
            density: mix(self.density, b.density),
            magnetic: mix(self.magnetic, b.magnetic),
            charge: mix(self.charge, b.charge),
            ..self
        }
    }
}
pub(super) fn coord(i: usize) -> V {
    v((i % X) as f64 + 0.5, (i / X) as f64 + 0.5) / 32. - v(2., 1.)
}
pub(super) fn sample(g: &[Cell], q: V) -> Cell {
    let d = ((q + v(2., 1.)) * 32. - V::splat(0.5))
        .clamp(V::ZERO, v(X as f64 - 1.001, Y as f64 - 1.001));
    let k = d.x as usize + d.y as usize * X;
    let row = |i: usize| g[i].blend(g[i + 1], d.x.fract());
    row(k).blend(row(k + X), d.y.fract())
}
pub(super) fn init(w: &mut World) {
    for (i, c) in w.grid.iter_mut().enumerate() {
        let q = coord(i);
        let r = q.length();
        c.density = (-69. * (r - 0.48 - 0.08 * (q.to_angle() * 3.).cos()).powi(2)).exp()
            * (0.4 + 0.5 * (q.to_angle() * 5. + r * 8.).sin().abs());
        c.heat = c.density * q.x;
        c.u = q.perp() * (-r * r).exp() * 1.3;
        c.charge = c.density * q.y;
    }
}
pub(super) fn paint(w: &mut World, s: &Stroke) {
    let cam = Camera::new(&w.c);
    let project = |point: V| {
        let p = cam.unproject(CENTER + point * 240.);
        if cam.eye.z.abs() < 0.05 {
            p.truncate()
        } else {
            (p - cam.eye * p.z / cam.eye.z).truncate()
        }
    };
    let a = project(s.a);
    let b = project(s.b);
    let d = b - a;
    for (i, c) in w.grid.iter_mut().enumerate() {
        let q = coord(i) - a;
        let r = (q - d * (q.dot(d) / d.length_squared().max(1e-12)).clamp(0., 1.)) / s.radius;
        let f = s.strength * (-2. * r.length_squared()).exp();
        match s.tool.as_str() {
            "Flux" => c.magnetic = (c.magnetic + f * 2.).clamp(-80., 80.),
            "Heat" => c.heat = (c.heat + f).clamp(-4., 4.),
            "Ink" => c.density = (c.density + f).clamp(0., 4.),
            "Velocity" => c.u = (c.u + d.normalize_or_zero() * f * 2.).clamp_length_max(3.),
            "Vortex" => c.u = (c.u + q.perp() / s.radius * f * 4.).clamp_length_max(3.),
            "Charge" => c.charge = (c.charge + f).clamp(-4., 4.),
            "Index" => c.index = (c.index + f).clamp(-4., 4.),
            "Wall" if r.length() < 1. => {
                c.wall = true;
                c.painted = true
            }
            "Erase" if r.length() < 1. => *c = Cell::default(),
            _ => (),
        }
    }
}
pub(super) fn step(w: &mut World) {
    let old = &w.grid;
    let mut next = old.clone();
    for i in X..N - X {
        let c = old[i];
        if c.wall || i % X == 0 || i % X == X - 1 {
            continue;
        }
        let mut a = sample(old, coord(i) - c.u / 32.);
        if a.wall {
            a = c;
            a.u = V::ZERO
        }
        a.wall = false;
        a.index = c.index;
        a.painted = c.painted;
        a.magnetic = c.magnetic;
        let avg = old[i - 1]
            .blend(old[i + 1], 0.5)
            .blend(old[i - X].blend(old[i + X], 0.5), 0.5);
        a = a.blend(avg, w.c.material[2]);
        a.u.y -= 0.026 * a.heat / w.c.material[4];
        a.u = a.u.clamp_length_max(2.8) * 0.998;
        a.heat *= 0.997;
        a.charge *= 1. - w.c.material[3];
        next[i] = a;
    }
    project(&mut next);
    w.grid = next;
}
pub(super) fn project(g: &mut [Cell]) {
    let mut div = vec![0.; N];
    let mut pressure = vec![0.; N];
    for i in X..N - X {
        if i % X == 0 || i % X == X - 1 || g[i].wall {
            continue;
        }
        div[i] = 0.5 * (g[i + 1].u.x - g[i - 1].u.x + g[i + X].u.y - g[i - X].u.y);
    }
    for _ in 0..14 {
        for i in X..N - X {
            if i % X == 0 || i % X == X - 1 || g[i].wall {
                continue;
            }
            let p = |j: usize| if g[j].wall { pressure[i] } else { pressure[j] };
            pressure[i] = 0.25 * (p(i - 1) + p(i + 1) + p(i - X) + p(i + X) - div[i]);
        }
    }
    for i in X..N - X {
        if i % X == 0 || i % X == X - 1 || g[i].wall {
            g[i].u = V::ZERO;
            continue;
        }
        g[i].u -= 0.5
            * v(
                pressure[i + 1] - pressure[i - 1],
                pressure[i + X] - pressure[i - X],
            );
        if g[i - 1].wall || g[i + 1].wall {
            g[i].u.x = 0.
        }
        if g[i - X].wall || g[i + X].wall {
            g[i].u.y = 0.
        }
    }
}
