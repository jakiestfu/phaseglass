//! Reproducible sweeps over the same validated inputs used by interactive studies.
use super::*;

#[derive(Serialize)]
pub struct Axis {
    #[serde(flatten)]
    control: &'static Control,
    current: f64,
    stage: Option<usize>,
    index: usize,
}
pub fn axes(s: &Setup) -> Result<Vec<Axis>, String> {
    let study = s.definition()?;
    let mut axes = vec![];
    if let Some(l) = &s.line {
        for (stage, def) in line::STAGES.iter().enumerate() {
            for (index, control) in def.controls.iter().enumerate() {
                axes.push(Axis {
                    control,
                    current: l.values[stage][index],
                    stage: Some(stage),
                    index,
                });
            }
        }
    }
    for (index, control) in study.controls.iter().enumerate() {
        if s.line.is_none() || line::independent(study.key).unwrap().contains(&index) {
            axes.push(Axis {
                control,
                current: s.values[index],
                stage: None,
                index,
            });
        }
    }
    Ok(axes)
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Scan {
    /// Protocol and solver revision. Bump on incompatible input or model changes.
    pub version: u32,
    pub setup: Setup,
    pub x: usize,
    pub y: Option<usize>,
    pub n: usize,
    /// Full grid width, uniform half-width or Gaussian sigma, as a fraction of control range.
    pub span: f64,
    pub jitter: bool,
    pub gaussian: bool,
    pub seed: u32,
}
#[derive(Serialize)]
pub struct Point {
    pub x: f64,
    pub y: Option<f64>,
    pub values: Vec<f64>,
    pub warning: String,
}
#[derive(Serialize)]
pub struct Row {
    pub names: Vec<&'static str>,
    pub points: Vec<Point>,
}
impl Scan {
    fn checked(&self) -> Result<Vec<Axis>, String> {
        let a = axes(&self.setup)?;
        if self.version != 1
            || !(2..=64).contains(&self.n)
            || !(0.00001..=1.).contains(&self.span)
            || self.x >= a.len()
            || self.y.is_some_and(|i| i >= a.len() || i == self.x)
        {
            return Err("Invalid scan settings or unsupported version".into());
        }
        Ok(a)
    }
    pub fn rows(&self) -> usize {
        if self.y.is_some() || self.jitter {
            self.n
        } else {
            1
        }
    }
    fn sample(&self, a: &Axis, i: usize, random: &mut impl FnMut() -> f64) -> f64 {
        let c = a.control;
        let w = self.span * (c.max - c.min);
        let v = if self.jitter {
            // Rejection sampling conditions the noise on the valid control interval.
            loop {
                let z = if self.gaussian {
                    (-2. * random().ln()).sqrt() * (TAU * random()).cos()
                } else {
                    2. * random() - 1.
                };
                let x = a.current + w * z;
                if (c.min..=c.max).contains(&x) {
                    break x;
                }
            }
        } else {
            let low = (a.current - w * 0.5).min(c.max - w).max(c.min);
            low + w * i as f64 / (self.n - 1) as f64
        };
        let x = if c.step >= 1. { v.round() } else { v };
        x.clamp(c.min, c.max)
    }
    pub fn at(&self, i: usize, j: usize) -> Result<Setup, String> {
        let a = self.checked()?;
        if i >= self.n || j >= self.rows() {
            return Err("Point outside scan".into());
        }
        let mut s = self.setup.clone();
        // Independent counter stream per point keeps preview, cancellation and CLI replay identical.
        let mut state = ((self.seed as u64) << 32) | (j * self.n + i) as u64;
        let mut random = || {
            state = state.wrapping_add(0x9e3779b97f4a7c15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
            (((z ^ (z >> 31)) >> 12) as f64 + 0.5) / 4503599627370496.
        };
        for (k, index) in [(Some(self.x), i), (self.y, j)] {
            let Some(k) = k else { continue };
            let axis = &a[k];
            let value = self.sample(axis, index, &mut random);
            if let Some(stage) = axis.stage {
                s.line.as_mut().unwrap().values[stage][axis.index] = value;
            } else {
                s.values[axis.index] = value;
            }
        }
        s.definition()?;
        Ok(s)
    }
    pub fn row(&self, j: usize) -> Result<Row, String> {
        self.checked()?;
        let mut row = Row {
            names: vec![],
            points: vec![],
        };
        for i in 0..self.n {
            let s = self.at(i, j)?;
            let a = axes(&s)?;
            let f = s.frame()?;
            let raw = f.outputs;
            let mut warning = match s.study.as_str() {
                "focusdrift" if matches!(f.cursor, Some(0.0 | 1.0)) => {
                    "Axial maximum is at the scan boundary.".to_string()
                }
                "rfdrive" if s.values[0] == 0. => "Phase undefined at zero field.".to_string(),
                _ => String::new(),
            };
            if let Some(b) = f.beam {
                warning = b.notice;
            }
            if raw.is_empty()
                || (!row.names.is_empty() && !row.names.iter().copied().eq(raw.iter().map(|x| x.0)))
            {
                return Err("Inconsistent study outputs".into());
            }
            if raw.iter().any(|a| !a.1.is_finite()) {
                return Err("Non-finite scan result".into());
            }
            row.names = raw.iter().map(|a| a.0).collect();
            row.points.push(Point {
                x: a[self.x].current,
                y: self.y.map(|k| a[k].current),
                values: raw.into_iter().map(|a| a.1).collect(),
                warning,
            });
        }
        Ok(row)
    }
    pub fn csv(&self, mut out: impl std::io::Write) -> Result<(), String> {
        let a = self.checked()?;
        let title = |i: usize| {
            format!("{} {}", a[i].control.name, a[i].control.unit)
                .trim()
                .to_string()
        };
        for j in 0..self.rows() {
            let row = self.row(j)?;
            if j == 0 {
                let mut names = vec![title(self.x)];
                if let Some(y) = self.y {
                    names.push(title(y));
                }
                names.extend(row.names.iter().map(|s| s.to_string()));
                names.push("Warning".into());
                writeln!(
                    out,
                    "{}",
                    names
                        .iter()
                        .map(|s| quoted(s))
                        .collect::<Vec<_>>()
                        .join(",")
                )
                .map_err(|e| e.to_string())?;
            }
            for p in row.points {
                let mut cols = std::iter::once(p.x)
                    .chain(p.y)
                    .chain(p.values)
                    .map(|x| x.to_string())
                    .collect::<Vec<_>>();
                cols.push(quoted(&p.warning));
                writeln!(out, "{}", cols.join(",")).map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }
}
fn quoted(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\"\""))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scan() -> Scan {
        Scan {
            version: 1,
            setup: line::workspace(),
            x: 5,
            y: Some(7),
            n: 3,
            span: 0.2,
            jitter: false,
            gaussian: false,
            seed: 13,
        }
    }
    #[test]
    fn bounded_noise_and_one_axis() {
        let mut r = scan();
        r.y = None;
        r.n = 7;
        r.jitter = true;
        r.span = 0.01;
        for j in 0..r.n {
            for i in 0..r.n {
                let l = r.at(i, j).unwrap().line.unwrap();
                assert!((l.values[1][0] - 14.).abs() <= 0.55);
                assert_eq!(l.values[2][0], -49.);
            }
        }
        assert!(r.at(0, r.rows()).is_err());
        r.jitter = false;
        assert_eq!(r.rows(), 1);
        r.x = usize::MAX;
        assert!(r.row(0).is_err());
    }
    #[test]
    fn catalogue_scans() {
        let mut r = scan();
        r.x = 0;
        r.y = Some(1);
        r.n = 2;
        r.span = 1.;
        for lab in ALL {
            r.setup = lab.preset();
            let a = r.row(0).unwrap();
            let b = r.row(1).unwrap();
            assert_eq!(a.names, b.names, "{}", lab.name);
            assert!(!a.names.is_empty());
        }
    }
    #[test]
    fn replay() {
        let mut r = scan();
        assert_eq!(axes(&r.setup).unwrap()[5].control.name, "RF phase");
        assert_eq!(axes(&r.setup).unwrap()[7].control.name, "R₅₆");
        let m = r.row(1).unwrap();
        assert!(m.names.contains(&"Peak power · scaled"));
        assert!((m.points[1].values[0] - 212.9).abs() < 0.1);
        assert_ne!(m.points[0].values, m.points[2].values);
        r.jitter = true;
        r.gaussian = true;
        let original = r.at(2, 1).unwrap();
        assert_eq!(original, r.at(2, 1).unwrap());
        r.seed += 1;
        assert_ne!(original, r.at(2, 1).unwrap());
        r.y = Some(5);
        assert!(r.row(0).is_err());
        r.y = None;
        r.jitter = false;
        let mut out = vec![];
        r.csv(&mut out).unwrap();
        assert_eq!(String::from_utf8(out).unwrap().lines().count(), 4);
        r.version = 2;
        assert!(r.at(0, 0).is_err());
    }
}
