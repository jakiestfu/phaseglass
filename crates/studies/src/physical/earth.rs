use super::*;
use crate::worlds::cosmos::cloud;
use glam::{vec2, vec3};

const EARTH: f64 = 6371.;
const RAY: Color = vec3(0.047, 0.116, 0.276);
fn transmission(depth: Color) -> Color {
    (-depth).exp()
}
// Integrate independent of azimuth. With a common solar zenith angle over
// each layer only the phase function changes horizontally.
fn scatter(elevation: f64, sun: f64, haze: f32) -> [Color; 2] {
    let slope = elevation.sin();
    let b = EARTH * slope;
    let extent = (b * b + 80. * (2. * EARTH + 80.)).sqrt() - b;
    let air = (sun.sin().powi(2) + 0.0008).sqrt() as f32;
    let mut view = Color::ZERO;
    let mut ray = Color::ZERO;
    let mut aerosol = Color::ZERO;
    for i in 0..48 {
        let distance = |j: f64| extent * (j / 48.).powi(2);
        let ds = distance(i as f64 + 1.) - distance(i as f64);
        let mid = distance(i as f64) + ds / 2.;
        let h = ((EARTH * EARTH + mid * (2. * b + mid)).sqrt() - EARTH) as f32;
        let r = RAY * (-h / 8.).exp();
        let m = Color::splat(haze * (-h / 1.2).exp());
        let dr = r * (ds as f32 / 8.);
        let dm = m * (ds as f32 / 1.2);
        let through = transmission(view + (dr + dm) * 0.5 + (r + m) / air);
        ray += through * dr;
        aerosol += through * dm * 0.92;
        view += dr + dm;
    }
    [ray, aerosol]
}
pub fn atmosphere(p: &[f64], mode: usize) -> Frame {
    let [sun, haze, g, az] = params(p);
    let sun = sun.to_radians();
    let phase = g as f32;
    let scale = 0.15_f64.to_radians();
    let top = 392;
    let sky: Vec<_> = (0..=top)
        .map(|i| {
            let h = (top - i) as f64 * scale;
            (
                scatter(h, sun, haze as f32),
                (h - sun).cos() as f32,
                (h.cos() * sun.cos()) as f32,
            )
        })
        .collect();
    let columns: Vec<_> = (0..960)
        .map(|x| {
            let a = x as f32;
            let ridge = |y| {
                (cloud(vec2(a * 0.006, y)) * 0.6 + cloud(vec2(a * 0.02, y)) * 0.14 + 0.65) * 55.
            };
            (
                ((x as f64 - 480.) * scale - az.to_radians()).cos() as f32,
                ridge(4.),
                ridge(18.),
            )
        })
        .collect();
    let direct = transmission(
        (RAY + Color::splat(haze as f32)) / (sun.sin().powi(2) + 0.0008).sqrt() as f32,
    );
    let mut im = Image::new();
    im.map(|x, y| {
        let (da, ridge, near) = columns[x as usize];
        let ([r, m], max, weight) = sky[(y as usize).min(top)];
        let mu = (max - weight * (1. - da)).clamp(-1., 1.);
        let ray = r * (0.75 * (1. + mu * mu));
        let z = 1. + phase * phase - 2. * phase * mu;
        let aerosol = m * ((1. - phase * phase) / (z * z.sqrt()));
        if mode == 1 {
            return ray * 3.;
        }
        if mode == 2 {
            return aerosol * 1.8;
        }
        let y = y as f32;
        let mut radiance = (ray + aerosol) * 2.1;
        if y < 392. {
            let angle2 = 2. * (1. - mu);
            radiance += direct * ((0.000030 - angle2) / 0.000017).clamp(0., 1.) * 38.;
        }
        if y > 435. - near {
            return (ray + aerosol) * 0.041 + VIOLET * 0.007;
        }
        if y > 402. - ridge {
            return (ray + aerosol) * 0.25 + ICE * 0.012;
        }
        radiance
    });
    let profile = sky
        .iter()
        .rev()
        .map(|(a, _, _)| (a[0].y + a[1].y) as f64)
        .collect();
    graph(
        im,
        "Three-band daylight · phase-weighted sky above an illustrative ridge",
        "Green scattering integral",
        ("Horizon", "58.8°"),
        profile,
        &[
            ("Direct red · %", 100. * direct.x as f64),
            ("Direct blue · %", 100. * direct.z as f64),
        ],
    )
}

struct Ray {
    path: Vec<(V, f64)>,
    core: bool,
}
fn speed(layer: usize, shear: bool) -> f64 {
    let p = [
        8.1, 8.7, 9.6, 10.4, 11.4, 12.2, 12.9, 13.6, 8.2, 9.4, 10.2, 11.1,
    ][layer];
    if shear { p / 1.81 } else { p }
}
fn shells(core: f64) -> [f64; 13] {
    [
        EARTH, 6150., 5961., 5711., 5300., 4820., 4430., 4140., core, 2400., 1700., 1221., 0.,
    ]
}
// A chord conserves the signed impact parameter within a homogeneous
// shell. At a boundary conserve p = r sin(i)/v, the spherical Snell law.
fn trace(source: V, direction: V, shear: bool, shell: &[f64; 13]) -> Ray {
    let mut layer = shell.partition_point(|&r| r >= source.length()) - 1;
    let mut path = Vec::with_capacity(26);
    path.push((source, 0.));
    let (mut q, mut u, mut t) = (source, direction, 0.);
    let mut core = false;
    for _ in 0..36 {
        let impact = q.perp_dot(u);
        let inward = q.dot(u) < 0. && impact.abs() < shell[layer + 1];
        let boundary = if inward { layer + 1 } else { layer };
        let radius = shell[boundary];
        let chord = (radius * radius - impact * impact).max(0.).sqrt();
        let ds = -q.dot(u) + if inward { -chord } else { chord };
        let vel = speed(layer, shear);
        q = (q + ds * u).normalize() * radius;
        t += ds.max(0.) / vel;
        path.push((q, t));
        if boundary == 0 {
            break;
        }
        let next = if inward { layer + 1 } else { layer - 1 };
        let sin = impact / radius * speed(next, shear) / vel;
        let n = q / radius;
        if sin.abs() >= 1. || (shear && next == 8) {
            u -= 2. * n * q.dot(u) / radius;
        } else {
            layer = next;
            core |= layer >= 8;
            u = n.perp() * sin + n * (1. - sin * sin).sqrt() * if inward { -1. } else { 1. };
        }
    }
    Ray { path, core }
}
pub fn seismic(p: &[f64], mode: usize) -> Frame {
    let [time, angle, depth, core] = params(p);
    let radii = shells(core);
    let radial = V::from_angle(angle.to_radians() - PI / 2.);
    let source = (EARTH - depth) * radial;
    let view = |p: V| CENTER + p * (216. / EARTH);
    let mut im = Image::new();
    im.map(|x, y| {
        let u = (v(x, y) - CENTER) / 216.;
        let r = u.length() as f32;
        let shade = 0.74 - 0.3 * (u.x + u.y) as f32;
        if r > 1. {
            return ICE * 0.15 * (-52. * (r - 1.)).exp();
        }
        let boundary = core as f32 / EARTH as f32;
        let glow = 0.04 * (57. * r).cos() + 0.32;
        let color = if r < 0.192 {
            GOLD.lerp(WHITE, 0.55) * (1. - r * 2.)
        } else if r < boundary {
            GOLD * (0.85 - r) + RED * glow * 0.24
        } else {
            VIOLET * (0.08 + 0.1 * (1. - r))
                + ICE * (0.12 * r.powi(7))
                + GOLD * (0.17 * (-9. * (r - boundary)).exp())
        };
        color * shade
    });
    for r in [EARTH, core, 1221.] {
        ring(&mut im, CENTER, V::splat(r * 216. / EARTH), WHITE * 0.37);
    }
    let mut times = vec![];
    let mut arrived = 0;
    let mut through = 0;
    for shear in [false, true] {
        if shear && mode == 2 {
            continue;
        }
        let c = if shear { JADE } else { GOLD };
        let mut last = None;
        for i in 0..720 {
            let dir = -radial.rotate(V::from_angle(i as f64 * TAU / 720.));
            let ray = trace(source, dir, shear, &radii);
            let &(stop, total) = ray.path.last().unwrap();
            if !shear {
                if i <= 360 {
                    times.push(total);
                }
                if ray.core {
                    through += 1;
                }
                if time >= total {
                    arrived += 1;
                }
            }
            let mut point = None;
            for win in ray.path.windows(2) {
                let [(a, t), (b, end)] = [win[0], win[1]];
                let f = ((time - t) / (end - t).max(1e-10)).clamp(0., 1.);
                let mid = view(a.lerp(b, f));
                if (mode == 1 && i % 9 == 0) || (mode != 1 && i % 36 == 0) {
                    im.line(view(a), mid, c * if mode == 1 { 0.52 } else { 0.18 });
                }
                if time < end {
                    point = Some(mid);
                    break;
                }
            }
            if let Some(q) = point {
                if let Some(prev) = last
                    && q.distance(prev) < 12.
                {
                    im.line(prev, q, c * 2.);
                }
            } else {
                im.light(view(stop), 1.7, c * 0.24);
            }
            last = point;
        }
    }
    bead(&mut im, view(source), 5., WHITE);
    graph(
        im,
        "Amber P · mint S · bright rim marks arrivals at the surface",
        "P travel time · s",
        ("Inward", "Outward"),
        times,
        &[
            ("P arrivals · %", arrived as f64 / 7.2),
            ("Core crossing · %", through as f64 / 7.2),
        ],
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vertical_incidence() {
        let shell = shells(3480.);
        for shear in [true, false] {
            let ray = trace(v(0., 6271.), -V::Y, shear, &shell);
            let (q, t) = ray.path.last().unwrap();
            assert!((q.y - if shear { EARTH } else { -EARTH }).abs() < 1e-5);
            assert_eq!(ray.core, !shear);
            assert!(*t > 500.);
        }
    }
    #[test]
    fn blue_attenuates_faster() {
        let light = transmission(RAY * 5.);
        assert!(light.x > light.z);
    }
}
