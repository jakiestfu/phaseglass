//! Collocated, dimensionless flow with passive dyes and thermal buoyancy.
use super::*;
use glam::{Vec4, vec4};
const W: usize = 112;
const H: usize = 56;
const N: usize = W * H;
fn at(x: usize, y: usize) -> usize {
    y * W + x
}
fn backtrace(q: &[Vec4], x: f32, y: f32) -> Vec4 {
    let x = x.clamp(0., W as f32 - 1.01);
    let y = y.clamp(0., H as f32 - 1.01);
    let i = at(x as usize, y as usize);
    q[i].lerp(q[i + 1], x.fract())
        .lerp(q[i + W].lerp(q[i + W + 1], x.fract()), y.fract())
}
// Signed boundary in grid coordinates, sampled at cell centers for the
// projection and continuously for shading. Painted solids use the grid mask.
fn boundary(key: &str, x: f64, y: f64, rotation: V) -> f64 {
    match key {
        "wake" => (x - 28.).hypot(y + 0.3) - 5.,
        "channel" => 9. + 13. * (1. - (-((x - 55.) / 19.).powi(2)).exp()) - y.abs(),
        "foil" => {
            let l = rotation.rotate(v(x - 36., y));
            let width = 1. - (l.x / 14.).powi(2);
            let h = 2.2 * width.max(0.).sqrt() * (1. - l.x / 20.);
            (l.x.abs() - 14.).max((l.y + 1.8 * width).abs() - h)
        }
        _ => f64::INFINITY,
    }
}
fn foil_rotation(s: &Setup) -> V {
    if s.study == "foil" {
        V::from_angle(-s.values[4].to_radians())
    } else {
        V::X
    }
}
#[derive(Clone)]
struct Flow {
    q: Vec<Vec4>,
    wall: Vec<bool>,
    brush: Vec<i32>,
    pressure: Vec<f32>,
    through: bool,
}
impl Flow {
    fn new(s: &Setup) -> Self {
        let k = s.study.as_str();
        let p = &s.values;
        let (mut q, mut wall, mut brush) = (vec![Vec4::ZERO; N], vec![false; N], vec![-1; N]);
        let rotation = foil_rotation(s);
        let through = matches!(k, "wake" | "channel" | "foil");
        for i in 0..N {
            let x = (i % W) as f32;
            let y = (i / W) as f32 - 27.5;
            wall[i] = y.abs() > 27. || (!through && (x == 0. || x == 111.));
            let u = p[1] as f32;
            if through {
                wall[i] |= boundary(k, x as f64, y as f64, rotation) < 0.;
                q[i] = vec4(u, 0.025 * (x * 0.45).cos(), 0.08, 0.03);
            } else if k == "shear" {
                let m = (y + 1.2 * (x * 0.29).sin()).tanh();
                q[i] = vec4(
                    u * y.tanh(),
                    0.12 * (x * 0.29).sin() * (-y * y / 16.).exp(),
                    0.5 + 0.5 * m,
                    0.5 - 0.5 * m,
                );
            } else if k == "vortexflow" {
                for sign in [-1., 1.] {
                    let a = x - 55. - sign * 13.;
                    let b = y - sign * 6.;
                    let f = (-(a * a + b * b) / 170.).exp();
                    q[i] += vec4(-b, a, 0., 0.) * (f * u / 6.);
                    let dye = (0.5 + 0.5 * (a * 0.62).sin()) * f;
                    if sign > 0. {
                        q[i].z = dye
                    } else {
                        q[i].w = dye
                    }
                }
            } else if k == "convection" {
                q[i] = vec4(
                    0.,
                    u * (x * 0.21).cos() * 0.12,
                    0.5 - y / 55.,
                    0.5 + y / 55. + 0.15 * (x * 0.21).sin(),
                );
            }
        }
        super::paint(&s.stroke, W, H, 1, |i| brush[i] = *p.last().unwrap() as i32);
        for mark in &s.marks {
            super::paint(&mark.path, W, H, 1, |i| brush[i] = mark.tool as i32)
        }
        for i in 0..N {
            wall[i] |= brush[i] == 0;
            if wall[i] {
                q[i] = Vec4::ZERO
            }
        }
        Self {
            q,
            wall,
            brush,
            pressure: vec![0.; N],
            through,
        }
    }
    fn advance(&mut self, s: &Setup, start: usize, steps: usize) {
        let p = &s.values;
        let k = s.study.as_str();
        let drive = p[1] as f32;
        let nu = p[2] as f32;
        let mut next = vec![Vec4::ZERO; N];
        let mut div = vec![0.; N];
        let thermal = matches!(k, "convection" | "smoke") || self.brush.contains(&2);
        for t in start..steps {
            for y in 1..H - 1 {
                let i = y * W;
                let d = y as f32 - 27.5;
                if self.through {
                    let band = (-(d * 0.95).sin().powi(2) * 9.).exp();
                    let dye = if k == "wake" {
                        (-((d.abs() - 4.) / 2.).powi(2)).exp() + 0.08 * band
                    } else {
                        band
                    };
                    self.q[i] = vec4(
                        drive,
                        0.06 * (t as f32 * 0.23).sin(),
                        if d > 0. { dye } else { 0. },
                        if d <= 0. { dye } else { 0. },
                    );
                    next[i] = self.q[i];
                    next[i + W - 1] = self.q[i + W - 2];
                }
                for x in 1..W - 1 {
                    let j = i + x;
                    if self.wall[j] {
                        next[j] = Vec4::ZERO;
                        continue;
                    }
                    let a = self.q[j];
                    let mut b = backtrace(&self.q, x as f32 - a.x, y as f32 - a.y);
                    let lap =
                        self.q[j + 1] + self.q[j - 1] + self.q[j + W] + self.q[j - W] - 4. * a;
                    b += lap * vec4(nu, nu, 0.008, 0.008);
                    if k == "smoke" && y > 49 && (x as i32 - 56).abs() < 4 {
                        b = vec4(0.11 * (t as f32 * 0.17).sin(), -drive, 0.12, 1.);
                    }
                    if k == "convection" && (y == 1 || y == H - 2) {
                        b.w = if y == 1 { 0. } else { 1. };
                        b.z = 1. - b.w;
                    }
                    match self.brush[j] {
                        1 => {
                            b.x = drive;
                            b.y = -drive * 0.5
                        }
                        2 => b.w = 1.,
                        3 => b.z = 1.,
                        4 => b.w = 1.,
                        _ => (),
                    }
                    if thermal {
                        b.y -= p[3] as f32 * (b.w - if k == "convection" { 0.5 } else { 0. })
                    }
                    next[j] = b.clamp(vec4(-1.5, -1.5, 0., 0.), vec4(1.5, 1.5, 1., 1.));
                }
            }
            for i in W + 1..N - W - 1 {
                div[i] = 0.5 * (next[i + 1].x - next[i - 1].x + next[i + W].y - next[i - W].y);
            }
            let a = &mut self.pressure;
            for _ in 0..8 {
                for i in W + 1..N - W - 1 {
                    if !self.wall[i] && i % W != 0 && i % W != W - 1 {
                        a[i] = 0.25 * (a[i - 1] + a[i + 1] + a[i - W] + a[i + W] - div[i]);
                    }
                }
            }
            for i in W + 1..N - W - 1 {
                if !self.wall[i] && i % W != 0 && i % W != W - 1 {
                    next[i].x -= 0.5 * (a[i + 1] - a[i - 1]);
                    next[i].y -= 0.5 * (a[i + W] - a[i - W]);
                }
            }
            std::mem::swap(&mut self.q, &mut next);
        }
    }
}
// Changing only the requested step can reuse the exact earlier trajectory.
// Retain one setup and checkpoint every eight steps (at most 22 checkpoints).
fn seek(s: &Setup) -> Flow {
    use std::sync::Mutex;
    static CACHE: Mutex<Option<(Setup, Vec<Flow>)>> = Mutex::new(None);
    let steps = s.values[0] as usize;
    let mut key = s.clone();
    key.values[0] = 0.;
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if cache.as_ref().is_none_or(|(last, _)| *last != key) {
        *cache = Some((key, vec![Flow::new(s)]));
    }
    let frames = &mut cache.as_mut().unwrap().1;
    let index = steps / 8;
    while frames.len() <= index {
        let end = frames.len() * 8;
        let mut f = frames.last().unwrap().clone();
        f.advance(s, end - 8, end);
        frames.push(f);
    }
    let mut flow = frames[index].clone();
    drop(cache);
    flow.advance(s, index * 8, steps);
    flow
}
pub fn render(s: &Setup) -> Frame {
    let flow = seek(s);
    let q = &flow.q;
    let col = |axis| q.iter().map(|p| f64::from(p[axis])).collect::<Vec<_>>();
    let (cyan, gold) = (col(2usize), col(3));
    let mut curls = vec![0.; N];
    let mut kinetic = 0.;
    for i in W + 1..N - W - 1 {
        curls[i] = 0.5 * (q[i + 1].y - q[i - 1].y - q[i + W].x + q[i - W].x) as f64;
        kinetic += (q[i].x * q[i].x + q[i].y * q[i].y) as f64 * 0.5 / N as f64
    }
    let pressure: Vec<_> = flow.pressure.iter().map(|x| *x as f64).collect();
    let mut im = Image::new();
    let rotation = foil_rotation(s);
    let paint: Vec<_> = flow
        .brush
        .iter()
        .map(|&tool| if tool == 0 { 1. } else { 0. })
        .collect();
    im.map(|x, y| {
        let (x, y) = (
            (x + 0.5) * W as f64 / 960. - 0.5,
            (y + 0.5) * H as f64 / 480. - 0.5,
        );
        let read = |d: &[f64]| interp(d, W, H, x, y) as f32;
        let edge = boundary(&s.study, x, y - 27.5, rotation)
            .min(27. - (y - 27.5).abs())
            .min(if flow.through {
                f64::INFINITY
            } else {
                x.min(111. - x) - 0.5
            })
            .min(0.5 - read(&paint) as f64);
        if edge < 0. {
            let rim = (-((edge + 0.07) / 0.085).powi(2)).exp();
            let key = (0.5 - 0.04 * (y - 27.5) - 0.012 * (x - 32.)).clamp(0., 1.);
            return WHITE * (0.009 + 0.021 * key + rim * (0.12 + key * 0.39)) as f32
                + ICE * (0.06 * (-((edge + 0.18) / 0.33).powi(2)).exp() * key) as f32;
        }
        let w = read(&curls);
        if s.mode == 1 || s.mode == 2 {
            let a = if s.mode == 1 {
                w * 7.
            } else {
                read(&pressure) * 6.
            };
            return (if a > 0. { GOLD } else { ICE }) * a.abs();
        }
        let ink = ICE * read(&cyan).powf(1.5) + GOLD * read(&gold).powf(1.5);
        let contrast = (w.abs() * 4.).min(1.);
        ink * (if s.mode == 0 {
            1.4 + 1.4 * contrast
        } else {
            0.15
        }) + ICE.lerp(GOLD, (0.5 + 2. * w).clamp(0., 1.)) * w.abs() * 0.18
    });
    if s.mode == 3 {
        for j in 0..300 {
            let mut a = v(noise(j * 2) * 111., noise(j * 2 + 1) * 55.);
            for n in 0..40 {
                if a.x <= 0.
                    || a.y <= 0.
                    || a.x >= 111.
                    || a.y >= 55.
                    || flow.wall[at(a.x as usize, a.y as usize)]
                {
                    break;
                }
                let vel = backtrace(q, a.x as f32, a.y as f32);
                let d = v(vel.x as f64, vel.y as f64);
                if d.length() < 0.004 {
                    break;
                }
                let b = a + d.normalize() * 0.38;
                im.line(
                    (a + V::splat(0.5)) * 960. / 112. - V::splat(0.5),
                    (b + V::splat(0.5)) * 960. / 112. - V::splat(0.5),
                    ICE.lerp(GOLD, d.length().min(1.) as f32) * (n as f32 / 46.),
                );
                a = b
            }
        }
    }
    let peak = curls.iter().map(|u| u.abs()).fold(0., f64::max);
    Frame::new(
        im,
        "112 × 56 grid   ·   relative pressure   ·   drag to paint",
        "Horizontal velocity · center cut",
        "0",
        "112 cells",
        q[28 * W..29 * W].iter().map(|x| x.x as f64).collect(),
    )
    .output("Mean kinetic energy", kinetic)
    .output("Peak vorticity", peak)
    .metric("Mean kinetic", format!("{kinetic:.4}"))
    .metric("Peak |curl|", format!("{peak:.4}"))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checkpoint_seeks_match_uninterrupted_integrations() {
        for key in ["wake", "convection", "smoke"] {
            let mut s = ALL.iter().find(|l| l.key == key).unwrap().preset();
            for step in [19, 8, 24, 0, 15] {
                s.values[0] = step as f64;
                let mut direct = Flow::new(&s);
                direct.advance(&s, 0, step);
                let cached = seek(&s);
                assert_eq!(direct.q, cached.q);
                assert_eq!(direct.pressure, cached.pressure);
            }
        }
    }
    #[test]
    fn resting_fluid() {
        let s = ALL.iter().find(|l| l.key == "smoke").unwrap().preset();
        let mut f = Flow::new(&s);
        f.advance(&s, 0, 0);
        assert!(f.q.iter().all(|x| *x == Vec4::ZERO));
        assert_eq!(backtrace(&vec![Vec4::ONE; N], 2.4, 3.1), Vec4::ONE)
    }
}
