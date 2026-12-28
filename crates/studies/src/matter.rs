//! Thin-sheet diffusion in mm, ms and J. Gaussian radius is defined at 1/e².
use super::*;
const CAP: f64 = 200e-6; // J/(mm² K)
struct Sheet {
    radius: f64,
    d: f64,
    power: f64,
}
impl Sheet {
    fn sum(&self, t: f64, period: f64, kernel: impl Fn(f64) -> f64) -> f64 {
        if t == 0. {
            return 0.;
        }
        let initial = self.radius.powi(2);
        let slope = 8. * self.d * 0.001;
        let mut value = 0.;
        if period > 0. {
            for i in 0..(t / period).ceil() as usize {
                value += period * kernel(initial + slope * (t - i as f64 * period));
            }
        } else {
            // Log-radius quadrature resolves the earliest diffusion times.
            let step = ((initial + t * slope) / initial).ln() / 96.;
            for i in 0..96 {
                let width = initial * ((i as f64 + 0.5) * step).exp();
                value += width * step / slope * kernel(width);
            }
        }
        value * 2. * self.power * 0.001 / (PI * CAP)
    }
    fn temperature(&self, t: f64, r: f64, period: f64) -> f64 {
        self.sum(t, period, |a| (-2. * r * r / a).exp() / a)
    }
}
fn thermal_image(im: &mut Image, s: &Sheet, t: f64, period: f64, m: usize, x: f64, peak: f64) {
    let data: Vec<_> = (0..=500)
        .map(|i| s.temperature(t, i as f64 / 500. * 1.1, period) / peak.max(1e-20))
        .collect();
    im.map(|u, y| {
        let a = v(u - x, y - 240.).length() / 240.;
        if a >= 1. {
            return Color::ZERO;
        }
        let u = a * 500.;
        let i = u as usize;
        let f = data[i] + (data[i + 1] - data[i]) * u.fract();
        let ring = if m == 1 && f > 0.05 {
            0.4 * (-200. * (f * 10. - (f * 10.).round()).powi(2)).exp()
        } else {
            0.
        };
        super::plates::palette(f * 24.) + WHITE * (ring + 0.4 * f.powi(12)) as f32
    });
}
pub fn heat(p: &[f64], m: usize) -> Frame {
    let s = Sheet {
        power: p[1],
        radius: p[2] * 0.001,
        d: p[3],
    };
    let mut im = Image::new();
    let peak = s.temperature(p[0], 0., 0.);
    thermal_image(&mut im, &s, p[0], 0., m, 480., peak);
    Frame::new(
        im,
        "Temperature rise    ·    2.2 mm field    ·    auto-scaled",
        "Center temperature rise · K",
        "0 ms",
        "100 ms",
        sample(|x| s.temperature(x * 100., 0., 0.)),
    )
    .marker(p[0] / 100.)
    .output("Center rise · K", peak)
    .output("Absorbed · mJ", p[1] * p[0])
    .metric("Center rise", format!("{peak:.2} K"))
    .metric("Absorbed energy", format!("{:.2} mJ", p[1] * p[0]))
}
pub fn pulses(p: &[f64], m: usize) -> Frame {
    let s = Sheet {
        power: p[2],
        radius: p[3] * 0.001,
        d: 2.,
    };
    let a = s.temperature(p[0], 0., 0.);
    let b = s.temperature(p[0], 0., p[1]);
    let mut im = Image::new();
    thermal_image(&mut im, &s, p[0], 0., m, 240., a.max(b));
    thermal_image(&mut im, &s, p[0], p[1], m, 720., a.max(b));
    Frame::new(
        im,
        "Continuous    /    pulsed    ·    shared temperature scale",
        "Pulsed center rise · K",
        "0 ms",
        "100 ms",
        sample(|x| s.temperature(x * 100., 0., p[1])),
    )
    .marker(p[0] / 100.)
    .output("Continuous · K", a)
    .output("Pulsed · K", b)
    .metric("Continuous", format!("{a:.2} K"))
    .metric("Pulsed", format!("{b:.2} K"))
    .metric("Per pulse", format!("{:.2} mJ", s.power * p[1]))
}
fn focus(mut image: Image, power: f64, r: f64, draw: bool) -> Frame {
    let b = gaussian::Beam::new(r, 0.000532);
    let lens = if power.abs() < 1e-12 {
        b
    } else {
        b.lens(1. / power)
    };
    let len = 12. * (r / 0.06).powi(2);
    let rad = |x: f64| lens.travel(x * len).radius();
    let width = r.max(rad(1.)) * 1.3;
    if draw {
        gaussian::profile(&mut image, rad, 240., 210., width, spectrum(532.), 0);
    }
    let im = image;
    Frame::new(
        im,
        format!("Probe propagation    ·    {len:.2} mm    ·    magnified"),
        "Beam radius · µm",
        "0 mm",
        format!("{len:.1} mm"),
        sample(|x| rad(x) * 1000.),
    )
    .output("Lens power · m⁻¹", 1000. * power)
    .output("Exit radius · µm", rad(1.) * 1000.)
    .metric("Lens power", format!("{:.2} m⁻¹", 1000. * power))
    .metric("Exit radius", format!("{:.1} µm", rad(1.) * 1000.))
}
pub fn lens(p: &[f64], m: usize) -> Frame {
    let s = Sheet {
        power: p[1],
        radius: p[2] * 0.001,
        d: 2.,
    };
    let mut im = Image::new();
    let peak = s.temperature(p[0], 0., 0.);
    let power = 4. * 0.1 * p[3] * 1e-6 * s.sum(p[0], 0., |a| 1. / a.powi(2)); // 0.1 mm thickness
    if m == 1 {
        thermal_image(&mut im, &s, p[0], 0., 1, 480., peak);
    }
    let mut f = focus(im, power, 0.06, m == 0);
    if m == 1 {
        f.caption = "Heater spot    ·    2.2 mm field".into();
    }
    f.metric("Center rise", format!("{peak:.2} K"))
}
pub fn kerr(p: &[f64], m: usize) -> Frame {
    let dn = p[1] * 1e-19 * p[0] * 1e13;
    let r = p[3] * 0.001;
    let phase = TAU * p[2] * dn / 0.000532;
    let mut im = Image::new();
    if m == 1 {
        im.map(|x, y| {
            let u = (v(x, y) - v(480., 240.)).length() / 136.;
            let a = (-2. * u * u).exp();
            hue(a * phase / TAU) * a as f32
        });
    }
    let mut f = focus(im, 4. * p[2] * dn / (r * r), r, m == 0);
    if m == 1 {
        f.caption = "Nonlinear phase    ·    one color cycle per 2π".into();
    }
    f.metric("Peak phase", format!("{phase:+.3} rad"))
}
fn pair(a: V, b: V, k: f64, d: f64) -> (V, V) {
    (
        -k * (a * v(1., -1.)).rotate(b),
        k * a.rotate(a) + d * b.perp(),
    )
}
fn integrate(length: f64, k: f64, d: f64) -> Vec<(V, V)> {
    let h = length / 880.;
    let (mut a, mut b) = (V::X, V::ZERO);
    let mut output = vec![(a, b)];
    for _ in 0..880 {
        let (u, w) = pair(a, b, k, d);
        let (q, r) = pair(a + u * h * 0.5, b + w * h * 0.5, k, d);
        let (s, t) = pair(a + q * h * 0.5, b + r * h * 0.5, k, d);
        let (x, y) = pair(a + s * h, b + t * h, k, d);
        a += h * (u + 2. * q + 2. * s + x) / 6.;
        b += h * (w + 2. * r + 2. * t + y) / 6.;
        output.push((a, b));
    }
    output
}
pub fn doubling(p: &[f64], m: usize) -> Frame {
    let data = integrate(p[0], p[2], p[1]);
    let mut im = Image::new();
    let c = spectrum(p[3] / 2.);
    for (i, &(a, b)) in data.iter().enumerate() {
        let col = if m == 0 {
            RED * a.length_squared() as f32 + c * b.length_squared() as f32
        } else {
            hue((b.to_angle() - 2. * a.to_angle()) / TAU) * b.length() as f32
        };
        for y in -190..190 {
            im.add(
                i as i32 + 40,
                y + 240,
                col * (2. * (-(y as f32 / 69.).powi(2)).exp()),
            );
        }
        for y in [80, 400] {
            im.add(i as i32 + 40, y, WHITE * 0.24);
        }
    }
    let out = data.last().unwrap().1.length_squared();
    Frame::new(
        im,
        "Crystal propagation →    ·    normalized plane waves",
        "Harmonic power fraction",
        "0 mm",
        format!("{:.1} mm", p[0]),
        data.iter().map(|(_, b)| b.length_squared()).collect(),
    )
    .output("Conversion · %", out * 100.)
    .metric("Harmonic", format!("{:.1} nm", p[3] / 2.))
    .metric("Conversion", format!("{:.2}%", out * 100.))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn depletion() {
        for d in [0., 1.3, 3.] {
            let v = integrate(20., 0.3, d);
            for (a, b) in &v {
                assert!((a.length_squared() + b.length_squared() - 1.).abs() < 1e-6)
            }
            if d == 0. {
                assert!((v.last().unwrap().1.x - 6f64.tanh()).abs() < 1e-8)
            }
        }
    }
    #[test]
    fn continuous_center() {
        let s = Sheet {
            power: 1.,
            d: 2.,
            radius: 0.2,
        };
        let exact = (1. + 8. * s.d * 0.035 / 0.04).ln() / (4. * PI * CAP * s.d);
        assert!((s.temperature(35., 0., 0.) - exact).abs() < 1e-9);
    }
}
