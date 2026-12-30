# Guided studies

Phaseglass includes 173 guided studies with editable parameters. The existing 12 benches remain available in the same catalog. Both frontends run the same Rust models. See [Systems and field experiments](systems.md) for plasma, Maxwell fields, quantum optics, fluids, acoustics, relativity and the Mac timeline.

On macOS, pick a parameter in the playback menu and press Space. Scrub with the adjacent slider or step one increment at a time. The menu also controls speed. The portable app has equivalent controls under **Experiments**. A sweep varies the selected parameter. Only an exposure or time coordinate represents physical time. The plot and image come from the same calculation.

The inspector explains each approximation. Colors, line widths, projected depth, exposure and glow are for visualization. Compare the computed readouts for quantitative results. Use the **Luminous / Technical** dropdown to switch rendering modes (⇧⌘T on Mac). Rust supplies a 960 × 480 linear field and continuous stroke geometry. Metal draws paths on a 1920 × 960 surface and filters the light before reducing each bloom level. The portable app uses the CPU renderer. Save a study as RON to preserve the parameter values and display mode. The ordered values follow the controls in [the catalog](../crates/studies/src/catalog.rs). A study is distinct from a component-list bench.

## Measuring a scene

On Mac press **⌘K** to search for a tool, or use **Lab → Measure & Annotate**. Drag a ruler between points. For an angle, click the vertex followed by a point on each ray. With Annotation, click where you want the label, type up to 80 characters and press **Return** to save it. **Esc** cancels the edit. **Done** or **Esc** returns to the scene without clearing marks. The strip can undo a point, remove the last mark or clear all marks.

The optical bench reports millimeters in the bench plane. Its snap grid also aligns components during placement and dragging. Other rulers show projected distances as a percentage of image width. Angles are measured in the displayed plane. In live 3D scenes the overlay stays on the image as the camera moves. Pause first to compare a single frame. Use the inspector for physical quantities in magnified, projected and schematic scenes.

Choose **Lab → Physics Guide** for the idea behind the experiment and a prediction to test. In studies and live simulations, use the slider under **Try it** to test the prediction. The sliders menu beside it lets you pick another parameter. Expand **Model and limits** to see the assumptions, or follow the source link to read the calculation. **Controls** returns to the inspector. [Share a setup](site.md#shared-setups) to preserve your annotations.

## Light & Matter

[Explore 24 atomic, molecular, astronomical and semiconductor studies](light-matter.md). Follow the same spectrum from a glowing gas to a photodiode or compare the signatures of atoms in a stellar atmosphere.

## Twelve experiments to try

[Follow the visual guide](flagships.md) to explore the ten new studies and the Crossed and Chaos comparison views.

## Physical systems

[Explore 44 studies](physical.md) across classical mechanics, solid mechanics, statistical mechanics, thermodynamic systems, surface physics and granular physics. Drag horizontally for the first control and vertically for the second. Start with **Stress and strain** to see how a hole concentrates stress.

## Parameter maps and projects

![RF phase and compression map with a live seeded FEL preview](explore.png)

On macOS, press **⌘F** to search the full catalog. Use **All experiments** to narrow the sidebar to guided studies, optical benches or simulations. Control-click an entry to favorite it. The star and clock show favorites and the last 12 experiments across workspaces. In the portable app, open **Experiments…** to search or browse by topic.

On Mac, click a parameter value to type a number within its range, or Control-click it to reset just that parameter. Manual edits use the slider increments. Scans retain continuous values for fractional controls.

1. Open **Accelerator** and press **⌘E**. The default sweep samples RF phase and R₅₆ around the active settings. The span is a fraction of each control’s full range, shifted to stay in bounds. Choose **None** for Y to see a single curve. Stop cancels after the current row.
2. Choose peak current, cold gain length or scaled FEL power. Color runs from the lowest value to the highest on this map. Hover to preview the corresponding experiment, click to pin a sample and choose **Apply point** to load it. Closing the sheet leaves the original setup intact.
3. Set a goal. **Find best** ranks the sampled cells. **Robust** optimizes the worst score one grid step in either direction, including diagonals. Edge cells lack a full neighborhood. Orange slashes mark model warnings. Flagged points remain inspectable and appear in CSV, but are excluded from ranking and yield.
4. Choose **Test tolerances here**. Set the target and absolute tolerance in the result’s units. Each selected control receives independent noise. The percentage of full range specifies a Gaussian standard deviation or uniform half-width. Draws outside the control range are resampled. Integer controls round to whole values, so samples can repeat. The seed reproduces the trials. Pearson r measures linear association only. Treat the reported fraction as an estimate conditional on the unflagged trials.
5. Use **Save run** to keep the setup, selected point, model revision, seed, grid, results and warnings. Choose **Export** for CSV or a replay recipe. The recipe contains inputs for recomputation. It omits interface state, targets and stored results.

The folder beside **New Bench** opens **Projects** (⌘J). Create a project before saving a run to group it with related setups. **Save variant** captures any optical bench or guided study. Open a copy, edit it and save again to branch. **Results** reopens a saved map. The ellipsis menu pins a baseline for comparison in the same study and display mode. Matching plot labels and limits share a vertical range with a dashed reference curve. Images can still have independent physical scales. The library lives in `~/Library/Application Support/Phaseglass/Projects.json`. Use ⌘S for a standalone RON file.

Interactive maps and projects are native Mac tools for this release. Both builds can replay an [example compression scan](../experiments/compression.json) or an exported recipe without opening a window.

```sh
cargo run --locked --release -- --replay experiments/compression.json > compression.csv
```

## Coupled physics and circuits

- **[Focus drift](../experiments/studies/focusdrift.ron).** Sweep time through pump shutoff. Absorbed power heats the finite-volume plate. Thickness times volumetric heat capacity sets the heat capacity per area. The central slice imposes phase 2π ΔT (dn/dT) thickness / wavelength on a 532 nm probe. A one-dimensional Fresnel integral propagates it through a 200 mm cylindrical lens. The plotted peak is the largest on-axis sample over 160–240 mm. A boundary maximum can lie outside this window. The left view shows 2 K contours or wrapped phase. The green field uses nonlinear brightness. The model assumes a thin, depth-uniform window and omits distortion from mechanical stress and surface motion. See [RP Photonics on thermal lensing](https://www.rp-photonics.com/thermal_lensing.html).
- **[Driven solenoid](../experiments/studies/rlc.ron).** Tune the steady series RLC drive through resonance. The ideal air-core coil has a length of 40 cm and a radius of 2 cm. Inductance determines the winding density. Scrub time to see the current, field polarity and trajectory of a positive test ion. The midpoint integrator includes the induced azimuthal electric field and stops at the bore wall. Phasors show the resistive, inductive and capacitive drops in white, blue and amber. See [OpenStax on series AC circuits](https://openstax.org/books/college-physics/pages/23-12-rlc-series-ac-circuits).
- **[RF cavity](../experiments/studies/rfdrive.ron).** Change the arrival time, loaded Q and drive detuning to sample a filling cavity. The constant-drive complex envelope uses an amplitude time constant of Q/(πf) at 2.856 GHz and ignores beam loading. Cells illustrate a π mode. **Send to accelerator** copies voltage and phase at the chosen time into a fresh seeded FEL workspace. Values outside 80–210 MV or −25° to 30° are rejected. Use Undo to return to the cavity. See the [DESY envelope model](https://flash.desy.de/sites2009/site_vuvfel/content/e403/e1644/e1559/e1560/infoboxContent1581/tesla2003-21.pdf#page=7).

## Scene tools

- **Playback.** Click the parameter beside Play, select a speed and use **Set start here** and **Set end here** to limit the sweep. Disable **Loop** for a single pass. Use **Full range** to clear the marks.
- **Compare.** Pin the current frame with the split rectangle. Change a parameter and drag the divider. The ellipsis menu can restore, update or swap the pinned setup. Framing is shared. Some plots independently fit their own data, so compare numeric results when the reported axis spans differ.
- **Camera.** Pinch or use the ellipsis menu to zoom. Option-drag to pan. Use **Reset camera** to return. Drag directly to orbit supported 3D scenes. Press ⇧⌘P to present and Escape to return.
- **Sections.** Use the horizontal split icon in a thermal or field study, then drag vertically to sample a row. In Camera lens, Caustics and Reflecting telescope the same tool moves the sensor horizontally and shows the corresponding intersection pattern.
- **Export.** The ellipsis menu exports the current unframed scene to PNG. On Metal devices this is a 3840 × 1920 reconstruction. Extra pixels improve presentation, without adding numerical precision. Save the RON experiment to preserve solver inputs, stroke, section and tracking choice. Zoom, comparison and playback marks are temporary.

In the portable app, use **In**, **Out** and **Full** beside playback, **Pin** and the comparison slider, **Fit** for camera reset, and Alt-drag to pan. PNG export and reference swapping are macOS tools.

## Electromagnetism

![Pinned opposite charges compared with two positive charges](compare.png)

- **Electric charges.** Drag either charge. Pin the frame and reverse the sign of the second charge. Field curves follow the normalized electric field. The potential uses a 3 mm softened Coulomb kernel. The projected arrows indicate direction, with brightness and background color for visualization.
- **Magnetic dipole.** Drag to rotate the moment. A 10 mm regularized core keeps the field finite. The field is the curl of the softened dipole vector potential.
- **Solenoid.** Drag to resize the windings. The field is a numerical Biot–Savart integral over circular filaments. The 1 mm sampling grid and finite quadrature limit accuracy close to a wire. Field-line spacing is illustrative in all three diagrams.
- **Cyclotron orbit** and **Crossed fields.** A nonrelativistic proton follows an analytic trajectory. In crossed fields choose 100 mT, 2.5 kV/m and 25 km/s. The launch speed equals E/B, so the transverse oscillation disappears. Compare with the [uniform-field derivation](https://hibp.ecse.rpi.edu/~connor/education/plasma/PlasmaEngineering/PhysicsofPlasmas.pdf#page=22).
- **Induction.** The coil sees uniform axial flux. The voltage equals the negative time derivative of the flux linkage. Switch to Phase to compare one normalized cycle. The winding diagram shows at most 16 turns. See [OpenStax on induction](https://openstax.org/books/college-physics/pages/23-2-faradays-law-of-induction-lenzs-law).
- **Penning trap.** Open the [proton example](../experiments/studies/penning.ron) and scrub time. The solution combines axial, modified cyclotron and magnetron motion in an ideal quadrupole potential with uniform axial magnetic field. See [Richerme, chapter 2](https://cfp.physics.northwestern.edu/documents/2012_Richerme_Phillip.pdf#page=30).

## Thermodynamics

![A painted heat source with a movable horizontal temperature section](paint.png)

In [Paint with heat](../experiments/studies/paint.ron), drag in Temperature or Heat flow to replace the sample path. Sweep **Time** from zero past **On time** to see the source switch off. Each new stroke replaces the previous path. A stationary source uses a single point. The path is traversed in sample order.

**Material interface** gives the two sides different diffusivities. **Pulse and cool** adds a pulse interval, a linear loss rate and edge clamping. Zero period means continuous power. Pulses deposit each interval’s energy at the start of that interval. **Thermal expansion** reports local free strain from the coefficient of expansion and temperature rise. Relief exaggerates height logarithmically. It does not calculate mechanical deformation or stress.

The [plate solver](../crates/thermodynamics/src/lib.rs) advances a 40 × 20 mm sheet on a 160 × 80 finite-volume grid, with areal heat capacity 200 J/(m² K). Neighboring cells share equal and opposite fluxes. Conductivity at a face uses the harmonic mean for the two materials, following the [finite-volume diffusion treatment in MOOSE](https://mooseframework.inl.gov/source/fvkernels/FVDiffusion.html). Edge clamp 0 means insulated edges and 1 holds them at ambient. The Gaussian is normalized over the plate even near an edge. Warm colors encode increasing temperature rise or strain, with nonlinear compression at the bright end. Use the plotted values for quantitative comparison.

## Accelerator

![RF phase, compression and the resulting seeded pulse in Phaseglass](accelerator.png)

Choose **Particle beams → Accelerator** on macOS or **Experiments → Accelerator** in the portable app. You can also open the [linked example](../experiments/studies/accelerator.ron) directly.

```sh
cargo run --release --locked -- experiments/studies/accelerator.ron
```

The stage selects the controls and diagnostics. The whole machine runs on each edit. The output menu keeps the upstream settings when you change FEL studies. On macOS, choose **Use standalone FEL** to return to independent controls, or **Link accelerator** in any standalone FEL to start with the default machine. The portable app has an **Accelerator** toggle. Saving stores the active output, its parameters and display mode, and the complete line in one RON file.

### Follow a bunch

![A selected particle highlighted across the gun, linac and compressor](tracking.png)

Click a point in any of the three phase portraits or choose **Follow a bunch** in the FEL menu. Drag the packet along the machine or press Space. The cursor is a schematic lattice position. The RF and compressor maps are discrete. A ring marks the selected sample and the warm points mark nearby initial particles. The transverse curves are calculated RMS envelopes. At the undulator entrance the highlight switches to samples contributing to the selected current bin. The collective FEL calculation resamples the beam, so individual particle identities end there. Return to the FEL output from the same menu.

### More accelerator studies

**FODO channel** propagates the beam through six alternating quadrupole pairs using first-order drift and thin-lens maps. **Beam steering** adds a Q3 displacement and a Q5 angular correction. Try correcting the exit offset without changing either beam width. See the [CERN lattice notes](https://cas.web.cern.ch/wp-content/uploads/2026/07/holzerlatticecells.pdf#page=9).

![Uniform-bend storage ring with tangent radiation](ring.png)

In [Storage ring](../experiments/studies/ring.ron), drag around the orbit. The circle is fitted to the viewport. The gold tangent shows the emission direction. Radius and revolution frequency use relativistic momentum and speed. The ultrarelativistic loss estimate assumes constant total energy with ideal RF compensation. At 1.9 GeV and 4.2 m radius the model gives about 275 keV per turn, matching the [Berkeley Lab example](https://www2.als.lbl.gov/als_physics/Fernando/USPASJan2023/Lectures/Simon/USPAS_Winter2023_17_Synchr_Rad.pdf#page=17). These three studies are independent of the linked linac.

### Three things to try

1. In **RF linac**, sweep phase through zero. Compare the slopes of the three phase portraits. Each shares the same arrival-time axis, with the bunch head at left. Vertical position shows energy offset with a separate scale per plot. The labels give RMS duration and RMS energy spread.
2. With the original settings, change **Compressor → R₅₆** from −49 mm to zero. Peak current falls from 212.9 A to 66.5 A and cold gain length rises from 17.7 cm to 26.0 cm. The on-axis resonance stays at 421.3 nm. Select **SASE → Evolution** to see how radiation builds up along the undulator. In the pulse and evolution plots, the longitudinal coordinate increases toward the head. The caption reports the visible time span.
3. In **Focusing**, sweep the first quadrupole. The blue and amber curves show RMS horizontal and vertical sizes along the transport line. Watch how changing the final drift alters the spot area, Pierce parameter and gain length. The single-electron trajectory depends on energy and undulator settings. Use a collective output to see the effects of current and spot area.

### Model and limits

The [accelerator solver](../crates/accelerator/src/lib.rs) starts at the gun exit with 8,192 equal-charge samples of a Gaussian bunch. It uses z = −cΔt and a 2.856 GHz sinusoidal energy kick V cos(φ − 2πfz/c) in MeV for V in MV. The compressor maps z to z + R₅₆ Δp/p. An initially round transverse waist propagates through a 0.35 m drift, a pair of thin quadrupoles of effective length 0.10 m, and adjustable drifts. Geometric emittance is normalized emittance divided by βγ. For background see the [LCLS-II design report, chapter 7](https://www.slac.stanford.edu/pubs/slacreports/reports09/slac-r-1092.pdf#page=208).

The [FEL handoff](../crates/studies/src/line.rs) deposits charge into 96 longitudinal bins. Each bin supplies current, mean energy and residual RMS spread after removing its linear chirp. The on-axis carrier tracks the mean energy of the entire bunch. Undulator and Wavelength tuning count complete periods, showing at most the first 12 in the magnified trajectory. Observation angle changes the tuning result independently of the on-axis readout.

For the collective models we use peak current, the planar Bessel coupling and σₓσᵧ in place of the round-beam σₓ² in [Huang et al., equations 1 and 2](https://www.slac.stanford.edu/pubs/slacpubs/12750/slac-pub-12858.pdf#page=3). The cold 1D power gain length is λᵤ/(4π√3ρ). The energy unit is ρ times mean total electron energy. The scaled distance is 4πρL/λᵤ. Microbunching samples the peak-current slice. Seeded FEL and SASE use 48 representative particles per occupied bin and weight the field source by local current relative to peak. Light slips toward the head by λᵣ/(4πρ) per scaled unit. Interpolation on the open grid can smooth sharp features. The pulse view zooms to the signal while the Fourier transform and mean power use the entire 256-cell grid.

A notice appears when the gain calculation stops at 18 scaled units or slippage can carry light beyond the grid. The plots show scaled power. Shot noise depends on the simulated particle count. This educational model omits gun emission dynamics, space charge, wakefields, coherent synchrotron radiation, transverse radiation propagation and absolute power calibration.

## Free-electron lasers

![Simulated radiation power growing along a bunch in the SASE experiment](sase.png)

Open the [SASE example](../experiments/studies/sase.ron) or run it from the project root.

```sh
cargo run --release --locked -- experiments/studies/sase.ron
```

- **Undulator** and **Wavelength tuning** use the planar fundamental λ = λᵤ(1 + K²/2 + γ²θ²)/(2γ²), with γ from kinetic energy. The transverse excursion is Kλᵤ/(2πγ). The motion is magnified and the spectral line is the ideal finite-period envelope. Vary energy with K fixed, then compare the wavelength shift to the change in γ.
- **Microbunching** tracks phase and scaled energy in a single slice. The density view repeats that slice over three cycles. Look for electrons collecting in phase and the corresponding rise in bunching.
- **Seeded FEL** injects a Gaussian field into an initially phase-balanced bunch. **SASE** starts from zero field and reproducible random phases. Change *Shot* and compare the pulse, spectrum and evolution views. In Evolution the horizontal axis spans the bunch and the vertical axis advances down the undulator. The color runs from weak blue to stronger amber. The plotted power is averaged over the full window.

The [scaled 1D model](../crates/studies/src/fel.rs) integrates dθ/dz = p, dp/dz = −2 Re(A exp(iθ)) and the field source ⟨exp(−iθ)⟩. A symmetric drift and exchange step conserves mean p + |A|² locally. The standalone time-dependent model shifts the field one sample per full step across 256 slices with 64 macroparticles each. The single-slice study uses 1,280. The spectrum is a discrete Fourier transform of the complex field. Pulse and spectrum are peak-normalized. At zero distance an unseeded field is dark.

In standalone mode the collective experiments take dimensionless distance, detuning and energy spread directly. Link the [accelerator](#accelerator) to compute them from a shared electron bunch. See [A Review of High-Gain Free-Electron Laser Theory](https://www.mdpi.com/2218-2004/9/2/28).

## Gaussian optics

**Laser waist** and **Beam telescope** propagate the complex beam parameter through free space and ideal thin lenses. The general beam-quality control uses an effective wavelength M²λ for the second-moment envelope. **Optical resonator** uses a symmetric two-mirror cavity. **Astigmatism** treats the two axes separately. **Laser modes** evaluates normalized Hermite polynomials times the Gaussian envelope at the waist. The transverse scale is magnified and widths use the 1/e² intensity radius. See the [University of New Mexico cavity notes](https://dielslab.unm.edu/sites/default/files/astigmatism.pdf).

## Coherent fields

**Michelson** shows equal-inclination fringes. The visibility control affects time-averaged intensity. Phase and real-field views show the coherent component. **Mach–Zehnder** sums complex amplitudes through unitary splitters. **Polarization** uses Jones vectors for an ideal retarder and analyzer. **Optical vortex** evaluates the radial-order-zero Laguerre–Gaussian waist field.

**Diffraction grating** propagates the aperture with a 4,096-point scalar angular spectrum and compares it to the analytical far field. **Holography** records two point-like line sources against a tilted reference and propagates the replayed wave. Both are one-dimensional periodic simulations with 0.5 µm pitch. Sampling and wraparound can affect fine structure. See [TU Delft’s scalar diffraction chapter](https://interactivetextbooks.tudelft.nl/interactive-optics/content/Chap6_Diffraction/DiffractiveOptics_2022_01Clean.html).

## Light and matter

**Laser heating** and **Pulse comparison** integrate a Gaussian heat kernel on an infinite sheet with areal heat capacity 200 J/(m² K). Pulse exposure uses instantaneous deposits at the start of each cycle. **Thermal lens** uses the temperature curvature at the axis of a 0.1 mm sheet with diffusivity 2 mm²/s. **Kerr lens** uses the on-axis curvature of a thin intensity-dependent phase plate. Both propagate a 532 nm probe with the Gaussian solver. **Frequency doubling** integrates two lossless normalized amplitudes, including pump depletion. The coupling and mismatch are prescribed independently of wavelength. The models omit damage, material limits and thermal expansion.

## Spatial optics

Drag a bundle or surface to orbit its orthographic view. **Water droplet** follows one internal reflection through a dispersive sphere. **Camera lens** traces a spherical singlet and excludes rays undergoing total internal reflection from the spot. **Caustics** estimates transmitted density through a glass ball. **Reflecting telescope** uses a 100 mm parabolic primary. **Fiber modes** displays a scalar, ideal parabolic-index approximation. Spot diagrams are centered and auto-scaled. Geometrical crossings have no diffraction-limited spot size.
