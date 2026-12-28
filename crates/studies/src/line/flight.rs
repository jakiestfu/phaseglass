use super::*;

pub(crate) fn housing(im: &mut Image, x: f64, width: f64, gap: f64, height: f64, tint: Color) {
    for sign in [-1., 1.] {
        for i in 0..width as i32 {
            let a = i as f32 / width as f32;
            let bevel =
                (0.05 + 0.28 * (-120. * (a - 0.23).powi(2)).exp() + 0.04 * (a * 17.).cos()).max(0.);
            for j in 0..height as i32 {
                let b = j as f32 / height as f32;
                let rim = if i == 0 || j == 0 { 0.6 } else { 0. };
                let edge = (a.min(1. - a) * width as f32).min(b.min(1. - b) * height as f32);
                let body =
                    0.050 + 0.22 * (1. - b).powi(2) + 0.09 * (a * std::f32::consts::PI).sin();
                let band = if (0.11..0.17).contains(&b) || (0.77..0.82).contains(&b) {
                    0.33
                } else {
                    1.
                };
                let s =
                    (bevel * 0.6 + body) * band + rim * 0.48 + if edge < 1.1 { 0.24 } else { 0. };
                im.add(
                    (x - width / 2.) as i32 + i,
                    (240. + sign * (gap + j as f64)) as i32,
                    tint * s,
                );
            }
        }
    }
}
/// The horizontal axis is a lattice diagram. The RF kick and R56 map
/// occur at single stations, with no invented intermediate phase spaces.
pub(super) fn flight(
    [u, tag]: [f64; 2],
    bunches: [&Bunch; 3],
    optics: &Doublet,
    profile: &Profile,
) -> Frame {
    let mut im = Image::new();
    let beam = bunches[2].moments();
    let id = sample_id(tag as usize, bunches[0].particles.len());
    let x = 88. + 784. * u;
    let stage = if x < 240. {
        0
    } else if x < 390. {
        1
    } else {
        2
    };
    let current = bunches[stage];
    let m = current.moments();
    let input = bunches[0].moments();
    let span = input.sigma_z.max(beam.sigma_z);
    let y_scale = 31. / m.sigma_e.max(1e-8);
    let station = |s: f64| 450. + 320. * s / optics.length();
    let tint = Color::new(0.52, 0.71, 0.98);
    let mut previous = [0.; 2];
    for i in 0..960 {
        let q = i as f64;
        let s = ((q - 450.) / 320.).clamp(0., 1.) * optics.length();
        let radii = optics.sizes(beam.energy, s);
        let size = |sigma: f64| (sigma * 1e6 * 0.14).clamp(1., 115.);
        for (axis, (r, c)) in [(size(radii[0]), ICE), (size(radii[1]), GOLD)]
            .into_iter()
            .enumerate()
        {
            if q >= 450. {
                let fade = ((q - 450.) / 36.).min(1.) as f32;
                if q > 450. {
                    for sign in [-1., 1.] {
                        im.line(
                            v(q - 1., 240. + sign * previous[axis]),
                            v(q, 240. + sign * r),
                            c * 0.25 * fade,
                        );
                    }
                }
                previous[axis] = r;
                for j in -158..159 {
                    let z = j as f64 / r;
                    im.add(i, j + 240, c * fade * (0.08 * (-0.5 * z * z).exp()) as f32);
                }
            }
        }
        if i % 2 == 0 {
            im.light(v(q, 240.), 2., ICE * 0.14);
        }
    }
    for x in [0., 960.] {
        im.light(v(x, 240.), 170., ICE * 0.012);
    }
    housing(&mut im, 73., 32., 27., 73., tint);
    for i in 0..10 {
        housing(&mut im, 173. + i as f64 * 13., 11., 22., 58., GOLD);
    }
    for i in 0..4 {
        housing(&mut im, 340. + i as f64 * 29., 23., 37., 48., tint);
    }
    for (s, g) in [
        (0.35, optics.gradients[0]),
        (0.35 + optics.gap, optics.gradients[1]),
    ] {
        housing(
            &mut im,
            station(s),
            25.,
            55.,
            60.,
            if g > 0. { ICE } else { GOLD },
        );
    }
    for i in 0..16 {
        housing(
            &mut im,
            790. + i as f64 * 9.,
            7.,
            48.,
            38.,
            if i % 2 == 0 { ICE } else { GOLD },
        );
    }
    let point = |p: &accelerator::Particle| {
        v(
            x + 19. * (p.z - m.z) / span,
            240. - (p.kinetic - m.energy) * y_scale,
        )
    };
    let tag_in = &bunches[0].particles[id];
    let linked = x >= 782.;
    let slice = ((current.particles[id].z / profile.dz + 0.5 * (profile.slices.len() - 1) as f64)
        .round() as usize)
        .min(profile.slices.len() - 1);
    let cell_z = (slice as f64 - 0.5 * (profile.slices.len() - 1) as f64) * profile.dz;
    for (i, p) in current.particles.iter().enumerate() {
        let a = point(p);
        let d = &bunches[0].particles[i];
        let focus = if linked {
            (p.z - cell_z).abs() < profile.dz
        } else {
            ((d.z - tag_in.z) / input.sigma_z).hypot((d.kinetic - tag_in.kinetic) / input.sigma_e)
                < 0.18
        };
        let color = if focus { GOLD * 1.4 } else { ICE * 0.085 };
        im.light(a, 1.25, color);
        if i % 16 == 0 {
            im.light(a, 4., color * 0.21);
        }
    }
    let tag = current.particles[id];
    let loc = point(&tag);
    if !linked {
        for i in 0..72 {
            let circ = |i: i32| loc + V::from_angle(i as f64 * TAU / 72.) * 11.;
            im.line(circ(i), circ(i + 1), WHITE * 2.);
        }
        im.light(loc, 2.5, WHITE * 4.);
    }
    let profile_label = if linked {
        "Slice at FEL entrance"
    } else {
        ["Injector", "After RF kick", "After compressor"][stage]
    };
    let mut f = Frame::new(
        im,
        format!(
            "{profile_label}    ·    lattice schematic    ·    packet shows energy vs position"
        ),
        "Current at FEL entrance · A",
        "Tail",
        "Head",
        profile.slices.iter().map(|s| s.current).collect(),
    )
    .marker((bunches[2].particles[id].z / profile.dz) / (profile.slices.len() - 1) as f64 + 0.5)
    .metric("Tracked sample", format!("#{}", id + 1))
    .metric("Energy", format!("{:.3} MeV", tag.kinetic))
    .metric("Arrival offset", format!("{:+.1} fs", -tag.z / C * 1e15));
    if linked {
        f = f.metric(
            "Slice current",
            format!("{:.1} A", profile.slices[slice].current),
        );
    }
    f
}
