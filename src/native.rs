//! Synchronous macOS adapter. Documents use RON on disk. Small edits and
//! instrument readings cross as JSON, dense ray buffers as one borrowed slice.
mod footprint;
use crate::labs::LABS;
use optics::*;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::ffi::{CStr, CString, c_char, c_void};

#[repr(C)]
struct LightRay {
    x: f64,
    y: f64,
    dx: f64,
    dy: f64,
    distance: f64,
    nm: f64,
    watts: f64,
    fraction: f64,
    incidence: f64,
    normal: [f64; 2],
    footprint: footprint::Footprint,
    source: i32,
    hit: i32,
    secondary: i32,
    tir: i32,
    launch: i32,
    contact: i32,
}
type Receive = extern "C" fn(*mut c_void, *const LightRay, usize);

// Sparse edit record. All dimensional values are SI, as in the solver.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Item {
    slit_width: f64,
    spacing: f64,
    open: OpenSlits,
    distinguishability: f64,
    kind: String,
    x: f64,
    y: f64,
    angle: f64,
    size: f64,
    glass: String,
    index: f64,
    thickness: f64,
    focal: f64,
    reflectance: f64,
    opening: f64,
    white: bool,
    wavelength: f64,
    pulsed: bool,
    power: f64,
    energy: f64,
    duration: f64,
    rate: f64,
    diameter: f64,
    divergence: f64,
    samples: usize,
    threshold: f64,
}
impl From<&Element> for Item {
    fn from(e: &Element) -> Self {
        let mut i = Self {
            x: e.at.x,
            y: e.at.y,
            angle: e.angle.0,
            size: e.size.0,
            ..Default::default()
        };
        if let Some(m) = e.part.material() {
            match m {
                Material::Glass(s) => i.glass = s.clone(),
                Material::Constant(n) => i.index = *n,
            }
        }
        i.kind = match &e.part {
            Part::Prism(_) => "prism",
            Part::Guide { thickness, .. } => {
                i.thickness = thickness.0;
                "guide"
            }
            Part::Mirror => "mirror",
            Part::Lens { focal } => {
                i.focal = focal.0;
                "lens"
            }
            Part::Splitter { reflectance } => {
                i.reflectance = *reflectance;
                "splitter"
            }
            Part::Aperture { opening } => {
                i.opening = opening.0;
                "aperture"
            }
            Part::DoubleSlit(s) => {
                i.slit_width = s.width.0;
                i.spacing = s.spacing.0;
                i.open = s.open;
                i.distinguishability = s.distinguishability;
                "doubleSlit"
            }
            Part::Detector => "detector",
            Part::Source(b) => {
                i.white = b.spectrum == Spectrum::White;
                i.wavelength = match b.spectrum {
                    Spectrum::Line(l) => l.0,
                    Spectrum::White => 532e-9,
                };
                i.power = b.drive.average().0;
                (i.pulsed, i.energy, i.duration, i.rate) = match b.drive {
                    Drive::Pulse {
                        energy,
                        duration,
                        rate,
                    } => (true, energy.0, duration.0, rate.0),
                    Drive::Continuous(p) => (false, (p.0 / 1000.).clamp(1e-12, 100.), 1e-8, 1000.),
                };
                i.diameter = b.diameter.0;
                i.divergence = b.half_angle.0;
                i.samples = b.samples;
                i.threshold = b.threshold;
                "source"
            }
        }
        .into();
        i
    }
}
impl TryFrom<Item> for Element {
    type Error = String;
    fn try_from(i: Item) -> Result<Self, String> {
        let material = if i.glass.is_empty() {
            Material::Constant(i.index)
        } else {
            Material::Glass(i.glass)
        };
        let part = match i.kind.as_str() {
            "prism" => Part::Prism(material),
            "guide" => Part::Guide {
                material,
                thickness: Metres(i.thickness),
            },
            "mirror" => Part::Mirror,
            "lens" => Part::Lens {
                focal: Metres(i.focal),
            },
            "splitter" => Part::Splitter {
                reflectance: i.reflectance,
            },
            "aperture" => Part::Aperture {
                opening: Metres(i.opening),
            },
            "doubleSlit" => Part::DoubleSlit(Slits {
                width: Metres(i.slit_width),
                spacing: Metres(i.spacing),
                open: i.open,
                distinguishability: i.distinguishability,
            }),
            "detector" => Part::Detector,
            "source" => Part::Source(Beam {
                spectrum: if i.white {
                    Spectrum::White
                } else {
                    Spectrum::Line(Metres(i.wavelength))
                },
                drive: if i.pulsed {
                    Drive::Pulse {
                        energy: Joules(i.energy),
                        duration: Seconds(i.duration),
                        rate: Hertz(i.rate),
                    }
                } else {
                    Drive::Continuous(Watts(i.power))
                },
                diameter: Metres(i.diameter),
                half_angle: Radians(i.divergence),
                samples: i.samples,
                threshold: i.threshold,
            }),
            _ => return Err("Unknown component".into()),
        };
        Ok(Element {
            part,
            at: v(i.x, i.y),
            size: Metres(i.size),
            angle: Radians(i.angle),
        })
    }
}
fn decode_bench(data: &str) -> Result<Bench, String> {
    let items: Vec<Item> = serde_json::from_str(data).map_err(|e| e.to_string())?;
    Ok(Bench {
        elements: items
            .into_iter()
            .map(Element::try_from)
            .collect::<Result<_, _>>()?,
    })
}
fn request(
    command: &str,
    data: &str,
    context: *mut c_void,
    receive: Option<Receive>,
) -> Result<String, String> {
    match command {
        "links" => return Ok(json!(crate::links::destinations()).to_string()),
        "worlds"=>return Ok(json!(studies::worlds::catalog()).to_string()),
        "radialFrame" => {
            let setup = serde_json::from_str(data).map_err(|_| "Invalid Schwarzschild request")?;
            return Ok(json!(studies::gravity::radial_readout(&setup)?).to_string())
        }
        "diskFrame" | "diskPreview" => {
            let r = serde_json::from_str(data).map_err(|_| "Invalid disk request")?;
            let info = if command == "diskFrame" { world_session().disk_frame(r) } else { studies::worlds::Session::default().disk_frame(r) };
            return Ok(json!(info.ok_or("Invalid disk configuration")?).to_string())
        }
        "validateWorld" => {
            let config = serde_json::from_str(data).map_err(|_| "Invalid simulation setup")?;
            if !studies::worlds::valid(&config) {
                return Err("Invalid simulation settings".into());
            }
            return Ok(json!(config).to_string())
        }
        "saveWorld"=>return Ok(json!(world_session().save()?).to_string()),
        "openWorld"=>return Ok(json!(world_session().load(data)?).to_string()),
        "catalog" => return Ok(json!({
            "experiments": LABS,
            "studies": studies::ALL,
            "accelerator": studies::line::workspace(),
            "stages": studies::line::STAGES,
            "outputs": studies::line::OUTPUTS.iter().copied().collect::<std::collections::BTreeMap<_,_>>(),
            "materials": GLASSES.iter().map(|g| &g.name).collect::<Vec<_>>()
        }).to_string()),
        "handoff"=>{
            let setup=serde_json::from_str(data).map_err(|e|e.to_string())?;
            return Ok(json!(studies::circuit::handoff(&setup)?).to_string());
        }
        "axes"=>{
            let setup=serde_json::from_str(data).map_err(|e|e.to_string())?;
            return Ok(json!(studies::analysis::axes(&setup)?).to_string());
        }
        "scanRow"|"scanPoint"=>{
            let (scan,i,j):(studies::analysis::Scan,usize,usize)=serde_json::from_str(data).map_err(|e|e.to_string())?;
            return Ok(if command=="scanRow"{json!(scan.row(j)?)}else{json!(scan.at(i,j)?)}.to_string());
        }
        "readStudy"=>return Ok(json!(studies::Setup::read(data)?).to_string()),
        "writeStudy"=>{
            let setup: studies::Setup=serde_json::from_str(data).map_err(|e|e.to_string())?;
            return Ok(json!(setup.write()?).to_string());
        },
        "open"=>return Ok(json!(Bench::read(data)?.elements.iter().map(Item::from).collect::<Vec<_>>()).to_string()),
        "save"|"trace"=>{},
        _=>return Err("Unknown command".into())
    }
    let bench = decode_bench(data)?;
    if command == "save" {
        return Ok(json!(bench.write()?).to_string());
    }
    bench.validate()?;
    if bench.is_wave() {
        let a = waveoptics::DoubleSlit::from_bench(&bench)?;
        let detected = a.measure(crate::wave::WIDTH).detected().0;
        let Part::Source(beam) = bench.elements[0].part else {
            unreachable!()
        };
        let emitted = beam.drive.average().0;
        return Ok(json!({"readings":[],"emitted":emitted,"detected":detected,
            "blocked":emitted-a.transmitted().0,"escaped":a.transmitted().0-detected,
            "unresolved":0.,"period":a.period().0,
            "visibility":waveoptics::visibility(a.mask.distinguishability)})
        .to_string());
    }
    let result = raytrace::trace(&bench);
    let issue = result.as_ref().err().cloned();
    let t = result.unwrap_or_default();
    if let Some(callback) = receive {
        let mut rays: Vec<LightRay> = Vec::with_capacity(t.segments.len());
        for s in &t.segments {
            let footprint = match s.parent {
                None => footprint::Footprint::launch(&bench, s),
                Some(i) => rays[i].footprint.through(&bench, &t.segments[i], s),
            };
            rays.push(LightRay {
                normal: s.hit.map_or([0.; 2], |h| h.normal.to_array()),
                footprint,
                launch: s.parent.is_none() as i32,
                contact: s.hit.is_some_and(|h| {
                    let e = &bench.elements[h.element];
                    !matches!(e.part, Part::Aperture { opening } if opening.0 > 0. &&
                        e.local(h.point).y.abs() <= opening.0 / 2.)
                }) as i32,
                x: s.start.x,
                y: s.start.y,
                dx: s.direction.x,
                dy: s.direction.y,
                distance: s.hit.map_or(-1., |h| s.start.distance(h.point)),
                nm: s.wavelength.0 * 1e9,
                watts: s.power.0,
                fraction: s.fraction,
                incidence: s.hit.map_or(0., |h| h.incidence.0),
                source: s.source as i32,
                hit: s.hit.map_or(-1, |h| h.element as i32),
                secondary: s.secondary as i32,
                tir: s.hit.is_some_and(|h| h.tir) as i32,
            });
        }
        callback(context, rays.as_ptr(), rays.len());
    }
    let readings = bench
        .elements
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let r = t.readings.get(i);
            let b = if let Part::Source(b) = e.part {
                Some(b)
            } else {
                None
            };
            json!({"points":e.vertices(),"index":e.part.material().map(|m|m.index(Metres(550e-9))),
          "watts":r.map_or(0.,|d|d.watts),"span":r.and_then(|d|d.extent).map(|(a,b)|b-a),
          "spectrum":r.map(|d|d.spectrum),"peak":b.map(|b|b.drive.peak().0),
          "average":b.map(|b|b.drive.average().0),"irradiance":b.map(|b|b.drive.peak().0/b.area()),
          "fluence":b.and_then(|b|b.fluence())})
        })
        .collect::<Vec<_>>();
    Ok(
        json!({"emitted":t.emitted,"escaped":t.escaped,"blocked":t.blocked,
        "detected":t.detected(),"unresolved":t.unresolved,"readings":readings,"issue":issue})
        .to_string(),
    )
}

// SAFETY: Bridge.h supplies two non-null, NUL-terminated UTF-8 strings. The
// caller holds context alive for the duration of this call. No unwinding over C.
#[unsafe(no_mangle)]
unsafe extern "C" fn phaseglass_request(
    command: *const c_char,
    data: *const c_char,
    context: *mut c_void,
    receive: Option<Receive>,
) -> *mut c_char {
    let result = std::panic::catch_unwind(|| {
        let (command, data) = unsafe { (CStr::from_ptr(command), CStr::from_ptr(data)) };
        request(
            &command.to_string_lossy(),
            &data.to_string_lossy(),
            context,
            receive,
        )
    })
    .unwrap_or_else(|_| Err("Unable to process bench".into()));
    CString::new(result.unwrap_or_else(|error| json!({"error":error}).to_string()))
        .unwrap()
        .into_raw()
}

#[unsafe(no_mangle)]
unsafe extern "C" fn phaseglass_free(ptr: *mut c_char) {
    // SAFETY: only the matching pointer returned by phaseglass_request is accepted.
    drop(unsafe { CString::from_raw(ptr) });
}

#[test]
fn bridge_preserves_every_experiment() {
    let call = |name: &str, data: &str| request(name, data, std::ptr::null_mut(), None).unwrap();
    for lab in LABS {
        let edits = call("open", lab.data);
        let saved: String = serde_json::from_str(&call("save", &edits)).unwrap();
        assert_eq!(Bench::read(&saved), Bench::read(lab.data));
        let output: serde_json::Value = serde_json::from_str(&call("trace", &edits)).unwrap();
        assert!(output["issue"].is_null());
        assert!(output["detected"].as_f64().unwrap() > 0.);
    }
}

/// Borrowed immutable 1024 by 512 table with process lifetime.
#[unsafe(no_mangle)]
extern "C" fn phaseglass_disk_filaments() -> *const f32 {
    studies::worlds::disk_filaments().as_ptr()
}

// SAFETY: Swift supplies writable storage for exactly count floats for this call.
#[unsafe(no_mangle)]
unsafe extern "C" fn phaseglass_radial_samples(
    height: f64,
    output: *mut f32,
    count: usize,
) -> bool {
    if output.is_null() || count != 3921 * 601 {
        return false;
    }
    std::panic::catch_unwind(|| {
        studies::gravity::radial_samples(height, unsafe {
            std::slice::from_raw_parts_mut(output, count)
        })
    })
    .unwrap_or(false)
}

mod wave_bridge;
fn world_session() -> std::sync::MutexGuard<'static, studies::worlds::Session> {
    static WORLD: std::sync::OnceLock<std::sync::Mutex<studies::worlds::Session>> =
        std::sync::OnceLock::new();
    WORLD
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

// SAFETY: settings must be a NUL-terminated string, and rgba writable for
// length bytes. Swift retains both and the callback context during this call.
// The receiver borrows the stroke slice only until it returns.
#[unsafe(no_mangle)]
unsafe extern "C" fn phaseglass_study(
    settings: *const c_char,
    rgba: *mut u8,
    length: usize,
    context: *mut std::ffi::c_void,
    receive: Option<unsafe extern "C" fn(*mut std::ffi::c_void, *const f32, usize) -> bool>,
) -> *mut c_char {
    let result = std::panic::catch_unwind(|| {
        let data = unsafe { CStr::from_ptr(settings) }.to_str().ok()?;
        let (metadata, image) = if let Some(data) = data.strip_prefix("world:") {
            let (info, image) = world_session().frame(serde_json::from_str(data).ok()?)?;
            (serde_json::to_string(&info).ok()?, image)
        } else if let Some(data) = data.strip_prefix("preview:") {
            let (info, image) =
                studies::worlds::Session::default().frame(serde_json::from_str(data).ok()?)?;
            (serde_json::to_string(&info).ok()?, image)
        } else {
            let setup = data.strip_prefix("technical:");
            let f = serde_json::from_str::<studies::Setup>(setup.unwrap_or(data))
                .ok()?
                .frame_style(setup.is_some())
                .ok()?;
            (serde_json::to_string(&f).ok()?, f.image)
        };
        // Packed linear RGB floats feed Metal. The byte path is the CPU fallback.
        let (base, strokes) = image.layers();
        if length == std::mem::size_of_val(base) {
            let sent = strokes.is_empty()
                || receive.is_some_and(|copy| unsafe {
                    copy(context, strokes.as_ptr().cast(), strokes.len())
                });
            let linear = if sent { base } else { image.linear() };
            unsafe { std::ptr::copy_nonoverlapping(linear.as_ptr().cast::<u8>(), rgba, length) };
        } else if length == studies::WIDTH * studies::HEIGHT * 4 {
            let pixels = image.finish();
            unsafe { std::ptr::copy_nonoverlapping(pixels.as_ptr(), rgba, length) };
        } else {
            return None;
        }
        CString::new(metadata).ok().map(CString::into_raw)
    });
    result.ok().flatten().unwrap_or(std::ptr::null_mut())
}
