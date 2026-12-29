use super::*;
fn relax(bank: &mut [f64], limit: f64) -> Vec<f64> {
    // Positive flux moves right. A quarter of each unstable excess avoids
    // overshooting when the same column feeds both neighbors.
    let flux: Vec<_> = bank
        .windows(2)
        .map(|p| {
            let d = p[0] - p[1];
            0.25 * d.signum() * (d.abs() - limit).max(0.)
        })
        .collect();
    for (i, &x) in flux.iter().enumerate() {
        bank[i] -= x;
        bank[i + 1] += x;
    }
    flux
}
fn profile(p: &[f64], m: usize, pour: bool) -> Frame {
    let [n, x, h] = params(p);
    let mut bed = vec![0.; 81];
    if !pour {
        bed[..30].fill(h);
    }
    let limit = if pour { h } else { x }.to_radians().tan();
    let mut flux = vec![0.; 80];
    for _ in 0..n as usize {
        if pour {
            let j = x + 40.;
            bed[j as usize] += 1. - j.fract();
            bed[j as usize + 1] += j.fract();
        }
        flux = relax(&mut bed, limit);
    }
    let mut im = Image::new();
    let max = bed.iter().copied().fold(0., f64::max);
    let q = |i: usize| v(80. + 10. * i as f64, 420. - 10. * bed[i]);
    im.line(v(50., 421.), v(910., 421.), WHITE * 0.4);
    for i in 0..81 {
        if m == 0 {
            for j in 0..(bed[i] * 5.) as usize {
                let id = (i * 1300 + 3 * j) as u32;
                im.light(
                    v(q(i).x - 5. + 10. * noise(id), 419. - 2. * j as f64),
                    1.25,
                    GOLD.lerp(WHITE, 0.34 * noise(id + 1) as f32) * 0.66,
                );
            }
        }
        if i < 80 {
            im.line(q(i), q(i + 1), GOLD * 1.63);
            if m == 1 {
                im.line(q(i), v(q(i).x, 420.), ICE * 0.35);
                if i % 3 == 0 && flux[i].abs() > 1e-7 {
                    im.arrow(q(i) - 20. * V::Y, v(90. * flux[i].clamp(-1., 1.), 0.), JADE);
                }
            }
        }
    }
    if pour {
        for i in 0..65 {
            let u = (i as f64 + noise(i)) / 65.;
            im.light(
                v(
                    480. + x * 10. + 4. * (noise(i + 94) - 0.5),
                    31. + u * (389. - 10. * max),
                ),
                1.4,
                GOLD,
            );
        }
    }
    let total = bed.iter().sum();
    graph(
        im,
        "1 cm bins · schematic grains, conserved area",
        "Bed height · cm",
        ("−40 cm", "40 cm"),
        bed,
        &[
            ("Peak · cm", max),
            ("Area · cm²", total),
            ("Transport · cm²/step", flux.iter().map(|d| d.abs()).sum()),
        ],
    )
}
pub fn sand(p: &[f64], m: usize) -> Frame {
    profile(p, m, true)
}
pub fn avalanche(p: &[f64], m: usize) -> Frame {
    profile(p, m, false)
}
pub fn hourglass(p: &[f64], m: usize) -> Frame {
    let [t, d, r, mass] = params(p);
    let flow = 0.58 * 1.5e6 * G.sqrt() * ((d - 1.5 * r) * 0.001).powf(2.5);
    let left = (mass - flow * t).max(0.);
    let mut im = Image::new();
    let neck = d * 1.4;
    for sign in [-1., 1.] {
        curve(&mut im, 200, ICE, |u| {
            let y = u * 404. - 202.;
            CENTER + v(sign * (neck + y.abs() * 0.88), y)
        });
        im.beam(
            CENTER + v(-195., 202. * sign),
            CENTER + v(195., 202. * sign),
            ICE * 0.52,
        );
    }
    for i in 0..3800 {
        let upper = noise(i) < left / mass;
        let frac = if upper { left / mass } else { 1. - left / mass };
        let y = if upper {
            -196. * (noise(i + 4000) * frac).cbrt()
        } else {
            196. * (1. - noise(i + 4000) * frac).cbrt()
        };
        let x = (neck + 0.88 * y.abs()) * (2. * noise(i + 8000) - 1.);
        im.light(
            CENTER + v(x, y),
            1.25,
            if upper || m == 0 {
                GOLD * 0.47
            } else {
                JADE * 0.48
            },
        );
    }
    if left > 0. {
        for i in 0..130 {
            let y = ((noise(i + 12500) + t * 2.).fract()).powi(2) * 196. * (left / mass).cbrt();
            im.light(CENTER + v((noise(i + 13000) - 0.5) * d, y), 1.3, GOLD * 0.7);
        }
    }
    graph(
        im,
        "Discharge through a circular neck · grain positions illustrative",
        "Remaining · g",
        ("0 s", "45 s"),
        sample(|u| (mass - flow * u * 45.).max(0.)),
        &[
            ("Flow capacity · g/s", flow),
            ("Remaining · g", left),
            ("Empty · s", mass / flow),
        ],
    )
    .marker(t / 45.)
}
// Index increases downward. Conservative upwind exclusion flux plus
// diffusion. dz = 1 mm, dt <= 0.025 s for all selectable coefficients.
fn fractions(t: f64, s: f64, d: f64, f: f64) -> [f64; 50] {
    let mut a = [f; 50];
    let n = (40. * t).ceil() as usize;
    for _ in 0..n {
        let previous = a;
        for (i, ab) in previous.windows(2).enumerate() {
            let flux = (s * ab[0] * (1. - ab[1]) + d * (ab[0] - ab[1])) * t / n as f64;
            a[i] -= flux;
            a[i + 1] += flux;
        }
    }
    a
}
pub fn segregation(p: &[f64], m: usize) -> Frame {
    let [t, s, d, f] = params(p);
    let a = fractions(t, s, d, f);
    let mut im = Image::new();
    for (j, &frac) in a.iter().enumerate() {
        let y = 44. + 8. * j as f64;
        if m == 0 {
            for i in 0..89 {
                let seed = (j * 100 + i) as u32;
                let fine = noise(seed) < frac;
                let x = 82. + 9. * i as f64 + 4. * noise(seed + 6000);
                if fine {
                    im.light(v(x, y), 2.2, GOLD);
                } else {
                    bead(&mut im, v(x, y), 3.7, ICE);
                }
            }
        } else {
            let x = 80. + 800. * frac;
            for k in -3..=3 {
                let y = y + k as f64;
                im.line(v(80., y), v(x, y), GOLD * 0.45);
                im.line(v(x, y), v(880., y), ICE * 0.45);
            }
        }
    }
    graph(
        im,
        "Gold fines · blue coarse grains",
        "Fine volume fraction",
        ("Surface", "Floor"),
        a.to_vec(),
        &[("Top fraction", a[0]), ("Bottom fraction", a[49])],
    )
}

#[derive(Clone, Copy)]
struct Disk {
    x: V,
    u: V,
    r: f64,
    inv_mass: f64,
}
fn contact(a: &mut Disk, b: &mut Disk, restitution: f64) -> f64 {
    let d = b.x - a.x;
    if d.length_squared() >= (a.r + b.r).powi(2) {
        return 0.;
    }
    let len = d.length().max(1e-10);
    let n = d / len;
    let overlap = a.r + b.r - len;
    let weight = 1. / (a.inv_mass + b.inv_mass);
    let impulse = -(1. + restitution) * (b.u - a.u).dot(n).min(0.) * weight;
    a.u -= n * impulse * a.inv_mass;
    b.u += n * impulse * b.inv_mass;
    a.x -= n * overlap * weight * a.inv_mass;
    b.x += n * overlap * weight * b.inv_mass;
    overlap
}
// Linked-cell broad phase. Insert a disk only after testing earlier ones.
// The large projectile is handled separately to keep cell size small.
fn contacts(disks: &mut [Disk], cell: f64, restitution: f64) {
    let mut head = [usize::MAX; 48 * 32];
    let mut links = [usize::MAX; 320];
    for i in 0..disks.len() {
        let (before, rest) = disks.split_at_mut(i);
        let a = &mut rest[0];
        let x = ((a.x.x / cell).floor() as i32).clamp(0, 45) as usize + 1;
        let y = ((a.x.y / cell).floor() as i32).clamp(0, 29) as usize + 1;
        let k = x + 48 * y;
        for row in [k - 48, k, k + 48] {
            for &first in &head[row - 1..=row + 1] {
                let mut j = first;
                while j != usize::MAX {
                    contact(a, &mut before[j], restitution);
                    j = links[j];
                }
            }
        }
        links[i] = head[k];
        head[k] = i;
    }
}
fn confine(d: &mut Disk, size: V, open: bool) {
    for j in 0..2 {
        let a = if open && j == 1 {
            f64::NEG_INFINITY
        } else {
            d.r
        };
        let b = size[j] - d.r;
        if d.x[j] < a || d.x[j] > b {
            d.x[j] = d.x[j].clamp(a, b);
            d.u[j] = 0.;
        }
    }
}
pub fn crater(p: &[f64], m: usize) -> Frame {
    let [ms, s, mass, e] = params(p);
    let mut im = Image::new();
    let mut bed = Vec::new();
    let mut ball = Disk {
        x: v(162., 68.),
        u: v(0., s * 1000.),
        r: 16.,
        inv_mass: 1. / mass,
    };
    for j in 0..8 {
        for i in 0..35 {
            bed.push(Disk {
                x: v(
                    7. + 9. * i as f64 + 4.5 * (j % 2) as f64,
                    155.5 - 7.8 * j as f64,
                ),
                u: V::ZERO,
                r: 4.5,
                inv_mass: 1.,
            });
        }
    }
    let mut y = vec![ball.x.y];
    for _ in 0..(ms * 2.).round() as usize {
        for disk in bed.iter_mut().chain(std::iter::once(&mut ball)) {
            disk.u.y += G * 0.5;
            disk.x += disk.u * 0.0005;
        }
        contacts(&mut bed, 9., e);
        for disk in &mut bed {
            contact(disk, &mut ball, e);
            confine(disk, v(324., 160.), true);
        }
        confine(&mut ball, v(324., 160.), true);
        y.push(ball.x.y);
    }
    let screen = |p: V| v(75., 36.) + p * 2.5;
    let mut ejecta = 0;
    for d in bed {
        if d.x.y < 87. {
            ejecta += 1;
        }
        let color = if m == 1 {
            ICE.lerp(GOLD, (d.u.length() / 1100.).min(1.) as f32)
        } else {
            GOLD.lerp(VIOLET, (d.x.y / 190.) as f32)
        };
        bead(&mut im, screen(d.x), d.r * 2.5, color);
    }
    bead(&mut im, screen(ball.x), ball.r * 2.5, JADE);
    graph(
        im,
        "Projectile center measured downward · ejecta counted above 87 mm",
        "Depth coordinate · mm",
        ("Release", "Now"),
        y,
        &[
            ("Center · mm", ball.x.y),
            ("Speed · m/s", ball.u.length() / 1e3),
            ("Ejecta", ejecta as f64),
        ],
    )
}
pub fn jamming(p: &[f64], m: usize) -> Frame {
    let [phi, r, steps, seed] = params(p);
    let mut im = Image::new();
    let size = v(20., 10.);
    let small = (2. * phi / (PI * (1. + r * r))).sqrt();
    let mut disks: Vec<_> = (0..200)
        .map(|i| {
            let k = seed as u32 * 500 + i * 2;
            Disk {
                x: v((i % 20) as f64 + 0.5, (i / 20) as f64 + 0.5)
                    + v(noise(k) - 0.5, noise(k + 1) - 0.5) * 0.55,
                r: small * if i % 2 == 0 { 1. } else { r },
                u: V::ZERO,
                inv_mass: 1.,
            }
        })
        .collect();
    // Shuffle sizes in pairs while keeping both populations equal.
    for i in 0..200 {
        let j = (200. * noise(seed as u32 * 900 + i as u32 + 1)) as usize;
        let temp = disks[i].r;
        disks[i].r = disks[j].r;
        disks[j].r = temp;
    }
    let mut series = vec![];
    let mut count = 0;
    let project = |x: V| v(60., 30.) + 42. * x;
    for k in 0..=steps as usize {
        let last = k == steps as usize;
        if last {
            for d in &disks {
                bead(
                    &mut im,
                    project(d.x),
                    42. * d.r,
                    if d.r == small { ICE } else { VIOLET } * if m == 0 { 0.75 } else { 0.16 },
                );
            }
        }
        let mut energy = 0.;
        count = 0;
        for (i, a) in disks.iter().enumerate() {
            for b in &disks[..i] {
                let squared = a.x.distance_squared(b.x);
                if squared >= (a.r + b.r).powi(2) {
                    continue;
                }
                let overlap = a.r + b.r - squared.sqrt();
                if overlap > 1e-5 {
                    energy += 0.5 * overlap * overlap;
                    count += 1;
                    if last {
                        im.line(
                            project(a.x),
                            project(b.x),
                            GOLD * (overlap * 17.).min(2.) as f32,
                        );
                    }
                }
            }
        }
        series.push(energy);
        if !last {
            contacts(&mut disks, small * r * 2., 0.);
            for d in &mut disks {
                confine(d, size, false);
            }
        }
    }
    let energy = *series.last().unwrap();
    graph(
        im,
        "Amber contacts scale with overlap · unit spring stiffness",
        "Residual overlap energy",
        ("Initial", "Relaxed"),
        series,
        &[
            ("Contacts", count as f64),
            ("Mean coordination", count as f64 / 100.),
            ("Residual energy", energy),
        ],
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn conservation() {
        let mut h = vec![50., 0., 1., 2.];
        for _ in 0..100 {
            relax(&mut h, 0.3);
        }
        assert!((h.iter().sum::<f64>() - 53.).abs() < 1e-10);
        for f in [0.1, 0.5, 0.9] {
            let a = fractions(25., 6., 4., f);
            assert!(a.iter().all(|x| (0.0..=1.).contains(x)));
            assert!((a.iter().sum::<f64>() - f * 50.).abs() < 1e-9);
        }
    }
}
