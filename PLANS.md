# Phaseglass development plan

## Phases I–III

The [workflow guide](docs/systems.md) covers the native Systems editor, Time Machine, Metal rendering and all six physics families. The [catalog](crates/studies/src/catalog.rs) defines 173 studies alongside 12 benches. Study setups contain numerical inputs and optional drawing layers. A shared output list feeds parameter scans and native nodes. Keep renderer settings separate from solver inputs.

- **Phase I.** Native Mac systems support scalar links, explicit delays and graph insertion. Time Machine stores setup tracks, branches, synchronized comparisons and reverse playback. Rendering supports extended display highlights, adaptive exposure, bloom, frame blending, PNG stills and silent MOV export. The native smoke test is `cargo run -- --previews --phases`.
- **Phase II.** Rust modules separate particle trajectories and electrostatic PIC, TMz finite differences and quantum statistics. The Mac field kernel must match a 110-step Rust calculation within 0.0002 absolute error before use. Keep the CPU fallback available.
- **Phase III.** Low-resolution flow, room waves, modal acoustics, special relativity and gravitational light paths run on both frontends. Each model has explicit limits in the guide and inspector.

## Phases IV–VI

The [Simulations guide](docs/worlds.md) covers the 60 native presets, controls, verification and physical limits. The Rust entry point is [worlds/mod.rs](crates/studies/src/worlds/mod.rs).

- **Phase IV** adds persistent simulation sessions, bounded rewind, spatial optics, volumetric views, direct manipulation, brushes and camera paths.
- **Phase V** adds gravity, wave and quantum propagation, flow, nonlinear optics, relativistic imaging and magnetofluids.
- **Phase VI** adds grid coupling, editable materials, reusable layouts, downstream FEL propagation, adaptive rendering, project files and a searchable gallery.

### Rendering checks

Run [the frame audit](docs/performance.md) before shipping new scenes. Track first display separately from playback and drag FPS. Use `PROFILE=1 FULLSCREEN=1 scripts/benchmark-fps.sh` to track launch, first presentation, frame intervals and drag speed on the target Mac. Add a fixed-hardware Mac runner for repeatable baseline comparisons. Further work includes higher-resolution numerical fields and quantitative point-spread models.

### Astronomy rendering

The native Metal Kerr renderer integrates a ray per display pixel and adds subpixel samples on long paths, independent of camera motion. The Rust reference caches intersections and extra samples across sharp boundaries. Both the guided Schwarzschild scenes and Simulations use the same accretion emission model. The native debug command `cargo run -- --previews --cosmos` exports paired Luminous and Technical PNGs for inspection. Follow up with convergence tests for high-order images, radiative transfer through a disk of finite thickness and arrival-time delays for variable sources.

## Phase VII

The [44 physical studies](docs/physical.md) use the shared study engine on both frontends. The six modules in [physical](crates/studies/src/physical) cover classical mechanics, solids, statistical mechanics, thermodynamic systems, interfaces and grains. They use seekable calculations, scalar ports and two canvas axes. Photoelasticity is a view of the loaded plate.

Follow up with convergence checks against smaller time steps for disk impacts and longer relaxation for jammed packings. A finite-element stress editor for multiple holes and crack shapes, resolved droplet coalescence and frictional rotating grains would require new solvers. Retain the current analytical cases as references.

## Twelve experiments after Phase VII

[Ten studies and two comparison views](docs/flagships.md) bring the catalog to 149 studies, 12 benches and 60 simulations. Both frontends share the calculations. Existing setups for Stress and strain and Double pendulum retain their parameter lists and view indices.

Next validation work includes grid and time convergence for the rotating condensate, comparison of seismic arrivals with a radial Earth reference and calibrated stellar tracks. Nonlinear ferrofluid dynamics, microscopic flux pinning, multiple atmospheric scattering and scanner-specific MRI acquisition remain separate extensions.

## Phase VIII · Light & Matter

The [24 studies](docs/light-matter.md) bring the catalog to 173 guided studies, 12 benches and 60 simulations. The Rust [spectrum model](crates/studies/src/physical/light) keeps spectral shapes, foreground attenuation and detector integration separate from visual grading. The native Systems editor connects incident and comparison spectra. Both frontends can read saved spectral snapshots.

Further work includes calibrated line lists with a common air/vacuum convention, absolute radiometry, convolution of blended features, pressure broadening and measured detector response. Add spectral adapters for component-list optical benches, full FEL pulse spectra and portable live wiring. Validate the nebular surface brightness with a volume transfer model and compare transit curves against independent references.

## Follow-up after phase VI

Prioritize convergence checks for the new field solvers, then extend the native Simulations interface to the portable frontend. Keep the existing standalone experiment formats readable. Explore GPU compute for the additional Rust solvers, perspective camera paths, native-resolution field export, multi-world timelines and a typed bridge from the existing Systems graph to the simulation grid.

1. Replace exact unit-label matching with quantity types and conversions. Add vector and field ports to Systems, feedback convergence checks and named reusable subgraphs. Preserve the existing manual delay convention for saved systems.
2. Extend timelines to whole systems and editable benches. Store key times, camera transforms and display grades. Add adaptive solver checkpoints for long runs, track comparison exports and calibrated HDR file output. Port the graph and timeline UI to egui.
3. Track grid and timestep convergence for the field, plasma, flow and acoustic solvers. Add absorbing layers, collocated flux estimates, separate heat and dye transport, and resolution controls. Compare Schwarzschild deflection with reference curves near the photon sphere. Keep higher-dimensional plasma, quantitative CFD and relativistic radiative transfer as separate projects.
4. Extend depth-aware rendering beyond particle occupancy. Evaluate physically based materials, direct high-resolution sampling and motion integration alongside the current reconstruction path.
5. Scripting remains deferred. Preserve headless replay as the baseline for reproducible runs. Previously deferred features 6 and 7 remain outside this release.

## Current model

- [Wave optics](docs/double-slit.md) uses a separate Rust solver for the aligned double slit. It computes far-field diffraction, interference, partially distinguishable paths and a sampled detector profile. The other 11 editable benches use geometric optics. The [149 guided studies](docs/studies.md) run separate models in `crates/studies` on both frontends.

- The [accelerator workspace](docs/studies.md#accelerator) links a six-stage line to five FEL studies. `crates/accelerator` owns the bunch, RF kick, first-order compression and transverse transport. `crates/studies/src/line.rs` converts the beam into scaled FEL inputs. Standalone studies and old RON files remain supported.
- `crates/optics` owns the bench, SI quantities, component geometry, materials and RON files. Coordinates use metres with positive y downward. Positive rotation is clockwise. Add a glass to [the catalogue](materials/glass.ron) and rebuild.
- `crates/raytrace` turns an immutable bench into ray segments, detector readings and a power budget. The desktop app handles editing, drawing and file dialogs. It caches the last trace while the scene stays unchanged.
- Dispersion uses Sellmeier data for [N-BK7](https://media.schott.com/api/public/content/41e799d0bf874807a0bb8e702fbb75b5?v=54856406), [fused silica](https://doi.org/10.1364/JOSA.55.001205) and [water at 20 °C](https://doi.org/10.1364/AO.46.003811). Air has index 1. Keep glass bodies separated. Interfaces conserve the two Fresnel polarization powers independently, starting with unpolarized light. Bulk absorption and phase are omitted.
- White light samples 31 equal-power wavelengths from 400 to 700 nm. A beam samples a uniform line across its diameter. More rays improve estimates of partial clipping. The fiber is a planar glass guide in air. Lenses use the paraxial thin-lens law. A zero geometric hit span at focus does not predict a physical spot size.
- Detectors absorb rays and report average power. Their histograms use 10 nm bins normalized to the largest bin on that detector. Hit span includes faint reflected paths even when those paths are hidden. Ray colors and brightness are illustrative.
- Pulses are rectangular in time with a uniform circular profile at the emitter. Peak power is pulse energy divided by duration. Fluence uses the source area. The adjustable threshold is a comparison value only. No material damage or propagation in time is simulated.
- Each trace stops at 50,000 segments, 80 interactions per path, or a branch power below 10⁻⁷ of its launch sample. Click the segment count on macOS or hover over the resolved percentage in the portable app for the residual power. The editor accepts up to 128 components.

## Native rendering and performance

The SwiftUI frontend uses an AppKit canvas and Metal on macOS 26+. The sidebar comes from the experiment catalogue in `src/labs.rs`. Both display modes consume the same Rust trace. Luminous mode reconstructs the spacing of the sampled rays with first-order ray differentials through reflection, refraction and thin lenses. Metal adds their power-weighted colors in linear light, using all 31 white-light samples. Both the exposure and wavelength palette are illustrative. The filtered beam width, surface highlights and multiscale bloom are display effects. Use the Rust detector readings for measurements. Technical View draws narrow paths, a metric grid and focal markers. Very faint secondary paths are culled from the display only.

The FPS readout measures presented Metal frames during interaction. A static bench stops requesting frames and shows a dash. Double-slit wavefronts use the current Metal drawable. Software fallbacks count generated frames. The canvas updates on each drag while the inspector samples intermediate values and refreshes on release.

Reproduce the four-second prism rotation benchmark with `cargo run --release -- --benchmark-drag`. Append `--dense` for 17 samples per wavelength with Fresnel reflections visible. The count includes all traced segments before display culling. Run `cargo run -- --previews` to exercise the Mac editor. Use `cargo run -- --previews --studies` to exercise the guided labs, playback and file round trips. Study views use the same Rust calculations in both frontends. On macOS, `StudyGPU.swift` reconstructs the 960 × 480 linear RGB field and rasterizes vector strokes directly at the requested backing or export size, prefilters the bloom pyramid with a four-tap binomial kernel per axis and resolves at drawable size. Use `cargo run -- --previews --gallery --all-displays --benches` to export both study rendering modes to a temporary directory and cycle through every native bench. PNG output supports widths of 1920, 3840 and 7680 pixels in a 2∶1 aspect ratio. This increases display resolution while keeping the original simulation samples. Portable rendering and non-Metal devices use the CPU display transform.

Run `cargo run -- --previews --accelerator` for FEL linking, playback, edit coalescing, undo and file round trips. Run `cargo run -- --previews --scenes` to exercise the tracking cursor, brush paths, sections, comparison, presentation, compact layout and offscreen export. Set `PHASEGLASS_PREVIEW_LIGHT=1` to preview in light appearance.

Use `cargo run --release -- --benchmark-accelerator` for two 120-edit RF sweeps. The benchmark reports median and p95 input-to-generated-frame latency, loop throughput and Metal presentation callbacks per second. On the development Mac this run measured 58 and 64 presented frames/s for the longitudinal and transverse dashboards. These are machine-specific observations. For solver-only timings use `cargo test --release -p studies line::tests::latency -- --ignored --nocapture`.

## Interactive physics scenes

- Six [electromagnetism studies](docs/studies.md#electromagnetism) use analytic proton orbits, field sampling and finite coil integration in `crates/electromagnetism`. Four [thermodynamics studies](docs/studies.md#thermodynamics) use a conservative two-material plate solver in `crates/thermodynamics`.
- The linked accelerator supports particle and cohort tracking through longitudinal kicks, a transverse envelope view and an entrance slice at the FEL handoff. FODO focusing, steering and storage-ring radiation are standalone studies.
- Study tools include scrub ranges, comparison, pan, zoom, presentation and context-sensitive dragging. RON saves preserve the experiment, thermal stroke, section and tracking selection. Temporary comparison frames, camera framing and loop bounds are session state.

## Next rendering and interaction work

1. Move more field sampling and particle splatting to the GPU. Add depth-tested geometry, adaptive sample density, and quantitative legends for the nonlinear palettes. Benchmark the slowest heat and spatial scenes separately. Preserve the reference CPU path.
2. Extend the save format with versioned view state, comparison setups and export settings. Add a shared physical coordinate system for comparing auto-fitted plots. Bring native PNG export and reference swapping to the portable frontend.
3. Add a 2D complex field solver for sketching masks, shifting the observation plane and inspecting phase singularities. Verify symmetry, energy conservation for propagating modes and the 1D limit before adding more tools.

## Milestones 8–12

- **8 and 10.** The [Rust scan engine](crates/studies/src/analysis.rs) exposes numeric results from all guided studies, including accelerator-linked outputs. The Mac explorer previews cells, ranks nominal and worst-neighbor performance, and samples bounded uniform or Gaussian noise. Both builds support headless replay. Revision 1 fixes the solver semantics, control order, sampling and seed conventions. Bump the revision or migrate recipes before changing those.
- **9.** Native projects store RON variants, ancestry, favorites, pinned baselines and full scan records. Compatible plots can share axes. See the [workflow and file locations](docs/studies.md#parameter-maps-and-projects).
- **11 and 12.** [Focus drift, Driven solenoid and RF cavity](docs/studies.md#coupled-physics-and-circuits) run in both frontends. Cavity handoff copies one sample into a fresh accelerator. The heated window uses a central slice and a cylindrical lens.
- **Follow-up.** Extend the interactive project and map UI to egui and add scan axes for individual components on the editable benches. Separate rendering from sampling for dense grids, support independent per-axis jitter and correlated errors, and compare physical axes before overlaying independently fitted images. Extend the probe to a two-dimensional pupil after the wave editor lands. Add beam loading and validate the live RF connection against time-dependent cavity models.

## Longer-term milestones

1. **Accelerator extensions.** Compare compression and transport against reference tracking cases. Add higher-order compaction, finite-length magnetic elements, injector dynamics and separate space-charge, wakefield and coherent synchrotron radiation models.
2. **Connected experiments.** Let Gaussian propagation use the existing editable lens bench. Support custom apertures, 2D complex fields, polarization elements and near-field holography. Add phase and intensity probes with consistent physical axes.
3. **Extend the FEL.** Validate gain curves against reference beam data, calibrate shot noise to charge, test convergence with adaptive slices and longer radiation windows, then add transverse gain dynamics and diffraction. Keep higher-dimensional and collective accelerator effects behind separate models.
4. **Material models.** Add measured thermal properties, Beer–Lambert absorption, constrained thermoelastic deformation and nonlinear propagation through thick samples. Validate temperature and wavefront changes independently.
5. **Spatial editor.** Extend the fixed 3D studies into an editable optical train with curved mirrors, multiple lenses, apertures, cross-sections and selectable branches. Evaluate GPU volume rendering and adaptive sampling.
6. **Instrumentation and performance.** Add spectrum export, calibrated detector profiles, rulers and frame-time breakdowns. Measure 10,000 visible segments during dragging. Version the file formats before changing parameter order or units. Add convergence tests at aperture edges.

Each solver should own its state and outputs, reuse physical quantities as appropriate, and support headless tests. Keep solver and display parameters separate.
