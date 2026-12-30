#if PHASEGLASS_WEB
import Foundation
#else
import SwiftUI
#endif

/// Keep the short explanation separate from the solver’s precise model limits.
struct Principle {
  let formula, explanation, reading: String
  let experiment: String?
  let reference: URL

  init(_ formula: String, _ explanation: String, _ source: String, _ experiment: String?) {
    self.experiment = experiment
    self.formula = formula
    self.explanation = explanation
    let doc: (String, String)
    switch source {
    case "kerr": doc = ("Gralla & Lupsasca · Kerr light paths", "https://arxiv.org/abs/1910.12881")
    case "nist":
      doc = (
        "NIST · Sodium lines",
        "https://physics.nist.gov/PhysRefData/Handbook/Tables/sodiumtable2.htm"
      )
    case "fel":
      doc = (
        "Huang & Kim · X-ray FEL theory",
        "https://www.slac.stanford.edu/pubs/slacpubs/12750/slac-pub-12858.pdf"
      )
    case "stress":
      doc = ("Kirsch · Stress around a hole", "https://www.fracturemechanics.org/hole.html")
    default:
      let titles = [
        "studies": "Guided studies", "systems": "Fields and waves", "physical": "Physical systems",
        "worlds": "Live simulation models", "light-matter": "Light and matter",
        "double-slit": "Double slit",
      ]
      doc = (titles[source]!, "https://github.com/jakiestfu/phaseglass/blob/main/docs/\(source).md")
    }
    reading = doc.0
    reference = URL(string: doc.1)!
  }

  #if !PHASEGLASS_WEB
  static func sourceFile(
    player: WorldLab? = nil, study: Study? = nil, line: Bool = false, wave: Bool = false
  ) -> String {
    let file: String
    if let player {
      let family = player.id.split(separator: "-").first.map(String.init) ?? ""
      let module =
        switch player.group {
        case "Spatial lab": "space"
        case "Coupled fields": "coupling"
        default: family
        }
      file = "studies/src/worlds/\(module).rs"
    } else if let study {
      let path = study.renderer.split(separator: ":").dropLast().map {
        $0.trimmingCharacters(in: .whitespaces)
      }.joined(separator: "/")
      let module =
        line
        ? "line" : path == "physical/light" ? "physical/light/mod" : path
      file = "studies/src/\(module).rs"
    } else {
      file = (wave ? "waveoptics" : "raytrace") + "/src/lib.rs"
    }
    return "crates/" + file
  }
  #endif

  static let catalog: [String: Principle] = {
    var entries = [String: Principle]()
    func add(
      _ keys: String, _ formula: String, _ text: String, _ source: String = "studies",
      _ exercise: String? = nil
    ) {
      let principle = Principle(formula, text, source, exercise)
      for key in keys.split(separator: " ") {
        let previous = entries.updateValue(principle, forKey: String(key))
        precondition(previous == nil, "Duplicate guide for \(key)")
      }
    }

    // Optics and imaging
    add(
      "waist", "zᵣ = πw₀² / λ",
      "Squeeze a beam into a smaller waist and it spreads out faster. For an ideal beam, halving the waist radius w₀ cuts the Rayleigh range to a quarter.",
      "studies",
      "Keep M² at 1. Change the waist radius from 200 to 100 µm. Watch how quickly the beam spreads before the lens."
    )
    add(
      "telescope", "L ≈ f₁ + f₂",
      "The first lens brings parallel rays to a focus. Put that focus one focal length from the second lens and they leave nearly parallel again.",
      "studies",
      "Set separation to 235 mm with the preset lenses. Move it a little each way. Which setting gives the most parallel beam?"
    )
    add(
      "cavity", "g = 1 − L/R",
      "The mirrors have to bend light back before it spreads too far. With equal radii R, the outer stability boundary lies at a spacing L of 2R.",
      "studies", "Choose a radius of 150 mm. What happens as mirror spacing approaches 300 mm?")
    add(
      "astigmatism", "Δz = |fₓ − fᵧ|",
      "One axis comes to a focus before the other. A spot can look nearly round between the two line images and still be out of focus.",
      "studies", "Move the screen through both foci. Which way does the line turn?")
    add(
      "modes fiber", "N = (m + 1)(n + 1)",
      "Each extra order adds a dark line across the beam. Count the bright patches in the horizontal and vertical directions and multiply.",
      "studies", "Set both orders to one. Can you pick out four bright lobes?")
    add(
      "michelson", "Δφ = 4πΔx / λ",
      "Each arm is a round trip. Moving one mirror by a quarter wavelength changes the light’s path by half a wavelength, enough to turn a bright center dark.",
      "studies",
      "Set arm mismatch to zero and wavelength to 600 nm. Move the mirror from 0 to 150 to 300 nm.")
    add(
      "mach", "P₁ + P₂ = Pᵢₙ",
      "A dark port can be a sign of perfect alignment. When the waves cancel there, they add at the other port.",
      "studies", "Set both splitters to 50%. Shift one arm by 180° and compare the two outputs.")
    add(
      "grating", "d sin θ = mλ",
      "A bright order appears wherever light from neighboring slits travels a whole number m of extra wavelengths. Smaller slit spacing d pushes those angles farther apart."
    )
    add(
      "vortex world:wave-vortex", "Δφ = 2πℓ",
      "Walk a circle around the dark core. Each full turn through the phase colors counts one unit of winding. Reversing the charge ℓ reverses the order of the colors."
    )
    add(
      "polarization", "I = I₀ cos² θ",
      "An analyzer passes the part of the electric field along its axis. For linear light, turning it 45° from the polarization direction passes half the power.",
      "studies",
      "Set retardance to zero. Rotate the analyzer, then add a quarter wave of retardance and repeat."
    )
    add(
      "hologram world:wave-holo", "I ∝ |Eₒ + Eᵣ|²",
      "Two points leave an intricate pattern because their waves mix with a reference beam. Read that pattern at the right distance and the two points come back into focus."
    )
    add(
      "drop", "n₁ sin θ₁ = n₂ sin θ₂",
      "A ray bends twice and reflects once inside the drop. Near the rainbow angle, many neighboring rays leave in almost the same direction.",
      "studies",
      "Move the incoming ray from the center toward the rim. Look for the turn where the exit angle barely changes."
    )
    add(
      "camera", "n₁ sin θ₁ = n₂ sin θ₂",
      "A spherical lens brings the outer rays to a slightly different focus than the inner ones. That leaves a small blur even at the best sensor position.",
      "studies", "Find the smallest spot. Now narrow the pupil and refocus.")
    add(
      "caustic", "I ∝ 1 / A",
      "Light gathers where a bundle of rays squeezes into a small area A. The bright edge traces the envelope of those rays."
    )
    add(
      "reflector", "θᵢ = θᵣ",
      "A parabola sends parallel rays to one focus when they arrive on axis. Tilt the beam and the spot grows a tail. That shape is called coma."
    )
    add(
      "refraction", "n₁ sin θ₁ = n₂ sin θ₂",
      "White light enters the glass at one angle, but each color sees a slightly different refractive index. Here, violet bends more than red.",
      "studies",
      "Turn the prism slowly. Compare the red and violet paths just after the second face.")
    add(
      "guide", "sin θc = nₒᵤₜ / nᵢₙ",
      "Light inside the guide reflects completely above the critical angle. Measure that angle from the normal, a line perpendicular to the wall.",
      "studies", "Increase the launch angle until light escapes through a side wall.")
    add(
      "rainbow", "n₁ sin θ₁ = n₂ sin θ₂",
      "Each beam passes through its own prism. The two fans cross without changing each other. Follow a single color from each source to its detector."
    )
    add(
      "lens world:studio", "1/f = 1/s + 1/s′",
      "A lens bends rays more strongly when its focal length f is short. For a parallel beam the focus lies one focal length beyond the lens."
    )
    add(
      "expander", "D₂ / D₁ ≈ |f₂ / f₁|",
      "A pair of lenses can widen a beam while keeping its rays nearly parallel. The focal length ratio sets the ideal expansion.",
      "studies",
      "Move the second lens until the output rays run parallel. Compare the widths before and after."
    )
    add(
      "mirror world:fold", "θᵢ = θᵣ",
      "A small turn of the mirror makes a bigger change in the beam. Turn the mirror by one degree and the reflected ray swings through two."
    )
    add(
      "split", "Pᵣ = RPᵢₙ",
      "Reflectance R tells you how much power takes the reflected path. The rest continues straight through. Check both detectors before deciding where the light went."
    )
    add(
      "pulse", "Pₐᵥ = Eₚ f",
      "One pulse carries energy Eₚ. Sending twice as many pulses per second doubles the average power. Shorter pulses raise the peak even if the average stays fixed."
    )
    add(
      "mix", "P = Σ Pⱼ",
      "Separate light sources add their powers. Your eye blends the colors, but a spectrum still shows each source at its own wavelength."
    )
    add(
      "magnifier", "Δx ≈ L Δθ",
      "The prism sends each color in a slightly different direction. The diverging lens widens that angle, stretching a small part of the spectrum across the detector."
    )
    add(
      "gate", "T = Pₒᵤₜ / Pᵢₙ",
      "The prism sorts the colors by position. A narrow opening can then pass a small part of the spectrum and block the rest."
    )
    add(
      "slit", "Δy ≈ λL / d",
      "Spread the slits farther apart and the bright bands move closer together. At small angles their spacing grows with wavelength λ and screen distance L.",
      "double-slit",
      "Double the slit spacing d. Then close one slit and look for the broad envelope that remains."
    )

    // Beams and lasers
    add(
      "accelerator undulator resonance", "λᵣ = λᵤ(1 + K²/2) / (2γ²)",
      "Each magnet period λᵤ makes the beam wiggle. On axis, doubling the electron energy at high speed gives roughly a quarter of the original wavelength. A stronger wiggle K shifts it back toward longer wavelengths.",
      "fel")
    add(
      "stage0", "Iₚₑₐₖ = Q / (√(2π) σₜ)",
      "The same charge Q can arrive in a long trickle or a short burst. Halving the duration σₜ doubles the peak current of a Gaussian bunch.",
      "studies",
      "Keep charge fixed. Change the RMS duration from 1 ps to 0.5 ps and compare the current profiles."
    )
    add(
      "stage1", "ΔE = eV cos φ",
      "The bunch rides a radio wave. On the crest it gains the most energy. Off the crest, one end gets a bigger push than the other.",
      "studies",
      "Start at zero RF phase. Try +14° and −14° and compare the slope of the energy distribution.")
    add(
      "stage2", "z′ = z + R₅₆ δ",
      "The compressor gives electrons with different relative energies δ different path lengths. The right setting makes the tail catch the head. Too much sends it past.",
      "studies", "Start with R₅₆ at zero. Move toward negative values and find the shortest bunch.")
    add(
      "stage3", "Δx′ = −x/f",
      "A quadrupole kicks particles harder the farther they are from the axis. The same magnet focuses one direction and spreads the other.",
      "studies",
      "Reverse the first gradient and watch the horizontal and vertical widths trade roles.")
    add(
      "stage4", "x₂ = x₁ + Lx′",
      "A drift is a stretch of empty beam pipe. A tiny slope x′ turns into a visible offset over a long enough distance L.",
      "studies", "Lengthen the final drift. Find where the beam area is smallest at the undulator.")
    add(
      "bunching seeded world:fel-path", "b = |Σ exp(iθⱼ)| / N",
      "Imagine each electron’s phase as a hand on a clock. Scattered hands almost cancel. When they point together, the electrons radiate in step and the light grows.",
      "fel")
    add(
      "sase", "P ∝ |E|²",
      "Even a bunch with no seed has small random clumps. The undulator amplifies those fluctuations, so two shots with identical settings can have different spikes.",
      "fel", "Hold the distance fixed and change only Shot. Compare the tallest spikes.")
    add(
      "heat paint junction cooling", "α = k / (ρc)",
      "Heat spreads fastest when conductivity k is high and the material stores little heat per degree. The diffusivity α combines both effects."
    )
    add(
      "pulses", "E = Pₐᵥ Δt",
      "A steady source and a pulse can deliver the same energy per cycle. The pulse deposits it all at once, so the hottest moment can be much hotter.",
      "studies", "Increase the period and compare temperatures just before and just after a pulse.")
    add(
      "thermal focusdrift world:gas-bloom", "Δn ≈ (dn/dT) ΔT",
      "The center of a hot spot and its cooler edges bend light differently. A temperature gradient can turn a flat window or a patch of air into a lens."
    )
    add(
      "kerr", "Δn = n₂ I",
      "The brightest part of a beam changes the index most. Change the sign of n₂ and the same beam can switch from focusing itself to spreading itself out."
    )
    add(
      "shg", "ω₂ = 2ω₁",
      "Two pump photons supply the energy of one photon at twice the frequency. The new waves have to stay in step along the crystal to build up efficiently."
    )
    add(
      "strain", "ε = α ΔT",
      "A hot patch would expand by a fraction ε if it were free to move. The map shows that local tendency. Actual stresses also depend on how the plate is held."
    )
    add(
      "fodo steering", "Δx′ = −(x − x₀) / f",
      "A quadrupole bends particles toward its own center x₀ in the focusing plane. Move the magnet sideways and it steers the whole bunch as well."
    )
    add(
      "ring", "Bρ = p / |q|",
      "An electron with more momentum p needs a wider turn at the same field B. Its radiation leaves nearly tangent to the orbit.",
      "studies",
      "Change the bend field and compare the reported radius. The drawing always fits the ring to the window."
    )
    add(
      "rlc", "f₀ = 1 / (2π√(LC))",
      "The coil and capacitor take turns storing energy. At resonance their reactances cancel, so the current peaks and the coil produces its strongest field."
    )
    add(
      "rfdrive", "Q = ω₀ U / Pₗₒₛₛ",
      "A cavity with high Q loses little of its stored energy U each cycle. It also takes longer to fill. An early bunch may miss much of the accelerating voltage."
    )

    // Electricity and fields
    add(
      "charges", "E = kq / r²",
      "Double the distance from one charge and its field falls to a quarter. With two charges, the directions matter as much as the strengths.",
      "studies",
      "Give the charges equal size. Compare the field halfway between them before and after flipping one sign."
    )
    add(
      "magnet", "∇·B = 0",
      "Follow a line out of the north pole and back into the south. It continues through the magnet to complete the loop."
    )
    add(
      "solenoid", "B ≈ μ₀ NI / L",
      "Every turn adds a little field inside a long coil. Double the turns N or the current I and the central field roughly doubles."
    )
    add(
      "induction", "ℰ = −N dΦ/dt",
      "The coil responds to how quickly flux changes. At the top of a smooth flux peak, the voltage passes through zero."
    )
    add(
      "cyclotron helix", "r = mv⊥ / |qB|",
      "Only motion across the field feeds the circular orbit. Motion along it carries the particle forward, turning the circle into a helix."
    )
    add(
      "crossed", "v = E / B",
      "For one launch speed the electric and magnetic forces cancel. A faster particle bends one way and a slower one bends the other."
    )
    add(
      "trap", "F = q(E + v × B)",
      "The electric field pushes the proton back along the axis. The magnetic field bends sideways motion into a fast circle whose center drifts much more slowly."
    )
    add(
      "microwave resonator", "2L ≈ mλ",
      "A returning wave reinforces the next one when a whole number of wavelengths fits the round trip. Bright bands mark the parts that build up.",
      "systems")
    add(
      "waveguide", "λc = 2a",
      "The lowest transverse mode of an ideal conducting channel fits half a wavelength across its width a. Narrow the channel too far and the field fades along it.",
      "systems")
    add(
      "crystal", "λ = v / f",
      "Each row of rods scatters a little of the wave. At some wavelengths those reflections line up, leaving very little energy to travel forward.",
      "systems")
    add(
      "evanescent", "E ∝ exp(−κz)",
      "A reflected wave leaves a field that fades into the gap. Bring the second prism close enough and it picks up that field, letting power cross.",
      "systems")
    add(
      "antenna phased", "Δφ = 2π ΔL / λ",
      "Waves add most strongly where the travel delay cancels the phase difference at the sources. Changing phase can steer the beam without moving an emitter.",
      "systems")
    add(
      "diffraction", "sin θ ≈ λ / a",
      "The first dark direction of a wide single slit depends on wavelength λ and opening a. Narrow the slit and the outgoing wave spreads farther.",
      "systems")
    add(
      "tirfield", "sin θc = n₂ / n₁",
      "At a steep enough angle inside glass, light can no longer travel away into the air. A faint field still reaches just beyond the boundary.",
      "systems")
    add(
      "tokamak", "F = q v × B",
      "Particles spiral around magnetic field lines. Twisting those lines around the torus changes which parts of the ring a particle visits.",
      "systems")
    add(
      "mirrortrap aurora", "μ ≈ mv⊥² / (2B)",
      "As a particle enters a stronger field, more of its motion can go into circling. If its forward speed drops to zero it turns back, even without a wall.",
      "systems")
    add(
      "exb", "vᴅ = E × B / B²",
      "The particle keeps circling, but the circle itself drifts sideways. Reverse the electric field and the drift reverses too.",
      "systems")
    add(
      "oscillation", "ωₚ² = nₑ e² / (mₑ ε₀)",
      "Move the electrons away from their ions and an electric field pulls them back. They overshoot, then repeat. Denser plasmas oscillate faster.",
      "systems")
    add(
      "twostream", "F = qE",
      "A small bunch of electrons changes the field seen by both streams. That feedback can trap particles in a moving wave. Look for loops in position and velocity.",
      "systems")
    add(
      "debye", "V ∝ exp(−r/λᴅ) / r",
      "Nearby charges gather around a test charge and hide part of its field. The Debye length λᴅ tells you how far that screening reaches.",
      "systems")

    // Quantum, flow and sound
    add(
      "photon world:qm-slits", "P ∝ |ψ₁ + ψ₂|²",
      "Each detection makes a single dot. The pattern takes many dots to see. Where the two amplitudes cancel, even a long run leaves a dark stripe.",
      "systems")
    add(
      "eraser", "P = P₊ + P₋",
      "The two groups of detections have fringes in opposite places. Sorting by the analyzer outcome reveals them. Put the groups back together and the stripes disappear.",
      "systems", "Set the analyzer to 45°. Compare each group with the combined screen.")
    add(
      "hom", "P₀ = (1 − V) / 2",
      "With perfect overlap V, two identical photons arriving together at opposite sides of a balanced splitter leave together. That’s why the coincidence count dips as the delay approaches zero.",
      "systems")
    add(
      "pair", "E ∝ cos(2Δθ)",
      "The two analyzers test the same pair along different axes. It’s the angle between those axes that sets the correlation.",
      "systems", "Rotate both analyzers by the same amount. Does the correlation change?")
    add(
      "bell", "|S| ≤ 2 locally",
      "The CHSH test combines four correlations. A local hidden-variable model can reach 2. An ideal entangled pair can reach 2√2.",
      "systems",
      "Try 22.5° separation at full visibility. Lower visibility until the prediction falls below 2."
    )
    add(
      "antibunch", "g²(0) = ⟨n(n−1)⟩ / ⟨n⟩²",
      "A single emitter needs time to emit again. Look for a shortage of pairs at nearly zero delay. Background light fills in that dip.",
      "systems")
    add(
      "coherent", "Var(n) = ⟨n⟩",
      "A coherent source gives a different photon count each time, even at fixed power. The variance equals the mean. Turning the phase rotates the state without changing those counts.",
      "systems")
    add(
      "thermalstate", "Var(n) = ⟨n⟩ + ⟨n⟩²",
      "Thermal photons tend to arrive in bunches. At the same average brightness as coherent light, expect more empty intervals and more large bursts.",
      "systems")
    add(
      "numberstate", "Var(n) = 0 before loss",
      "A number state starts with exactly n photons. Loss makes the count uncertain because each photon has a chance of missing the detector.",
      "systems", "Set transmission to 100%, then halve it. Look for the single peak spreading out.")
    add(
      "wigner", "W(x, p) < 0 in some regions",
      "The stripes between the two lobes come from interference. A Wigner map can go negative even though the probability of a detection never does.",
      "systems", "Increase the separation. Watch the spacing of the stripes between the lobes.")
    add(
      "bloch", "P(0) = (1 + z) / 2",
      "The height z of the arrow tip sets the chance of measuring zero. Turn it around the vertical axis and the height stays fixed.",
      "systems")
    add(
      "wake shear foil vortexflow world:gas-ring world:gas-jets", "ω = ∂v/∂x − ∂u/∂y",
      "Two nearby streams moving at different speeds can spin a small patch of fluid. Vorticity ω measures that local spin. Its sign tells you which way the patch turns.",
      "systems")
    add(
      "convection smoke world:gas-smoke world:gas-rt", "Fᵦ = ρVg",
      "Fluid displaces its own volume V of the surrounding fluid. If the displaced fluid weighs more, the patch rises. Denser patches sink into the gaps.",
      "systems")
    add(
      "channel world:gas-ink world:nebula world:gas-blank", "∇·u ≈ 0",
      "In this flow, fluid entering a small region has to leave again. Pinch a passage and the flow must speed up there or find another route.",
      "systems")
    add(
      "chladni", "u₁ + u₂ = 0 at a node",
      "Two vibration patterns can cancel along a line. Those quiet lines trace the shapes you would see in sand on a vibrating plate.",
      "systems")
    add(
      "membrane", "λₓ = 2Lₓ / m",
      "A fixed edge cannot move. The width Lₓ has to fit m half-waves. Each extra half-wave adds a line that stays still.",
      "systems",
      "Set one mode number to 1. Increase the other and count the regions between the stationary lines."
    )
    add(
      "pipe", "fₙ = nv / (2L)",
      "Both open ends stay close to atmospheric pressure. The lowest note fits half a wavelength into the pipe. Doubling its length L drops that note by an octave.",
      "systems")
    add(
      "coupled", "fbeat = |f₁ − f₂|",
      "The two natural motions run at slightly different frequencies. As they drift in and out of step, energy passes from one oscillator to the other.",
      "systems")
    add(
      "acinterference", "ΔL = mλ",
      "For two sources in step, a whole wavelength of extra travel brings the waves back into step. Half a wavelength more turns a loud spot into a quiet one.",
      "systems")
    add(
      "levitate", "Δx = λ / 2",
      "Equal waves moving in opposite directions make a standing wave. Its pressure nodes stay half a wavelength apart as the air oscillates.",
      "systems")
    add(
      "doppler", "λahead = (v − u) / f",
      "The source moves forward between crests. Each new crest starts a little closer to the last one ahead and farther from it behind.",
      "systems")
    add(
      "room", "λ = v / f",
      "Every wall sends sound back into the room. Reflected waves add at some points and cancel at others. Changing the frequency moves those quiet spots.",
      "systems")

    // Gravity and relativity
    add(
      "blackhole geodesics", "rₚₕ = 3GM / c²",
      "A ray aimed just outside the capture boundary can circle the hole before escaping. For a nonspinning hole the circular light orbit lies at 1½ times the horizon radius.",
      "systems")
    add(
      "accretion", "g(k, k) = 0   (light path k)",
      "Light from the back of the disk bends around the black hole. That’s why you can see part of the far side above the shadow, even with the disk nearly edge-on.",
      "systems", "Set tilt to 0° to see the disk face-on. Raise it to 85° and follow the far edge.")
    add(
      "world:gr-kerr", "g(k, k) = 0   (light path k)",
      "The bright arc above the hole is another view of the far side of the disk. Gravity bends its light toward you. The bright and dim sides also reveal which way the gas moves.",
      "kerr",
      "Drag toward an edge-on view. Trace the far rim as it curves over the shadow. Change the inner rim and watch the arc."
    )
    add(
      "world:gr-flare", "g(k, k) = 0   (light path k)",
      "One hot patch can appear in several places. Light can reach you directly or take a longer path around the hole. Follow the smaller image near the shadow.",
      "kerr")
    add(
      "world:gr-rays", "b = L / E   (c = 1)",
      "A spinning hole treats light traveling with its spin differently from light traveling against it. Change the impact parameter b until a passing ray is just barely captured.",
      "kerr")
    add(
      "einstein starlens world:gr-lens", "α ≈ 4GM / (bc²)",
      "Light passing closer to a mass bends more. Two paths can bring light from the same star to your eye, so you see multiple images of one star.",
      "systems")
    add(
      "precession", "Δϖ ≈ 6πGM / (pc²)",
      "The orbit nearly repeats, but the direction of closest approach slips forward each lap. Smaller orbital scale p makes the advance easier to spot.",
      "systems")
    add(
      "dilation", "Δτ = Δt √(1 − v²/c²)",
      "Count the ticks on the moving clock during one interval of lab time. As its speed v rises, fewer ticks fit in that interval.",
      "systems")
    add(
      "reldoppler world:gr-flight", "γ = 1 / √(1 − v²/c²)",
      "Motion toward a light source crowds the arriving crests together. At high speed even the viewing angle matters, because the moving observer’s clock also runs at a different rate.",
      "systems")
    add(
      "relparticle", "r = γmv / |qB|",
      "At the same speed and field, a relativistic particle carries more momentum than the classical estimate. It turns in a wider circle and takes longer to get around.",
      "systems")
    add(
      "world:gr-strain", "h ∼ ΔL / L",
      "Watch two perpendicular arms. As a passing wave stretches one, it squeezes the other. Comparing the lengths makes a tiny fractional change easier to see.",
      "worlds")
    add(
      "world:astro-merger", "Δa ≈ 2GMℓ / r³",
      "The stars on the near edge of a disk get a stronger tug than the center does. A stream can stretch toward the other galaxy while a tail fans out behind it.",
      "worlds", "Slow the pace as the disks pass. Follow the material between the two bright cores."
    )
    add(
      "world:astro-flyby", "Δv = ∫ a dt",
      "A star moving alongside the passing galaxy feels its pull in roughly the same direction for longer. Reverse the disk’s spin and that pull has less time to build up.",
      "worlds",
      "Compare spin scale −1 and +1. Restart after each change and look for the longer tail.")
    add(
      "world:astro-roche", "Δa ≈ 2GMℓ / r³",
      "The near side of the smaller body feels a stronger pull than the far side. Across a small span ℓ, halving the distance r makes that difference about eight times larger.",
      "worlds",
      "Slow the pace just before the closest pass. Which particles stay with the smaller body as it moves away?"
    )
    add(
      "world:astro-debris", "v ≈ √(GM / r)",
      "Fragments in the inner part of the belt orbit faster. After a passing star disturbs the belt, that difference winds the disturbance into a spiral.",
      "worlds",
      "Launch a star across the belt. Switch to Velocity and compare the inner and outer edges.")
    add(
      "world:astro-binary", "a = a₁ + a₂",
      "A third star feels both suns at once. Between them their pulls oppose each other, but the point where they balance moves as the suns orbit.",
      "worlds",
      "Launch a star between the suns. Try again a quarter of an orbit later. Which way does the path bend?"
    )
    add(
      "world:astro-chaos", "a = Σ aⱼ",
      "Three stars can trace the same figure eight if each one arrives at the crossing at just the right time. One extra pull can throw off the timing of every later pass.",
      "worlds",
      "Let the stars complete a loop. Launch a fourth mass near one end of the eight and follow the next crossing."
    )
    add(
      "world:astro-trojan", "T₁ ≈ T₂",
      "The two swarms share the planet’s orbital period. In a frame that turns with the planet, look roughly 60° ahead and behind it. The particles can wander around those points.",
      "worlds")

    // Mechanics
    add(
      "pendulum", "τ = −mgℓ sin θ",
      "Gravity pulls each arm back toward vertical. The moving joint also transfers energy between the arms, so a tiny change in release angle can lead to a very different swing.",
      "physical")
    add(
      "gyro", "Ω ≈ τ / (L sin θ)",
      "Gravity keeps turning the spin axis. A faster rotor has more angular momentum L, so the same torque τ turns its axis more slowly.",
      "physical")
    add(
      "top", "dL/dt = 0",
      "With no outside torque, angular momentum keeps pointing the same way. The top’s own symmetry axis can still trace a cone around it.",
      "physical")
    add(
      "projectile", "R = v₀² sin(2θ) / g",
      "A steeper launch buys time in the air but costs horizontal speed. On level ground with no drag, complementary launch angles give equal ranges.",
      "physical", "Compare 30° and 60°. Which flight lasts longer?")
    add(
      "elastic", "p₁ + p₂ = constant",
      "The two bodies exchange equal and opposite impulses. In a head-on elastic collision between equal masses they swap velocities.",
      "physical")
    add(
      "rolling", "a = g sin θ / (1 + I/mR²)",
      "Some of the drop in height pays for spin. A rolling body accelerates less than a frictionless slider. More mass near the rim makes that difference larger.",
      "physical")
    add(
      "momentum", "L = Iω",
      "Pulling mass inward lowers the moment of inertia I. If no outside torque acts, the spin rate ω rises to keep angular momentum unchanged.",
      "physical")
    add(
      "brachistochrone", "v = √(2gΔh)",
      "Both beads reach the same speed at the same height. The curved path drops faster at first, so its bead spends more of the trip moving quickly.",
      "physical")
    add(
      "stress", "σₘₐₓ = 3σ∞",
      "A round hole forces the load around its edges. Under uniform tension the peak stress at the rim reaches three times the distant stress.",
      "stress",
      "Set tension to 12 MPa and look for 36 MPa at the rim. Change the thickness and compare the colored fringes."
    )
    add(
      "bending", "δ = FL³ / (3EI)",
      "A cantilever bends most at its free end. For a rectangular beam, doubling its depth multiplies the bending stiffness EI by eight.",
      "physical")
    add(
      "buckling", "Pcr = π²EI / L²",
      "A slender pinned column can bow sideways under a lengthwise load. Near its critical load even a tiny initial bend grows dramatically.",
      "physical")
    add(
      "fracture", "K = Yσ√(πa)",
      "A longer crack concentrates more stress at its tip. At the same load a fourfold increase in crack length a doubles the stress intensity if geometry Y stays fixed.",
      "physical")
    add(
      "blockshear", "γ = τ / G",
      "Shear makes neighboring layers slide past each other. The larger the shear modulus G, the less the block tilts under the same stress τ.",
      "physical")
    add(
      "torsion", "θ = TL / (GJ)",
      "Material near the outside of a shaft does most of the work against twisting. Double the radius of a solid round shaft and it resists twist sixteen times as strongly.",
      "physical")
    add(
      "impact", "½mv² = ½kx²",
      "At maximum compression the bumper briefly holds the incoming kinetic energy. In this spring model, doubling the speed doubles the maximum compression.",
      "physical")
    add(
      "oscillator", "f₀ = √(k/m) / (2π)",
      "A well-timed push adds energy every cycle. Near the natural frequency even a weak drive builds a large motion. Damping limits the peak and broadens it.",
      "physical")

    // Heat and matter
    add(
      "brownian", "D = kᵦT / (6πηr)",
      "Water molecules buffet the bead from all sides. A smaller bead meets less drag, so its random path typically covers more ground in the same time.",
      "physical")
    add(
      "gas", "Eₖ = ½mv²",
      "Elastic collisions redistribute energy among the disks. A single tagged disk can slow down even while the total kinetic energy stays constant.",
      "physical")
    add(
      "maxwellbolt", "vₚ = √(2RT / M)",
      "Hotter molecules tend to move faster. At the same temperature heavier molecules move more slowly. The long fast tail puts the mean above the most common speed.",
      "physical")
    add(
      "mixing", "S = −kᵦ Σ pᵢ ln pᵢ",
      "A small box can start with just one color and end with both. The entropy you measure depends on how finely you divide up the scene.",
      "physical")
    add(
      "diffusion", "J = −D ∇c",
      "Dye spreads fastest where its concentration changes most sharply. As the peak flattens, the flow away from it weakens.",
      "physical")
    add(
      "ising", "Eᵢⱼ = −J sᵢ sⱼ",
      "Neighbors lower their energy by lining up. Heat keeps knocking them out of alignment. Cool the lattice and look for patches of matching spins growing together.",
      "physical")
    add(
      "transition", "Q = mL",
      "Heat can change how much of a sample is liquid while its temperature stays still. The plateau lasts until the phase change finishes.",
      "physical")
    add(
      "walk", "RMS distance ∝ √N",
      "For an unbiased walk, four times as many steps give roughly twice the typical distance. Even a small bias adds a drift that grows steadily with step count.",
      "physical")
    add(
      "carnot", "η = 1 − Tcold / Thot",
      "A heat engine must send some heat to the colder reservoir. A wider gap between the two absolute temperatures raises the ideal efficiency.",
      "physical")
    add(
      "stirling", "W = ∮ p dV",
      "The area inside the loop gives the work per cycle. A regenerator saves heat on one pass and returns it on the next, reducing the heat you need to supply.",
      "physical")
    add(
      "fridge heatpump", "Qhot = Qcold + W",
      "A refrigerator and a heat pump move heat the same way. The warm side receives both the heat taken from the cold side and the work supplied by the motor.",
      "physical")
    add(
      "adiabatic", "pVᵞ = constant",
      "Compress an insulated gas slowly and the work goes into its internal energy. The gas gets hotter even though no heat crosses the walls.",
      "physical")
    add(
      "blackbody", "λₘₐₓ T ≈ 2.898 mm·K",
      "A hotter surface emits more light across the spectrum. Its brightest wavelength moves toward blue. Double the absolute temperature and the peak wavelength halves.",
      "physical")
    add(
      "equilibrium", "T ∝ [(1 − A)L / r²]¹ᐟ⁴",
      "Move the planet twice as far from its star and it receives a quarter of the light per square meter. Its temperature falls more gently because thermal emission scales as T⁴.",
      "physical")
    add(
      "droplets", "f ∝ √(γ / ρR³)",
      "Surface tension γ pulls the merged drop toward a sphere. Inertia carries it past that shape, so it swings between long and wide. Bigger drops oscillate more slowly.",
      "physical")
    add(
      "capillary", "h = 2γ cos θ / (ρgr)",
      "A wetting liquid climbs the wall of a tube. The narrower the tube, the higher it rises. Beyond a contact angle of 90° the level falls instead.",
      "physical")
    add(
      "film", "r(z) = a cosh(z/a)",
      "Surface tension pulls the film into a narrow waist between the rings. Pull them too far apart and there’s no stable connected shape left.",
      "physical")
    add(
      "tension", "Δp = 2γ / R per surface",
      "A soap bubble has two surfaces. At the same radius and surface tension, its pressure difference is twice that of a drop with just one surface.",
      "physical")
    add(
      "wetting", "γₛᵥ − γₛₗ = γ cos θ",
      "A drop spreads when contact with the solid is favorable. At fixed volume, a smaller contact angle θ means a wider footprint.",
      "physical")
    add(
      "plateau", "λ > 2πR",
      "A long ripple can lower a liquid cylinder’s surface area by growing. Once its wavelength exceeds the circumference, the narrow parts can pinch into necks.",
      "physical")
    add(
      "marangoni", "τ = dγ/dx",
      "The side with stronger surface tension pulls the surface toward it. Watch for the return flow deeper in the liquid.",
      "physical")
    add(
      "sand avalanche", "slope limit = tan θᵣ",
      "A pile can hold a slope up to its angle of repose θᵣ. Add a few grains beyond that limit and a small slide can set off the next one.",
      "physical")
    add(
      "hourglass", "Flow ∝ (D − kd)⁵ᐟ²",
      "A few grain diameters can make a big difference. The usable opening is smaller than the throat D because grain centers cannot pass right against its edge.",
      "physical")
    add(
      "segregation", "Jdiff = −D ∇c",
      "Small grains slip through gaps that larger grains can’t enter. Random motion mixes the layers back together, leaving a softer boundary.",
      "physical")
    add(
      "crater", "Eₖ = ½mv²",
      "Doubling the impact speed gives four times the energy to move grains. Some goes into the spray and some is lost in collisions.",
      "physical")
    add(
      "jamming", "p = F / A",
      "A loose pile can rearrange when squeezed. As the gaps close, chains of touching grains start carrying force across the whole packing.",
      "physical")

    // Materials and the sky
    add(
      "dendrite", "J = −D ∇c",
      "An exposed tip gets fresh vapor from several directions. A branch tucked between two neighbors gets less. That competition turns a small head start into a long arm.",
      "physical",
      "Pause growth at the same step count and change Vapor. Look for the gaps between side branches."
    )
    add(
      "cloudchamber", "r = p⊥ / |qB|",
      "Two tracks can curve in opposite directions in the same field. The sign of the charge sets the direction. Momentum across the field sets the radius.",
      "physical")
    add(
      "molecules", "U = 4ε[(σ/r)¹² − (σ/r)⁶]",
      "Neighbors attract at moderate distances but push back hard when crowded. Heat the lattice and watch a tagged particle escape the cage its neighbors make.",
      "physical")
    add(
      "ferrofluid", "B / Bcritical > 1",
      "A small bump concentrates magnetic field above it. Once the field wins against gravity and surface tension, the flat surface gives way to peaks.",
      "physical")
    add(
      "meissner", "B ≈ 0 deep inside",
      "Below its critical temperature an ideal superconductor sets up currents that screen out the field. That response can support a magnet above the surface.",
      "physical")
    add(
      "condensate", "ρ = |ψ|²",
      "Where the two clouds overlap, their phases decide whether the density rises or falls. Shifting one cloud’s phase moves the stripes even when both start in the same place.",
      "physical")
    add(
      "mri", "S(k) = ℱ{M(r)}",
      "The middle of the frequency map carries broad shapes. The edges carry fine detail. That’s why the outline appears before the image looks sharp.",
      "physical")
    add(
      "atmosphere", "Scattering ∝ 1 / λ⁴",
      "Air molecules scatter short wavelengths much more strongly than long ones. A low Sun shines through more air, leaving a redder direct beam. Haze changes that balance.",
      "physical")
    add(
      "seismic", "vₛ = √(G / ρ)",
      "A shear wave needs a material that resists a sideways push. The liquid outer core has no static shear stiffness G, so direct S waves stop there. Pressure waves continue through.",
      "physical")
    add(
      "stellar", "L = 4πR²σT⁴",
      "A cool star can still shine brightly if it has enough surface area. Look for the stage where the star grows larger as its surface cools.",
      "physical")

    // Light and matter
    add(
      "transitionh", "1/λ ≈ R(¼ − 1/n²)",
      "Every visible Balmer line ends at the same level, n = 2. Higher starting levels release more energy, but the spacing between successive lines shrinks.",
      "light-matter")
    add(
      "emission", "ΔE = hc / λ",
      "Each bright line marks a particular energy drop. Sodium’s yellow glow contains two close lines because the upper levels differ slightly in energy.",
      "nist", "Choose sodium. Narrow the lines until the yellow peak splits in two.")
    add(
      "absorption", "I = I₀ exp(−τ)",
      "Atoms remove light at wavelengths they can absorb. A gas in front of a bright source can leave dark lines where the same gas would glow on its own.",
      "light-matter")
    add(
      "photoelectric", "Kₘₐₓ = hf − Φ",
      "A photon first pays the energy cost Φ of freeing an electron. Whatever is left becomes kinetic energy. Shorter wavelengths give electrons more energy to overcome a stopping voltage.",
      "light-matter")
    add(
      "zeeman", "ΔE = μᵦB",
      "A magnetic field splits a single line into components. In this normal triplet the spacing grows with field strength. Viewing angle changes which components look brightest.",
      "light-matter")
    add(
      "stark", "ΔE ∝ E",
      "An electric field shifts the hydrogen levels. In this linear approximation, twice the field gives twice the energy splitting. Broad lines can hide that separation.",
      "light-matter")
    add(
      "vibrations", "T = 1 / f",
      "Watch which atoms move together. In a symmetric stretch both bonds lengthen together. In the asymmetric stretch one shortens as the other lengthens.",
      "light-matter")
    add(
      "infrared", "ΔE = hf",
      "A molecule can absorb infrared light when the frequency matches a vibration that changes its electric dipole. Different bond motions leave different gaps in the beam.",
      "light-matter")
    add(
      "raman", "fout = fin ± fvib",
      "A scattered photon can leave energy in a vibration or pick some up. The two shifted lines sit on either side of the pump. Heating makes the higher-frequency line easier to see.",
      "light-matter")
    add(
      "fluorescence", "I(t) = I₀ exp(−t/τ)",
      "Part of the absorbed energy goes into molecular motion. The emitted photon has less energy and a longer wavelength. After one lifetime τ, about 37% of the initial glow remains.",
      "light-matter")
    add(
      "afterglow", "I = Σ Iⱼ exp(−t/τⱼ)",
      "A small population of long-lived traps can dominate the final glow. Watch the fast component fade first, leaving a much slower tail.",
      "light-matter")
    add(
      "rotationco", "ΔE = 2B(J + 1)",
      "A rotating molecule can take only certain energies. In the rigid-rotor model the gap to the next level grows with the starting rotation number J.",
      "light-matter")
    add(
      "fingerprint", "τtotal = Σ τⱼ",
      "Each gas leaves a pattern of missing wavelengths. Several lines moving in depth together give a much better clue to composition than one dark line.",
      "light-matter")
    add(
      "binaryspec", "Δλ / λ ≈ vᵣ / c",
      "One star moves toward you as the other moves away. Their lines slide in opposite directions. Seen face-on, the orbit has no velocity along your line of sight.",
      "light-matter")
    add(
      "transit", "Depth ≈ (Rₚ / R★)²",
      "A planet twice as wide covers four times the area. A star is dimmer at its edge, so the same planet blocks less light there than near the center.",
      "light-matter")
    add(
      "exosphere", "H = kᵦT / (mg)",
      "A hot atmosphere extends farther above the planet. Where a molecule absorbs strongly, the atmosphere blocks more starlight and makes the planet look larger.",
      "light-matter")
    add(
      "nebula", "λ = hc / ΔE",
      "A single cloud looks different in each emission line. The colors map light from different atoms and ions, so a faint shell in one view can stand out in another.",
      "light-matter",
      "Turn down oxygen and sulfur. Compare the hydrogen shell with the structure that returns when you bring oxygen back."
    )
    add(
      "redshift", "1 + z = λobs / λrest",
      "Expansion stretches every wavelength by the same factor. The pattern of lines survives, so you can match it to a nearby source even after a large shift.",
      "light-matter")
    add(
      "bands", "Bandwidth ∝ hopping strength",
      "When neighboring atoms get close, electrons can spread between them. Each isolated level splits into a cluster of nearby energies. Many atoms make the cluster look like a band.",
      "light-matter")
    add(
      "pnjunction", "Width ∝ √(Vbuilt-in − Vbias)",
      "At the junction, mobile charges leave behind a region of exposed ions. Forward bias narrows that region. Reverse bias widens it.",
      "light-matter")
    add(
      "led photodiode", "λg ≈ hc / Eg",
      "The band gap sets the energy needed to make an electron and a hole. A wider gap moves the light-emission or detection edge toward shorter wavelengths.",
      "light-matter")
    add(
      "solarcell", "P = VI",
      "At open circuit the current vanishes. At short circuit the voltage vanishes. Both give zero output power, so the useful operating point lies somewhere in between.",
      "light-matter")
    add(
      "diodelaser", "Δf ≈ c / (2nL)",
      "Light has to return in phase after a round trip. A longer cavity fits more closely spaced frequencies. Above threshold the gain can sustain laser emission.",
      "light-matter")

    // Spatial waves
    add(
      "world:wave-pair", "Petals = 2 |ℓ|",
      "Two beams wind their phase in opposite directions. Their relative phase turns twice as quickly, producing two bright petals per unit of winding.",
      "worlds")
    add(
      "world:wave-iris", "θ ≈ 1.22 λ / D",
      "A smaller circular pupil makes a wider diffraction spot. Cutting a shape out of the pupil also changes the dark rings around that spot.",
      "worlds")
    add(
      "world:wave-bessel", "kᵣ = k sin θ",
      "A cone of waves feeds the bright center from many directions. Block the center and light arriving from the sides can rebuild it farther downstream.",
      "worlds")
    add(
      "world:wave-airy", "φ(x) ∝ x³",
      "A cubic phase shift tilts different parts of the wave by different amounts. As they overlap, the brightest lobe appears to bend during propagation.",
      "worlds")
    add(
      "world:wave-scatter", "I ∝ |Σ Eⱼ|²",
      "Each patch of the screen delays the wave a little differently. Tiny changes rearrange which contributions reinforce each other, moving the speckle pattern.",
      "worlds")
    add(
      "world:wave-slm", "sin θₘ = mλ / d",
      "A repeating ramp of phase sends light into distinct directions. Decrease the period d to spread the diffraction orders farther apart.",
      "worlds")
    add(
      "world:qm-tunnel", "T ∝ exp(−2κa)",
      "Inside a high barrier the wave fades instead of stopping abruptly. Make the barrier wider and far less of the wave reaches the other side.",
      "worlds")
    add(
      "world:qm-well", "T = 2π / ω",
      "In a harmonic well, a displaced packet swings back toward the center. A second well changes the landscape and can split the probability between two regions.",
      "worlds")
    add(
      "world:qm-scatter", "P ∝ |Σ ψⱼ|²",
      "Each obstacle sends out another wave. A regular lattice reinforces a few directions. A missing scatterer changes the interference pattern.",
      "worlds")
    add(
      "world:qm-free", "Δx Δp ≥ ℏ / 2",
      "A tightly localized packet needs a range of momenta. Its components move at different speeds, so even a free packet can spread.",
      "worlds")
    add(
      "world:qm-atom", "ρ = |ψ|²",
      "The two colors show opposite signs of the wavefunction. Both can carry probability. Look for the surfaces between lobes where the wavefunction passes through zero.",
      "worlds")

    // Live fields
    add(
      "world:gas-shock", "∂ρ/∂t + ∂(ρu)/∂x = 0",
      "Pressure pushes gas into the low-pressure side. A sharp compression front runs ahead of the material boundary, while a wider expansion wave travels back into the dense gas.",
      "worlds")
    add(
      "world:gas-mirage world:gas-shimmer world:gas-turbulence world:gas-stellar",
      "Δn ≈ (dn/dT) ΔT",
      "A ray curves toward the side with the higher refractive index. Moving pockets of hot and cold gas keep changing that direction, so a steady source can appear to flicker.",
      "worlds")
    add(
      "world:gas-chop", "Pavg = duty × Pon",
      "Between pulses the hot region has time to spread and cool. The light can switch off quickly while the gas still bends the next pulse.",
      "worlds")
    add(
      "world:gas-adaptive", "θout ≈ θin + Δθ",
      "The gas bends different rays by different amounts. A small tilt in the opposite direction before each ray enters can bring the outgoing fan back together.",
      "worlds")
    add(
      "world:gas-trap", "F ∝ ∇I",
      "The beam is brightest near its focus. In this model a tracer feels a pull up the brightness gradient while the moving gas carries it away.",
      "worlds")
    add(
      "world:gas-bottle", "F = q v × B",
      "A magnetic field turns a moving charge sideways. Reverse the coil and the same charge bends the other way.",
      "worlds")
    add(
      "world:fel-chirp world:pulse-compress", "Delay ≈ β₂L Δω",
      "A chirped pulse carries different frequencies at different times. Dispersion can make the late ones catch up. Too much correction stretches the pulse again.",
      "worlds", "Sweep dispersion through the narrowest pulse and compare peak power on each side.")
    add(
      "world:pulse-spm", "Δφ = γPL",
      "The intense center of a pulse picks up more phase than the wings. The changing phase creates new frequencies even before much happens to the pulse shape.",
      "worlds",
      "Lower dispersion. Increase nonlinearity and compare the time trace with the spectrum.")
    add(
      "world:pulse-soliton", "Lᴅ ≈ Lₙₗ",
      "Dispersion spreads a pulse. With the right sign and strength, the nonlinear phase shift balances that spreading. A soliton keeps its shape as it travels.",
      "worlds",
      "Turn down nonlinearity. Compare the pulse width at the start and end of the medium.")
    add(
      "world:pulse-continuum", "Δω = −dφ/dt",
      "Steep changes in phase generate a wide range of frequencies. Dispersion separates those frequencies in time, changing how strongly they interact farther along.",
      "worlds",
      "Move through the medium and look for the distance where the spectrum first widens quickly.")
    add(
      "world:pulse-mix", "ω₃ = 2ω₁ − ω₂",
      "Two spectral peaks can seed new peaks on either side. Those new frequencies can mix again, building a comb of evenly spaced lines.",
      "worlds", "Compare the spacing of the first pair of peaks with the spacing of the new ones.")
    add(
      "world:pulse-focus", "Δn = n₂ I",
      "An intense beam can make its own lens. As the bright core narrows, the range of directions in its angular spectrum widens.",
      "worlds")
    add(
      "world:mhd-sheet", "Diffusion time ∼ L² / η",
      "Opposing fields meet in a thin layer of current. Raise magnetic diffusivity η and the sharp reversal smooths out faster.",
      "worlds")
    add(
      "world:mhd-flare world:mhd-jet world:mhd-wind", "f = J × B",
      "Moving plasma bends magnetic field lines. The bent field pushes back on the plasma, much like a stretched string trying to straighten.",
      "worlds")
    add(
      "world:mhd-alfven", "vₐ = B / √(μ₀ρ)",
      "A sideways disturbance can travel along the magnetic field. Magnetic tension pulls the plasma back toward its starting position, passing the disturbance along.",
      "worlds")
    add(
      "world:mhd-pinch", "f = J × B",
      "Current and magnetic field combine to push the column inward. Look for the column narrowing where that inward force is strongest.",
      "worlds")
    return entries
  }()

  static let benchGuides = [
    "Newton’s prism": "refraction", "Double slit": "slit",
    "Laser focusing": "lens",
    "Beam expander": "expander",
    "Fiber optics": "guide",
    "Twin rainbows": "rainbow",
    "Spectral gate": "gate",
    "Spectrum magnifier": "magnifier",
    "Beam splitting": "split",
    "Pulsed laser": "pulse",
    "RGB mixer": "mix",
    "Multipass cell": "mirror",
  ]
}

#if PHASEGLASS_WEB
// The static site reads the same explanations, exercises and references as the Mac app.
extension Principle: Encodable {}
@main enum ExportGuides {
  static func main() throws {
    var guides = Principle.catalog
    for (name, key) in Principle.benchGuides {
      guides["bench-" + name] = Principle.catalog[key]!
    }
    FileHandle.standardOutput.write(try JSONEncoder().encode(guides))
  }
}
#else
@MainActor extension Studio {
  static let benchGuides = Principle.benchGuides

  var principleKey: String {
    if inWorlds { return "world:" + worlds.lab.id }
    if let setup = document.setup {
      return setup.line.map { $0.stage == 5 ? "accelerator" : "stage\($0.stage)" } ?? setup.study
    }
    if isWave { return "slit" }
    if let i = document.lab, catalog.experiments.indices.contains(i),
      let key = Self.benchGuides[catalog.experiments[i].name]
    {
      return key
    }
    if document.items.contains(where: { $0.kind == .guide }) { return "guide" }
    if document.items.contains(where: { $0.kind == .prism }) { return "refraction" }
    if document.items.contains(where: { $0.kind == .lens }) { return "lens" }
    if document.items.contains(where: { $0.kind == .splitter }) { return "split" }
    if document.items.contains(where: { $0.kind == .mirror }) { return "mirror" }
    return "mix"
  }
}

struct PhysicsGuide: View {
  @ObservedObject var s: Studio
  @ObservedObject var player: WorldPlayer
  private var model: String {
    if s.inWorlds { return player.lab.model }
    if let study = s.study {
      let line =
        s.document.setup?.line == nil
        ? "" : "The accelerator tracks a sampled bunch through idealized elements. "
      return line + study.model
    }
    if s.isWave {
      return
        "The drawing magnifies the slit geometry. Use the detector curve to read the interference pattern."
    }
    return
      "The bench traces rays in two dimensions. Thin lenses use the paraxial approximation. The colored glow illustrates each path. Read power at the detector."
  }
  private var experiment: String {
    if s.inWorlds { return player.lab.name }
    if let stage = s.document.setup?.line?.stage { return s.catalog.stages[stage].name }
    return s.title
  }
  private var prompt: String {
    if let exercise = Principle.catalog[s.principleKey]?.experiment { return exercise }
    if s.inWorlds { return player.lab.hint }
    if let stage = s.document.setup?.line?.stage { return s.catalog.stages[stage].hint }
    if let study = s.study { return study.hint }
    if let i = s.document.lab, s.catalog.experiments.indices.contains(i) {
      return s.catalog.experiments[i].hint
    }
    return
      "Add a source and a detector. Move one component at a time and compare the power reaching the detector."
  }
  private var source: URL {
    let file = Principle.sourceFile(
      player: s.inWorlds ? player.lab : nil, study: s.study,
      line: s.document.setup?.line != nil, wave: s.isWave)
    return URL(string: "https://github.com/jakiestfu/phaseglass/blob/main/" + file)!
  }

  var body: some View {
    VStack(spacing: 0) {
      HStack {
        Label("Physics Guide", systemImage: "book").font(.headline)
        Spacer()
        Button("Controls") { s.showingPhysics = false }
          .help("Return to experiment controls")
      }.padding(.horizontal, 16).frame(height: 52)
      Divider()
      ScrollView {
        VStack(alignment: .leading, spacing: 14) {
          Text(experiment).font(.title2.bold())
          if let principle = Principle.catalog[s.principleKey] {
            Text(principle.explanation).lineSpacing(3)
            Text(verbatim: principle.formula)
              .font(.system(size: 18, design: .serif)).minimumScaleFactor(0.76)
              .frame(maxWidth: .infinity).padding(.vertical, 14).padding(.horizontal, 6)
              .background(.quaternary.opacity(0.55), in: .rect(cornerRadius: 10))
            GuideAdjustment(s: s, monitor: s.monitor, player: player, prompt: prompt)
              .id(s.principleKey)
            Divider()
            DisclosureGroup("Model and limits") {
              Text(model).foregroundStyle(.secondary).lineSpacing(3)
                .frame(maxWidth: .infinity, alignment: .leading).padding(.top, 6)
            }
            Divider()
            Text("Further reading").font(.headline)
            Link(principle.reading, destination: principle.reference)
            Link("View the calculation on GitHub", destination: source)
          }
        }.frame(maxWidth: .infinity, alignment: .leading).textSelection(.enabled).padding(16)
      }.id(s.principleKey)
    }
  }
}

// Keep the exercise visible while trying different controls.
private struct GuideAdjustment: View {
  let s: Studio
  @ObservedObject var monitor: StudyMonitor
  @ObservedObject var player: WorldPlayer
  let prompt: String
  @State private var selected: Int?

  var body: some View {
    let stage = s.document.setup?.line?.stage
    let controls =
      s.inWorlds
      ? player.lab.controls
      : (stage.map { s.catalog.stages[$0].controls } ?? s.study?.controls ?? [])
    let suggested = controls.indices.filter { i in
      let name = controls[i].name.components(separatedBy: " · ")[0]
      return prompt.localizedCaseInsensitiveContains(name)
    }.max { controls[$0].name.count < controls[$1].name.count }
    let i = selected ?? suggested ?? 0
    VStack(alignment: .leading, spacing: 8) {
      HStack {
        Text("Try it").font(.headline)
        Spacer()
        if controls.count > 1 {
          Menu {
            ForEach(controls.indices, id: \.self) { index in
              Button {
                selected = index
              } label: {
                if i == index {
                  Label(controls[index].name, systemImage: "checkmark")
                } else {
                  Text(controls[index].name)
                }
              }
            }
          } label: {
            Label("Choose parameter", systemImage: "slider.horizontal.3").labelStyle(.iconOnly)
          }.fixedSize().help("Choose a parameter to adjust")
        }
      }
      Text(prompt).lineSpacing(3)
      if controls.indices.contains(i) {
        if s.inWorlds {
          SimulationParameter(p: player, key: player.lab.id, i: i, control: controls[i])
            .padding(.top, 4)
        } else if let setup = s.document.setup {
          let value = stage.flatMap { setup.line?.values[$0][i] } ?? setup.values[i]
          StudySlider(s: s, study: setup.study, stage: stage, i: i, p: controls[i], current: value)
            .equatable().padding(.top, 4)
        }
      }
    }
  }
}

#endif
