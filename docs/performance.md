# Frame audit

Run `scripts/benchmark-fps.sh` on a logged-in Mac with Metal. The script builds the locked release binary, opens a 1370 × 850 point window and reads the live catalog. New presets join the audit automatically. Compare runs on the same machine, display, power mode and backing scale.

| Variable | Default | Effect |
| --- | --- | --- |
| `MIN_FPS` | 60 | Minimum average FPS for each individual sample |
| `MAX_P95_MS` | 20 | Maximum 95th percentile frame interval in ms. Defaults to 1200 divided by `MIN_FPS` |
| `FULLSCREEN` | `0` | Set to `1` to enter native full screen and verify window dimensions before testing. Also enables `PRESENT` |
| `PROFILE` | `0` | Set to `1` to print native launch to first bench GPU completion, plus scene timings and main-thread or drawable waits of 40 ms or longer |
| `MAX_OPEN_MS` | 200 | Maximum selection to first frame time, including first entry into Simulations |
| `SECONDS_PER_CASE` | 1.5 | Measurement period after 0.4 seconds of warmup, from 0.5 to 120 seconds |
| `SCENES` | All | Comma-separated IDs such as `studio,gr-kerr,wave-bessel,study-waist,bench-0` |
| `STUDY_MODE` | 0 | Zero-based view index for the selected studies. Use 2 for the [Crossed and Chaos comparisons](flagships.md). An unsupported index fails the audit. |
| `SUITE` | `all` | Choose `featured` for the current homepage selection, `simulations` for the live presets, `light` for the 24 Light & Matter studies, `studies` for guided studies and accelerator, or `benches` for the 12 bench presets |
| `RENDERING` | `luminous` | Set to `technical` for the other grade |
| `PRESENT` | `0` | Set to `1` to hide sidebars and use the full window for simulation playback, movement and guided study sweeps |
| `MEASURE` | `display` | Set to `render` for a separate Metal completion test across all suites |

For a repeatable five-second interaction check, run the following from the project root.

```sh
FULLSCREEN=1 SCENES=studio,gr-kerr,wave-bessel,accelerator,bench-0 \
  SECONDS_PER_CASE=5 MIN_FPS=60 MAX_OPEN_MS=200 scripts/benchmark-fps.sh
```

The first column after PASS or FAIL gives the scene ID. Use the part before the slash to rerun a single case. Each selected simulation still runs both playback and interaction. To save a report and preserve its exit status in zsh, use `set -o pipefail` before `scripts/benchmark-fps.sh | tee fps.log`.

## Reading the report

Use `SUITE=featured scripts/benchmark-fps.sh` to test the experiments in [the reel](../site/hero.json). This measures the interactive app using each preset’s normal benchmark gestures. It does not time the encoded video. Use `SCENES` separately for a custom list.

Every simulation gets a playback sample and a moving sample using its interaction handler. The latter moves the lens in Light sculpture, tilts the observer in Photon rings and paints the input pupil in wave optics. Guided studies sweep a quantized control. The accelerator varies the RF setting. Benches move a component. The program prints the mean FPS, 95th percentile frame interval and longest interval for each sample. Idle pauses outside a sample do not count. A stall within the sample does.

Display mode uses Metal presentation timestamps for simulation playback and movement, study adjustments and accelerator adjustments. A static study may submit a single frame whose presentation callback arrives only when the next frame replaces it. For that reason, study and accelerator opening times use GPU completion. Bench openings and edits also use GPU completion, including the double-slit spacing sweep. The software fallback counts generated frames. The report labels the render-ready measurements.

Presentation runs measure the first simulation opening with the panels visible and then hide them for playback and interaction. Studies and benches retain their normal editing controls. A native full-screen window can exclude the strip around the camera housing. Multiply the reported point dimensions by the backing scale for the window pixel size. Use the same window size when comparing results. Hiding the window, sleeping the display or switching Spaces can prevent presentation. Render mode draws to a same-size private Metal target and timestamps completed command buffers with up to three frames in flight. It still runs the solver, interaction, SwiftUI and postprocessing, but excludes the display compositor. The optical bench still needs an active window for AppKit drawing. Keep the two series separate.

Exit 0 means all selected checks passed. Exit 1 means at least one budget failed. Exit 2 indicates invalid configuration, a missing display or no usable sample. Build failures propagate. A failure is worth investigating even when the average across all scenes looks good.

## Retina checks

Run `cargo run -- --previews --retina` to compare Photon rings, Orbiting flare and all three guided Schwarzschild views against the Rust reference at 960 × 480. This checks luminous emission, technical emission and redshift at three inclinations. The test fails if the mean absolute difference exceeds two 8-bit channel levels. It also renders at 1,728, 3,456 and 4,098 pixels wide, then demonstrates double-slit animation and a live camera orbit.

The native Metal pipeline sizes its drawables from the backing pixels of the current window. It retains scene geometry across resizes. Vector geometry, double-slit wavefronts, Schwarzschild shading and Kerr rays are evaluated at the destination resolution. Numerical fields use bounded cubic reconstruction in linear light. Increasing display density leaves the model grid and detector bins unchanged. On Macs without Metal the software preview has a fixed resolution.

## Shared rendering work

On macOS, independent scanlines and ferrofluid columns run on the system dispatch pool. Each worker writes disjoint pixels, and every frame waits for its complete field. Other platforms use scoped Rust threads. Einstein arcs keeps one full-resolution background per live session. Changing a lens or the camera invalidates that projection. Source motion and time still update the galaxy on every frame.

## Before merging a renderer change

Run the solver tests, both grades of the frame audit and the [native previews](worlds.md). Inspect the moving case and the settled image. Compare the same scene IDs over multiple runs before changing a threshold. Include a representative custom edit when a new tool needs a gesture beyond the default one. Check the full native path on an interactive Mac before shipping.
