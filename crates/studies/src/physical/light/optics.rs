use super::*;
// Approximate line centers. Optical table uses air nm, IR fundamentals
// converted from vacuum wavenumbers. Intensities are illustrative.
pub(super) const H: &[(f64, f64)] = &[(410.17, 0.23), (434.05, 0.38), (486.13, 0.65), (656.28, 1.)];
const HE: &[(f64, f64)] = &[
    (402.62, 0.18),
    (447.15, 0.6),
    (471.31, 0.28),
    (492.19, 0.24),
    (501.57, 0.52),
    (587.56, 1.),
    (667.82, 0.6),
    (706.52, 0.54),
];
const NA: &[(f64, f64)] = &[
    (568.82, 0.08),
    (588.995, 1.),
    (589.592, 0.52),
    (616.075, 0.06),
];
pub(super) const CO2: &[(f64, f64)] = &[(1e7 / 2349., 1.), (1e7 / 667., 0.52)];
pub(super) const WATER: &[(f64, f64)] =
    &[(1e7 / 3756., 0.83), (1e7 / 3657., 0.58), (1e7 / 1595., 1.)];
pub(super) fn library(i: usize) -> (&'static str, &'static [(f64, f64)]) {
    match i {
        1 => ("Hydrogen", H),
        2 => ("Helium", HE),
        3 => ("Sodium", NA),
        4 => ("Carbon dioxide", CO2),
        5 => ("Water", WATER),
        _ => ("None", &[]),
    }
}
pub(super) fn filter(s: &mut Light, lines: &[(f64, f64)], depth: f64, width: f64) {
    for &(nm, a) in lines {
        s.line(nm, nm * width, (-depth * a).exp_m1());
    }
}
const N: usize = 881;
fn spread(nm: f64, sigma: f64, r: f64, dx: f64) -> f64 {
    (sigma * sigma + (nm / (2.35482 * r)).powi(2) + dx * dx / 12.)
        .sqrt()
        .max(dx * 0.45)
}
pub(super) fn sample_light(src: &Light, range: [f64; 2], r: f64) -> Vec<f64> {
    let [lo, hi] = range;
    let dx = (hi - lo) / (N - 1) as f64;
    let mut flux: Vec<_> = (0..N)
        .map(|i| {
            let x = lo + i as f64 * dx;
            let loss = src
                .deficits
                .iter()
                .map(|&[nm, sigma, d]| {
                    let w = spread(nm, sigma, r, dx);
                    d * sigma / w * gauss((x - nm) / w)
                })
                .sum::<f64>();
            src.background(x) * (1. - loss).max(0.)
        })
        .collect();
    // Gaussian line spread, FWHM λ/R. The pixel response is approximated by
    // an equal-variance Gaussian. Preserve area when broadening each line.
    for absorption in [false, true] {
        for &[nm, sigma, peak] in &src.lines {
            if (peak < 0.) != absorption {
                continue;
            }
            let spread = spread(nm, sigma, r, dx);
            let first = ((nm - lo - 6. * spread) / dx).max(0.) as usize;
            let end = (((nm - lo + 6. * spread) / dx).ceil().max(0.) as usize).min(N);
            for (i, f) in flux.iter_mut().enumerate().take(end).skip(first) {
                let l = peak * sigma / spread * gauss((lo + i as f64 * dx - nm) / spread);
                if absorption { *f *= 1. + l } else { *f += l }
            }
        }
    }
    for (i, x) in flux.iter_mut().enumerate() {
        let nm = lo + i as f64 * dx;
        *x *= src.throughput;
        if nm < src.range[0] - dx * 0.001 || nm > src.range[1] + dx * 0.001 {
            *x = 0.
        }
    }
    flux
}
fn draw(im: &mut Image, data: &[f64], range: [f64; 2], y: f64, height: f64, trace: f64) {
    let peak = data.iter().copied().fold(1e-15, f64::max);
    let floor = data.iter().copied().fold(peak, f64::min);
    let lift = if peak - floor > 1e-10 && floor > 0.7 * peak {
        floor
    } else {
        0.
    };
    let weights: Vec<_> = (0..=(height * 1.8) as usize)
        .map(|j| {
            let d = j as f64 / height;
            (0.87 * (-2. * d.powi(6)).exp() + 0.13 * (-d * d).exp()) as f32
        })
        .collect();
    let mut last = None;
    for (i, &a) in data.iter().enumerate() {
        let x = i as i32 + 40;
        let nm = range[0] + (range[1] - range[0]) * i as f64 / (N - 1) as f64;
        let c = if nm > 760. {
            GOLD.lerp(RED, ((nm / 760.).ln() / 2.).min(1.) as f32)
        } else {
            tint(nm)
        };
        let l = (a / peak).sqrt();
        let edge = (height * 1.8) as i32;
        for j in -edge..=edge {
            im.add(
                x,
                y as i32 + j,
                c * (weights[j.unsigned_abs() as usize] * l as f32),
            );
        }
        if trace > 0. {
            let pt = v(
                x as f64,
                y - height * 1.5 - trace * (a - lift) / (peak - lift),
            );
            if let Some(prev) = last {
                im.line(prev, pt, c * 1.4 + WHITE * 0.52);
            }
            last = Some(pt);
        }
    }
}
pub(super) fn instrument(mut im: Image, result: ResultLight, settings: &[f64], s: &Setup) -> Frame {
    let [r, reference, zoom, probe] = params(settings);
    let ResultLight {
        light,
        name,
        mut metrics,
        plot,
    } = result;
    let (refname, pattern) = library(reference as usize);
    let compare = s.mode == 2;
    let [mut a, mut b] = light.range;
    let mut reference_light = Light::emission([a, b]);
    for &(n, k) in pattern {
        reference_light.line(n, n * 0.0002, k);
    }
    let original = reference == 0. && s.comparison.is_none();
    let second = s
        .comparison
        .as_ref()
        .unwrap_or(if original { &light } else { &reference_light });
    if s.comparison.is_some() {
        a = a.min(second.range[0]);
        b = b.max(second.range[1]);
    }
    let width = (b - a) / zoom;
    let probe_nm = a + probe * (b - a) * 0.01;
    let lo = (probe_nm - 0.5 * width).clamp(a, (b - width).max(a));
    let range = [lo, lo + width];
    let data = sample_light(&light, range, r);
    let u = ((probe_nm - lo) / width).clamp(0., 1.);
    let val = data[(u * (N - 1) as f64).round() as usize];
    let label = if range[0] < 380. || range[1] > 760. {
        " · UV/IR false color"
    } else {
        ""
    };
    let mut caption = format!("{name}{label}");
    if s.mode == 0 {
        draw(&mut im, &data, range, 449., 10., 0.);
    } else {
        let base = if compare { 176. } else { 315. };
        let h = if compare { 26. } else { 58. };
        draw(
            &mut im,
            &data,
            range,
            base,
            h,
            if compare { 98. } else { 173. },
        );
        if compare {
            let bdata = sample_light(second, range, if original { 1e12 } else { r });
            draw(&mut im, &bdata, range, 408., h, 98.);
            let title = if s.comparison.is_some() {
                "Linked light"
            } else if original {
                "Before instrument"
            } else {
                refname
            };
            caption = format!("Top · {name}   /   Bottom · {title} · independent scales{label}");
        }
        for &(n, _) in pattern {
            let t = (n - lo) / width;
            if (0.0..=1.).contains(&t) {
                let x = 40. + 880. * t;
                im.line(v(x, base + h), v(x, base + h + 20.), WHITE * 1.7);
                im.stellar(v(x, base + h + 20.), WHITE * 2.);
            }
        }
        if !compare && reference > 0. {
            caption = format!("{name} · {refname} markers{label}");
        }
        let max = data.iter().copied().fold(0., f64::max);
        let min = data.iter().copied().fold(max, f64::min);
        if max - min > 1e-10 && min > 0.7 * max {
            caption.push_str(" · trace expanded");
        }
        let x = 40. + 880. * u;
        im.line(v(x, 14.), v(x, 460.), WHITE * 0.5);
        for i in 0..=40 {
            let x = 40. + 22. * i as f64;
            im.line(
                v(x, 466.),
                v(x, if i % 5 == 0 { 453. } else { 461. }),
                ICE * 0.45,
            );
        }
    }
    metrics.extend([("Probe · nm", probe_nm), ("Relative density", val)]);
    let mut f = if let Some((label, left, right, values)) = plot.filter(|_| s.mode == 0) {
        graph(im, &caption, label, (&left, &right), values, &metrics)
    } else {
        graph(
            im,
            &caption,
            "Relative intensity",
            (
                &format!("{:.3} nm", range[0]),
                &format!("{:.3} nm", range[1]),
            ),
            data,
            &metrics,
        )
        .marker(u)
    };
    f.spectrum = Some(light);
    f
}
