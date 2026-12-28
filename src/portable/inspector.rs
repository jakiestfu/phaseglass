use super::*;
use std::ops::RangeInclusive;

fn row(ui: &mut Ui, name: &str, value: impl ToString) {
    ui.horizontal(|ui| {
        ui.label(name);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(value.to_string()).monospace().color(TEXT));
        });
    });
}
pub(super) fn field(
    ui: &mut Ui,
    name: &str,
    val: &mut f64,
    scale: f64,
    range: RangeInclusive<f64>,
    unit: &str,
    log: bool,
) {
    let mut x = *val * scale;
    ui.horizontal(|ui| {
        ui.label(name);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let response = ui.add(
                DragValue::new(&mut x)
                    .speed(if log {
                        (*val * scale * 0.02).max(1e-6)
                    } else {
                        0.1
                    })
                    .suffix(unit)
                    .range(range.clone())
                    .clamp_existing_to_range(false)
                    .max_decimals(5),
            );
            if response.changed() {
                *val = x / scale;
            }
        });
    });
    ui.spacing_mut().slider_width = ui.available_width();
    if ui
        .add(
            Slider::new(&mut x, range)
                .show_value(false)
                .logarithmic(log)
                .clamping(SliderClamping::Edits),
        )
        .changed()
    {
        *val = x / scale;
    }
}
fn material(ui: &mut Ui, m: &mut Material) {
    tag(ui, "MATERIAL");
    let text = match m {
        Material::Glass(s) => s.as_str(),
        Material::Constant(_) => "Custom",
    }
    .to_owned();
    ComboBox::from_id_salt("glass")
        .width(ui.available_width())
        .selected_text(text)
        .show_ui(ui, |ui| {
            for g in GLASSES.iter() {
                ui.selectable_value(m, Material::Glass(g.name.clone()), &g.name);
            }
            if ui
                .selectable_label(matches!(m, Material::Constant(_)), "Custom")
                .clicked()
            {
                *m = Material::Constant(1.5)
            }
        });
    if let Material::Constant(n) = m {
        field(ui, "Index", n, 1., 1.0..=3.0, "", false);
    }
    row(
        ui,
        "Index at 550 nm",
        format!("{:.5}", m.index(Metres(550e-9))),
    );
    row(
        ui,
        "Critical angle · air",
        format!("{:.2}°", (1. / m.index(Metres(550e-9))).asin().to_degrees()),
    );
}
fn source(ui: &mut Ui, b: &mut Beam) {
    ui.horizontal(|ui| {
        if ui
            .selectable_label(matches!(b.spectrum, Spectrum::Line(_)), "Single line")
            .clicked()
            && b.spectrum == Spectrum::White
        {
            b.spectrum = Spectrum::Line(Metres(532e-9))
        }
        ui.selectable_value(&mut b.spectrum, Spectrum::White, "White light");
    });
    if let Spectrum::Line(l) = &mut b.spectrum {
        field(ui, "Wavelength", &mut l.0, 1e9, 400.0..=700.0, " nm", false);
    } else {
        ui.small("31 equal-power lines  ·  400–700 nm");
    }
    ui.horizontal(|ui| {
        if ui
            .selectable_label(matches!(b.drive, Drive::Continuous(_)), "Continuous")
            .clicked()
        {
            b.drive = Drive::Continuous(Watts(b.drive.average().0.clamp(1e-9, 1e7)));
        }
        if ui
            .selectable_label(matches!(b.drive, Drive::Pulse { .. }), "Pulsed")
            .clicked()
            && matches!(b.drive, Drive::Continuous(_))
        {
            b.drive = Drive::Pulse {
                energy: Joules((b.drive.average().0 / 1000.).clamp(1e-12, 100.)),
                duration: Seconds(1e-8),
                rate: Hertz(1e3),
            };
        }
    });
    match &mut b.drive {
        Drive::Continuous(p) => field(ui, "Power", &mut p.0, 1., 0.00001..=1e6, " W", true),
        Drive::Pulse {
            energy,
            duration,
            rate,
        } => {
            field(
                ui,
                "Pulse energy",
                &mut energy.0,
                1e3,
                0.00001..=10000.,
                " mJ",
                true,
            );
            field(
                ui,
                "Duration",
                &mut duration.0,
                1e9,
                0.001..=1000.,
                " ns",
                true,
            );
            field(
                ui,
                "Repetition rate",
                &mut rate.0,
                1.,
                1.0..=1e6,
                " Hz",
                true,
            );
        }
    }
    field(
        ui,
        "Diameter",
        &mut b.diameter.0,
        1e3,
        0.1..=200.,
        " mm",
        true,
    );
    field(
        ui,
        "Half divergence",
        &mut b.half_angle.0,
        1e3,
        0.0..=200.,
        " mrad",
        false,
    );
    ui.horizontal(|ui| {
        ui.label("Rays per line");
        ui.add(DragValue::new(&mut b.samples).range(1..=101));
    });
    ui.separator();
    tag(ui, "AT THE SOURCE");
    row(ui, "Average power", watts(b.drive.average().0));
    row(ui, "Peak power", watts(b.drive.peak().0));
    row(
        ui,
        "Peak W/cm²",
        format!("{:.3e}", b.drive.peak().0 / b.area() / 1e4),
    );
    if let Some(f) = b.fluence() {
        row(ui, "Fluence", format!("{:.3e} J/cm²", f / 1e4));
        field(
            ui,
            "Test threshold",
            &mut b.threshold,
            1e-4,
            0.00001..=1000.,
            " J/cm²",
            true,
        );
        if f >= b.threshold {
            ui.colored_label(WARN, "Above test threshold");
        }
        ui.small("Rectangular pulses. Illustrative threshold only.");
    }
    ui.small("Uniform circular source. Propagation samples a 2D slice.");
}

fn properties(ui: &mut Ui, e: &mut Element) {
    field(
        ui,
        "Rotation",
        &mut e.angle.0,
        180. / std::f64::consts::PI,
        -180.0..=180.0,
        "°",
        false,
    );
    match &mut e.part {
        Part::Source(b) => {
            source(ui, b);
            return;
        }
        Part::Prism(m) => material(ui, m),
        Part::Guide {
            material: m,
            thickness,
        } => {
            material(ui, m);
            field(
                ui,
                "Thickness",
                &mut thickness.0,
                1e3,
                2.0..=200.,
                " mm",
                false,
            );
        }
        Part::Lens { focal } => {
            let mut neg = focal.0 < 0.;
            ui.horizontal(|ui| {
                ui.selectable_value(&mut neg, false, "Converging");
                ui.selectable_value(&mut neg, true, "Diverging");
            });
            let mut f = focal.0.abs();
            field(ui, "Focal length", &mut f, 1e3, 10.0..=1000., " mm", true);
            focal.0 = if neg { -f } else { f };
            ui.small("Ideal thin lens · paraxial approximation");
        }
        Part::Splitter { reflectance } => {
            field(ui, "Reflectance", reflectance, 100., 0.0..=100., "%", false);
            row(
                ui,
                "Transmittance",
                format!("{:.1}%", 100. * (1. - *reflectance)),
            );
        }
        _ => {}
    }
    let (name, max) = match e.part {
        Part::Guide { .. } => ("Length", 1500.),
        Part::Prism(_) => ("Side length", 500.),
        _ => ("Width", 500.),
    };
    field(ui, name, &mut e.size.0, 1e3, 10.0..=max, " mm", false);
    if let Part::Aperture { opening } = &mut e.part {
        opening.0 = opening.0.min(e.size.0);
        field(
            ui,
            "Opening",
            &mut opening.0,
            1e3,
            0.0..=e.size.0 * 1e3,
            " mm",
            false,
        );
    }
}

fn spectrum(ui: &mut Ui, r: &raytrace::Reading) {
    let (rect, res) = ui.allocate_exact_size(vec2(ui.available_width(), 68.), Sense::hover());
    let w = rect.width() / 31.;
    let max = r.spectrum.iter().copied().fold(0., f64::max);
    let p = ui.painter();
    p.rect_filled(rect, 5., BG);
    for (i, &power) in r.spectrum.iter().enumerate() {
        let c = spectral(400. + i as f64 * 10.);
        let h = if max > 0. {
            (power / max) as f32 * 54.
        } else {
            0.
        };
        let x = rect.left() + i as f32 * w;
        p.rect_filled(
            Rect::from_min_max(
                pos2(x, rect.bottom() - h - 4.),
                pos2(x + w - 1., rect.bottom() - 2.),
            ),
            1.,
            if power > 0. {
                c
            } else {
                c.gamma_multiply(0.35)
            },
        );
    }
    if let Some(point) = res.hover_pos() {
        let i = (((point.x - rect.left()) / w) as usize).min(30);
        res.on_hover_text(format!(
            "{} nm bin   ·   {}",
            400 + i * 10,
            watts(r.spectrum[i])
        ));
    }
    ui.horizontal(|ui| {
        ui.small("400 nm");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.small("700 nm");
        });
    });
}

impl App {
    pub(super) fn inspector(&mut self, ctx: &Context) {
        let panel = SidePanel::right("inspector")
            .exact_width(278.)
            .resizable(false)
            .frame(panel(18, 15));
        panel.show(ctx, |ui| {
            let scroll = ScrollArea::vertical()
                .id_salt((self.doc.lab, self.doc.selected))
                .auto_shrink([false, false]);
            scroll.show(ui, |ui| self.details(ui));
        });
    }
    fn details(&mut self, ui: &mut Ui) {
        ui.spacing_mut().interact_size.y = 22.;
        ui.spacing_mut().item_spacing.y = 6.;
        ui.horizontal(|ui| {
            tag(ui, "INSPECTOR");
            if self.doc.selected.is_some() {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.small_button("Delete").clicked() {
                        self.remove()
                    }
                });
            }
        });
        if let Some(id) = self.doc.selected {
            let e = &mut self.doc.bench.elements[id];
            ui.label(RichText::new(e.part.name()).size(22.).color(TEXT).strong());
            ui.add_space(3.);
            ui.horizontal(|ui| {
                for (name, coord) in [("X", &mut e.at.x), ("Y", &mut e.at.y)] {
                    ui.label(name);
                    let mut mm = *coord * 1000.;
                    if ui
                        .add(
                            DragValue::new(&mut mm)
                                .speed(0.5)
                                .range(-100000.0..=100000.)
                                .suffix(" mm")
                                .max_decimals(2),
                        )
                        .changed()
                    {
                        *coord = mm / 1000.;
                    }
                }
            });
            ui.separator();
            properties(ui, e);
        } else {
            ui.heading("Optical bench");
            ui.label("Pick a tool, then click to place it. Drag an element to move it or its round handle to rotate.");
            ui.label("Drag empty space to pan. Scroll to zoom. Press Esc to deselect.");
            for (i, e) in self.doc.bench.elements.iter().enumerate() {
                if ui
                    .button(format!("{:02}    {}", i + 1, e.part.name()))
                    .clicked()
                {
                    self.doc.selected = Some(i)
                }
            }
        }
        self.refresh();
        if let Some(err) = &self.issue {
            ui.colored_label(WARN, err);
            return;
        }
        let t = &self.result;
        let tir = t
            .segments
            .iter()
            .filter(|s| !s.secondary && s.hit.is_some_and(|h| h.tir))
            .count();
        if tir > 0 {
            row(ui, "TIR events", tir);
        }
        for (i, e) in self.doc.bench.elements.iter().enumerate() {
            if !matches!(e.part, Part::Detector) {
                continue;
            }
            let r = &t.readings[i];
            ui.add_space(6.);
            ui.separator();
            ui.add_space(4.);
            tag(ui, &format!("DETECTOR  {:02}   /   AVG. POWER", i + 1));
            ui.horizontal(|ui| {
                ui.label(RichText::new(watts(r.watts)).size(22.).color(ACCENT));
                if t.emitted > 0. {
                    ui.label(format!("  {:.1}% of input", 100. * r.watts / t.emitted));
                }
            });
            if let Some((a, b)) = r.extent {
                row(ui, "Hit span", format!("{:.3} mm", (b - a) * 1000.));
            }
            spectrum(ui, r);
        }
    }
}
