# Phaseglass

Phaseglass is an interactive physics lab where you can build an experiment, change it as it runs, and watch the effects unfold across the system.

![Light bending around a rotating black hole in the Photon rings simulation](docs/photon-rings.png)

## Run locally

Install [stable Rust](https://rustup.rs/) (1.89 or newer). The native Mac app requires macOS 26 or newer and Xcode 26 or newer with its command line tools.

```sh
git clone https://github.com/jakiestfu/phaseglass.git
cd phaseglass
cargo run --release --locked
```

On Linux and Windows the same command launches the portable egui app, which includes the optical benches and guided studies. To try it on macOS, add `--features portable`.

## Try an experiment

Start with **Newton’s prism**. Rotate the prism to split white light, then change the glass and compare where the colors land. The lab includes 12 optical benches and 95 [guided studies](docs/studies.md).

On Mac, press **⌘L** to explore 60 [interactive simulations](docs/worlds.md). Open **Photon rings**, drag to orbit the disk, then change the spin. **Space** pauses playback, **⇧⌘T** switches between Luminous and Technical, and **⇧⌘P** hides the interface. Press **Esc** to bring it back.

[Connect experiments](docs/systems.md) · [Explore the double slit](docs/double-slit.md) · [Read the model limits and roadmap](PLANS.md)

## Check performance on Mac

Keep the benchmark window visible. Run the full catalog or focus on a few full-screen scenes.

```sh
scripts/benchmark-fps.sh
FULLSCREEN=1 PROFILE=1 SCENES=studio,gr-kerr,gr-flare SECONDS_PER_CASE=3 scripts/benchmark-fps.sh
```

The audit exits with an error if a sample averages below **60 FPS**, its 95th-percentile frame interval exceeds **20 ms**, or a scene takes over **200 ms** to open. See the [benchmark guide](docs/performance.md) for rendering modes, GPU timing and per-suite checks.

## Build and test

The [download page and video](docs/site.md) also require Python 3 and FFmpeg with libx264 and ffprobe on a Mac with Metal.

| Task | Command |
| --- | --- |
| Run the workspace tests | `cargo test --workspace --locked` |
| Test the portable app | `cargo test --locked --features portable` |
| Check formatting and lint | `cargo fmt --all --check && cargo clippy --workspace --all-targets --locked -- -D warnings` |
| Replay a parameter scan | `cargo run --release --locked -- --replay experiments/compression.json > scan.csv` |
| Package the Mac app and [download page](docs/site.md) | `scripts/package-mac.sh` |
| Launch the packaged app | `open target/release/Phaseglass.app` |
| Rebuild the download page only | `cargo run --release --locked --example homepage` |
| Render the [homepage video](docs/site.md#homepage-video) and rebuild the page | `scripts/render-hero.py` |
| Refresh the [app icons](assets/ICON.md) | `mkdir -p target/Phaseglass.iconset && xcrun swift scripts/icon.swift target/Phaseglass.iconset --refresh` |

<details>
<summary>Native previews and timings</summary>

Run `cargo run --locked -- --previews` with one of these options on Mac. Set `PHASEGLASS_PREVIEW_LIGHT=1` for light appearance.

| Option | Coverage |
| --- | --- |
| `--phases` | Native workflows and field solver comparison |
| `--workspace-layout` | Shared FPS readout and compact controls |
| `--layout` | Sidebar, canvas and presentation layouts |
| `--worlds --interaction` | Gestures, rewind, gallery and export |
| `--retina` | Retina sizes and comparisons with Rust for Kerr and Schwarzschild views |
| `--cosmos` | Luminous and Technical renders |
| `--studies` | Guided controls, playback and file round trips |
| `--accelerator` | Accelerator linking and undo |
| `--scenes` | Drawing, tracking, comparison and export |
| `--worlds` | Visit every simulation |
| `--gallery --all-displays --benches` | Export study previews and visit every bench |

Run `cargo run --release --locked -- --benchmark-drag` for prism timings or `cargo run --release --locked -- --benchmark-accelerator` for RF sweeps. Append `--dense` to the prism command for extra rays and reflections.

</details>

## License

[MIT](LICENSE) © 2026 Jacob Kelley
