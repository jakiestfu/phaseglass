# Double slit

Open **Wave optics → Double slit** on macOS or choose **Experiments → Double slit** in the portable app. To launch it directly, run

```sh
cargo run --locked --release -- experiments/double-slit.ron
```

![Individual detections accumulating into bands, with a measured histogram and theoretical curve](double-slit.png)

## Three things to try

1. **Waves** — At the default wavelength of 532 nm, slit spacing of 100 µm and screen distance of 1 m, the interference period is 5.32 mm. Halve the spacing and the period doubles. Switch to **Left** or **Right** to see the broad diffraction envelope of one slit. Hover over the detector plot to read position and intensity.
2. **Single photons** — Choose **Both** and **Unmarked**. Clear the detector, then use **+1** to add individual hits. Resume and raise the detection rate to build up the bands. Toggle **Theory** to compare the white curve with the observed histogram. Each is scaled to its own peak. Changing optics starts a fresh exposure.
3. **Which path** — This opens with fully distinguishable paths. Move the marker slider from 100% to 0% to restore interference. At 60% distinguishability, the ideal fringe visibility is 80%. **Single photons** retains the current marker setting. **Waves** returns to unmarked paths.

Saving preserves the optical geometry, source and path settings. Playback, exposure and display preferences are temporary.

## Model and limits

The aligned bench uses a monochromatic, collimated beam with uniform power per transverse metre. The mask has two rectangular slits. The detector uses the small-angle Fraunhofer approximation with spatial frequency x/(λL). Each slit contributes its complex Fourier amplitude. The intensity includes the interference term weighted by the marker overlap √(1 − D²), for equal illumination and pure marker states. Orthogonal markers give the sum of the two single-slit intensities.

The animated wavefronts use enlarged wavelengths and slit dimensions. Read quantitative values from the detector. The solver integrates power over 768 pixels on the finite screen. The simulation samples the horizontal position of each hit from this distribution, conditional on detection. Vertical placement is uniform for display. The rate sets the playback speed independently of laser power. This model does not infer photon trajectories or compute near-field propagation through arbitrary optical systems.

The headless [waveoptics crate](../crates/waveoptics/src/lib.rs) exposes complex fields, rectangular-aperture amplitudes, interference, pixel integration and probability sampling. Other experiments can supply their own power-density function to `Profile::integrate`. The two frontends share [wave animation and exposure state](../src/wave.rs).
