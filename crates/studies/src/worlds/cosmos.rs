//! Display-only stellar populations, emission and interstellar dust.
//! These do not enter orbit integration, lens mapping or power estimates.
use super::*;
use glam::{Vec2, vec2, vec3};
use std::sync::OnceLock;
const COOL: Color = Color::new(0.26, 0.53, 1.);
const EMBER: Color = Color::new(1., 0.107, 0.018);
fn hash(x: i32, y: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9e3779b9) ^ (y as u32).wrapping_mul(0x85ebca6b);
    h = (h ^ (h >> 16)).wrapping_mul(0x7feb352d);
    h = (h ^ (h >> 15)).wrapping_mul(0x846ca68b);
    h ^ (h >> 16)
}
fn grain(p: Vec2, period: i32) -> f32 {
    let i = p.floor().as_ivec2();
    let f = p - p.floor();
    let s = f * f * (Vec2::splat(3.) - 2. * f);
    let row = |y| {
        let a = hash(i.x & (period - 1), y) as f32;
        let b = hash(i.x.wrapping_add(1) & (period - 1), y) as f32;
        a + (b - a) * s.x
    };
    let a = row(i.y);
    (a + (row(i.y.wrapping_add(1)) - a) * s.y) * (2. / u32::MAX as f32) - 1.
}
pub(crate) fn cloud(p: Vec2) -> f32 {
    grain(p, 65536) * 0.64
        + grain(p * 2.13, 65536) * 0.33
        + grain(p * 4.41, 65536) * 0.19
        + grain(p * 9.3, 65536) * 0.11
}
// Continuous azimuth, nonperiodic radius. The warp is periodic as well.
const W: usize = 1024;
const H: usize = 512;
/// Periodic texture shared by the reference and native accretion disk shaders.
pub fn disk_filaments() -> &'static [f32] {
    static FIELD: OnceLock<Vec<f32>> = OnceLock::new();
    FIELD.get_or_init(|| {
        (0..H * W)
            .map(|i| {
                let uv = vec2((i % W) as f32 / W as f32, (i / W) as f32 / H as f32);
                let fold = grain(uv * vec2(8., 13.), 8) + 0.29 * grain(uv * vec2(16., 28.), 16);
                let q = uv + vec2(fold * 0.015, fold * 0.023);
                let mut sum = 0.;
                for (n, f, w) in [
                    (4, 13., 0.51),
                    (8, 42., 0.41),
                    (16, 90., 0.32),
                    (32, 155., 0.24),
                    (64, 320., 0.14),
                    (256, 510., 0.1),
                ] {
                    sum += grain(q * vec2(n as f32, f), n) * w;
                }
                sum
            })
            .collect()
    })
}
fn filaments(turns: f32, depth: f32) -> f32 {
    let field = disk_filaments();
    let x = turns.rem_euclid(1.) * W as f32;
    let y = depth.clamp(0., 0.997) * H as f32;
    let row = |j: usize| {
        let a = field[j * W + x as usize % W];
        a + (field[j * W + (x as usize + 1) % W] - a) * x.fract()
    };
    let a = row(y as usize);
    a + (row(y as usize + 1) - a) * y.fract()
}

#[derive(Clone, Copy)]
pub(crate) struct Disk {
    pub inner: f32,
    pub outer: f32,
    pub time: f32,
    pub brightness: f32,
    pub technical: bool,
    pub redshift: bool,
}
impl Disk {
    pub fn emission(self, r: f32, phi: f32, frequency: f32, g: f32) -> Color {
        let inner = (r - self.inner).max(0.);
        let fade = ((self.outer - r) / (0.46 * self.outer)).clamp(0., 1.);
        let envelope = (1. - (-inner * 3.5).exp()) * fade * fade * (3. - 2. * fade);
        let power = (self.inner / r).powf(2.45) * g.powi(3) * self.brightness * envelope;
        if self.redshift {
            let color = if g < 1. {
                RED.lerp(WHITE, ((g - 0.48) / 0.52).clamp(0., 1.))
            } else {
                WHITE.lerp(COOL, ((g - 1.) * 2.6).min(1.))
            };
            return color * envelope * self.brightness * 0.68;
        }
        if self.technical {
            return vec3(1., 0.73, 0.42) * (1.45 * power);
        }
        let depth = (r / 3.).ln() / 2.85;
        let t = self.time / 66.;
        let shear = |epoch: f32| {
            let age = epoch.fract() - 0.5;
            filaments(
                (phi - age * 66. * frequency) / std::f32::consts::TAU
                    + depth * 0.47
                    + epoch.floor() * 0.381,
                depth,
            )
        };
        let blend = 1. - (t.fract() * 2. - 1.).abs();
        let f = shear(t) * blend + shear(t + 0.5) * (1. - blend);
        let clumps = (f * 2.14).exp();
        let temp = ((self.inner / r).powf(0.74) * g * (0.93 + 0.23 * f)).clamp(0., 1.3);
        let hot = EMBER
            .lerp(vec3(1., 0.46, 0.11), ((temp - 0.28) * 2.5).clamp(0., 1.))
            .lerp(vec3(1., 0.91, 0.71), ((temp - 0.68) * 2.85).clamp(0., 1.))
            .lerp(vec3(0.65, 0.83, 1.), ((temp - 1.03) * 4.).clamp(0., 1.));
        let lace = (1.49 + 3.7 * (-inner * 1.7).exp()) * clumps;
        hot * (power * lace).min(10.)
    }
}
// Hashed stars with a steep luminosity function. Sample in source space
// so every stellar image follows the same mapping as the diffuse light.
fn star(p: Vec2, n: i32) -> Color {
    let cell = p.floor().as_ivec2();
    let h = hash(cell.x & (n - 1), cell.y);
    if h & 7 != 1 {
        return Color::ZERO;
    }
    let center =
        vec2(((h >> 3) & 255) as f32, ((h >> 11) & 255) as f32) * (0.62 / 255.) + Vec2::splat(0.19);
    let d = (p - p.floor() - center).abs();
    let r = d.length_squared();
    if r > 0.1 {
        return Color::ZERO;
    }
    let f = ((h >> 19) & 1023) as f32 / 1023.;
    let c = if h >> 29 < 2 {
        vec3(1., 0.66, 0.36)
    } else {
        vec3(0.62, 0.78, 1.)
    };
    let core = (-310. * r).exp() + 0.018 * (-52. * r).exp();
    let axis = d.x.min((0.5 * d.x - 0.8660254 * d.y).abs());
    let spikes = (-1200. * axis * axis - 45. * r).exp() * f.powi(64);
    c * (core * (0.092 + 3.6 * f.powi(12)) + 0.35 * spikes)
}
pub(crate) fn sky(q: V) -> Color {
    let p = q.as_vec2();
    let dust = cloud(p * 3.6);
    let lane = p.y + 0.25 * p.x + 0.13 * (p.x * 3.).sin() + 0.16 * dust;
    let f = (-lane * lane * 6.5).exp();
    let mist = (0.35 + dust * 0.34 + cloud(p * 12.) * 0.28).max(0.);
    let color = COOL.lerp(
        vec3(0.8, 0.39, 0.27),
        (0.29 + cloud(p * 3. + Vec2::splat(17.)) * 0.52).clamp(0., 1.),
    );
    color * (0.0017 + f * 0.035 * mist * mist)
        + star(p * 49., 65536)
        + star(p * 107., 65536) * (0.19 + 0.42 * f)
}
// Map a distant spherical sky onto a seamless strip. The plane's
// orientation and small-scale texture are fixed in the rest frame.
pub(super) fn sphere(longitude: f32, latitude: f32) -> Color {
    let u = longitude / std::f32::consts::TAU;
    let (y, x) = longitude.sin_cos();
    let lane = latitude + 0.44 * y + 0.24 * x;
    let p = vec2(u, latitude);
    let rough = grain(p * vec2(16., 7.), 16)
        + 0.5 * grain(p * vec2(64., 21.), 64)
        + 0.33 * grain(p * vec2(256., 80.), 256);
    let fog = (-12. * (lane + 0.1 * rough).powi(2)).exp();
    let mist = (rough + 0.56).max(0.);
    let c = COOL.lerp(
        vec3(0.79, 0.46, 0.31),
        (0.42 + 0.32 * x + 0.21 * rough).clamp(0., 1.),
    );
    let s =
        star(p * vec2(256., 42.), 256) + star(p * vec2(1024., 152.), 1024) * (0.18 + fog * 0.48);
    c * (0.0007 + 0.011 * mist * mist * fog) + s
}
pub(crate) fn galaxy(q: V, angle: f64) -> Color {
    let r = q.length() as f32;
    if r > 1.15 {
        return Color::ZERO;
    }
    let p = q.as_vec2();
    let dust = cloud(p * 42.);
    let turns = (q.to_angle() - angle) as f32;
    let spiral = (turns * 2. + (r + 0.024).ln() * 5. + dust * 0.94).cos();
    let clouds = cloud(p * 130.);
    let arms = (0.5 + 0.5 * spiral).powi(2) * (0.86 + 0.61 * clouds + 0.45 * dust);
    let knots = ((clouds + dust) * 1.9).exp();
    let extinction = (-1.45 * (dust + 0.12).max(0.)).exp();
    let stars =
        vec3(0.36, 0.62, 1.) * (0.17 + arms * knots) + vec3(1., 0.16, 0.38) * (0.09 * arms * knots);
    let core = vec3(1., 0.59, 0.29) * ((-37. * r).exp() * 2.5 + (-2600. * r * r).exp() * 4.);
    (stars * (-9.4 * r).exp() + core) * extinction
}
pub(super) fn backdrop(im: &mut Image, cam: Camera) {
    // A distant background has no translational parallax.
    sampled(im, 3, |pix| {
        let q = (pix - CENTER) / 240.;
        let r = (cam.eye + cam.right * q.x * 0.5 + cam.down * q.y * 0.5).normalize();
        let p = v(r.x + 0.41 * r.z, r.y - 0.28 * r.z).as_vec2();
        let gas = cloud(p * 5.3);
        let lane = (p.y + p.x * 0.54 + gas * 0.15) * 3.4;
        let light = (-lane * lane).exp() * ((gas + 0.76).max(0.)).powi(2);
        vec3(0.19, 0.36, 0.84) * (0.0014 + light * 0.008)
    });
    // Directions and flux are fixed. Only the projection varies during orbit.
    static STARS: OnceLock<Vec<(P, Color)>> = OnceLock::new();
    let stars = STARS.get_or_init(|| {
        (1..11600)
            .map(|i| {
                let pos = p(
                    noise(i) * 6. - 3.,
                    noise(i + 5500) * 4. - 2.,
                    noise(i + 10400) * 5. - 2.5,
                );
                let f = noise(i + 18000) as f32;
                let color = COOL.lerp(vec3(1., 0.78, 0.56), noise(i + 22000) as f32);
                // Many faint stars and a sparse foreground of saturated sources.
                let flux = 0.008 + 0.12 * f.powi(4) + 0.68 * f.powi(32) + 14. * f.powi(940);
                (pos, color * flux)
            })
            .collect()
    });
    for &(pos, flux) in stars {
        let q = CENTER + v(pos.dot(cam.right), pos.dot(cam.down)) * 240.;
        im.stellar(q, flux);
    }
}
pub(crate) fn sun(im: &mut Image, q: V, tint: Color, size: f64, core: bool) {
    let hot = tint.lerp(WHITE, 0.58);
    im.light(q, size * 8., tint * 0.036);
    im.light(q, size * 3., tint * 0.114);
    im.light(q, size * 1.23, tint * 0.57);
    if core {
        im.light(q, size * 0.78, hot * 2.);
        im.light(q, size * 0.28, WHITE * 4.);
        return;
    }
    let range = (size * 3.).ceil() as i32;
    if !q.is_finite() || q.x.abs() > 2000. || q.y.abs() > 1400. {
        return;
    }
    for j in -range..=range {
        for i in -range..=range {
            let x = q.x as i32 + i;
            let y = q.y as i32 + j;
            let p = ((v(x as f64, y as f64) - q) / size).as_vec2();
            let r = p.length();
            let f = cloud(p * 8.);
            let d = (r - 1.).max(0.);
            let corona = tint * ((-d * 4.).exp() * (0.57 + 0.41 * f) + 0.42 * (-d * 13.).exp());
            let limb = ((1. - r) * size as f32 + 0.5).clamp(0., 1.);
            im.add(
                x,
                y,
                corona + hot * (limb * (1. + (1. - r * r).max(0.).sqrt() + 0.34 * f)),
            )
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn azimuth_wrap_and_time_blend() {
        let mut disk = Disk {
            inner: 5.,
            outer: 33.,
            time: 65.999,
            brightness: 1.,
            technical: false,
            redshift: false,
        };
        let a = disk.emission(6., 1., 0.05, 1.);
        assert!(a.distance(disk.emission(6., 1. + std::f32::consts::TAU, 0.05, 1.)) < 0.001);
        disk.time = 66.001;
        assert!(a.distance(disk.emission(6., 1., 0.05, 1.)) < 0.01)
    }
}
