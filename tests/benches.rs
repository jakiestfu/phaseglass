use optics::*;
use raytrace::*;

fn load(name: &str) -> Bench {
    Bench::read(&std::fs::read_to_string(format!("experiments/{name}.ron")).unwrap()).unwrap()
}
fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-10, "{a} != {b}")
}
#[test]
fn power_accounting_and_files() {
    for name in [
        "prism",
        "fiber",
        "focus",
        "split",
        "pulse",
        "twin",
        "mixer",
        "telescope",
        "multipass",
        "fan",
        "gate",
    ] {
        let bench = load(name);
        assert_eq!(bench, Bench::read(&bench.write().unwrap()).unwrap());
        let t = trace(&bench).unwrap();
        eprintln!(
            "{name}: {} segments, {} W detected, extent {:?}",
            t.segments.len(),
            t.detected(),
            t.readings[2].extent
        );
        close(
            t.emitted,
            t.detected() + t.escaped + t.blocked + t.unresolved,
        );
        assert!(t.unresolved < 1e-5);
        assert!(t.detected() > 0.);
    }
}
#[test]
fn newton_dispersion() {
    let t = trace(&load("prism")).unwrap();
    let spectrum = &t.readings[2].spectrum;
    assert!(spectrum.iter().all(|w| *w > 0.), "{spectrum:?}");
    let angle = |nm: f64| {
        t.segments
            .iter()
            .find(|s| {
                s.hit.is_some_and(|h| h.element == 2)
                    && (s.wavelength.0 * 1e9 - nm).abs() < 0.01
                    && !s.secondary
            })
            .unwrap()
            .direction
            .to_angle()
    };
    assert!(angle(400.) > angle(550.) && angle(550.) > angle(700.));
    let bk = Material::Glass("N-BK7".into());
    assert!((bk.index(Metres(587.56e-9)) - 1.51680).abs() < 1e-5);
}
#[test]
fn fiber_bounces() {
    let t = trace(&load("fiber")).unwrap();
    assert!(
        t.segments
            .iter()
            .filter(|s| !s.secondary && s.hit.is_some_and(|h| h.tir))
            .count()
            >= 9
    );
    assert!(t.detected() > 0.9);
}
#[test]
fn focus_and_defocus() {
    let mut bench = load("focus");
    for (offset, span) in [(0., 0.), (0.1, 0.0432)] {
        bench.elements[2].at.x = 0.285 + offset;
        let t = trace(&bench).unwrap();
        let (a, b) = t.readings[2].extent.unwrap();
        close(b - a, span);
        close(t.detected(), 1.);
    }
}
#[test]
fn variable_splitter() {
    let mut bench = load("split");
    for reflectance in [0., 0.25, 0.5, 1.] {
        bench.elements[1].part = Part::Splitter { reflectance };
        let t = trace(&bench).unwrap();
        close(t.readings[2].watts, 2. * (1. - reflectance));
        close(t.readings[3].watts, 2. * reflectance);
    }
}
#[test]
fn pulse_metrics_and_clipping() {
    let mut bench = load("pulse");
    let Part::Source(b) = bench.elements[0].part else {
        panic!()
    };
    close(b.drive.average().0, 1.);
    close(b.drive.peak().0, 100000.);
    close(
        b.fluence().unwrap(),
        0.001 / (std::f64::consts::PI * 0.009f64.powi(2)),
    );
    bench.elements[1].part = Part::Aperture {
        opening: Metres(0.009),
    };
    let t = trace(&bench).unwrap();
    close(t.blocked, 0.5);
    close(t.detected(), 0.5);
}

#[test]
fn reject_invalid_benches_and_overlapping_glass() {
    let mut b = load("prism");
    b.elements.push(b.elements[1].clone());
    assert!(trace(&b).is_err());
    b.elements.pop();
    let Part::Source(beam) = &mut b.elements[0].part else {
        unreachable!()
    };
    beam.drive = Drive::Pulse {
        energy: Joules(1.),
        duration: Seconds(1e-4),
        rate: Hertz(1e6),
    };
    assert!(b.validate().is_err());
    b.elements[0].angle = Radians(f64::NAN);
    assert!(b.write().is_err());
}

#[test]
fn advanced_benches() {
    let scene = |name| trace(&load(name)).unwrap();
    let bands = |r: &Reading| r.spectrum.iter().filter(|w| **w > 0.).count();
    let twins = scene("twin");
    close(twins.readings[4].watts, twins.readings[5].watts);
    assert_eq!(bands(&twins.readings[4]), 31);
    let mixer = scene("mixer");
    assert_eq!(bands(&mixer.readings[5]), 3);
    for r in &mixer.readings[5..] {
        close(r.watts, 1.);
    }
    let span = |r: &Reading| {
        let (a, b) = r.extent.unwrap();
        b - a
    };
    close(span(&scene("telescope").readings[3]), 0.15);
    let cell = scene("multipass");
    close(cell.detected(), 1.);
    assert_eq!(cell.segments.len(), 5 * 7);
    let fan = scene("fan");
    assert_eq!(bands(&fan.readings[3]), 31);
    assert!(span(&fan.readings[3]) > 3. * span(&scene("prism").readings[2]));
    let gate = scene("gate");
    assert_eq!(bands(&gate.readings[3]), 6);
    assert!(gate.blocked > 0.5);
}

#[test]
fn double_slit_is_a_validated_wave_bench() {
    let mut b = load("double-slit");
    assert!(trace(&b).is_err());
    let a = waveoptics::DoubleSlit::from_bench(&b).unwrap();
    b.elements[2].at.x *= 2.;
    let farther = waveoptics::DoubleSlit::from_bench(&b).unwrap();
    close(farther.period().0, 2. * a.period().0);
    let Part::DoubleSlit(ref mut mask) = b.elements[1].part else {
        panic!()
    };
    mask.open = OpenSlits::Right;
    mask.distinguishability = 0.75;
    mask.spacing = Metres(120e-6);
    assert_eq!(Bench::read(&b.write().unwrap()).unwrap(), b);
    b.elements[2].at.y = 0.1;
    assert!(b.validate().is_err());
    b.elements[2].at.y = 0.;
    let Part::DoubleSlit(ref mut mask) = b.elements[1].part else {
        panic!()
    };
    mask.distinguishability = 1.1;
    assert!(b.validate().is_err());
    b.elements.remove(0);
    assert!(b.validate().is_err());
}
