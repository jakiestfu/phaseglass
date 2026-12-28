use super::*;
pub(super) fn catalog(out: &mut Vec<Lab>) {
    for (key, name, hint) in [
        (
            "studio",
            "Light sculpture",
            "Orbit a fan of rays. Tilt a lens or move the emitter out of plane.",
        ),
        (
            "fold",
            "Folded path",
            "Steer a reflected cone through space by turning the mirror.",
        ),
        (
            "nebula",
            "Plasma lantern",
            "Stir the luminous cloud. Slice through its charge and temperature layers.",
        ),
    ] {
        let mut l = lab(
            "Spatial lab",
            key,
            name,
            hint,
            "Orthographic 3D · ideal thin elements and specular reflection. Clouds reconstruct a depth profile from a 2D flow.",
            vec![
                slider("Wavelength · nm", 400., 700., 482.),
                slider("Divergence", 0., 0.5, 0.12),
                slider("Radiance", 0.1, 3., 1.),
            ],
        );
        l.preset.camera = [-0.21, 0.36, 1., 0., 0., 1.];
        l.kinds = &["Source", "Lens", "Mirror", "Stop", "Screen"];
        l.tools = &[
            "Orbit", "Pan", "Move", "Ink", "Velocity", "Vortex", "Heat", "Charge", "Index", "Wall",
            "Erase",
        ];
        l.modes = &["Light", "Volume", "Particles"];
        if key == "nebula" {
            l.preset.mode = 1
        } else {
            l.preset.objects = vec![
                object("Source", -1.58, 0.18, 1.),
                object("Lens", -0.5, 0.48, 1.8),
                object("Screen", 1.5, 0.66, 1.),
            ];
            if key == "fold" {
                let mut m = object("Mirror", 0.65, 0.35, 1.);
                m.yaw = -0.88;
                l.preset.objects.insert(2, m);
                l.preset.objects[3].pos = p(0.86, 0., 1.1);
                l.preset.objects[3].yaw = 1.45;
            }
        }
        out.push(l)
    }
}
fn axes(o: &Object) -> (P, P, P) {
    let n = p(
        o.yaw.cos() * o.pitch.cos(),
        o.pitch.sin(),
        o.yaw.sin() * o.pitch.cos(),
    );
    let u = p(-o.yaw.sin(), 0., o.yaw.cos());
    (n, u, u.cross(n))
}
pub(super) fn render(w: &World, im: &mut Image, detail: usize) -> String {
    let c = &w.c;
    let cam = Camera::new(c);
    let gain = c.values[2] as f32;
    if c.mode == 1 || (c.mode == 0 && c.objects.is_empty()) {
        sampled(im, [4, 3, 2][detail], |pix| {
            let base = cam.unproject(pix);
            let mut sum = Color::ZERO;
            let count = [32, 48, 96][detail];
            for j in 0..count {
                let q = base + cam.eye * (4. * j as f64 / count as f64 - 2.);
                if q.z > c.camera[5] || q.z.abs() > 0.96 || q.x.abs() > 2. || q.y.abs() > 1. {
                    continue;
                }
                let a = flow::sample(&w.grid, q.truncate());
                let h = q.z - 0.24 * a.charge;
                let folds = (15. * q.x + 6. * (q.y * 4. + h).sin() - h * 8.).cos()
                    * (9. * q.y + h * 11.).sin();
                let d = ((-12. * h * h).exp()
                    * (0.83 + 0.26 * folds)
                    * (a.density
                        + 0.45 * a.charge.abs()
                        + 0.6 * a.heat.abs()
                        + if a.wall { 1. } else { 0. }
                        + 0.45 * a.index.abs())) as f32;
                let color = ICE.lerp(GOLD, (0.4 + a.heat + 0.45 * a.charge).clamp(0., 1.) as f32)
                    + hue(0.73 + 0.15 * h) * 0.28;
                let alpha = (d * 5. / count as f32).min(1.);
                sum = sum * (1. - alpha) + color * (alpha * d * 2.);
            }
            sum * gain
        })
    }
    if c.mode != 0 {
        for i in 1..12000 {
            let q = v(noise(i) * 4. - 2., noise(i + 12000) * 2. - 1.);
            let a = flow::sample(&w.grid, q);
            let z = 0.24 * a.charge + noise(i + 24000) * 0.46 - 0.23;
            if z > c.camera[5] || a.density < 0.01 {
                continue;
            }
            let color =
                ICE.lerp(GOLD, (a.heat + 0.4).clamp(0., 1.) as f32) * a.density as f32 * gain;
            let start = cam.project(q.extend(z));
            if c.mode == 2 {
                im.line(start, cam.project((q + a.u * 0.04).extend(z)), color)
            } else {
                im.light(start, 0.82, color * 0.22)
            }
        }
    }
    let mut hits = 0;
    for o in &c.objects {
        let (n, u, b) = axes(o);
        for ring in 0..7 {
            let path = |i: i32| {
                let t = TAU * i as f64 / 128.;
                cam.project(
                    o.pos + (u * t.cos() + b * t.sin()) * o.radius + n * (ring as f64 - 3.) * 0.005,
                )
            };
            for i in 0..128 {
                let f = if ring == 0 || ring == 6 { 0.44 } else { 0.074 };
                im.line(
                    path(i),
                    path(i + 1),
                    (WHITE + ICE) * f * (0.66 + 0.3 * (i as f32 * 0.15).cos()),
                )
            }
        }
        if o.kind != "Source" {
            continue;
        }
        let col = (spectrum(c.values[0]) + WHITE * 0.14) * gain * o.power.max(0.) as f32;
        for j in 0..200 {
            let t = j as f64 * 2.399963;
            let d = (u * t.cos() + b * t.sin()) * ((j as f64 + 0.5) / 200.).sqrt();
            let mut x = o.pos + d * o.radius;
            let mut dir = (n + d * c.values[1]).normalize();
            for _ in 0..12 {
                let mut nearest = 6.;
                let mut target = None;
                for obj in &c.objects {
                    if obj.kind == "Source" {
                        continue;
                    }
                    let normal = axes(obj).0;
                    let distance = (obj.pos - x).dot(normal) / normal.dot(dir);
                    if distance > 1e-5
                        && distance < nearest
                        && (x + dir * distance - obj.pos).length() < obj.radius
                    {
                        target = Some((obj, normal));
                        nearest = distance
                    }
                }
                let end = x + dir * nearest;
                let a = cam.project(x);
                let b = cam.project(end);
                let phase = (w.tick as f64 * 0.012 + noise(j + 37)) % 1.;
                if w.technical {
                    im.line(a, b, col * if j % 9 == 0 { 0.19 } else { 0.034 });
                    im.light(a.lerp(b, phase), 0.9, col * 0.46);
                } else {
                    // Accumulate subpixel ray energy first. The shared Metal
                    // bloom pass integrates the envelope once per frame.
                    im.line(a, b, col * (0.042 + 0.087 * noise(j + 711).powi(6) as f32));
                    let p = a.lerp(b, phase);
                    let delta = (b - a).normalize_or_zero();
                    let extent = (b - a).length();
                    im.line(
                        p - delta * (phase * extent).min(10.),
                        p + delta * ((1. - phase) * extent).min(10.),
                        (col + WHITE * col.max_element() * 0.13) * 0.085,
                    );
                }
                x = end;
                let Some((obj, normal)) = target else { break };
                match obj.kind.as_str() {
                    "Mirror" => dir -= 2. * dir.dot(normal) * normal,
                    "Lens" => {
                        dir = (dir
                            - (x - obj.pos)
                                * obj.power
                                * (c.material[0]
                                    + c.material[1] * ((550. / c.values[0]).powi(2) - 1.)
                                    - 1.)
                                * 2.
                                * dir.dot(normal).abs())
                        .normalize_or_zero()
                    }
                    _ => {
                        hits += 1;
                        if w.technical {
                            im.light(cam.project(x), 1.9, col * 0.28);
                        } else {
                            im.light(cam.project(x), 5.4, col * 0.052);
                            im.light(cam.project(x), 0.9, col * 0.39);
                        }
                        break;
                    }
                }
            }
        }
    }
    format!("{} elements · {} intercepted rays", c.objects.len(), hits)
}
