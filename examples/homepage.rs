//! Build the local download page or GitHub Pages site from the same registries as the Mac lab.
#[path = "../src/labs.rs"]
mod labs;
#[path = "../src/links.rs"]
mod links;

#[path = "homepage/guides.rs"]
mod guides;

const BASE: &str = "https://jakiestfu.github.io/phaseglass/";
const DOWNLOAD: &str =
    "https://github.com/jakiestfu/phaseglass/releases/latest/download/Phaseglass.zip";

use serde_json::json;
use std::{
    fs,
    path::Path,
    process::{Command, Stdio},
};

fn catalog(keys_only: bool) -> serde_json::Value {
    let mut simulations = Vec::new();
    for lab in studies::worlds::catalog() {
        simulations.push(json!({
            "name": lab.name, "group": lab.group, "key": lab.preset.key,
            "hint": lab.hint, "model": lab.model, "controls": lab.controls,
            "tools": lab.tools, "modes": lab.modes, "elements": lab.kinds
        }));
    }
    let mut guided = Vec::new();
    for study in studies::ALL {
        if keys_only {
            guided.push(json!({"key": study.key}));
            continue;
        }
        let frame = study.preset().frame().expect(study.name);
        let mut item = json!(study);
        item["outputs"] = json!(
            frame
                .outputs
                .iter()
                .map(|(name, _)| name)
                .collect::<Vec<_>>()
        );
        guided.push(item);
    }
    if keys_only {
        return json!({"simulations": simulations, "studies": guided});
    }
    let mut benches = Vec::new();
    for lab in &labs::LABS {
        let bench = optics::Bench::read(lab.data).expect(lab.name);
        let elements: Vec<_> = bench.elements.iter().map(|e| e.part.name()).collect();
        benches.push(json!({
            "name": lab.name, "group": lab.group, "hint": lab.hint, "elements": elements
        }));
    }
    let linked: Vec<_> = studies::line::OUTPUTS
        .iter()
        .map(|(key, _)| studies::ALL.iter().find(|s| s.key == *key).expect(key).name)
        .collect();
    let beam = studies::line::workspace().frame().expect("accelerator");
    let measurements: Vec<_> = beam.outputs.iter().map(|(name, _)| *name).collect();
    let mut data = json!({
        "simulations": simulations, "studies": guided, "benches": benches,
        "stages": studies::line::STAGES, "linked": linked, "measurements": measurements,
        "materials": optics::GLASSES.iter().map(|g| &g.name).collect::<Vec<_>>()
    });
    let mut routes = links::destinations();
    let mut names = std::collections::HashSet::new();
    for (group, kind) in PREVIEWS {
        for item in data[group].as_array_mut().unwrap() {
            let key = item["key"]
                .as_str()
                .unwrap_or_else(|| item["name"].as_str().unwrap());
            let slug = links::slug(key);
            let filename = format!("{kind}-{slug}.webp");
            assert!(
                !slug.is_empty() && names.insert(filename.clone()),
                "Ambiguous preview for {key}"
            );
            let link = links::url(kind, key);
            assert!(routes.remove(&link).is_some(), "Unknown app link: {link}");
            item["appURL"] = json!(link);
            item["preview"] = json!(filename);
        }
    }
    assert!(routes.is_empty(), "Missing website entries for app links");
    data
}

// Shared IDs for the native exporter and the website, including the two
// different experiments named "nebula". Benches and stages have names only.
const PREVIEWS: [(&str, &str); 4] = [
    ("simulations", "simulation"),
    ("studies", "study"),
    ("benches", "bench"),
    ("stages", "stage"),
];

fn attach_previews(data: &mut serde_json::Value, pages: bool) {
    let source = Path::new("site/media/previews");
    let destination = Path::new("target/pages/previews");
    if pages {
        fs::create_dir_all(destination).unwrap();
    } else if PREVIEWS.iter().any(|&(group, _)| {
        data[group]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| !source.join(item["preview"].as_str().unwrap()).is_file())
    }) {
        assert!(
            Command::new("scripts/render-hero.py")
                .arg("--previews-only")
                .status()
                .unwrap()
                .success(),
            "Preview generation failed"
        );
    }
    for (group, _) in PREVIEWS {
        for item in data[group].as_array_mut().unwrap() {
            let filename = item["preview"].as_str().unwrap();
            let file = source.join(filename);
            let bytes = fs::read(&file).unwrap_or_default();
            assert!(
                bytes.len() >= 30
                    && bytes.starts_with(b"RIFF")
                    && &bytes[8..12] == b"WEBP"
                    && u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize
                        == bytes.len() - 8,
                "Missing or invalid {filename}. Run scripts/render-hero.py --previews-only and commit site/media/previews"
            );
            item["preview"] = if pages {
                fs::write(destination.join(filename), bytes).unwrap();
                json!(format!("previews/{filename}"))
            } else {
                json!(image(&file))
            };
        }
    }
}

fn encode_file(path: &Path) -> String {
    base64(
        &Command::new("base64")
            .stdin(fs::File::open(path).unwrap())
            .output()
            .unwrap(),
    )
}

fn poster(movie: &Path) -> String {
    let mut frame = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(movie)
        .args([
            "-frames:v",
            "1",
            "-vf",
            "scale=1440:-1",
            "-q:v",
            "2",
            "-f",
            "image2pipe",
            "-vcodec",
            "mjpeg",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let jpeg = Command::new("base64")
        .stdin(frame.stdout.take().unwrap())
        .output()
        .unwrap();
    assert!(frame.wait().unwrap().success() && !jpeg.stdout.is_empty());
    format!("data:image/jpeg;base64,{}", base64(&jpeg))
}

fn base64(encoded: &std::process::Output) -> String {
    assert!(encoded.status.success());
    std::str::from_utf8(&encoded.stdout)
        .unwrap()
        .lines()
        .collect()
}

fn published_image(path: &Path) -> String {
    let name = path.file_name().unwrap().to_str().unwrap();
    let output = Path::new("target/pages");
    if path.starts_with("docs") {
        let webp = path.with_extension("webp");
        let webp = webp.file_name().unwrap().to_str().unwrap();
        if Command::new("cwebp")
            .args(["-quiet", "-q", "94", "-sharp_yuv"])
            .arg(path)
            .arg("-o")
            .arg(output.join(webp))
            .status()
            .is_ok_and(|s| s.success())
        {
            return webp.into();
        }
    }
    fs::copy(path, output.join(name)).unwrap();
    name.into()
}

fn image(path: &Path) -> String {
    // Optionally compress the documentation screenshots without changing the source PNGs.
    let mut mime = path.extension().unwrap().to_str().unwrap();
    let mut encode = Command::new("base64");
    let encoded = if path.starts_with("docs")
        && let Ok(mut webp) = Command::new("cwebp")
            .args(["-quiet", "-q", "94", "-sharp_yuv"])
            .arg(path)
            .args(["-o", "-"])
            .stdout(Stdio::piped())
            .spawn()
    {
        mime = "webp";
        let result = encode.stdin(webp.stdout.take().unwrap()).output().unwrap();
        assert!(
            webp.wait().unwrap().success(),
            "Failed to compress {}",
            path.display()
        );
        result
    } else {
        encode
            .stdin(fs::File::open(path).unwrap())
            .output()
            .unwrap()
    };
    format!("data:image/{mime};base64,{}", base64(&encoded))
}

// Preserve simulation-first lookup for old recipes. Some studies and
// simulations share a key, so the player needs the resolved catalog too.
fn reel_item(data: &serde_json::Value, shot: &serde_json::Value) -> (&'static str, usize) {
    let key = shot["key"].as_str().expect("Missing shot key");
    let groups: &[&'static str] = match shot["kind"].as_str() {
        Some("study") => &["studies"],
        Some("simulation") => &["simulations"],
        None => &["simulations", "studies"],
        Some(kind) => panic!("Unknown kind {kind} for {key}"),
    };
    for group in groups {
        if let Some(index) = data[group]
            .as_array()
            .unwrap()
            .iter()
            .position(|item| item["key"] == key)
        {
            return (group, index);
        }
    }
    panic!("Unknown shot {key}");
}

#[test]
fn app_links_only_select_known_destinations() {
    let links = links::destinations();
    assert_eq!(links["phaseglass://open/study/nebula"].id, "nebula");
    assert_eq!(
        links["phaseglass://open/simulation/nebula"].id,
        "world:nebula"
    );
    assert_eq!(
        links["phaseglass://open/bench/newton-s-prism"].id,
        "bench-Newton’s prism"
    );
    let stage = links["phaseglass://open/stage/rf-linac"].stage.unwrap();
    assert_eq!(studies::line::STAGES[stage].name, "RF linac");
    assert!(!links.contains_key("phaseglass://open/study/nebula?file=example.ron"));
}

#[test]
fn reel_resolves_shared_keys() {
    let data = json!({"studies":[{"key":"nebula"}], "simulations":[{"key":"nebula"}]});
    assert_eq!(
        reel_item(&data, &json!({"key":"nebula"})),
        ("simulations", 0)
    );
    assert_eq!(
        reel_item(&data, &json!({"key":"nebula","kind":"study"})),
        ("studies", 0)
    );
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    // Selecting an FPS suite needs IDs only. Don't run every solver before timing.
    let mut data = catalog(args == ["--featured"]);
    let pages = args == ["--pages"];
    let config = match args.as_slice() {
        [flag] if pages || flag == "--featured" => Path::new("site/hero.json"),
        [] => Path::new("site/hero.json"),
        [flag] if flag == "--catalog" => {
            println!("{data}");
            return;
        }
        [flag, config] if flag == "--reel" => Path::new(config),
        _ => panic!("Usage: homepage [--pages | --catalog | --featured | --reel CONFIG]"),
    };
    let recipe = fs::read(config).expect("Cannot read hero configuration");
    let reel: serde_json::Value = serde_json::from_slice(&recipe).unwrap();
    let shots: Vec<_> = reel["shots"]
        .as_array()
        .expect("Missing shots")
        .iter()
        .map(|shot| reel_item(&data, shot))
        .collect();
    assert!(!shots.is_empty(), "Empty reel");
    if args == ["--featured"] {
        let scenes: Vec<_> = shots
            .iter()
            .map(|&(group, index)| {
                let key = data[group][index]["key"].as_str().unwrap();
                if group == "studies" {
                    format!("study-{key}")
                } else {
                    key.to_owned()
                }
            })
            .collect();
        println!("{}", scenes.join(","));
        return;
    }
    data["reel"] = json!(shots);

    // The movie is generated locally. Only reuse it with its original shot list and settings.
    let movie = Path::new("site/hero.mp4");
    if pages {
        let check = Command::new("shasum")
            .args(["-a", "256", "-c", "site/media/SHA256SUMS"])
            .status()
            .unwrap();
        assert!(
            check.success(),
            "Refresh Pages media with scripts/render-hero.py --publish"
        );
    } else if !movie.is_file() || fs::read("target/hero-config.json").ok().as_ref() != Some(&recipe)
    {
        let status = Command::new("scripts/render-hero.py")
            .arg("--movie-only")
            .arg(config)
            .status()
            .expect("Could not start the native hero render");
        assert!(status.success(), "Could not render the homepage movie");
    }

    attach_previews(&mut data, pages);
    let count: usize = ["simulations", "studies", "benches"]
        .iter()
        .map(|k| data[k].as_array().unwrap().len())
        .sum();
    let architecture = match std::env::consts::ARCH {
        "aarch64" => "Apple silicon",
        "x86_64" => "Intel",
        _ => panic!("Unsupported Mac architecture"),
    };
    let description = include_str!("../assets/description.txt")
        .lines()
        .collect::<Vec<_>>()
        .join(" ");
    let index = if pages {
        guides::publish(&mut data, architecture)
    } else {
        String::new()
    };
    let summary = format!(
        "Explore {count} physics experiments in Phaseglass, a free, open-source Mac app. Study light, black holes, quantum effects and particle beams with hands-on guides."
    );
    let schema = json!({
        "@context":"https://schema.org", "@type":"SoftwareApplication",
        "name":"Phaseglass", "applicationCategory":"EducationalApplication",
        "operatingSystem":"macOS 26 or later", "url":BASE, "description":description,
        "downloadUrl":DOWNLOAD,"image":format!("{BASE}og.jpg"),
        "license":"https://github.com/jakiestfu/phaseglass/blob/main/LICENSE",
        "offers":{"@type":"Offer","price":0,"priceCurrency":"USD"}
    });
    let mut page = fs::read_to_string("site/page.html.in")
        .unwrap()
        .replace("{{base}}", BASE)
        .replace("{{summary}}", &summary)
        .replace("{{schema}}", &schema.to_string().replace('<', "\\u003c"))
        .replace("{{index}}", &index)
        .replace(
            "{{icon-src}}",
            if pages { r#"src="AppIcon.png""# } else { "" },
        )
        .replace("{{description}}", &description)
        .replace("{{architecture}}", architecture)
        .replace("{{version}}", env!("CARGO_PKG_VERSION"))
        .replace("{{total}}", &count.to_string());
    // Keep the offline build self-contained and let Pages cache artwork independently.
    while let Some(start) = page.find("{{image ") {
        let end = start + page[start..].find("}}").unwrap();
        let path = Path::new(&page[start + 8..end]);
        let url = if pages {
            published_image(path)
        } else {
            image(path)
        };
        page.replace_range(start..end + 2, &url);
    }
    page = page.replace("{{catalog}}", &data.to_string().replace('<', "\\u003c"));
    let output = if pages {
        fs::create_dir_all("target/pages").unwrap();
        fs::copy("site/media/hero.mp4", "target/pages/hero.mp4").unwrap();
        // Crawlers fetch share cards independently of the page's inline artwork.
        for file in ["og.jpg", "og-square.jpg", "social.jpg"] {
            fs::copy(
                Path::new("site/social").join(file),
                Path::new("target/pages").join(file),
            )
            .unwrap();
        }
        page = page
            .replace("{{download}}", DOWNLOAD)
            .replace(
                "{{poster}}",
                &published_image(Path::new("site/media/hero.jpg")),
            )
            .replace("{{movie}}", "");
        "target/pages/index.html"
    } else {
        page = page
            .replace("{{download}}", "Phaseglass.zip")
            .replace("{{poster}}", &poster(movie))
            .replace("{{movie}}", &encode_file(movie));
        "site/index.html"
    };
    assert!(!page.contains("{{"), "Unfilled page template");
    fs::write(output, page).unwrap();
    println!("Built {output} with {count} experiments");
}
