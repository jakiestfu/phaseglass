//! A heated window at the pupil of a cylindrical lens. Lengths in mm.
use super::*;
use thermodynamics::{CAP, DX, H, Plate, Source, W};

fn window(p: &[f64]) -> Vec<f64> {
    // The plate solver's default areal capacity is 200 J/(m² K).
    // Rescale its linear response for the supplied thickness and volumetric capacity.
    let area_capacity = p[4] * 1e-3 * p[8] * 1e6;
    let source = Source {
        path: &[[0.5, 0.5]],
        power: p[1] * p[2] * 0.01 * 200. / area_capacity,
        radius: p[3],
        duration: p[5] * 0.001,
        period: 0.,
    };
    Plate {
        left: p[9],
        right: p[9],
        loss: p[6],
        interface: 0.5,
        fixed: false,
    }
    .run(&source, p[0] * 0.001)
}
fn row(t: &[f64], x: f64) -> f64 {
    let k = (W as f64 / 2. - 0.5) + x / DX;
    let n = W * (H / 2) + k as usize;
    t[n] + k.fract() * (t[n + 1] - t[n])
}
const LAMBDA: f64 = 0.000532;
const F: f64 = 200.;
const NZ: usize = 241;
const NY: usize = 121;
fn field(t: &[f64], p: &[f64]) -> (Vec<f64>, Vec<f64>) {
    // Midpoint quadrature of a 1-D Fresnel integral. Keep the coherent phase,
    // including spherical lens delay, until all pupil samples have been summed.
    let pupil: Vec<_> = (0..96)
        .map(|i| {
            let x = (i as f64 + 0.5) / 24. - 2.;
            let phase = TAU / LAMBDA * (row(t, x) * p[4] * p[7] * 1e-6 - x * x / (2. * F));
            (x, phase, (-(x / 0.92).powi(2)).exp() / 24.)
        })
        .collect();
    let mut plane = vec![0.; NZ * NY];
    let mut axis = vec![];
    for i in 0..NZ {
        let z = 160. + 80. * i as f64 / (NZ - 1) as f64;
        let mut field = [V::ZERO; NY];
        for &(x, phase, w) in &pupil {
            let k = TAU / (LAMBDA * z);
            let mut a = V::from_angle(phase + k * (x * x * 0.5 + 0.16 * x)) * w;
            let step = V::from_angle(-k * x * 0.32 / (NY - 1) as f64);
            for v in &mut field {
                *v += a;
                a = step.rotate(a)
            }
        }
        for (j, a) in field.iter().enumerate() {
            plane[j * NZ + i] = a.length_squared() / (LAMBDA * z);
        }
        axis.push(plane[(NY / 2) * NZ + i]);
    }
    (plane, axis)
}
fn max_at(values: &[f64]) -> usize {
    values
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .unwrap()
        .0
}
pub fn render(p: &[f64], mode: usize) -> Frame {
    let t = window(p);
    let (plane, axis) = field(&t, p);
    let best = max_at(&axis);
    let z = 160. + 80. * best as f64 / (NZ - 1) as f64;
    let heat = row(&t, 0.);
    let waves = heat * p[4] * p[7] * 1e-6 / LAMBDA;
    let mut im = Image::new();
    // Co-registered circular crop of the 2D temperature/phase screen beside the probe.
    im.map(|x, y| {
        let q = v(x - 210., y - 240.) / 35.;
        let r = q.length();
        if r < 5.4 {
            let k = q / DX + v(79.5, 39.5);
            let i = k.x as usize + W * k.y as usize;
            let a = k.x.fract();
            let b = k.y.fract();
            let temp = (1. - b) * (t[i] * (1. - a) + t[i + 1] * a)
                + b * (t[i + W] * (1. - a) + t[i + W + 1] * a);
            let f = (temp / 20.).ln_1p() as f32;
            let edge = ((-((r - 5.33) * 27.).powi(2)).exp() * 0.24) as f32;
            let c = if mode == 0 {
                // Fixed 2 K isotherms, softly suppressed where the gradient vanishes.
                let slope = (t[i + 1] - t[i]).hypot(t[i + W] - t[i]);
                let stripe = (-((temp / 2. - (temp / 2.).round()) * 18.).powi(2)).exp();
                let ramp = (temp / 10.).ln_1p() as f32;
                RED.lerp(GOLD, ramp.min(1.))
                    .lerp(WHITE, (ramp - 0.85).clamp(0., 1.))
                    * ramp
                    + GOLD * (0.18 * stripe * slope.min(1.)) as f32
            } else {
                hue(0.61 - temp * p[4] * p[7] * 1e-6 / LAMBDA) * (0.055 + f.min(1.))
            };
            return c + ICE * (edge + 0.012);
        }
        if !(430. ..=950.).contains(&x) || !(30. ..=450.).contains(&y) {
            return WHITE * 0.0;
        }
        let u = (x - 430.) / 520. * (NZ - 1) as f64;
        let v = (y - 30.) / 420. * (NY - 1) as f64;
        let i = (v as usize).min(NY - 2) * NZ + (u as usize).min(NZ - 2);
        let a = u - (i % NZ) as f64;
        let b = v - (i / NZ) as f64;
        let power = (1. - b) * (plane[i] * (1. - a) + plane[i + 1] * a)
            + b * (plane[i + NZ] * (1. - a) + plane[i + NZ + 1] * a);
        let intensity = power as f32;
        let tint = spectrum(532.)
            .lerp(ICE, 0.28)
            .lerp(WHITE, (intensity / 32.).clamp(0., 0.72).powi(2));
        tint * (0.005 * intensity * intensity + 0.012 * intensity)
    });
    for x in [690., 430. + 520. * (z - 160.) / 80.] {
        for sign in [-1., 1.] {
            im.line(
                v(x, 240. + sign * 182.),
                v(x, 240. + sign * 203.),
                if x == 690. { ICE } else { GOLD } * 1.6,
            );
        }
    }
    let energy = t.iter().sum::<f64>() * CAP * p[4] * 1e-3 * p[8] * 1e6 / 200.;
    let peak = axis[best];
    Frame::new(
        im,
        format!(
            "{}   ·   probe intensity ±160 µm   ·   blue 200 mm / amber peak",
            if mode == 0 { "2 K contours" } else { "Phase" }
        ),
        "On-axis intensity · relative to incident peak",
        "160 mm",
        "240 mm",
        axis,
    )
    .marker(best as f64 / (NZ - 1) as f64)
    .output("Absorbed · W", p[1] * p[2] / 100.)
    .output("Axial peak · mm", z)
    .output("Temperature rise · K", heat)
    .output("Stored heat · J", energy)
    .output("Relative intensity", peak)
    .metric("Absorbed", format!("{:.2} W", p[1] * p[2] / 100.))
    .metric("Stored heat", format!("{energy:.3} J"))
    .metric("Center rise", format!("{heat:.2} K"))
    .metric("Center delay", format!("{waves:.3} waves"))
    .metric("Peak in window", format!("{z:.2} mm"))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deposition_and_recovery() {
        let mut p = [200., 4., 10., 1., 1., 150., 0., 12., 1.6, 1.];
        let t = window(&p);
        assert!((t.iter().sum::<f64>() * CAP * 8. - 0.060).abs() < 1e-10);
        p[6] = 12.;
        assert!(row(&window(&p), 0.) < row(&t, 0.));
        p[1] = 0.;
        let (_, cold) = field(&window(&p), &p);
        assert!(max_at(&field(&t, &p).1) < max_at(&cold));
        assert!((max_at(&cold) as i32 - 120).abs() <= 2);
        p[7] = 0.;
        assert_eq!(cold, field(&t, &p).1);
    }
}
