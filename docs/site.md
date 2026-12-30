# Download page

Run these commands from the project root on a Mac with Metal, the app build tools, Python 3 and FFmpeg with libx264 and ffprobe. Install `cwebp` with `brew install webp` to render catalog previews and compress screenshots.

Run `scripts/package-mac.sh` to generate `site/index.html` and `site/Phaseglass.zip`. Open the HTML directly to preview it. The page embeds the silent video, its first frame, the artwork, styles, scripts and catalog. Keep the ZIP beside the page for downloads. The local build is ad hoc signed. For public distribution, use a Developer ID signed and notarized archive.

The package script keeps the original Cargo executable for profiling and strips local symbols from the copy it signs. The packaging command reports the download and installed sizes in the terminal. Repackage after a version change.

For page edits, run `cargo run --release --locked --example homepage`. The [generator](../examples/homepage.rs) reads the simulation, study, bench, material and accelerator registries and runs the study presets to collect their measurements. Edit the [template](../site/page.html.in) for the layout, playback controls, walkthrough copy and tools that span experiments.

## Homepage video

Both build commands render `site/hero.mp4` on the first build and whenever [hero.json](../site/hero.json) changes. They reuse the movie when the saved configuration in `target/hero-config.json` matches. Run `scripts/render-hero.py` to force a new render and rebuild the page after changes to the simulations or rendering code.

The default [hero.json](../site/hero.json) plays twelve shots for 1.75 seconds each. Change `secondsPerShot` to adjust the rhythm across the reel. Fractional seconds round to the nearest frame. The timeline and captions follow the encoded duration. Reorder the shots, add a catalog key or remove a shot to change the cut. The [frame exporter](../macos/HeroFrames.swift) uses the app’s Rust sessions, guided studies and Metal renderer. A simulation advances by one tick per frame by default. Guided studies need a changing control to animate.

- Run `cargo run --locked --example homepage -- --catalog > target/catalog.json` to look up keys, modes and control ranges in `simulations` and `studies`.
- When a key appears in both catalogs, use `"kind":"study"` or `"kind":"simulation"`. For example, `{"key":"nebula","kind":"study"}` selects Emission nebulae. Plain keys keep the original simulation-first lookup.
- Set `mode` to a view name and `controls` to a map of control names to start and end values. For instance, `{"key":"magnet","controls":{"Orientation":[-34,61]}}` rotates the dipole. Optional `exposure` is in stops.
- For simulations, `warmup` advances ticks before the first frame and `steps` sets ticks between frames. The two `camera` arrays interpolate yaw and pitch in radians, optionally followed by zoom, horizontal pan and vertical pan.
- Set `width` to a multiple of four from 960 through 3840 for a 2:1 frame, `fps` to 1 through 60 and `crf` to the H.264 quality setting. Lower values of `crf` preserve more detail.
- Use `scripts/render-hero.py --sheet` for a quick framing check in `target/hero-sheet.jpg`. It samples the middle of the control and camera ranges after warmup. Use `--movie-only` to skip the HTML build or pass an alternate JSON file as the first argument.
- To build the page with an alternate configuration, run `cargo run --locked --example homepage -- --reel path/to/config.json`. The next default build restores the shots in `site/hero.json`.

Select any timeline segment to pause on a scene. Select its name for the experiment details. Playback pauses offscreen and starts paused with reduced motion.

## Catalog previews

The video pipeline renders one 960 × 480 WebP per simulation, study, optical bench and accelerator stage. Run `scripts/render-hero.py --previews-only` to refresh the stills without encoding the movie. A normal reel render or `--publish` also refreshes them. The quick `--sheet` and local `--movie-only` paths skip this step.

New experiments join automatically through the catalog. The offline build generates missing previews and embeds every image for use without a server. The gallery loads images as you scroll. A dialog preloads both neighboring previews. Its build checks every file and fails on missing or truncated assets, so commit [the previews](../site/media/previews/) with catalog changes.

[previews.json](../site/previews.json) contains optional framing adjustments keyed by filename without the extension. Simulations advance 24 ticks by default. Use the same camera, exposure, warmup and control options as the reel. Single frames sample the midpoint of each range. For example, `simulation-astro-roche` captures a close pass. The empty scene shows an example with two jets. Accelerator previews use the normalized `station` along the beamline. These settings affect the stills only.

## Experiment guides and discovery

The Pages build compiles [PhysicsGuide.swift](../macos/PhysicsGuide.swift) with Swift’s Foundation framework. It combines the app’s guides with the solver catalog and writes one HTML page per experiment and accelerator stage. A normal click opens the quick view. Use **Read the physics guide** or open a catalog link in a new tab for the full page. The offline build keeps the quick views in a single file.

Stable URLs follow the app routing keys. For example, [Photon rings](https://jakiestfu.github.io/phaseglass/experiments/simulation/gr-kerr/) opens `phaseglass://open/simulation/gr-kerr`. Keep existing keys when renaming an experiment. The [sitemap](https://jakiestfu.github.io/phaseglass/sitemap.xml) includes the homepage, guides and their preview images.

Run `python3 scripts/check-site.py` after the Pages build to check the generated HTML, sitemap, metadata and links. Publishing runs the same check before uploading Pages.

## Opening experiments on Mac

**Open in Phaseglass** uses `phaseglass://open/<kind>/<slug>`. The packaged Mac app registers the scheme. The [shared catalog](../src/links.rs) allows only known simulations, guided studies, benches and accelerator stages. The URL selects the experiment, leaving preview-only camera and timing overrides on the website.

To test locally, run `scripts/package-mac.sh`, then `open -a "$PWD/target/release/Phaseglass.app" 'phaseglass://open/simulation/gr-kerr'`. Try `phaseglass://open/study/nebula` and `phaseglass://open/simulation/nebula` to check independent namespaces. A plain `cargo run` does not register the scheme.

## Shared setups

In Phaseglass 0.3 or later on Mac, press **⇧⌘C** or choose **Copy Experiment Link**. Anyone with the URL can read the setup and annotations. Send the link to someone with the app, or use **File → Open Link from Clipboard** to try it in a source build.

The website opens a catalog preview. Choose **Open shared setup** to load the saved parameters, camera, rendering mode and measurement marks in the Mac app. The preview image and parameter defaults describe the original example. A custom bench has no catalog preview. The setup stays in the URL fragment, so opening a link requires no upload or hosting service for the data.

The link contains one setup. Live simulations restart from that configuration. Use simulation files for retained solver state and camera keyframes. Timeline tracks, project history, painted live fields and exported images stay local. For setups too large for a link, use **Save As** and share the file. Measurement marks travel in links only.

The website matches a catalog path or `open/bench/custom` and forwards the versioned payload after an explicit click. The app bounds both the encoded and expanded sizes, checks the route and validates the configuration with Rust before installing it. See [ExperimentLinks.swift](../macos/ExperimentLinks.swift).

## Publishing

The [publish workflow](../.github/workflows/publish.yml) runs on pushes to main and can be started from Actions. It tests the workspace, builds the Apple silicon app on macOS 26 and verifies the signature inside the ZIP. New versions go to a separate macOS runner for Developer ID signing, a secure timestamp and Apple notarization. After Apple accepts the submission, CI staples the ticket to the app, rebuilds the ZIP and checks the extracted app with Gatekeeper. Only that archive and its checksum can reach a new GitHub release. Existing releases retain their original signatures.

Configure the `mac-release` GitHub environment for the `main` branch only. Store the Developer ID Application certificate and private key as a password-protected, base64-encoded PKCS#12 in `APPLE_CERTIFICATE_BASE64`, with its password in `APPLE_CERTIFICATE_PASSWORD`. Set `APPLE_TEAM_ID`, `APPLE_ID` (the developer account email) and `APPLE_APP_PASSWORD` (a dedicated [app-specific password](https://support.apple.com/en-us/102654)). Keep keys out of the repository. The temporary runner keychain is deleted after signing.

To check a rotated signing identity without submitting to Apple or publishing, run `gh workflow run publish.yml --ref main -f signing_check=true`. For a failed submission, inspect the notarization step and use its submission ID with `xcrun notarytool log` under the same team. Correct the issue and rerun the workflow.

### In-app updates

The release build includes [Sparkle 2](https://sparkle-project.org/documentation/) and asks permission for background checks. Automatic installation is opt-in. Use `scripts/package-mac.sh --updates --pages` to assemble an update-enabled test bundle under `target/release/distribution`. Standard local builds stay offline. The release bundle uses the Cargo version for both version fields, so each release must increase it.

Keep the matching private key in `SPARKLE_PRIVATE_KEY` in the restricted `mac-release` environment and back it up separately. The app embeds only its public key. Preserve this identity for existing installs. Sparkle's [key rotation process](https://sparkle-project.org/documentation/eddsa-migration/) requires planning before changing keys. To upgrade the framework, update the version and SHA-256 in `scripts/fetch-sparkle.sh` and check the nested signing paths.

Add short release notes in `scripts/releases/vX.Y.Z.html` as an HTML fragment. CI embeds them in the signed feed, signs the exact stapled archive and verifies both signatures before publishing. The feed at `https://jakiestfu.github.io/phaseglass/appcast.xml` always points to a versioned GitHub release. Site-only deploys copy the original signed feed unchanged.

### Versioning

To ship a new app version, bump the root package version in `Cargo.toml`, update `Cargo.lock` and push both files to main. The workflow creates the corresponding GitHub Release (for example, `v0.1.0`) with `Phaseglass.zip`, its SHA-256 checksum and `appcast.xml`. On later pushes with the same version, it preserves the existing release. The deployment waits until the latest release contains the matching download.

For a website-only correction while a new app is awaiting notarization, start the commit subject with `[site only] ` or use `gh workflow run publish.yml --ref main -f site_only=true`. This keeps the public download version and its existing signed feed. The pre-Sparkle v0.3.0 release has no feed.

Pages serves `target/pages/index.html` and a separate MP4. All download buttons use [the latest release asset](https://github.com/jakiestfu/phaseglass/releases/latest/download/Phaseglass.zip). To preview this build, run `cargo run --release --locked --example homepage -- --pages`.

To update the reel, edit `site/hero.json` and run `scripts/render-hero.py --publish` on a Mac with Metal. Commit the configuration and `site/media/` together. The workflow checks their hashes and reuses those frames without requiring a GPU on the build runner. The offline page still embeds the movie and looks for a local ZIP.

## Social previews

The homepage, Mac About panel and share cards use [one product description](../assets/description.txt). The line breaks set the typography on the share cards. Keep the README and GitHub description in sync when it changes. Run `xcrun swift scripts/social.swift` after changing the description, icon or Photon rings artwork. Commit the three JPEGs in `site/social/` with the change. The Pages build publishes the 1200 × 630 Open Graph card, a square alternative and the 1280 × 640 large card for X. GitHub's repository social preview can use [the same 2:1 card](../site/social/social.jpg).
