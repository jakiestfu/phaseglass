//! Portable render regressions. No window, clock, hardware GPU or network.
use std::{fs, io::BufReader, path::Path};
use studies::{HEIGHT, WIDTH, worlds};

const W: usize = WIDTH / 4;
const H: usize = HEIGHT / 4;

fn render(name: &str, technical: bool) -> Vec<u8> {
    let image = if let Some(key) = name.strip_prefix("live-") {
        let config = worlds::catalog()
            .into_iter()
            .find(|l| l.preset.key == key)
            .unwrap()
            .preset;
        worlds::Session::default()
            .frame(worlds::Request {
                config,
                reset: true,
                steps: 4,
                rewind: 0,
                detail: 1,
                strokes: vec![],
                technical,
            })
            .unwrap()
            .1
    } else {
        let setup = if name == "accelerator" {
            studies::line::workspace()
        } else {
            studies::ALL
                .iter()
                .find(|s| s.key == name)
                .unwrap()
                .preset()
        };
        setup.frame_style(technical).unwrap().image
    };
    // Average after tonemapping so fine lines, antialiasing and bloom all contribute.
    let mut rgb = vec![0u16; W * H * 3];
    for (i, pixel) in image.display(!technical).chunks_exact(4).enumerate() {
        let p = 3 * (i / WIDTH / 4 * W + i % WIDTH / 4);
        for c in 0..3 {
            rgb[p + c] += u16::from(pixel[c]);
        }
    }
    rgb.into_iter().map(|n| ((n + 8) / 16) as u8).collect()
}

fn save(path: &Path, rgb: &[u8]) {
    let mut encoder = png::Encoder::new(fs::File::create(path).unwrap(), W as u32, H as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(rgb)
        .unwrap();
}

fn load(path: &Path) -> Vec<u8> {
    let mut reader = png::Decoder::new(BufReader::new(fs::File::open(path).unwrap()))
        .read_info()
        .unwrap();
    let mut rgb = vec![0; W * H * 3];
    let info = reader.next_frame(&mut rgb).unwrap();
    assert_eq!(
        (info.width, info.height, info.color_type, info.bit_depth),
        (
            W as u32,
            H as u32,
            png::ColorType::Rgb,
            png::BitDepth::Eight
        )
    );
    rgb
}

fn difference(expected: &[u8], actual: &[u8]) -> Option<Vec<u8>> {
    let diff: Vec<u8> = expected
        .iter()
        .zip(actual)
        .map(|(a, b)| a.abs_diff(*b))
        .collect();
    let total: usize = diff.iter().map(|v| *v as usize).sum();
    let changed = diff
        .chunks_exact(3)
        .filter(|p| p.iter().any(|v| *v > 12))
        .count();
    // Tolerate minor platform math differences, catch both global shifts and localized omissions.
    (total * 4 > diff.len() || changed * 1000 > W * H)
        .then(|| diff.into_iter().map(|d| d.saturating_mul(4)).collect())
}

#[test]
fn comparison_tolerates_rounding_but_detects_missing_details() {
    let expected = vec![20; W * H * 3];
    let mut actual = expected.clone();
    actual[0] += 1;
    assert!(difference(&expected, &actual).is_none());
    actual[..3 * 40].fill(0);
    assert!(difference(&expected, &actual).is_some());
}

#[test]
fn reference_frames() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let update = std::env::var("UPDATE_VISUALS").as_deref() == Ok("1");
    assert!(
        !update || std::env::var_os("CI").is_none(),
        "Never rewrite baselines in CI"
    );
    let mut failures = vec![];
    for name in [
        "waist",
        "michelson",
        "accelerator",
        "sase",
        "paint",
        "charges",
        "wake",
        "mri",
        "zeeman",
        "blackhole",
        "live-studio",
        "live-astro-roche",
        "live-wave-vortex",
        "live-gr-kerr",
        "live-qm-slits",
        "live-mhd-jet",
    ] {
        for technical in [false, true] {
            let label = format!(
                "{name}-{}",
                if technical { "technical" } else { "luminous" }
            );
            let path = root.join("tests/visual").join(format!("{label}.png"));
            let actual = render(name, technical);
            assert!(actual.iter().any(|v| *v > 40), "{label} is blank");
            if update {
                save(&path, &actual);
                continue;
            }
            let expected = load(&path);
            if let Some(diff) = difference(&expected, &actual) {
                let dir = root.join("../../target/visual").join(&label);
                fs::create_dir_all(&dir).unwrap();
                save(&dir.join("expected.png"), &expected);
                save(&dir.join("actual.png"), &actual);
                save(&dir.join("difference.png"), &diff);
                failures.push(label);
            }
        }
    }
    assert!(
        failures.is_empty(),
        "Inspect target/visual for {failures:?}"
    );
}
