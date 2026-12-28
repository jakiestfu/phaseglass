use super::*;
use thermodynamics::{CAP, H, Plate, Source, W};

pub(super) fn palette(t: f64) -> Color {
    let stops = [
        Color::ZERO,
        Color::new(0.013, 0.017, 0.19),
        Color::new(0.21, 0.033, 0.48),
        Color::new(0.94, 0.045, 0.16),
        Color::new(1.65, 0.41, 0.031),
        Color::new(2.13, 1.28, 0.31),
        WHITE * 3.,
    ];
    let u = (t.max(0.) / 1.3).ln_1p() * 2.;
    let i = (u as usize).min(stops.len() - 2);
    stops[i].lerp(stops[i + 1], (u - i as f64).min(1.) as f32)
}
pub fn render(s: &Setup) -> Frame {
    let p = &s.values;
    let plate = Plate {
        left: p[5],
        right: p[6],
        interface: p[7] * 0.01,
        fixed: p[8] != 0.,
        loss: p[9],
    };
    let default: Vec<_> = match s.study.as_str() {
        "paint" => (0..160)
            .map(|i| {
                let t = i as f64 / 159.;
                [
                    0.13 + 0.74 * t,
                    0.5 + 0.255 * (TAU * (1.6 * t - 0.12)).sin(),
                ]
            })
            .collect(),
        "junction" => vec![[0.38, 0.23], [0.62, 0.77]],
        "strain" => vec![[0.3, 0.68], [0.5, 0.32], [0.7, 0.68]],
        _ => vec![[0.48, 0.49]],
    };
    let source = Source {
        path: if s.stroke.is_empty() {
            &default
        } else {
            &s.stroke
        },
        power: p[1],
        radius: p[2],
        duration: p[3] * 0.001,
        period: p[4] * 0.001,
    };
    let values = plate.run(&source, p[0] * 0.001);
    let at = |x: f64, y: f64| {
        let u = (x * W as f64 - 0.5).clamp(0., (W - 1) as f64);
        let v = (y * H as f64 - 0.5).clamp(0., (H - 1) as f64);
        let row = |j: usize| {
            let i = u as usize + j * W;
            values[i] + (values[(i + 1).min(values.len() - 1)] - values[i]) * u.fract()
        };
        let a = row(v as usize);
        a + (row((v as usize + 1).min(H - 1)) - a) * v.fract()
    };
    let strain = s.study == "strain";
    let factor = if strain { p[10] } else { 1. };
    let mut im = Image::new();
    if s.mode == 2 {
        // Back-to-front orthographic strips. Relief maps temperature to
        // exaggerated height, independent of mechanical strain.
        let mut top = [480.; WIDTH];
        for j in 0..=240 {
            let y = j as f64 / 240.;
            let mut last = None;
            for i in 0..=780 {
                let x = i as f64 / 780.;
                let t = at(x, y) * factor;
                let u = (50. + x * 778. + y * 82.) as usize;
                let h = 152. + y * 290. - (t / 10.).ln_1p() * 43.;
                let col = palette(if strain { t / 12. } else { t });
                for r in (h.max(0.) as i32)..(top[u] as i32) {
                    im.add(u as i32, r, col * 0.64 + ICE * 0.009);
                }
                top[u] = h;
                let pos = v(u as f64, h);
                if let Some(prev) = last
                    && j % 7 == 0
                {
                    im.line(prev, pos, col * 0.7 + ICE * 0.07);
                }
                last = Some(pos);
            }
        }
    } else {
        im.map(|x, y| {
            let t = at(x / 960., y / 480.) * factor;
            let iso = (-95. * (PI * (t * 0.1).ln_1p() * 4.).sin().powi(2)).exp();
            palette(if strain { t / 12. } else { t }) * (1. + 0.56 * iso as f32)
        });
        if plate.left != plate.right {
            for y in (0..480).step_by(10) {
                im.line(
                    v(960. * plate.interface, y as f64),
                    v(960. * plate.interface, y as f64 + 5.),
                    WHITE * 0.28,
                );
            }
        }
        if s.mode == 1 {
            for i in 0..34 {
                for j in 0..17 {
                    let x = (i as f64 + 0.5) / 34.;
                    let y = (j as f64 + 0.5) / 17.;
                    let q = v(
                        at(x - 1. / 160., y) - at(x + 1. / 160., y),
                        at(x, y - 1. / 80.) - at(x, y + 1. / 80.),
                    );
                    let d = q.length();
                    if d > 0.04 {
                        im.arrow(
                            v(x * 960., y * 480.),
                            q.normalize() * (8. + 12. * (d / 5.).tanh()),
                            WHITE * (d.min(1.) as f32 * 2.),
                        );
                    }
                }
            }
        }
    }
    let y = s.section.unwrap_or(0.5);
    let peak = values.iter().copied().fold(0., f64::max);
    let mut f = Frame::new(
        im,
        format!(
            "{}    ·    section {:.1} mm from top",
            if s.mode == 2 {
                "Logarithmic height"
            } else if s.mode == 1 {
                "Heat flow direction"
            } else if strain {
                "Free thermal strain"
            } else {
                "Temperature rise"
            },
            20. * y
        ),
        if strain {
            "Free strain · µε"
        } else {
            "Temperature rise · K"
        },
        "0 mm",
        "40 mm",
        sample(|x| at(x, y) * factor),
    )
    .output("Peak rise · K", peak)
    .output("Stored heat · mJ", values.iter().sum::<f64>() * CAP * 1000.)
    .metric("Peak rise", format!("{peak:.2} K"))
    .metric(
        "Stored heat",
        format!("{:.2} mJ", values.iter().sum::<f64>() * CAP * 1000.),
    );
    if strain {
        f = f
            .output("Peak strain · µε", peak * factor)
            .metric("Peak free strain", format!("{:.1} µε", peak * factor));
    }
    f
}
