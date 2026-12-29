//! The website and the Mac app share a closed set of experiment URLs.
//! A link can select a catalog entry, never a file, command or user-supplied setup.
use crate::labs::LABS;
use std::collections::BTreeMap;

pub fn slug(key: &str) -> String {
    key.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join("-")
        .to_ascii_lowercase()
}

pub fn url(kind: &str, key: &str) -> String {
    format!("phaseglass://open/{kind}/{}", slug(key))
}

#[derive(serde::Serialize)]
pub struct Destination {
    pub id: String,
    pub stage: Option<usize>,
}

pub fn destinations() -> BTreeMap<String, Destination> {
    let mut links = BTreeMap::new();
    let mut add = |kind: &str, key: &str, id, stage| {
        let link = url(kind, key);
        assert!(links.insert(link, Destination { id, stage }).is_none());
    };
    for bench in &LABS {
        add("bench", bench.name, format!("bench-{}", bench.name), None);
    }
    for study in studies::ALL {
        add("study", study.key, study.key.to_owned(), None);
    }
    for lab in studies::worlds::catalog() {
        let key = &lab.preset.key;
        add("simulation", key, format!("world:{key}"), None);
    }
    for (i, stage) in studies::line::STAGES.iter().enumerate() {
        add("stage", stage.name, "accelerator".to_owned(), Some(i));
    }
    links
}
