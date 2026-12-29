//! Backward ray integration in inverse radius and cos(theta), M = E = 1.
//! See Gralla & Lupsasca, arXiv:1910.12881, equations (6–8).
use super::*;
pub(super) fn catalog(out: &mut Vec<Lab>) {
    for (id, name, hint, controls) in [
        (
            "kerr",
            "Photon rings",
            "Drag to tilt the observer. Change spin to shift the shadow and the approaching disk.",
            vec![
                slider("Spin a", -0.97, 0.97, 0.79),
                slider("Inner rim · M", 3., 10., 5.8),
                slider("Disk brightness", 0.2, 3., 1.),
            ],
        ),
        (
            "flare",
            "Orbiting flare",
            "Move the hot spot along the disk and follow its lensed images. Drag to cross the disk plane.",
            vec![
                slider("Spin a", 0., 0.97, 0.88),
                slider("Inner rim · M", 3., 6., 4.5),
                slider("Disk brightness", 0.05, 2., 0.32),
                slider("Orbit radius · M", 6., 17., 8.),
                slider("Spot width · M", 0.3, 2., 1.1),
                slider("Spot radiance", 0., 20., 12.),
            ],
        ),
        (
            "rays",
            "Frame dragging",
            "Compare equatorial null paths near prograde and retrograde capture.",
            vec![
                slider("Spin a", -0.97, 0.97, 0.84),
                slider("Impact offset", -4., 4., 0.),
            ],
        ),
        (
            "lens",
            "Einstein arcs",
            "Move the distant source behind a binary lens and watch the images multiply.",
            vec![
                slider("Mass ratio", 0., 1., 0.35),
                slider("Separation", 0.1, 2., 0.85),
                slider("Source X", -1., 1., 0.1),
                slider("Source Y", -0.8, 0.8, 0.1),
            ],
        ),
        (
            "flight",
            "Starflight",
            "Steer the view and raise speed toward c. Doppler shift and aberration reshape the sky.",
            vec![slider("Speed · c", 0., 0.995, 0.67)],
        ),
        (
            "strain",
            "Gravity observatory",
            "Rotate a test ring relative to a passing gravitational wave and compare two perpendicular interferometer arms.",
            vec![
                slider("Strain · exaggerated", 0., 0.35, 0.16),
                slider("Polarization", 0., PI, 0.34),
                slider("Inclination", 0., 1.57, 0.8),
                slider("Frequency", 0.2, 3., 1.),
            ],
        ),
    ] {
        let mut l = lab(
            "Relativity",
            &format!("gr-{id}"),
            name,
            hint,
            match id {
                "kerr" | "flare" => {
                    "Kerr null rays from infinity · thin equatorial emitting disk. Approximate circular emitter frequency shift, illustrative emissivity and sky. Inner edge is user-defined."
                }
                "rays" => {
                    "Kerr equatorial null rays from infinity. Integrator terminates at the horizon or on escape."
                }
                "lens" => {
                    "Weak-field thin lens mapping for two point masses, with an extended background source."
                }
                "flight" => {
                    "Special-relativistic aberration and Doppler factor for a distant full sky. Illustrative colors."
                }
                _ => {
                    "Linearized quadrupole polarizations. Strain is deliberately exaggerated. Arms use the long-wavelength limit."
                }
            },
            controls,
        );
        if matches!(id, "kerr" | "flare") {
            l.preset.camera[1] = if id == "flare" { 0.35 } else { 0.125 };
            l.preset.camera[2] = if id == "flare" { 0.83 } else { 0.795 };
            l.preset.camera[3] = -0.09;
            l.preset.camera[4] = 0.012;
            l.modes = &["Disk", "Redshift"]
        }
        if id == "strain" {
            l.tools = &["Pan"]
        }
        if id == "lens" {
            l.tools = &["Source", "Pan"]
        }
        if id == "rays" {
            l.tools = &["Pan"]
        }
        out.push(l)
    }
}
pub(super) const NOTE: &str = "Observer at infinity · M = 1";
struct Ray {
    u: f64,
    du: f64,
    m: f64,
    dm: f64,
    phi: f64,
    l: f64,
    q: f64,
    a: f64,
    h: f64,
}
impl Ray {
    fn new(x: f64, y: f64, elev: f64, a: f64) -> Self {
        let l = -x * elev.cos();
        let q = y * y + (x * x - a * a) * elev.sin().powi(2);
        Self {
            u: 0.,
            du: 1.,
            m: elev.sin(),
            dm: y * elev.cos(),
            phi: 0.,
            l,
            q,
            a,
            h: 0.054 / (x * x + y * y + 4.).sqrt(),
        }
    }
    fn step(&mut self) -> bool {
        let (a, l, h) = (self.a, self.l, self.h);
        let b = self.q + l * l - a * a;
        let c = self.q + (l - a).powi(2);
        let accel = |u: f64, m: f64| {
            (
                -b * u + 3. * c * u * u - 2. * a * a * self.q * u.powi(3),
                -b * m - 2. * a * a * m.powi(3),
            )
        };
        let (r, t) = accel(self.u, self.m);
        self.du += 0.5 * h * r;
        self.dm += 0.5 * h * t;
        self.u += h * self.du;
        self.m += h * self.dm;
        let (r, t) = accel(self.u, self.m);
        self.du += 0.5 * h * r;
        self.dm += 0.5 * h * t;
        if self.u <= 0. || self.u * (1. + (1. - a * a).sqrt()) >= 0.999 {
            return false;
        }
        let u = self.u;
        // At a pole the standard azimuth rate L/(1-m²) forms a very
        // narrow peak. Integrate its singular part analytically for disk
        // rays. The omitted derivative is d atan2(L m, dm) / dλ.
        let a2m2 = (a * self.m).powi(2);
        let polar = if self.q > 0. {
            l * a2m2 / (self.q + a2m2)
        } else {
            l
        };
        self.phi += h * (polar + a * (2. * u - a * l * u * u) / (1. - 2. * u + a * a * u * u));
        true
    }
}
// Cache only the camera-dependent geodesic intersections. Time, exposure,
// observer azimuth and display mode can change without tracing again.
#[derive(Clone, Copy, Default)]
struct Hit {
    front: Crossing,
    back: Crossing,
}
#[derive(Clone, Copy, Default)]
struct Crossing {
    r: f32,
    phi: f32,
    frequency: f32,
    red: f32,
}
impl Hit {
    fn trace(c: &Config, pix: V) -> Self {
        let a = c.values[0];
        let q = Camera::new(c).plane(pix) * 11.;
        let mut ray = Ray::new(q.x, -q.y, c.camera[1], a);
        if ray.q <= 0. {
            return Self::default();
        }
        let initial = (ray.l * ray.m).atan2(ray.dm);
        let mut result = Self::default();
        for _ in 0..255 {
            let (m, u, phi) = (ray.m, ray.u, ray.phi);
            if !ray.step() {
                if ray.u <= 0. {
                    // Interpolate to infinity before restoring the polar azimuth.
                    let t = u / (u - ray.u);
                    let mu = m + (ray.m - m) * t;
                    let sky = Crossing {
                        r: -1.,
                        phi: (phi + (ray.l * mu).atan2(ray.dm) - initial) as f32,
                        frequency: 0.,
                        red: mu.clamp(-1., 1.).asin() as f32,
                    };
                    if result.front.r == 0. {
                        result.front = sky
                    } else {
                        result.back = sky
                    }
                }
                break;
            }
            if m * ray.m <= 0. && m != ray.m {
                let r = 1. / (u + (ray.u - u) * m / (m - ray.m));
                if r < c.values[1] || r > 40. {
                    continue;
                }
                let k = r * r.sqrt();
                let red =
                    (1. - 3. / r + 2. * a / k).max(0.02).sqrt() / (1. + (a - ray.l) / k).max(0.1);
                let hit = Crossing {
                    r: r as f32,
                    phi: (phi + (ray.phi - phi) * m / (m - ray.m) + 0.0_f64.atan2(ray.dm) - initial)
                        as f32,
                    frequency: (1. / (k + a)) as f32,
                    red: red as f32,
                };
                if result.front.r != 0. {
                    result.back = hit;
                    break;
                }
                result.front = hit;
                if r <= 24. {
                    break;
                }
            }
        }
        result
    }
    fn light(self, w: &World) -> Color {
        let primary = self.front.light(w);
        if self.front.r <= 24. || self.back.r == 0. {
            return primary;
        }
        // A tapered outer rim transmits a more distant disk image or sky.
        let u = ((self.front.r - 24.) / 16.).clamp(0., 1.);
        primary + self.back.light(w) * (u * u * (3. - 2. * u))
    }
}
impl Crossing {
    fn light(self, w: &World) -> Color {
        let Self {
            r,
            phi,
            frequency,
            red,
        } = self;
        if r == 0. {
            return Color::ZERO;
        }
        let az = phi + w.c.camera[0] as f32;
        if r < 0. {
            return if w.technical || w.c.mode == 1 {
                Color::ZERO
            } else {
                cosmos::sphere(az, red) * 0.48
            };
        }
        let model = cosmos::Disk {
            inner: w.c.values[1] as f32,
            outer: 40.,
            time: w.tick as f32 * 0.45,
            brightness: w.c.values[2] as f32,
            technical: w.technical,
            redshift: w.c.mode == 1,
        };
        let mut emission = model.emission(r, az, frequency, red);
        if w.key() == "gr-flare" && w.c.mode == 0 {
            let orbit = w.c.values[3] as f32;
            let theta = model.time / (orbit * orbit.sqrt() + w.c.values[0] as f32);
            let d2 = r * r + orbit * orbit - 2. * r * orbit * (az - theta).cos();
            let flux = w.c.values[5] as f32 * (-0.5 * d2 / (w.c.values[4] as f32).powi(2)).exp();
            emission += (WHITE * 0.5 + ICE) * flux * red.powi(3);
        }
        emission
    }
}
#[derive(Default)]
pub(super) struct Cache {
    key: [f64; 6],
    stable: usize,
    hits: Vec<Hit>,
    edges: Vec<(usize, [Hit; 8])>,
}
impl Cache {
    pub fn render(&mut self, w: &World, im: &mut Image, detail: usize) -> String {
        let c = &w.c;
        let key = [
            c.camera[1],
            c.camera[2],
            c.camera[3],
            c.camera[4],
            c.values[0],
            c.values[1],
        ];
        if key != self.key {
            self.hits.clear();
            self.edges.clear();
            self.key = key;
            self.stable = 0
        }
        self.stable += 1;
        if detail < 2 && self.stable < 4 {
            disk(w, im, detail)
        } else {
            if self.hits.is_empty() {
                self.hits.resize(WIDTH * HEIGHT, Hit::default());
                std::thread::scope(|scope| {
                    for (block, data) in self.hits.chunks_mut(WIDTH * 60).enumerate() {
                        scope.spawn(move || {
                            for (i, hit) in data.iter_mut().enumerate() {
                                let q = v((i % WIDTH) as f64, (block * 60 + i / WIDTH) as f64)
                                    + V::splat(0.5);
                                *hit = Hit::trace(c, q)
                            }
                        });
                    }
                });
                // Resolve the very thin higher-order images where one pixel
                // spans different ray outcomes or widely separated radii.
                // Keep the eight extra rays only along these discontinuities.
                let hits = &self.hits;
                self.edges = std::thread::scope(|scope| {
                    let jobs: Vec<_> = (0..8)
                        .map(|part| {
                            scope.spawn(move || {
                                let mut result = Vec::new();
                                for i in part * WIDTH * 60..(part + 1) * WIDTH * 60 {
                                    if i < WIDTH
                                        || i >= hits.len() - WIDTH
                                        || i % WIDTH == 0
                                        || i % WIDTH == WIDTH - 1
                                    {
                                        continue;
                                    }
                                    let r = hits[i].front.r;
                                    if [i - 1, i + 1, i - WIDTH, i + WIDTH].iter().any(|&j| {
                                        let s = hits[j].front.r;
                                        (s > 0.) != (r > 0.)
                                            || (r - s).abs() > 1.8
                                            || (s < 0.) != (r < 0.)
                                    }) {
                                        let q = v((i % WIDTH) as f64, (i / WIDTH) as f64)
                                            + V::splat(0.5);
                                        let extra = std::array::from_fn(|n| {
                                            let k = if n < 4 { n } else { n + 1 };
                                            let offset =
                                                v((k % 3) as f64 - 1., (k / 3) as f64 - 1.) / 3.;
                                            Hit::trace(c, q + offset)
                                        });
                                        result.push((i, extra))
                                    }
                                }
                                result
                            })
                        })
                        .collect();
                    jobs.into_iter()
                        .flat_map(|job| job.join().unwrap())
                        .collect()
                })
            }
            let hits = &self.hits;
            sampled(im, 1, |q| {
                hits[q.x as usize + WIDTH * q.y as usize].light(w)
            });
            for (i, extra) in &self.edges {
                let center = hits[*i].light(w);
                let delta = extra.iter().map(|hit| hit.light(w) - center).sum::<Color>() / 9.;
                im.add((i % WIDTH) as i32, (i / WIDTH) as i32, delta);
            }
        }
        NOTE.into()
    }
}
fn disk(w: &World, im: &mut Image, detail: usize) {
    sampled(im, [3, 2, 1][detail], |pix| Hit::trace(&w.c, pix).light(w))
}
fn paths(w: &World, im: &mut Image) {
    let a = w.c.values[0];
    let cam = Camera::new(&w.c);
    let radius = (1. + (1. - a * a).sqrt()) / 13.;
    im.map(|x, y| {
        let d = cam.plane(v(x, y)).length() - radius;
        if d < 0. {
            Color::ZERO
        } else {
            let rim = (-d * 105.).exp() as f32;
            if w.technical {
                WHITE * rim * 0.36
            } else {
                (GOLD + WHITE * 0.38) * rim + ICE * 0.025 * (-d * 5.).exp() as f32
            }
        }
    });
    for i in -30..=30 {
        let mut ray = Ray::new(i as f64 * 0.38 + w.c.values[1], 0., 0., a);
        let mut prev: Option<V> = None;
        let col = if ray.l > 0. { GOLD } else { ICE };
        for j in 0..300 {
            if !ray.step() {
                break;
            }
            let x = cam.screen(-V::from_angle(ray.phi) / (ray.u * 13.));
            if let Some(y) = prev {
                let horizon = 1. + (1. - a * a).sqrt();
                let near = (x - cam.origin).length() * 13. / cam.zoom;
                let segment = x - y;
                let closest = y + segment
                    * ((cam.origin - y).dot(segment) / segment.length_squared().max(1e-12))
                        .clamp(0., 1.);
                if near > horizon + 0.045 && closest.distance(cam.origin) > radius * cam.zoom {
                    im.line(y, x, col * if w.technical { 0.6 } else { 0.41 })
                }
            }
            if (w.tick + 332 - j).is_multiple_of(83) {
                im.light(x, 1.7, col)
            }
            prev = Some(x)
        }
    }
}
// Source motion and rotation do not affect the deflected background.
// Keep just one full-resolution sky per session, outside rewind snapshots.
pub(super) struct LensSky {
    key: [f64; 5],
    sky: Image,
}
fn lens(w: &World, im: &mut Image, cache: &mut Option<LensSky>) {
    let cam = Camera::new(&w.c);
    let p = &w.c.values;
    let source = v(p[2], p[3]);
    let project = |pix| {
        let q = cam.plane(pix);
        let mut y = q;
        for (f, m) in [(-p[0], 1.), (1., p[0])] {
            let d = q - V::X * (p[1] * f / (1. + p[0]));
            y -= d * (0.54 * m / (1. + p[0]) / d.length_squared().max(0.0001))
        }
        y
    };
    if w.technical {
        sampled(im, 1, |pix| {
            let d = project(pix) - source;
            GOLD * (2. * (-180. * d.length_squared()).exp()) as f32
                + ICE
                    * ((-10. * d.length()).exp()
                        * (1.3
                            + 0.72
                                * (d.to_angle() * 2. + d.length() * 40. - w.tick as f64 * 0.009)
                                    .cos())) as f32
        });
        return;
    }
    let key = [cam.origin.x, cam.origin.y, cam.zoom, p[0], p[1]];
    if cache.as_ref().is_some_and(|entry| entry.key != key) {
        *cache = None;
    }
    let background = cache
        .get_or_insert_with(|| {
            let mut sky = Image::new();
            sampled(&mut sky, 1, |pix| cosmos::sky(project(pix)) * 0.58);
            LensSky { key, sky }
        })
        .sky
        .linear();
    im.map(|x, y| {
        let d = project(v(x + 0.5, y + 0.5)) - source;
        background[y as usize * WIDTH + x as usize] + cosmos::galaxy(d, w.tick as f64 * 0.0045)
    })
}
fn flight(w: &World, im: &mut Image) {
    let cam = Camera::new(&w.c);
    let b = w.c.values[0];
    let gamma = (1. - b * b).sqrt().recip();
    if !w.technical {
        sampled(im, 1, |pix| {
            let p = cam.plane(pix) * 0.5;
            let s = p.length_squared();
            let mu = (1. - s) / (1. + s);
            let z = (mu - b) / (1. - mu * b);
            let tangent = (p.x * cam.right + p.y * cam.down).normalize_or_zero();
            let source = cam.eye * z + tangent * (1. - z * z).max(0.).sqrt();
            let delta = 1. / (gamma * (1. - b * mu));
            cosmos::sphere(
                source.x.atan2(source.z) as f32,
                source.y.clamp(-1., 1.).asin() as f32,
            ) * (delta as f32).clamp(0.15, 2.5)
        })
    }
    for i in 1..16000 {
        let z = noise(i) * 2. - 1.;
        let t = noise(i + 16001) * TAU;
        let d = V::from_angle(t) * (1. - z * z).sqrt();
        let r = d.extend(z);
        let cos = cam.eye.dot(r);
        let delta = gamma * (1. + b * cos);
        let screen =
            v(r.dot(cam.right), r.dot(cam.down)) * 2. / (delta + gamma * (cos + b)).max(0.001);
        let x = cam.screen(screen);
        let color = GOLD.lerp(ICE, (delta as f32 * 0.58).min(1.));
        let f = noise(i + 36000).powi(13) * delta.min(4.);
        if f > 0.014 {
            if w.technical {
                im.light(x, 0.81 + f * 0.18, (color + WHITE * 0.52) * f as f32 * 0.78);
            } else {
                let flux = f * (0.8 + 9. * noise(i + 36000).powi(640));
                im.stellar(x, color.lerp(WHITE, 0.34) * flux as f32);
            }
        }
    }
}
fn strain(w: &World, im: &mut Image) {
    let cam = Camera::new(&w.c);
    let a = &w.c.values;
    let inc = a[2].cos();
    let h = |t: f64| {
        V::from_angle(2. * a[1]).rotate(v(0.5 * (1. + inc * inc) * t.cos(), inc * t.sin())) * a[0]
    };
    let phase = w.tick as f64 * 0.072 * a[3];
    if !w.technical {
        sampled(im, 1, |pix| {
            let q = cam.plane(pix) - v(-0.91, 0.);
            let r = q.length();
            let a = h(phase - 7. * r);
            let strain = q.dot(a.rotate(q * v(1., -1.)));
            let z = (r - 0.58 * strain) * 46. - phase;
            ICE * ((0.008 + 0.04 * (0.5 + 0.5 * z.cos()).powi(4)) * (-2. * r * r).exp()) as f32
        })
    }
    for i in 0..120 {
        let d = V::from_angle(TAU * i as f64 / 120.);
        let u = d + h(phase).rotate(d * v(1., -1.)) * 0.5;
        let q = cam.screen(v(-0.91, 0.) + u * 0.74);
        point(im, q, ICE, 1.35);
        if i == 0 || i == 30 {
            im.beam(cam.screen(v(-0.91, 0.)), q, GOLD)
        }
    }
    for j in 0..2 {
        let pos = |i: f64| {
            cam.screen(v(
                0.16 + i * 0.0028,
                (j as f64 - 0.5) * 0.75 + h(phase - 16. + i / 38.)[j],
            ))
        };
        for i in 0..608 {
            im.line(
                pos(i as f64),
                pos(i as f64 + 1.),
                if j == 0 { GOLD } else { ICE },
            )
        }
    }
}
pub(super) fn render(
    w: &World,
    im: &mut Image,
    detail: usize,
    cache: &mut Option<LensSky>,
) -> String {
    match w.key() {
        "gr-kerr" | "gr-flare" => {
            disk(w, im, detail);
            "Observer at infinity · M = 1"
        }
        "gr-rays" => {
            paths(w, im);
            "Equatorial trajectories · signed angular momentum"
        }
        "gr-lens" => {
            lens(w, im, cache);
            "Image plane · drag the background source"
        }
        "gr-flight" => {
            flight(w, im);
            "Observer sky · Doppler color"
        }
        _ => {
            strain(w, im);
            "Plus · amber     Cross · blue"
        }
    }
    .into()
}

#[test]
fn schwarzschild_capture_boundary() {
    let capture = |b| {
        let mut r = Ray::new(b, 0., 0., 0.);
        for _ in 0..500 {
            if !r.step() {
                return r.u > 0.;
            }
        }
        panic!("unresolved null ray")
    };
    let critical = 27_f64.sqrt();
    assert!(capture(critical - 0.025));
    assert!(!capture(critical + 0.025));
}

#[test]
fn disk_azimuth_is_continuous_across_the_spin_axis() {
    let c = super::catalog()
        .into_iter()
        .find(|l| l.preset.key == "gr-kerr")
        .unwrap()
        .preset;
    let mut count = 0;
    for y in 0..240 {
        let at = |x| Hit::trace(&c, v(x, y as f64));
        let (left, right) = (at(479.99), at(480.01));
        if left.front.r > 0. && right.front.r > 0. {
            let delta = (left.front.phi - right.front.phi).sin().abs();
            assert!(delta < 0.02);
            count += 1
        }
    }
    assert!(count > 10)
}
