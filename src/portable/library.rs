use super::{Document, LABS};
use eframe::egui::*;

#[derive(Clone, Copy, PartialEq)]
enum Target {
    Bench(usize),
    Accelerator,
    Study(usize),
}

struct Entry {
    title: &'static str,
    group: &'static str,
    hint: &'static str,
    target: Target,
    name: String,
    terms: String,
}

fn normalize(value: &str) -> String {
    value
        .to_lowercase()
        .replace(['’', '\''], "")
        .replace('₂', "2")
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

impl Entry {
    fn new(
        title: &'static str,
        group: &'static str,
        hint: &'static str,
        target: Target,
        fields: &str,
    ) -> Self {
        let name = normalize(title);
        let terms = normalize(&format!("{title} {group} {hint} {fields}"));
        Self {
            title,
            group,
            hint,
            target,
            name,
            terms,
        }
    }

    fn rank(&self, query: &str) -> Option<u8> {
        if self.name == query {
            return Some(0);
        }
        if self.name.starts_with(query) {
            return Some(1);
        }
        let mut rank = 2;
        for word in query.split_whitespace() {
            let hit = |s: &str| {
                if word.chars().count() <= 2 {
                    s.split_whitespace().any(|w| w.starts_with(word))
                } else {
                    s.contains(word)
                }
            };
            if !hit(&self.terms) {
                return None;
            }
            if !hit(&self.name) {
                rank = 3;
            }
        }
        Some(rank)
    }

    fn current(&self, doc: &Document) -> bool {
        match self.target {
            Target::Bench(i) => doc.lab == Some(i),
            Target::Accelerator => doc.setup.as_ref().is_some_and(|s| s.line.is_some()),
            Target::Study(i) => doc
                .setup
                .as_ref()
                .is_some_and(|s| s.study == studies::ALL[i].key),
        }
    }

    fn open(&self, doc: &Document) -> Document {
        match self.target {
            Target::Bench(i) => Document::preset(i),
            Target::Accelerator => Document::study(studies::line::workspace(), None),
            Target::Study(i) => {
                let lab = &studies::ALL[i];
                let mut setup = lab.preset();
                if studies::line::independent(lab.key).is_some() {
                    setup.line = doc.setup.as_ref().and_then(|s| s.line.clone());
                }
                Document::study(setup, None)
            }
        }
    }
}

#[derive(Default)]
pub(super) struct Library {
    pub visible: bool,
    focus: bool,
    query: String,
    entries: Vec<Entry>,
}

impl Library {
    pub fn show(&mut self) {
        self.visible = true;
        self.focus = true;
        self.query.clear();
        if !self.entries.is_empty() {
            return;
        }
        for (i, lab) in LABS.iter().enumerate() {
            self.entries.push(Entry::new(
                lab.name,
                "Optical benches",
                lab.hint,
                Target::Bench(i),
                lab.group,
            ));
        }
        self.entries.push(Entry::new(
            "Accelerator",
            "Particle beams",
            "RF linac, compressor and FEL",
            Target::Accelerator,
            "",
        ));
        for (i, lab) in studies::ALL.iter().enumerate() {
            let mut fields = lab.modes.join(" ");
            for c in lab.controls {
                fields.push(' ');
                fields.push_str(c.name);
            }
            if lab.group == "Free-electron lasers" {
                fields.push_str(" FEL");
            }
            self.entries.push(Entry::new(
                lab.name,
                lab.group,
                lab.hint,
                Target::Study(i),
                &fields,
            ));
        }
    }

    fn results(&self) -> Vec<&Entry> {
        let query = normalize(&self.query);
        let mut hits: Vec<_> = self
            .entries
            .iter()
            .filter_map(|e| Some((e.rank(&query)?, e)))
            .collect();
        hits.sort_by_key(|r| r.0);
        hits.into_iter().map(|(_, e)| e).collect()
    }

    pub fn draw(&mut self, ctx: &Context, doc: &Document) -> Option<Document> {
        let mut next = None;
        let mut close = false;
        let modal = Modal::new(Id::new("experiment-library")).show(ctx, |ui| {
            ui.set_width(476.);
            ui.horizontal(|ui| {
                ui.heading("Experiments");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    close = ui.button("Close").clicked();
                    if ui.button("Empty bench").clicked() {
                        next = Some(Document::new(Default::default(), None, None));
                    }
                });
            });
            ui.add_space(6.);
            let field = ui.add(
                TextEdit::singleline(&mut self.query)
                    .desired_width(f32::INFINITY)
                    .hint_text("Search by name, topic, control or mode"),
            );
            let first = std::mem::take(&mut self.focus);
            if first {
                field.request_focus();
            }
            let submit = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let rows = self.results();
            let searching = !self.query.trim().is_empty();
            if searching {
                ui.weak(if rows.len() == 1 {
                    "1 result".to_owned()
                } else {
                    format!("{} results", rows.len())
                });
            } else if submit {
                field.request_focus();
            }
            let mut scroll = ScrollArea::vertical()
                .max_height(360.)
                .auto_shrink([false, false]);
            if first || field.changed() {
                scroll = scroll.vertical_scroll_offset(0.);
            }
            scroll.show(ui, |ui| {
                if rows.is_empty() {
                    ui.label("No matches. Try a broader search.");
                    if submit {
                        field.request_focus();
                    }
                }
                let mut group = "";
                for (i, row) in rows.iter().enumerate() {
                    if !searching && group != row.group {
                        group = row.group;
                        ui.add_space(6.);
                        ui.strong(group);
                    }
                    let selected = row.current(doc);
                    let label = if searching {
                        format!("{}   ·   {}", row.title, row.group)
                    } else {
                        row.title.to_owned()
                    };
                    let clicked = ui
                        .add_sized(
                            [ui.available_width(), 24.],
                            Button::selectable(selected, label),
                        )
                        .on_hover_text(row.hint)
                        .clicked();
                    if clicked || (i == 0 && submit && searching) {
                        if !selected {
                            next = Some(row.open(doc));
                        }
                        close = true;
                    }
                }
            });
        });
        if next.is_some() || close || modal.should_close() {
            self.visible = false;
        }
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_is_complete_and_ranked() {
        let mut library = Library::default();
        library.show();
        library.show();
        assert_eq!(library.results().len(), LABS.len() + studies::ALL.len() + 1);
        for (query, name) in [
            ("newtons prism", "Newton’s prism"),
            ("zeeman atomic", "Zeeman effect"),
            ("accelerator", "Accelerator"),
        ] {
            library.query = query.to_owned();
            assert_eq!(library.results()[0].title, name);
        }
        library.query = "spectrometer".into();
        assert!(library.results().len() >= 22);
    }
}
