# Twelve experiments to try

Press **⌘F** in the Mac lab and search by name, or use **Experiments** in the portable app. Drag horizontally to change the first control and up to increase the second. Choose the view beside the study title. You can switch between Luminous and Technical independently of that choice.

![Two optical and mechanical comparisons followed by crystal growth, cloud chamber, ferrofluids, molecular dynamics, levitation, atmospheric scattering, condensate, seismic Earth, stellar evolution and MRI](flagships.jpg)

| Study | Try this | What the model covers |
| --- | --- | --- |
| Stress and strain | Choose **Crossed** and rotate the load. Compare the dark bands with Photoelasticity. | Two fixed linear polarizers reveal principal directions. The circular polariscope isolates retardance. Both use the same plate with a circular hole. |
| Double pendulum | Choose **Chaos** and scrub forward from release. | Two independent integrations start 0.1° apart. The graph in Chaos measures separation of their lower masses. |
| Dendritic crystal growth | Hold deposition constant and adjust vapor. | A [hexagonal snowflake automaton](https://webbox.lafayette.edu/~reiterc/mvp/sfn/index.html) models diffusion and attachment. Steps are dimensionless. The view fits the crystal. |
| Cloud chamber | Select a track and reverse the magnetic field. | Each track follows a projected circular orbit at constant momentum. The particle event and condensation droplets are synthetic. |
| Ferrofluids | Sweep the field ratio through 1. View the growth curve as surface tension changes. | The [normal-field instability](https://edocs.tib.eu/files/e01dd10/584438966.pdf#page=38) determines the threshold and spacing. Three waves with prescribed saturation illustrate the surface above threshold. |
| Molecular dynamics | Increase the initial temperature. Compare the energy drift and interaction patterns. | A periodic 2D Lennard-Jones fluid uses reduced units and a force-shifted cutoff. Display lines indicate proximity. |
| Superconducting levitation | Move the magnet sideways and warm the plane past its critical temperature. | An image dipole estimates vertical equilibrium. A lateral spring approximates pinning, with a prescribed temperature dependence. The plane supports the magnet at its minimum center height. |
| Atmospheric scattering | Lower the Sun and compare **Rayleigh** with **Aerosols**. | Three-band [single scattering](https://elib.dlr.de/86477/1/Collienne_GI_VRAR_2013.pdf#page=3) uses exponential layers. Only the composite sky includes terrain and the solar disk. |
| Bose–Einstein condensate | Set separation to 5 and vortices to zero. Scrub time and change relative phase. | The [2D Gross–Pitaevskii equation](https://epubs.siam.org/doi/abs/10.1137/1.9781611973945.ch3) evolves the field on a periodic grid. Vortices are prepared at release. The rotating elliptical trap can be turned off. |
| Seismic Earth | Set time to 600 seconds and compare **Rays** with **P only**. | Twelve constant-speed spherical shells bend rays. S waves reflect at the liquid core. The [real shadow zones](https://www.usgs.gov/media/images/shadowzonegif) are a qualitative comparison. |
| Stellar evolution | Compare one and twelve solar masses. Follow each track in **H–R**. | [Stellar stages](https://science.nasa.gov/universe/stars/types/) are interpolated along an illustrative mass-dependent track. Stage percentage is not elapsed time. The surface, layers and transition to a remnant are schematic. |
| MRI reconstruction | Set lines to 128 and stride to 1. Raise the stride to 2 and compare the result with **Reference**. | Ideal spoiled gradient echo on a synthetic phantom, center-out [k-space](https://mriquestions.com/k-space--rapid-quiz.html) sampling and inverse FFT. The spin fan illustrates phase dispersion. |

## Reproduce a comparison

```sh
cargo run --release --locked -- experiments/studies/chaos.ron
cargo run --release --locked -- experiments/studies/condensate.ron
cargo test --locked -p studies physical::
```

## Audit the twelve on Mac

Run both commands with the desktop unlocked. Add `RENDERING=technical` for the second grade or `MEASURE=render` for [GPU completion timing](performance.md). The second command selects the third view for the two expanded studies.

```sh
FULLSCREEN=1 SCENES=study-dendrite,study-cloudchamber,study-ferrofluid,study-molecules,study-meissner,study-atmosphere,study-condensate,study-seismic,study-stellar,study-mri scripts/benchmark-fps.sh
FULLSCREEN=1 SCENES=study-stress,study-pendulum STUDY_MODE=2 scripts/benchmark-fps.sh
```
