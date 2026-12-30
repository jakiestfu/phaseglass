# Contributing to Phaseglass

A good experiment asks a question you can answer by changing one thing. Tell us what to change, what you expect to see and where the approximation breaks down.

## Your first experiment in 15 minutes

Start with a [source build](README.md#build-from-source). The first Rust build can take a few minutes. This example adds a launchable study file using the existing double-pass Michelson model. It works on both frontends.

### 1. Predict the result

How far must one mirror move to turn a bright central fringe dark? Light travels the extra distance twice. At a wavelength of 600 nm, moving one mirror 150 nm adds half a wavelength to the optical path.

### 2. Make a setup

Create `experiments/studies/quarter-wave.ron` with the following contents.

```ron
(
    study: "michelson",
    values: [0.0, 0.0, 600.0, 1.0],
    mode: 0,
)
```

The [catalog](crates/studies/src/catalog.rs) defines the order and units for each study. Here they are mirror travel in nm, arm mismatch in mm, wavelength in nm and coherence. Mode zero selects intensity.

```sh
cargo run --release --locked -- experiments/studies/quarter-wave.ron
```

Move **Mirror travel** from 0 to 150 nm and then to 300 nm. The center should go from bright to dark and back to bright. Try lowering coherence and watch the contrast decrease.

### 3. Check and share

```sh
cargo test --release --locked --test study_examples
```

This reads every study file, renders it, checks for finite pixels and round-trips the setup. Include your question and the expected result in the pull request. A preset can be opened directly without adding another catalog entry.

## Adding a model

- Put the calculation in a Rust module under [studies](crates/studies/src) or a dedicated solver crate. Use named units at the boundary. Add a test against an analytic limit, a conservation law or reference data.
- For a guided study, register a stable key, controls, views, prompt and model limits in [catalog.rs](crates/studies/src/catalog.rs). For a live simulation, register the model and validate its configuration in [worlds](crates/studies/src/worlds/mod.rs).
- Add a principle and reading in [PhysicsGuide.swift](macos/PhysicsGuide.swift). Start with something the reader can see. Give them a short test with a parameter they can actually change. Check the units and slider limits against the preset. Live keys use the `world:` prefix. The catalog drives search and [app links](src/links.rs). Keep published keys and control order stable so old setups still open.
- On a Mac with Metal, refresh [catalog previews](docs/site.md#catalog-previews) with `scripts/render-hero.py --previews-only`. Include the new WebP and inspect the generated page. Update documented counts for new catalog entries.
- For UI changes, include a screenshot or a short reproduction sequence. Check Luminous and Technical, a narrow window and presentation mode. Report any platform checks you could not run.

## Visual regressions

```sh
cargo test --release --locked -p studies --test visual
```

The [visual test](crates/studies/tests/visual.rs) renders 16 representative scenes in both modes. It uses fixed settings and four steps for live scenes. It averages each 4 × 4 block after tone mapping, producing 240 × 120 RGB images. A mean absolute channel change over 0.25 on a 0–255 scale or more than 0.1% of pixels changing by over 12 in any channel fails the test.

Inspect `expected.png`, `actual.png` and the 4× amplified `difference.png` in `target/visual/<case>/`. GitHub Actions attaches failures to the run. These CPU checks cover rendered physics scenes. Use the [native previews](README.md#check-performance-on-mac) to check SwiftUI layout and Metal output.

For an intentional change, review the difference first. Then regenerate locally and inspect the changed files before committing.

```sh
UPDATE_VISUALS=1 cargo test --release --locked -p studies --test visual
git status --short crates/studies/tests/visual
cargo test --release --locked -p studies --test visual
```

## Before opening a pull request

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --release --locked
cargo test --release --locked --example homepage
```

On Mac, `cargo run --locked -- --previews --features` exercises catalog links, guide coverage, the palette and measurement tools. For rendering changes run `SUITE=featured scripts/benchmark-fps.sh` and include the hardware, viewport and timings. See the [performance guide](docs/performance.md) for full-screen and interaction benchmarks.
