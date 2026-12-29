//! Stateful experiments. A tick is independent of display refresh and camera motion.
use super::*;
use glam::{DVec3 as P, dvec3 as p};
use std::collections::VecDeque;
mod astro;
pub(crate) mod cosmos;
pub use cosmos::disk_filaments;
mod coupling;
mod flow;
mod gas;
mod gr;
mod mhd;
mod pulse;
mod qm;
mod space;
#[cfg(test)]
mod tests;
mod wave;
pub(crate) use wave::fft2;

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Object {
    pub kind: String,
    pub pos: P,
    pub yaw: f64,
    pub pitch: f64,
    pub radius: f64,
    pub power: f64,
}
fn object(kind: &str, x: f64, radius: f64, power: f64) -> Object {
    Object {
        kind: kind.into(),
        pos: p(x, 0., 0.),
        yaw: 0.,
        pitch: 0.,
        radius,
        power,
    }
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Config {
    pub key: String,
    pub values: Vec<f64>,
    pub camera: [f64; 6],
    pub objects: Vec<Object>,
    pub material: [f64; 6],
    pub links: Vec<[usize; 2]>,
    pub mode: usize,
    pub follow: bool,
    pub accelerator: Option<line::Line>,
}
#[derive(Serialize)]
pub struct Lab {
    pub group: &'static str,
    pub name: &'static str,
    pub hint: &'static str,
    pub model: &'static str,
    pub tools: &'static [&'static str],
    pub modes: &'static [&'static str],
    pub controls: Vec<Control>,
    pub kinds: &'static [&'static str],
    pub preset: Config,
}
fn slider(name: &'static str, min: f64, max: f64, value: f64) -> Control {
    Control {
        name,
        min,
        max,
        value,
        unit: "",
        step: if max - min > 200. { 1. } else { 0.01 },
    }
}
fn lab(
    group: &'static str,
    key: &str,
    name: &'static str,
    hint: &'static str,
    model: &'static str,
    controls: Vec<Control>,
) -> Lab {
    Lab {
        group,
        name,
        hint,
        model,
        tools: &["Orbit", "Pan"],
        modes: &["Radiance"],
        kinds: &[],
        preset: Config {
            key: key.into(),
            values: controls.iter().map(|c| c.value).collect(),
            camera: [0., 0., 1., 0., 0., 1.],
            objects: vec![],
            material: [1.5, 0.01, 0.03, 0.02, 1., 1.],
            links: vec![],
            mode: 0,
            follow: false,
            accelerator: None,
        },
        controls,
    }
}
pub fn catalog() -> Vec<Lab> {
    let mut out = vec![];
    space::catalog(&mut out);
    astro::catalog(&mut out);
    wave::catalog(&mut out);
    qm::catalog(&mut out);
    gas::catalog(&mut out);
    coupling::catalog(&mut out);
    pulse::catalog(&mut out);
    gr::catalog(&mut out);
    mhd::catalog(&mut out);
    out
}
pub fn valid(c: &Config) -> bool {
    static LABS: std::sync::OnceLock<Vec<Lab>> = std::sync::OnceLock::new();
    let Some(l) = LABS
        .get_or_init(catalog)
        .iter()
        .find(|l| l.preset.key == c.key)
    else {
        return false;
    };
    c.mode < l.modes.len()
        && c.accelerator
            .as_ref()
            .is_none_or(|line| c.key.starts_with("fel-") && line.validate("seeded").is_ok())
        && c.values.len() == l.controls.len()
        && c.values
            .iter()
            .zip(&l.controls)
            .all(|(x, u)| (u.min..=u.max).contains(x))
        && c.camera.iter().all(|x| x.abs() <= 100.)
        && (0.2..=12.).contains(&c.camera[2])
        && c.objects.len() <= 32
        && c.objects.iter().all(|o| {
            l.kinds.contains(&o.kind.as_str())
                && o.pos.length() <= 10.
                && (0.01..=3.).contains(&o.radius)
                && o.power.abs() <= 20.
                && o.yaw.abs() <= 100.
                && o.pitch.abs() <= 100.
        })
        && c.links.len() <= 8
        && c.links.iter().all(|[a, b]| *a < 5 && *b < 5)
        && c.material
            .iter()
            .zip([
                (1., 3.),
                (0., 1.),
                (0., 0.2),
                (0., 0.2),
                (0.1, 10.),
                (0.1, 10.),
            ])
            .all(|(x, (a, b))| (a..=b).contains(x))
}
#[derive(Deserialize)]
pub struct Stroke {
    pub tool: String,
    pub a: V,
    pub b: V,
    pub radius: f64,
    pub strength: f64,
}
#[derive(Deserialize)]
pub struct Request {
    pub config: Config,
    pub reset: bool,
    pub steps: usize,
    pub rewind: usize,
    pub detail: usize,
    pub strokes: Vec<Stroke>,
    #[serde(default)]
    pub technical: bool,
}
#[derive(Serialize)]
pub struct Readout {
    pub tick: usize,
    pub history: usize,
    pub note: String,
    pub config: Config,
}
#[derive(Default)]
pub struct Session {
    cache: RenderCache,
    current: Option<World>,
    history: VecDeque<World>,
}
#[derive(Default)]
struct RenderCache {
    disk: gr::Cache,
    pulse: Option<pulse::Propagation>,
    fel: Option<coupling::Source>,
}
impl Session {
    pub fn save(&self) -> Result<String, String> {
        ron::to_string(self.current.as_ref().ok_or("No world")?).map_err(|e| e.to_string())
    }
    pub fn load(&mut self, data: &str) -> Result<Config, String> {
        if data.len() > 16_000_000 {
            return Err("File too large".into());
        }
        let mut w: World = ron::from_str(data).map_err(|e| e.to_string())?;
        if w.key().starts_with("wave-") {
            wave::upgrade_mask(&mut w.mask);
        }
        if !w.valid() {
            return Err("Invalid world snapshot".into());
        }
        let config = w.c.clone();
        self.current = Some(w);
        self.history.clear();
        Ok(config)
    }
    /// Advance exactly once. Only the projection of the Kerr disk is delegated
    /// to Metal. History, time and validation stay on the same path.
    pub fn disk_frame(&mut self, r: Request) -> Option<Readout> {
        if !matches!(r.config.key.as_str(), "gr-kerr" | "gr-flare") {
            return None;
        }
        self.advance(r)?;
        let w = self.current.as_ref()?;
        Some(Readout {
            tick: w.tick,
            history: self.history.len(),
            note: gr::NOTE.into(),
            config: w.c.clone(),
        })
    }
    fn advance(&mut self, r: Request) -> Option<()> {
        if !valid(&r.config)
            || r.steps > 16
            || r.strokes.len() > 512
            || r.strokes.iter().any(|s| {
                s.a.abs().max_element() > 3.
                    || s.b.abs().max_element() > 3.
                    || !(0.001..=1.).contains(&s.radius)
                    || !s.strength.is_finite()
                    || !s.a.is_finite()
                    || !s.b.is_finite()
                    || s.strength.abs() > 10.
            })
        {
            return None;
        }
        if r.reset
            || self
                .current
                .as_ref()
                .is_none_or(|w| w.c.key != r.config.key)
        {
            self.current = Some(World::new(r.config.clone()));
            self.history.clear()
        }
        let w = self.current.as_mut()?;
        if r.rewind > 0 {
            for _ in 0..r.rewind.min(self.history.len()) {
                *w = self.history.pop_back()?
            }
        } else {
            if r.steps > 0 || !r.strokes.is_empty() || w.c != r.config {
                if self.history.len() >= 64 {
                    self.history.pop_front();
                }
                self.history.push_back(w.clone());
            }
            w.c = r.config;
            for s in &r.strokes {
                w.paint(s)
            }
            for _ in 0..r.steps {
                w.advance()
            }
        }
        w.technical = r.technical;
        Some(())
    }
    pub fn frame(&mut self, r: Request) -> Option<(Readout, Image)> {
        let detail = r.detail.min(2);
        self.advance(r)?;
        let w = self.current.as_ref()?;
        let mut im = Image::new();
        let note = w.render_cached(&mut im, detail, &mut self.cache);
        Some((
            Readout {
                tick: w.tick,
                history: self.history.len(),
                note,
                config: w.c.clone(),
            },
            im,
        ))
    }
}
#[derive(Clone, Serialize, Deserialize)]
struct World {
    #[serde(skip)]
    technical: bool,
    c: Config,
    tick: usize,
    bodies: Vec<astro::Body>,
    mask: Vec<V>,
    qm: qm::State,

    grid: Vec<Cell>,
}
impl World {
    fn key(&self) -> &str {
        &self.c.key
    }
    fn cells(&self) -> usize {
        match self.key().split('-').next() {
            Some("gas" | "mhd" | "studio" | "fold" | "nebula") => N,
            _ => 0,
        }
    }
    fn new(c: Config) -> Self {
        let mut w = Self {
            c,
            tick: 0,
            technical: false,
            bodies: vec![],
            mask: vec![],
            qm: Default::default(),

            grid: vec![],
        };
        if w.key().starts_with("wave-") {
            w.mask = vec![V::ZERO; wave::COUNT]
        }
        w.grid.resize(w.cells(), Cell::default());
        flow::init(&mut w);
        gas::init(&mut w);
        mhd::init(&mut w);
        qm::init(&mut w);

        astro::init(&mut w);
        w
    }
    fn valid(&self) -> bool {
        valid(&self.c)
            && self.tick < 1_000_000_000
            && self.bodies.len() <= 9700
            && self.bodies.iter().all(astro::Body::valid)
            && self.mask.len()
                == if self.key().starts_with("wave-") {
                    wave::COUNT
                } else {
                    0
                }
            && self.mask.iter().all(|z| z.length() < 10.)
            && self.qm.valid(&self.c)
            && self.grid.len() == self.cells()
            && (self.key() != "gas-shock"
                || self.grid.iter().all(|c| c.heat > 0. && c.density > 0.))
            && self.grid.iter().all(Cell::valid)
    }
    fn paint(&mut self, s: &Stroke) {
        if self.key().starts_with("astro-") {
            astro::launch(self, s);
            return;
        }
        if self.key().starts_with("wave-") {
            wave::paint(self, s);
            return;
        }
        if self.key().starts_with("qm-") {
            qm::paint(self, s);
            return;
        }
        flow::paint(self, s)
    }
    fn advance(&mut self) {
        match self.key().split('-').next().unwrap_or_default() {
            "astro" => astro::step(self),
            "qm" => qm::step(self),
            "mhd" => mhd::step(self),
            "gr" => (),
            "pulse" => (),
            "wave" | "fel" => (),
            "gas" => {
                gas::step(self);
                coupling::step(self)
            }
            _ if !self.grid.is_empty() => flow::step(self),
            _ => (),
        }
        self.tick += 1;
    }
    #[cfg(test)]
    fn render(&self, im: &mut Image, detail: usize) -> String {
        self.render_cached(im, detail, &mut RenderCache::default())
    }
    fn render_cached(&self, im: &mut Image, detail: usize, cache: &mut RenderCache) -> String {
        if matches!(self.key(), "gr-kerr" | "gr-flare") {
            return cache.disk.render(self, im, detail);
        }
        if self.key().starts_with("astro-") {
            return astro::render(self, im);
        }
        if self.key().starts_with("wave-") {
            return wave::render(self, im);
        }
        if self.key().starts_with("qm-") {
            return qm::render(self, im, detail);
        }
        if self.key().starts_with("gas-") {
            return coupling::render(self, im);
        }
        if self.key().starts_with("fel-") {
            return coupling::beamline(self, im, &mut cache.fel);
        }
        if self.key().starts_with("pulse-") {
            return pulse::render(self, im, detail, &mut cache.pulse);
        }
        if self.key().starts_with("gr-") {
            return gr::render(self, im, detail);
        }
        if self.key().starts_with("mhd-") {
            return mhd::render(self, im, detail);
        }
        space::render(self, im, detail)
    }
}
const CENTER: V = V::new(480., 240.);
#[derive(Clone, Copy)]
struct Camera {
    right: P,
    down: P,
    eye: P,
    origin: V,
    zoom: f64,
}
impl Camera {
    fn new(c: &Config) -> Self {
        let [a, b, z, x, y, _] = c.camera;
        let right = p(a.cos(), 0., a.sin());
        let down = p(-a.sin() * b.sin(), b.cos(), a.cos() * b.sin());
        Self {
            right,
            down,
            eye: right.cross(down),
            origin: CENTER + 240. * v(x, y),
            zoom: 240. * z,
        }
    }
    fn project(&self, q: P) -> V {
        self.origin + self.zoom * v(q.dot(self.right), q.dot(self.down))
    }
    fn plane(&self, q: V) -> V {
        (q - self.origin) / self.zoom
    }
    fn screen(&self, q: V) -> V {
        self.origin + q * self.zoom
    }
    fn unproject(&self, q: V) -> P {
        let d = self.plane(q);
        self.right * d.x + self.down * d.y
    }
}
fn noise(i: usize) -> f64 {
    let mut z = (i as u64).wrapping_mul(0x9e3779b97f4a7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    (z ^ (z >> 31)) as f64 / u64::MAX as f64
}
fn point(im: &mut Image, q: V, c: Color, r: f64) {
    im.light(q, r * 4., c * 0.045);
    im.light(q, r * 1.7, c * 0.32);
    im.light(q, r, c * 1.8 + WHITE * 0.6)
}
pub(crate) fn sampled(im: &mut Image, scale: usize, f: impl Fn(V) -> Color + Sync) {
    if scale == 1 {
        im.map(|x, y| f(v(x + 0.5, y + 0.5)));
        return;
    }
    let (nx, ny) = (WIDTH / scale, HEIGHT / scale);
    let mut pixels = vec![Color::ZERO; nx * ny];
    std::thread::scope(|scope| {
        for (row, chunk) in pixels.chunks_mut(nx * ny.div_ceil(6)).enumerate() {
            let f = &f;
            scope.spawn(move || {
                for (i, pixel) in chunk.iter_mut().enumerate() {
                    let y = row * ny.div_ceil(6) + i / nx;
                    *pixel = f((v((i % nx) as f64, y as f64) + V::splat(0.5)) * scale as f64);
                }
            });
        }
    });
    im.map(|x, y| {
        let q = ((v(x, y) + V::splat(0.5)) / scale as f64 - V::splat(0.5))
            .clamp(V::ZERO, v(nx as f64 - 1.001, ny as f64 - 1.001));
        let k = q.x as usize + nx * q.y as usize;
        let row = |i: usize| pixels[i].lerp(pixels[i + 1], q.x.fract() as f32);
        row(k).lerp(row(k + nx), q.y.fract() as f32)
    })
}
use flow::{Cell, N};
