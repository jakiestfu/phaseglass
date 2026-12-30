<p align="center">
  <img src="assets/AppIcon.png" width="108" alt="Phaseglass optical P">
</p>
<h1 align="center">Phaseglass</h1>
<p align="center">Phaseglass is a beautifully designed physics lab for exploring the universe at virtually every scale.</p>
<p align="center">
  <a href="https://github.com/jakiestfu/phaseglass/releases/latest/download/Phaseglass.zip"><strong>Download for Mac</strong></a>
  · <a href="https://jakiestfu.github.io/phaseglass/">Watch the reel</a>
  · <a href="#build-from-source">Build from source</a>
  · <a href="docs/performance.md">Benchmark guide</a>
  · <a href="CONTRIBUTING.md">Contribute</a>
</p>

![Newton’s prism on the native Mac optical bench, with the glass inspector and power spectrum](docs/newton.png)

**Apple silicon · macOS 26 or later.** Unzip the download and move Phaseglass to Applications. In v0.4.0 and later, choose **Phaseglass → Check for Updates…** or turn on automatic checks under **Update Settings**. Earlier versions require a manual download.

## Inside the lab

Explore **245 experiments across 12 topics** on Mac, from quantum physics to the motion of galaxies. Follow one idea across the lab. Search for `interference` to see how waves reinforce or cancel each other in light, sound and quantum systems.

| [Build an experiment](docs/studies.md#scene-tools) | [Connect experiments](docs/systems.md) |
| --- | --- |
| ![A hand-drawn heat source and its temperature profile](docs/paint.png) | ![Two models linked in the Systems editor](docs/systems.png) |
| Draw sources and boundaries directly on the canvas, then watch how the system evolves. | Feed one model’s output into another and follow the effects through the system. |
| **[Map the results](docs/studies.md#parameter-maps-and-projects)** | **[Compare different outcomes](docs/systems.md#record-a-variation)** |
| ![A map of results across two input parameters](docs/explore.png) | ![A recorded experiment and its timeline in Time Machine](docs/timeline.png) |
| Sweep two inputs across a range of values. Inspect any point on the map or export the data. | Revisit an earlier moment, take the experiment in a different direction and replay both versions side by side. |

<details>
<summary>Finding and navigating experiments</summary>

In the Mac app, press **⌘K** to find an experiment or run an action. Use **Lab → Physics Guide** for the equation, model limits and references. **Lab → Measure & Annotate** adds rulers, angles, notes and grid snapping. **⇧⌘C** copies a [shareable setup](docs/site.md#shared-setups). Time Machine is **⇧⌘K**.

On Mac, start on **Home** to try a featured experiment, open a file or return to a recent experiment. Press **⌘1** to go Home and **Resume** to return to the current workspace. Choose **Open in Phaseglass** in a [catalog preview](https://jakiestfu.github.io/phaseglass/#catalog) to launch that experiment in the installed app (0.2.2 or later).

Press **⌘F** on Mac or **Ctrl+F** on Windows and Linux to search by name, topic, control or viewing mode. Press **Return** to open the first match.

On Mac, **⌘L** switches between the lab and live simulations. In Simulations, **Space** pauses playback, **⇧⌘T** switches between Luminous and Technical, and **⇧⌘P** hides the interface. Press **Esc** to bring it back.

</details>

[Guided studies](docs/studies.md) · [Live simulations](docs/worlds.md) · [Experiment highlights](docs/flagships.md) · [Light & Matter](docs/light-matter.md) · [Model limits and roadmap](PLANS.md)

## Build from source

Install [stable Rust](https://rustup.rs/) (1.89 or newer). The native Mac app requires macOS 26 or newer and Xcode 26 or newer with its command line tools.

```sh
git clone https://github.com/jakiestfu/phaseglass.git
cd phaseglass
cargo run --release --locked
```

On Linux and Windows the same command launches the portable egui app, which includes 12 optical benches and 173 guided studies. The Mac app adds 60 live simulations, Systems, parameter maps and Time Machine. To try it on macOS, add `--features portable`.

## Check performance on Mac

Keep the benchmark window visible. Run the full catalog or focus on a few full-screen scenes.

```sh
scripts/benchmark-fps.sh
SUITE=featured scripts/benchmark-fps.sh
FULLSCREEN=1 PROFILE=1 SCENES=studio,gr-kerr,gr-flare SECONDS_PER_CASE=3 scripts/benchmark-fps.sh
```

The audit exits with an error if a sample averages below **60 FPS**, its 95th-percentile frame interval exceeds **20 ms**, or a scene takes over **200 ms** to open. See the [benchmark guide](docs/performance.md) for rendering modes, GPU timing and per-suite checks.

<details>
<summary>Build, test and publishing commands</summary>

The [download page and video](docs/site.md) also require Python 3, FFmpeg with libx264 and ffprobe, and `cwebp` (`brew install webp`) on a Mac with Metal.

| Task | Command |
| --- | --- |
| Compare [visual baselines](CONTRIBUTING.md#visual-regressions) | `cargo test --release --locked -p studies --test visual` |
| Run the workspace tests | `cargo test --workspace --locked` |
| Test the portable app | `cargo test --locked --features portable` |
| Check formatting and lint | `cargo fmt --all --check && cargo clippy --workspace --all-targets --locked -- -D warnings` |
| Replay a parameter scan | `cargo run --release --locked -- --replay experiments/compression.json > scan.csv` |
| Package the Mac app and [download page](docs/site.md) | `scripts/package-mac.sh` |
| Launch the packaged app | `open target/release/Phaseglass.app` |
| Build the offline download page | `cargo run --release --locked --example homepage` |
| Render the [homepage video](docs/site.md#homepage-video), previews and page | `scripts/render-hero.py` |
| Refresh [catalog previews](docs/site.md#catalog-previews) only | `scripts/render-hero.py --previews-only` |
| Build [GitHub Pages](docs/site.md#publishing) | `cargo run --release --locked --example homepage -- --pages` |
| Refresh the [app icons](assets/ICON.md) | `mkdir -p target/Phaseglass.iconset && xcrun swift scripts/icon.swift target/Phaseglass.iconset --refresh` |

</details>

<details>
<summary>Native previews and timings</summary>

Run `cargo run --locked -- --previews` with one of these options on Mac. Set `PHASEGLASS_PREVIEW_LIGHT=1` for light appearance.

| Option | Coverage |
| --- | --- |
| `--features` | Shared setups, guide coverage, keyboard navigation and measurement tools. Saves native previews in `target/review-*.png` |
| `--phases` | Native workflows and field solver comparison |
| `--workspace-layout` | Shared FPS readout and compact controls |
| `--library` | Catalog search, app links and workspace switching. Add `--home` to test Home and sidebar disclosures |
| `--layout` | Sidebar, canvas and presentation layouts |
| `--worlds --interaction` | Gestures, rewind, gallery and export |
| `--retina` | Retina sizes and comparisons with Rust for Kerr and Schwarzschild views |
| `--cosmos` | Luminous and Technical renders |
| `--spectra` | Source, gas and detector connections through the native bridge |
| `--studies` | Guided controls, playback and file round trips |
| `--accelerator` | Accelerator linking and undo |
| `--scenes` | Drawing, tracking, comparison and export |
| `--worlds` | Visit every simulation |
| `--gallery --all-displays --benches` | Export study previews and visit every bench |

Run `cargo run --release --locked -- --benchmark-drag` for prism timings or `cargo run --release --locked -- --benchmark-accelerator` for RF sweeps. Append `--dense` to the prism command for extra rays and reflections.

</details>

## Contributing

[Build your first experiment](CONTRIBUTING.md#your-first-experiment-in-15-minutes) with a mirror, a laser and four numbers.

## License

[MIT](LICENSE) © 2026 Jacob Kelley
