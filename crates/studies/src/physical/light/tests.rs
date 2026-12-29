use super::*;
fn preset(key: &str) -> Setup {
    ALL.iter().find(|s| s.key == key).unwrap().preset()
}
fn value(s: &Setup, label: &str) -> f64 {
    s.frame()
        .unwrap()
        .outputs
        .iter()
        .find(|(k, _)| *k == label)
        .unwrap()
        .1
}
fn close(x: f64, y: f64, eps: f64) {
    assert!((x - y).abs() <= eps, "{x} ≠ {y}");
}

#[test]
fn every_light_study_is_seekable_and_grades_preserve_physics() {
    let mut count = 0;
    for lab in ALL.iter().filter(|s| {
        matches!(
            s.group,
            "Atomic physics"
                | "Molecular physics"
                | "Astrophysical spectroscopy"
                | "Semiconductor physics"
        )
    }) {
        count += 1;
        let mut s = lab.preset();
        assert!(lab.drag_axes);
        let base = s.frame().unwrap();
        assert!(base.image.linear().iter().any(|c| c.max_element() > 0.1));
        for mode in 1..lab.modes.len() {
            s.mode = mode;
            let f = Setup::read(&s.write().unwrap())
                .unwrap()
                .frame_style(true)
                .unwrap();
            assert_eq!(base.spectrum, f.spectrum, "{}", lab.key);
            assert_eq!(base.outputs, f.outputs, "{}", lab.key);
            assert!(f.image.linear().iter().all(|c| c.is_finite()));
            assert_ne!(base.image.linear(), f.image.linear());
        }
    }
    assert_eq!(count, 24);
}
#[test]
fn hydrogen_and_field_scaling() {
    let mut h = preset("transitionh");
    close(value(&h, "Wavelength · nm"), 656.47, 0.03);
    h.values[1] = 4.;
    close(value(&h, "Wavelength · nm"), 486.27, 0.04);
    for k in ["zeeman", "stark"] {
        let mut s = preset(k);
        s.mode = 1;
        s.values[0] = 0.;
        assert_eq!(value(&s, "Separation · pm"), 0.);
        s.values[0] = 1.;
        let shift = value(&s, "Shift · µeV");
        s.values[0] = 4.;
        close(value(&s, "Shift · µeV"), 4. * shift, 1e-9);
    }
}
#[test]
fn spectral_resolution_preserves_area_and_separates_sodium() {
    let mut s = Light::emission([588., 590.5]);
    for &(nm, w) in &library(3).1[1..3] {
        s.line(nm, 0.03, w);
    }
    let resolved = sample_light(&s, s.range, 10000.);
    let blurred = sample_light(&s, s.range, 600.);
    let peaks = |x: &[f64]| x.windows(3).filter(|p| p[0] < p[1] && p[1] > p[2]).count();
    assert_eq!(peaks(&resolved), 2);
    assert_eq!(peaks(&blurred), 1);
    close(
        resolved.iter().sum::<f64>() * 2.5 / 880.,
        s.source_power(),
        1e-6,
    );
}
#[test]
fn spectrum_chain_attenuates_and_roundtrips() {
    let mut lamp = preset("emission");
    lamp.values[0] = 1.;
    let mut gas = preset("absorption");
    gas.incident = lamp.frame().unwrap().spectrum;
    gas.comparison = gas.incident.clone();
    gas.mode = 2;
    assert_eq!(Setup::read(&gas.write().unwrap()).unwrap(), gas);
    let mut sensor = preset("photodiode");
    sensor.incident = gas.incident.clone();
    let clear = value(&sensor, "Current · mA");
    sensor.incident = gas.frame().unwrap().spectrum;
    let filtered = value(&sensor, "Current · mA");
    assert!(filtered > 0. && filtered < 0.5 * clear);
    gas.values[3] = 30.;
    sensor.incident = gas.frame().unwrap().spectrum;
    assert_eq!(value(&sensor, "Current · mA"), filtered);
    sensor.incident.as_mut().unwrap().lines[0][1] = -1.;
    assert!(sensor.definition().is_err());
    let mut wrong = preset("bands");
    wrong.incident = gas.incident;
    assert!(wrong.definition().is_err());
}
#[test]
fn molecular_energy_and_decay() {
    let mut s = preset("raman");
    let a = value(&s, "Anti-Stokes · nm");
    let b = value(&s, "Stokes · nm");
    close(1e7 / a - 1e7 / b, 2. * s.values[1], 1e-8);
    let ratio = value(&s, "Anti/Stokes");
    s.values[2] = 150.;
    assert!(value(&s, "Anti/Stokes") < ratio);
    let mut s = preset("fluorescence");
    s.values[0] = s.values[1];
    close(value(&s, "Remaining · %"), 100. / std::f64::consts::E, 1e-9);
    let mut co = preset("rotationco");
    co.values[1] = 0.;
    close(value(&co, "Frequency · GHz"), 115.27, 0.03);
}
#[test]
fn stellar_shifts_and_transit_limits() {
    close(sky::occultation(0., 0.1, 0.), 0.01, 1e-10);
    close(sky::occultation(0.5, 0.1, 0.), 0.01, 1e-5);
    assert_eq!(sky::occultation(1.2, 0.1, 0.6), 0.);
    assert!(sky::occultation(0., 0.1, 0.6) > 0.01);
    let mut s = preset("binaryspec");
    s.values[2] = 0.;
    assert_eq!(value(&s, "Separation · nm"), 0.);
    close(
        s.frame().unwrap().spectrum.unwrap().transmission(656.28),
        0.2,
        1e-8,
    );
    let mut z = preset("redshift");
    z.values[0] = 2.;
    z.incident = preset("resonance").frame().unwrap().spectrum;
    close(
        z.frame().unwrap().spectrum.unwrap().lines[0][0],
        3. * z.incident.unwrap().lines[0][0],
        1e-8,
    );
    for key in ["blackbody", "stellar", "undulator"] {
        assert!(preset(key).frame().unwrap().spectrum.unwrap().valid());
    }
}
#[test]
fn semiconductor_thresholds() {
    let mut p = preset("photoelectric");
    p.values[0] = 840.;
    assert_eq!(value(&p, "Current · mA"), 0.);
    let mut diode = preset("photodiode");
    close(value(&diode, "Responsivity · A/W"), 0.82 * 650. / HC, 1e-8);
    diode.values[0] = 1500.;
    assert_eq!(value(&diode, "Current · mA"), 0.);
    let mut cell = preset("solarcell");
    cell.values[0] = value(&cell, "Open circuit · V");
    close(value(&cell, "Current · mA"), 0., 1e-9);
    let mut laser = preset("diodelaser");
    laser.values[0] = laser.values[1];
    assert_eq!(value(&laser, "Power · mW"), 0.);
    laser.values[0] += 1.;
    assert!(value(&laser, "Power · mW") > 0.);
    let mut pn = preset("pnjunction");
    let w = value(&pn, "Width · µm");
    pn.values[0] = -2.;
    assert!(value(&pn, "Width · µm") > w);
}

#[test]
fn published_examples_are_loadable_and_match_their_studies() {
    for (key, text) in [
        (
            "sodium",
            include_str!("../../../../../experiments/studies/sodium.ron"),
        ),
        (
            "nebula",
            include_str!("../../../../../experiments/studies/nebula.ron"),
        ),
        (
            "transit",
            include_str!("../../../../../experiments/studies/transit.ron"),
        ),
    ] {
        let scene = Setup::read(text).unwrap();
        assert_eq!(scene.study, if key == "sodium" { "emission" } else { key });
        let frame = scene.frame().unwrap();
        assert!(frame.spectrum.unwrap().valid());
        if key == "sodium" {
            let peaks = frame
                .series
                .windows(3)
                .filter(|p| p[1] > 0.1 && p[1] > p[0] && p[1] > p[2])
                .count();
            assert_eq!(peaks, 2);
        }
    }
}

#[test]
fn filters_and_comparison_preserve_source_and_detector_behavior() {
    let mut sensor = preset("photodiode");
    let mut lamp = preset("emission");
    lamp.values[0] = 1.;
    let mut s = preset("absorption");
    s.incident = lamp.frame().unwrap().spectrum;
    s.comparison = preset("blackbody").frame().unwrap().spectrum;
    let mut previous = f64::INFINITY;
    for depth in [0., 0.5, 1., 2., 4., 8.] {
        s.values[0] = depth;
        s.mode = 2;
        let f = s.frame().unwrap();
        let plain = {
            let mut copy = s.clone();
            copy.comparison = None;
            copy.mode = 0;
            copy.frame().unwrap()
        };
        assert_eq!(plain.spectrum, f.spectrum);
        sensor.incident = f.spectrum;
        let current = value(&sensor, "Current · mA");
        assert!(current > 0. && current < previous);
        previous = current;
    }
    let mut star = preset("transit");
    star.values[0] = 0.;
    star.values[1] = 0.;
    star.values[2] = 0.25;
    star.values[3] = 0.;
    let flux = star.frame().unwrap().spectrum.unwrap();
    close(
        flux.integrate(|_| 1.) / flux.source_power(),
        1. - 0.25_f64.powi(2),
        1e-9,
    );
}
