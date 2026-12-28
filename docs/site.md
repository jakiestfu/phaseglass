# Download page

Run these commands from the project root on macOS.

Install the browser target once with `rustup target add wasm32-unknown-unknown`. Run `scripts/package-mac.sh` to generate `site/index.html` and the adjacent `site/Phaseglass.zip`. Open the HTML directly to preview it. The WebAssembly module, artwork, styles, scripts and catalog are embedded. Keep the two files together for downloads. The local build is ad hoc signed. For public distribution, use a Developer ID signed and notarized archive.

For page edits, run `cargo run --release --locked --example homepage` from the project root. This refreshes only the HTML. If available, `cwebp` compresses the documentation screenshots during the build.

The [generator](../examples/homepage.rs) reads the simulation, study, bench, material and accelerator registries and runs the study presets to collect their measurements. Edit the [gallery](../site/gallery.html.in) for featured stills and the [template](../site/page.html.in) for walkthrough copy and Mac tools that span multiple experiments. The extra images in `site/art` are Luminous captures from `cargo run -- --previews --cosmos`, named by simulation key.

**Tidal bridges** runs the [Rust gravity simulation](../crates/studies/src/worlds/astro.rs) at a pace of 0.20. The [WASM adapter](../crates/studies/src/worlds/astro/hero.rs) projects the particles for a [WebGL 2 renderer](../site/tidal.js). Drag to orbit or choose **Launch** and drag to throw a star. With the canvas focused, arrow keys orbit, Space toggles playback and Enter launches a star in Launch mode. The unattended encounter repeats after 36 seconds of playback. Changing gravity or launching a star disables replay until reset.

Press **Shift+F** over the hero or open the page with `?stats` to see browser draw rate and average Rust simulation and projection time. The timer excludes GPU work. Playback pauses offscreen and starts paused with reduced motion. Browsers without WebAssembly or WebGL 2 keep the still image.

## Video hero preview

On a Mac with Metal, the app build tools, Python 3 and FFmpeg with libx264 and ffprobe, run `scripts/render-hero.py`. Open `site/video.html` to compare it with `site/index.html`. The video page embeds the silent `site/hero.mp4`, its first frame and the catalog. Keep the download ZIP beside the page. This build skips WebAssembly.

The default [hero.json](../site/hero.json) plays ten shots for two seconds each. Change `secondsPerShot` to adjust the rhythm across the reel. Fractional seconds round to the nearest frame. The timeline and captions follow the encoded duration. Reorder the shots, add a catalog key or remove a shot to change the cut. The [frame exporter](../macos/HeroFrames.swift) uses the app’s Rust sessions, guided studies and Metal renderer. A simulation advances by one tick per frame by default. Guided studies need a changing control to animate.

- Run `cargo run --locked --example homepage -- --catalog > target/catalog.json` to look up keys, modes and control ranges in `simulations` and `studies`.
- Set `mode` to a view name and `controls` to a map of control names to start and end values. For instance, `{"key":"magnet","controls":{"Orientation":[-34,61]}}` rotates the dipole. Optional `exposure` is in stops.
- For simulations, `warmup` advances ticks before the first frame and `steps` sets ticks between frames. The two `camera` arrays interpolate yaw and pitch in radians, optionally followed by zoom, horizontal pan and vertical pan.
- Set `width` to a multiple of four from 960 through 3840 for a 2:1 frame, `fps` to 1 through 60 and `crf` to the H.264 quality setting. Lower values of `crf` preserve more detail.
- Use `scripts/render-hero.py --sheet` for a quick framing check in `target/hero-sheet.jpg`. It samples the middle of the control and camera ranges after warmup. Use `--movie-only` to skip the HTML build or pass an alternate JSON file as the first argument.
- After HTML, CSS or JS edits, reuse the existing movie with `cargo run --locked --example homepage -- --reel site/hero.json`. Use the same configuration that produced the movie so the labels match.

Select any timeline segment to pause on a scene. Select its name for the experiment details. Playback pauses offscreen and starts paused with reduced motion.
