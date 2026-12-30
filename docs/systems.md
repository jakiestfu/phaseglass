# Systems, Time Machine and field experiments

The 173 guided studies run on both frontends. Systems, Time Machine, Metal display controls and sound previews are native Mac tools. Use ⌘F to find any study by name.

## Wire a cavity to a laser

![RF voltage and phase driving an accelerator](systems.png)

1. Press ⌘G. The first system connects an RF cavity to the accelerator with a seeded FEL. Set **Arrival** to 2.8 µs. Watch the cavity phase and voltage change, then select the accelerator card to see the beam readings.
2. Choose **Add → Free-electron lasers → Wavelength tuning**, or open **Library** and search for `wavelength`. Drag a result onto the board to place it, or press **Return** to add the first match. Pick **Energy · MeV** from the accelerator’s **Output** menu. Select the new card and connect **Kinetic energy**. This card uses its own undulator settings. Only the energy crosses that wire.
3. Move **Arrival** again. **Open study** copies the selected node’s current solution into the main workspace. Reopen Systems to edit the live connections. Try **File → Window → Heating** for a second example.
4. Use **File → Save as** to keep the graph as JSON. **Insert system** merges another graph with new node IDs. Save before replacing your work with a template or opening another graph.

[Spectral connections](light-matter.md#connect-a-source-to-a-detector) send a wavelength distribution, including the continuum, line profiles and attenuation. Try **File → Emission → Gas → Photodiode**. Each spectrum input accepts one live source.

Each scalar wire sends one value with a matching nonempty unit label and an optional gain. Check that the quantities make physical sense together. There is no automatic unit conversion. An input accepts one wire. Integer controls round to whole values. Out-of-range values stop evaluation. The workspace recomputes in dependency order and reuses unchanged results. A cycle requires **Delay one step**. The initial value comes from the destination control. **Step** latches the previous solution for delayed wires. This is a discrete update, with no shared physical timestep. A system can contain up to 64 nodes.

## Record a variation

![Time Machine showing the accretion disk](timeline.png)

Open **Accretion disk**, press ⇧⌘K, then play or drag the timeline. The initial track sweeps the first parameter. Choose **Record edits**, rotate the scene, change the tilt and press ⇧⌘K to stop. The recording stores up to 600 setups. **Branch** copies the track through the playhead and compares it with the original. Use **Apply frame**, edit the study, reopen the timeline and choose **Append current** to extend that branch.

Keys have equal spacing. A clip’s duration controls presentation time. Interpolation changes numerical inputs and recalculates the simulation. Drawings and display modes change at keys. Reverse playback revisits earlier configurations. Comparison aligns tracks by fractional progress. **Save tracks** and **Open tracks** use a separate JSON file. Regular RON saves keep the current study, including its drawings.

**Exposure**, **Auto**, **Bloom** and **Echo** affect the image only. Echo blends the preceding frame. **HDR** enables extended highlights in Metal on compatible displays. **Apply frame** transfers the look to the study. Technical View bypasses glow, echo and automatic exposure.

- For a still, choose the output width, apply the frame, then use **… → Export scene as PNG**. Metal supports 1920, 3840 and 7680 pixels wide.
- **File → Export movie** renders the active track as a silent 24 fps H.264 MOV at 1920 or 3840 pixels wide. The 8K still setting uses 3840 for movies.
- Both file formats use SDR and a 2∶1 canvas. Metal combines a 960 × 480 linear field with paths rasterized at 1920 × 960 when present. Larger exports preserve the solver’s original sampling. CPU fallback uses the base image without the Metal effects.

## Six families to explore

![A distant observer’s view of an accretion disk](accretion.png)

| Family | Try this | Model boundary |
| --- | --- | --- |
| Plasma physics · 8 | Rotate **Tokamak** and switch from Trails to Volume. Play **Two-stream instability** and compare phase space with density. | Boris trajectories in prescribed fields. Volume integrates time spent in camera-space cells and uses illustrative depth colors. Separate electrostatic studies use 2,048 samples and 128 periodic cells in one dimension. Debye screening is analytic. |
| Maxwell fields · 8 | Open **Field diffraction**, paint a conductor, then add a source. Compare the electric field with flux. | 192 × 96 TMz Yee grid, normalized impedance, Courant number 0.65. The open boundary is a lossy sponge. Flux uses staggered samples and is approximate. Wavelength and geometry use grid cells. |
| Quantum optics · 11 | In **Quantum eraser**, set Analyzer to 45° and compare Events, Expectation and Combined. Try reducing Transmission in **Number state**. | Seeded detection samples and idealized distributions. The Bell study computes expected CHSH and samples a single setting. Loss in the number and thermal states couples to vacuum. Histograms show counts 0–40. |
| Fluid dynamics · 7 | Draw a baffle across **Smoke plume** or add a jet to **Channel flow**. Compare dye, vorticity, pressure and streamlines. | Dimensionless 112 × 56 flow, semi-Lagrangian advection, explicit diffusion and approximate pressure projection. Amber doubles as a buoyancy tracer when heating is active. Use for qualitative flow, without inferring forces or turbulence statistics. |
| Acoustics · 9 | Steer **Phased array**. Draw walls in **Room acoustics**. Use the speaker button to audition a frequency. | Idealized modes, phasors and a damped room stencil. The tone is a 0.6-second sine at the reported frequency. The intensity display is a squared-amplitude proxy. Levitation shows possible trapping planes. |
| Relativity · 9 | Tilt **Accretion disk**, switch to Geodesics, then drag the lens in **Einstein ring**. | Schwarzschild light paths integrated in geometric units, a thin emitting disk with two crossings and approximate beaming. The disk texture and star field are illustrative. Weak lensing, bound-orbit precession and special relativity have separate models. |

![Complementary detections in the quantum eraser](eraser.png)

Maxwell and fluid brushes remember their tools per stroke. Room strokes draw rigid walls. Save up to 64 strokes per setup. Use **… → Clear drawing** on Mac or **Clear drawing** in the portable inspector.

## Verification

Run `cargo test --workspace` for model checks, catalog limits, saved drawings and parameter sweeps. Run `cargo test --features portable --bin phaseglass` for the portable frontend. The native debug command `cargo run -- --previews --phases` exercises representative studies, connections, branching, the Metal still renderer and movie encoding. The Mac app enables the Metal field kernel only after comparing a reference calculation with Rust. Differences below the comparison tolerance can still appear between backends.

Further reading includes [electrostatic two-stream simulation](https://www.particleincell.com/2015/two-stream-instability/) and [the CHSH experiment](https://quantum.cloud.ibm.com/docs/en/tutorials/chsh-inequality).
