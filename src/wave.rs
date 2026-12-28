//! Shared display and exposure state. Only the detector and graph use physical
//! coordinates. The animated wavefronts magnify the wavelength and mask.
use optics::*;
use rand::{Rng, SeedableRng, rngs::SmallRng};
use std::f32::consts::TAU;
use waveoptics::{DoubleSlit, Profile, visibility};

pub const WIDTH: usize = 768;
pub const HEIGHT: usize = 288;
pub const BINS: usize = WIDTH / 4;
type Pixel = [u8; 4];
const BLACK: Pixel = [7, 12, 21, 255];

pub struct Display {
    pub setup: DoubleSlit,
    pub profile: Profile,
    pub curve: Vec<f64>,
    pub histogram: [u64; BINS],
    pub count: u64,
    pub pixels: Vec<Pixel>,
    rng: SmallRng,
    remainder: f64,
    palette: [Pixel; 256],
    field: Vec<Front>,
}

// Precompute spatial amplitude and phase. Animation then needs only a
// one-dimensional phase lookup and a palette lookup per pixel.
#[derive(Clone, Copy, Default)]
struct Front {
    base: u8,
    amplitude: u8,
    phase: u8,
    independent: [(u8, u8); 2],
}

fn palette(nm: f64) -> [Pixel; 256] {
    let stops = [
        (400., [142., 74., 255.]),
        (445., [60., 109., 255.]),
        (485., [15., 211., 255.]),
        (510., [30., 255., 157.]),
        (535., [108., 255., 88.]),
        (575., [255., 245., 62.]),
        (600., [255., 157., 39.]),
        (635., [255., 61., 46.]),
        (701., [255., 36., 78.]),
    ];
    let pair = stops.windows(2).find(|w| nm <= w[1].0).unwrap();
    let [(a, c), (b, d)] = [pair[0], pair[1]];
    let t = ((nm - a) / (b - a)).clamp(0., 1.);
    std::array::from_fn(|i| {
        let l = i as f64 / 255.;
        let mut p = BLACK;
        for j in 0..3 {
            let color = c[j] * (1. - t) + d[j] * t;
            p[j] = (p[j] as f64 + l * color + 66. * l.powi(6)) as u8;
        }
        p
    })
}

impl Display {
    pub fn new(bench: &Bench) -> Result<Self, String> {
        let setup = DoubleSlit::from_bench(bench)?;
        let profile = setup.measure(WIDTH);
        let peak = profile.powers().iter().map(|p| p.0).fold(0., f64::max);
        let curve = profile.powers().iter().map(|p| p.0 / peak).collect();
        Ok(Self {
            setup,
            profile,
            curve,
            histogram: [0; BINS],
            count: 0,
            rng: SmallRng::from_os_rng(),
            remainder: 0.,
            pixels: vec![BLACK; WIDTH * HEIGHT],
            palette: palette(setup.wavelength.0 * 1e9),
            field: Vec::new(),
        })
    }

    pub fn clear(&mut self) {
        self.pixels.fill(BLACK);
        self.histogram.fill(0);
        self.count = 0;
        self.remainder = 0.;
    }

    pub fn expose(&mut self, events: f64) {
        self.remainder += events.clamp(0., 10000.);
        let n = self.remainder.floor() as usize;
        self.remainder -= n as f64;
        for _ in 0..n {
            let Some(x) = self.profile.sample(self.rng.random()) else {
                continue;
            };
            self.histogram[x / 4] += 1;
            self.count += 1;
            // Only x is resolved by this one-dimensional experiment.
            let y = self.rng.random_range(1..HEIGHT - 1);
            let center = y * WIDTH + x;
            for dy in -1isize..=1 {
                for dx in -1isize..=1 {
                    if !(0..WIDTH as isize).contains(&(x as isize + dx)) {
                        continue;
                    }
                    let i = center.wrapping_add_signed(dy * WIDTH as isize + dx);
                    let flux = match dx.abs() + dy.abs() {
                        0 => 255,
                        1 => 105,
                        _ => 42,
                    };
                    for (c, &base) in BLACK[..3].iter().enumerate() {
                        self.pixels[i][c] =
                            self.pixels[i][c].saturating_add(self.palette[flux][c] - base);
                    }
                }
            }
        }
    }

    pub fn animate(&mut self, time: f64) {
        if self.field.is_empty() {
            self.field = fronts(self.setup);
        }
        let shift = (time * 1.15).rem_euclid(1.) as f32;
        let lut: [u16; 256] = std::array::from_fn(|i| {
            let wave = (TAU * (i as f32 / 256. - shift)).cos() * 0.5 + 0.5;
            (255. * wave.powi(4)) as u16
        });
        for (pixel, f) in self.pixels.iter_mut().zip(&self.field) {
            if f.base == 255 {
                *pixel = [f.amplitude, f.amplitude + 8, f.amplitude + 20, 255];
            } else {
                let pulse = |phase: u8, amplitude: u8| {
                    ((lut[phase as usize] * amplitude as u16) >> 8) as usize
                };
                let mut level = f.base as usize + pulse(f.phase, f.amplitude);
                for &(phase, amplitude) in &f.independent {
                    if amplitude > 0 {
                        level += pulse(phase, amplitude);
                    }
                }
                *pixel = self.palette[level.min(255)];
            }
        }
    }
}

// Shared magnification and path weights for the CPU and native wave display.
pub(crate) fn schematic(a: DoubleSlit) -> [f32; 7] {
    let gap = a.mask.spacing.0 as f32 * 1.2e6;
    let half = gap / 2.;
    let radius = a.mask.width.0 as f32 * 0.48e6;
    let period = a.wavelength.0 as f32 * 32e6;
    let overlap = if a.mask.open == OpenSlits::Both {
        visibility(a.mask.distinguishability) as f32
    } else {
        1.
    };
    let open_l = a.mask.open != OpenSlits::Right;
    let open_r = a.mask.open != OpenSlits::Left;
    let brightness = ((a.incident_density as f32).powf(0.23)).clamp(0.2, 1.8);
    [
        half,
        radius,
        period,
        overlap,
        u8::from(open_l) as f32,
        u8::from(open_r) as f32,
        brightness,
    ]
}
fn fronts(a: DoubleSlit) -> Vec<Front> {
    let mut field = vec![Front::default(); WIDTH * HEIGHT];
    let [
        half,
        radius,
        period,
        overlap,
        left_open,
        right_open,
        brightness,
    ] = schematic(a);
    let (open_l, open_r) = (left_open != 0., right_open != 0.);
    for (i, f) in field.iter_mut().enumerate() {
        let x = (i % WIDTH) as f32 + 0.5 - WIDTH as f32 / 2.;
        let y = (i / WIDTH) as f32 - 57.;
        let hole = ((x + half).abs() < radius && open_l) || ((x - half).abs() < radius && open_r);
        if y.abs() <= 4. && !hole {
            *f = Front {
                base: 255,
                amplitude: if y == -4. {
                    178
                } else if y == 4. {
                    46
                } else {
                    (100. - y * 9.) as u8
                },
                ..Front::default()
            };
            continue;
        }
        let quantize = |phase: f32| (phase.rem_euclid(1.) * 256.) as u8;
        let (level, phase) = if y <= 4. {
            let edge = ((200. - x.abs()) / 80.).clamp(0., 1.);
            (edge * 0.78, y / period)
        } else {
            // Magnified Huygens wavelets. Blend independent path intensities
            // when markers differ. No quantitative readings use this sketch.
            let left = (x + half).hypot(y);
            let right = (x - half).hypot(y);
            let envelope = |r: f32| (y / r).powf(0.55) * (0.58 + 0.42 / (1. + r * 0.015));
            let l = if open_l { envelope(left) } else { 0. };
            let r = if open_r { envelope(right) } else { 0. };
            let diff = (left - right) * TAU / period;
            let (s, c) = diff.sin_cos();
            let sum = (l * l + r * r + 2. * l * r * c).max(0.).sqrt();
            let phase = right / period + (l * s).atan2(r + l * c) / TAU;
            // Unmarked light adds as a field. Fully marked paths cross
            // independently. A closed slit contributes to neither term.
            let independent = (1. - overlap) * brightness;
            f.independent = [
                (quantize(left / period), (l * independent * 150.) as u8),
                (quantize(right / period), (r * independent * 150.) as u8),
            ];
            f.base = (independent * (l + r) * 41.) as u8;
            (sum * overlap, phase)
        };
        let strength = level * brightness;
        f.base = f.base.saturating_add((strength * 47.) as u8).min(220);
        f.amplitude = (strength * 185.) as u8;
        f.phase = quantize(phase);
    }
    field
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exposure_accumulates_resets_and_matches_theory() {
        let mut d =
            Display::new(&Bench::read(include_str!("../experiments/double-slit.ron")).unwrap())
                .unwrap();
        d.rng = SmallRng::seed_from_u64(123);
        d.expose(0.5);
        d.expose(0.5);
        assert_eq!(d.count, 1);
        for _ in 0..10 {
            d.expose(10000.);
        }
        assert_eq!(d.histogram.iter().sum::<u64>(), 100001);
        let total = d.profile.detected().0;
        let error: f64 = d
            .histogram
            .iter()
            .zip(d.profile.powers().chunks_exact(4))
            .map(|(&n, bin)| {
                (n as f64 / d.count as f64 - bin.iter().map(|p| p.0).sum::<f64>() / total).abs()
            })
            .sum();
        assert!(error < 0.05);
        d.clear();
        assert_eq!(d.count, 0);
        assert!(d.pixels.iter().all(|&p| p == BLACK));
        d.animate(0.);
        let start = d.pixels.clone();
        d.animate(0.25);
        assert_ne!(start, d.pixels);
    }
}
