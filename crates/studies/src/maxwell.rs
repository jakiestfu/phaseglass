//! Normalized TMz Yee lattice. Half-step magnetic field then full-step electric field.
use super::*;
pub const W: usize = 192;
pub const H: usize = 96;
const N: usize = W * H;
const DT: f32 = 0.65;
type Cell = [f32; 4];
type Metal = unsafe extern "C" fn(*const Cell, *mut Cell, usize, f32, bool) -> bool;
static METAL: std::sync::OnceLock<Metal> = std::sync::OnceLock::new();
/// # Safety
/// The kernel must only access the two W×H arrays during the synchronous call.
pub unsafe fn install(f: Metal) {
    let mut s = ALL
        .iter()
        .find(|a| a.key == "diffraction")
        .unwrap()
        .preset();
    s.values[0] = 110.;
    let g = grid(&s);
    let a = solve(&s, &g, false);
    let mut b = vec![[0.; 4]; N];
    let success = unsafe {
        f(
            g.as_ptr(),
            b.as_mut_ptr(),
            110,
            (TAU * DT as f64 / s.values[1]) as f32,
            false,
        )
    };
    if success
        && a.iter()
            .flatten()
            .zip(b.iter().flatten())
            .all(|(x, y)| (x - y).abs() < 0.0002)
    {
        let _ = METAL.set(f);
    }
}
fn grid(s: &Setup) -> Vec<Cell> {
    let p = &s.values;
    let controls = s.definition().unwrap().controls;
    let value = |name: &str| {
        controls
            .iter()
            .position(|c| c.name == name)
            .map_or(0., |i| p[i])
    };
    let gap = value("Opening") as i32;
    let phase_step = value("Phase").to_radians();
    let mut cells = vec![[0.; 4]; N];
    let key = s.study.as_str();
    let tilt = matches!(key, "tirfield" | "evanescent");
    let sx = (value("Source X") * 1.92).round() as i32;
    let sy = (value("Source Y") * 0.96).round() as i32;
    for (i, cell) in cells.iter_mut().enumerate() {
        let x = (i % W) as i32;
        let y = (i / W) as i32;

        let dy = (y - 48).abs();
        let edge = x.min(y).min(191 - x).min(95 - y);
        let mut wall = edge == 0;
        let mut glass = false;
        let mut src = if x == sx && y == sy { 1. } else { 0. };
        let mut phase = 0.;
        match key {
            "microwave" => wall |= edge < 5,
            "waveguide" => wall |= dy == gap && x > 8 && x < 175,
            "diffraction" => wall |= x == 81 && dy > gap / 2,
            "resonator" => {
                wall |=
                    ((x == 66 || x == 124) && dy > gap / 2) || (dy == 31 && (66..=124).contains(&x))
            }
            "antenna" => {
                if x == sx && (y - sy).abs() == 10 {
                    src = 1.;
                    phase = if y > sy { phase_step } else { -phase_step }
                }
            }
            "crystal" => {
                glass = (66..132).contains(&x)
                    && ((x + 5) % 11 - 5).pow(2) + ((y + 1) % 11 - 5).pow(2) <= 10
            }
            _ if tilt => {
                let d = x - y - 48;
                glass = d < 0 || (key == "evanescent" && d >= gap);
                if x == sx {
                    src = (-((y - sy) as f64 / 11.).powi(2)).exp();
                }
            }
            _ => {}
        }
        let damping = if key == "microwave" {
            1.
        } else {
            (-0.0025 * (11 - edge).max(0).pow(2) as f64).exp()
        };
        *cell = [
            if wall {
                0.
            } else if glass {
                1. / p[2].powi(2) as f32
            } else {
                1.
            },
            damping as f32,
            src as f32,
            phase as f32,
        ];
    }
    for m in &s.marks {
        super::paint(&m.path, W, H, 1, |i| match m.tool {
            0 => cells[i][0] = 0.,
            1 => cells[i][0] = 1. / p[2].powi(2) as f32,
            _ => cells[i][2] = 0.18,
        })
    }
    super::paint(&s.stroke, W, H, 1, |i| match *p.last().unwrap() as usize {
        0 => cells[i][0] = 0.,
        1 => cells[i][0] = 1. / p[2].powi(2) as f32,
        _ => cells[i][2] = 0.18,
    });
    cells
}
fn cpu(grid: &[Cell], field: &mut [Cell], steps: usize, omega: f32, pulse: bool) {
    for k in 0..steps {
        for i in W + 1..N - W - 1 {
            let a = field[i][0];
            let d = grid[i][1];
            field[i][1] = d * (field[i][1] - DT * (field[i + W][0] - a));
            field[i][2] = d * (field[i][2] + DT * (field[i + 1][0] - a));
        }
        let u = k as f32 * omega;
        let env = if pulse {
            (-((u - 10.) / 4.).powi(2)).exp()
        } else {
            (u / 8.).min(1.)
        };
        for i in W + 1..N - W - 1 {
            let [inv, d, src, phase] = grid[i];
            let curl = field[i][2] - field[i - 1][2] - field[i][1] + field[i - W][1];
            let force = if src == 0. {
                0.
            } else {
                env * src * (u + phase).sin()
            };
            field[i][0] = if inv == 0. {
                0.
            } else {
                d * (field[i][0] + DT * inv * curl + force)
            };
        }
    }
}
fn solve(s: &Setup, grid: &[Cell], gpu: bool) -> Vec<Cell> {
    let n = s.values[0] as usize;
    let omega = (TAU * DT as f64 / s.values[1]) as f32;
    let pulse = s
        .definition()
        .unwrap()
        .controls
        .iter()
        .zip(&s.values)
        .any(|(c, &value)| c.name == "Pulse" && value > 0.);
    let mut f = vec![[0.; 4]; N];
    if gpu && let Some(metal) = METAL.get() {
        // The callback copies to shared Metal storage and waits for completion.
        if unsafe { metal(grid.as_ptr(), f.as_mut_ptr(), n, omega, pulse) } {
            return f;
        }
        f.fill([0.; 4]);
    }
    cpu(grid, &mut f, n, omega, pulse);
    f
}
pub fn render(s: &Setup) -> Frame {
    let g = grid(s);
    let field = solve(s, &g, true);
    let mut im = Image::new();
    let data: Vec<f64> = field
        .iter()
        .map(|&[e, x, y, _]| match s.mode {
            0 => e,
            1 => x.hypot(y),
            _ => -e * y,
        } as f64)
        .collect();
    let peak = data.iter().map(|x| x.abs()).fold(0., f64::max);
    let energy = field
        .iter()
        .zip(&g)
        .map(|([e, x, y, _], c)| 0.5 * (e * e / c[0].max(0.001) + x * x + y * y) as f64)
        .sum::<f64>();
    let flux = field
        .chunks(W)
        .map(|r| (-r[154][0] * r[154][2]) as f64)
        .sum::<f64>();
    im.map(|x, y| {
        let i = (x as usize / 5) + (y as usize / 5) * W;
        if g[i][0] == 0. {
            return WHITE * 0.16;
        }
        let a = super::interp(&data, W, H, x / 5., y / 5.) / (peak * 0.18).max(0.003);
        let col = if a < 0. { GOLD } else { ICE };
        col * (a.abs() as f32).powf(1.6) + ICE * (1. - g[i][0]) * 0.038
    });
    if s.mode == 2 {
        for j in (4..H).step_by(7) {
            for i in (4..W).step_by(7) {
                let [e, hx, hy, _] = field[j * W + i];
                let d = v((-e * hy) as f64, (e * hx) as f64);
                if d.length() > peak * 0.012 {
                    im.arrow(v(i as f64, j as f64) * 5., d.normalize() * 13., WHITE * 0.6)
                }
            }
        }
    }
    Frame::new(
        im,
        "TMz   ·   center cut   ·   cyan positive / amber negative   ·   relative exposure",
        ["Eᶻ", "|H|", "Sₓ"][s.mode],
        "0",
        "191 cells",
        data[48 * W..49 * W].to_vec(),
    )
    .output("Energy · normalized", energy)
    .output("Right flux · normalized", flux)
    .output("Peak field", peak)
    .metric("Field energy", format!("{energy:.4}"))
    .metric("Flux at x = 154", format!("{flux:.4}"))
    .metric("Peak", format!("{peak:.4}"))
}
pub fn check_kernel() -> bool {
    if METAL.get().is_none() {
        return false;
    }
    let mut s = ALL
        .iter()
        .find(|l| l.key == "diffraction")
        .unwrap()
        .preset();
    s.values[0] = 110.;
    let g = grid(&s);
    let a = solve(&s, &g, false);
    let b = solve(&s, &g, true);
    a.iter()
        .flatten()
        .zip(b.iter().flatten())
        .all(|(x, y)| (x - y).abs() < 0.0002)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn causality() {
        let mut s = ALL
            .iter()
            .find(|l| l.key == "diffraction")
            .unwrap()
            .preset();
        s.values[0] = 25.;
        let g = grid(&s);
        let a = solve(&s, &g, false);
        assert!(a[48 * W + 33][0].abs() > 0.001);
        assert!(a[48 * W + 63][0] == 0.);
        assert!(g.iter().zip(a).all(|(c, f)| c[0] != 0. || f[0] == 0.))
    }
}
