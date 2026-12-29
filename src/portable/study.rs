use eframe::egui::*;
use studies::line::{self, STAGES};
use studies::{Frame as Output, HEIGHT, Setup, WIDTH};

#[derive(Default)]
pub struct View {
    pub playing: bool,
    sweep: usize,
    playhead: f64,
    speed: usize,
    previous: Option<Setup>,
    technical: bool,
    last: Option<Output>,
    texture: Option<TextureHandle>,
    reference: Option<(Setup, TextureHandle)>,
    split: f32,
    zoom: f32,
    pan: Vec2,
    dragging: usize,
    pub presenting: bool,
    bounds: [Option<f64>; 2],
}
fn knob(ui: &mut Ui, c: &studies::Control, value: &mut f64, playing: &mut bool) {
    ui.add_space(6.);
    ui.label(c.name);
    let choices: &[&str] = match c.name {
        "Reference" => &[
            "Original",
            "Hydrogen",
            "Helium",
            "Sodium",
            "Carbon dioxide",
            "Water",
        ],
        "Element" => &["Hydrogen", "Helium", "Sodium"],
        "Normal mode" => &["Symmetric stretch", "Bend", "Asymmetric stretch"],
        "Molecule" => &["Carbon dioxide", "Water"],
        "Channel" => &["Composite", "Hα", "O III", "S II"],
        _ => &[],
    };
    if !choices.is_empty() {
        let mut index = (*value - c.min) as usize;
        if ComboBox::from_id_salt(c.name)
            .show_index(ui, &mut index, choices.len(), |i| choices[i])
            .changed()
        {
            *value = c.min + index as f64;
            *playing = false;
        }
        return;
    }
    let mut edit = *value;
    if ui
        .add(
            Slider::new(&mut edit, c.min..=c.max)
                .step_by(c.step)
                .suffix(format!(" {}", c.unit)),
        )
        .changed()
        && (edit - *value).abs() > 1e-10
    {
        *value = edit.clamp(c.min, c.max);
        *playing = false;
    }
}
fn dashboard(ui: &mut Ui, beam: &line::Summary, s: &mut Setup) {
    ui.horizontal_wrapped(|ui| {
        for (k, v) in &beam.stats {
            ui.label(*k);
            ui.strong(v);
            ui.add_space(6.);
        }
    });
    ui.columns(beam.charts.len(), |columns| {
        for (stage, (col, plot)) in columns.iter_mut().zip(&beam.charts).enumerate() {
            col.strong(plot.title);
            col.small(&plot.label);
            let (r, hit) =
                col.allocate_exact_size(vec2(col.available_width(), 80.), Sense::click());
            let paint = col.painter_at(r);
            paint.rect_filled(r, 6., Color32::from_rgb(6, 8, 12));
            let pt = |p: &[f32; 2]| {
                pos2(
                    r.left() + r.width() * p[0],
                    r.bottom() - r.height() * (0.06 + 0.88 * p[1]),
                )
            };
            if plot.scatter
                && hit.clicked()
                && let Some(loc) = hit.interact_pointer_pos()
            {
                let tag = plot
                    .data
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| pt(a).distance(loc).total_cmp(&pt(b).distance(loc)))
                    .unwrap()
                    .0;
                s.follow = Some([[0., 0.28, 0.44][stage], tag as f64]);
            }
            if plot.scatter
                && let Some([_, i]) = s.follow
            {
                paint.circle_stroke(pt(&plot.data[i as usize]), 6., (1., Color32::WHITE));
            }
            for (points, color) in [
                (&plot.data, Color32::LIGHT_BLUE),
                (&plot.second, Color32::GOLD),
            ] {
                if plot.scatter {
                    for p in points {
                        paint.circle_filled(pt(p), 1., color);
                    }
                } else if !points.is_empty() {
                    paint.add(Shape::line(
                        points.iter().map(pt).collect(),
                        Stroke::new(1.5, color),
                    ));
                }
            }
        }
    });
    if !beam.notice.is_empty() {
        ui.small(&beam.notice);
    }
}

impl View {
    pub fn show(&mut self, ctx: &Context, s: &mut Setup, technical: bool) {
        if self.technical != technical {
            self.technical = technical;
            self.previous = None;
            if let Some((setup, tex)) = &mut self.reference
                && let Ok(f) = setup.frame_style(technical)
            {
                tex.set(
                    ColorImage::from_rgba_unmultiplied(
                        [WIDTH, HEIGHT],
                        &f.image.display(!technical),
                    ),
                    TextureOptions::LINEAR,
                );
            }
        }
        if self.presenting {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.presenting = false;
            }
            if let Some(tex) = &self.texture {
                CentralPanel::default().show(ctx, |ui| {
                    let w = ui.available_width().min(2. * ui.available_height());
                    ui.centered_and_justified(|ui| ui.image((tex.id(), vec2(w, w / 2.))));
                });
                return;
            }
        }
        if line::independent(&s.study).is_some() {
            TopBottomPanel::top("accelerator").show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let mut enabled = s.line.is_some();
                    if ui.toggle_value(&mut enabled, "Accelerator").changed() {
                        s.line = enabled.then(line::Line::default);
                        s.follow = None;
                        self.sweep = 0;
                        self.playing = false;
                    }
                    if let Some(line) = &mut s.line {
                        if ui
                            .selectable_label(s.follow.is_some(), "Follow bunch")
                            .clicked()
                        {
                            s.follow = if s.follow.is_some() {
                                None
                            } else {
                                Some([0.16, 315.])
                            };
                            self.playing = false;
                            self.bounds = [None, None];
                            self.sweep = 0;
                        }
                        for (i, stage) in STAGES.iter().enumerate() {
                            if ui
                                .selectable_value(&mut line.stage, i, stage.name)
                                .changed()
                            {
                                self.sweep = 0;
                                self.playing = false;
                                self.bounds = [None, None];
                            }
                        }
                    }
                });
            });
        }
        let Ok(lab) = s.definition() else { return };
        if lab.key == "rfdrive" {
            TopBottomPanel::top("cavity_transfer").show(
                ctx,
                |ui| match studies::circuit::handoff(s) {
                    Ok(next) => {
                        if ui.button("Send to accelerator").clicked() {
                            *s = next;
                            *self = Self::default();
                        }
                    }
                    Err(e) => {
                        ui.label(e);
                    }
                },
            );
            if s.line.is_some() {
                return;
            }
        }
        let stage = s.line.as_ref().map(|l| &STAGES[l.stage]);
        let controls = stage.map_or(lab.controls, |st| st.controls);
        self.sweep = self.sweep.min(controls.len() - 1);
        SidePanel::right("study_controls")
            .default_width(264.)
            .show(ctx, |ui| {
                ScrollArea::vertical().show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .button(if self.reference.is_none() {
                                "Pin"
                            } else {
                                "Unpin"
                            })
                            .clicked()
                        {
                            if self.reference.is_some() {
                                self.reference = None;
                            } else if let Some(f) = &self.last
                                && let Some(old) = &self.previous
                            {
                                let bitmap = ColorImage::from_rgba_unmultiplied(
                                    [WIDTH, HEIGHT],
                                    &f.image.display(!technical),
                                );
                                self.reference = Some((
                                    old.clone(),
                                    ctx.load_texture("reference", bitmap, TextureOptions::LINEAR),
                                ));
                                self.split = 0.5;
                            }
                        }
                        if ui.button("Present").clicked() {
                            self.presenting = true;
                            self.playing = false;
                        }
                        if ui.button("−").clicked() {
                            self.zoom = (self.zoom / 1.3).max(1.);
                        }
                        if ui.button("+").clicked() {
                            self.zoom = self.zoom.max(1.) * 1.3;
                        }
                        if ui.button("Fit").clicked() {
                            self.zoom = 1.;
                            self.pan = Vec2::ZERO;
                        }
                    });
                    if self.reference.is_some() {
                        ui.add(Slider::new(&mut self.split, 0.0..=1.).text("Compare"));
                    }
                    if lab.group == "Thermodynamics"
                        || matches!(
                            lab.key,
                            "charges" | "magnet" | "solenoid" | "camera" | "caustic" | "reflector"
                        )
                    {
                        let mut cut = s.section.is_some();
                        if ui.checkbox(&mut cut, "Drag cross-section").changed() {
                            s.section = cut.then_some(0.5);
                            if cut && lab.group == "Thermodynamics" && s.mode == 2 {
                                s.mode = 0;
                            }
                        }
                    }
                    if !s.marks.is_empty() && ui.button("Clear drawing").clicked() {
                        s.marks.clear()
                    }
                    if !s.stroke.is_empty() && ui.button("Restore sample path").clicked() {
                        s.stroke.clear();
                    }
                    ui.small("Alt-drag to pan · Esc exits presentation");
                    ui.heading(stage.map_or("Parameters", |st| st.name));
                    let values = match &mut s.line {
                        Some(line) => &mut line.values[line.stage],
                        None => &mut s.values,
                    };
                    for (value, c) in values.iter_mut().zip(controls) {
                        knob(ui, c, value, &mut self.playing);
                    }
                    if let Some(st) = stage {
                        ui.label(st.hint);
                        ui.separator();
                        ui.heading(lab.name);
                        for &i in line::independent(lab.key).unwrap() {
                            knob(ui, &lab.controls[i], &mut s.values[i], &mut self.playing);
                        }
                    }
                    ui.separator();
                    if let Some(f) = &self.last {
                        let rows = f.beam.iter().flat_map(|b| &b.readings);
                        for (label, value) in f.metrics.iter().chain(rows) {
                            ui.horizontal(|ui| {
                                ui.label(*label);
                                ui.strong(value);
                            });
                        }
                    }
                    ui.separator();
                    if stage.is_none() {
                        ui.label(lab.model);
                    } else {
                        ui.label("Linear transport. RMS labels. Scaled power.");
                    }
                });
            });
        CentralPanel::default().show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.heading(lab.name);
                if s.follow.is_none() {
                    for (i, mode) in lab.modes.iter().enumerate() {
                        if ui.selectable_value(&mut s.mode, i, *mode).changed() {
                            s.section = None;
                        }
                    }
                }
            });
            if let Some(line) = &s.line {
                let mut switch = None;
                ComboBox::from_id_salt("linked-output")
                    .selected_text(lab.name)
                    .show_ui(ui, |ui| {
                        for output in studies::ALL
                            .iter()
                            .filter(|o| line::independent(o.key).is_some())
                        {
                            if ui
                                .selectable_label(lab.key == output.key, output.name)
                                .clicked()
                                && lab.key != output.key
                            {
                                let mut next = output.preset();
                                next.line = Some(line.clone());
                                self.playing = false;
                                self.previous = None;
                                self.reference = None;
                                self.sweep = 0;
                                self.bounds = [None, None];
                                switch = Some(next);
                            }
                        }
                    });
                if let Some(next) = switch {
                    *s = next;
                    ctx.request_repaint();
                    return;
                }
            } else {
                ui.label(lab.hint);
                if s.mode > 0 && lab.modes.contains(&"Spectrometer") {
                    ui.small("Drag ↔ wavelength · ↕ resolving power");
                } else if lab.drag_axes {
                    ui.small(format!(
                        "Drag ↔ {} · ↕ {}",
                        lab.controls[0].name, lab.controls[1].name
                    ));
                }
            }
            let travel = [studies::Control {
                name: "Lattice position",
                unit: "",
                min: 0.,
                max: 1.,
                value: 0.,
                step: 0.001,
            }];
            let controls = if s.follow.is_some() {
                &travel[..]
            } else {
                controls
            };
            self.sweep = self.sweep.min(controls.len() - 1);
            let values: &mut [f64] = if let Some(f) = &mut s.follow {
                &mut f[..1]
            } else if let Some(line) = &mut s.line {
                &mut line.values[line.stage]
            } else {
                &mut s.values
            };
            if controls[0].name == "Lattice position" {
                ui.add(Slider::new(&mut values[0], 0.0..=1.).text("Lattice"));
            }
            let speeds = [1.0, 0.25, 0.5, 2.0];
            ui.horizontal_wrapped(|ui| {
                let p = &controls[self.sweep];
                if ui.small_button("In").clicked() {
                    self.bounds[0] = Some(values[self.sweep]);
                }
                if ui.small_button("Out").clicked() {
                    self.bounds[1] = Some(values[self.sweep]);
                }
                if ui.small_button("Full").clicked() {
                    self.bounds = [None, None];
                }
                let low = self.bounds[0].unwrap_or(p.min);
                let high = self.bounds[1].unwrap_or(p.max);
                if low >= high || low < p.min || high > p.max {
                    self.bounds = [None, None];
                }
                for (name, sign) in [("−", -1.), ("+", 1.)] {
                    if ui.button(name).on_hover_text("Step parameter").clicked() {
                        self.playing = false;
                        values[self.sweep] =
                            (values[self.sweep] + sign * p.step).clamp(p.min, p.max);
                    }
                }
                if ui
                    .button(if self.playing { "Pause" } else { "Play" })
                    .clicked()
                {
                    self.playing = !self.playing;
                    let c = &controls[self.sweep];
                    let min = self.bounds[0].unwrap_or(c.min);
                    let max = self.bounds[1].unwrap_or(c.max);
                    self.playhead = ((values[self.sweep] - min) / (max - min)).clamp(0., 1.);
                }
                ComboBox::from_id_salt("speed")
                    .selected_text(format!("{}×", speeds[self.speed]))
                    .width(54.)
                    .show_ui(ui, |ui| {
                        for (i, ratio) in speeds.iter().enumerate() {
                            ui.selectable_value(&mut self.speed, i, format!("{ratio}×"));
                        }
                    });
                ComboBox::from_id_salt("sweep")
                    .selected_text(controls[self.sweep].name)
                    .show_ui(ui, |ui| {
                        for (i, c) in controls.iter().enumerate() {
                            if ui.selectable_value(&mut self.sweep, i, c.name).changed() {
                                self.playing = false;
                                self.bounds = [None, None];
                            }
                        }
                    });
            });
            if self.playing {
                let c = &controls[self.sweep];
                self.playhead = (self.playhead
                    + ctx.input(|i| i.stable_dt.min(0.1)) as f64 * speeds[self.speed] / 10.)
                    % 2.;
                let t = 1. - (1. - self.playhead).abs();
                let min = self.bounds[0].unwrap_or(c.min);
                let max = self.bounds[1].unwrap_or(c.max);
                values[self.sweep] =
                    (min + ((max - min) * t / c.step).round() * c.step).clamp(min, max);
                ctx.request_repaint();
            }
            if self.previous.as_ref() != Some(s)
                && let Ok(f) = s.frame_style(technical)
            {
                let image = ColorImage::from_rgba_unmultiplied(
                    [WIDTH, HEIGHT],
                    &f.image.display(!technical),
                );
                if let Some(t) = &mut self.texture {
                    t.set(image, TextureOptions::LINEAR);
                } else {
                    self.texture = Some(ctx.load_texture("study", image, TextureOptions::LINEAR));
                }
                self.previous = Some(s.clone());
                self.last = Some(f);
                ctx.request_repaint();
            }
            let (Some(f), Some(tex)) = (&self.last, &self.texture) else {
                return;
            };
            if let Some(beam) = &f.beam {
                dashboard(ui, beam, s);
            }
            let height = (ui.available_height() - 145.).max(80.);
            let width = if stage.is_some() {
                ui.available_width()
            } else {
                ui.available_width().min(2. * height).max(100.)
            };
            let size = vec2(width, height.min(width / 2.));
            self.zoom = self.zoom.clamp(1., 5.);
            let extent = vec2(1., 1.) / self.zoom;
            let room = (Vec2::splat(1.) - extent) * 0.5;
            self.pan = self.pan.clamp(-room, room);
            let uv = Rect::from_center_size(pos2(0.5, 0.5) + self.pan, extent);
            let response = ui.add(
                Image::new((tex.id(), size))
                    .uv(uv)
                    .maintain_aspect_ratio(false)
                    .sense(Sense::click_and_drag()),
            );
            let rect = response.rect;
            if let Some((_, t)) = &self.reference {
                let mut clip = rect;
                clip.max.x = clip.left() + rect.width() * self.split;
                ui.painter_at(clip).image(t.id(), rect, uv, Color32::WHITE);
                ui.painter()
                    .vline(clip.right(), rect.y_range(), (1., Color32::WHITE));
            }
            let sensor = match lab.key {
                "camera" | "caustic" => Some(0),
                "reflector" => Some(2),
                _ => None,
            };
            if let Some(row) = s.section
                && sensor.is_none()
                && (uv.min.y..uv.max.y).contains(&(row as f32))
            {
                let y = rect.top() + rect.height() * (row as f32 - uv.min.y) / uv.height();
                ui.painter().hline(rect.x_range(), y, (1., Color32::WHITE));
            }
            if (response.dragged() || response.clicked())
                && let Some(loc) = response.interact_pointer_pos()
            {
                self.playing = false;
                let d = ui.input(|i| i.pointer.delta());
                let unit = (loc - rect.min) / size * extent + uv.min.to_vec2();
                let x = unit.x.clamp(0., 1.) as f64;
                let y = unit.y.clamp(0., 1.) as f64;
                let start = response.drag_started() || response.clicked();
                if start {
                    self.dragging = 0;
                }
                let put = |i: usize, u: f64| {
                    let c = &lab.controls[i];
                    (c.min + ((u - c.min) / c.step).round() * c.step).clamp(c.min, c.max)
                };
                if ui.input(|i| i.modifiers.alt) {
                    self.pan -= d / size * extent;
                } else if let Some(f) = &mut s.follow {
                    f[0] = ((x * 960. - 88.) / 784.).clamp(0., 1.);
                } else if s.section.is_some() {
                    if let Some(i) = sensor {
                        let c = &lab.controls[i];
                        s.values[i] = put(i, c.min + x * (c.max - c.min));
                    }
                    s.section = Some(if sensor.is_some() { x } else { y });
                } else if (lab.group == "Thermodynamics" && s.mode != 2)
                    || matches!(lab.group, "Maxwell fields" | "Fluid dynamics")
                    || lab.key == "room"
                {
                    if lab.group == "Thermodynamics" {
                        if start {
                            s.stroke.clear()
                        }
                        if s.stroke.len() < 512 {
                            s.stroke.push([x, y]);
                        }
                    } else {
                        if start && s.marks.len() >= 64 {
                            self.dragging = usize::MAX;
                        } else if start {
                            s.marks.push(studies::Mark {
                                tool: if lab.key == "room" {
                                    0
                                } else {
                                    *s.values.last().unwrap() as usize
                                },
                                path: vec![],
                            })
                        }
                        if self.dragging != usize::MAX
                            && let Some(m) = s.marks.last_mut()
                            && m.path.len() < 512
                        {
                            m.path.push([x, y]);
                        }
                    }
                } else if matches!(lab.key, "einstein" | "starlens") {
                    s.values[0] = put(0, (x - 0.5) * 960. / 126.);
                    s.values[1] = put(1, (y - 0.5) * 480. / 126.);
                } else if s.mode > 0 && lab.modes.contains(&"Spectrometer") {
                    let n = lab.controls.len();
                    s.values[n - 1] = put(n - 1, (x * 960. - 40.) / 8.8);
                    s.values[n - 4] = put(n - 4, 30. * 2000_f64.powf(1. - y));
                } else if lab.drag_axes {
                    for (i, position) in [x, 1. - y].into_iter().enumerate() {
                        let c = &lab.controls[i];
                        s.values[i] = put(i, c.min + position * (c.max - c.min));
                    }
                } else if lab.key == "charges" {
                    let (a, b) = (240. * (x - 0.5), 120. * (0.5 - y));
                    if start || self.dragging == 0 {
                        let dist = |i: usize| (a - s.values[i]).hypot(b - s.values[i + 1]);
                        self.dragging = if dist(2) < dist(4) { 2 } else { 4 };
                    }
                    let i = self.dragging;
                    s.values[i] = put(i, a);
                    s.values[i + 1] = put(i + 1, b);
                } else if lab.key == "magnet" {
                    s.values[0] = put(0, (0.5 - y).atan2(2. * (x - 0.5)).to_degrees());
                } else if lab.key == "solenoid" {
                    s.values[2] = put(2, (0.5 - y).abs() * 120.);
                    s.values[3] = put(3, (x - 0.5).abs() * 480.);
                } else if let Some(j) = lab.controls.iter().position(|c| c.name == "Orbit") {
                    for (i, delta) in [(j, d.x), (j + 1, -d.y)] {
                        s.values[i] = put(i, s.values[i] + delta as f64);
                    }
                }
            }
            ui.small(&f.caption);
            ui.strong(f.plot);
            let (r, _) = ui.allocate_exact_size(vec2(width, 68.), Sense::hover());
            let low = f.series.iter().copied().fold(0., f64::min);
            let high = f.series.iter().copied().fold(1e-12, f64::max);
            let points = f
                .series
                .iter()
                .enumerate()
                .map(|(i, y)| {
                    pos2(
                        r.left() + r.width() * i as f32 / (f.series.len() - 1).max(1) as f32,
                        r.bottom() - r.height() * ((y - low) / (high - low)) as f32,
                    )
                })
                .collect();
            ui.painter().add(Shape::line(
                points,
                Stroke::new(1.5, ui.visuals().text_color()),
            ));
            ui.label(format!("{}   —   {}", f.left, f.right));
        });
    }
}
