mod labs;
#[cfg(all(target_os = "macos", not(feature = "portable")))]
mod links;
#[cfg(all(target_os = "macos", not(feature = "portable")))]
mod native;
#[cfg(any(not(target_os = "macos"), feature = "portable"))]
mod portable;
mod wave;

#[cfg(all(target_os = "macos", not(feature = "portable")))]
fn main() {
    replay();
    unsafe extern "C" {
        fn phaseglass_main(icon: *const u8, length: usize);
        fn phaseglass_maxwell(
            g: *const [f32; 4],
            f: *mut [f32; 4],
            n: usize,
            omega: f32,
            pulse: bool,
        ) -> bool;
    }
    // SwiftUI owns the main thread for the entire application lifetime.
    unsafe { studies::maxwell::install(phaseglass_maxwell) };
    if std::env::args_os().any(|a| a == "--phases") {
        eprintln!("Metal comparison: {}", studies::maxwell::check_kernel());
    }
    let icon = include_bytes!("../assets/AppIcon.png");
    unsafe { phaseglass_main(icon.as_ptr(), icon.len()) }
}
#[cfg(any(not(target_os = "macos"), feature = "portable"))]
fn main() -> eframe::Result {
    replay();
    portable::run()
}

fn replay() {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() != Some(std::ffi::OsStr::new("--replay")) {
        return;
    }
    let result = (|| -> Result<(), String> {
        let data = std::fs::read(args.next().ok_or("Expected a scan JSON file")?)
            .map_err(|e| e.to_string())?;
        let scan: studies::analysis::Scan =
            serde_json::from_slice(&data).map_err(|e| e.to_string())?;
        scan.csv(std::io::stdout().lock())
    })();
    if let Err(e) = result {
        eprintln!("Replay failed: {e}");
        std::process::exit(1)
    }
    std::process::exit(0)
}
