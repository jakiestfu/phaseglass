//! Build the local download page or GitHub Pages site from the same registries as the Mac lab.
#[path = "../src/labs.rs"]
mod labs;

use serde_json::json;
use std::{
    fs,
    path::Path,
    process::{Command, Stdio},
};

fn catalog() -> serde_json::Value {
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
    json!({
        "simulations": simulations, "studies": guided, "benches": benches,
        "stages": studies::line::STAGES, "linked": linked, "measurements": measurements,
        "materials": optics::GLASSES.iter().map(|g| &g.name).collect::<Vec<_>>()
    })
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

fn main() {
    let mut data = catalog();
    let args: Vec<_> = std::env::args().skip(1).collect();
    let pages = args == ["--pages"];
    let config = match args.as_slice() {
        [_] if pages => Path::new("site/hero.json"),
        [] => Path::new("site/hero.json"),
        [flag] if flag == "--catalog" => {
            println!("{data}");
            return;
        }
        [flag, config] if flag == "--reel" => Path::new(config),
        _ => panic!("Usage: homepage [--pages | --catalog | --reel CONFIG]"),
    };
    let recipe = fs::read(config).expect("Cannot read hero configuration");
    let reel: serde_json::Value = serde_json::from_slice(&recipe).unwrap();
    let mut keys = Vec::new();
    for shot in reel["shots"].as_array().expect("Missing shots") {
        let key = shot["key"].as_str().expect("Missing shot key");
        assert!(
            ["simulations", "studies"].iter().any(|group| {
                data[group]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|item| item["key"] == key)
            }),
            "Unknown shot {key}"
        );
        keys.push(key);
    }
    assert!(!keys.is_empty(), "Empty reel");
    data["reel"] = json!(keys);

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

    let count: usize = ["simulations", "studies", "benches"]
        .iter()
        .map(|k| data[k].as_array().unwrap().len())
        .sum();
    let architecture = match std::env::consts::ARCH {
        "aarch64" => "Apple silicon",
        "x86_64" => "Intel",
        _ => panic!("Unsupported Mac architecture"),
    };
    let description = format!(
        "Explore {count} physics experiments on your Mac, from a double slit to the photon rings of a spinning black hole. Download Phaseglass for free."
    );
    let mut page = fs::read_to_string("site/page.html.in")
        .unwrap()
        .replace("{{base}}", "https://jakiestfu.github.io/phaseglass/")
        .replace("{{title}}", "Phaseglass — A real-time physics lab for Mac")
        .replace("{{description}}", &description)
        .replace("{{architecture}}", architecture)
        .replace("{{version}}", env!("CARGO_PKG_VERSION"))
        .replace("{{total}}", &count.to_string());
    // Inline the artwork so the page works directly from disk.
    while let Some(start) = page.find("{{image ") {
        let end = start + page[start..].find("}}").unwrap();
        let url = image(Path::new(&page[start + 8..end]));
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
            .replace(
                "{{download}}",
                "https://github.com/jakiestfu/phaseglass/releases/latest/download/Phaseglass.zip",
            )
            .replace("{{poster}}", &image(Path::new("site/media/hero.jpg")))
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
