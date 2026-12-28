//! q is in mm. The two elementary ABCD transforms are free space and a thin lens.
use super::*;
#[derive(Clone, Copy)]
pub struct Beam {
    q: V,
    lambda: f64,
}
impl Beam {
    pub fn new(radius: f64, lambda: f64) -> Self {
        Self {
            q: v(0., PI * radius * radius / lambda),
            lambda,
        }
    }
    pub fn travel(self, z: f64) -> Self {
        Self {
            q: self.q + v(z, 0.),
            ..self
        }
    }
    pub fn lens(self, f: f64) -> Self {
        let inv = self.q / self.q.length_squared() - v(1. / f, 0.);
        Self {
            q: inv / inv.length_squared(),
            ..self
        }
    }
    pub fn radius(self) -> f64 {
        (self.lambda * self.q.length_squared() / (PI * self.q.y)).sqrt()
    }
}
pub fn profile(
    im: &mut Image,
    beam: impl Fn(f64) -> f64,
    y: f64,
    h: f64,
    width: f64,
    col: Color,
    mode: usize,
) {
    let min = (0..880)
        .map(|i| beam(i as f64 / 879.))
        .fold(f64::INFINITY, f64::min);
    for i in 0..880 {
        let r = beam(i as f64 / 879.);
        let w = (r / width * h).max(1.75);
        let strength = (min / r).powi(2);
        for j in -(h as i32)..=h as i32 {
            let u = j as f64 / w;
            let d = if mode == 0 {
                // Compress the dynamic range of the display to retain the wings
                // of very tight waists. Radius and irradiance readouts are unchanged.
                3.2 * strength.powf(0.55) * (-2. * u * u).exp()
            } else {
                0.08 * (-2. * u * u).exp() + 1.4 * (-((j.abs() as f64 - w) / 1.5).powi(2)).exp()
            };
            im.add(i + 40, y as i32 + j, col * d as f32);
        }
    }
}
fn longitudinal(b: impl Fn(f64) -> Beam, mm: f64, nm: f64, marks: &[f64], mode: usize) -> Frame {
    let mut im = Image::new();
    let radius = |x: f64| b(mm * x).radius();
    let series = sample(|x| radius(x) * 1000.);
    let max = series.iter().cloned().fold(0., f64::max) * 0.001;
    profile(&mut im, radius, 240., 216., max * 2.24, spectrum(nm), mode);
    for &z in marks {
        let x = 40. + 879. * z / mm;
        let height = 153.;
        let surface = |y: f64| 13. * (1. - (y / height).powi(2));
        for i in -153..=153 {
            let y = i as f64;
            let d = surface(y);
            let u = y / height;
            for j in -14..=14 {
                let distance = (j as f64 + x.floor() - x).abs();
                let coverage = (d - distance + 0.5).clamp(0., 1.);
                let highlight = (-((u + 0.57) / 0.17).powi(2)).exp();
                im.add(
                    x.floor() as i32 + j,
                    240 + i,
                    ICE * (coverage * (0.014 + 0.018 * u * u + 0.071 * highlight)) as f32,
                );
            }
            if i < 153 {
                for side in [-1., 1.] {
                    let light = 0.3 + 0.46 * (-((u + 0.57 * side) * 4.).powi(2)).exp();
                    im.line(
                        v(x + side * d, 240. + y),
                        v(x + side * surface(y + 1.), 241. + y),
                        ICE.lerp(WHITE, 0.7) * light as f32,
                    );
                }
            }
        }
    }
    let end = b(mm);
    let z = mm - end.q.x;
    Frame::new(
        im,
        format!("Optical axis    ·    {mm:.0} mm    ·    transverse scale magnified"),
        "Beam radius · µm",
        "0 mm",
        format!("{mm:.0} mm"),
        series,
    )
    .output("Output radius · µm", 1000. * end.radius())
    .output("Waist radius · µm", end.travel(-end.q.x).radius() * 1000.)
    .output("Waist position · mm", z)
    .metric("Output radius", format!("{:.1} µm", 1000. * end.radius()))
    .metric(
        "Waist radius",
        format!("{:.2} µm", end.travel(-end.q.x).radius() * 1000.),
    )
    .metric("Waist position", format!("{z:.2} mm"))
    .metric("Rayleigh range", format!("{:.2} mm", end.q.y))
}
pub fn waist(p: &[f64], m: usize) -> Frame {
    let b = Beam::new(p[1] * 0.001, p[0] * 1e-6 * p[4]);
    longitudinal(
        |z| {
            if z < p[2] {
                b.travel(z)
            } else {
                b.travel(p[2]).lens(p[3]).travel(z - p[2])
            }
        },
        600.,
        p[0],
        &[p[2]],
        m,
    )
}
pub fn telescope(p: &[f64], m: usize) -> Frame {
    let b = Beam::new(p[1] * 0.001, p[0] * 1e-6).lens(p[2]);
    let out = b.travel(p[4]).lens(p[3]);
    longitudinal(
        |z| {
            if z < p[4] {
                b.travel(z)
            } else {
                out.travel(z - p[4])
            }
        },
        600.,
        p[0],
        &[0., p[4]],
        m,
    )
    .metric(
        "Diameter ratio",
        format!("{:.3}×", out.radius() * 1000. / p[1]),
    )
}
pub fn cavity(p: &[f64], m: usize) -> Frame {
    let l = p[0];
    let r = p[1];
    let g = 1. - l / r;
    let mut f = if l >= 2. * r {
        let mut im = Image::new();
        for i in -5..=5 {
            let h = i as f64;
            im.beam(v(40., 240. + h * 4.), v(919., 240. - h * 38.), RED * 0.28)
        }
        Frame::new(
            im,
            "Unstable cavity    ·    no confined Gaussian mode    ·    schematic",
            "Stability product g₁g₂",
            "0 mm",
            "600 mm",
            sample(|x| (1. - 600. * x / r).powi(2)),
        )
        .marker(l / 600.)
    } else {
        let zr = (l * (2. * r - l)).sqrt() / 2.;
        let beam = Beam::new((zr * p[2] * 1e-6 / PI).sqrt(), p[2] * 1e-6);
        let mut f = longitudinal(|z| beam.travel(z - l / 2.), l, p[2], &[0., l], m);
        f.caption = format!("Symmetric cavity    ·    L = {l:.0} mm");
        f
    };
    f.outputs = vec![("Stability g₁g₂", g * g)];
    f = f.metric(
        "Stability",
        if l >= 2. * r {
            "Unstable"
        } else if g.abs() < 1e-9 {
            "Confocal"
        } else {
            "Stable"
        },
    );
    f.metric("g₁g₂", format!("{:.4}", g * g))
}
pub fn astigmatism(p: &[f64], m: usize) -> Frame {
    let b = Beam::new(p[3] * 0.001, p[4] * 1e-6);
    let mut im = Image::new();
    let radius = |i: usize, z: f64| b.lens(p[i]).travel(z).radius();
    let width = (0..=2)
        .map(|i| radius(1, 200. * i as f64).max(radius(2, 200. * i as f64)))
        .fold(0., f64::max);
    let col = spectrum(p[4]);
    for i in 1..=2 {
        profile(
            &mut im,
            |x| radius(i, 400. * x),
            70. + (i - 1) as f64 * 140.,
            65.,
            width * 1.23,
            col,
            m,
        );
    }
    let x = 40. + 879. * p[0] / 400.;
    im.line(v(x, 0.), v(x, 282.), WHITE * 0.6);
    let (a, b) = (radius(1, p[0]), radius(2, p[0]));
    let scale = a.max(b) / 76.;
    im.map(|x, y| {
        if y < 283. {
            Color::ZERO
        } else {
            col * (2.
                * (-2. * scale * scale * (((x - 480.) / a).powi(2) + ((y - 380.) / b).powi(2)))
                    .exp()) as f32
        }
    });
    Frame::new(
        im,
        "X and Y envelopes    ·    screen spot below, auto-scaled",
        "Spot area · mm²",
        "0 mm",
        "400 mm",
        sample(|t| PI * radius(1, t * 400.) * radius(2, t * 400.)),
    )
    .marker(p[0] / 400.)
    .output("Spot area · mm²", PI * a * b)
    .output("X radius · µm", 1000. * a)
    .output("Y radius · µm", 1000. * b)
    .metric("X radius", format!("{:.1} µm", a * 1000.))
    .metric("Y radius", format!("{:.1} µm", b * 1000.))
}
pub fn hermite(n: usize, x: f64) -> f64 {
    let (mut a, mut b) = (0., (-x * x).exp());
    for i in 1..=n {
        (a, b) = (
            b,
            (2. * x * b - ((i - 1) as f64).sqrt() * a) / (i as f64).sqrt(),
        )
    }
    b
}
pub fn modes(p: &[f64], m: usize) -> Frame {
    let mut im = Image::new();
    let c = spectrum(p[3]);
    let n = p[0] as usize;
    let k = p[1] as usize;
    let scale = 4. * p[2] / 226.;
    let field = |x: f64, y: f64| hermite(n, x / p[2]) * hermite(k, y / p[2]);
    im.map(|x, y| {
        let f = field((x - 480.) * scale, (y - 240.) * scale);
        if m == 0 {
            c * (5. * f * f) as f32
        } else {
            (if f < 0. { GOLD } else { ICE }) * f.abs() as f32 * 2.
        }
    });
    Frame::new(
        im,
        format!(
            "TEM{n}{k}    ·    waist plane    ·    {:.1} mm high",
            480. * scale * 0.001
        ),
        "Horizontal marginal · relative intensity",
        "−4w",
        "+4w",
        sample(|x| hermite(n, 8. * x - 4.).powi(2)),
    )
    .output("M² along X", (2 * n + 1) as f64)
    .output("M² along Y", (2 * k + 1) as f64)
    .metric("M² along X", format!("{}", 2 * n + 1))
    .metric("M² along Y", format!("{}", 2 * k + 1))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn waist_and_lens() {
        let b = Beam::new(0.25, 0.0005);
        assert!((b.travel(b.q.y).radius() - 0.25 * 2f64.sqrt()).abs() < 1e-12);
        let l = b.travel(100.).lens(80.);
        assert!((l.radius() - b.travel(100.).radius()).abs() < 1e-12);
        assert!(l.q.x < 0. && l.q.y > 0.);
        assert_eq!(hermite(3, 0.), 0.);
    }
}
