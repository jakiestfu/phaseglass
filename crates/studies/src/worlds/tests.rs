use super::*;
fn config(key: &str) -> Config {
    catalog()
        .into_iter()
        .find(|l| l.preset.key == key)
        .unwrap()
        .preset
}
fn request(key: &str) -> Request {
    Request {
        config: config(key),
        steps: 1,
        reset: false,
        detail: 0,
        rewind: 0,
        strokes: vec![],
        technical: false,
    }
}
fn norm(g: &[V]) -> f64 {
    g.iter().map(|z| z.length_squared()).sum()
}
#[test]
fn lens_cache_matches_fresh_frames_during_edits() {
    let mut w = World::new(config("gr-lens"));
    let mut cache = RenderCache::default();
    for edit in 0..8 {
        match edit {
            0 => (),
            1 => w.c.values[2] += 0.12,
            2 => w.c.values[0] += 0.07,
            3 => w.c.values[1] -= 0.05,
            4 => w.c.camera[2] *= 1.2,
            5 => w.c.camera[3] -= 0.03,
            6 => w.technical = true,
            _ => w.technical = false,
        }
        w.tick += 1;
        let mut cached = Image::new();
        let mut fresh = Image::new();
        w.render_cached(&mut cached, 0, &mut cache);
        w.render(&mut fresh, 0);
        assert!(cached.linear() == fresh.linear(), "edit {edit}");
    }
}

#[test]
fn every_world_advances_and_renders_finite_layers() {
    let mut seen = std::collections::HashSet::new();
    for lab in catalog() {
        let id = lab.preset.key.clone();
        assert!(seen.insert(id.clone()));
        assert!(valid(&lab.preset), "{id}");
        let mut w = World::new(lab.preset);
        for _ in 0..8 {
            w.advance()
        }
        assert!(w.valid(), "{id}");
        for mode in 0..lab.modes.len() {
            w.c.mode = mode;
            let mut image = Image::new();
            w.render(&mut image, 0);
            let (base, lines) = image.layers();
            assert!(base.iter().all(|c| c.is_finite()), "{id} {mode}");
            assert!(lines.iter().flatten().all(|v| v.is_finite()), "{id} {mode}");
            if mode == 0 && id != "gas-blank" {
                assert!(
                    !lines.is_empty() || base.iter().any(|c| c.max_element() > 0.01),
                    "{id}"
                )
            }
        }
    }
}
#[test]
fn history_restores_edits_and_project_continues_identically() {
    let mut s = Session::default();
    let mut r = request("gas-bloom");
    r.steps = 4;
    s.frame(r).unwrap();
    let before = s.save().unwrap();
    let mut r = request("gas-bloom");
    r.strokes.push(Stroke {
        a: V::ZERO,
        b: V::X,
        radius: 0.2,
        strength: 1.,
        tool: "Heat".into(),
    });
    s.frame(r).unwrap();
    assert_ne!(before, s.save().unwrap());
    let mut r = request("gas-bloom");
    r.rewind = 1;
    s.frame(r).unwrap();
    assert_eq!(before, s.save().unwrap());
    let mut other = Session::default();
    other.load(&before).unwrap();
    for lab in [&mut s, &mut other] {
        lab.frame(request("gas-bloom")).unwrap();
    }
    assert_eq!(other.save().unwrap(), s.save().unwrap());
}
#[test]
fn rejects_invalid_snapshot_without_replacing_live_state() {
    let mut s = Session::default();
    s.frame(request("qm-tunnel")).unwrap();
    let mut other = World::new(config("gas-bottle"));
    other.grid.clear();
    assert!(s.load(&ron::to_string(&other).unwrap()).is_err());
    assert_eq!(s.current.unwrap().key(), "qm-tunnel");
    let mut r = request("gr-lens");
    r.config.values.clear();
    assert!(Session::default().frame(r).is_none())
}
#[test]
fn fresnel_roundtrip_and_power() {
    let a: Vec<_> = (0..wave::COUNT)
        .map(|i| V::from_angle(TAU * noise(i)) * noise(i + 9))
        .collect();
    let b = wave::propagate(&a, 3.4, false);
    assert!((norm(&a) / norm(&b) - 1.).abs() < 1e-11);
    let c = wave::propagate(&b, -3.4, false);
    assert!(a.iter().zip(c).all(|(u, z)| u.distance(z) < 1e-11))
}
#[test]
fn quantum_conserves_probability_under_painted_barriers() {
    let mut w = World::new(config("qm-slits"));
    w.paint(&Stroke {
        a: V::ZERO,
        b: V::Y,
        radius: 0.08,
        strength: 1.,
        tool: "Potential".into(),
    });
    for _ in 0..40 {
        w.advance()
    }
    assert!((norm(&w.qm.psi) - 1.).abs() < 1e-10)
}
#[test]
fn soliton_is_stationary_and_unitary() {
    let rows = pulse::evolve(&config("pulse-soliton"), 240);
    let (a, b) = (&rows[0], rows.last().unwrap());
    assert!((norm(a) / norm(b) - 1.).abs() < 1e-10);
    assert!(
        a.iter()
            .zip(b)
            .all(|(x, y)| (x.length() - y.length()).abs() < 0.001)
    )
}
#[test]
fn thermal_feedback_is_delayed_and_can_be_disconnected() {
    let mut on = World::new(config("gas-bloom"));
    let mut off = on.clone();
    off.c.links.clear();
    on.advance();
    assert!(on.grid.iter().all(|c| c.heat == 0.));
    on.advance();
    off.advance();
    off.advance();
    assert!(on.grid.iter().any(|c| c.heat > 0.001));
    assert!(off.grid.iter().all(|c| c.heat == 0.));
}
#[test]
fn long_field_runs_stay_bounded() {
    for l in catalog()
        .into_iter()
        .filter(|l| l.preset.key.starts_with("mhd-") || l.preset.key.starts_with("gas-"))
    {
        let mut w = World::new(l.preset);
        for _ in 0..160 {
            w.advance()
        }
        assert!(w.valid(), "{}", w.key())
    }
}

#[test]
fn editable_sources_and_sensor_respond_to_upstream_changes() {
    let mut w = World::new(config("fel-path"));
    let mut a = Image::new();
    let before = w.render(&mut a, 1);
    w.c.values[0] -= 9.;
    let mut b = Image::new();
    let after = w.render(&mut b, 1);
    assert_ne!(before, after);
    assert!(
        a.layers()
            .0
            .iter()
            .zip(b.layers().0)
            .any(|(a, b)| a.distance(*b) > 0.01)
    );
    let mut w = World::new(config("wave-iris"));
    let mut a = Image::new();
    w.render(&mut a, 1);
    w.paint(&Stroke {
        a: -V::X,
        b: -V::X,
        radius: 0.4,
        strength: 1.,
        tool: "Block".into(),
    });
    let mut b = Image::new();
    w.render(&mut b, 1);
    let offset = 240 * WIDTH + 720;
    assert!(a.layers().0[offset].distance(b.layers().0[offset]) > 0.001);
}

#[test]
fn grade_switch_preserves_trajectory_and_rewind() {
    let mut s = Session::default();
    let (first, luminous) = s.frame(request("astro-merger")).unwrap();
    let before = s.save().unwrap();
    let mut inspect = request("astro-merger");
    inspect.steps = 0;
    inspect.technical = true;
    let (second, technical) = s.frame(inspect).unwrap();
    assert_eq!(first.tick, second.tick);
    assert_eq!(first.history, second.history);
    // The geometry of the trails must be identical. Only the luminous
    // pass carries subpixel stellar footprints in the extra lane.
    assert!(luminous.layers().1.iter().any(|s| s[7] > 0.));
    assert!(technical.layers().1.iter().all(|s| s[7] == 0.));
    assert!(
        luminous
            .layers()
            .1
            .iter()
            .filter(|s| s[7] == 0.)
            .eq(technical.layers().1)
    );
    assert_ne!(luminous.layers().0, technical.layers().0);
    assert_eq!(s.save().unwrap(), before);
}

#[test]
fn five_experiments_have_distinct_controls() {
    for (key, index, changed) in [
        ("astro-flyby", 6, 1.),
        ("gr-flare", 5, 0.),
        ("wave-pair", 6, PI),
        ("gas-chop", 6, 0.08),
        ("fel-chirp", 6, -0.6),
    ] {
        let a = config(key);
        let mut b = a.clone();
        b.values[index] = changed;
        let run = |preset: Config| {
            let mut w = World::new(preset);
            for _ in 0..12 {
                w.advance()
            }
            let mut im = Image::new();
            w.render(&mut im, 0);
            im
        };
        let normal = run(a);
        let modified = run(b);
        assert!(
            normal
                .layers()
                .0
                .iter()
                .zip(modified.layers().0)
                .any(|(a, b)| a.distance(*b) > 0.01)
                || normal.layers().1 != modified.layers().1,
            "{key}"
        );
    }
}

#[test]
fn chopped_source_cools_with_shutter_closed() {
    let mut w = World::new(config("gas-chop"));
    w.advance();
    assert!(w.grid.iter().any(|cell| cell.light > 0.));
    for _ in 0..19 {
        w.advance()
    }
    assert!(w.grid.iter().all(|cell| cell.light == 0.));
    assert!(w.grid.iter().any(|cell| cell.heat > 0.));
}

#[test]
fn native_disk_is_the_same_session_as_cpu_projection() {
    for id in ["gr-kerr", "gr-flare"] {
        let mut cpu = Session::default();
        let mut gpu = Session::default();
        for i in 0..3 {
            let update = || {
                let mut r = request(id);
                r.config.camera[1] += i as f64 * 0.1;
                r.steps = 3;
                r.rewind = usize::from(i == 2);
                r
            };
            let a = cpu.frame(update()).unwrap().0;
            let b = gpu.disk_frame(update()).unwrap();
            assert_eq!(a.config, b.config);
            assert_eq!((a.tick, a.history, a.note), (b.tick, b.history, b.note));
            assert_eq!(cpu.save().unwrap(), gpu.save().unwrap());
        }
        assert!(gpu.disk_frame(request("studio")).is_none());
    }
}

#[test]
fn cached_disk_and_shader_reuse_the_same_solution() {
    let mut session = Session::default();
    let mut r = request("gr-kerr");
    r.detail = 2;
    r.steps = 0;
    let (_, image) = session.frame(r).unwrap();
    assert!(image.layers().0.iter().all(|c| c.is_finite()));
    let mut t = request("gr-kerr");
    t.technical = true;
    t.steps = 0;
    t.detail = 2;
    let (_, other) = session.frame(t).unwrap();
    assert_eq!(session.history.len(), 0);
    let pixels = other.layers().0;
    assert!(pixels[WIDTH * HEIGHT / 2 + WIDTH / 2].is_finite());
    assert!(
        pixels
            .iter()
            .zip(image.layers().0)
            .any(|(a, b)| a.distance(*b) > 0.1)
    );
}

#[test]
fn cached_downstream_sweeps_match_fresh_solutions() {
    for name in ["pulse-mix", "fel-chirp"] {
        let mut live = Session::default();
        live.frame(request(name)).unwrap();
        for i in [6, 5, 0] {
            let mut r = request(name);
            r.config.values[i] *= 0.96;
            let (_, result) = live.frame(r).unwrap();
            let mut r = request(name);
            r.config.values[i] *= 0.96;
            let (_, reference) = Session::default().frame(r).unwrap();
            assert!(
                result.layers() == reference.layers(),
                "{name} parameter {i}"
            );
        }
    }
}

#[test]
fn legacy_wave_mask_and_fractional_brush_survive_save() {
    let mut w = World::new(config("wave-bessel"));
    w.mask = vec![V::ZERO; wave::S * wave::S];
    w.mask[0] = -V::X;
    let mut s = Session::default();
    s.load(&ron::to_string(&w).unwrap()).unwrap();
    let w = s.current.as_mut().unwrap();
    assert_eq!(w.mask.len(), wave::COUNT);
    assert_eq!(w.mask[1], -V::X);
    w.paint(&Stroke {
        tool: "Block".into(),
        a: -V::X,
        b: v(-0.6, -0.4),
        radius: 0.12,
        strength: 1.,
    });
    assert!(w.mask.iter().any(|m| m.x < 0. && m.x > -1.));
    let file = s.save().unwrap();
    s.load(&file).unwrap();
    assert_eq!(s.save().unwrap(), file);
}
