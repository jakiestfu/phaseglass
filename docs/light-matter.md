# Light & Matter

Phase VIII adds 24 studies. On Mac, press **⌘F** to search by title or enter **spectrometer**. In the portable app, use **Experiments**. Both run the same Rust models.

![Phaseglass studies from atomic transitions to semiconductor lasers, ordered by the four groups below](light-matter.jpg)

## Find the same light in three places

1. Open **Emission spectra** and select **Hydrogen**. Look for the red line near 656 nm.
2. In **Stellar fingerprints**, choose **Spectrometer** and set **Reference** to Hydrogen. Increase the hydrogen column. The same wavelengths now appear as dark absorption lines. The markers show reference positions.
3. In **Binary star spectroscopy**, select **Spectrometer**. Play the phase sweep. At zero inclination the two Hα line centers coincide. Tilt the orbit and follow them apart.

For a resolving-power challenge, open the [sodium doublet](../experiments/studies/sodium.ron). Lower **Resolving power** until the pair merges. The two line centers are approximately 0.597 nm apart. The reference uses selected air wavelengths from NIST tables for [sodium](https://physics.nist.gov/PhysRefData/Handbook/Tables/sodiumtable2.htm) and [helium](https://physics.nist.gov/PhysRefData/Handbook/Tables/heliumtable2.htm). **Atomic transitions** uses a vacuum Rydberg calculation, so the central wavelengths differ slightly.

## The shared spectrometer

Twenty-two studies expose a spectral view. **Energy bands** and **P–N junction** have electronic views instead. In a scene, drag right and up to change the first two controls. In **Spectrometer** and **Compare**, horizontal dragging scans the full source range and vertical dragging adjusts resolving power. Zoom follows the probe. The readout gives the requested wavelength and the density at the nearest sampled bin. The line trace is linear. The color strip uses square-root intensity. A nearly flat continuum gets an expanded trace when labeled.

**Reference** selects an element or molecule. **Compare** places the reference underneath the measured spectrum on the same wavelength axis, with independent vertical scales. **Original** shows the same light before instrumental blur, still sampled at the same pixel spacing. Empty regions mean there are no lines in the displayed range. A second linked spectrum takes precedence over the reference trace. Reference ticks remain available.

The instrument uses a Gaussian response with full width at half maximum λ/R. The display approximates each line independently and includes a finite bin width. Overlapping filters are multiplied. Intensities, emission strengths and color mappings are illustrative. UV, infrared and microwave light use false color. Finite sampling can hide very narrow features. Use the zoom control to resolve them.

## Connect a source to a detector

Save your current system first. On Mac press **⌘G**, then **File → Emission → Gas → Photodiode**. The center node compares filtered hydrogen light with the original lamp. Select the detector and note its current. Set the gas optical depth to zero, then check the current again.

- Choose **Output → Spectrum** on a source and select a destination. **Incident light** drives absorption, infrared spectroscopy, cosmological redshift, exoplanet atmospheres, the photoelectric effect, photodiodes or solar cells. It supersedes the local source settings. **Comparison spectrum** supplies the second trace without altering the first.
- **Blackbody radiation** and **Stellar evolution** also supply thermal spectra over 150–6,000 nm. **Undulator** and **Wavelength tuning** supply a Gaussian approximation to their main radiation lobe. Their own plots retain the finite-train envelope.
- Light carries relative spectral shape and attenuation. The detector's power or irradiance control sets the unfiltered input level. For an absolute LED power change, also connect **Power · mW** to **Power** on the photodiode. A spectral wire has no separate delay or gain. Instrument zoom, resolution and color grading do not change downstream physics.
- **Open study** takes a snapshot, including the incident and comparison spectra. A RON save preserves that snapshot. Use **Detach linked spectra** to resume standalone settings. The Systems JSON file preserves the live graph.

## Model guide

| Atomic physics | What to try |
| --- | --- |
| Atomic transitions | Change the upper hydrogen level. The blue and violet lobes illustrate the two signs of a 2p orbital. Flight and level spacing on screen are schematic. |
| Emission spectra | Compare selected H, He and Na lines at the same width. |
| Absorption spectra | Sweep gas optical depth. Transmission at an isolated line center falls exponentially. |
| Photoelectric effect | Increase the retarding bias until the electrons stop reaching the collector. Collection is an ideal step. |
| Zeeman effect | Vary field strength and viewing angle for a normal triplet. |
| Stark effect | Split the hydrogen n = 2 manifold in the [linear Stark limit](https://www.afs.enea.it/apruzzes/Spectr/Stark/strong.html). |

| Molecular physics | What to try |
| --- | --- |
| Molecular vibrations | Rotate the projection of [three CO₂ normal modes](https://cccbdb.nist.gov/exp2x.asp?casno=124389&charge=0). The trace marks mode frequency even for the infrared-inactive symmetric stretch. |
| Infrared spectroscopy | Compare water and CO₂ fundamentals. Bands are simplified envelopes. |
| Raman scattering | Heat a single mode and compare the Stokes and anti-Stokes lines. |
| Fluorescence | Sweep nanosecond delay after excitation. Set delay equal to lifetime for 1/e emission. |
| Phosphorescence | Vary the slow fraction of two independently decaying populations. |
| Molecular rotation | Change the lower rotational quantum number of a [rigid CO rotor](https://webbook.nist.gov/cgi/cbook.cgi?ID=C630080&Mask=101B). |

| Astrophysical spectroscopy | What to try |
| --- | --- |
| Stellar fingerprints | Compare selected absorption depths against an ideal thermal continuum. |
| Binary star spectroscopy | Change orbital inclination for equal-mass stars. The line model excludes eclipse and beaming. |
| Exoplanet transits | Change impact parameter and radius. The light curve integrates circular annuli with linear limb darkening. |
| Exoplanet atmospheres | Compare a five-scale-height absorbing annulus with the [Webb transmission spectrum of WASP-39 b](https://science.nasa.gov/asset/webb/exoplanet-wasp-39-b-nirspec-transmission-spectrum/). The illustrative bands are independent of that data. |
| Emission nebulae | Isolate Hα, O III and S II in a procedural projected gas shell. Colors are mapped by channel. |
| Cosmological redshift | Vary 1 + z to stretch the wavelength scale. The spectrum omits cosmological dimming. |

| Semiconductor physics | What to try |
| --- | --- |
| Energy bands | Reduce atomic spacing and increase site count in a two-orbital tight-binding chain. |
| P–N junction | Reverse bias widens the depletion region of an abrupt silicon junction. |
| LED | Tune the direct band gap. Emission power uses the specified external quantum efficiency. |
| Photodiode | Scan above the cutoff wavelength of an ideal step-response detector. |
| Solar cell | Find the maximum of the ideal diode power curve. The model uses a 1 cm² cell at 300 K. |
| Semiconductor laser | Cross the threshold and change cavity length to select a different longitudinal mode. |

## Reproduce the checks

```sh
cargo run --release --locked -- experiments/studies/sodium.ron
cargo test --release --locked -p studies physical::light
# Native Mac
cargo run --locked -- --previews --spectra
FULLSCREEN=1 SUITE=light scripts/benchmark-fps.sh
FULLSCREEN=1 RENDERING=technical SUITE=light scripts/benchmark-fps.sh
```

The [frame audit](performance.md) exercises physical edits in the default scene. Set `STUDY_MODE=1` to test the spectrometer and the two electronic views. Use `MEASURE=render` to audit GPU completions separately from visible presentation.
