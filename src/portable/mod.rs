mod canvas;
mod diffraction;
mod inspector;
mod study;
mod theme;

use eframe::egui::{self, *};
use optics::*;
use raytrace::{Trace, trace};
use std::path::PathBuf;
use theme::*;

use crate::labs::LABS;
#[derive(Clone)]
struct Document {
    bench: Bench,
    selected: Option<usize>,
    lab: Option<usize>,
    path: Option<PathBuf>,
    original: Bench,
    setup: Option<studies::Setup>,
    initial: Option<studies::Setup>,
}

impl Document {
    fn new(bench: Bench, lab: Option<usize>, path: Option<PathBuf>) -> Self {
        let selected = lab
            .map(|i| LABS[i].selection)
            .or_else(|| (!bench.elements.is_empty()).then_some(0));
        Self {
            original: bench.clone(),
            setup: None,
            initial: None,
            bench,
            selected,
            lab,
            path,
        }
    }
    fn study(setup: studies::Setup, path: Option<PathBuf>) -> Self {
        Self {
            setup: Some(setup.clone()),
            initial: Some(setup),
            ..Self::new(Bench::default(), None, path)
        }
    }
    fn preset(i: usize) -> Self {
        Self::new(Bench::read(LABS[i].data).unwrap(), Some(i), None)
    }
}
struct App {
    doc: Document,
    past: Vec<Document>,
    future: Vec<Document>,
    editing: bool,
    view: canvas::View,
    tool: Option<usize>,
    secondary: bool,
    technical: bool,
    wave: diffraction::Lab,
    study: study::View,
    result: Trace,
    cached: Option<Bench>,
    issue: Option<String>,
    message: Option<String>,
}

pub fn run() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../../assets/AppIcon.png"))
                    .expect("embedded Phaseglass icon"),
            )
            .with_inner_size([1280., 820.])
            .with_min_inner_size([880., 610.]),
        ..Default::default()
    };
    eframe::run_native(
        "Phaseglass  ·  Optical bench",
        options,
        Box::new(|cc| {
            theme::apply(&cc.egui_ctx);
            let mut app = App::new();
            if let Some(path) = std::env::args_os().nth(1) {
                app.open(path.into())
            }
            Ok(Box::new(app))
        }),
    )
}

impl App {
    fn new() -> Self {
        Self {
            doc: Document::preset(0),
            past: vec![],
            future: vec![],
            editing: false,
            view: Default::default(),
            tool: None,
            secondary: false,
            technical: false,
            wave: Default::default(),
            study: Default::default(),
            result: Trace::default(),
            cached: None,
            issue: None,
            message: None,
        }
    }
    fn switch(&mut self, doc: Document) {
        self.study = Default::default();
        self.wave = diffraction::Lab::for_bench(&doc.bench);
        self.cached = None;
        self.doc = doc;
        self.view = Default::default();
        self.tool = None;
    }
    fn refresh(&mut self) {
        if self.cached.as_ref() == Some(&self.doc.bench) {
            return;
        }
        self.cached = Some(self.doc.bench.clone());
        if self.doc.bench.is_wave() {
            self.result = Trace::default();
            self.issue = self.wave.update(&self.doc.bench).err();
            return;
        }
        match trace(&self.doc.bench) {
            Ok(t) => {
                self.result = t;
                self.issue = None
            }
            Err(e) => {
                self.result = Trace::default();
                self.issue = Some(e)
            }
        }
    }
    fn open(&mut self, path: PathBuf) {
        if let Ok(text) = std::fs::read_to_string(&path)
            && let Ok(setup) = studies::Setup::read(&text)
        {
            self.switch(Document::study(setup, Some(path)));
            return;
        }
        match std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|s| Bench::read(&s))
        {
            Ok(bench) => {
                let lab = LABS
                    .iter()
                    .position(|lab| Bench::read(lab.data).is_ok_and(|b| b == bench));
                self.switch(Document::new(bench, lab, Some(path)));
            }
            Err(e) => self.message = Some(format!("Could not open bench. {e}")),
        }
    }
    fn save(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Optical bench", &["ron"])
            .set_file_name("bench.ron")
            .save_file()
        else {
            return;
        };
        let data = if let Some(s) = &self.doc.setup {
            s.write()
        } else {
            self.doc.bench.write()
        };
        match data.and_then(|data| std::fs::write(&path, data).map_err(|e| e.to_string())) {
            Ok(()) => self.message = Some(format!("Saved {}", path.display())),
            Err(e) => self.message = Some(format!("Could not save bench. {e}")),
        }
    }
    fn history(&mut self, redo: bool) {
        let (from, to) = if redo {
            (&mut self.future, &mut self.past)
        } else {
            (&mut self.past, &mut self.future)
        };
        if let Some(doc) = from.pop() {
            to.push(self.doc.clone());
            self.switch(doc);
        }
    }
    fn remove(&mut self) {
        if self.doc.bench.is_wave() {
            return;
        }
        if let Some(i) = self.doc.selected.take() {
            self.doc.bench.elements.remove(i);
        }
    }
    fn header(&mut self, ctx: &Context) {
        TopBottomPanel::top("tools")
            .exact_height(58.)
            .frame(panel(16, 0))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(30., 32.), Sense::hover());
                    logo(ui.painter(), r.center());
                    ui.label(RichText::new("Phaseglass").size(21.).strong().color(TEXT));
                    ui.add_space(10.);
                    ui.separator();
                    ui.add_space(8.);
                    let menu = ui.menu_button(
                        RichText::new("Experiments      ").size(14.).color(TEXT),
                        |ui| {
                            ui.set_min_width(208.);
                            for (i, lab) in LABS.iter().enumerate() {
                                if ui
                                    .selectable_label(
                                        self.doc.lab == Some(i),
                                        format!("{:02}    {}", i + 1, lab.name),
                                    )
                                    .clicked()
                                {
                                    self.switch(Document::preset(i));
                                    ui.close();
                                }
                            }
                            ui.separator();
                            if ui.button("Accelerator").clicked() {
                                self.switch(Document::study(studies::line::workspace(), None));
                                ui.close();
                            }
                            for section in studies::ALL.chunk_by(|a, b| a.group == b.group) {
                                ui.menu_button(section[0].group, |ui| {
                                    for lab in section {
                                        if ui
                                            .selectable_label(
                                                self.doc
                                                    .setup
                                                    .as_ref()
                                                    .is_some_and(|s| s.study == lab.key),
                                                lab.name,
                                            )
                                            .clicked()
                                        {
                                            let mut next = lab.preset();
                                            if studies::line::independent(lab.key).is_some() {
                                                next.line = self
                                                    .doc
                                                    .setup
                                                    .as_ref()
                                                    .and_then(|s| s.line.clone());
                                            }
                                            self.switch(Document::study(next, None));
                                            ui.close();
                                        }
                                    }
                                });
                            }
                            if ui.button("Empty bench").clicked() {
                                self.switch(Document::new(Bench::default(), None, None));
                                ui.close()
                            }
                        },
                    );
                    let arrow = menu.response.rect.right_center() - vec2(14., 0.);
                    ui.painter().add(Shape::line(
                        vec![
                            arrow - vec2(4., 2.),
                            arrow + vec2(0., 2.),
                            arrow + vec2(4., -2.),
                        ],
                        Stroke::new(1.5, DIM),
                    ));
                    ComboBox::from_id_salt("render_mode")
                        .selected_text(if self.technical {
                            "Technical"
                        } else {
                            "Luminous"
                        })
                        .width(102.)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.technical, false, "Luminous");
                            ui.selectable_value(&mut self.technical, true, "Technical");
                        });
                    if ui
                        .button("Reset")
                        .on_hover_text("Restore the starting layout")
                        .clicked()
                    {
                        if let Some(initial) = self.doc.initial.clone() {
                            self.switch(Document::study(initial, self.doc.path.clone()))
                        } else {
                            self.switch(Document::new(
                                self.doc.original.clone(),
                                self.doc.lab,
                                self.doc.path.clone(),
                            ));
                        }
                    }
                    ui.add_space(4.);
                    if ui
                        .add_enabled(!self.past.is_empty(), Button::new("Undo").frame(false))
                        .on_hover_text("Undo  ·  Ctrl / Cmd Z")
                        .clicked()
                    {
                        self.history(false)
                    }
                    if ui
                        .add_enabled(!self.future.is_empty(), Button::new("Redo").frame(false))
                        .on_hover_text("Redo  ·  Shift Ctrl / Cmd Z")
                        .clicked()
                    {
                        self.history(true)
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                Button::new(RichText::new("  Save bench  ").strong().color(BG))
                                    .fill(ACCENT),
                            )
                            .clicked()
                        {
                            self.save()
                        }
                        if ui.button("  Open  ").clicked()
                            && let Some(path) = rfd::FileDialog::new()
                                .add_filter("Optical bench", &["ron"])
                                .pick_file()
                        {
                            self.open(path)
                        }
                    });
                });
            });
    }
    fn rail(&mut self, ctx: &Context) {
        SidePanel::left("palette")
            .resizable(false)
            .exact_width(78.)
            .frame(panel(7, 8))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 3.;
                let height = ((ui.available_height() - 36.) / 9.).clamp(52., 66.);
                for (i, name) in [
                    "Select", "Source", "Prism", "Guide", "Mirror", "Lens", "Splitter", "Aperture",
                    "Detector",
                ]
                .iter()
                .enumerate()
                {
                    if i == 1 {
                        ui.add_space(4.);
                        ui.separator();
                        ui.add_space(4.)
                    }
                    let (r, res) = ui.allocate_exact_size(vec2(64., height), Sense::click());
                    let tool = i.checked_sub(1);
                    let active = self.tool == tool;
                    if active || res.hovered() {
                        ui.painter()
                            .rect_filled(r, 8., if active { ACTIVE } else { HOVER });
                    }
                    let color = if active {
                        ACCENT
                    } else if res.hovered() {
                        TEXT
                    } else {
                        DIM
                    };
                    let c = r.center();
                    icon(ui.painter(), c - vec2(0., 9.), i, color);
                    ui.painter().text(
                        c + vec2(0., 12.),
                        Align2::CENTER_CENTER,
                        name,
                        FontId::proportional(12.),
                        color,
                    );
                    if res.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        self.tool = tool;
                    }
                }
            });
    }
    fn footer(&mut self, ctx: &Context) {
        TopBottomPanel::bottom("status").exact_height(38.).frame(panel(16,0)).show(ctx,|ui|{
            ui.horizontal_centered(|ui|{
                let t=&self.result;
                let (r,_)=ui.allocate_exact_size(vec2(8.,10.),Sense::hover());
                ui.painter().circle_filled(r.center(),3.5,if self.issue.is_some(){WARN}else{ACCENT});
                ui.label(if self.issue.is_some(){"Paused"}else{"Live"});
                ui.separator();
                ui.label(format!("{} segments",t.segments.len()));
                ui.separator();
                let resolved=if t.emitted>0. {100.*(1.-t.unresolved/t.emitted)}else{100.};
                ui.colored_label(if resolved<99.99{WARN}else{DIM},format!("{resolved:.2}% resolved"))
                    .on_hover_text(format!("Emitted    {}\nDetected    {}\nEscaped    {}\nBlocked    {}\nTrace limits    {:.3e} W",watts(t.emitted),watts(t.detected()),watts(t.escaped),watts(t.blocked),t.unresolved));
                ui.separator();
                ui.checkbox(&mut self.secondary,"Fresnel reflections").on_hover_text("Show secondary paths. Their power is always included.");
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    if ui.small_button(" Fit ").clicked(){self.view=Default::default()}
                    if ui.small_button(" + ").clicked(){self.view.zoom(1.25)}
                    ui.monospace(format!("{:3.0}%",100.*self.view.factor));
                    if ui.small_button(" − ").clicked(){self.view.zoom(0.8)}
                });
            });
        });
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.ui(ctx)
    }
}
impl App {
    fn ui(&mut self, ctx: &Context) {
        let history_len = (self.past.len(), self.future.len());
        let before = self.doc.clone();
        if !ctx.wants_keyboard_input() {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.tool = None;
                self.doc.selected = None;
            }
            if ctx.input(|i| i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace)) {
                self.remove()
            }
            if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::Z)) {
                self.history(ctx.input(|i| i.modifiers.shift))
            }
            if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::S)) {
                self.save()
            }
        }
        if !self.study.presenting {
            self.header(ctx);
        }
        if let Some(setup) = &mut self.doc.setup {
            self.study.show(ctx, setup, self.technical);
        } else {
            self.refresh();
            if self.doc.bench.is_wave() {
                self.wave.show(ctx, &mut self.doc.bench, self.technical);
            } else {
                self.footer(ctx);
                self.rail(ctx);
                self.inspector(ctx);
                self.canvas(ctx);
            }
        }
        if let Some(message) = self.message.clone() {
            Window::new("Phaseglass")
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label(message);
                    if ui.button("OK").clicked() {
                        self.message = None;
                    }
                });
        }
        let changed = before.setup != self.doc.setup
            || before.bench != self.doc.bench
            || before.lab != self.doc.lab
            || before.path != self.doc.path;
        if changed {
            if !self.editing && history_len == (self.past.len(), self.future.len()) {
                if self.past.len() >= 100 {
                    self.past.remove(0);
                }
                self.past.push(before);
                self.future.clear();
            }
            self.editing = true;
            ctx.request_repaint();
        }
        if !self.study.playing && !ctx.input(|i| i.pointer.any_down()) {
            self.editing = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(ctx: &Context, app: &mut App, events: Vec<Event>) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 820.))),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.ui(ctx));
    }

    fn gesture(ctx: &Context, app: &mut App, from: Pos2, to: Pos2) {
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(ctx, app, vec![Event::PointerMoved(from)]);
        frame(ctx, app, vec![button(from, true)]);
        frame(ctx, app, vec![Event::PointerMoved(to)]);
        frame(ctx, app, vec![button(to, false)]);
    }

    #[test]
    fn studies_render_in_portable_ui() {
        let ctx = Context::default();
        let mut app = App::new();
        for lab in studies::ALL {
            app.switch(Document::study(lab.preset(), None));
            frame(&ctx, &mut app, vec![]);
            assert_eq!(app.doc.setup, Some(lab.preset()));
        }
    }
    #[test]
    fn accelerator_stages_render_in_portable_ui() {
        let ctx = Context::default();
        let mut app = App::new();
        app.switch(Document::study(studies::line::workspace(), None));
        for stage in 0..studies::line::STAGES.len() {
            app.doc.setup.as_mut().unwrap().line.as_mut().unwrap().stage = stage;
            frame(&ctx, &mut app, vec![]);
            frame(&ctx, &mut app, vec![]);
            assert!(app.doc.setup.as_ref().unwrap().line.is_some());
        }
    }
    #[test]
    fn gui_edits_and_undo() {
        let ctx = Context::default();
        theme::apply(&ctx);
        let mut app = App::new();
        frame(&ctx, &mut app, vec![]);
        let initial = app.doc.bench.clone();
        let original = app.result.detected();
        gesture(&ctx, &mut app, pos2(425., 370.), pos2(425., 490.));
        assert_ne!(initial.elements[1].at, app.doc.bench.elements[1].at);
        assert_ne!(app.result.detected(), original);
        assert_eq!(app.past.len(), 1);
        app.history(false);
        frame(&ctx, &mut app, vec![]);
        assert_eq!(app.doc.bench, initial);
        assert_eq!(app.result.detected(), original);
        gesture(&ctx, &mut app, pos2(370., 229.), pos2(425., 210.));
        assert!(app.doc.bench.elements[1].angle.0.abs() < 0.05);
        gesture(&ctx, &mut app, pos2(38., 385.), pos2(38., 385.));
        assert!(app.tool.is_some());
        gesture(&ctx, &mut app, pos2(710., 210.), pos2(710., 210.));
        assert_eq!(app.doc.bench.elements.len(), 4);
        assert_eq!(app.doc.selected, Some(3));
        app.remove();
        assert_eq!(app.doc.bench.elements.len(), 3);
    }
    #[test]
    fn splitter_control_retraces_both_outputs() {
        let ctx = Context::default();
        theme::apply(&ctx);
        let mut app = App::new();
        app.switch(Document::preset(3));
        frame(&ctx, &mut app, vec![]);
        gesture(&ctx, &mut app, pos2(1141., 287.), pos2(1200., 287.));
        assert!(app.result.readings[3].watts > 1.4);
        assert!(app.result.readings[2].watts < 0.6);
        assert!((app.result.detected() - 2.).abs() < 1e-10);
    }
    #[test]
    fn inspector_does_not_mutate_presets_on_display() {
        let ctx = Context::default();
        theme::apply(&ctx);
        let mut app = App::new();
        for id in 0..LABS.len() {
            app.switch(Document::preset(id));
            for part in 0..app.doc.bench.elements.len() {
                app.doc.selected = Some(part);
                frame(&ctx, &mut app, vec![]);
                assert_eq!(app.doc.original, app.doc.bench);
                assert!(app.issue.is_none());
            }
        }
    }
}
