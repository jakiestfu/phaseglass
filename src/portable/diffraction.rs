use super::{inspector::field, *};
use crate::wave::{Display, HEIGHT, WIDTH};

#[derive(Default, PartialEq, Clone, Copy)]
enum Mode {
    #[default]
    Waves,
    Photons,
    Paths,
}

pub(super) struct Lab {
    display: Option<Display>,
    texture: Option<TextureHandle>,
    mode: Mode,
    paused: bool,
    theory: bool,
    rate: f64,
    time: f64,
}

impl Default for Lab {
    fn default() -> Self {
        Self {
            display: None,
            texture: None,
            mode: Mode::Waves,
            paused: false,
            theory: true,
            rate: 350.,
            time: 0.,
        }
    }
}

impl Lab {
    pub fn for_bench(bench: &Bench) -> Self {
        let marked = bench
            .elements
            .iter()
            .any(|e| matches!(e.part, Part::DoubleSlit(s) if s.distinguishability>0.));
        Self {
            mode: if marked { Mode::Paths } else { Mode::Waves },
            ..Self::default()
        }
    }

    pub fn update(&mut self, bench: &Bench) -> Result<(), String> {
        self.display = Some(Display::new(bench)?);
        Ok(())
    }

    pub fn show(&mut self, ctx: &Context, bench: &mut Bench, technical: bool) {
        let [source, mask, screen] = &mut bench.elements[..] else {
            return;
        };
        let (Part::Source(beam), Part::DoubleSlit(slits)) = (&mut source.part, &mut mask.part)
        else {
            return;
        };
        let (Spectrum::Line(wavelength), Drive::Continuous(power)) =
            (&mut beam.spectrum, &mut beam.drive)
        else {
            return;
        };
        let Some(d) = self.display.as_mut() else {
            return;
        };
        SidePanel::right("wave controls")
            .exact_width(275.)
            .resizable(false)
            .frame(panel(16, 16))
            .show(ctx, |ui| {
                ScrollArea::vertical().show(ui, |ui| {
                    ui.heading("Double slit");
                    ui.separator();
                    ui.horizontal(|ui| {
                        for (open, label) in [
                            (OpenSlits::Left, "Left"),
                            (OpenSlits::Both, "Both"),
                            (OpenSlits::Right, "Right"),
                        ] {
                            ui.selectable_value(&mut slits.open, open, label);
                        }
                    });
                    field(
                        ui,
                        "Width",
                        &mut slits.width.0,
                        1e6,
                        5.0..=30.0,
                        " µm",
                        false,
                    );
                    field(
                        ui,
                        "Spacing",
                        &mut slits.spacing.0,
                        1e6,
                        40.0..=160.0,
                        " µm",
                        false,
                    );
                    if self.mode != Mode::Waves {
                        ui.separator();
                        tag(ui, "PATH MARKERS");
                        ui.add_enabled_ui(slits.open == OpenSlits::Both, |ui| {
                            field(
                                ui,
                                "Distinguishability",
                                &mut slits.distinguishability,
                                100.,
                                0.0..=100.0,
                                " %",
                                false,
                            );
                            ui.horizontal(|ui| {
                                if ui.button("Unmarked").clicked() {
                                    slits.distinguishability = 0.;
                                }
                                if ui.button("Marked").clicked() {
                                    slits.distinguishability = 1.;
                                }
                            });
                            if slits.open == OpenSlits::Both {
                                ui.label(format!(
                                    "Fringe visibility   {:.0}%",
                                    waveoptics::visibility(slits.distinguishability) * 100.
                                ));
                            }
                        });
                    }
                    ui.separator();
                    tag(ui, "LASER");
                    field(
                        ui,
                        "Wavelength",
                        &mut wavelength.0,
                        1e9,
                        400.0..=700.0,
                        " nm",
                        false,
                    );
                    field(ui, "Power", &mut power.0, 1e3, 0.1..=5.0, " mW", false);
                    ui.separator();
                    tag(ui, "DETECTOR");
                    field(
                        ui,
                        "Distance",
                        &mut screen.at.x,
                        100.,
                        50.0..=200.0,
                        " cm",
                        false,
                    );
                    field(
                        ui,
                        "Screen width",
                        &mut screen.size.0,
                        1e3,
                        10.0..=120.0,
                        " mm",
                        false,
                    );
                    if slits.open == OpenSlits::Both && slits.distinguishability < 1. {
                        ui.label(format!(
                            "Fringe spacing   {:.3} mm",
                            d.setup.period().0 * 1000.
                        ));
                    }
                    ui.label(format!("Received   {}", watts(d.profile.detected().0)));
                });
            });
        CentralPanel::default()
            .frame(Frame::new().inner_margin(18).fill(BG))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for (mode, label) in [
                        (Mode::Waves, "Waves"),
                        (Mode::Photons, "Single photons"),
                        (Mode::Paths, "Which path"),
                    ] {
                        if ui.selectable_value(&mut self.mode, mode, label).changed() {
                            if mode != Mode::Photons {
                                slits.distinguishability =
                                    if mode == Mode::Paths { 1. } else { 0. };
                            }
                            self.paused = false;
                            d.clear();
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .button(if self.paused { "Resume" } else { "Pause" })
                            .clicked()
                        {
                            self.paused = !self.paused;
                        }
                    });
                });
                let photons = self.mode == Mode::Photons;
                if photons {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("{} hits", d.count));
                        if ui.button("+1").clicked() {
                            self.paused = true;
                            d.expose(1.);
                        }
                        if ui.button("Clear").clicked() {
                            self.paused = true;
                            d.clear();
                        }
                        ui.add(
                            Slider::new(&mut self.rate, 1.0..=5000.0)
                                .logarithmic(true)
                                .integer()
                                .suffix(" hits/s"),
                        );
                        ui.checkbox(&mut self.theory, "Theory");
                    });
                } else {
                    tag(ui, "WAVEFRONTS    /    MAGNIFIED SCHEMATIC");
                }
                if !self.paused {
                    let dt = ctx.input(|i| i.unstable_dt.clamp(0., 0.1)) as f64;
                    self.time += dt;
                    if photons {
                        d.expose(dt * self.rate);
                    }
                    ctx.request_repaint_after(std::time::Duration::from_millis(33));
                }
                if !photons {
                    d.animate(self.time);
                }
                let mut image =
                    ColorImage::from_rgba_unmultiplied([WIDTH, HEIGHT], d.pixels.as_flattened());
                if !technical {
                    // Glare is display-only. Never accumulate it in the detector.
                    for y in 2..HEIGHT - 2 {
                        for x in 2..WIDTH - 2 {
                            let i = y * WIDTH + x;
                            let channel = |j: usize| {
                                let mut sum = 0u16;
                                for dy in [0, 2, 4] {
                                    for dx in [0, 2, 4] {
                                        sum += u16::from(
                                            d.pixels[i + (dy * WIDTH + dx) - 2 * WIDTH - 2][j],
                                        );
                                    }
                                }
                                d.pixels[i][j].saturating_add((sum / 36) as u8)
                            };
                            image.pixels[i] = Color32::from_rgb(channel(0), channel(1), channel(2));
                        }
                    }
                }
                let options = TextureOptions::LINEAR;
                if let Some(t) = &mut self.texture {
                    t.set(image, options);
                } else {
                    self.texture = Some(ctx.load_texture("wave", image, options));
                }
                let w = ui.available_width();
                let h = (ui.available_height() - 102.).max(200.);
                ui.add(
                    Image::new((self.texture.as_ref().unwrap().id(), vec2(w, h * 0.62)))
                        .corner_radius(8),
                );
                ui.add_space(6.);
                tag(
                    ui,
                    if photons {
                        "DETECTION HISTOGRAM    /    RELATIVE COUNTS"
                    } else {
                        "DETECTOR INTENSITY    /    RELATIVE TO PEAK"
                    },
                );
                plot(ui, d, h * 0.38, photons, self.theory, power.0);
                let caption = if slits.open != OpenSlits::Both {
                    "One slit gives a broad diffraction pattern. Open both to compare."
                } else {
                    match self.mode {
                        Mode::Photons => {
                            "Each dot is one hit. Changing the optics clears the exposure."
                        }
                        Mode::Paths => "Move from unmarked to marked to watch fringes disappear.",
                        Mode::Waves => {
                            "Move the slits closer together to spread the fringes apart."
                        }
                    }
                };
                ui.colored_label(DIM, caption);
            });
    }
}

fn plot(ui: &mut Ui, d: &Display, height: f32, photons: bool, theory: bool, power: f64) {
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let p = ui.painter();
    let color = spectral(d.setup.wavelength.0 * 1e9);
    let top = r.top() + if photons { 6. } else { height * 0.34 };
    let base = r.bottom() - 22.;
    let x = |u: f32| r.left() + r.width() * u;
    let y = |v: f32| base - (base - top) * v;
    for i in 0..=8 {
        let t = x(i as f32 / 8.);
        p.vline(t, top..=base, Stroke::new(1., EDGE));
        if i % 2 == 0 {
            let mm = (i as f64 / 8. - 0.5) * d.setup.screen_width.0 * 1e3;
            let anchor = match i {
                0 => Align2::LEFT_BOTTOM,
                8 => Align2::RIGHT_BOTTOM,
                _ => Align2::CENTER_BOTTOM,
            };
            p.text(
                pos2(t, r.bottom()),
                anchor,
                format!("{mm:.1} mm"),
                FontId::monospace(11.),
                DIM,
            );
        }
    }
    if photons {
        let peak = (*d.histogram.iter().max().unwrap()).max(1) as f32;
        let dx = r.width() / d.histogram.len() as f32;
        for (i, &n) in d.histogram.iter().enumerate() {
            let left = r.left() + i as f32 * dx;
            p.rect_filled(
                Rect::from_min_max(pos2(left, y(n as f32 / peak)), pos2(left + dx * 0.9, base)),
                0.,
                color.gamma_multiply(0.75),
            );
        }
    }
    if !photons || theory {
        let dx = r.width() / WIDTH as f32;
        let points = d
            .curve
            .iter()
            .enumerate()
            .map(|(i, &v)| {
                let left = r.left() + i as f32 * dx;
                if !photons {
                    let level = (v.sqrt() * (power * 1000.).powf(0.25)).min(1.) as f32;
                    p.rect_filled(
                        Rect::from_min_max(pos2(left, r.top()), pos2(left + dx + 0.4, top - 6.)),
                        0.,
                        color.gamma_multiply(level),
                    );
                }
                pos2(left + dx * 0.5, y(v as f32))
            })
            .collect();
        p.add(Shape::line(
            points,
            Stroke::new(1.6, if photons { TEXT } else { color }),
        ));
    }
    if let Some(at) = response.hover_pos() {
        let u = ((at.x - r.left()) / r.width()).clamp(0., 1.);
        let i = ((u * WIDTH as f32) as usize).min(WIDTH - 1);
        p.vline(at.x, r.top()..=base, Stroke::new(1., TEXT));
        let label = if photons {
            format!("{} hits", d.histogram[i / 4])
        } else {
            format!("{:.1}% of peak", d.curve[i] * 100.)
        };
        response.on_hover_text(format!(
            "{:+.2} mm  ·  {label}",
            (u as f64 - 0.5) * d.setup.screen_width.0 * 1000.
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switch_views_step_clear_and_mark_paths() {
        let ctx = Context::default();
        theme::apply(&ctx);
        let mut app = App::new();
        let lab = LABS
            .iter()
            .position(|lab| lab.name == "Double slit")
            .unwrap();
        app.switch(Document::preset(lab));
        let render = |app: &mut App, events| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(980., 700.))),
                events,
                ..Default::default()
            };
            ctx.run(input, |ctx| app.ui(ctx))
        };
        let click = |app: &mut App, label: &str| {
            let output = render(app, vec![]);
            let pos = output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    Shape::Text(text) if text.galley.text() == label => {
                        Some(text.visual_bounding_rect().center())
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("Missing {label}"));
            let button = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            render(app, vec![Event::PointerMoved(pos), button(true)]);
            render(app, vec![button(false)]);
        };
        render(&mut app, vec![]);
        click(&mut app, "Single photons");
        assert!(app.wave.mode == Mode::Photons);
        click(&mut app, "Clear");
        assert!(app.wave.paused);
        assert_eq!(app.wave.display.as_ref().unwrap().count, 0);
        click(&mut app, "+1");
        assert_eq!(app.wave.display.as_ref().unwrap().count, 1);
        click(&mut app, "Which path");
        render(&mut app, vec![]);
        assert_eq!(
            app.wave
                .display
                .as_ref()
                .unwrap()
                .setup
                .mask
                .distinguishability,
            1.
        );
        click(&mut app, "Unmarked");
        click(&mut app, "Left");
        render(&mut app, vec![]);
        let mask = app.wave.display.as_ref().unwrap().setup.mask;
        assert_eq!(mask.distinguishability, 0.);
        assert_eq!(mask.open, OpenSlits::Left);
        click(&mut app, "Waves");
        assert!(app.wave.mode == Mode::Waves);
        app.remove();
        assert!(app.doc.bench.validate().is_ok());
    }
}
