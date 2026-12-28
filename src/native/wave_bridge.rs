use super::{CStr, c_char, decode_bench};
use crate::wave::{Display, HEIGHT, WIDTH};

#[repr(C)]
struct WaveFrame {
    rgba: *const u8,
    curve: *const f64,
    histogram: *const u64,
    width: usize,
    height: usize,
    bins: usize,
    count: u64,
    schematic: [f32; 7],
}

// SAFETY: The caller provides a NUL-terminated string and retains the returned
// display until phaseglass_wave_free. Swift copies borrowed slices before advancing.
#[unsafe(no_mangle)]
unsafe extern "C" fn phaseglass_wave_new(items: *const c_char) -> *mut Display {
    std::panic::catch_unwind(|| {
        let data = unsafe { CStr::from_ptr(items) }.to_str().ok()?;
        let display = Display::new(&decode_bench(data).ok()?).ok()?;
        Some(Box::into_raw(Box::new(display)))
    })
    .ok()
    .flatten()
    .unwrap_or(std::ptr::null_mut())
}

// Negative events select a wavefront frame. Zero leaves an exposure paused.
#[unsafe(no_mangle)]
unsafe extern "C" fn phaseglass_wave_frame(
    ptr: *mut Display,
    time: f64,
    events: f64,
    clear: bool,
) -> WaveFrame {
    // SAFETY: Main-thread only, with an exclusive live handle from phaseglass_wave_new.
    let d = unsafe { &mut *ptr };
    if clear {
        d.clear();
    }
    if events < 0. {
        d.animate(time);
    } else {
        d.expose(events);
    }
    WaveFrame {
        rgba: d.pixels.as_ptr().cast(),
        curve: d.curve.as_ptr(),
        histogram: d.histogram.as_ptr(),
        width: WIDTH,
        height: HEIGHT,
        bins: d.histogram.len(),
        count: d.count,
        schematic: crate::wave::schematic(d.setup),
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn phaseglass_wave_free(ptr: *mut Display) {
    // SAFETY: The unique owner releases this allocation exactly once in deinit.
    unsafe { drop(Box::from_raw(ptr)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;

    #[test]
    fn wave_session_switches_between_wavefronts_and_exposures() {
        let data = super::super::request(
            "open",
            include_str!("../../experiments/double-slit.ron"),
            std::ptr::null_mut(),
            None,
        )
        .unwrap();
        let json = CString::new(data).unwrap();
        // SAFETY: Use one handle, with no overlapping borrows, as Swift does.
        unsafe {
            let ptr = phaseglass_wave_new(json.as_ptr());
            assert!(!ptr.is_null());
            let wave = phaseglass_wave_frame(ptr, 0.25, -1., false);
            assert_eq!((wave.width, wave.height), (WIDTH, HEIGHT));
            assert_eq!(phaseglass_wave_frame(ptr, 0., 1., true).count, 1);
            assert_eq!(phaseglass_wave_frame(ptr, 0., 0., false).count, 1);
            assert_eq!(phaseglass_wave_frame(ptr, 0., 30., false).count, 31);
            let frame = phaseglass_wave_frame(ptr, 0., 0., true);
            assert_eq!(frame.count, 0);
            assert!(
                std::slice::from_raw_parts(frame.histogram, frame.bins)
                    .iter()
                    .all(|&x| x == 0)
            );
            phaseglass_wave_free(ptr);
        }
    }
}
