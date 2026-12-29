//! Seekable experiments. Physical coordinates stay separate from the
//! display projection. The native canvas rasterizes paths at drawable scale.
use super::*;
pub(super) mod coherent;
pub(super) mod earth;
pub(super) mod granular;
pub(crate) mod light;
pub(super) mod magnetics;
pub(super) mod matter;
pub(super) mod mechanics;
pub(super) mod solids;
pub(super) mod stars;
pub(super) mod statistical;
pub(super) mod surface;
pub(super) mod thermal;

const G: f64 = 9.81;
const CENTER: V = V::new(480., 240.);
const JADE: Color = glam::vec3(0.065, 0.95, 0.65);
const VIOLET: Color = glam::vec3(0.57, 0.26, 1.);
fn params<const N: usize>(p: &[f64]) -> [f64; N] {
    p.try_into().expect("catalog control count")
}
fn curve(im: &mut Image, n: usize, c: Color, f: impl Fn(f64) -> V) {
    let mut a = f(0.);
    for i in 1..=n {
        let b = f(i as f64 / n as f64);
        im.line(a, b, c);
        a = b;
    }
}
fn ring(im: &mut Image, p: V, r: V, c: Color) {
    curve(
        im,
        (r.abs().max_element() * 1.8).clamp(28., 320.) as usize,
        c,
        |t| p + r * V::from_angle(t * TAU),
    );
}
// Soft rim and a specular highlight on a spherical marker.
fn bead(im: &mut Image, p: V, r: f64, c: Color) {
    let d = r.ceil() as i32 + 1;
    for y in p.y as i32 - d..=p.y as i32 + d {
        for x in p.x as i32 - d..=p.x as i32 + d {
            let q = (v(x as f64, y as f64) - p) / r;
            let a = q.length_squared();
            if a < 1. {
                let z = (1. - a).sqrt();
                let h = (0.82 * z - 0.32 * q.x - 0.47 * q.y).max(0.);
                let l = 0.12 + 0.65 * h + 0.8 * (1. - z).powi(3);
                im.add(
                    x,
                    y,
                    (c * l as f32 + WHITE * (0.75 * h.powi(32)) as f32)
                        * (r * (1. - a)).min(1.) as f32,
                );
            }
        }
    }
    if r > 4. {
        ring(im, p, V::splat(r), c * 0.7);
    }
    im.light(p, r * 1.52, c * 0.065);
}
fn trail(im: &mut Image, points: &[V], c: Color) {
    for (i, pair) in points.windows(2).enumerate() {
        im.line(
            pair[0],
            pair[1],
            c * (0.1 + 0.95 * (i as f32 / points.len() as f32).powi(2)),
        );
    }
}
fn readout(mut frame: Frame, results: &[(&'static str, f64)]) -> Frame {
    for &(label, value) in results {
        let (name, unit) = label.split_once(" · ").unwrap_or((label, ""));
        let text = if value != 0. && !(0.001..10000.).contains(&value.abs()) {
            format!("{value:.3e} {unit}")
        } else {
            format!("{value:.3} {unit}")
        };
        frame = frame.output(label, value).metric(name, text.trim_end());
    }
    frame
}
fn graph(
    im: Image,
    caption: &str,
    plot: &'static str,
    range: (&str, &str),
    series: Vec<f64>,
    results: &[(&'static str, f64)],
) -> Frame {
    readout(
        Frame::new(im, caption, plot, range.0, range.1, series),
        results,
    )
}
fn fit(points: &[V]) -> impl Fn(V) -> V + use<> {
    let lo = points.iter().copied().reduce(V::min).unwrap();
    let hi = points.iter().copied().reduce(V::max).unwrap();
    let scale = (v(810., 350.) / (hi - lo).max(V::splat(0.001))).min_element();
    move |p| CENTER + (p - (lo + hi) * 0.5) * scale
}

#[cfg(test)]
mod tests {
    use super::*;
    // In addition to the catalog-wide edge and scan tests, verify that
    // changing the representation never changes a physical readout.
    #[test]
    fn physical_views_share_measurements() {
        for (group, count) in [
            ("Classical mechanics", 8),
            ("Solid mechanics", 8),
            ("Statistical mechanics", 8),
            ("Thermodynamic systems", 7),
            ("Surface physics", 7),
            ("Granular physics", 6),
            ("Matter and fields", 5),
            ("Imaging physics", 1),
            ("Quantum fluids", 1),
            ("Earth and sky", 3),
        ] {
            let studies: Vec<_> = ALL.iter().filter(|s| s.group == group).collect();
            assert!(studies.len() >= count, "{group}");
            for s in studies {
                assert!(s.drag_axes && s.controls.len() >= 2);
                let mut setup = s.preset();
                let frame = setup.frame().unwrap();
                assert!(
                    frame.image.linear().iter().all(|p| p.is_finite()),
                    "{}",
                    s.key
                );
                assert!(
                    frame.image.linear().iter().any(|p| p.max_element() > 0.05),
                    "{}",
                    s.key
                );
                for mode in 1..s.modes.len() {
                    setup.mode = mode;
                    let other = setup.frame_style(true).unwrap();
                    assert_eq!(frame.outputs, other.outputs, "{}", s.key);
                    assert!(
                        frame.image.linear() != other.image.linear(),
                        "{} has identical views",
                        s.key
                    );
                }
            }
        }
    }

    #[test]
    fn gas_conserves_kinetic_energy() {
        let lab = ALL.iter().find(|s| s.key == "gas").unwrap();
        let mut p = lab.preset();
        p.values[0] = 0.;
        let start = p.frame().unwrap();
        p.values[0] = 4.;
        let end = p.frame().unwrap();
        assert!(end.outputs[0].1 > 0.);
        assert!((start.outputs[1].1 - end.outputs[1].1).abs() < 1e-8);
    }
}
