//! Shared machine settings and the dimensional-to-scaled FEL handoff.
use super::*;
use accelerator::{Bunch, C, Doublet, Profile, REST_MEV};

#[derive(Serialize)]
pub struct Stage {
    pub name: &'static str,
    pub hint: &'static str,
    pub controls: &'static [Control],
}
macro_rules! stage {
    ($name:literal, $hint:literal,
        $(($label:literal, $unit:literal, $min:expr, $max:expr, $value:expr, $step:expr)),+
    ) => {
        Stage {
            name: $name,
            hint: $hint,
            controls: &[$(Control {
                name: $label,
                unit: $unit,
                min: $min as f64,
                max: $max as f64,
                value: $value as f64,
                step: $step as f64,
            }),+],
        }
    }
}
pub static STAGES: &[Stage] = &[
    stage!(
        "Gun",
        "Gaussian bunch at the injector exit. Charge sets the integrated current.",
        ("Charge", "pC", 20, 350, 150, 1),
        ("RMS duration", "ps", 0.4, 2, 0.9, 0.01),
        ("Initial energy", "MeV", 4, 16, 7, 0.1),
        ("RMS spread", "keV", 5, 150, 35, 1),
        ("Emittance", "µm", 0.4, 3, 1.2, 0.01)
    ),
    stage!(
        "RF linac",
        "A 2.856 GHz cavity adds energy. Positive phase raises the energy at the bunch head.",
        ("RF phase", "°", -25, 30, 14, 0.1),
        ("Voltage", "MV", 80, 210, 125, 0.1)
    ),
    stage!(
        "Compressor",
        "Negative R₅₆ shortens a positively chirped bunch. Set it to zero to bypass compression.",
        ("R₅₆", "mm", -95, 35, -49, 0.1)
    ),
    stage!(
        "Focusing",
        "Two thin quadrupoles act oppositely in X and Y. The entrance beam is at a waist.",
        ("Q1 gradient", "T/m", -12, 12, 5.2, 0.1),
        ("Q2 gradient", "T/m", -12, 12, -6.8, 0.1),
        ("Waist radius", "µm", 65, 320, 145, 1)
    ),
    stage!(
        "Transport",
        "Adjust the quadrupole spacing and final drift to change the beam area at the undulator.",
        ("Magnet spacing", "m", 0.12, 1, 0.42, 0.01),
        ("Final drift", "m", 0.1, 1.6, 0.63, 0.01)
    ),
    stage!(
        "Undulator",
        "The radiation carrier tracks the beam centroid. The collective views use normalized 1D dynamics.",
        ("K", "", 0.5, 2.4, 1.35, 0.01),
        ("Period", "mm", 18, 40, 28, 0.1),
        ("Length", "m", 0, 8, 3.8, 0.01)
    ),
];
// Only independent controls remain editable when the accelerator supplies
// the energy, spread, detuning, undulator parameters and interaction length.
pub const OUTPUTS: &[(&str, &[usize])] = &[
    ("undulator", &[0]),
    ("resonance", &[3]),
    ("bunching", &[1]),
    ("seeded", &[1]),
    ("sase", &[1]),
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub stage: usize,
    pub values: Vec<Vec<f64>>,
}
impl Default for Line {
    fn default() -> Self {
        Self {
            stage: 1,
            values: STAGES
                .iter()
                .map(|s| s.controls.iter().map(|c| c.value).collect())
                .collect(),
        }
    }
}
pub fn workspace() -> Setup {
    let mut s = ALL.iter().find(|s| s.key == "seeded").unwrap().preset();
    s.line = Some(Line::default());
    s
}
pub fn independent(key: &str) -> Option<&'static [usize]> {
    OUTPUTS.iter().find(|(id, _)| *id == key).map(|(_, v)| *v)
}
#[derive(Serialize)]
pub struct Summary {
    #[serde(skip)]
    pub(crate) outputs: Vec<(&'static str, f64)>,
    pub stats: Vec<(&'static str, String)>,
    pub charts: Vec<Chart>,
    pub readings: Vec<(&'static str, String)>,
    pub notice: String,
}
#[derive(Serialize)]
pub struct Chart {
    pub title: &'static str,
    pub label: String,
    pub scatter: bool,
    // Unit-square coordinates. For longitudinal views the two axes are
    // arrival time and energy offset. For line plots they are position/value.
    pub data: Vec<[f32; 2]>,
    pub second: Vec<[f32; 2]>,
}
pub(crate) struct Drive {
    pub rho: f64,
    pub energy: f64,
    pub distance: f64,
    pub slip: f64,
    pub profile: Profile,
}
impl Drive {
    pub fn offset(&self, e: f64) -> f64 {
        (e - self.energy) / (self.rho * (self.energy + REST_MEV))
    }
}
fn sample_id(i: usize, n: usize) -> usize {
    let hash = (i as u32).wrapping_mul(0x9e3779b9);
    let group = (n - 13 * i).min(13);
    13 * i + (hash ^ (hash >> 16)) as usize % group
}
fn chart(name: &'static str, b: &Bunch, t_span: f64) -> Chart {
    let m = b.moments();
    let scale = 3.7 * m.sigma_e.max(1e-8);
    let data = b
        .particles
        // Stratify by radius without aliasing the quiet-start azimuths.
        .chunks(13)
        .enumerate()
        .map(|(i, _)| {
            let p = &b.particles[sample_id(i, b.particles.len())];
            [
                (0.5 - (p.z - m.z) / (2. * t_span)) as f32,
                (0.5 + (p.kinetic - m.energy) / (2. * scale)) as f32,
            ]
        })
        .collect();
    Chart {
        title: name,
        label: format!(
            "{:.0} fs  ·  {:.1} keV",
            m.sigma_z / C * 1e15,
            m.sigma_e * 1000.
        ),
        scatter: true,
        data,
        second: vec![],
    }
}
fn normalized(values: &[f64], max: f64) -> Vec<[f32; 2]> {
    values
        .iter()
        .enumerate()
        .map(|(i, y)| [i as f32 / (values.len() - 1) as f32, (y / max) as f32])
        .collect()
}
// J0(x) - J1(x), x < 1/2 for a planar undulator.
fn planar(k: f64) -> f64 {
    let x = k * k / (4. + 2. * k * k);
    let mut j0 = 1.;
    let mut j1 = x * 0.5;
    let mut sum = j0 - j1;
    for i in 1..=8 {
        let n = i as f64;
        j0 *= -0.25 * x * x / (n * n);
        j1 *= -0.25 * x * x / (n * (n + 1.));
        sum += j0 - j1;
    }
    sum
}
fn pierce(current: f64, k: f64, energy: f64, lambda: f64, area: f64) -> f64 {
    // Huang et al., SLAC-PUB-12858, eq. 2. Use σx σy for the rms spot area.
    (current / 17045. / (8. * PI)
        * (k * planar(k) / (1. + k * k * 0.5)).powi(2)
        * fel::gamma(energy)
        * lambda.powi(2)
        / (PI * area))
        .cbrt()
}
impl Line {
    pub(crate) fn validate(&self, key: &str) -> Result<(), String> {
        if independent(key).is_none()
            || self.stage >= STAGES.len()
            || self.values.len() != STAGES.len()
            || self.values.iter().zip(STAGES).any(|(v, s)| {
                v.len() != s.controls.len()
                    || v.iter()
                        .zip(s.controls)
                        .any(|(x, c)| !(c.min..=c.max).contains(x))
            })
        {
            return Err("Invalid accelerator configuration".into());
        }
        Ok(())
    }
    pub(crate) fn track(&self) -> (Drive, Summary) {
        let (d, s, _) = self.solve(None);
        (d, s)
    }
    fn solve(&self, follow: Option<[f64; 2]>) -> (Drive, Summary, Option<Frame>) {
        let v = &self.values;
        let gun = &v[0];
        let rf = &v[1];
        let initial = Bunch::gun(gun[2], gun[0] * 1e-12, gun[1] * 1e-12, gun[3] * 0.001);
        let linac = initial.rf(rf[1], rf[0].to_radians());
        let bunch = linac.compressor(v[2][0] * 0.001);
        let m = bunch.moments();
        let input = initial.moments();
        let accelerated = linac.moments();
        let optics = Doublet {
            gradients: [v[3][0], v[3][1]],
            radius: v[3][2] * 1e-6,
            normalized_emittance: gun[4] * 1e-6,
            gap: v[4][0],
            drift: v[4][1],
        };
        let [sx, sy] = optics.sizes(m.energy, optics.length());
        let profile = bunch.profile(96);
        let peak = profile.peak();
        let k = v[5][0];
        let period = v[5][1] * 0.001;
        let nm = fel::resonance_nm(m.energy, v[5][1], k, 0.);
        let rho = pierce(peak.current, k, m.energy, nm * 1e-9, sx * sy);
        let unit = period / (4. * PI * rho);
        let coop = nm * 1e-9 / (4. * PI * rho);
        let distance = v[5][2] / unit;
        let charts = if self.stage < 3 || follow.is_some() {
            let span = 3.55 * input.sigma_z.max(m.sigma_z);
            vec![
                chart("Gun", &initial, span),
                chart("RF linac", &linac, span),
                chart("Compressor", &bunch, span),
            ]
        } else {
            let x = sample(|u| optics.sizes(m.energy, u * optics.length())[0]);
            let y = sample(|u| optics.sizes(m.energy, u * optics.length())[1]);
            let max = x.iter().chain(&y).copied().fold(0., f64::max);
            let current: Vec<_> = profile.slices.iter().rev().map(|s| s.current).collect();
            vec![
                Chart {
                    title: "Beam size · X / Y",
                    label: format!("{:.0} / {:.0} µm", sx * 1e6, sy * 1e6),
                    scatter: false,
                    data: normalized(&x, max),
                    second: normalized(&y, max),
                },
                Chart {
                    title: "Current vs time",
                    label: format!("{:.1} A peak", peak.current),
                    scatter: false,
                    data: normalized(&current, peak.current),
                    second: vec![],
                },
            ]
        };
        let mut notice = String::new();
        if distance > 18. {
            notice = format!("Gain model stops at {:.2} m (18 scaled units).", 18. * unit);
        }
        let summary = Summary {
            outputs: vec![
                ("Peak current · A", peak.current),
                ("Cold gain length · cm", 100. * unit / 3f64.sqrt()),
                ("Resonance · nm", nm),
                ("Duration · fs", m.sigma_z / C * 1e15),
                ("Energy · MeV", m.energy),
                ("Slice spread · keV", peak.spread * 1e3),
            ],
            stats: vec![
                ("Energy", format!("{:.2} MeV", m.energy)),
                ("Peak current", format!("{:.1} A", peak.current)),
                ("Resonance", format!("{nm:.1} nm")),
                (
                    "Cold gain length",
                    format!("{:.1} cm", 100. * unit / 3f64.sqrt()),
                ),
            ],
            charts,
            notice,
            readings: vec![
                ("RMS duration", format!("{:.1} fs", m.sigma_z / C * 1e15)),
                ("Compression", format!("{:.2}×", input.sigma_z / m.sigma_z)),
                ("RF chirp", format!("{:+.2} m⁻¹", accelerated.chirp)),
                ("Slice spread", format!("{:.1} keV", peak.spread * 1e3)),
                (
                    "X / Y size",
                    format!("{:.0} / {:.0} µm", sx * 1e6, sy * 1e6),
                ),
                ("Pierce ρ", format!("{:.3}%", rho * 100.)),
                ("Scaled distance", format!("{:.2}", distance)),
            ],
        };
        let scene =
            follow.map(|cursor| flight(cursor, [&initial, &linac, &bunch], &optics, &profile));
        (
            Drive {
                rho,
                energy: m.energy,
                distance: distance.min(18.),
                slip: coop / profile.dz,
                profile,
            },
            summary,
            scene,
        )
    }
    pub(crate) fn frame(&self, s: &Setup) -> Frame {
        let (drive, mut summary, scene) = self.solve(s.follow);
        if let Some(mut f) = scene {
            summary.notice.clear();
            f.beam = Some(summary);
            return f;
        }
        let u = &self.values[5];
        let p = &s.values;
        let periods = (1000. * u[2] / u[1] + 1e-10).floor();
        let mut f = match s.study.as_str() {
            "undulator" => fel::source(
                &[p[0], drive.energy, u[1], u[0], periods],
                false,
                s.mode,
                true,
            ),
            "resonance" => fel::source(
                &[drive.energy, u[1], u[0], p[3], periods],
                true,
                s.mode,
                true,
            ),
            _ => fel::linked(s, &drive),
        };
        if matches!(s.study.as_str(), "undulator" | "resonance") {
            summary.notice.clear();
            summary
                .readings
                .push(("Full periods", format!("{periods:.0}")));
        } else if s.study != "bunching" && drive.distance * drive.slip > 136. {
            summary
                .notice
                .push_str(" Radiation can leave the time window.");
            summary.notice = summary.notice.trim().to_owned();
        }
        f.beam = Some(summary);
        f
    }
}

pub(super) mod flight;
use flight::flight;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sample_and_gain_scaling() {
        let sample = include_str!("../../../experiments/studies/accelerator.ron");
        assert_eq!(Setup::read(sample).unwrap(), workspace());
        let mut line = Line::default();
        let (d, compressed) = line.track();
        // Independent expression in terms of the undulator wavenumber.
        let ku = TAU / 0.028;
        let jj = 0.8674919893302956; // J0(ξ) − J1(ξ) at K = 1.35
        let gamma = 1. + d.energy / REST_MEV;
        let area = 1.2e-8;
        let expected =
            ((d.profile.peak().current / 17045.) * (1.35 * jj / ku).powi(2) / (8. * area)).cbrt()
                / gamma;
        let lambda = fel::resonance_nm(d.energy, 28., 1.35, 0.) * 1e-9;
        let actual = pierce(d.profile.peak().current, 1.35, d.energy, lambda, area);
        assert!((actual / expected - 1.).abs() < 1e-8);
        line.values[2][0] = 0.;
        let (bypass, uncompressed) = line.track();
        assert!(d.profile.peak().current > 3. * bypass.profile.peak().current);
        assert!(d.rho > bypass.rho);
        assert_eq!(compressed.stats[2], uncompressed.stats[2]);
        assert!(compressed.notice.is_empty());
        assert_eq!(compressed.stats[3].1, "17.7 cm");
        assert_eq!(uncompressed.stats[3].1, "26.0 cm");
    }
    #[test]
    fn coupling() {
        let mut setup = workspace();
        let f = setup.frame().unwrap();
        let original = setup.line.clone().unwrap();
        let (drive, _) = original.track();
        let mut high = original.clone();
        high.values[0][0] *= 2.;
        let (charged, _) = high.track();
        assert!((charged.rho / drive.rho - 2f64.cbrt()).abs() < 1e-10);
        for (stage, control, new) in [
            (0, 0, 250.),
            (1, 0, 0.),
            (1, 1, 167.),
            (2, 0, 0.),
            (3, 0, 0.),
            (4, 1, 0.3),
            (5, 0, 1.),
        ] {
            let mut line = original.clone();
            line.values[stage][control] = new;
            setup.line = Some(line);
            let alt = setup.frame().unwrap();
            assert_ne!(alt.series, f.series);
            assert!(alt.image.linear() != f.image.linear());
        }
    }
    #[test]
    fn linked_shot_is_reproducible_and_zero_length_is_dark() {
        let mut s = ALL.iter().find(|a| a.key == "sase").unwrap().preset();
        s.line = Some(Line::default());
        let initial = s.frame().unwrap();
        assert_eq!(initial.series, s.frame().unwrap().series);
        s.values[1] += 1.;
        assert_ne!(initial.series, s.frame().unwrap().series);
        s.line.as_mut().unwrap().values[5][2] = 0.;
        assert_eq!(s.frame().unwrap().series, vec![0.]);
    }
    #[test]
    fn outputs_round_trip_and_respond() {
        for (key, _) in OUTPUTS {
            let mut s = ALL.iter().find(|a| a.key == *key).unwrap().preset();
            s.line = Some(Line::default());
            assert_eq!(s, Setup::read(&s.write().unwrap()).unwrap());
            let initial = s.frame().unwrap();
            s.line.as_mut().unwrap().values[1][1] += 20.;
            let next = s.frame().unwrap();
            assert_ne!(next.metrics, initial.metrics, "{key}");
            assert_ne!(next.beam.unwrap().stats[2], initial.beam.unwrap().stats[2]);
            for m in 0..s.definition().unwrap().modes.len() {
                s.mode = m;
                for high in [true, false] {
                    let line = s.line.as_mut().unwrap();
                    for (stage, v) in STAGES.iter().zip(&mut line.values) {
                        for (c, x) in stage.controls.iter().zip(v) {
                            *x = if high { c.max } else { c.min };
                        }
                    }
                    let f = s.frame().unwrap();
                    assert!(f.series.iter().all(|x| x.is_finite()));
                }
            }
            s.line.as_mut().unwrap().values.clear();
            assert!(s.frame().is_err());
        }
    }
    #[test]
    #[ignore = "machine-dependent timings"]
    fn latency() {
        for (key, _) in OUTPUTS {
            let mut s = ALL.iter().find(|a| a.key == *key).unwrap().preset();
            s.line = Some(Line::default());
            let mut samples = vec![];
            for j in 0..36 {
                s.line.as_mut().unwrap().values[1][0] = 10. + j as f64 * 0.2;
                let start = std::time::Instant::now();
                std::hint::black_box(s.frame().unwrap());
                samples.push(start.elapsed().as_secs_f64() * 1e3);
            }
            samples.sort_by(f64::total_cmp);
            eprintln!(
                "{key}: median {:.1} ms, p95 {:.1} ms",
                samples[18], samples[34]
            );
        }
    }
}
