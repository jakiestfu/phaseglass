//! Incoherent 2D geometric optics. No dependency on windowing or rendering.
use optics::*;

const EPS: f64 = 1e-10;
const MAX_SEGMENTS: usize = 50_000;

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    /// Outward unit normal of the intersected face.
    pub normal: V,
    pub element: usize,
    pub point: V,
    pub incidence: Radians,
    pub tir: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct Segment {
    /// Incoming segment at the previous interface, or None at a source.
    pub parent: Option<usize>,
    pub start: V,
    pub direction: V,
    pub hit: Option<Hit>,
    pub wavelength: Metres,
    pub power: Watts,
    pub source: usize,
    pub fraction: f64,
    pub secondary: bool,
}
#[derive(Default)]
pub struct Reading {
    pub watts: f64,
    pub spectrum: [f64; 31],
    /// Extremal sampled hit coordinates along the detector, metres.
    pub extent: Option<(f64, f64)>,
}
#[derive(Default)]
pub struct Trace {
    pub segments: Vec<Segment>,
    pub readings: Vec<Reading>,
    pub emitted: f64,
    pub escaped: f64,
    pub blocked: f64,
    pub unresolved: f64,
}
impl Trace {
    pub fn detected(&self) -> f64 {
        self.readings.iter().map(|r| r.watts).sum()
    }
}

#[derive(Clone, Copy)]
struct Ray {
    parent: Option<usize>,
    origin: V,
    dir: V,
    // s and p powers, initially equal. Their bases are fixed by the bench plane.
    sp: V,
    depth: usize,
    secondary: bool,
}
struct Face {
    id: usize,
    start: V,
    edge: V,
    normal: V,
}
impl Face {
    fn intersect(&self, r: Ray) -> Option<f64> {
        let cross = r.dir.perp_dot(self.edge);
        if cross.abs() < 1e-15 {
            return None;
        }
        let delta = self.start - r.origin;
        let distance = delta.perp_dot(self.edge) / cross;
        let u = delta.perp_dot(r.dir) / cross;
        (distance > EPS && (0.0..=1.0).contains(&u)).then_some(distance)
    }
}

fn boundaries(bench: &Bench) -> Result<Vec<Face>, String> {
    let mut faces = Vec::new();
    let mut solids: Vec<Vec<V>> = vec![];
    for (id, e) in bench.elements.iter().enumerate() {
        if matches!(e.part, Part::Source(_)) {
            continue;
        }
        let points = e.vertices();
        if e.part.material().is_some() {
            // Separating axis test. A surface always separates a single solid from air.
            for other in &solids {
                if !separated(&points, other) && !separated(other, &points) {
                    return Err("Separate the glass elements to leave an air gap.".into());
                }
            }
            solids.push(points.clone());
        }
        let count = if points.len() == 2 { 1 } else { points.len() };
        for i in 0..count {
            let start = points[i];
            let edge = points[(i + 1) % points.len()] - start;
            faces.push(Face {
                id,
                start,
                edge,
                normal: -edge.perp().normalize(),
            });
        }
    }
    Ok(faces)
}
fn separated(a: &[V], b: &[V]) -> bool {
    a.iter().enumerate().any(|(i, &p)| {
        let n = -(a[(i + 1) % a.len()] - p).perp().normalize();
        b.iter().all(|&q| (q - p).dot(n) > EPS)
    })
}

/// Normal points into the incident medium. Returns transmitted direction and
/// Fresnel power reflectances (s,p), or None for total internal reflection.
fn refract(dir: V, normal: V, n1: f64, n2: f64) -> Option<(V, V)> {
    if n1 == n2 {
        return Some((dir, V::ZERO));
    }
    let ci = (-dir.dot(normal)).clamp(0., 1.);
    let ratio = n1 / n2;
    let ct2 = 1. - ratio * ratio * (1. - ci * ci);
    if ct2 <= 0. {
        return None;
    }
    let ct = ct2.sqrt();
    let rs = (n1 * ci - n2 * ct) / (n1 * ci + n2 * ct);
    let rp = (n2 * ci - n1 * ct) / (n2 * ci + n1 * ct);
    Some((
        (dir * ratio + normal * (ratio * ci - ct)).normalize(),
        v(rs * rs, rp * rp),
    ))
}

/// Trace all emitters in deterministic order. Power is time-averaged in watts.
/// Unresolved power includes all samples pruned by depth, power or segment limits.
pub fn trace(bench: &Bench) -> Result<Trace, String> {
    bench.validate()?;
    if bench.is_wave() {
        return Err("Double slits require the wave-optics solver.".into());
    }
    let faces = boundaries(bench)?;
    let mut out = Trace {
        readings: bench.elements.iter().map(|_| Reading::default()).collect(),
        ..Trace::default()
    };
    let mut stack = Vec::new();
    for (source, emitter) in bench.elements.iter().enumerate() {
        let Part::Source(beam) = emitter.part else {
            continue;
        };
        let power = beam.drive.average().0;
        out.emitted += power;
        let bins = if beam.spectrum == Spectrum::White {
            31
        } else {
            1
        };
        for bin in 0..bins {
            let wavelength = match beam.spectrum {
                Spectrum::Line(l) => l,
                Spectrum::White => Metres((400. + 10. * bin as f64) * 1e-9),
            };
            // Trapezoid weights integrate a uniform transverse line, including its edges.
            for i in 0..beam.samples {
                let last = beam.samples - 1;
                let (u, weight) = if last == 0 {
                    (0., 1.)
                } else {
                    (
                        2. * i as f64 / last as f64 - 1.,
                        if i == 0 || i == last {
                            0.5 / last as f64
                        } else {
                            1. / last as f64
                        },
                    )
                };
                let initial = power * weight / bins as f64;
                stack.push(Ray {
                    parent: None,
                    origin: emitter.at + emitter.axis().perp() * (u * beam.diameter.0 / 2.),
                    dir: V::from_angle(emitter.angle.0 + u * beam.half_angle.0),
                    sp: V::splat(initial / 2.),
                    depth: 0,
                    secondary: false,
                });
                propagate(
                    bench, &faces, &mut stack, source, wavelength, initial, &mut out,
                );
            }
        }
    }
    Ok(out)
}

/// Follow a single launch sample and all of its reflected/transmitted children.
/// The stack is reused across samples and drained even when the budget is exhausted.
fn propagate(
    bench: &Bench,
    faces: &[Face],
    stack: &mut Vec<Ray>,
    source: usize,
    wavelength: Metres,
    initial: f64,
    out: &mut Trace,
) {
    while let Some(ray) = stack.pop() {
        let watts = ray.sp.element_sum();
        if watts == 0. {
            continue;
        }
        if watts < initial * 1e-7 || ray.depth >= 80 || out.segments.len() >= MAX_SEGMENTS {
            out.unresolved += watts;
            continue;
        }
        let nearest = faces
            .iter()
            .filter_map(|f| f.intersect(ray).map(|t| (t, f)))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let mut seg = Segment {
            parent: ray.parent,
            start: ray.origin,
            direction: ray.dir,
            hit: None,
            wavelength,
            power: Watts(watts),
            source,
            fraction: watts / initial,
            secondary: ray.secondary,
        };
        let Some((distance, face)) = nearest else {
            out.escaped += watts;
            out.segments.push(seg);
            continue;
        };
        let e = &bench.elements[face.id];
        let p = ray.origin + distance * ray.dir;
        let exiting = ray.dir.dot(face.normal) > 0.;
        let normal = if exiting { -face.normal } else { face.normal };
        let reflected = ray.dir - 2. * ray.dir.dot(normal) * normal;
        let mut hit = Hit {
            normal: face.normal,
            element: face.id,
            point: p,
            incidence: Radians((-ray.dir.dot(normal)).clamp(0., 1.).acos()),
            tir: false,
        };
        let next = Ray {
            parent: Some(out.segments.len()),
            origin: p,
            depth: ray.depth + 1,
            ..ray
        };
        let h = (p - e.at).dot(e.axis().perp());
        match &e.part {
            Part::Mirror => stack.push(Ray {
                dir: reflected,
                ..next
            }),
            Part::Splitter { reflectance: r } => {
                stack.push(Ray {
                    dir: reflected,
                    sp: ray.sp * *r,
                    ..next
                });
                stack.push(Ray {
                    sp: ray.sp * (1. - r),
                    ..next
                });
            }
            Part::Prism(m) | Part::Guide { material: m, .. } => {
                let n = m.index(wavelength);
                let (n1, n2) = if exiting { (n, 1.) } else { (1., n) };
                if let Some((dir, r)) = refract(ray.dir, normal, n1, n2) {
                    stack.push(Ray {
                        dir: reflected,
                        sp: ray.sp * r,
                        secondary: true,
                        ..next
                    });
                    stack.push(Ray {
                        dir,
                        sp: ray.sp * (V::ONE - r),
                        ..next
                    });
                } else {
                    hit.tir = true;
                    stack.push(Ray {
                        dir: reflected,
                        ..next
                    });
                }
            }
            Part::Lens { focal } => {
                // Paraxial thin lens: change transverse slope in the travel frame.
                let forward = -normal;
                let tangent = forward.perp();
                let slope =
                    ray.dir.dot(tangent) / ray.dir.dot(forward) - (p - e.at).dot(tangent) / focal.0;
                stack.push(Ray {
                    dir: (forward + tangent * slope).normalize(),
                    ..next
                });
            }
            Part::Aperture { opening } => {
                if opening.0 > 0. && h.abs() <= opening.0 / 2. {
                    stack.push(next)
                } else {
                    out.blocked += watts
                }
            }
            Part::Detector => {
                let meter = &mut out.readings[face.id];
                meter.watts += watts;
                let bin = ((wavelength.0 * 1e9 - 400.) / 10.).round().clamp(0., 30.) as usize;
                meter.spectrum[bin] += watts;
                let (lo, hi) = meter.extent.unwrap_or((h, h));
                meter.extent = Some((lo.min(h), hi.max(h)));
            }
            Part::Source(_) | Part::DoubleSlit(_) => unreachable!(),
        }
        seg.hit = Some(hit);
        out.segments.push(seg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fresnel_normal_and_brewster() {
        let (_, r) = refract(V::X, -V::X, 1., 1.5).unwrap();
        assert!((r - V::splat(0.04)).length() < 1e-14);
        let (t, r) = refract(V::from_angle(1.5f64.atan()), -V::X, 1., 1.5).unwrap();
        assert!(r.y < 1e-25);
        assert!((t.y * 1.5 - 1.5f64.atan().sin()).abs() < 1e-13);
    }
    #[test]
    fn critical_angle() {
        let a = (1.0f64 / 1.5).asin();
        assert!(refract(V::from_angle(a - 1e-6), -V::X, 1.5, 1.).is_some());
        assert!(refract(V::from_angle(a + 1e-6), -V::X, 1.5, 1.).is_none());
    }
}

#[cfg(test)]
mod stress {
    use super::*;
    #[test]
    fn trapped_rays_stop_and_report_remaining_power() {
        let mut bench = Bench::read(include_str!("../../../experiments/focus.ron")).unwrap();
        bench.elements[1].part = Part::Mirror;
        bench.elements[2].part = Part::Mirror;
        bench.elements[2].at.x = -0.4;
        let t = trace(&bench).unwrap();
        assert_eq!(t.segments.len(), 13 * 80);
        assert!((t.unresolved - 1.).abs() < 1e-12);
    }

    /// Run with cargo test --release -p raytrace -- --ignored --nocapture.
    #[test]
    #[ignore = "timing sample, no wall-clock assertions"]
    fn prism_throughput() {
        let mut bench = Bench::read(include_str!("../../../experiments/prism.ron")).unwrap();
        let Part::Source(beam) = &mut bench.elements[0].part else {
            unreachable!()
        };
        beam.samples = 17;
        let count = trace(&bench).unwrap().segments.len();
        let start = std::time::Instant::now();
        for _ in 0..200 {
            std::hint::black_box(trace(std::hint::black_box(&bench)).unwrap());
        }
        eprintln!(
            "{count} segments, {:?} mean trace time",
            start.elapsed() / 200
        );
    }
}
