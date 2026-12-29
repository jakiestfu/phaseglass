use super::*;
use glam::{Vec3, vec3};
pub const WIDTH: usize = 960;
pub const HEIGHT: usize = 480;
pub type Color = Vec3;
pub const ICE: Color = vec3(0.12, 0.68, 1.);
pub const GOLD: Color = vec3(1., 0.38, 0.055);
pub const WHITE: Color = Vec3::ONE;
pub const RED: Color = vec3(1., 0.06, 0.025);
pub fn hue(t: f64) -> Color {
    let x = (t.rem_euclid(1.) * 6.) as f32;
    ((vec3(x, x + 4., x + 2.) % 6. - 3.).abs() - 1.).clamp(Vec3::ZERO, WHITE)
}
pub fn spectrum(nm: f64) -> Color {
    let points = [
        (400., 0.76),
        (460., 0.65),
        (490., 0.5),
        (530., 0.33),
        (580., 0.15),
        (630., 0.018),
        (700., 0.),
    ];
    for ab in points.windows(2) {
        let [(a, x), (b, y)] = [ab[0], ab[1]];
        if nm <= b {
            return hue(x + (y - x) * (nm - a) / (b - a));
        }
    }
    RED
}
// Keep line geometry independent of field sampling. xyxy endpoints followed by
// linear RGB and footprint radius (positive for stars, negative for Gaussian
// beam samples, zero for lines). The native renderer consumes two float4s.
type Stroke = [f32; 8];
pub struct Image {
    pixels: Vec<Color>,
    strokes: Vec<Stroke>,
    composite: std::sync::OnceLock<Vec<Color>>,
}
fn gaussian(pixels: &mut [Color], p: V, r: f64, c: Color) {
    let r = r.max(0.8);
    let d = (r * 3.).ceil() as i32;

    for y in (p.y as i32 - d).max(0)..=(p.y as i32 + d).min(HEIGHT as i32 - 1) {
        for x in (p.x as i32 - d).max(0)..=(p.x as i32 + d).min(WIDTH as i32 - 1) {
            let u = (v(x as f64, y as f64) - p).length_squared() / (r * r);
            if u < 9. {
                let t = ((9. - u) * 0.25).min(1.) as f32;
                pixels[y as usize * WIDTH + x as usize] +=
                    c * ((-u as f32).exp() * t * t * (3. - 2. * t));
            }
        }
    }
}

fn rasterize(pixels: &mut [Color], strokes: &[Stroke]) {
    // Integrate the kernel along each segment. Consecutive collinear pieces
    // therefore have the same brightness as a single long stroke.
    fn ramp(x: f32) -> f32 {
        let u = (0.5 + x / 2.64).clamp(0., 1.);
        u * u * (3. - 2. * u)
    }
    for &[ax, ay, bx, by, r, g, b, radius] in strokes {
        if radius < 0. {
            gaussian(
                pixels,
                v(ax as f64, ay as f64),
                -radius as f64,
                vec3(r, g, b),
            );
            continue;
        }
        if radius > 0. {
            let size = radius.ceil() as i32;
            for y in (ay as i32 - size).max(0)..=(ay as i32 + size).min(HEIGHT as i32 - 1) {
                for x in (ax as i32 - size).max(0)..=(ax as i32 + size).min(WIDTH as i32 - 1) {
                    let dx = x as f32 - ax;
                    let dy = y as f32 - ay;
                    let d2 = dx * dx + dy * dy;
                    let mut flux = 1.2 * (-2.5 * d2).exp() + 0.04 / (1. + d2);
                    if radius > 2. {
                        let distance = dx.abs().min((0.5 * dx.abs() - 0.8660254 * dy.abs()).abs());
                        flux += 0.095 * (-4. * distance * distance).exp() / (1. + 0.16 * d2);
                    }
                    let taper = (2. - 2. * d2 / (radius * radius)).clamp(0., 1.);
                    pixels[y as usize * WIDTH + x as usize] += vec3(r, g, b) * (flux * taper);
                }
            }
            continue;
        }
        let a = glam::vec2(ax, ay);
        let delta = glam::vec2(bx, by) - a;
        let length = delta.length();
        let dir = delta / length;
        let mut plot = |x: i32, y: i32| {
            if !(0..WIDTH as i32).contains(&x) || !(0..HEIGHT as i32).contains(&y) {
                return;
            }
            let d = glam::vec2(x as f32, y as f32) - a;
            let t = d.dot(dir);
            let w = (ramp(t) - ramp(t - length)) * 0.68 * (-1.46 * dir.perp_dot(d).powi(2)).exp();
            pixels[y as usize * WIDTH + x as usize] += vec3(r, g, b) * w;
        };
        if delta.x.abs() >= delta.y.abs() {
            for x in ((ax.min(bx) - 2.).floor() as i32).max(0)
                ..=((ax.max(bx) + 2.) as i32).min(WIDTH as i32 - 1)
            {
                let cy = (ay + (x as f32 - ax) * (delta.y / delta.x)).round() as i32;
                for y in cy.saturating_sub(3)..=cy.saturating_add(3) {
                    plot(x, y)
                }
            }
        } else {
            for y in ((ay.min(by) - 2.).floor() as i32).max(0)
                ..=((ay.max(by) + 2.) as i32).min(HEIGHT as i32 - 1)
            {
                let cx = (ax + (y as f32 - ay) * (delta.x / delta.y)).round() as i32;
                for x in cx.saturating_sub(3)..=cx.saturating_add(3) {
                    plot(x, y)
                }
            }
        }
    }
}
// One writer per scanline. Overlapping study sweeps can otherwise start
// dozens of short-lived OS threads for each frame.
pub(crate) fn parallel_rows(
    pixels: &mut [Color],
    width: usize,
    work: impl Fn(usize, &mut [Color]) + Sync,
) {
    assert!(width > 0 && pixels.len().is_multiple_of(width));
    let paint = |first: usize, strip: &mut [Color]| {
        for (row, line) in strip.chunks_exact_mut(width).enumerate() {
            work(first + row, line);
        }
    };
    let height = pixels.len() / width;
    #[cfg(target_os = "macos")]
    {
        use dispatch::{Queue, QueuePriority};
        use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
        // Dispatch synchronously on the shared worker pool. Smaller strips
        // balance bright, expensive regions against empty parts of the field.
        let rows = height.div_ceil(32).max(1);
        let mut strips: Vec<_> = pixels.chunks_mut(width * rows).enumerate().collect();
        let failure = std::sync::Mutex::new(None);
        Queue::global(QueuePriority::High).for_each(&mut strips, |(block, strip)| {
            // Never unwind across the dispatch callback's C boundary.
            if let Err(payload) = catch_unwind(AssertUnwindSafe(|| paint(*block * rows, strip))) {
                *failure.lock().unwrap() = Some(payload);
            }
        });
        if let Some(payload) = failure.into_inner().unwrap() {
            resume_unwind(payload);
        }
    }
    #[cfg(not(target_os = "macos"))]
    std::thread::scope(|scope| {
        let rows = height.div_ceil(8).max(1);
        for (block, strip) in pixels.chunks_mut(width * rows).enumerate() {
            let paint = &paint;
            scope.spawn(move || paint(block * rows, strip));
        }
    });
}

impl Default for Image {
    fn default() -> Self {
        Self::new()
    }
}
impl Image {
    pub fn new() -> Self {
        Self {
            pixels: vec![Vec3::ZERO; WIDTH * HEIGHT],
            strokes: vec![],
            composite: Default::default(),
        }
    }
    pub fn add(&mut self, x: i32, y: i32, c: Color) {
        if (0..WIDTH as i32).contains(&x) && (0..HEIGHT as i32).contains(&y) {
            self.composite.take();
            self.pixels[y as usize * WIDTH + x as usize] += c;
        }
    }
    pub(crate) fn panel(&mut self, source: &Image, x: usize, y: usize, side: usize, crop: usize) {
        self.composite.take();
        rasterize(&mut self.pixels, &self.strokes);
        self.strokes.clear();
        let data = source.linear();
        let scale = 2. * crop as f32 / side as f32;
        for j in 0..side {
            for i in 0..side {
                let uv = (glam::vec2(i as f32, j as f32) + 0.5) * scale - 0.5;
                let px = (uv.x + (480 - crop) as f32).clamp(0., WIDTH as f32 - 1.001);
                let py = (uv.y + (240 - crop) as f32).clamp(0., HEIGHT as f32 - 1.001);
                let k = py as usize * WIDTH + px as usize;
                let row = |i: usize| data[i].lerp(data[i + 1], px.fract());
                self.pixels[(y + j) * WIDTH + x + i] = row(k).lerp(row(k + WIDTH), py.fract());
            }
        }
    }
    pub fn map(&mut self, f: impl Fn(f64, f64) -> Color + Sync) {
        self.composite.take();
        parallel_rows(&mut self.pixels, WIDTH, |y, line| {
            for (x, p) in line.iter_mut().enumerate() {
                *p += f(x as f64, y as f64);
            }
        });
    }
    pub fn light(&mut self, p: V, r: f64, c: Color) {
        self.composite.take();
        gaussian(&mut self.pixels, p, r, c);
    }
    // Unresolved luminous sources stay subpixel until the final raster pass.
    pub(crate) fn stellar(&mut self, p: V, c: Color) {
        let radius = (c.max_element() * 1.8 - 4.).clamp(2., 24.);
        if !p.is_finite()
            || p.x < -24.
            || p.x > WIDTH as f64 + 24.
            || p.y < -24.
            || p.y > HEIGHT as f64 + 24.
        {
            return;
        }
        self.composite.take();
        self.strokes
            .push([p.x as f32, p.y as f32, 0., 0., c.x, c.y, c.z, radius]);
    }
    pub fn line(&mut self, a: V, b: V, c: Color) {
        let a = a.as_vec2();
        let b = b.as_vec2();
        if a.distance_squared(b) < 1e-10 || !a.is_finite() || !b.is_finite() {
            return;
        }
        self.composite.take();
        self.strokes.push([a.x, a.y, b.x, b.y, c.x, c.y, c.z, 0.]);
    }
    pub fn beam(&mut self, a: V, b: V, c: Color) {
        self.line(a, b, c * 2.);
        // Retain every original sample and let the GPU integrate the same
        // tapered Gaussian in linear light directly at drawable resolution.
        self.composite.take();
        let mut glow = |p: V, r: f32, color: Color| {
            if p.is_finite() {
                self.strokes.push([
                    p.x as f32, p.y as f32, 0., 0., color.x, color.y, color.z, -r,
                ]);
            }
        };
        let n = ((b - a).length() / 3.).ceil().clamp(1., 1000.) as usize;
        for i in 0..=n {
            glow(a.lerp(b, i as f64 / n as f64), 5., c * 0.085);
        }
        glow(b, 10., c * 0.28);
    }
    pub fn linear(&self) -> &[Color] {
        if self.strokes.is_empty() {
            return &self.pixels;
        }
        self.composite.get_or_init(|| {
            let mut rgb = self.pixels.clone();
            rasterize(&mut rgb, &self.strokes);
            rgb
        })
    }
    pub fn layers(&self) -> (&[Color], &[[f32; 8]]) {
        (&self.pixels, &self.strokes)
    }
    pub(crate) fn arrow(&mut self, p: V, delta: V, c: Color) {
        let u = delta.normalize_or_zero();
        self.line(p, p + delta, c);
        for sign in [-1., 1.] {
            self.line(p + delta, p + delta - u * 4. + u.perp() * sign * 2., c);
        }
    }
    pub fn finish(&self) -> Vec<u8> {
        self.display(false)
    }
    pub fn display(&self, luminous: bool) -> Vec<u8> {
        let mut pixels = Vec::with_capacity(WIDTH * HEIGHT * 4);
        let rgb = self.linear();
        let glow = luminous.then(|| {
            let half = reduce(rgb, WIDTH);
            let near = reduce(&half, WIDTH / 2);
            let far = reduce(&reduce(&near, WIDTH / 4), WIDTH / 8);
            (near, far)
        });
        for (i, &pixel) in rgb.iter().enumerate() {
            let mut c = pixel;
            if let Some((near, far)) = &glow {
                let x = (i % WIDTH) as f32 + 0.5;
                let y = (i / WIDTH) as f32 + 0.5;
                c += filtered(near, WIDTH / 4, x * 0.25, y * 0.25) * 0.16
                    + filtered(far, WIDTH / 16, x / 16., y / 16.) * 0.085;
            }
            let p = c.max_element();
            if p < 0.00001 {
                pixels.extend_from_slice(&[6, 8, 12, 255]);
                continue;
            }
            let tint = (c / p).lerp(WHITE, ((p - 1.25) * 0.14).clamp(0., 0.92));
            let rgb = (tint * (p / (p + 0.37))).sqrt_vec() * 249. + vec3(6., 8., 12.);
            pixels.extend_from_slice(&[rgb.x as u8, rgb.y as u8, rgb.z as u8, 255]);
        }
        pixels
    }
}
// Separable eight-tap binomial filter matching the Metal bloom pyramid.
fn reduce(rgb: &[Color], width: usize) -> Vec<Color> {
    let height = rgb.len() / width;
    let weights = [1., 7., 21., 35., 35., 21., 7., 1.];
    let sample = |p: &[Color], base: usize, stride: usize, i: usize, limit: usize| {
        let mut sum = Color::ZERO;
        for (offset, weight) in weights.iter().enumerate() {
            let j = (2 * i + offset).saturating_sub(3).min(limit - 1);
            sum += p[base + stride * j] * (*weight / 128.);
        }
        sum
    };
    let w = width / 2;
    let tmp: Vec<_> = (0..w * height)
        .map(|i| sample(rgb, (i / w) * width, 1, i % w, width))
        .collect();
    (0..w * (height / 2))
        .map(|i| sample(&tmp, i % w, w, i / w, height))
        .collect()
}
fn filtered(data: &[Color], w: usize, x: f32, y: f32) -> Color {
    let x = (x - 0.5).clamp(0., w as f32 - 1.001);
    let y = (y - 0.5).clamp(0., (data.len() / w) as f32 - 1.001);
    let k = y as usize * w + x as usize;
    let row = |i: usize| data[i].lerp(data[i + 1], x.fract());
    row(k).lerp(row(k + w), y.fract())
}
trait SqrtVec {
    fn sqrt_vec(self) -> Self;
}
impl SqrtVec for Vec3 {
    fn sqrt_vec(self) -> Self {
        vec3(self.x.sqrt(), self.y.sqrt(), self.z.sqrt())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parallel_rows_visit_every_pixel_once_including_partial_strips() {
        let mut pixels = vec![Color::ZERO; 37 * 51];
        parallel_rows(&mut pixels, 37, |y, row| {
            for (x, pixel) in row.iter_mut().enumerate() {
                *pixel += vec3(x as f32, y as f32, 1.);
            }
        });
        for (i, pixel) in pixels.into_iter().enumerate() {
            assert_eq!(pixel, vec3((i % 37) as f32, (i / 37) as f32, 1.));
        }
    }
    #[test]
    #[should_panic]
    fn parallel_rows_return_worker_panics_to_caller() {
        parallel_rows(&mut [Color::ZERO; 64], 1, |y, _| assert_ne!(y, 18));
    }
    #[test]
    fn contiguous_fractional_strokes_have_no_bright_joints() {
        let mut a = Image::new();
        let mut b = Image::new();
        let p = v(5., 22.4);
        let q = v(90., 35.5);
        a.line(p, q, ICE);
        for i in 0..85 {
            b.line(
                p.lerp(q, i as f64 / 85.),
                p.lerp(q, (i + 1) as f64 / 85.),
                ICE,
            );
        }
        let error = a
            .linear()
            .iter()
            .zip(b.linear())
            .map(|(a, b)| a.distance(*b))
            .fold(0., f32::max);
        assert!(error < 0.002, "{error}");
        let last = a.linear()[0];
        a.add(0, 0, WHITE);
        assert_ne!(last, a.linear()[0]);
    }
    #[test]
    fn bloom_respects_symmetry_and_leaves_source_untouched() {
        let mut a = Image::new();
        a.light(v(479.5, 239.5), 2., WHITE);
        let normal = a.finish();
        let glow = a.display(true);
        let at = |x, y| glow[4 * (y * WIDTH + x)];
        for i in 0..36usize {
            assert_eq!(at(480 + i, 240), at(479 - i, 240));
            assert_eq!(at(480 + i, 240), at(480, 240 + i));
        }
        assert!(at(490, 240) > normal[4 * (240 * WIDTH + 490)]);
        assert_eq!(normal, a.finish());
    }
}
