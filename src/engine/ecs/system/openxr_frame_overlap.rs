//! Frame overlap: the GPU draws one XR batch while the CPU runs the next
//! update. The batch's completion wait moves from before the image's release
//! to the start of the next render, before anything touches the renderer.
//! OpenXR lets an image be released with its submitted work still pending
//! (docs/task/frame-overlap-and-physics-step-rate.md).
use super::*;
use crate::engine::frame_timings;

/// On unless `MITTENS_FRAME_OVERLAP=0` (to compare, or if a runtime minds).
pub(super) fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| {
        let enabled = !std::env::var("MITTENS_FRAME_OVERLAP").is_ok_and(|v| v == "0");
        println!("[OpenXR] Frame overlap {}", if enabled { "on" } else { "off" });
        enabled
    })
}

/// Ask for the extension that gives the current time on the runtime's clock.
pub(super) fn enable_clock(
    available: &openxr::ExtensionSet,
    extensions: &mut openxr::ExtensionSet,
) {
    #[cfg(not(windows))]
    {
        extensions.khr_convert_timespec_time = available.khr_convert_timespec_time;
    }
    #[cfg(windows)]
    {
        extensions.khr_win32_convert_performance_counter_time =
            available.khr_win32_convert_performance_counter_time;
    }
}

/// Note how far ahead of its predicted display time a frame reads its poses.
/// Call right before locating them; does nothing without the clock.
pub(super) fn note_display_lead(instance: &openxr::Instance, display: openxr::Time) {
    // Instance::now panics if its extension isn't loaded.
    #[cfg(not(windows))]
    let has_clock = instance.exts().khr_convert_timespec_time.is_some();
    #[cfg(windows)]
    let has_clock = instance.exts().khr_win32_convert_performance_counter_time.is_some();
    if !has_clock {
        return;
    }
    if let Ok(now) = instance.now() {
        frame_timings::add_display_lead_ms((display.as_nanos() - now.as_nanos()) as f64 * 1e-6);
    }
}

/// The batch left drawing when its frame ended, and the last wait for one.
#[derive(Default)]
pub(super) struct FrameOverlap {
    /// Generation of the batch whose completion fence is submitted, not yet
    /// waited for. The fence can't be reused while this is set.
    pub(super) pending: Option<u64>,
    /// What this frame's render waited for the batch before it.
    pub(super) waited: Option<Duration>,
}

impl OpenXRSystem {
    /// Wait for the batch still drawing, if any, and let the renderer reuse
    /// its resources. Call before a frame's first renderer change, and
    /// before the session or renderer goes away.
    pub fn finish_pending_batch(&mut self, renderer: &mut VulkanoRenderer) {
        let Some(sess) = self.state.as_mut().and_then(|state| state.session.as_mut()) else {
            return;
        };
        sess.overlap.waited = None;
        let Some(generation) = sess.overlap.pending.take() else {
            return;
        };
        // Part of the XR render, as when the wait is inside render_xr.
        let _xr_timing = frame_timings::scope(frame_timings::Part::Xr);
        let _gpu_done_timing = frame_timings::scope(frame_timings::Part::GpuDone);
        let started = Instant::now();
        // SAFETY: `pending` means this session's live fence was submitted
        // and has not been waited for or reset since.
        let waited =
            unsafe { xr_renderer::wait_xr_completion(&sess.vk_device, sess.vk_completion_fence) };
        match waited {
            // SAFETY: the fence followed the batch on the same queue, and
            // nothing joined the renderer's chain after it: only a render
            // submits, and each starts here.
            Ok(()) => unsafe {
                if let Err(e) = renderer.finish_xr_batch_after_external_wait() {
                    eprintln!("[OpenXR] failed to finish XR render batch: {e}");
                }
            },
            Err(e) => {
                sess.vk_completion_fence_usable = false;
                eprintln!("[OpenXR] XR batch {generation} completion wait failed: {e:?}");
                if let Err(wait_error) = renderer.wait_for_xr_batch_on_error() {
                    eprintln!(
                        "[OpenXR] XR batch {generation} recovery wait failed: {wait_error}"
                    );
                    let _ = sess.session.request_exit();
                    sess.render_failed = true;
                }
            }
        }
        let elapsed = started.elapsed();
        sess.overlap.waited = Some(elapsed);
        if Self::profile_systems_enabled() {
            self.render_profile.completion_wait += elapsed;
        }
    }
}
