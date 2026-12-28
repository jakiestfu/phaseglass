use super::*;
#[cfg(any(target_arch = "wasm32", test))]
mod hero;
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Body {
    x: P,
    u: P,
    m: f64,
    tone: f32,
    trail: VecDeque<P>,
}
impl Body {
    fn new(x: P, u: P, m: f64, tone: f32) -> Self {
        Self {
            x,
            u,
            m,
            tone,
            trail: VecDeque::new(),
        }
    }
    pub fn valid(&self) -> bool {
        self.x.length() < 1e8
            && self.u.length() < 1e5
            && (0.0..=20.).contains(&self.m)
            && (0.0..=1.).contains(&self.tone)
            && self.trail.len() <= 256
            && self.trail.iter().all(|p| p.length() < 1e8)
    }
}
pub(super) fn catalog(out: &mut Vec<Lab>) {
    for (id, name, hint) in [
        (
            "merger",
            "Tidal bridges",
            "Orbit two spiral galaxies. Toss a perturber through a disk to pull out tidal tails.",
        ),
        (
            "flyby",
            "Counterrotating flyby",
            "Reverse one galaxy’s rotation or change the encounter speed. Restart to compare the two tidal tails.",
        ),
        (
            "binary",
            "Binary sunset",
            "Launch a star between the two suns. Follow its path through the binary.",
        ),
        (
            "roche",
            "Roche encounter",
            "Watch the secondary shed loosely bound material near pericenter.",
        ),
        (
            "debris",
            "Planetary debris",
            "Toss a star through a cold belt of orbiting fragments.",
        ),
        (
            "trojan",
            "Trojan islands",
            "Track two swarms near the triangular Lagrange points.",
        ),
        (
            "chaos",
            "Three-body ballet",
            "Disturb a figure-eight orbit with a fourth mass.",
        ),
    ] {
        let mut l = lab(
            "Gravity",
            &format!("astro-{id}"),
            name,
            hint,
            "Softened Newtonian gravity · leapfrog. Stars interact. Disk tracers have no mass or collisions. Drag length sets launch speed.",
            vec![
                slider("Gravity", 0.1, 2., 1.),
                slider(
                    "Softening",
                    0.01,
                    0.18,
                    if matches!(id, "merger" | "flyby") {
                        0.055
                    } else {
                        0.012
                    },
                ),
                slider("Trail length", 5., 240., 145.),
                slider("Pace", 0.1, 3., 1.),
            ],
        );
        l.tools = &["Launch", "Orbit", "Pan"];
        l.modes = &["Starlight", "Velocity"];
        if id != "chaos" {
            l.preset.camera[1] = 0.68
        }
        if id == "flyby" {
            l.controls.extend([
                slider("Approach speed", 0.15, 1.55, 0.84),
                slider("Disk tilt · rad", -1.5, 1.5, 0.56),
                slider("Spin scale", -1., 1., -1.),
            ]);
            l.preset.values.extend([0.84, 0.56, -1.]);
            l.preset.camera[1] = 0.96;
            l.preset.camera[0] = 0.34;
        }
        if id == "merger" {
            l.preset.camera[0] = -0.26;
            l.preset.camera[1] = 0.49;
            l.preset.camera[2] = 1.08
        }
        out.push(l)
    }
}
pub(super) fn init(w: &mut World) {
    if !w.key().starts_with("astro-") {
        return;
    }
    let id = &w.c.key[6..];
    let b = &mut w.bodies;
    if id == "chaos" {
        let x = p(0.97000436, -0.24308753, 0.);
        let u = p(0.466203685, 0.43236573, 0.);
        for (i, (a, v)) in [(x, u), (-x, u), (P::ZERO, -2. * u)]
            .into_iter()
            .enumerate()
        {
            b.push(Body::new(a, v, 1., i as f32 * 0.5))
        }
        return;
    }
    let (sep, m, speed): (f64, f64, f64) = match id {
        "merger" => (1.66, 0.78, 0.69),
        "flyby" => (1.75, 0.51, w.c.values[4]),
        "roche" => (1.28, 0.012, 0.51),
        "debris" => (1.05, 0.001, 1.),
        "trojan" => (0.96, 0.018, 1.),
        _ => (1.06, 0.75, 1.),
    };
    for (i, f) in [-m / (1. + m), 1. / (1. + m)].into_iter().enumerate() {
        b.push(Body::new(
            P::X * sep * f,
            P::Y * (speed * ((1. + m) / sep).sqrt() * f),
            if i == 0 { 1. } else { m },
            i as f32,
        ))
    }
    let flyby = id == "flyby";
    let id = if flyby { "merger" } else { id };
    let n = match id {
        "binary" => 0,
        "debris" => 4600,
        "merger" => 9600,
        _ => 3200,
    };
    for i in 0..n {
        let k = usize::from(id == "roche" || id == "merger" && i % 2 == 0);
        let s = &b[k];
        let r = match id {
            "roche" => 0.024 + 0.105 * noise(i),
            "debris" => 0.55 + 0.39 * noise(i),
            "trojan" => sep + 0.02 * (noise(i) - 0.5),
            _ => 0.045 + 0.62 * noise(i).powf(0.83),
        };
        let t = match id {
            "trojan" => {
                (if i % 2 == 0 { 1. } else { -1. }) * PI / 3. + 0.28 * (noise(i + 9000) - 0.5)
            }
            "merger" => {
                (i % 4 / 2) as f64 * PI
                    + r * 9.
                    + (noise(i + 11000) - 0.5) * (if i % 5 == 0 { TAU } else { 0.73 })
            }
            _ => TAU * noise(i + 11000),
        };
        let tilt: f64 = if id == "merger" {
            if k == 0 {
                0.23
            } else if flyby {
                w.c.values[5]
            } else {
                -1.15
            }
        } else {
            0.02
        };
        let a = p(0., tilt.cos(), tilt.sin());
        let pos = P::X * t.cos() + a * t.sin();
        let dir = -P::X * t.sin() + a * t.cos();
        let speed = if id == "trojan" {
            ((1. + m) / sep).sqrt()
        } else {
            (s.m * r * r / (r * r + w.c.values[1].powi(2)).powf(1.5)).sqrt()
        };
        b.push(Body::new(
            s.x + pos * r + P::Z * (noise(i + 33000) - 0.5) * 0.032,
            s.u + dir * speed * if flyby && k == 1 { w.c.values[6] } else { 1. },
            0.,
            k as f32,
        ))
    }
}
fn center(w: &World) -> P {
    if w.c.follow {
        w.bodies
            .iter()
            .rev()
            .find(|a| a.m > 0.)
            .map_or(P::ZERO, |a| a.x)
    } else {
        P::ZERO
    }
}
pub(super) fn launch(w: &mut World, s: &Stroke) {
    if s.tool != "Launch" || w.bodies.iter().filter(|a| a.m > 0.).count() >= 32 {
        return;
    }
    let cam = Camera::new(&w.c);
    let x = cam.unproject(CENTER + s.a * 240.) + center(w);
    let u = cam.unproject(CENTER + s.b * 240.) + center(w) - x;
    w.bodies
        .push(Body::new(x, u * s.strength, s.radius.max(0.005), 0.45))
}
pub(super) fn step(w: &mut World) {
    let dt = 0.004 * w.c.values[3];
    for _ in 0..3 {
        let mut primary = vec![];
        for a in &mut w.bodies {
            a.x += a.u * dt * 0.5;
            if a.m > 0. {
                primary.push((a.x, a.m))
            }
        }
        for a in &mut w.bodies {
            for &(x, m) in &primary {
                let d = x - a.x;
                let r2 = d.length_squared() + w.c.values[1].powi(2);
                a.u += d * (dt * w.c.values[0] * m / (r2 * r2.sqrt()))
            }
            a.x += a.u * dt * 0.5;
        }
    }
    for a in &mut w.bodies {
        if a.m > 0. {
            a.trail.push_back(a.x);
            while a.trail.len() > w.c.values[2] as usize {
                a.trail.pop_front();
            }
        }
    }
}
pub(super) fn render(w: &World, im: &mut Image) -> String {
    let cam = Camera::new(&w.c);
    let luminous = !w.technical && w.c.mode == 0;
    let disks = matches!(w.key(), "astro-merger" | "astro-flyby");
    if luminous {
        cosmos::backdrop(im, cam);
    }
    let origin = center(w);
    let map = |x: P| cam.project(x - origin);
    if luminous && disks && w.bodies.len() >= 2 {
        // Reconstruct diffuse emission from the projected particles rather
        // than a fixed spiral sprite. The same layer then follows tidal tails.
        let mut field = vec![glam::Vec2::ZERO; 240 * 120];
        for a in &w.bodies {
            if a.m > 0. || a.x.z > w.c.camera[5] && w.c.camera[5] < 1. {
                continue;
            }
            let q = (map(a.x) * 0.25).as_vec2();
            if q.x < 2. || q.y < 2. || q.x >= 238. || q.y >= 118. {
                continue;
            }
            let color = glam::vec2(1. - a.tone, a.tone);
            for y in q.y as usize - 2..=q.y as usize + 2 {
                for x in q.x as usize - 2..=q.x as usize + 2 {
                    field[y * 240 + x] += color
                        * (-0.64 * (q - glam::vec2(x as f32, y as f32)).length_squared()).exp()
                }
            }
        }
        sampled(im, 2, |pix| {
            let q = (pix * 0.25).as_vec2().min(glam::vec2(238.99, 118.99));
            let i = q.x as usize + q.y as usize * 240;
            let row = |k: usize| field[k].lerp(field[k + 1], q.x.fract());
            let d = row(i).lerp(row(i + 240), q.y.fract());
            let mut light = Color::ZERO;
            for j in 0..2 {
                if d[j] < 0.001 {
                    continue;
                }
                let center = cam.project(w.bodies[j].x - origin);
                let p = ((pix - center) / cam.zoom).as_vec2();
                let f = cosmos::cloud(p * 14.);
                let star = if j == 0 {
                    glam::vec3(0.23, 0.51, 1.)
                } else {
                    glam::vec3(0.98, 0.49, 0.29)
                };
                let k = (d[j] * 0.029).min(1.45);
                let dust = (-2.4 * (f + 0.28).max(0.)).exp();
                light += star.lerp(glam::vec3(1., 0.65, 0.36), k.min(1.))
                    * k
                    * dust
                    * (0.85 + 0.47 * cosmos::cloud(p * 39.));
            }
            light
        })
    }

    for (i, a) in w.bodies.iter().enumerate() {
        let q = map(a.x);
        if a.x.z > w.c.camera[5] && w.c.camera[5] < 1. {
            continue;
        }
        let c = if w.c.mode == 0 {
            ICE.lerp(GOLD, a.tone)
        } else {
            hue(0.7 - 0.21 * a.u.length().min(3.))
        };
        if a.m > 0. {
            for (j, (x, y)) in a.trail.iter().zip(a.trail.iter().skip(1)).enumerate() {
                im.line(
                    map(*x),
                    map(*y),
                    (c + WHITE * 0.28) * (j as f32 / a.trail.len() as f32).powf(1.8) * 1.8,
                )
            }
            if luminous {
                let size =
                    (2. + a.m.sqrt() * if disks { 4. } else { 9. }) * (cam.zoom / 240.).sqrt();
                let tint = if disks { glam::vec3(1., 0.65, 0.34) } else { c };
                cosmos::sun(im, q, tint, size, disks)
            } else {
                im.light(q, 2.6, (c + WHITE * 0.25) * 1.7);
            }
        } else {
            let f = noise(i + 16000) as f32;
            let falloff = if disks {
                1.
            } else if w.key() == "astro-debris" {
                0.58
            } else {
                0.16
            };
            if luminous {
                let color = c.lerp(WHITE, 0.24 + 0.57 * f);
                let power = (0.029 + 0.33 * f.powi(7) + 2.15 * f.powi(78)) * falloff;
                im.stellar(q, color * (power + 7. * f.powi(1250) * falloff));
            } else {
                im.light(q, 0.86, c * falloff * 0.49);
            }
        }
    }
    let n = w.bodies.iter().filter(|a| a.m > 0.).count();
    format!(
        "{n} stars · {} tracers · drag to launch",
        w.bodies.len() - n
    )
}

#[test]
fn binary_conserves_momentum_and_separation() {
    let setup = super::catalog()
        .into_iter()
        .find(|l| l.preset.key == "astro-binary")
        .unwrap()
        .preset;
    let mut w = World::new(setup);
    for _ in 0..2000 {
        step(&mut w)
    }
    let a = &w.bodies[0];
    let b = &w.bodies[1];
    assert!((a.u * a.m + b.u * b.m).length() < 1e-10);
    assert!((a.x.distance(b.x) - 1.06).abs() < 0.001)
}
