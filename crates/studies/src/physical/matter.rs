use super::*;
use std::sync::OnceLock;

// A single 30° wedge is sufficient for a uniform reservoir and one seed.
// Canonicalize axial lattice coordinates under the dihedral symmetries.
const EDGE: usize = 76;
const STRIDE: usize = EDGE + 1;
const CELLS: usize = STRIDE * STRIDE;
fn address(x: i32, y: i32) -> usize {
    let mut a = [x.unsigned_abs(), y.unsigned_abs(), (x + y).unsigned_abs()];
    a.sort_unstable();
    a[1] as usize * STRIDE + a[0] as usize
}
struct Site {
    id: usize,
    adjacent: [usize; 6],
    weight: usize,
}
fn sites() -> &'static [Site] {
    static SITES: OnceLock<Vec<Site>> = OnceLock::new();
    SITES.get_or_init(|| {
        let mut result = Vec::new();
        for i in 0..EDGE as i32 {
            for j in 0..=i.min(EDGE as i32 - i - 1) {
                result.push(Site {
                    id: address(i, j),
                    adjacent: [(1, 0), (-1, 0), (0, 1), (0, -1), (1, -1), (-1, 1)]
                        .map(|(a, b)| address(i + a, j + b)),
                    weight: if i == 0 {
                        1
                    } else if j == 0 || i == j {
                        6
                    } else {
                        12
                    },
                });
            }
        }
        result
    })
}
fn grow(n: usize, vapor: f32, deposit: f32, diff: f32) -> (Vec<f32>, Vec<usize>, Vec<f64>) {
    let mut mass = vec![vapor; CELLS];
    mass[0] = 1.;
    let mut mobile = mass.clone();
    let mut born = vec![usize::MAX; CELLS];
    born[0] = 0;
    let mut count = 1;
    let mut history = vec![1.];
    for k in 1..=n {
        if born[(EDGE - 1) * STRIDE] != usize::MAX {
            break;
        }
        for s in sites() {
            let fixed = mass[s.id] >= 1. || s.adjacent.iter().any(|&i| mass[i] >= 1.);
            mobile[s.id] = if fixed { 0. } else { mass[s.id] };
        }
        for s in sites() {
            let i = s.id;
            let avg = s.adjacent.iter().map(|&j| mobile[j]).sum::<f32>() / 6.;
            mass[i] += diff * (avg - mobile[i]) + if mobile[i] == 0. { deposit } else { 0. };
            if mass[i] >= 1. && born[i] == usize::MAX {
                born[i] = k;
                count += s.weight;
            }
        }
        history.push(count as f64);
    }
    (mass, born, history)
}
pub fn dendrite(p: &[f64], mode: usize) -> Frame {
    let [time, beta, gamma, diff] = params(p);
    let (mass, born, history) = grow(time as usize, beta as f32, gamma as f32, diff as f32);
    let last = history.len() - 1;
    let mut im = Image::new();
    let radius = (0..EDGE)
        .rev()
        .find(|i| born[i * STRIDE] != usize::MAX)
        .unwrap();
    let pitch = 215. / (radius.max(27) as f64);
    // Project axial coordinates onto a triangular grid. Draw the bonds to
    // adjoining frozen sites as vectors so the crystal edges scale on Retina.
    let at = |i: i32, j: i32| CENTER + v(i as f64 + 0.5 * j as f64, 0.8660254 * j as f64) * pitch;
    for i in -(EDGE as i32)..=EDGE as i32 {
        for j in -(EDGE as i32)..=EDGE as i32 {
            if (i + j).abs() >= EDGE as i32 {
                continue;
            }
            let key = address(i, j);
            let q = at(i, j);
            if q.y < -8. || q.y > 488. {
                continue;
            }
            if born[key] == usize::MAX {
                if mode == 1 {
                    let f = (1. - mass[key] / beta as f32).max(0.);
                    if f > 0.001 {
                        im.light(q, 0.71 * pitch, VIOLET * f * 0.26);
                    }
                }
                continue;
            }
            let age = born[key] as f32 / last.max(1) as f32;
            let color = if mode == 0 {
                ICE.lerp(WHITE, age * age) * 0.8 + VIOLET * (0.12 * (age * 42.).cos().abs())
            } else {
                JADE * 0.32
            };
            im.light(q, pitch * 0.49, color * 0.48);
            let mut edges = 0;
            for (a, b) in [(1, 0), (0, 1), (1, -1), (-1, 0), (0, -1), (-1, 1)] {
                if born[address(i + a, j + b)] != usize::MAX {
                    if a > 0 || (a == 0 && b == 1) {
                        im.line(q, at(i + a, j + b), color * 0.51);
                    }
                } else {
                    edges += 1;
                }
            }
            if edges >= 2 {
                im.light(q, 1.5, color * 0.48);
            }
        }
    }
    graph(
        im,
        if last < time as usize {
            "Reservoir reached · growth held"
        } else if mode == 0 {
            "White tips are the most recently frozen cells"
        } else {
            "Violet shows depleted vapor around the growing branches"
        },
        "Frozen sites",
        ("Seed", "Now"),
        history.clone(),
        &[
            ("Frozen sites", history[last]),
            ("Axial extent · cells", radius as f64),
        ],
    )
}

// p in MeV/c and length in mm. The canvas y axis points down.
fn track(start: V, heading: f64, k: f64, s: f64) -> V {
    let h = k * s * 0.5;
    let sinc = if h.abs() < 1e-6 {
        1. - h * h / 6.
    } else {
        h.sin() / h
    };
    start + V::from_angle(heading + h) * (s * sinc)
}
pub fn cloudchamber(p: &[f64], mode: usize) -> Frame {
    let [field, time, which, scale, event] = params(p);
    let mut im = Image::new();
    let mut plot = Vec::new();
    let mut values = [0.; 3];
    let mut title = "";
    let seed = event as u32 * 1_000_000;
    if mode == 0 {
        for i in 0..2000 {
            let id = seed + 3 * i;
            let q = v(noise(id) * 960., noise(id + 1) * 480.);
            im.light(q, 1.2, ICE * 0.075 * noise(id + 2) as f32);
        }
    }
    for i in 1..=14u32 {
        let id = seed + 50_000 * i;
        let (kind, charge, momentum) = match i % 5 {
            0 => ("Alpha particle", 2., 140.),
            1 | 3 => ("Electron", -1., 1. + noise(id) * 5.),
            _ => ("Positron", 1., 1. + noise(id) * 5.),
        };
        let k = 0.299792458 * field * charge / (momentum * scale);
        let active = i == which as u32;
        let start = v(120. + 720. * noise(id + 1), 94. + 292. * noise(id + 2));
        let heading = TAU * noise(id + 3);
        let extent = (240. + 380. * noise(id + 4)) * time / 100.;
        let path = |u| track(start, heading, k, u * extent);
        let c = if active {
            GOLD
        } else if charge == 2. {
            WHITE
        } else {
            ICE.lerp(WHITE, 0.54)
        };
        if mode == 1 || active {
            curve(&mut im, 300, c * if mode == 1 { 1.2 } else { 0.48 }, path);
        }
        if mode == 0 {
            let n = (extent * if charge == 2. { 4. } else { 1.65 }) as u32;
            for j in 0..n {
                let pos = path(j as f64 / n as f64);
                let z = id + 5 + 4 * j;
                let q = pos
                    + V::from_angle(noise(z) * TAU)
                        * noise(z + 1)
                        * if charge == 2. { 2.5 } else { 1.4 };
                im.light(
                    q,
                    0.82 + noise(z + 2),
                    c * (0.09 + noise(z + 3) as f32 * 0.28),
                );
            }
        }
        if active {
            title = kind;
            values = [momentum * scale, charge, k * 1000.];
            plot = sample(|u| path(u).y - 240.);
            ring(&mut im, start, V::splat(6.), GOLD);
            im.arrow(start, V::from_angle(heading) * 23., GOLD);
        }
    }
    let mut frame = graph(
        im,
        "",
        "Signed displacement from center · mm",
        ("Origin", "End"),
        plot,
        &[
            ("Momentum · MeV/c", values[0]),
            ("Charge · e", values[1]),
            ("Curvature · m⁻¹", values[2]),
        ],
    );
    frame.caption = format!(
        "{title} · track {} · positive field points out of the chamber",
        which as usize
    );
    frame
}

const COUNT: usize = 50;
fn nearest(delta: V, size: V) -> V {
    delta - (delta / size).round() * size
}
fn lj(r: f64) -> (f64, f64) {
    let a = r.powi(-6);
    (4. * a * (a - 1.), 24. * a * (2. * a - 1.) / r)
}
fn forces(x: &[V; COUNT], size: V) -> ([V; COUNT], f64) {
    let mut f = [V::ZERO; COUNT];
    let mut potential = 0.;
    let (uc, fc) = lj(2.5);
    for (i, a) in x.iter().enumerate() {
        for (j, b) in x[..i].iter().enumerate() {
            let d = nearest(*a - *b, size);
            let rr = d.length_squared();
            if rr >= 6.25 {
                continue;
            }
            let r = rr.sqrt();
            let (u, push) = lj(r);
            let pair = d * ((push - fc) / r);
            f[i] += pair;
            f[j] -= pair;
            potential += u - uc + (r - 2.5) * fc;
        }
    }
    (f, potential)
}
pub fn molecules(p: &[f64], mode: usize) -> Frame {
    let [time, temp, spacing, seed] = params(p);
    let size = v(10., 5.) * spacing;
    let mut x = std::array::from_fn(|i| v((i % 10) as f64 + 0.5, (i / 10) as f64 + 0.5) * spacing);
    let mut u: [V; COUNT] =
        std::array::from_fn(|i| V::from_angle(TAU * noise(seed as u32 * 100 + i as u32)));
    let avg = u.iter().copied().sum::<V>() / COUNT as f64;
    let factor = (2. * temp * (COUNT - 1) as f64
        / u.iter().map(|w| w.distance_squared(avg)).sum::<f64>())
    .sqrt();
    for w in &mut u {
        *w = (*w - avg) * factor;
    }
    let (mut f, mut potential) = forces(&x, size);
    let mut history = vec![];
    let mut path = vec![];
    let mut total = 0.;
    let mut initial = 0.;
    let n = (time * 400.).round() as usize;
    for step in 0..=n {
        let kinetic = 0.5 * u.iter().map(|w| w.length_squared()).sum::<f64>();
        total = kinetic + potential;
        if step == 0 {
            initial = total;
        }
        history.push(kinetic / (COUNT - 1) as f64);
        path.push(x[0]);
        if step == n {
            break;
        }
        for i in 0..COUNT {
            u[i] += 0.00125 * f[i];
            x[i] = (x[i] + u[i] * 0.0025).rem_euclid(size);
        }
        (f, potential) = forces(&x, size);
        for i in 0..COUNT {
            u[i] += 0.00125 * f[i];
        }
    }
    let mut im = Image::new();
    let at = |q: V| v(50., 25.) + q * 86. / spacing;
    for pair in path.windows(2) {
        if pair[0].distance(pair[1]) < 1. {
            im.line(at(pair[0]), at(pair[1]), GOLD);
        }
    }
    for i in 0..COUNT {
        if mode == 0 {
            for j in 0..i {
                let d = x[i].distance(x[j]);
                if d < 1.65 {
                    im.line(at(x[i]), at(x[j]), ICE * (1.65 - d) as f32);
                }
            }
        }
        let color = if i == 0 {
            GOLD
        } else if mode == 0 {
            ICE.lerp(JADE, 0.15 * f[i].length().ln_1p() as f32)
        } else {
            VIOLET.lerp(GOLD, (u[i].length() * 0.2).min(1.) as f32)
        };
        bead(&mut im, at(x[i]), 22. / spacing, color);
        if mode == 1 {
            im.arrow(at(x[i]), u[i] * 9., WHITE * 0.65);
        }
    }
    graph(
        im,
        "Periodic cell · gold tracks one molecule · reduced units",
        "Kinetic temperature",
        ("Release", "Now"),
        history,
        &[
            ("Energy · ε", total),
            ("Drift · ε", total - initial),
            ("Potential · ε", potential),
        ],
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn growth_and_symmetry() {
        assert_eq!(address(3, 2), address(-2, 5));
        let (_, _, h) = grow(180, 0.54, 0.002, 0.5);
        assert!(h.last().unwrap() > &30. && h.windows(2).all(|ab| ab[0] <= ab[1]));
    }
    #[test]
    fn curvature_and_conservation() {
        assert!((track(V::ZERO, 0., 0.1, TAU / 0.1)).length() < 1e-9);
        assert_eq!(track(V::ZERO, 0., 0., 5.), v(5., 0.));
        assert_eq!(nearest(v(9.8, 0.), v(10., 5.)).x, 9.8 - 10.);
        let frame = molecules(&[1., 0.65, 1.32, 14.], 0);
        assert!(frame.outputs[1].1.abs() < 0.1);
    }
}
