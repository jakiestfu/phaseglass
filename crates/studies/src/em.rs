//! Field lines integrate the normalized vector field. Spacing is illustrative.
use super::*;
use electromagnetism as physics;
use glam::DVec3 as P;
const W: usize = 241;
const H: usize = 121;
const VIOLET: Color = Color::new(0.34, 0.13, 1.);
const CORAL: Color = Color::new(1., 0.105, 0.047);
fn px(p: V) -> V {
    v(480. + p.x * 4000., 240. - p.y * 4000.)
}
fn point(x: f64, y: f64) -> V {
    v((x - 480.) / 4000., (240. - y) / 4000.)
}
struct Grid(Vec<(V, f64)>);
impl Grid {
    fn at(&self, q: V) -> (V, f64) {
        let p = (q * 0.25).clamp(V::ZERO, v(239.99999, 119.99999));
        let n = p.x as usize + W * p.y as usize;
        let interp = |i: usize| {
            let a = self.0[i];
            let b = self.0[i + 1];
            (a.0.lerp(b.0, p.x.fract()), a.1 + (b.1 - a.1) * p.x.fract())
        };
        let (a, u) = interp(n);
        let (b, w) = interp(n + W);
        (a.lerp(b, p.y.fract()), u + (w - u) * p.y.fract())
    }
    fn direction(&self, p: V) -> V {
        self.at(p).0.normalize_or_zero() * v(1., -1.)
    }
    fn trace(&self, im: &mut Image, start: V, sign: f64, c: Color) {
        let mut p = start;
        for i in 0..490 {
            let step = self.direction(p);
            let next = p + self.direction(p + step * sign * 1.25) * (2.5 * sign);
            if (next - p).length() < 0.1 || step.dot(self.direction(next)) < 0. {
                break;
            }
            im.line(p, next, c * 0.62);
            if i % 55 == 23 {
                im.arrow(p - step * 4., step * 8., c * 1.4);
            }
            p = next;
            if !(0.0..960.).contains(&p.x)
                || !(0.0..480.).contains(&p.y)
                || (i > 10 && p.distance(start) < 2.6)
            {
                break;
            }
        }
    }
}
pub fn field(s: &Setup) -> Frame {
    let p = &s.values;
    let electric = s.study == "charges";
    let coil = (s.study == "solenoid")
        .then(|| physics::Coil::new(p[1] as usize, p[2] * 0.001, p[3] * 0.001, p[0]));
    let positions = if electric {
        [v(p[2], p[3]) * 0.001, v(p[4], p[5]) * 0.001]
    } else {
        [V::ZERO; 2]
    };
    let rot = V::from_angle(p[0].to_radians());
    let evaluate = |r: V| {
        if electric {
            let (a, phi) = physics::charge(r - positions[0], p[0] * 1e-9, 0.003);
            let (b, psi) = physics::charge(r - positions[1], p[1] * 1e-9, 0.003);
            (a + b, phi + psi)
        } else {
            let b = if let Some(coil) = &coil {
                coil.field(r)
            } else {
                rot.rotate(physics::dipole(v(rot.x, -rot.y).rotate(r), p[1], 0.01))
            };
            (b, b.length() * 1000.)
        }
    };
    let mut grid = Grid(vec![(V::ZERO, 0.); W * H]);
    let fill = |start: usize, rows: &mut [(V, f64)]| {
        for (j, cell) in rows.iter_mut().enumerate() {
            let i = start + j;
            *cell = evaluate(point((i % W) as f64 * 4., (i / W) as f64 * 4.));
        }
    };
    if coil.is_some() {
        std::thread::scope(|scope| {
            for (i, chunk) in grid.0.chunks_mut(W * 16).enumerate() {
                scope.spawn(move || fill(i * W * 16, chunk));
            }
        });
    } else {
        fill(0, &mut grid.0)
    }
    let mut im = Image::new();
    let mode = s.mode;
    im.map(|x, y| {
        let (field, potential) = grid.at(v(x, y));
        let amp = if electric {
            field.length() / 28000.
        } else {
            field.length() / 0.001
        };
        let scalar = if electric {
            potential / 1200.
        } else {
            field.x / 0.001
        };
        let color = VIOLET
            .lerp(ICE, (0.5 - 0.5 * scalar.tanh()) as f32)
            .lerp(CORAL, (0.5 + 0.5 * scalar.tanh()) as f32);
        let a = if mode == 2 && electric {
            scalar.abs()
        } else {
            amp
        };
        let level = (1. + a).ln();
        let contour = if mode == 2 {
            (-130. * (level * 8.).sin().powi(2)).exp() * 0.45
        } else {
            0.
        };
        color * (level * (if mode == 2 { 0.65 } else { 0.19 }) + contour * level.min(1.)) as f32
    });
    if mode == 1 {
        for i in 0..32 {
            for j in 0..16 {
                let q = v(15. + i as f64 * 30., 15. + j as f64 * 30.);
                let d = grid.direction(q);
                if d != V::ZERO {
                    im.arrow(q - 9. * d, d * 18., WHITE * 0.67);
                }
            }
        }
    }
    if electric {
        for (j, pos) in positions.iter().enumerate() {
            let center = px(*pos);
            if mode == 0 && p[j] != 0. {
                for i in 0..32 {
                    let a = V::from_angle((i as f64 + 0.5) * TAU / 32.);
                    grid.trace(
                        &mut im,
                        center + a * 15.,
                        p[j].signum(),
                        if p[j] < 0. { ICE } else { GOLD },
                    );
                }
            }
            let color = if p[j] > 0. {
                CORAL
            } else if p[j] < 0. {
                ICE
            } else {
                WHITE * 0.1
            };
            im.light(center, 28., color * 0.6);
            im.light(center, 12., color * 1.1);
            im.map(|x, y| {
                let d = (v(x, y) - center).abs();
                if d.length() < 12.
                    && p[j] != 0.
                    && ((d.x < 6. && d.y < 1.1) || (p[j] > 0. && d.y < 6. && d.x < 1.1))
                {
                    WHITE * 4.
                } else {
                    Color::ZERO
                }
            });
        }
    } else if coil.is_some() {
        let r = p[2] * 4.;
        let length = p[3] * 4.;
        if mode == 0 && p[0] != 0. {
            for i in -14..=14 {
                let start = v(480., 240. + i as f64 * r / 15.);
                for sign in [-1., 1.] {
                    grid.trace(&mut im, start, sign, ICE);
                }
            }
        }
        for i in 0..p[1] as usize {
            for sign in [-1., 1.] {
                let pt = v(
                    480. + length * ((i as f64 + 0.5) / p[1] - 0.5),
                    240. + sign * r,
                );
                im.light(pt, 8., GOLD * 0.54);
                im.light(pt, 3., WHITE * 1.7);
            }
        }
    } else if mode == 0 {
        for dir in [-1., 1.] {
            for i in 0..44 {
                let r = 9. + (i as f64 / 43.).powf(2.2) * 455.;
                let start = v(480., 240.) + rot.perp() * v(1., -1.) * (r * dir);
                if (0.0..480.).contains(&start.y) {
                    grid.trace(&mut im, start, 1., ICE);
                    if r > 85. {
                        grid.trace(&mut im, start, -1., ICE);
                    }
                }
            }
        }
    }
    let row = s.section.unwrap_or(0.5) * 480.;
    let center = evaluate(point(480., row));
    let plot = if electric {
        "Potential · V"
    } else {
        "Field magnitude · mT"
    };
    Frame::new(
        im,
        format!(
            "240 × 120 mm    ·    horizontal section at y = {:.1} mm",
            (240. - row) * 0.25
        ),
        plot,
        "−120 mm",
        "120 mm",
        sample(|u| evaluate(point(u * 960., row)).1),
    )
    .output(
        if electric {
            "Center · V/m"
        } else {
            "Center · mT"
        },
        if electric {
            center.0.length()
        } else {
            center.1
        },
    )
    .metric(
        "At section center",
        if electric {
            format!("{:.1} V/m", center.0.length())
        } else {
            format!("{:.4} mT", center.1)
        },
    )
}
fn trajectory(p: &[f64], mode: usize, kind: &str) -> Frame {
    let b = p[1] * 0.001;
    let time = p[0] * 1e-6;
    let crossed = kind == "crossed";
    let trap = (kind == "trap").then(|| physics::Trap::new(b, p[2], 0.01).unwrap());
    let e = if crossed { p[2] * 1000. } else { 0. };
    let pos = |t: f64| {
        if let Some(trap) = &trap {
            trap.position(t, p[3] * 0.001, p[4] * 0.001, 0.004)
        } else if crossed {
            physics::orbit(b, e, p[3] * 1000., 0., t)
        } else {
            physics::orbit(b, 0., p[2] * 1000., p[3] * 1000., t)
        }
    };
    let duration = if crossed {
        6e-6
    } else if trap.is_some() {
        16e-6
    } else {
        8e-6
    };
    let project = |q: P, t: f64| {
        if crossed {
            return v(
                q.x - if mode == 0 {
                    e / b * duration / 2.
                } else {
                    e / b * t
                },
                -q.y,
            );
        }
        if mode == 1 {
            return v(q.x, -q.y);
        }
        let a = p[p.len() - 2].to_radians();
        let h = p[p.len() - 1].to_radians();
        let u = V::from_angle(a).rotate(q.truncate());
        v(q.z * h.cos() + u.y * h.sin(), -u.x)
    };
    let span = (0..=800)
        .map(|i| {
            let t = duration * i as f64 / 800.;
            let a = project(pos(t), t).abs();
            (a.x * 0.5).max(a.y)
        })
        .fold(0.002, f64::max);
    let scale = 199. / span;
    let screen = |t: f64| v(480., 240.) + project(pos(t), t) * scale;
    let mut im = Image::new();
    for i in -20..=20 {
        let off = i as f64 * 48.;
        let c = if i == 0 { ICE * 0.07 } else { ICE * 0.005 };
        im.line(v(480. + off, 0.), v(480. + off, 480.), c);
        im.line(v(0., 240. + off), v(960., 240. + off), c);
    }
    let count = 2200;
    for i in 0..count {
        let t = duration * i as f64 / count as f64;
        let a = screen(t);
        let b = screen(t + duration / count as f64);
        let u = (t / time.max(1e-14)).min(1.) as f32;
        let col = VIOLET.lerp(ICE, (u * 1.6).min(1.)).lerp(GOLD, u.powi(5));
        if t <= time {
            im.line(a, b, col * 1.4);
            if i % 3 == 0 {
                im.light(a, 4., col * 0.14);
                im.light(a, 13., col * 0.014);
            }
        } else {
            im.line(a, b, ICE * 0.026);
        }
    }
    let now = screen(time);
    im.light(now, 19., GOLD * 0.37);
    im.light(now, 4., WHITE * 5.);
    let mut f = Frame::new(
        im,
        format!(
            "Proton    ·    faint path is the continuation    ·    {:.1} mm high",
            480000. / scale
        ),
        if crossed {
            "Lab y · mm"
        } else {
            "Axial position · mm"
        },
        "0 µs",
        format!("{:.0} µs", duration * 1e6),
        sample(|u| {
            let q = pos(duration * u);
            1000. * if crossed { q.y } else { q.z }
        }),
    )
    .marker(time / duration)
    .output("X · mm", 1000. * pos(time).x)
    .output("Y · mm", 1000. * pos(time).y)
    .output("Z · mm", 1000. * pos(time).z)
    .output("Cyclotron · MHz", physics::QM * b / TAU * 1e-6)
    .metric(
        "Free cyclotron",
        format!("{:.3} MHz", physics::QM * b / TAU * 1e-6),
    );
    if crossed {
        f = f.metric("E/B drift", format!("{:.2} km/s", e / b * 0.001));
    }
    if let Some(trap) = trap {
        f = f
            .metric("Axial", format!("{:.2} kHz", trap.axial / TAU * 1e-3))
            .metric("Magnetron", format!("{:.2} kHz", trap.slow / TAU * 1e-3));
    }
    f
}
pub fn cyclotron(p: &[f64], mode: usize) -> Frame {
    trajectory(p, mode, "cyclotron")
}
pub fn crossed(p: &[f64], mode: usize) -> Frame {
    trajectory(p, mode, "crossed")
}
pub fn trap(p: &[f64], mode: usize) -> Frame {
    trajectory(p, mode, "trap")
}
pub fn induction(p: &[f64], mode: usize) -> Frame {
    let t = p[0] * 0.001;
    let field = |t| physics::induction(p[1] * 0.001, p[3] * 0.001, p[4], p[2], t);
    let (flux, emf) = field(t);
    let phase = t * TAU * p[2];
    let mut im = Image::new();
    if mode == 0 {
        let r = p[3] * 2.2;
        // Positive axial induction points up. Arrow length encodes the
        // instantaneous field and the direction flips at flux zero-crossings.
        let field = p[1] * phase.cos();
        if field.abs() > 0.001 {
            let d = v(0., -field.signum() * (19. + 1.26 * field.abs()));
            for i in -6..=6 {
                let x = i as f64 / 7.;
                let pos = v(480. + r * x, 240.);
                let c = ICE * (field.abs() / 32.) as f32;
                im.arrow(pos - d, d * 2., c);
                for j in 0..32 {
                    im.light(
                        pos + d * (j as f64 / 16. - 1.),
                        (r * 0.092).max(3.),
                        c * 0.028,
                    );
                }
            }
        }
        for j in 0..(p[4] as usize).min(16) {
            let at = |u: f64| {
                v(
                    480. + r * u.cos(),
                    240. - r * 0.43 * u.sin() + j as f64 * 2. - p[4].min(16.),
                )
            };
            for i in 0..500 {
                let u = TAU * i as f64 / 500.;
                im.line(
                    at(u),
                    at(u + TAU / 500.),
                    GOLD * ((1. - u.sin() as f32) * 0.3 + 0.07),
                );
            }
            if j == 0 && emf.abs() > 1e-8 {
                for i in 0..8 {
                    let u = i as f64 * PI / 4.;
                    im.arrow(
                        at(u),
                        (at(u + 0.001) - at(u)).normalize() * emf.signum() * 14.,
                        WHITE * 3.,
                    );
                }
            }
        }
    } else {
        for (index, color) in [ICE, GOLD].into_iter().enumerate() {
            let at = |x: f64| {
                v(
                    40. + x * 880.,
                    240. - 154. * (TAU * x - index as f64 * PI / 2.).cos(),
                )
            };
            for i in 0..880 {
                let a = at(i as f64 / 880.);
                im.line(a, at((i + 1) as f64 / 880.), color);
                if i % 4 == 0 {
                    im.light(a, 6., color * 0.12);
                }
            }
            im.light(at((t * p[2]).fract()), 6., color * 4.);
        }
    }
    Frame::new(
        im,
        if mode == 0 {
            "Axial B and induced circulation    ·    schematic winding"
        } else {
            "One cycle    ·    blue flux linkage    ·    gold emf    ·    normalized"
        },
        "Induced emf · V",
        "0 ms",
        "50 ms",
        sample(|x| field(x * 0.05).1),
    )
    .marker(t / 0.05)
    .output("EMF · V", emf)
    .output("Flux linkage · mWb", flux * 1000.)
    .metric("Flux linkage", format!("{:.2} mWb", flux * 1000.))
    .metric("EMF", format!("{emf:.3} V"))
}
