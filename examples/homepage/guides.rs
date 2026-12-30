//! Build readable, independently addressable guides from the Mac catalog.
use super::{BASE, DOWNLOAD, PREVIEWS};
use serde_json::{Value, json};
use std::{fmt::Write, fs, path::Path, process::Command};

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn text(value: &Value) -> &str {
    value.as_str().expect("Missing guide text")
}

fn guides() -> Value {
    let bin = "target/export-guides";
    assert!(
        Command::new("swiftc")
            .args([
                "-parse-as-library",
                "-DPHASEGLASS_WEB",
                "macos/PhysicsGuide.swift",
                "-o",
                bin
            ])
            .status()
            .expect("Swift is required to publish the Mac physics guides")
            .success()
    );
    let output = Command::new(bin).output().unwrap();
    assert!(output.status.success());
    serde_json::from_slice(&output.stdout).unwrap()
}

fn guide_key(kind: &str, entry: &Value, index: usize) -> String {
    match kind {
        "simulation" => format!("world:{}", text(&entry["key"])),
        "study" => text(&entry["key"]).to_owned(),
        "bench" => format!("bench-{}", text(&entry["name"])),
        "stage" if index == 5 => "accelerator".into(),
        "stage" => format!("stage{index}"),
        _ => unreachable!(),
    }
}

fn details(item: &Value) -> String {
    let mut html = String::new();
    if let Some(controls) = item["controls"].as_array().filter(|v| !v.is_empty()) {
        html.push_str("<h2>Adjustable parameters</h2><table><thead><tr><th scope=col>Parameter</th><th scope=col>Default</th><th scope=col>Range</th></tr></thead><tbody>");
        for c in controls {
            let unit = c["unit"]
                .as_str()
                .filter(|u| !u.is_empty())
                .map(|u| format!(" ({})", escape(u)))
                .unwrap_or_default();
            write!(
                html,
                "<tr><th scope=row>{}{unit}</th><td>{}</td><td>{} to {}</td></tr>",
                escape(text(&c["name"])),
                c["value"].as_f64().unwrap(),
                c["min"].as_f64().unwrap(),
                c["max"].as_f64().unwrap()
            )
            .unwrap();
        }
        html.push_str("</tbody></table>");
    }
    for (key, label) in [
        ("outputs", "Measurements"),
        ("elements", "Elements"),
        ("modes", "Views"),
        ("tools", "Tools"),
        ("model", "Model and limits"),
    ] {
        let content = match &item[key] {
            Value::Array(values) => values.iter().map(text).collect::<Vec<_>>().join(" · "),
            Value::String(s) => s.clone(),
            _ => continue,
        };
        if !content.is_empty() {
            write!(html, "<h2>{label}</h2><p>{}</p>", escape(&content)).unwrap();
        }
    }
    html
}

fn related(item: &Value, entries: &[Value]) -> String {
    let mut peers = entries
        .iter()
        .filter(|p| p["page"] != item["page"])
        .collect::<Vec<_>>();
    peers.sort_by_key(|p| p["group"] != item["group"]);
    peers.iter().take(3).map(|p| format!(
        r#"<a href="../../../{}"><img src="../../../{}" width="960" height="480" loading="lazy" alt="">{}</a>"#,
        text(&p["page"]), text(&p["preview"]), escape(text(&p["name"]))
    )).collect()
}

fn page(item: &Value, guide: &Value, kind: &str, entries: &[Value], arch: &str) -> String {
    let name = text(&item["name"]);
    let topic = match (kind, item["group"].as_str()) {
        ("Accelerator stage", _) => "Particle beams",
        ("Optical bench", Some("Experiments")) => "Geometric and wave optics",
        (_, Some(group)) => group,
        _ => unreachable!(),
    };
    let title = format!("{name} — {kind} in {topic} | Phaseglass");
    let summary = format!("{name} in Phaseglass. {}", text(&item["hint"]));
    let url = format!("{BASE}{}", text(&item["page"]));
    let preview = text(&item["preview"]);
    let image = format!("{BASE}{preview}");
    let alt = if item["key"] == "gas-blank" {
        format!("{name} with two example jets")
    } else {
        format!("{name} in Phaseglass · {topic}")
    };
    let schema = json!({
        "@context":"https://schema.org", "@type":"LearningResource",
        "name":name, "url":url, "image":image, "description":summary, "inLanguage":"en",
        "learningResourceType":"Experiment guide", "about":topic,
        "isPartOf":{"@type":"WebSite","name":"Phaseglass","url":BASE},
        "citation":guide["reference"]
    });
    let exercise = guide["experiment"]
        .as_str()
        .filter(|s| *s != text(&item["hint"]))
        .map(|s| format!("<h2>Try it</h2><p>{}</p>", escape(s)))
        .unwrap_or_default();
    let html = include_str!("../../site/guide.html.in")
        .replace("{{title}}", &escape(&title))
        .replace("{{summary}}", &escape(&summary))
        .replace("{{name}}", &escape(name))
        .replace("{{topic}}", &escape(topic))
        .replace("{{kind}}", kind)
        .replace("{{hint}}", &escape(text(&item["hint"])))
        .replace("{{url}}", &url)
        .replace("{{image}}", &image)
        .replace("{{preview}}", preview)
        .replace("{{alt}}", &escape(&alt))
        .replace("{{schema}}", &schema.to_string().replace('<', "\\u003c"))
        .replace("{{route}}", text(&item["appURL"]))
        .replace("{{download}}", DOWNLOAD)
        .replace("{{architecture}}", arch)
        .replace("{{explanation}}", &escape(text(&guide["explanation"])))
        .replace("{{formula}}", &escape(text(&guide["formula"])))
        .replace("{{exercise}}", &exercise)
        .replace("{{reference}}", &escape(text(&guide["reference"])))
        .replace("{{reading}}", &escape(text(&guide["reading"])))
        .replace("{{details}}", &details(item))
        .replace("{{related}}", &related(item, entries));
    assert!(!html.contains("{{"), "Unfilled template for {name}");
    html
}

pub fn publish(data: &mut Value, arch: &str) -> String {
    let guides = guides();
    let out = Path::new("target/pages");
    let mut index = String::new();
    let mut sitemap = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:image="http://www.google.com/schemas/sitemap-image/1.1">
<url><loc>{BASE}</loc></url>
"#
    );
    let mut urls = std::collections::HashSet::new();
    for ((group, kind), (section, label)) in PREVIEWS.into_iter().zip([
        ("Simulations", "Simulation"),
        ("Guided studies", "Guided study"),
        ("Optical benches", "Optical bench"),
        ("Accelerator", "Accelerator stage"),
    ]) {
        let entries = data[group].as_array_mut().unwrap();
        for entry in entries.iter_mut() {
            let path = text(&entry["appURL"])
                .strip_prefix("phaseglass://open/")
                .unwrap();
            let route = format!("experiments/{path}/");
            assert!(urls.insert(route.clone()), "Duplicate guide at {route}");
            entry["page"] = json!(route);
        }
        write!(
            index,
            "<details{}><summary>{section}<span>{}</span></summary><div class=groups>",
            if group == "simulations" { " open" } else { "" },
            entries.len()
        )
        .unwrap();
        let mut family = None;
        for (i, item) in entries.iter().enumerate() {
            let key = guide_key(kind, item, i);
            let guide = guides
                .get(&key)
                .unwrap_or_else(|| panic!("Missing physics guide for {key}"));
            let path = text(&item["page"]);
            let dir = out.join(path);
            fs::create_dir_all(&dir).unwrap();
            fs::write(
                dir.join("index.html"),
                page(item, guide, label, entries, arch),
            )
            .unwrap();
            writeln!(sitemap,"<url><loc>{BASE}{path}</loc><image:image><image:loc>{BASE}{}</image:loc></image:image></url>",text(&item["preview"])).unwrap();
            let topic = item["group"].as_str().unwrap_or("Beamline stages");
            if family != Some(topic) {
                if family.is_some() {
                    index.push_str("</div>");
                }
                write!(index, "<div class=family><h3>{}</h3>", escape(topic)).unwrap();
                family = Some(topic);
            }
            writeln!(
                index,
                r#"<a class="entry" href="{path}">{}</a>"#,
                escape(text(&item["name"]))
            )
            .unwrap();
        }
        index.push_str("</div></div></details>");
    }
    sitemap.push_str("</urlset>\n");
    fs::write(out.join("sitemap.xml"), sitemap).unwrap();
    index
}

#[test]
fn escapes_markup_without_corrupting_formulas() {
    assert_eq!(
        escape("x < y & y > \"λ\""),
        "x &lt; y &amp; y &gt; &quot;λ&quot;"
    );
}
