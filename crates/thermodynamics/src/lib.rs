//! Cell-centred finite volumes on a thin plate. Distances in mm, time
//! in seconds, diffusivity in mm²/s. Uniform areal heat capacity.
pub const W: usize = 160;
pub const H: usize = 80;
pub const DX: f64 = 0.25;
pub const CAP: f64 = 200. * DX * DX * 1e-6; // joules per kelvin per cell
#[derive(Clone, Copy)]
pub struct Plate {
    pub left: f64,
    pub right: f64,
    pub interface: f64,
    pub fixed: bool,
    pub loss: f64,
}
impl Plate {
    fn faces(self) -> ([f64; W], [f64; W]) {
        let a = std::array::from_fn(|i| {
            if (i as f64 + 0.5) < self.interface * W as f64 {
                self.left
            } else {
                self.right
            }
        });
        let k = std::array::from_fn(|i| {
            let j = (i + 1).min(W - 1);
            2. * a[i] * a[j] / (a[i] + a[j])
        });
        (a, k)
    }
    /// Cell faces use the harmonic mean conductivity. One equal and
    /// opposite flux per shared face preserves heat at material boundaries.
    pub fn run(self, source: &Source<'_>, time: f64) -> Vec<f64> {
        let (a, k) = self.faces();
        let mut temp = vec![0.; W * H];
        let mut next = temp.clone();
        let mut t = 0.;
        let mut pulse = 0;
        let limit = 0.15 * DX * DX / self.left.max(self.right);
        loop {
            if source.period > 0.
                && t + 1e-10 >= pulse as f64 * source.period
                && t < source.duration
            {
                let width = source.period.min(source.duration - t);
                source.add(&mut temp, t, source.power * width);
                pulse += 1;
            }
            if t >= time - 1e-10 {
                break;
            }
            let mut dt = limit.min(time - t);
            if source.period > 0. && t < source.duration {
                dt = dt.min(pulse as f64 * source.period - t);
            }
            if t < source.duration {
                dt = dt.min(source.duration - t);
            }
            let f = dt / (DX * DX);
            for j in 0..H {
                let row = j * W;
                for i in 0..W {
                    let n = row + i;
                    let q = temp[n];
                    let missing = if self.fixed { -2. * a[i] * q } else { 0. };
                    let l = if i > 0 {
                        k[i - 1] * (temp[n - 1] - q)
                    } else {
                        missing
                    };
                    let r = if i + 1 < W {
                        k[i] * (temp[n + 1] - q)
                    } else {
                        missing
                    };
                    let up = if j > 0 {
                        a[i] * (temp[n - W] - q)
                    } else {
                        missing
                    };
                    let down = if j + 1 < H {
                        a[i] * (temp[n + W] - q)
                    } else {
                        missing
                    };
                    next[n] = q + f * (l + r + up + down) - dt * self.loss * q;
                }
            }
            if source.period == 0. && t < source.duration {
                source.add(&mut next, t + dt / 2., source.power * dt);
            }
            std::mem::swap(&mut temp, &mut next);
            t += dt;
        }
        temp
    }
}
pub struct Source<'a> {
    pub path: &'a [[f64; 2]],
    pub radius: f64,
    pub power: f64,
    pub duration: f64,
    pub period: f64,
}
impl Source<'_> {
    fn add(&self, temp: &mut [f64], t: f64, joules: f64) {
        let pos = (t / self.duration).clamp(0., 1.) * (self.path.len() - 1) as f64;
        let j = pos.floor() as usize;
        let at = |axis: usize| {
            self.path[j][axis] * (1. - pos.fract())
                + self.path[(j + 1).min(self.path.len() - 1)][axis] * pos.fract()
        };
        let (x, y) = (at(0) * W as f64, at(1) * H as f64);
        let r = self.radius / DX;
        let weight = |c: f64, n: usize| {
            let lo = (c - 4. * r) as usize;
            let hi = ((c + 4. * r).ceil() as usize).min(n);
            let mut w: Vec<_> = (lo..hi)
                .map(|i| (-0.5 * ((i as f64 + 0.5 - c) / r).powi(2)).exp())
                .collect();
            let sum = w.iter().sum::<f64>();
            for v in &mut w {
                *v /= sum;
            }
            (lo, w)
        };
        let (x0, u) = weight(x, W);
        let (y0, v) = weight(y, H);
        for (j, wy) in v.iter().enumerate() {
            for (i, wx) in u.iter().enumerate() {
                temp[(j + y0) * W + i + x0] += wx * wy * joules / CAP;
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn energy_balance() {
        let plate = Plate {
            left: 2.,
            right: 25.,
            fixed: false,
            loss: 0.,
            interface: 0.5,
        };
        for period in [0., 0.02] {
            let s = Source {
                path: &[[0., 0.], [1., 1.]],
                radius: 0.7,
                power: 2.,
                duration: 0.1,
                period,
            };
            let field = plate.run(&s, 0.15);
            assert!((field.iter().sum::<f64>() * CAP - 0.2).abs() < 1e-10);
            assert!(field.iter().all(|x| *x >= 0.));
            assert!(
                Plate {
                    fixed: true,
                    ..plate
                }
                .run(&s, 0.15)
                .iter()
                .sum::<f64>()
                    < field.iter().sum()
            );
        }
    }
    #[test]
    fn gaussian_broadening() {
        let p = Plate {
            left: 8.,
            right: 8.,
            fixed: false,
            loss: 0.,
            interface: 0.5,
        };
        let field = p.run(
            &Source {
                path: &[[0.5, 0.5]],
                radius: 1.,
                power: 1.,
                duration: 0.01,
                period: 0.01,
            },
            0.1,
        );
        let variance = field
            .iter()
            .enumerate()
            .map(|(i, t)| t * ((i % W) as f64 + 0.5 - 80.).powi(2) * DX * DX)
            .sum::<f64>()
            / field.iter().sum::<f64>();
        assert!((variance - (1. + 2. * 8. * 0.1)).abs() < 0.005);
    }
}
