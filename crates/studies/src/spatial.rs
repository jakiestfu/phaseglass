//! Orthographic projections of three-dimensional ray paths. The camera
//! transforms only the drawing. All intersections use world coordinates.
use super::*;
use glam::{DVec3 as P, dvec3 as xyz};
struct Camera {
    right: P,
    up: P,
    scale: f64,
    center: f64,
}
impl Camera {
    fn new(p: &[f64], scale: f64, center: f64) -> Self {
        let a = p[p.len() - 2].to_radians();
        let b = p[p.len() - 1].to_radians();
        Self {
            right: xyz(a.cos(), a.sin(), 0.),
            up: xyz(-a.sin() * b.sin(), a.cos() * b.sin(), b.cos()),
            scale,
            center,
        }
    }
    fn project(&self, pt: P) -> V {
        let u = pt - P::X * self.center;
        v(480., 240.) + self.scale * v(u.dot(self.right), -u.dot(self.up))
    }
    fn ring(&self, im: &mut Image, x: f64, r: f64, c: Color) {
        let point = |i: i32| {
            let angle = i as f64 * TAU / 180.;
            self.project(xyz(x, r * angle.cos(), r * angle.sin()))
        };
        for i in 0..180 {
            im.line(point(i), point(i + 1), c);
        }
    }
    fn path(&self, im: &mut Image, path: &[P], c: Color) {
        for segment in path.windows(2) {
            im.beam(self.project(segment[0]), self.project(segment[1]), c)
        }
    }
}
fn refract(d: P, n: P, ratio: f64) -> Option<P> {
    let t = (d - n * d.dot(n)) * ratio;
    let c2 = 1. - t.length_squared();
    (c2 >= 0.).then(|| t + n * d.dot(n).signum() * c2.sqrt())
}
fn sphere(pt: P, dir: P, center: P, r: f64, sign: f64) -> P {
    let u = pt - center;
    let a = u.dot(dir);
    pt + dir * (-a + sign * (a * a - u.length_squared() + r * r).sqrt())
}
fn ball(r: f64, a: f64, n: f64, bounce: bool) -> [P; 5] {
    let first = xyz(-(1. - r * r).sqrt(), r * a.cos(), r * a.sin());
    let d = refract(P::X, first, 1. / n).unwrap();
    let second = sphere(first, d, P::ZERO, 1., 1.);
    let inside = if bounce {
        d - 2. * second * d.dot(second)
    } else {
        d
    };
    let exit = if bounce {
        sphere(second, inside, P::ZERO, 1., 1.)
    } else {
        second
    };
    let end = refract(inside, exit, n).expect("a spherical chord preserves its incidence angle");
    [first, second, exit, end, inside]
}
/// Render the actual intersections at the movable plane, alongside the bundle.
pub fn section(s: &Setup) -> Frame {
    let view = |m| match s.study.as_str() {
        "camera" => camera(&s.values, m),
        "reflector" => reflector(&s.values, m),
        _ => caustic(&s.values, 1 - m),
    };
    let mut bundle = view(0);
    let sensor = view(1);
    bundle.image.panel(&sensor.image, 687, 26, 248, 240);
    for (a, b) in [
        (v(687., 26.), v(935., 26.)),
        (v(935., 26.), v(935., 274.)),
        (v(935., 274.), v(687., 274.)),
        (v(687., 274.), v(687., 26.)),
    ] {
        bundle.image.line(a, b, WHITE * 0.22);
    }
    bundle.caption = format!("Drag to move the sensor    ·    {}", sensor.caption);
    bundle
}
fn shell(im: &mut Image, c: &Camera) {
    let highlight = xyz(-0.48, 0.69, 0.54).normalize();
    let rim = xyz(0.68, -0.56, 0.47).normalize();
    im.map(|x, y| {
        let p = (v(x, y) - v(480., 240.)) / c.scale;
        let r = p.length_squared();
        if r > 1. {
            return Color::ZERO;
        }
        let n = xyz(p.x, -p.y, (1. - r).sqrt());
        let fresnel = (1. - n.z).powi(4);
        let spec = |l: P| n.dot(l).max(0.).powi(98);
        ICE * (0.008 + 0.62 * fresnel + 0.043 * r.powi(4) + 0.062 * (1. - p.y)) as f32
            + WHITE * (spec(highlight) * 1.1 + spec(rim) * 0.33) as f32
    });
}
pub fn drop(p: &[f64], m: usize) -> Frame {
    let c = Camera::new(p, 119., 0.);
    let mut im = Image::new();
    shell(&mut im, &c);
    let mut angles = vec![];
    let water = optics::Material::Glass("Water".into());
    for nm in [430., 535., 670.] {
        let n = water.index(optics::Metres(nm * 1e-9));
        let count = if m == 0 { 20 } else { 1 };
        for i in 0..count {
            let a = TAU * i as f64 / count as f64;
            let [entry, second, exit, d, _] = ball(p[0], a, n, true);
            let col = spectrum(nm) * if m == 0 { 0.12 } else { 0.47 };
            c.path(
                &mut im,
                &[entry - P::X * 2.25, entry, second, exit, exit + 2.3 * d],
                col,
            );
            if i == 0 {
                angles.push((-d.x).acos().to_degrees())
            }
        }
    }
    let n = water.index(optics::Metres(535e-9));
    Frame::new(
        im,
        "Primary bow    ·    one internal reflection    ·    orthographic",
        "Return angle · degrees",
        "Center",
        "Rim",
        sample(|r| {
            (-ball(r.min(0.99999), 0., n, true)[3].x)
                .acos()
                .to_degrees()
        }),
    )
    .marker(p[0])
    .output("430 nm · °", angles[0])
    .output("535 nm · °", angles[1])
    .output("670 nm · °", angles[2])
    .metric("430 nm", format!("{:.3}°", angles[0]))
    .metric("535 nm", format!("{:.3}°", angles[1]))
    .metric("670 nm", format!("{:.3}°", angles[2]))
}
fn spot(im: &mut Image, pts: &[P], color: Color) -> f64 {
    let center = pts.iter().copied().sum::<P>() / pts.len() as f64;
    let max = pts
        .iter()
        .map(|pt| (*pt - center).length())
        .fold(1e-7, f64::max);
    for pt in pts {
        im.light(
            v(480., 240.) + v(pt.y - center.y, center.z - pt.z) * (198. / max),
            1.4,
            color * 0.28,
        );
    }
    max
}
fn pupil(i: usize, n: usize, r: f64) -> (f64, f64) {
    (
        r * ((i as f64 + 0.5) / n as f64).sqrt(),
        i as f64 * 2.399963229728653,
    )
}
pub fn caustic(p: &[f64], m: usize) -> Frame {
    let c = Camera::new(p, 112., 0.);
    let mut im = Image::new();
    let n = p[1];
    let screen = |r, a| {
        let [_, _, exit, d, _] = ball(r, a, n, false);
        exit + d * ((p[0] - exit.x) / d.x)
    };
    let mut bins = vec![0.; 160];
    if m == 1 {
        shell(&mut im, &c);
        c.ring(&mut im, p[0], 1., WHITE * 0.3);
    }
    for i in 0..24000 {
        let (r, a) = pupil(i, 24000, 0.92);
        let pt = screen(r, a);
        let rho = (pt - P::X * p[0]).length();
        if let Some(bin) = bins.get_mut((rho * 160.) as usize) {
            *bin += 1.;
        }
        if m == 0 {
            im.light(v(480., 240.) + v(pt.y, -pt.z) * 410., 1.32, GOLD * 0.03);
        }
        if m == 1 && i % 480 == 0 {
            let [entry, exit, ..] = ball(r, a, n, false);
            c.path(&mut im, &[entry - P::X * 1.8, entry, exit, pt], GOLD * 0.18);
        }
    }
    let core = bins.iter().take(8).sum::<f64>() / 240.;
    Frame::new(
        im,
        if m == 0 {
            "Transmitted ray density    ·    1.17 R high"
        } else {
            "Transmitted bundle    ·    orthographic"
        },
        "Ray count by radius",
        "Axis",
        "1 R",
        bins,
    )
    .output("Inside 0.05 R · %", core)
    .output("Paraxial focus · R", n / (2. * (n - 1.)))
    .metric("Paraxial focus", format!("{:.3} R", n / (2. * (n - 1.))))
    .metric("Samples", "24,000")
}
fn singlet(r: f64, a: f64, curvature: f64, n: f64) -> (P, P, Option<P>) {
    let c1 = P::X * curvature;
    let c2 = P::X * (12. - curvature);
    let first = xyz(
        curvature - (curvature * curvature - r * r).sqrt(),
        r * a.cos(),
        r * a.sin(),
    );
    let dir = refract(P::X, (first - c1) / curvature, 1. / n).unwrap();
    let end = sphere(first, dir, c2, curvature, 1.);
    (first, end, refract(dir, (end - c2) / curvature, n))
}
fn objective(p: &[f64], m: usize, mirror: bool) -> Frame {
    let f = if mirror { 100. * p[1] } else { p[0] + 12. };
    let plane = if mirror { f + p[2] } else { f };
    let aperture = if mirror { 50. } else { p[2] };
    let c = Camera::new(p, (640. / f).min(186. / aperture), 0.36 * f);
    let mut im = Image::new();
    let mut pts = Vec::new();
    let path = |r: f64, a: f64| {
        let (start, first, end, d) = if mirror {
            let angle = p[0].to_radians();
            let entry = xyz(r * r / (4. * f), r * a.cos(), r * a.sin());
            let normal = xyz(1., -entry.y / (2. * f), -entry.z / (2. * f)).normalize();
            let incoming = xyz(-angle.cos(), angle.sin(), 0.);
            (
                entry - incoming * f,
                entry,
                entry,
                Some(incoming - 2. * incoming.dot(normal) * normal),
            )
        } else {
            let (first, end, d) = singlet(r, a, p[1], p[3]);
            (first - P::X * (0.31 * f), first, end, d)
        };
        let intercept = d
            .filter(|u| u.x > 0.)
            .map(|u| end + u * ((plane - end.x) / u.x));
        ([start, first, end], intercept)
    };
    for i in 0..2400 {
        let (r, a) = pupil(i, 2400, aperture);
        let (points, hit) = path(r, a);
        let Some(hit) = hit else { continue };
        pts.push(hit);
        if m == 0 && i % 60 == 0 {
            c.path(
                &mut im,
                &[points[0], points[1], points[2], hit],
                if mirror { GOLD * 0.18 } else { ICE * 0.24 },
            );
        }
    }
    let center = pts.iter().copied().sum::<P>() / pts.len() as f64;
    let rms = (pts
        .iter()
        .map(|u| (*u - center).length_squared())
        .sum::<f64>()
        / pts.len() as f64)
        .sqrt();
    let caption = if m == 1 {
        let size = spot(&mut im, &pts, ICE);
        format!("Centered spot    ·    {:.3} mm high", size * 480. / 198.)
    } else {
        for j in 1..=24 {
            let r = aperture * j as f64 / 24.;
            let (points, _) = path(r, 0.);
            c.ring(&mut im, points[1].x, r, WHITE * 0.055);
            if !mirror {
                c.ring(&mut im, points[2].x, r, ICE * 0.065);
            }
        }
        c.ring(&mut im, plane, aperture, WHITE * 0.22);
        "3D ray bundle    ·    orthographic projection".into()
    };
    let mut limit = aperture;
    if path(limit, 0.).1.is_none() {
        let mut lo = 0.;
        for _ in 0..32 {
            let mid = (lo + limit) * 0.5;
            if path(mid, 0.).1.is_some() {
                lo = mid;
            } else {
                limit = mid;
            }
        }
        limit = lo;
    }
    Frame::new(
        im,
        caption,
        "Meridional intercept · mm",
        format!("−{limit:.2} mm"),
        format!("+{limit:.2} mm"),
        sample(|t| path((t * 2. - 1.) * limit, 0.).1.unwrap().y),
    )
    .metric(
        "Rays reaching plane",
        format!("{:.1}%", pts.len() as f64 / 24.),
    )
    .output("RMS radius · µm", rms * 1000.)
    .output("Centroid Y · mm", center.y)
    .output("Reaching plane · %", pts.len() as f64 / 24.)
    .metric("RMS radius", format!("{:.2} µm", rms * 1000.))
    .metric("Centroid Y", format!("{:.2} mm", center.y))
}
pub fn camera(p: &[f64], m: usize) -> Frame {
    objective(p, m, false)
}
pub fn reflector(p: &[f64], m: usize) -> Frame {
    objective(p, m, true)
}
pub fn fiber(p: &[f64], m: usize) -> Frame {
    let c = Camera::new(p, 55., 0.);
    let mut im = Image::new();
    let w = (p[2] * 0.633 / (PI * p[3])).sqrt();
    let mode = |x: f64, y: f64| {
        (gaussian::hermite(p[0] as usize, x) * gaussian::hermite(p[1] as usize, y)).powi(2)
    };
    if m == 0 {
        for j in -70..=70 {
            let y = j as f64 / 18.;
            let pt = |i: i32| {
                let x = i as f64 / 54.;
                c.project(xyz(x, y, 6. * mode(x, y) - 0.9))
            };
            for i in -210..210 {
                let a = mode(i as f64 / 54., y);
                im.line(
                    pt(i),
                    pt(i + 1),
                    ICE * 0.035 + (GOLD * a as f32 + ICE * 0.4) * (a * 4.) as f32,
                );
            }
        }
    } else {
        im.map(|x, y| ICE * (mode((x - 480.) / 62., (y - 240.) / 62.) * 6.) as f32);
    }
    Frame::new(
        im,
        "Graded index    ·    633 nm    ·    coordinates in mode radii",
        "Marginal intensity",
        "−4w",
        "+4w",
        sample(|x| gaussian::hermite(p[0] as usize, x * 8. - 4.).powi(2)),
    )
    .output("Mode radius · µm", w)
    .output("V number", TAU * p[2] * p[3] / 0.633)
    .metric("Mode radius", format!("{w:.2} µm"))
    .metric("V number", format!("{:.2}", TAU * p[2] * p[3] / 0.633))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn total_internal_reflection() {
        assert!(singlet(18., 0., 35., 1.8).2.is_none());
        let frame = camera(&[58., 35., 18., 1.8, 0., 0.], 1);
        assert!(frame.series.iter().all(|v| v.is_finite()));
        assert_ne!(frame.metrics[0].1, "100.0%");
    }
    #[test]
    fn rainbow() {
        let [_, _, _, out, _] = ball(0.86, 0., 4. / 3., true);
        assert!(((-out.x).acos().to_degrees() - 42.).abs() < 0.2);
    }
    #[test]
    fn parabola() {
        let f = reflector(&[0., 2., 0., 0., 35.], 0);
        assert!(f.series.iter().all(|x| x.abs() < 1e-9));
    }
}
