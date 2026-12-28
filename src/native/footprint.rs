//! First-order spacing of nearby rays for display reconstruction. Evaluated
//! after tracing, so the filter can never change intersections or readings.
use optics::*;
use raytrace::Segment;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(super) struct Footprint {
    // Signed transverse separation at the origin per launch sample and
    // per wavelength bin. Signs allow both derivatives to cross a focus.
    pitch: [f64; 2],
    angle: [f64; 2],
}

impl Footprint {
    pub fn launch(bench: &Bench, ray: &Segment) -> Self {
        let source = &bench.elements[ray.source];
        let Part::Source(b) = source.part else {
            unreachable!()
        };
        if b.samples < 2 {
            return Self::default();
        }
        let intervals = (b.samples - 1) as f64;
        Self {
            pitch: [
                source.axis().dot(ray.direction) * b.diameter.0 / intervals,
                0.,
            ],
            angle: [2. * b.half_angle.0 / intervals, 0.],
        }
    }

    pub fn through(self, bench: &Bench, incoming: &Segment, outgoing: &Segment) -> Self {
        let hit = incoming.hit.expect("parent segment ends at an interface");
        let distance = incoming.start.distance(hit.point);
        let angle = V::from_array(self.angle);
        let pitch = V::from_array(self.pitch) + distance * angle;
        let exiting = incoming.direction.dot(hit.normal) > 0.;
        let forward = if exiting { hit.normal } else { -hit.normal };
        let ci = forward.dot(incoming.direction).max(1e-10);
        let co = forward.dot(outgoing.direction);
        // Project separation onto the interface, then into the outgoing frame.
        let surface = pitch / ci;
        let part = &bench.elements[hit.element].part;
        let slope = if co < 0. {
            -angle // mirror, splitter reflection or total internal reflection
        } else if let Part::Lens { focal } = part {
            // Differentiate tan(theta_out) = tan(theta_in) - height / f.
            (angle / (ci * ci) - surface / focal.0) * (co * co)
        } else if let Some(m) = part.material() {
            // Differentiate Snell's law. Only white sources span a 10 nm bin.
            let ratio = |lambda| {
                let n = m.index(Metres(lambda));
                if exiting { n } else { 1. / n }
            };
            let lambda = incoming.wavelength.0;
            let mut d = V::ZERO;
            if matches!(
                bench.elements[incoming.source].part,
                Part::Source(Beam {
                    spectrum: Spectrum::White,
                    ..
                })
            ) {
                let lo = (lambda - 0.1e-9).max(400e-9);
                let hi = (lambda + 0.1e-9).min(700e-9);
                d.y = (ratio(hi) - ratio(lo)) * (10e-9 / (hi - lo));
            }
            (angle * (ratio(lambda) * ci) + d * forward.perp_dot(incoming.direction))
                / co.max(1e-10)
        } else {
            angle
        };
        Self {
            pitch: (surface * co).to_array(),
            angle: slope.to_array(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trace(data: &str) -> Vec<(Segment, Footprint)> {
        let bench = Bench::read(data).unwrap();
        let mut result: Vec<(Segment, Footprint)> = Vec::new();
        for ray in raytrace::trace(&bench).unwrap().segments {
            let f = match ray.parent {
                None => Footprint::launch(&bench, &ray),
                Some(i) => {
                    let (parent, f) = result[i];
                    assert_eq!(parent.hit.unwrap().point, ray.start);
                    f.through(&bench, &parent, &ray)
                }
            };
            result.push((ray, f));
        }
        result
    }

    #[test]
    fn telescope_crosses_focus_and_doubles_pitch() {
        let rays = trace(include_str!("../../experiments/telescope.ron"));
        let center = &rays[45..48];
        let initial = center[0].1.pitch[0];
        let converging = center[1].1;
        let output = center[2].1;
        assert!((converging.pitch[0] + 0.12 * converging.angle[0]).abs() < 1e-12);
        assert!((output.pitch[0] + 2. * initial).abs() < 1e-12);
        assert!(output.angle[0].abs() < 1e-12);
    }

    #[test]
    fn prism_spacing_agrees_with_traced_spectrum() {
        let rays = trace(include_str!("../../experiments/prism.ron"));
        let hits: Vec<_> = rays
            .iter()
            .filter(|(r, _)| !r.secondary && r.hit.is_some_and(|h| h.element == 2))
            .collect();
        let (r, f) = hits[46];
        let p = r.hit.unwrap().point;
        let measured = r
            .direction
            .perp_dot(hits[49].0.hit.unwrap().point - hits[43].0.hit.unwrap().point)
            / 2.;
        let predicted = f.pitch[1] + p.distance(r.start) * f.angle[1];
        assert!(measured.abs() > 1e-6);
        assert!((predicted / measured - 1.).abs() < 0.01);
    }
}
