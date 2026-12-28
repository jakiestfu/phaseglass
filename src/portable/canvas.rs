use super::*;
use egui::epaint::PathShape;

fn screen(q: V) -> Vec2 {
    vec2(q.x as f32, q.y as f32)
}
fn world_vec(q: Vec2) -> V {
    v(q.x as f64, q.y as f64)
}
enum Drag {
    Pan,
    Vary(usize, V),
    Turn(usize),
}
pub struct View {
    pub factor: f32,
    center: V,
    scale: f32,
    viewport: Vec2,
    drag: Option<Drag>,
}
impl Default for View {
    fn default() -> Self {
        Self {
            factor: 1.,
            center: V::ZERO,
            scale: 0.,
            viewport: Vec2::ZERO,
            drag: None,
        }
    }
}
impl View {
    pub fn zoom(&mut self, by: f32) {
        self.factor = (self.factor * by).clamp(0.08, 64.);
    }
    fn fit(&mut self, bench: &Bench, rect: Rect) {
        let mut lo = V::splat(f64::INFINITY);
        let mut hi = -lo;
        for e in &bench.elements {
            for p in e.vertices() {
                lo = lo.min(p);
                hi = hi.max(p);
            }
        }
        if bench.elements.is_empty() {
            lo = V::splat(-0.4);
            hi = -lo
        }
        self.center = (lo + hi) / 2.;
        let size = (hi - lo).max(v(0.45, 0.24)).as_vec2();
        self.scale = ((rect.width() - 140.) / size.x)
            .min((rect.height() - 200.) / size.y)
            .max(0.5);
    }
    fn camera(&self, r: Rect) -> Camera {
        Camera {
            origin: r.center() + vec2(0., 18.),
            center: self.center,
            scale: self.factor * self.scale,
        }
    }
}
#[derive(Clone, Copy)]
struct Camera {
    origin: Pos2,
    center: V,
    scale: f32,
}
impl Camera {
    fn show(&self, p: V) -> Pos2 {
        self.origin + screen(p - self.center) * self.scale
    }
    fn world(&self, p: Pos2) -> V {
        self.center + world_vec((p - self.origin) / self.scale)
    }
    fn handle(&self, e: &Element) -> Pos2 {
        let length = match e.part {
            Part::Prism(_) => e.size.0 / 3f64.sqrt(),
            Part::Guide { thickness, .. } => thickness.0 * 0.5,
            Part::Source(b) => b.diameter.0 / 2.,
            _ => e.size.0 / 2.,
        };
        self.show(e.at) - screen(e.axis().perp()) * ((length as f32 * self.scale).max(14.) + 25.)
    }
    fn pick(&self, e: &Element, p: Pos2) -> bool {
        let q = e.local(self.world(p));
        let h = e.size.0 / 2.;
        let margin = 10. / self.scale as f64;
        match e.part {
            Part::Prism(_) => {
                q.y <= h / 3f64.sqrt() + margin
                    && q.y >= q.x.abs() * 3f64.sqrt() - 2. * h / 3f64.sqrt() - margin
            }
            Part::Guide { thickness, .. } => {
                q.x.abs() <= h + margin && q.y.abs() <= thickness.0 / 2. + margin
            }
            Part::Source(b) => {
                q.x >= -5. * margin
                    && q.x <= margin
                    && q.y.abs() <= (b.diameter.0 / 2.).max(1.4 * margin)
            }
            _ => q.x.abs() <= margin && q.y.abs() <= h + margin,
        }
    }
}
fn create(tool: usize, at: V) -> Element {
    let (part, size, angle) = match tool {
        0 => (
            Part::Source(Beam {
                spectrum: Spectrum::Line(Metres(532e-9)),
                drive: Drive::Continuous(Watts(1.)),
                diameter: Metres(0.006),
                half_angle: Radians(0.),
                samples: 7,
                threshold: default_threshold(),
            }),
            0.05,
            0.,
        ),
        1 => (Part::Prism(Material::Glass("N-BK7".into())), 0.18, 0.),
        2 => (
            Part::Guide {
                material: Material::Glass("Fused silica".into()),
                thickness: Metres(0.055),
            },
            0.35,
            0.,
        ),
        3 => (Part::Mirror, 0.14, 45.),
        4 => (
            Part::Lens {
                focal: Metres(0.25),
            },
            0.15,
            0.,
        ),
        5 => (Part::Splitter { reflectance: 0.5 }, 0.14, 45.),
        6 => (
            Part::Aperture {
                opening: Metres(0.025),
            },
            0.12,
            0.,
        ),
        _ => (Part::Detector, 0.16, 0.),
    };
    Element {
        at,
        angle: Radians(f64::to_radians(angle)),
        part,
        size: Metres(size),
    }
}
fn grid(p: &Painter, r: Rect, cam: Camera) {
    let step = (10f32).powf((18. / cam.scale).log10().ceil());
    let mut gap = step * cam.scale;
    if gap > 90. {
        gap /= 5.
    } else if gap > 45. {
        gap /= 2.
    }
    let zero = cam.show(V::ZERO);
    let mut x = r.left() + (zero.x - r.left()).rem_euclid(gap);
    while x < r.right() {
        let mut y = r.top() + (zero.y - r.top()).rem_euclid(gap);
        while y < r.bottom() {
            p.circle_filled(pos2(x, y), 0.94, Color32::from_rgb(42, 51, 65));
            y += gap;
        }
        x += gap;
    }
    let start = r.left_bottom() + vec2(24., -25.);
    let w = gap * 2.;
    p.line_segment([start, start + vec2(w, 0.)], (1., DIM));
    for x in [0., w] {
        p.line_segment([start + vec2(x, -3.), start + vec2(x, 3.)], (1., DIM));
    }
    p.text(
        start + vec2(w + 10., 0.),
        Align2::LEFT_CENTER,
        format!("{} mm", (w / cam.scale * 1e5).round() / 100.),
        FontId::monospace(11.),
        DIM,
    );
}
fn draw_part(p: &Painter, cam: Camera, e: &Element, selected: bool, hot: bool) {
    let c = cam.show(e.at);
    let u = screen(e.axis());
    let t = vec2(-u.y, u.x);
    let h = e.size.0 as f32 * cam.scale / 2.;
    let pt = |x: f32, y: f32| c + x * u + y * t;
    let edge = if selected {
        ACCENT
    } else if hot {
        TEXT
    } else {
        Color32::from_rgb(147, 190, 224)
    };
    let line = |a, b, w, color| {
        p.line_segment([a, b], (w, color));
    };
    let block = |x: f32, y: f32, x2: f32, y2: f32, color, stroke| {
        p.add(Shape::convex_polygon(
            vec![pt(x, y), pt(x2, y), pt(x2, y2), pt(x, y2)],
            color,
            stroke,
        ));
    };
    let glass = Color32::from_rgba_unmultiplied(90, 159, 223, 40);
    let outline = Stroke::new(if selected { 1.8 } else { 1.3 }, edge);
    match e.part {
        Part::Source(b) => {
            let color = match b.spectrum {
                Spectrum::White => TEXT,
                Spectrum::Line(l) => spectral(l.0 * 1e9),
            };
            let a = (b.diameter.0 as f32 * cam.scale / 2.).max(5.);
            block(-46., -a - 6., -9., a + 6., HOVER, outline);
            block(-9., -a - 2., -1., a + 2., PANEL, outline);
            for x in [-38., -33., -28.] {
                line(pt(x, -a), pt(x, a), 1.5, DIM);
            }
            line(pt(-1., -a), pt(-1., a), 3., color);
        }
        Part::Prism(_) | Part::Guide { .. } => {
            let vertices = e
                .vertices()
                .into_iter()
                .map(|q| cam.show(q))
                .collect::<Vec<_>>();
            let mut mesh = Mesh::default();
            for (j, &q) in vertices.iter().enumerate() {
                mesh.colored_vertex(
                    q,
                    if j == 0 {
                        Color32::from_rgba_unmultiplied(124, 209, 250, 93)
                    } else {
                        glass
                    },
                );
            }
            mesh.add_triangle(0, 1, 2);
            if vertices.len() == 4 {
                mesh.add_triangle(2, 3, 0);
            }
            p.add(Shape::mesh(mesh));
            p.add(Shape::closed_line(vertices.clone(), outline));
            p.add(Shape::closed_line(
                vertices.iter().map(|&q| c + (q - c) * 0.946).collect(),
                Stroke::new(1., edge.gamma_multiply(0.28)),
            ));
        }
        Part::Mirror => {
            block(-1., -h, 6., h, EDGE, outline);
            line(pt(0., -h), pt(0., h), 3., TEXT);
        }
        Part::Splitter { .. } => {
            block(-4., -h, 4., h, glass, outline);
            line(pt(0., -h), pt(0., h), 2., edge);
        }
        Part::Lens { focal } => {
            let mut pts = vec![];
            for sign in [1., -1.] {
                for j in 0..=30 {
                    let q = sign * (j as f32 / 15. - 1.);
                    let w = if focal.0 > 0. {
                        1. + 9. * (1. - q * q)
                    } else {
                        2. + 7. * q * q
                    };
                    pts.push(pt(sign * w, q * h));
                }
            }
            if focal.0 > 0. {
                p.add(Shape::convex_polygon(pts, glass, outline));
            } else {
                p.add(PathShape::closed_line(pts, outline));
            }
            for sign in [-1., 1.] {
                let f = pt(focal.0 as f32 * cam.scale * sign, 0.);
                p.circle_stroke(f, 4., (1., DIM));
                p.text(
                    f - vec2(0., 14.),
                    Align2::CENTER_CENTER,
                    "F",
                    FontId::monospace(11.),
                    DIM,
                );
            }
        }
        Part::Aperture { opening } => {
            for s in [-1., 1.] {
                block(
                    -4.,
                    s * h,
                    4.,
                    s * opening.0 as f32 * cam.scale / 2.,
                    HOVER,
                    outline,
                );
            }
        }
        Part::DoubleSlit(_) => return, // Drawn by the wave lab.
        Part::Detector => {
            block(0., -h, 10., h, HOVER, outline);
            line(pt(0., -h), pt(0., h), 2., edge);
            for i in -5..=5 {
                let y = h * i as f32 / 5.;
                line(pt(4., y), pt(9., y), 1., DIM);
            }
        }
    }
    if selected {
        let knob = cam.handle(e);
        line(knob, knob + t * 21., 1., ACCENT);
        p.circle_filled(knob, 6., BG);
        p.circle_stroke(knob, 5., (1.8, ACCENT));
        p.circle_filled(c, 3., ACCENT);
    }
}
fn label(p: &Painter, at: Pos2, text: &str, color: Color32) {
    let galley = p.layout_no_wrap(text.to_owned(), FontId::proportional(13.), color);
    let r = Rect::from_center_size(at, galley.size());
    p.rect_filled(r.expand2(vec2(6., 3.)), 4., BG.gamma_multiply(0.93));
    p.galley(r.min, galley, color);
}

fn paths(
    p: &Painter,
    cam: Camera,
    t: &Trace,
    bench: &Bench,
    secondary: bool,
    technical: bool,
    mouse: Option<Pos2>,
) {
    let mut nearest = 6.;
    let mut hover = None;
    let mut lines = vec![];
    for seg in &t.segments {
        if seg.secondary && (!secondary || seg.fraction < 1e-4) {
            continue;
        }
        let Part::Source(b) = bench.elements[seg.source].part else {
            continue;
        };
        let a = cam.show(seg.start);
        let z = seg.hit.map(|hit| cam.show(hit.point)).unwrap_or_else(|| {
            a + screen(seg.direction)
                * (a.distance(p.clip_rect().center()) + p.clip_rect().size().length())
        });
        if !Rect::from_two_pos(a, z)
            .expand(12.)
            .intersects(p.clip_rect())
        {
            continue;
        }
        if let Some(m) = mouse {
            let dist = {
                let d = z - a;
                m.distance(a + d * ((m - a).dot(d) / d.length_sq().max(1e-9)).clamp(0., 1.))
            };
            if dist < nearest {
                hover = Some(seg);
                nearest = dist;
            }
        }
        let white = b.spectrum == Spectrum::White;
        // The input is an equal-power white mixture. Coincident colored rays
        // would otherwise obscure each other in painter order.
        let incoming = white
            && (seg.start - bench.elements[seg.source].at)
                .dot(bench.elements[seg.source].axis())
                .abs()
                < 1e-10;
        if incoming && seg.wavelength.0 > 401e-9 {
            continue;
        }
        let color = if incoming {
            TEXT
        } else {
            spectral(seg.wavelength.0 * 1e9)
        };
        let intensity = if seg.secondary {
            0.52 * seg.fraction.powf(0.22)
        } else {
            seg.fraction.powf(0.35)
        };
        let bright = (intensity * (b.drive.average().0.powf(0.12).clamp(0.25, 1.1))) as f32;
        lines.push(([a, z], color, bright, white && !incoming));
    }
    let layers: &[(f32, f32)] = if technical {
        &[(1., 0.98)]
    } else {
        &[
            (18., 0.016),
            (10., 0.035),
            (5., 0.095),
            (2.6, 0.18),
            (1.45, 0.93),
        ]
    };
    for &(width, alpha) in layers {
        for &(points, color, bright, multi) in &lines {
            let opacity = if multi { alpha * 0.39 } else { alpha };
            let color = if multi {
                Color32::from_rgba_premultiplied(color.r(), color.g(), color.b(), 110)
            } else {
                color
            };
            p.line_segment(
                points,
                (width, color.gamma_multiply((opacity * bright).min(1.))),
            );
        }
    }
    if let (Some(seg), Some(m)) = (hover, mouse) {
        let event = seg
            .hit
            .map(|h| {
                format!(
                    "  ·  {:.1}° incidence{}",
                    h.incidence.0.to_degrees(),
                    if h.tir { "  ·  TIR" } else { "" }
                )
            })
            .unwrap_or_default();
        let msg = format!(
            "{:.0} nm  ·  {} / ray{}",
            seg.wavelength.0 * 1e9,
            watts(seg.power.0),
            event
        );
        let g = p.layout_no_wrap(msg, FontId::monospace(12.), TEXT);
        let bounds = p.clip_rect().shrink(10.);
        let pos = (m + vec2(12., 14.))
            .min(bounds.max - g.size())
            .max(bounds.min);
        let r = Rect::from_min_size(pos, g.size());
        p.rect_filled(r.expand(6.), 5., HOVER);
        p.galley(r.min, g, TEXT);
    }
}
/// Peak versus duration at fixed energy. Log axes span 1 ps to 1 µs.
fn pulse_plot(p: &Painter, rect: Rect, b: Beam, duration: Seconds, rate: Hertz) {
    let c = rect.center_bottom() - vec2(0., 117.);
    let panel = Rect::from_center_size(c, vec2(398., 112.));
    p.rect_filled(panel, 9., PANEL);
    p.rect_stroke(panel, 9., Stroke::new(1., EDGE), StrokeKind::Inside);
    let left = c - vec2(178., 0.);
    p.text(
        left - vec2(0., 34.),
        Align2::LEFT_CENTER,
        "PEAK POWER",
        FontId::monospace(11.5),
        DIM,
    );
    p.text(
        left - vec2(0., 7.),
        Align2::LEFT_CENTER,
        watts(b.drive.peak().0),
        FontId::proportional(22.),
        ACCENT,
    );
    p.text(
        left + vec2(0., 22.),
        Align2::LEFT_CENTER,
        format!("{} average", watts(b.drive.average().0)),
        FontId::proportional(13.),
        TEXT,
    );
    p.text(
        left + vec2(0., 39.),
        Align2::LEFT_CENTER,
        format!("{:.4}% duty", duration.0 * rate.0 * 100.),
        FontId::proportional(12.),
        DIM,
    );
    let start = c + vec2(14., -17.);
    let end = c + vec2(172., 24.);
    p.text(
        start - vec2(0., 17.),
        Align2::LEFT_CENTER,
        "DURATION  /  LOG–LOG",
        FontId::monospace(11.5),
        DIM,
    );
    for i in 0..=6 {
        let x = start.x + (end.x - start.x) * i as f32 / 6.;
        p.line_segment([pos2(x, start.y), pos2(x, end.y)], (1., EDGE));
    }
    p.line_segment([start, end], (1.5, ACCENT));
    let center = start.lerp(end, ((duration.0.log10() + 12.) / 6.).clamp(0., 1.) as f32);
    p.circle_filled(center, 5., ACCENT);
    p.circle_stroke(center, 5., (1.5, PANEL));
    for (x, str) in [
        (start.x, "1 ps"),
        ((start.x + end.x) / 2., "1 ns"),
        (end.x, "1 µs"),
    ] {
        p.text(
            pos2(x, c.y + 39.),
            Align2::CENTER_CENTER,
            str,
            FontId::proportional(11.),
            DIM,
        );
    }
}
impl App {
    pub(super) fn canvas(&mut self, ctx: &Context) {
        CentralPanel::default()
            .frame(Frame::new().fill(BG))
            .show(ctx, |ui| {
                let (rect, res) =
                    ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
                let p = ui.painter_at(rect);
                let view = &mut self.view;
                if view.scale == 0. || view.viewport != rect.size() {
                    view.viewport = rect.size();
                    view.fit(&self.doc.bench, rect);
                }
                let elements = &mut self.doc.bench.elements;
                let mut cam = view.camera(rect);
                let mouse = res.hover_pos();
                if let Some(m) = mouse {
                    let by =
                        ctx.input(|i| (i.smooth_scroll_delta.y * 0.003).exp() * i.zoom_delta());
                    if by != 1. {
                        view.zoom(by);
                        view.center += cam.world(m) - view.camera(rect).world(m);
                        cam = view.camera(rect);
                    }
                }
                let pick = |m| elements.iter().rposition(|e| cam.pick(e, m));
                let handle = |m| {
                    self.doc
                        .selected
                        .filter(|&i| cam.handle(&elements[i]).distance(m) < 11.)
                };
                let hot = mouse.and_then(pick);
                if res.hovered() {
                    ctx.set_cursor_icon(if self.tool.is_some() {
                        CursorIcon::Crosshair
                    } else if mouse.and_then(handle).is_some() {
                        CursorIcon::Grab
                    } else if hot.is_some() {
                        CursorIcon::Move
                    } else {
                        CursorIcon::Default
                    });
                }
                if res.drag_started()
                    && let Some(m) = ctx.input(|i| i.pointer.press_origin())
                {
                    view.drag = Some(if let Some(i) = handle(m) {
                        Drag::Turn(i)
                    } else if let Some(i) = pick(m) {
                        self.doc.selected = Some(i);
                        Drag::Vary(i, elements[i].at - cam.world(m))
                    } else {
                        Drag::Pan
                    });
                }
                if res.dragged()
                    && let Some(m) = res.interact_pointer_pos()
                {
                    match view.drag {
                        Some(Drag::Pan) => view.center -= world_vec(res.drag_delta() / cam.scale),
                        Some(Drag::Vary(i, offset)) if i < elements.len() => {
                            elements[i].at =
                                (cam.world(m) + offset).clamp(V::splat(-100.), V::splat(100.))
                        }
                        Some(Drag::Turn(i)) if i < elements.len() => {
                            elements[i].angle.0 = (cam.world(m) - elements[i].at).perp().to_angle()
                        }
                        _ => {}
                    }
                }
                if res.drag_stopped() {
                    view.drag = None
                }
                if res.clicked()
                    && let Some(m) = mouse
                {
                    if let Some(tool) = self.tool.take() {
                        if elements.len() < 128 {
                            self.doc.selected = Some(elements.len());
                            elements.push(create(
                                tool,
                                cam.world(m).clamp(V::splat(-100.), V::splat(100.)),
                            ));
                        } else {
                            self.message = Some("Limit of 128 elements per bench".into());
                        }
                    } else {
                        self.doc.selected = hot;
                    }
                }
                if res.secondary_clicked() {
                    self.tool = None;
                }
                cam = view.camera(rect);
                self.refresh();
                grid(&p, rect, cam);
                let elements = &self.doc.bench.elements;
                for (i, e) in elements.iter().enumerate() {
                    draw_part(&p, cam, e, Some(i) == self.doc.selected, Some(i) == hot);
                }
                paths(
                    &p,
                    cam,
                    &self.result,
                    &self.doc.bench,
                    self.secondary,
                    self.technical,
                    mouse.filter(|_| hot.is_none() && self.tool.is_none() && !res.dragged()),
                );
                for (i, e) in elements.iter().enumerate() {
                    let color = if Some(i) == self.doc.selected {
                        ACCENT
                    } else {
                        DIM
                    };
                    let c = cam.show(e.at);
                    let y = e
                        .vertices()
                        .iter()
                        .map(|&q| cam.show(q).y)
                        .fold(c.y + 14., f32::max);
                    let (x, text) = match e.part {
                        Part::Detector => (
                            c.x,
                            format!(
                                "D{:02}   {}",
                                i + 1,
                                watts(self.result.readings.get(i).map_or(0., |r| r.watts))
                            ),
                        ),
                        Part::Source(b) => (
                            c.x - 14.,
                            match b.spectrum {
                                Spectrum::White => "White light".into(),
                                Spectrum::Line(l) => format!("{:.0} nm", l.0 * 1e9),
                            },
                        ),
                        _ => (c.x, e.part.name().into()),
                    };
                    let label_y = if matches!(e.part, Part::Detector) && e.axis().y < -0.8 {
                        c.y - e.axis().x.abs() as f32 * cam.scale * e.size.0 as f32 / 2. - 30.
                    } else {
                        y + 22.
                    };
                    label(&p, pos2(x, label_y), &text, color);
                }
                if let (Some(m), Some(tool)) = (mouse, self.tool) {
                    draw_part(&p, cam, &create(tool, cam.world(m)), false, true);
                }
                let pos = rect.left_top() + vec2(25., 23.);
                let (title, hint) = if let Some(i) = self.doc.lab {
                    (LABS[i].name, LABS[i].hint)
                } else {
                    (
                        self.doc
                            .path
                            .as_deref()
                            .and_then(|p| p.file_stem()?.to_str())
                            .unwrap_or("Custom bench"),
                        "Choose a component on the left, then click to place it.",
                    )
                };
                p.text(
                    pos,
                    Align2::LEFT_TOP,
                    title,
                    FontId::proportional(23.),
                    TEXT,
                );
                let msg = if self.tool.is_some() {
                    "Click to place  ·  Esc to cancel"
                } else {
                    hint
                };
                let galley = p.layout(
                    msg.to_owned(),
                    FontId::proportional(14.),
                    if self.tool.is_some() { ACCENT } else { DIM },
                    rect.width() - 50.,
                );
                p.galley(pos + vec2(0., 32.), galley, DIM);
                if let Some(err) = &self.issue {
                    label(&p, rect.center_bottom() - vec2(0., 60.), err, WARN);
                }
                if let Some(Element {
                    part: Part::Source(b),
                    ..
                }) = self.doc.selected.and_then(|i| elements.get(i))
                    && let Drive::Pulse { duration, rate, .. } = b.drive
                {
                    pulse_plot(&p, rect, *b, duration, rate);
                }
                if rect.width() > 570. {
                    p.text(
                        rect.right_bottom() - vec2(22., 18.),
                        Align2::RIGHT_BOTTOM,
                        "Drag to move   ·   Scroll to zoom   ·   Esc to clear",
                        FontId::proportional(12.),
                        DIM,
                    );
                }
            });
    }
}
