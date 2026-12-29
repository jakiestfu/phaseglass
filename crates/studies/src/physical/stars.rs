use super::*;
use crate::worlds::cosmos::cloud;
use glam::{Vec2, vec2, vec3};

#[derive(Clone, Copy)]
struct State {
    stage: &'static str,
    lum: f64,
    temp: f64,
}
impl State {
    fn radius(self) -> f64 {
        self.lum.sqrt() * (5772. / self.temp).powi(2)
    }
    fn hr(self) -> V {
        v(
            881. - (self.temp.log10() - 3.4) * 255.,
            410. - (self.lum.log10() + 4.) * 33.,
        )
    }
}
// Approximate main sequence scales and deliberately schematic endpoints.
// Temperature and luminosity are interpolated in log space. The radius
// follows Stefan–Boltzmann at every point including the compact branch.
fn track(f: f64, m: f64) -> State {
    let lum = if m <= 2. {
        m.powi(4)
    } else {
        16. * (m / 2.).powf(3.5)
    };
    let temp = 5772. * (lum / m.powf(1.6)).powf(0.25);
    let heavy = m >= 8.;
    let giant = if heavy { lum * 3. } else { lum * 90. / m };
    let end = if heavy {
        ("Neutron star", 0.0004, 2.0e5)
    } else {
        ("White dwarf", 0.00042, 7500.)
    };
    let nodes = [
        (0., "Protostar", lum * 4., 0.68 * temp),
        (0.16, "Main sequence", lum, temp),
        (0.46, "Hydrogen exhaustion", lum * 1.6, temp * 1.03),
        (
            0.59,
            if heavy { "Red supergiant" } else { "Red giant" },
            giant,
            3750.,
        ),
        (
            0.72,
            "Helium burning",
            giant * 0.78,
            if heavy { 5100. } else { 4650. },
        ),
        (
            0.81,
            if heavy {
                "Core collapse"
            } else {
                "Envelope loss"
            },
            giant * 2.2,
            3400.,
        ),
        (
            0.9,
            end.0,
            if heavy { 0.032 } else { 0.7 },
            if heavy { 6.0e5 } else { 48000. },
        ),
        (1., end.0, end.1, end.2),
    ];
    for pair in nodes.windows(2) {
        let [(a, label, l, t), (b, _, l2, t2)] = [pair[0], pair[1]];
        if f < b || b == 1. {
            let u = (f - a) / (b - a);
            return State {
                stage: label,
                lum: l * (l2 / l).powf(u),
                temp: t * (t2 / t).powf(u),
            };
        }
    }
    unreachable!()
}
pub(super) fn tint(t: f64) -> Color {
    let b = |nm: f64| (550. / nm).powi(5) / (1.4388e7 / (nm * t)).exp_m1();
    let rgb = vec3(b(665.) as f32, b(550.) as f32, b(425.) as f32);
    rgb / rgb.max_element()
}
fn disk(im: &mut Image, r: f32, color: Color, f: f32, interior: bool) {
    im.map(|x, y| {
        let p = (vec2(x as f32, y as f32) - vec2(480., 240.)) / r;
        let d = p.length();
        let edge = d - 1.;
        let mut light = Color::ZERO;
        if edge < 1.4 {
            let wave = cloud(p * 4. + Vec2::splat(f * 4.));
            if edge > 0. {
                let glow = (-edge * 6.).exp();
                let plume = cloud(p / d * 22. + Vec2::splat(edge * 1.8 + f));
                light = color * glow * (0.26 + 0.9 * (wave + plume).max(0.).powi(2))
                    + color * 0.6 * (-edge * 45.).exp();
            } else if interior && p.x > 0. && p.y.abs() < p.x * 1.35 {
                let core = 0.31 - 0.16 * f;
                let band = (d - core) * 29.;
                let fire = GOLD * (0.42 + wave * 0.16) + RED * 0.39;
                light = if d < core {
                    WHITE * 1.5 + GOLD * 2.
                } else if d < 0.68 {
                    fire * (0.55 + 0.29 * band.cos())
                } else {
                    color * (0.22 + wave * 0.15)
                };
                if band.abs() < 0.21 || (d - 0.68).abs() < 0.006 {
                    light += GOLD * 0.98;
                }
            } else {
                let mu = (1. - d * d).sqrt();
                let uv = p / (0.7 + mu * 0.3) + Vec2::splat(f * 2.);
                let granules = cloud(uv * 24. + Vec2::splat(0.42 * wave));
                let cell = (0.65 + 0.43 * wave + 0.51 * granules).max(0.);
                light = color * (0.65 + cell * cell * 0.97) * (0.23 + 0.8 * mu)
                    + color * color * cell * 0.49;
                light += WHITE * 0.29 * (-edge.abs() * 100.).exp();
            }
        }
        if f > 0.8 {
            let shell =
                (((d * r / 188. - (f - 0.8) * 6.) * 10. + cloud(p * 4.) * 1.5).abs() * -1.3).exp();
            light += ICE * shell * 0.25;
        }
        light
    });
}
pub fn stellar(p: &[f64], mode: usize) -> Frame {
    let [percent, mass] = params(p);
    let f = percent / 100.;
    let state = track(f, mass);
    let lifetime = 1e4 * mass / track(0.16, mass).lum;
    let mut im = Image::new();
    if mode == 2 {
        for i in 0..=9 {
            im.line(
                v(72., 410. - 33. * i as f64),
                v(904., 410. - 33. * i as f64),
                ICE * 0.1,
            );
        }
        for j in 0..300 {
            let reference = track(0.16, 0.8 + 17.2 * noise(j));
            im.stellar(
                reference.hr() + v(noise(j + 312) - 0.5, noise(j + 618) - 0.5) * 16.,
                tint(reference.temp) * 0.53,
            );
        }
        for i in 0..240 {
            let a = track(i as f64 / 240., mass);
            let b = track((i + 1) as f64 / 240., mass);
            im.line(
                a.hr(),
                b.hr(),
                tint(a.temp) * if (i as f64) < 240. * f { 2.2 } else { 0.45 },
            );
        }
        bead(&mut im, state.hr(), 6., GOLD);
    } else {
        let r = (137. + 28. * state.radius().log10()).clamp(22., 190.) as f32;
        disk(&mut im, r, tint(state.temp), f as f32, mode == 1);
        for i in 0..1700u32 {
            let q = v(noise(i * 3) * 960., noise(i * 3 + 1) * 480.);
            if q.distance(CENTER) > r as f64 * 1.16 {
                im.stellar(
                    q,
                    ICE.lerp(GOLD, noise(i + 730) as f32)
                        * (0.035 + 4. * noise(i * 3 + 2).powi(40) as f32),
                );
            }
        }
    }
    let mut frame = graph(
        im,
        "",
        "Log₁₀ luminosity · solar units",
        ("Protostar", "Remnant"),
        sample(|u| track(u, mass).lum.log10()),
        &[
            ("Temperature · K", state.temp),
            ("Radius · R☉", state.radius()),
            ("Luminosity · L☉", state.lum),
            ("Main sequence · Myr", lifetime),
        ],
    )
    .marker(f);
    frame.caption = format!(
        "{} · {}",
        state.stage,
        match mode {
            2 => "hotter to the left, brighter above",
            1 => "schematic layers · radius compressed",
            _ => "illustrative surface · radius compressed",
        }
    );
    frame
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mass_branches() {
        let sun = track(0.16, 1.);
        assert_eq!(sun.radius(), 1.);
        assert_eq!(track(1., 1.).stage, "White dwarf");
        assert_eq!(track(1., 15.).stage, "Neutron star");
        assert!(track(1., 15.).radius() < 0.0001);
    }
}
