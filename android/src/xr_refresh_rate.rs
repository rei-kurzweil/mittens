//! Display refresh requests and measured application submission cadence.
use crate::xr_host::Report;
use mittens_engine::engine::ecs::system::graphics_settings_system::XrRefreshRateFeedback;
use openxr as xr;
use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) struct RefreshRate {
    pub feedback: XrRefreshRateFeedback,
}

impl RefreshRate {
    pub fn start(&mut self, session: &xr::Session<xr::Vulkan>, report: &mut Report) {
        self.feedback = XrRefreshRateFeedback::default();
        if session.instance().exts().fb_display_refresh_rate.is_none() {
            report.line("XR refresh extension unavailable");
            return;
        }
        match session.enumerate_display_refresh_rates() {
            Ok(rates) => self.feedback.supported_hz = rates,
            Err(error) => report.line(format!("XR refresh enumeration failed: {error:?}")),
        }
        self.feedback.current_hz = session.get_display_refresh_rate().ok();
        report.line(format!(
            "XR refresh supported={:?} current={:?} Hz",
            self.feedback.supported_hz, self.feedback.current_hz
        ));
    }

    /// Returns true when a new preference starts a cadence measurement window.
    pub fn request(
        &mut self,
        session: &xr::Session<xr::Vulkan>,
        preferred: Option<f32>,
        report: &mut Report,
    ) -> bool {
        let feedback = &mut self.feedback;
        if feedback.requested_hz == preferred {
            return false;
        }
        feedback.requested_hz = preferred;
        feedback.rejected = false;
        if feedback.supported_hz.is_empty() {
            report.line(format!("XR refresh requested={preferred:?} unavailable"));
            return true;
        }
        let rate = preferred.unwrap_or(0.0);
        let request = if rate == 0.0 {
            Some(0.0)
        } else {
            feedback.supported_hz.iter().copied().find(|hz| (hz - rate).abs() < 0.01)
        };
        if let Some(hz) = request {
            let result = session.request_display_refresh_rate(hz);
            feedback.rejected = result.is_err();
            if let Ok(current) = session.get_display_refresh_rate() {
                feedback.current_hz = Some(current);
            }
            report.line(format!("XR refresh requested={hz} Hz result={result:?} current={:?}", feedback.current_hz));
        } else {
            feedback.rejected = true;
            report.line(format!("XR refresh requested={rate} Hz unsupported"));
        }
        true
    }
}

#[derive(Default)]
pub(super) struct FrameCadence {
    start: Option<(Instant, xr::Time)>,
    last: Option<Instant>,
    intervals: u32,
}

impl FrameCadence {
    pub fn record_submission(
        &mut self,
        state: xr::FrameState,
        refresh: &XrRefreshRateFeedback,
        report: &mut Report,
    ) {
        let now = Instant::now();
        if self.last.is_none_or(|last| now.duration_since(last) > Duration::from_secs(1)) {
            *self = Self::default();
        }
        self.last = Some(now);
        let Some((start, predicted_start)) = self.start else {
            self.start = Some((now, state.predicted_display_time));
            return;
        };
        self.intervals += 1;
        if self.intervals == 120 {
            let submitted_fps = f64::from(self.intervals) / now.duration_since(start).as_secs_f64();
            let predicted_step_ms = (state.predicted_display_time.as_nanos() - predicted_start.as_nanos()) as f64
                * 1e-6 / f64::from(self.intervals);
            let predicted_period_ms = state.predicted_display_period.as_nanos() as f64 * 1e-6;
            report.line(format!(
                "XR_FRAME_CADENCE requested_hz={:?} display_hz={:?} submitted_fps={submitted_fps:.2} predicted_step_ms={predicted_step_ms:.2} predicted_period_ms={predicted_period_ms:.2} intervals={}",
                refresh.requested_hz, refresh.current_hz, self.intervals
            ));
            self.start = Some((now, state.predicted_display_time));
            self.intervals = 0;
        }
    }
}
