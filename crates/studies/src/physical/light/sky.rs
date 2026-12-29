use super::*;
use crate::worlds::cosmos::cloud;
use glam::{Vec2, vec2, vec3};
use std::sync::OnceLock;

fn star(p: Vec2, r: f32, c: Color, dark: f32) -> Color {
    let u = p / r;
    let d = u.length();
    if d > 1.55 {
        return Color::ZERO;
    }
    let limb = (d - 1.) * r;
    if limb > 0. {
        let plume = cloud(u * 13.);
        return c * ((-limb * 0.07).exp() * (0.19 + 0.16 * plume) + (-limb * 0.55).exp() * 0.5);
    }
    let z = (1. - d * d).sqrt();
    let granules = cloud(p * 0.26 + Vec2::splat(z * 3.));
    let spots = cloud(u * 5.);
    c * (1. - dark * (1. - z)) * (1.1 + 0.35 * granules + 0.26 * spots).max(0.)
}
fn scene(im: &mut Image, t: f64, planet: Option<(f64, f64, f64, f64)>) {
    let c = super::super::stars::tint(t);
    let (x, y, r, dark) = planet.unwrap_or((0., 0., 0., 0.62));
    let center = vec2(x as f32, y as f32) * 174.;
    im.map(|x, y| {
        let p = vec2(x as f32 - 480., y as f32 - 214.);
        let edge = (p - center).length() - r as f32 * 174.;
        if r > 0. && edge < 0. {
            return ICE * 0.008;
        }
        let a = star(p, 174., c, dark as f32);
        if r > 0. {
            a + GOLD * 0.24 * (-edge * 1.4).exp()
        } else {
            a
        }
    });
    dust_outside(im, 215.);
}
fn dust_outside(im: &mut Image, r: f64) {
    for i in 1..=450 {
        let pos = v(960. * noise(i * 3), 425. * noise(i * 3 + 1));
        if pos.distance(v(480., 214.)) > r {
            im.stellar(pos, WHITE * noise(3 * i + 2).powi(6) as f32);
        }
    }
}
pub(super) fn occultation(d: f64, r: f64, u: f64) -> f64 {
    if d >= 1. + r {
        return 0.;
    }
    // Split at contact radii. Fully covered inner rings integrate analytically.
    let core = (r - d).max(0.);
    let mut sum = core * core * (1. - u) + 2. * u / 3. * (1. - (1. - core * core).powf(1.5));
    let start = (d - r).abs();
    let dx = ((d + r).min(1.) - start) / 120.;
    if dx > 0. && d > 0. {
        for i in 0..120 {
            let t = start + (i as f64 + 0.5) * dx;
            let theta = ((t * t + d * d - r * r) / (2. * t * d))
                .clamp(-1., 1.)
                .acos();
            sum += 2. * t * dx * theta / PI * (1. - u + u * (1. - t * t).sqrt());
        }
    }
    sum / (1. - u / 3.)
}
// Reuse stationary projected gas columns as emissivities change.
fn nebula(im: &mut Image, weights: [f64; 3]) {
    static MAP: OnceLock<Image> = OnceLock::new();
    let m = MAP
        .get_or_init(|| {
            let mut img = Image::new();
            img.map(|x, y| {
                let p = (vec2(x as f32, y as f32) - vec2(480., 207.)) / vec2(343., 192.);
                let q = vec2(0.95 * p.x + 0.25 * p.y, p.y - 0.34 * p.x);
                let warp = cloud(q * 3.8);
                let lace = cloud(q * 16. + Vec2::splat(warp * 1.7));
                let r = q.length() + 0.17 * warp + 0.063 * lace;
                let shell = |center: f32, w: f32| (-((r - center) / w).powi(2)).exp();
                let filament = (0.6 + lace + 0.24 * cloud(q * 64.)).max(0.).powi(2);
                vec3(
                    shell(0.78, 0.18) + shell(0.58, 0.042),
                    shell(0.53, 0.21) + 0.45 * shell(0.36, 0.04),
                    shell(0.84, 0.045) + shell(0.98, 0.065),
                ) * (filament + 0.045)
                    * (1. + warp * 0.6)
            });
            img
        })
        .linear();
    im.map(|x, y| {
        let col = m[y as usize * WIDTH + x as usize];
        vec3(0.96, 0.11, 0.23) * col.x * weights[0] as f32
            + vec3(0.055, 0.74, 1.) * col.y * weights[1] as f32
            + GOLD * col.z * weights[2] as f32
    });
    dust(im, 1900);
    im.stellar(v(480., 205.), WHITE * 8.);
    im.light(v(480., 205.), 23., ICE * 0.6);
}
pub(super) fn solve(
    key: &str,
    p: &[f64],
    im: Option<&mut Image>,
    input: Option<&Light>,
) -> ResultLight {
    match key {
        "fingerprint" => {
            let [t, h, he, na] = params(p);
            let mut s = Light::thermal(t, VISIBLE);
            for (i, strength) in [h, he, na].into_iter().enumerate() {
                filter(&mut s, library(i + 1).1, strength, 0.0006);
            }
            if let Some(im) = im {
                scene(im, t, None);
                for &[n, _, depth] in &s.lines {
                    let y = 58. + (n - 380.) * 0.84;
                    let x = if n < 500. { 138. } else { 810. };
                    im.beam(v(x - 62., y), v(x + 62., y), tint(n) * (-depth) as f32);
                }
            }
            ResultLight::new(
                s,
                "Photosphere · line depths",
                &[
                    ("Peak · nm", 2897772. / t),
                    ("Hα transmission · %", 100. * (-h).exp()),
                ],
            )
        }
        "binaryspec" => {
            let [phase, speed, tilt] = params(p);
            let (sin, cos) = phase.to_radians().sin_cos();
            let (si, co) = tilt.to_radians().sin_cos();
            let vr = speed * sin * si;
            let a = 656.28 * doppler(vr);
            let b = 656.28 * doppler(-vr);
            let mut s = Light::thermal(0., [654.8, 657.8]);
            // Equal flux components add, including when their line cores coincide.
            let w = 0.045;
            s.deficits = vec![[a, w, 0.4], [b, w, 0.4]];
            if let Some(im) = im {
                let pos = vec2(sin as f32, (cos * co) as f32) * 254.;
                im.map(|x, y| {
                    let p = vec2(x as f32 - 480., y as f32 - 213.);
                    let (one, two) = (
                        (p - pos, vec3(0.55, 0.8, 1.)),
                        (p + pos, vec3(1., 0.63, 0.25)),
                    );
                    let (near, far) = if cos >= 0. { (one, two) } else { (two, one) };
                    star(near.0, 55., near.1, 0.57)
                        + if near.0.length() > 55. {
                            star(far.0, 55., far.1, 0.57)
                        } else {
                            Color::ZERO
                        }
                });
                ring(im, v(480., 213.), v(254., 254. * co), ICE * 0.28);
                dust_outside(im, 325.);
            }
            ResultLight::new(
                s,
                "Binary · Hα pair",
                &[
                    ("Radial velocity · km/s", vr),
                    ("Separation · nm", (a - b).abs()),
                ],
            )
        }
        "transit" => {
            let [x, b, r, u] = params(p);
            let depth = occultation(x.hypot(b), r, u);
            if let Some(im) = im {
                scene(im, 5400., Some((x, -b, r, u)));
            }
            let mut s = Light::thermal(5400., VISIBLE);
            s.throughput = 1. - depth;
            ResultLight::new(
                s,
                "Transit · normalized stellar flux",
                &[("Depth · %", depth * 100.), ("Flux", 1. - depth)],
            )
            .chart(
                "Relative flux",
                "−1.4 R★",
                "+1.4 R★",
                sample(|t| 1. - occultation((2.8 * t - 1.4).hypot(b), r, u)),
            )
        }
        "exosphere" => {
            let [t, g, water, co2] = params(p);
            let h = 8.314462618 * t / (2.3 * g);
            let radius = 70000.;
            let base = (radius / 700000_f64).powi(2);
            let annulus = ((radius + 5. * h) / 700000.).powi(2) - base;
            let mut s = input
                .cloned()
                .unwrap_or_else(|| Light::thermal(0., [2000., 5400.]));
            let bands = [(2662., water), (2735., water * 0.67), (4257., co2)];
            s.throughput *= 1. - base;
            for (nm, depth) in bands {
                s.line(nm, 45., -annulus * (1. - (-depth).exp()) / (1. - base));
            }
            if let Some(im) = im {
                im.map(|x, y| {
                    let p = vec2(x as f32 - 505., y as f32 - 215.);
                    let r = p.length();
                    let d = r - 162.;
                    let direction = p.x / r.max(1.);
                    let light = (-direction * 0.45 + 0.58).powi(3);
                    let c = ICE.lerp(GOLD, (co2 / (co2 + water + 0.01)) as f32);
                    let atmosphere = c * light * (-d.abs() / (3. + h as f32 * 0.022)).exp();
                    if d >= 0. {
                        star(p + vec2(205., 5.), 105., vec3(1., 0.61, 0.25), 0.5)
                            + atmosphere
                            + WHITE * light * (-d * 0.52).exp()
                    } else {
                        let z = (1. - (r / 162.).powi(2)).sqrt();
                        let a = (-p.x / 162. - 1.45 * z).max(0.);
                        let band = cloud(vec2(p.x * 0.02, p.y * 0.14) + Vec2::splat(z * 0.7));
                        c * (0.012 + a * (0.22 + 0.13 * band)) + atmosphere * 0.23
                    }
                });
                dust_outside(im, 340.);
            }
            ResultLight::new(
                s,
                "Molecular limb · star behind planet",
                &[("Scale height · km", h), ("Annulus · ppm", annulus * 1e6)],
            )
            .chart(
                "Transit depth · %",
                "2 µm",
                "5.4 µm",
                sample(|u| 100. * (1. - s_transmission(&bands, base, annulus, 2000. + 3400. * u))),
            )
        }
        "nebula" => {
            let [h, o, k, channel] = params(p);
            let mut weights = [h, o, k];
            let mut s = Light::emission(VISIBLE);
            for (i, &n) in [656.28, 500.7, 671.6].iter().enumerate() {
                if channel != 0. && channel as usize != i + 1 {
                    weights[i] = 0.;
                }
                s.line(n, 0.36, weights[i]);
            }
            if let Some(im) = im {
                nebula(im, weights);
            }
            ResultLight::new(
                s,
                "Mapped Hα · O III · S II",
                &[
                    ("Hα", weights[0]),
                    ("O III", weights[1]),
                    ("S II", weights[2]),
                ],
            )
        }
        _ => {
            let [z, element] = params(p);
            let mut s = input.cloned().unwrap_or_else(|| Light::emission(VISIBLE));
            if input.is_none() {
                for &(n, a) in library(element as usize).1 {
                    s.line(n, 0.45, a);
                }
            }
            let rest = s.range;
            s.shift(1. + z);
            if input.is_none() {
                s.range[0] = rest[0];
            }
            if let Some(im) = im {
                dust(im, 720);
                for i in 1..=10000 {
                    let r = noise(4 * i).powf(1.5) * 164.;
                    let a = r * 0.036 + noise(4 * i + 1) * 0.86 + TAU * (i % 3) as f64 / 3.;
                    let pos = v(211., 210.)
                        + V::from_angle(a) * v(r, r * 0.63)
                        + V::from_angle(noise(4 * i + 2) * TAU) * noise(4 * i + 3) * 23.;
                    im.stellar(pos, WHITE.lerp(ICE, (r / 164.) as f32) * 0.52);
                }
                for i in 0..2 {
                    let a = if i == 0 { 1. } else { 1. + z };
                    curve(im, 480, if i == 0 { ICE } else { RED }, |t| {
                        v(
                            410. + 480. * t,
                            145. + 140. * i as f64 + 38. * (t * TAU * 14. / a).sin(),
                        )
                    });
                }
            }
            ResultLight::new(
                s,
                "Rest and observed waves",
                &[("Stretch", 1. + z), ("Scale factor", 1. / (1. + z))],
            )
        }
    }
}
fn s_transmission(bands: &[(f64, f64)], base: f64, annulus: f64, nm: f64) -> f64 {
    bands.iter().fold(1. - base, |x, &(center, tau)| {
        x * (1. - annulus * (1. - (-tau).exp()) * gauss((nm - center) / 45.) / (1. - base))
    })
}
