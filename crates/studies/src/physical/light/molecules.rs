use super::*;
fn molecule(im: &mut Image, center: V, mode: u8, phase: f64, tilt: f64, scale: f64, yaw: f64) {
    let (s, c) = phase.to_radians().sin_cos();
    let axis = V::from_angle(tilt.to_radians());
    let stretch = if mode == 1 { s * 27. } else { 0. };
    let delta = match mode {
        2 => axis.perp() * s * 16.,
        3 => axis * c * 14.,
        _ => V::ZERO,
    };
    let middle = center - delta * scale * (32. / 12.);
    let mut atoms = vec![(middle, 42. * scale, ICE, 0.)];
    for sign in [-1., 1.] {
        let arm = sign * (145. + stretch) * scale;
        let z = arm * yaw.to_radians().sin();
        let depth = 850. / (850. - z);
        let outer = center + (axis * arm * yaw.to_radians().cos() + delta * scale) * depth;
        atoms.push((outer, 51. * scale * depth, RED, z));
        for j in -7..=7 {
            let d = (outer - middle).normalize().perp() * j as f64 * scale;
            im.line(
                middle + d,
                outer + d,
                WHITE * (0.08 + gauss(j as f64 / 3.) as f32 * 0.52),
            );
        }
    }
    atoms.sort_by(|a, b| a.3.total_cmp(&b.3));
    for (p, r, c, z) in atoms {
        bead(im, p, r, c * (1. + z as f32 / 470.));
    }
}
pub(super) fn solve(
    key: &str,
    p: &[f64],
    im: Option<&mut Image>,
    input: Option<&Light>,
) -> ResultLight {
    match key {
        "vibrations" => {
            let [phase, m, tilt, yaw] = params(p);
            let (name, k) = match m as i32 {
                1 => ("Symmetric stretch · Raman active", 1333.),
                2 => ("Bend · IR active", 667.),
                _ => ("Asymmetric stretch · IR active", 2349.),
            };
            if let Some(im) = im {
                molecule(im, CENTER - v(0., 25.), m as u8, phase, tilt, 1.15, yaw);
                for (i, time) in [0., 90., 180., 270.].iter().enumerate() {
                    molecule(
                        im,
                        v(
                            if i % 2 == 0 { 115. } else { 845. },
                            if i < 2 { 110. } else { 310. },
                        ),
                        m as u8,
                        *time,
                        tilt,
                        0.41,
                        yaw,
                    );
                }
            }
            ResultLight::new(
                Light::single(1e7 / k, 45., 1., 1200.),
                format!("CO₂ · {name} · mode frequency"),
                &[
                    ("Wavenumber · cm⁻¹", k),
                    ("Period · fs", 1e10 / (C * k)),
                    ("Energy · eV", HC * k / 1e7),
                ],
            )
        }
        "infrared" => {
            let [depth, kind, w] = params(p);
            let (name, lines) = library(3 + kind as usize);
            let mut s = input
                .cloned()
                .unwrap_or_else(|| Light::thermal(0., [2000., 17000.]));
            filter(&mut s, lines, depth, w * 0.01);
            if let Some(im) = im {
                for (i, &(nm, k)) in lines.iter().enumerate() {
                    let y = 112. + i as f64 * 210. / (lines.len() - 1) as f64;
                    let c = GOLD.lerp(RED, (nm / 16000.) as f32);
                    photon(im, v(40., y), v(335., y), c, depth);
                    photon(
                        im,
                        v(626., y),
                        v(910., y),
                        c * (-k * depth).exp() as f32,
                        depth,
                    );
                    if kind == 1. {
                        molecule(im, v(480., y), 3 - i as u8, depth * 55., 12., 0.54, 0.);
                    } else {
                        for x in [-1., 1.] {
                            let a = v(480., y - 18.);
                            let b = a + v(x * 46., 35. + 8. * (depth * 2.).sin());
                            im.beam(a, b, WHITE * 0.55);
                            bead(im, b, 14., ICE);
                        }
                        bead(im, v(480., y - 18.), 27., RED);
                    }
                }
            }
            ResultLight::new(
                s,
                format!("{name} · incident and transmitted bands"),
                &[
                    ("Band transmission · %", 100. * (-depth).exp()),
                    (
                        "Strongest band · nm",
                        lines.iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0,
                    ),
                ],
            )
        }
        "raman" => {
            let [pump, k, t] = params(p);
            let n = 1e7 / pump;
            let a = 1e7 / (n + k);
            let b = 1e7 / (n - k);
            let ratio = (b / a).powi(4) * (-HC * k * 1e-7 / (KB * t)).exp();
            let mut s = Light::emission([a * 0.97, b * 1.03]);
            s.lines = vec![[a, 0.3, ratio], [pump, 0.3, 3.], [b, 0.3, 1.]];
            if let Some(im) = im {
                photon(im, v(40., 218.), v(326., 218.), tint(pump), 0.);
                molecule(im, v(435., 218.), 1, t * 0.3, -44., 0.7, 0.);
                for (i, &[nm, _, h]) in s.lines.iter().enumerate() {
                    photon(
                        im,
                        v(532., 218.),
                        v(904., 65. + 150. * i as f64),
                        tint(nm) * h.sqrt() as f32,
                        0.,
                    );
                }
            }
            ResultLight::new(
                s,
                "Anti-Stokes · Rayleigh · Stokes",
                &[
                    ("Stokes · nm", b),
                    ("Anti-Stokes · nm", a),
                    ("Anti/Stokes", ratio),
                ],
            )
        }
        "rotationco" => {
            let [phase, j, tilt] = params(p);
            let k = 2. * 1.9225 * (j + 1.);
            let nm = 1e7 / k;
            if let Some(im) = im {
                let center = v(319., 213.);
                let path = v(179., 179. * tilt.to_radians().cos());
                ring(im, center, path, ICE * 0.45);
                let d = V::from_angle(phase.to_radians()) * path;
                let z = phase.to_radians().sin() * tilt.to_radians().sin();
                im.beam(center - d * 0.75, center + d, WHITE * 0.49);
                let mut atoms = [
                    (center + d, 46. - 9. * z, ICE),
                    (center - d * 0.75, 52. + 9. * z, RED),
                ];
                if z < 0. {
                    atoms.reverse();
                }
                for (p, r, c) in atoms {
                    bead(im, p, r, c);
                }
                photon(im, v(600., 212.), v(914., 212.), GOLD, phase / 360.);
            }
            ResultLight::new(
                Light::single(nm, nm * 0.00023, 1., nm * 0.04),
                format!("CO · J = {} → {j} · microwave false color", j + 1.),
                &[
                    ("Frequency · GHz", C * k * 1e-4),
                    ("Wavelength · mm", nm * 1e-6),
                ],
            )
        }
        _ => {
            let quick = key == "fluorescence";
            let t = p[0];
            let decay = |x: f64| {
                if quick {
                    (-x / p[1]).exp()
                } else {
                    (1. - p[1] / 100.) * (-x / 1.8).exp() + p[1] / 100. * (-x / p[2]).exp()
                }
            };
            let nm = if quick { HC / (HC / p[2] - p[3]) } else { 528. };
            let gain = decay(t);
            if let Some(im) = im {
                luminescence(im, p, nm, gain, quick);
            }
            let (name, d, end) = if quick {
                ("Fluorescence", 40., "40 ns")
            } else {
                ("Afterglow", 100., "100 s")
            };
            ResultLight::new(
                Light::single(nm, 18., gain, 130.),
                name,
                &[("Emission · nm", nm), ("Remaining · %", 100. * gain)],
            )
            .chart("Relative emission", "0", end, sample(|u| decay(u * d)))
        }
    }
}

// Cuvette under pulsed excitation and a crystalline lattice with
// interleaved fast/slow sites. Emission is linear in population.
fn luminescence(im: &mut Image, p: &[f64], nm: f64, gain: f64, quick: bool) {
    let c = tint(nm);
    if quick {
        let delay = p[0];
        let pump = tint(p[2]) * (-10. * delay).exp() as f32;
        im.map(|x, y| {
            let q = v(x - 480., y - 210.);
            let r = (q / v(168., 30.)).length();
            let side = (q.x / 168.).abs();
            if side > 1. || q.y.abs() > 135. + 30. * (1. - side * side).sqrt() {
                return Color::ZERO;
            }
            let path = (1. - side * side).sqrt();
            let exc = (-0.006 * (168. + q.x)).exp() * gauss(q.y / 46.);
            let glow = path * gain * (0.07 + 1.9 * exc);
            let highlight =
                0.12 * gauss((side - 0.9) / 0.018) + 0.03 * gauss((side - 0.85) / 0.075);
            c * glow as f32 + WHITE * highlight as f32 + ICE * (0.008 * (1. + r)) as f32
        });
        for y in [75., 115., 338., 345.] {
            ring(im, v(480., y), v(168., 30.), ICE * 0.47);
        }
        for x in [312., 648.] {
            im.line(v(x, 75.), v(x, 345.), ICE * 0.7);
        }
        im.beam(v(24., 210.), v(474., 210.), pump);
        for i in 1..=950 {
            let a = noise(i * 3) * TAU;
            let r = noise(i * 3 + 1).sqrt() * 154.;
            let pt = v(
                480. + r * a.cos(),
                226. + r * a.sin() * 0.15 + (noise(3 * i + 2) - 0.5) * 210.,
            );
            im.stellar(pt, c * (gain * gauss((pt.y - 210.) / 64.) * 1.8) as f32);
        }
        for i in 0..5 {
            photon(
                im,
                v(615., 210.),
                v(889., 70. + 70. * i as f64),
                c * gain as f32,
                delay * 0.2,
            );
        }
    } else {
        let weights = [
            (1. - p[1] * 0.01) * (-p[0] / 1.8).exp(),
            p[1] * 0.01 * (-p[0] / p[2]).exp(),
        ];
        let u = v(30., -7.);
        let w = v(17., 15.);
        for j in -7..=7 {
            for i in -8..=8 {
                let a = v(480., 216.) + u * i as f64 + w * j as f64;
                let k = ((i + j) & 1) as usize;
                let pop = weights[k] as f32;
                if i < 8 {
                    im.line(a, a + u, ICE * 0.08);
                }
                if j < 7 {
                    im.line(a, a + w, ICE * 0.08);
                }
                if k == 0 {
                    ring(im, a, V::splat(4.), ICE * 0.19);
                }
                im.stellar(a, ICE * 0.12 + c * pop * 5.);
                im.light(a, 9., c * pop * 0.74);
            }
        }
    }
}
