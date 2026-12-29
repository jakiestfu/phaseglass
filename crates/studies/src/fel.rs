//! Planar undulator and scaled, one-dimensional high-gain equations.
//! See docs/studies.md for conventions and omitted effects.
use super::*;
pub(crate) fn gamma(mev: f64) -> f64 {
    1. + mev / accelerator::REST_MEV
}
pub(crate) fn resonance_nm(mev: f64, period_mm: f64, k: f64, mrad: f64) -> f64 {
    let g = gamma(mev);
    period_mm * 1e6 * (1. + 0.5 * k * k + (g * mrad * 0.001).powi(2)) / (2. * g * g)
}
fn envelope(detuning: f64, n: f64) -> f64 {
    let a = PI * n * detuning;
    if a.abs() < 1e-9 {
        1.
    } else {
        (a.sin() / a).powi(2)
    }
}
fn orbit(im: &mut Image, n: usize, excursion: f64, progress: f64, magnetic: bool) {
    let gap = 848. / n as f64;
    for i in 0..2 * n {
        let x = 56. + gap * 0.5 * (i as f64 + 0.5);
        for sign in [-1., 1.] {
            let c = if (i % 2 == 0) == (sign < 0.) {
                ICE
            } else {
                GOLD
            };
            let y = 240. + sign * 144.;
            let half = gap * 0.216;
            for a in -(half as i32)..=half as i32 {
                for b in -34i32..=34 {
                    let rim = (half - (a.abs() as f64)).min((34 - b.abs()) as f64);
                    let strength = if rim < 1.3 {
                        0.84
                    } else {
                        0.055 + 0.24 * (0.5 - b as f32 * sign as f32 / 68.).powi(3)
                    };
                    im.add(x as i32 + a, y as i32 + b, c * strength);
                }
            }
            im.light(v(x, y - sign * 26.), half.min(24.), c * 0.29);
        }
    }
    let pos = |t: f64| {
        v(
            56. + 848. * t,
            240. + (TAU * n as f64 * t).cos() * excursion,
        )
    };
    for i in 0..848 {
        let t = i as f64 / 848.;
        let u = pos(t);
        if magnetic {
            let b = (TAU * t * n as f64).cos();
            let c = if b > 0. { ICE } else { GOLD };
            for j in -108..109 {
                im.add(56 + i, 240 + j, c * (0.12 * b.abs()) as f32);
            }
        }
        im.line(
            u,
            pos(t + 1. / 848.),
            if t <= progress {
                WHITE * 2.
            } else {
                WHITE * 0.092
            },
        );
        if i % 3 == 0 && t <= progress {
            im.light(u, 5., ICE * 0.16)
        }
    }
    let pt = pos(progress);
    im.light(pt, 24., ICE * 0.36);
    im.light(pt, 5., WHITE * 5.);
}
pub(crate) fn source(p: &[f64], tune: bool, mode: usize, linked: bool) -> Frame {
    let (e, l, k, theta, n, t) = if tune {
        (p[0], p[1], p[2], p[3], p[4], 1.)
    } else {
        (p[1], p[2], p[3], 0., p[4], p[0] / 100.)
    };
    let nm = resonance_nm(e, l, k, theta);
    let excursion = 1000. * k * l / (TAU * gamma(e));
    let mut im = Image::new();
    let visible = if linked { n.min(12.) } else { n };
    let detune = |x: f64| (x - 0.5) * 8. / n.max(4.);
    let intensity = |x: f64| if n > 0. { envelope(detune(x), n) } else { 0. };
    let spec = tune && mode == 0;
    if n > 0. && spec {
        let c = if (400.0..=700.).contains(&nm) {
            spectrum(nm)
        } else {
            ICE
        };
        for i in 0..960 {
            // Fixed logarithmic axis so tuning changes the line position.
            // Integrate across pixels to resolve narrow high-N spectral lines.
            let a = (0..16)
                .map(|j| {
                    let x = i as f64 + (j as f64 - 7.5) / 16.;
                    let wavelength = 10f64.powf(0.3 + 5. * x / 959.);
                    envelope(nm / wavelength - 1., n)
                })
                .sum::<f64>()
                / 16.;
            for j in -240..240 {
                im.add(
                    i,
                    j + 240,
                    c * (a * 3. * (-(j as f64 / 105.).powi(2)).exp()) as f32,
                );
            }
        }
    } else if n > 0. {
        // Magnify transverse motion, limiting large orbits to the diagram gap.
        orbit(
            &mut im,
            visible as usize,
            (1.65 * excursion).min(97.),
            t,
            !tune && mode == 1,
        )
    }
    let caption = if n == 0. {
        "Increase the length to include a full period."
    } else if spec {
        "Resonance    ·    log wavelength    ·    2 nm to 200 µm"
    } else if visible < n {
        "First 12 periods    ·    magnified motion    ·    spectrum uses all full periods"
    } else {
        "Planar undulator    ·    magnified transverse motion"
    };
    let mut f = Frame::new(
        im,
        caption,
        "Relative frequency · intensity",
        format!("{:.3}×", 1. + detune(0.)),
        format!("{:.3}×", 1. + detune(1.)),
        sample(intensity),
    );
    f = f
        .output("Observed λ · nm", nm)
        .output("Photon energy · eV", 1239.841984 / nm)
        .output("Excursion · µm", excursion)
        .metric("Resonance", format!("{nm:.3} nm"))
        .metric("Photon energy", format!("{:.3} eV", 1239.841984 / nm))
        .metric("Lorentz factor", format!("{:.2}", gamma(e)))
        .metric("Excursion", format!("{excursion:.2} µm"));
    // Gaussian equivalent of the main sinc² lobe for the spectral port.
    if n > 0. {
        f.spectrum = Some(Light::single(
            nm,
            0.886 * nm / (2.35482 * n),
            1.,
            nm * (3. / n).min(0.9),
        ));
    }
    if !tune {
        f = f.metric("Distance", format!("{:.2} mm", l * visible * t))
    }
    f
}
pub fn resonance(p: &[f64], m: usize) -> Frame {
    source(p, true, m, false)
}
pub fn undulator(p: &[f64], m: usize) -> Frame {
    source(p, false, m, false)
}

#[derive(Clone, Copy)]
struct Electron {
    phase: V,
    momentum: f64,
}
#[derive(Clone)]
struct Slice {
    particles: Vec<Electron>,
    current: f64,
    field: V,
}
// Drift by a half step. A short-angle series avoids two trigonometric
// calls per particle and has an omitted cosine term below 1.3e-16 here.
fn phase_step(x: f64) -> V {
    if x.abs() > 0.25 {
        return V::from_angle(x);
    }
    let t = x * x;
    let c = 1. + t * (-0.5 + t * (1. / 24. + t * (-1. / 720. + t * (1. / 40320. - t / 3628800.))));
    let s = x
        * (1.
            + t * (-1. / 6.
                + t * (1. / 120. + t * (-1. / 5040. + t * (1. / 362880. - t / 39916800.)))));
    v(c, s)
}
impl Slice {
    fn bunching(&self) -> V {
        self.particles
            .iter()
            .map(|e| e.phase * v(1., -1.))
            .sum::<V>()
            / self.particles.len() as f64
    }
    fn step(&mut self, h: f64) {
        if self.current == 0. {
            return;
        }
        // Split the drift around an exact frozen-phase exchange step.
        for e in &mut self.particles {
            e.phase = e.phase.rotate(phase_step(e.momentum * h * 0.5));
        }
        let change = self.bunching() * (h * self.current);
        let mid = self.field + change * 0.5;
        for e in &mut self.particles {
            e.momentum -= 2. * h * e.phase.dot(mid * v(1., -1.));
            e.phase = e.phase.rotate(phase_step(e.momentum * h * 0.5));
        }
        self.field += change;
    }
}
fn random(seed: &mut u64) -> f64 {
    *seed = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    (*seed >> 11) as f64 / (1u64 << 53) as f64
}
const H: f64 = 0.1;
struct Evolution {
    slices: Vec<Slice>,
    trace: Vec<f64>,
    fields: Vec<Vec<V>>,
}
fn simulate(p: &[f64], steady: bool, noise: bool) -> Evolution {
    let count = if steady { 1 } else { 256 };
    let mut seed = if noise { p[1] as u64 } else { 2027 };
    let slices: Vec<_> = (0..count)
        .map(|i| {
            let n = if steady { 1280 } else { 64 };
            let particles = (0..n)
                .map(|j| {
                    let phase = if noise {
                        random(&mut seed)
                    } else {
                        (j % 16) as f64 / 16.
                    };
                    let delta = if noise {
                        random(&mut seed) - 0.5
                    } else {
                        ((j / 16) as f64 + 0.5) / (n / 16) as f64 - 0.5
                    };
                    Electron {
                        phase: V::from_angle(TAU * phase),
                        momentum: p[3] + (12f64).sqrt() * delta * p[2],
                    }
                })
                .collect();
            let shape = if steady {
                1.
            } else {
                (-0.5 * ((i as f64 - 48.) / 19.).powi(2)).exp()
            };
            Slice {
                current: 1.,
                particles,
                field: if noise { V::ZERO } else { V::X * p[1] * shape },
            }
        })
        .collect();
    advance(slices, steady, p[0], 1. / H)
}
fn advance(mut slices: Vec<Slice>, steady: bool, z: f64, slip: f64) -> Evolution {
    let count = slices.len();
    let mut trace = vec![];
    let mut fields = Vec::new();
    for j in 0..=(z / H).round() as usize + 1 {
        let y = if steady {
            slices[0].bunching().length()
        } else {
            slices.iter().map(|s| s.field.length_squared()).sum::<f64>() / count as f64
        };
        trace.push(y);
        fields.push(slices.iter().map(|s| s.field).collect());
        let h = (z - j as f64 * H).clamp(0., H);
        if h < 1e-10 {
            break;
        }
        for s in &mut slices {
            s.step(h);
        }
        if !steady {
            // Positive z points toward the bunch head. Translate only the
            // radiation, with zero inflow and open outflow at the mesh ends.
            let shift = h * slip;
            let whole = shift.floor() as usize;
            for i in (0..count).rev() {
                let from =
                    |offset: usize| i.checked_sub(offset).map_or(V::ZERO, |j| slices[j].field);
                slices[i].field = from(whole).lerp(from(whole + 1), shift.fract());
            }
        }
    }
    Evolution {
        slices,
        trace,
        fields,
    }
}
fn collective(p: &[f64], mode: usize, steady: bool, noise: bool) -> Frame {
    display(simulate(p, steady, noise), p[0], mode, steady, None)
}
fn linked_evolution(s: &Setup, d: &line::Drive) -> Evolution {
    let steady = s.study == "bunching";
    let noise = s.study == "sase";
    let shot = s.values[1] as u64;
    let peak = d.profile.peak();
    let count = if steady { 1 } else { 256 };
    let slices = (0..count)
        .map(|i: usize| {
            let bin = if steady {
                Some(peak)
            } else {
                i.checked_sub(24)
                    .and_then(|j| d.profile.slices.get(j))
                    .copied()
            };
            let Some(bin) = bin.filter(|cell| cell.current > 0.) else {
                return Slice {
                    particles: vec![],
                    current: 0.,
                    field: V::ZERO,
                };
            };
            // Preserve each slice's shot when adjacent bins empty or fill.
            let mut seed = (shot << 16) | i as u64;
            let mean = d.offset(bin.energy);
            let rms = bin.spread / (d.rho * (d.energy + accelerator::REST_MEV));
            // A quiet start samples an equal-phase grid at every energy.
            // The SASE branch samples random phases on the same energy grid.
            let levels = if steady { 64 } else { 6 };
            let phases = if steady { 20 } else { 8 };
            let particles = (0..levels * phases)
                .map(|j| {
                    let u = if noise {
                        random(&mut seed)
                    } else {
                        (j % phases) as f64 / phases as f64
                    };
                    let delta = ((j / phases) as f64 - 0.5 * (levels - 1) as f64)
                        * (12. / ((levels * levels - 1) as f64)).sqrt();
                    Electron {
                        phase: V::from_angle(TAU * u),
                        momentum: mean + rms * delta,
                    }
                })
                .collect();
            let shape = if steady {
                1.
            } else {
                (-0.5 * ((i as f64 - 64.) / 12.).powi(2)).exp()
            };
            Slice {
                particles,
                current: bin.current / peak.current,
                field: if noise {
                    V::ZERO
                } else {
                    V::X * (s.values[1] * shape)
                },
            }
        })
        .collect();
    advance(slices, steady, d.distance, d.slip)
}
pub(crate) fn output(s: &Setup, d: &line::Drive) -> Vec<V> {
    linked_evolution(s, d)
        .slices
        .into_iter()
        .map(|s| s.field)
        .collect()
}
pub(crate) fn linked(s: &Setup, d: &line::Drive) -> Frame {
    let steady = s.study == "bunching";
    display(
        linked_evolution(s, d),
        d.distance,
        s.mode,
        steady,
        Some(d.profile.dz / accelerator::C * 1e15),
    )
}
// Zoom only the visible temporal plot. Keep all the open-boundary
// padding in the dynamics, power integral and Fourier transform.
fn window(rows: &[Vec<V>]) -> (f64, f64) {
    let threshold = rows
        .iter()
        .flatten()
        .map(|a| a.length_squared())
        .fold(1e-14, f64::max)
        * 1e-5;
    let mut lo = 255;
    let mut hi = 0;
    for row in rows {
        for (i, a) in row.iter().enumerate() {
            if a.length_squared() > threshold {
                lo = lo.min(i);
                hi = hi.max(i);
            }
        }
    }
    if lo > hi {
        return (0., 255.);
    }
    let left = lo.saturating_sub(5);
    (left as f64, ((hi + 5).min(255) - left) as f64)
}
fn phase_color(angle: f64) -> Color {
    let colors = [
        ICE,
        Color::new(0.31, 0.14, 1.),
        Color::new(0.96, 0.15, 0.28),
        GOLD,
        ICE,
    ];
    let u = (angle / TAU).rem_euclid(1.) * 4.;
    let i = (u as usize).min(3);
    colors[i].lerp(colors[i + 1], (u - i as f64) as f32)
}
fn display(evolution: Evolution, z: f64, mode: usize, steady: bool, fs: Option<f64>) -> Frame {
    let Evolution {
        slices,
        trace,
        fields,
    } = evolution;
    // Radiation may have slipped out of the electron bunch. Measure its
    // peak over the whole window, but sample phase space inside the bunch.
    let peak = slices
        .iter()
        .map(|s| s.field.length_squared())
        .fold(0., f64::max);
    let best = slices
        .iter()
        .filter(|s| s.current > 0.)
        .max_by(|a, b| {
            a.field
                .length_squared()
                .total_cmp(&b.field.length_squared())
        })
        .unwrap();
    let bunch = best.bunching().length();

    let mut im = Image::new();
    let (start, span) = match (fs, steady, mode) {
        (Some(_), false, 0) => window(fields.last_chunk::<1>().unwrap()),
        (Some(_), false, 3) => window(&fields),
        _ => (0., 255.),
    };
    let axis = fs.map_or("Along bunch".to_owned(), |dt| {
        format!("Tail → head  ·  {:.0} fs window", dt * span)
    });
    let caption = if (steady && mode == 0) || (!steady && mode == 1) {
        let scale = best
            .particles
            .iter()
            .map(|e| e.momentum.abs())
            .fold(2., f64::max);
        im.line(v(40., 240.), v(920., 240.), WHITE * 0.08);
        im.line(v(480., 20.), v(480., 460.), WHITE * 0.08);
        for e in &best.particles {
            let point = v(
                480. + 430. * e.phase.y.atan2(e.phase.x) / PI,
                240. - 205. * e.momentum / scale,
            );
            let c = if e.momentum > 0. { GOLD } else { ICE };
            im.light(point, if steady { 1.6 } else { 3. }, c * 2.);
            im.light(point, 8., c * 0.047);
        }
        format!("Phase −π to π    ·    scaled energy ±{scale:.2}    ·    peak slice")
    } else if steady {
        let mut hist = [0.; 128];
        for e in &best.particles {
            let x = (e.phase.y.atan2(e.phase.x) / TAU + 0.5) * 128.;
            hist[(x as usize) % 128] += 1.;
        }
        for i in 0..960 {
            let y = hist[(i * 128 / 320) % 128];
            im.light(v(i as f64, 240.), 7., ICE * (y * 0.003) as f32);
            im.light(v(i as f64, 240.), 31., GOLD * (y * 0.00012) as f32);
        }
        "Longitudinal density    ·    three repetitions of one phase cycle".into()
    } else if mode == 3 {
        // Position along the bunch on the horizontal axis. Interpolate
        // complex amplitudes before converting the field to display color.
        im.map(|x, y| {
            let t = start + x * span / 959.;
            let z = y * (fields.len() - 1) as f64 / 479.;
            let i = (t as usize).min(254);
            let j = z as usize;
            let row = |k: usize| fields[k][i].lerp(fields[k][i + 1], t - i as f64);
            let a = row(j).lerp(row((j + 1).min(fields.len() - 1)), z - j as f64);
            let power = a.length_squared() as f32;
            let c = ICE.lerp(GOLD, (power * 0.45).min(1.));
            c * (power * 3.).sqrt()
        });
        format!(
            "{axis}    ·    pulse power    ·    scaled distance 0 → {:.1} down",
            z
        )
    } else {
        let mut fields: Vec<_> = slices.iter().map(|s| s.field).collect();
        if mode == 2 {
            waves::fft(&mut fields, false);
            fields.rotate_left(128);
        }
        let intensity: Vec<_> = fields.iter().map(|u| u.length_squared()).collect();
        let max = intensity.iter().cloned().fold(1e-14, f64::max);
        let mut last = None;
        for i in 0..928 {
            let t = start + i as f64 * span / 927.;
            let j = (t as usize).min(254);
            let frac = t - j as f64;
            let a = (intensity[j] * (1. - frac) + intensity[j + 1] * frac) / max;
            let e = fields[j].lerp(fields[j + 1], frac);
            let c = if mode == 2 {
                ICE
            } else {
                phase_color(e.y.atan2(e.x))
            };
            for y in -220..220 {
                let u = y as f64 / 82.;
                im.add(i + 16, y + 240, c * (a * 3. * (-u * u).exp()) as f32);
            }
            let pt = v(i as f64 + 16., 432. - a * 385.);
            if let Some(prev) = last {
                im.line(prev, pt, WHITE * 1.6);
            }
            last = Some(pt);
        }
        if mode == 2 {
            "Fourier spectrum    ·    negative to positive detuning    ·    peak normalized".into()
        } else {
            format!("{axis}    ·    hue encodes phase    ·    white trace is relative power")
        }
    };
    let last = *trace.last().unwrap();
    Frame::new(
        im,
        caption,
        if steady {
            "Bunching vs scaled distance"
        } else {
            "Mean scaled power vs distance"
        },
        "0",
        format!("{:.2}", z),
        trace,
    )
    .output("Peak power · scaled", peak)
    .output(
        if steady {
            "Bunching"
        } else {
            "Mean power · scaled"
        },
        last,
    )
    .metric("Bunching", format!("{bunch:.4}"))
    .metric("Peak |A|²", format!("{peak:.5}"))
    .metric(
        if steady {
            "Field amplitude"
        } else {
            "Mean |A|²"
        },
        format!("{:.5}", if steady { peak.sqrt() } else { last }),
    )
}
pub fn bunch(p: &[f64], m: usize) -> Frame {
    collective(p, m, true, false)
}
pub fn seed(p: &[f64], m: usize) -> Frame {
    collective(p, m, false, false)
}
pub fn sase(p: &[f64], m: usize) -> Frame {
    collective(p, m, false, true)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drift_precision() {
        for i in -500..=500 {
            let x = i as f64 / 1000.;
            assert!(phase_step(x).distance(V::from_angle(x)) < 5e-16);
        }
    }
    #[test]
    fn resonance_scaling() {
        let e = 100.;
        let f = |x| resonance_nm(x, 30., 1., 0.);
        assert!((f(e) / f(2. * e + 0.51099895) - 4.).abs() < 1e-10);
    }
    #[test]
    fn exchange_conserves_energy() {
        let s = simulate(&[7., 0.04, 0.1, 0.], true, false);
        let a = &s.slices[0];
        let mean = a.particles.iter().map(|e| e.momentum).sum::<f64>() / a.particles.len() as f64;
        assert!((mean + a.field.length_squared() - 0.04f64.powi(2)).abs() < 1e-10);
        assert!(a.field.length() > 0.25);
    }
    #[test]
    fn fractional_slippage_has_no_wraparound() {
        let mut cells = vec![
            Slice {
                current: 0.,
                particles: vec![],
                field: V::ZERO
            };
            4
        ];
        cells[0].field = V::X;
        cells[3].field = V::Y;
        let result = advance(cells, false, H, 1.5 / H);
        let fields: Vec<_> = result.slices.iter().map(|s| s.field).collect();
        assert_eq!(fields, [V::ZERO, V::X * 0.5, V::X * 0.5, V::ZERO]);
    }
    #[test]
    fn unseeded_noise_grows() {
        let t = simulate(&[5., 5., 0., 0.], false, true);
        assert!(t.trace[50] > 10. * t.trace[1]);
    }
}
