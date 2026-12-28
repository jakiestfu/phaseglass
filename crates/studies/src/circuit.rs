use super::*;
const MU: f64 = 4e-7 * PI;
struct Drive {
    w: f64,
    amp: f64,
    lag: f64,
    coil: f64,
    resonance: f64,
}
impl Drive {
    fn new(p: &[f64]) -> Self {
        let w = TAU * p[1] * 1e3;
        let (r, l, c) = (p[3], p[4] * 1e-3, p[5] * 1e-6);
        let react = w * l - 1. / (w * c);
        // Long, air-core coil. Infer turns/metre from L=µ₀n²Al.
        let coil = (MU * l / (PI * 0.02f64.powi(2) * 0.4)).sqrt();
        Self {
            w,
            amp: p[2] / r.hypot(react),
            lag: react.atan2(r),
            coil,
            resonance: 1. / (TAU * (l * c).sqrt()),
        }
    }
    fn current(&self, t: f64) -> f64 {
        self.amp * (self.w * t - self.lag).cos()
    }
    fn track(&self, time: f64) -> Vec<V> {
        let mut pos = V::ZERO;
        let mut vel = v(60., 0.);
        let dt = time / 800.;
        let mut path = vec![pos];
        // Positive test ion. The varying axial B induces an azimuthal electric field.
        let acceleration = |r: V, u: V, t: f64| {
            let db = -self.coil * self.amp * self.w * (self.w * t - self.lag).sin();
            -1e6 * (u.perp() * self.coil * self.current(t) + r.perp() * (0.5 * db))
        };
        for i in 0..800 {
            let t = i as f64 * dt;
            let a = acceleration(pos, vel, t);
            let mid = vel + a * dt * 0.5;
            pos += mid * dt;
            vel += acceleration(pos - mid * dt * 0.5, mid, t + dt * 0.5) * dt;
            path.push(pos);
            if pos.length() >= 0.02 {
                break;
            }
        }
        path
    }
}
pub fn coil(p: &[f64], mode: usize) -> Frame {
    let d = Drive::new(p);
    let time = p[0] * 1e-6;
    let current = d.current(time);
    let tint = if current >= 0. { ICE } else { GOLD };
    let mut im = Image::new();
    let origin = v(695., 240.);
    let b = (current * d.coil * 1000.) as f32;
    im.light(origin, 148., tint * (0.008 + b.abs() * 0.045));
    for j in 0..5 {
        let r = 188. + j as f64 * 3.;
        let point = |i: i32| origin + V::from_angle(TAU * i as f64 / 800.) * r;
        for i in 0..800 {
            let u = (TAU as f32 * i as f32 / 800.).cos();
            im.line(
                point(i),
                point(i + 1),
                GOLD * (0.08 + 0.7 * u.powi(6)) + tint * b.abs() * 0.08,
            );
        }
    }
    let path = d.track(time);
    for j in -4..=4 {
        for i in -4..=4 {
            let u = v(i as f64, j as f64) * 39.;
            if u.length() > 178. {
                continue;
            }
            let a = origin + u;
            if b < 0. {
                for dir in [v(3., 3.), v(3., -3.)] {
                    im.line(a - dir, a + dir, tint * b.abs() * 0.7);
                }
            } else {
                im.light(a, 2., tint * b.abs());
            }
        }
    }
    let at = |pos: V| origin + pos * v(9400., -9400.);
    for (i, pair) in path.windows(2).enumerate() {
        im.line(
            at(pair[0]),
            at(pair[1]),
            WHITE * (0.12 + 1.4 * i as f32 / path.len() as f32),
        );
    }
    let ion = *path.last().unwrap();
    im.light(at(ion), 4., WHITE * 6.);
    im.light(at(ion), 16., GOLD * 0.7);
    if mode == 0 {
        // Series loop with a sinusoidal drive, resistor, coil and two capacitor plates.
        let mut wire = |a: V, b: V| im.beam(a, b, tint * (0.12 + 0.4 * current.abs() as f32));
        for (a, b) in [
            (v(80., 196.), v(80., 100.)),
            (v(80., 100.), v(170., 100.)),
            (v(290., 100.), v(376., 100.)),
            (v(376., 100.), v(376., 160.)),
            (v(376., 320.), v(376., 380.)),
            (v(376., 380.), v(241., 380.)),
            (v(219., 380.), v(80., 380.)),
            (v(80., 380.), v(80., 284.)),
        ] {
            wire(a, b);
        }
        for x in [219., 241.] {
            wire(v(x, 346.), v(x, 414.));
        }
        let mut curve = |f: &dyn Fn(f64) -> V, col: Color| {
            for i in 0..400 {
                im.line(f(i as f64 / 400.), f((i + 1) as f64 / 400.), col);
            }
        };
        curve(&|u| v(80., 240.) + 44. * V::from_angle(u * TAU), WHITE);
        curve(
            &|u| v(49. + 62. * u, 240. + 15. * (TAU * u).sin()),
            tint * 1.5,
        );
        curve(
            &|u| v(170. + 120. * u, 100. + 17. * (5. * TAU * u).sin().asin()),
            GOLD,
        );
        curve(
            &|u| v(376. - 28. * (4. * PI * u).sin().abs(), 160. + 160. * u),
            GOLD * 2.,
        );
    } else {
        // Instantaneous voltage phasors in peak volts.
        let a = v(230., 240.);
        let r = V::from_angle(d.lag - d.w * time);
        let l = d.w * p[4] * 0.001;
        let c = 1. / (d.w * p[5] * 1e-6);
        let scale = 165. / p[3].hypot(l.max(c));
        let end = a + r * p[3] * scale;
        im.arrow(a, end, WHITE);
        im.arrow(end, -r.perp() * l * scale, ICE);
        im.arrow(end, r.perp() * c * scale, GOLD);
        im.beam(a, end - r.perp() * (l - c) * scale, ICE * 0.65);
    }
    let power = 0.5 * p[3] * d.amp.powi(2);
    let field = current * d.coil * 1000.;
    Frame::new(
        im,
        format!(
            "{}   ·   coil end view   ·   {}",
            if mode == 0 {
                "Series RLC"
            } else {
                "R / L / C phasors"
            },
            if path.len() < 801 {
                "ion reached wall"
            } else {
                "ion inside bore"
            }
        ),
        "Current · A",
        "0 µs",
        "300 µs",
        sample(|u| d.current(u * 300e-6)),
    )
    .marker(time / 300e-6)
    .output("Peak current · A", d.amp)
    .output("Resistive loss · W", power)
    .output("Field · mT", field)
    .output("Ion radius · mm", ion.length() * 1000.)
    .metric("Resonance", format!("{:.3} kHz", d.resonance * 0.001))
    .metric("Current", format!("{current:.3} A"))
    .metric("Field", format!("{field:.3} mT"))
    .metric("Phase lag", format!("{:.1}°", d.lag.to_degrees()))
    .metric("Mean loss", format!("{power:.3} W"))
}
// 2.856 GHz drive. Detuning is drive minus resonance. Time in µs.
fn envelope(p: &[f64], t: f64) -> V {
    let tau = p[2] / (PI * 2856.);
    let detune = TAU * p[3] * 0.001;
    let k = tau * detune;
    let steady = V::from_angle(p[4].to_radians()).rotate(v(1., -k)) * p[1] / (1. + k * k);
    steady.rotate(V::X - V::from_angle(-t * detune) * (-t / tau).exp())
}
pub fn handoff(setup: &Setup) -> Result<Setup, String> {
    if setup.definition()?.key != "rfdrive" {
        return Err("Choose RF cavity first".into());
    }
    let f = envelope(&setup.values, setup.values[0]);
    let mut line = line::workspace();
    line.line.as_mut().unwrap().values[1] = vec![f.to_angle().to_degrees(), f.length()];
    line.definition()
        .map_err(|_| "Set the cavity to 80–210 MV and −25° to 30° for this linac.")?;
    Ok(line)
}
pub fn rf(p: &[f64], mode: usize) -> Frame {
    let a = envelope(p, p[0]);
    let mut im = Image::new();
    let phase = if a.length() == 0. { 0. } else { a.to_angle() };
    let strength = (a.length() / 210.) as f32;
    im.map(|x, y| {
        let z = (x - 480.) / 127.;
        if z.abs() > 3.5 {
            return WHITE * 0.;
        }
        let u = z - z.round();
        let r = (y - 240.) / 165.;
        let wall = (1. - (u * 1.98).powi(2)).max(0.).sqrt() * 0.8 + 0.18;
        let edge = (r.abs() - wall).abs();
        let metal = ((-edge * 100.).exp() + 0.06 * (-edge * 12.).exp()) as f32;
        let mut color = (WHITE * 0.7 + GOLD * 0.3) * metal;
        if r.abs() < wall {
            let e = ((PI * z).cos() * (-3. * r * r).exp()) as f32;
            let f = if mode == 0 {
                e * phase.cos() as f32
            } else {
                e * phase.sin() as f32
            };
            let tint = if f >= 0. { ICE } else { GOLD };
            color += tint * (0.02 + 2.8 * f.abs().powi(2)) * strength;
        }
        color
    });
    for i in -3..=3 {
        let x = 480. + 127. * i as f64;
        for j in -5..=5 {
            let y = 240. + j as f64 * 19.;
            let u = if mode == 0 { a.x } else { a.y };
            let dx = 30. * u / 210. * (-1f64).powi(i);
            im.arrow(v(x - dx * 0.5, y), v(dx, 0.), WHITE * strength);
        }
    }
    let angle = phase.to_degrees();
    Frame::new(
        im,
        "π-mode schematic   ·   opposite colors show field polarity",
        "Cavity voltage · MV",
        "0 µs",
        "6 µs",
        sample(|u| envelope(p, u * 6.).length()),
    )
    .marker(p[0] / 6.)
    .output("Voltage · MV", a.length())
    .output("Phase · °", angle)
    .output("In phase · MV", a.x)
    .metric("Voltage", format!("{:.2} MV", a.length()))
    .metric(
        "Phase",
        if a.length() == 0. {
            "—".into()
        } else {
            format!("{angle:.2}°")
        },
    )
    .metric("Fill time τ", format!("{:.3} µs", p[2] / (PI * 2856.)))
    .metric("At crest reference", format!("{:.2} MV", a.x))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn power_balance() {
        for freq in [
            2.,
            1. / (TAU * 1e-6f64.sqrt() * 0.001f64.sqrt()) / 1000.,
            10.,
        ] {
            let d = Drive::new(&[0., freq, 6., 4., 1., 1.]);
            assert!((3. * d.amp * d.lag.cos() - 2. * d.amp * d.amp).abs() < 1e-10);
            if (freq * 1000. - d.resonance).abs() < 1e-6 {
                assert!((d.amp - 1.5).abs() < 1e-10);
            }
        }
    }
    #[test]
    fn fill_and_transfer() {
        let mut s = ALL.iter().find(|a| a.key == "rfdrive").unwrap().preset();
        s.values[3] = 0.;
        let a = envelope(&s.values, s.values[2] / (PI * 2856.));
        assert!((a.length() - s.values[1] * (1. - (-1f64).exp())).abs() < 1e-10);
        let l = handoff(&s).unwrap();
        assert!((l.line.unwrap().values[1][0] - s.values[4]).abs() < 1e-9);
        s.values[0] = 0.;
        assert!(handoff(&s).is_err());
    }
}
