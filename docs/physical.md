# Physical systems

Phase VII adds 44 guided studies. Find a study with **⌘F** on Mac or open **Experiments** in the portable app. Drag right to increase the first parameter, up to increase the second. Option-drag pans on Mac. Use the inspector to adjust one variable at a time. Press Space on Mac or use Play in the portable app to sweep a control.

![Photoelastic fringes around a hole and a crack tip, gyroscopic precession, hourglass discharge, blackbody spectrum and soap-film interference](physical.jpg)

## A first experiment

```sh
cargo run --release --locked -- experiments/studies/photoelasticity.ron
```

Start with **Stress and strain**. Set the tension to 12 MPa and watch the colored fringes crowd around the hole. Switch from Photoelasticity to Stress. The peak hoop stress is 36 MPa. Double the thickness and switch back. The optical delay doubles while the predicted stress stays the same.

The [Kirsch solution](https://www.fracturemechanics.org/hole.html) describes one circular hole in an infinite plate. The optical view uses three wavelengths and ideal circular polarizers. Changing the load angle rotates the stress field. Try −12 MPa. The hoop stress changes sign, but the fringe intensities stay the same.

## Experiments

Each row lists the study name and the horizontal and vertical drag controls. Other parameters and the model limits are in the inspector.

### Classical mechanics

| Study | Horizontal | Vertical |
| --- | --- | --- |
| Double pendulum | Time | Upper angle |
| Gyroscopic precession | Time | Spin |
| Spinning tops | Time | Axial spin |
| Ballistic motion | Flight | Angle |
| Elastic collisions | Time | Target mass |
| Rolling bodies | Time | Slope |
| Angular momentum | Time | End radius |
| Brachistochrone | Time | End parameter |

Try **Double pendulum** with two slightly different release angles. The trace is integrated from rest on every seek. The rotor studies compare steady precession under gravity with torque-free motion. The track races hold each bead at its finish.

### Solid mechanics

| Study | Horizontal | Vertical |
| --- | --- | --- |
| Stress and strain | Axial stress | Radius |
| Beam bending | Load | Depth |
| Buckling | Load fraction | Initial bow |
| Fracture propagation | Cycles | Stress range |
| Elastic deformation | Shear stress | Shear modulus |
| Torsion | Torque | Radius |
| Impact deformation | Contact | Speed |
| Mechanical resonance | Frequency | Damping ratio |

In **Fracture propagation**, the calculation stops at the critical stress intensity. It uses cyclic fatigue growth for a central crack. The Photoelasticity view isolates the [leading elastic field](https://www.arma.org.au/wp-content/uploads/2017/03/mechanics-of-solids-and-fracture.pdf#page=96) at the right tip. It omits yielding and tapers at 200 µm. Crack opening and deformation views magnify small displacements. The impact study is a spring model of reversible contact.

### Statistical mechanics

| Study | Horizontal | Vertical |
| --- | --- | --- |
| Brownian motion | Time | Radius |
| Molecular gas | Time | Speed |
| Maxwell–Boltzmann distribution | Temperature | Molar mass |
| Entropy and mixing | Time | Speed scale |
| Diffusion | Time | Diffusivity |
| Ising model | Sweeps | Temperature |
| Phase transitions | Heat | Mass |
| Random walks | Steps | Bias |

Use the same seed to compare particle histories. In **Ising model**, change the field after a low-temperature run and watch the domains respond to a replay from the same initial spins. A sweep is one attempted update per site on average. **Phase transitions** uses an equilibrium ice and water mixture.

### Thermodynamic systems

| Study | Horizontal | Vertical |
| --- | --- | --- |
| Carnot engine | Cycle | Hot |
| Stirling engine | Cycle | Hot |
| Refrigeration | Cold | Hot |
| Heat pumps | Time | Outdoor |
| Adiabatic compression | Compression ratio | Initial temperature |
| Blackbody radiation | Temperature | Probe |
| Radiative equilibrium | Distance | Albedo |

Compare the two engines with matching reservoirs and expansion ratios. Set Stirling recovery to 100% to reach the reversible efficiency. Each leg occupies a quarter of the playback range independently of the time a real engine would take.

### Surface physics

| Study | Horizontal | Vertical |
| --- | --- | --- |
| Droplet collision | Time | Closing speed |
| Capillary action | Radius | Contact angle |
| Soap films | Separation ratio | Thickness |
| Surface tension | Radius | Tension |
| Wetting | Contact angle | Volume |
| Rayleigh–Plateau instability | Time | Wavelength |
| Marangoni flow | Time | Gradient |

Take **Capillary action** through 90° and watch rise turn into depression. **Droplet collision** joins the drops instantly and then uses the [quadrupole oscillation frequency](https://dl.tufts.edu/downloads/wp9890481?filename=pk02cr26q.pdf#page=67). **Rayleigh–Plateau instability** stops amplitude growth before nonlinear breakup. The film assumes the stable catenoid branch.

### Granular physics

| Study | Horizontal | Vertical |
| --- | --- | --- |
| Sand piles | Deposits | Source |
| Avalanches | Iterations | Repose |
| Hourglass flow | Time | Orifice |
| Granular segregation | Time | Percolation |
| Impact craters | Time | Speed |
| Jamming transitions | Packing fraction | Size ratio |

**Impact craters** integrates disk contacts. **Jamming transitions** measures residual compression after relaxation. Sand and avalanche profiles conserve cross-sectional area. **Granular segregation** evolves [local size fractions](https://personalpages.manchester.ac.uk/staff/nico.gray/Papers/JFM_652_2010.pdf#page=6). The hourglass uses a bulk discharge law. Grain positions in the continuum models illustrate the computed profiles.

## Reproduce the checks

```sh
cargo test --locked -p studies physical::
cargo test --locked -p studies presets_and_extremes
cargo test --locked -p studies catalogue_scans
FULLSCREEN=1 SCENES=study-stress,study-pendulum,study-crater scripts/benchmark-fps.sh
```

To audit all 44 on Mac, run the following from the repository root with an active display. Add `RENDERING=technical` for the other grade. See the [benchmark guide](performance.md) for the separate GPU completion measurement.

```sh
scenes=$(sed -n '/^\/\/ Flagship experiments/q; s/^interactive!(\([a-z]*\),.*/study-\1/p' crates/studies/src/catalog.rs | paste -sd, -)
FULLSCREEN=1 SCENES="$scenes" scripts/benchmark-fps.sh
```
