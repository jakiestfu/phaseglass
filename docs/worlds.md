# Simulations

On Mac, press **⌘F** to search across the lab and live simulations. Choose **All experiments → Simulations** to browse only live experiments. **⌘L** switches between the active simulation and your lab document. Open **Gallery** for live previews. Hover over a tile to animate it, choose **Add Favorite** in the simulation menu to save a simulation in the sidebar’s **Favorites** list, or create a collection and Control-click a tile to add it. Gallery previews run in isolated sessions.

![The Simulations gallery](worlds.png)

## Viewing the whole simulation

The interactive rectangle always contains the full 2∶1 scene at the selected camera zoom. Luminous uses broad color from the current frame around it. Toggle **Ambient surround** in the options menu for a neutral background. The light outside the field is decorative and excluded from pointer input, measurements and exports. Technical uses the neutral surround. **⇧⌘P** hides the panels and controls, **Space** pauses or resumes, and **Esc** restores your previous layout. Use the standard Mac full-screen control to expand the window to the display.

![A painted Bessel aperture with both sidebars open](ambient-wave.png)

[View Tidal bridges in presentation mode](presentation.png) or [compare the layout with navigation collapsed](magnetosphere.png).

## Retina and motion

In Photon rings and Orbiting flare the native Metal renderer traces every pixel using the same integration step during playback, camera movement and pause. Long paths near the critical curve receive extra samples. This applies to Luminous, Technical and Redshift. The [Retina checks](performance.md#retina-checks) compare these views with the Rust reference. Other relativity experiments also keep the same sampling while moving.

[See Photon rings during a camera drag](orbit.png).

## Five experiments to try next

Choose **Highlights** in the Gallery to find the five original experiments. Choose **New experiments** for their interactive variations.

| Original | New experiment | Try this |
| --- | --- | --- |
| Tidal bridges | Counterrotating flyby | Run with spin scale −1, then change to +1 and restart. Compare the tails after the first close approach. Speed, tilt and spin set the initial conditions. |
| Photon rings | Orbiting flare | Tilt the disk toward edge-on. Raise the spot radiance, narrow its width and watch the lensed images move around the shadow. |
| Vortex light | Vortex interference | Set winding to three, then drag relative phase to rotate the six petals. Reduce the second beam’s amplitude to fill the dark gaps. |
| Thermal blooming | Pulsed thermal blooming | Set the period to 48 ticks. Compare optical power and temperature during the closed part of each cycle. |
| FEL beamline | FEL pulse compressor | Start with zero dispersion, add chirp, then sweep dispersion. The exit gain compares peak power at the output to the incident peak in a periodic time window. |

![Photon rings rendered by Phaseglass in Luminous mode](photon-rings.png)

[Compare the Technical view](photon-rings-technical.png) or [see Tidal bridges](tidal-bridges.png).

**Luminous** uses the ray positions, frequency shifts and projected particle densities to place visible detail. The gas texture, dust, star colors and glow are illustrative. The compact stellar cores, faint wings and brightness-dependent diffraction spikes take visual cues from [Roman’s Galactic Center imagery](https://science.nasa.gov/missions/roman-space-telescope/nasas-roman-reveals-milky-way-heart-home-of-monster-black-hole/). This is an illustrative point-spread function. It has no detector calibration. **Technical** removes the decorative layers in astronomy scenes and keeps the same simulation state. The Redshift display encodes the frequency shift directly. Toggling rendering mode while paused leaves the tick and rewind history unchanged.

## First flights

- **Tidal bridges** opens on two inclined galaxies. Drag across a disk and release to launch a massive body. The drag sets its velocity in the camera plane. Adjust mass and speed before launch. Follow the newest body, switch to Orbit, then rotate the encounter. Rewind to try another approach.
- **Light sculpture** starts with a source, thin lens and screen. Select Move, drag an element near its center and adjust depth, yaw and pitch. Add a mirror with **+**. Switch to Plasma lantern to slice a reconstructed volume, paint charge and stir the cloud.
- **Vortex light** shows the pupil on the left and the sampled Fourier plane on the right. Paint a phase defect. Drag across the right half to select a Fresnel observation distance. The two planes use independent intensity scales. Change winding to see the dark core split or disappear.
- **Quantum slits** launches a packet toward two openings. Pause, paint a potential across one slit and compare the outgoing probability currents. Use Erase for painted potentials. It preserves the preset barrier. Packet injection renormalizes the combined state.
- **Thermal blooming** feeds optical power into heat, then heat into refractive index. Disconnect the heating link, restart and compare the ray fan. Use Heat shimmer to bend light through a moving plume. In Adaptive mirror, raise correction to pre-steer the incident rays.
- **FEL beamline** connects the accelerator to the seeded FEL and dispersive propagation. With an accelerator study open in the lab, choose **Use current accelerator** to copy its six stages. RF phase, voltage, compression, undulator strength and length remain editable here. Horizontal position represents retarded time, vertical position represents downstream distance.
- **Continuum onset** shows the pulse and its spectrum side by side. Drag vertically to inspect the white profile at a particular propagation distance. Compare with Bright soliton under anomalous dispersion.
- **Photon rings** lets you orbit a Kerr disk, change spin and inspect frequency shift. Frame dragging shows equatorial trajectories. Einstein arcs lets you drag a source behind two lenses.
- **Reconnection** starts with a reversing field. Paint flux, switch to Current and vary resistivity. Try the same perturbation in the Coronal arcade or Magnetosphere.

## Editing and playback

**Space** toggles playback. The step button advances one tick. The speed selector sets ticks per displayed frame. In static experiments Play sweeps a parameter or rotates the camera. Restart retains controls and objects but regenerates the initial state, including brush layers. Restore preset resets the controls too. Rewind restores one retained frame, including its parameters. Control-click it to jump farther back. The history holds 64 frames and discards the later branch when you rewind.

Use **Camera** to capture successive views, then **Fly** to interpolate between them. Pinch to zoom. Camera keys record orientation, pan, magnification and cut plane. Projection in the spatial lab is orthographic. The playback clock for camera motion is independent of solver ticks.

Choose **Empty scene** to build a flow scene. Add jets, heaters, walls, coils or lasers under Elements. Store a layout in the **+** menu and insert it into another compatible scene. The material panel stores one reusable sample. Refractive index varies with wavelength. Diffusion, charge relaxation, mass density and heat capacity use normalized coefficients. Field links operate on entire matching 128 × 64 grids. Optical intensity deposited during one step can drive heating on the next. The links are local to Simulations. The Systems graph in the lab retains its scalar ports.

**⌘S** saves the current configuration, solver state and camera keys as a versioned `.world` project. **⌘O** reopens it paused. Save before switching presets. History, favorites and collections are local to the session or device. The canvas menu exports a 3840 × 1920 PNG with Metal. The CPU fallback produces a 960 × 480 image. Luminous and Technical share the same solution. Display color, exposure and glow are illustrative.

## Model boundaries

| Family | Computation and limits |
| --- | --- |
| Spatial lab | Rays intersect oriented disks in three dimensions. Lenses use paraxial power. Cloud depth is reconstructed from planar fields. |
| Gravity | Softened Newtonian drift–kick–drift integration. Galaxy disks, tidal debris and Trojan swarms are massless tracers. The Roche encounter illustrates stripping without a solid-body fracture or self-gravitating fluid model. |
| Wave optics | Periodic scalar Fresnel propagation and Fourier diffraction on a 256² pupil with 5 µm pitch. Selected Fourier views use zero-padding and cropping. Large distances can wrap. The hologram uses two point waves and a reference. |
| Quantum | Unitary split-step Schrödinger evolution on a periodic 256 × 128 domain. Waves can re-enter from the opposite boundary. Hydrogen uses analytic real orbitals displayed to relative scale. |
| Flow and coupled fields | Projected semi-Lagrangian transport and a planar paraxial ray fan. Smoke rings are sections. The shock tube uses a separate 1D compressible Euler solver. The adaptive mirror uses a first-order gradient estimate. The trap and magnetic bottle illustrate force terms on a continuum. |
| FEL and nonlinear optics | The existing accelerator supplies the scaled FEL. Its complex exit envelope feeds a normalized dispersive line. The separate cubic nonlinear Schrödinger solver includes second- and third-order dispersion and instantaneous Kerr response. Continuum onset omits Raman and self-steepening. Self-focusing is a transverse slice. |
| Relativity | The Kerr solver integrates separated null-ray equations in inverse radius and polar cosine, following [Gralla and Lupsasca](https://arxiv.org/abs/1910.12881). It shades the first disk intersection with an illustrative emissivity and approximate circular-emitter shift. The translucent outer edge admits a second intersection or distant sky. Orbiting flare is a prescribed Gaussian hot spot without light travel time delays. Other scenes use weak thin lenses, special-relativistic aberration or exaggerated linearized strain. |
| Magnetofluids | Planar resistive flux transport, a projected Lorentz force and passive emissivity. This reduced model omits kinetic plasma effects, compressible shocks and radiative transfer. |

## Verification

Run `cargo test -p studies worlds::` for the numerical checks. On macOS, `cargo run -- --previews --worlds` visits every preset. Add `--interaction` to exercise launch, rewind, gallery isolation, snapshot decoding and a Metal export on a smaller selection. These preview commands use a debug build and exit automatically.
