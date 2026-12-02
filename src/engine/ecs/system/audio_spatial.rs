//! Spatial audio (docs/spec/spatial-audio.md), phase 1: distance falloff and
//! left/right panning per `AudioOutput`, relative to the `AudioObserver`.
//!
//! The main thread works out each spatial output's ear gains once per frame
//! from cached world matrices and sends only the gains that changed. The
//! audio thread multiplies each source's mono sample by its gains, gliding
//! to new values so moving sounds don't click.

use crate::engine::transform::TransformMatrix;

/// Ear gains for one source. Sources without an entry play at 1:1 (flat).
#[derive(Debug, Clone, Copy)]
pub(crate) struct StereoGain {
    left: f32,
    right: f32,
    target_left: f32,
    target_right: f32,
}

impl StereoGain {
    pub(crate) fn new(left: f32, right: f32) -> Self {
        Self { left, right, target_left: left, target_right: right }
    }

    pub(crate) fn retarget(&mut self, left: f32, right: f32) {
        self.target_left = left;
        self.target_right = right;
    }

    /// One sample of glide toward the target. `rate` is the per-sample
    /// fraction (see `glide_rate`).
    #[inline]
    pub(crate) fn tick(&mut self, rate: f32) -> (f32, f32) {
        self.left += (self.target_left - self.left) * rate;
        self.right += (self.target_right - self.right) * rate;
        (self.left, self.right)
    }
}

/// Per-sample glide fraction for a ~20 ms time constant.
pub(crate) fn glide_rate(sample_rate_hz: u32) -> f32 {
    1.0 / (0.020 * (sample_rate_hz as f32).max(1.0))
}

/// How far toward one ear a fully sideways sound pans (1.0 is hard left or
/// right; less keeps some of it in the far ear, which sounds more natural).
const MAX_PAN: f32 = 0.85;

/// Left and right gains for a sound at `position` (world space) heard by an
/// observer with world matrix `observer` (column-major; its -Z is forward and
/// +X right). Full volume within `min` metres, inverse-distance falloff past
/// it, fading to silence at `max`. Panning is constant-power with unity in
/// the centre, and narrows to the centre inside `min` so a sound on your own
/// head or hand never flips sides.
pub(crate) fn spatial_gains(observer: &TransformMatrix, position: [f32; 3], min: f32, max: f32) -> (f32, f32) {
    let rel = [
        position[0] - observer[3][0],
        position[1] - observer[3][1],
        position[2] - observer[3][2],
    ];
    let distance = (rel[0] * rel[0] + rel[1] * rel[1] + rel[2] * rel[2]).sqrt();
    if !distance.is_finite() {
        return (1.0, 1.0);
    }
    if distance >= max {
        return (0.0, 0.0);
    }
    let mut gain = if distance <= min { 1.0 } else { min / distance };
    // Fade out over the last fifth of the range so the cutoff isn't heard.
    let fade_start = max * 0.8;
    if distance > fade_start {
        gain *= (max - distance) / (max - fade_start);
    }

    let right = observer[0];
    let right_length = (right[0] * right[0] + right[1] * right[1] + right[2] * right[2]).sqrt();
    let mut side = 0.0;
    if right_length > 1e-6 && distance > 1e-6 {
        side = (rel[0] * right[0] + rel[1] * right[1] + rel[2] * right[2]) / (right_length * distance);
    }
    side = side.clamp(-1.0, 1.0) * MAX_PAN * (distance / min).min(1.0);
    let angle = (side + 1.0) * std::f32::consts::FRAC_PI_4;
    let unity = std::f32::consts::SQRT_2;
    (gain * angle.cos() * unity, gain * angle.sin() * unity)
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDENTITY: TransformMatrix = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn ahead_is_centred_and_falls_off_with_distance() {
        let (l, r) = spatial_gains(&IDENTITY, [0.0, 0.0, -0.5], 1.0, 40.0);
        assert!(close(l, 1.0) && close(r, 1.0));
        let (l, r) = spatial_gains(&IDENTITY, [0.0, 0.0, -4.0], 1.0, 40.0);
        assert!(close(l, 0.25) && close(r, 0.25));
        assert_eq!(spatial_gains(&IDENTITY, [0.0, 0.0, -40.0], 1.0, 40.0), (0.0, 0.0));
        let (l, _) = spatial_gains(&IDENTITY, [0.0, 0.0, -36.0], 1.0, 40.0);
        assert!(l > 0.0 && l < 1.0 / 36.0);
    }

    #[test]
    fn sideways_pans_toward_that_ear() {
        let (l, r) = spatial_gains(&IDENTITY, [3.0, 0.0, 0.0], 1.0, 40.0);
        assert!(r > l && l > 0.0);
        let (l, r) = spatial_gains(&IDENTITY, [-3.0, 0.0, 0.0], 1.0, 40.0);
        assert!(l > r && r > 0.0);
        // Constant power: the ears' energy matches a centred sound's.
        let (cl, cr) = spatial_gains(&IDENTITY, [0.0, 0.0, -3.0], 1.0, 40.0);
        assert!(close(l * l + r * r, cl * cl + cr * cr));
    }

    #[test]
    fn turning_the_observer_moves_the_sound_to_the_other_side() {
        // Turned to face +X (yaw -90 degrees): right is now +Z.
        let turned: TransformMatrix = [
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [-1.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let (l, r) = spatial_gains(&turned, [0.0, 0.0, 3.0], 1.0, 40.0);
        assert!(r > l);
        let (l, r) = spatial_gains(&turned, [3.0, 0.0, 0.0], 1.0, 40.0);
        assert!(close(l, r));
    }

    #[test]
    fn close_sounds_narrow_to_the_centre() {
        let (l, r) = spatial_gains(&IDENTITY, [0.1, 0.0, 0.0], 1.0, 40.0);
        assert!((l - r).abs() < 0.15);
    }

    #[test]
    fn gains_glide_to_their_target() {
        let mut gain = StereoGain::new(1.0, 1.0);
        gain.retarget(0.0, 2.0);
        let rate = glide_rate(48_000);
        for _ in 0..48_000 {
            gain.tick(rate);
        }
        let (l, r) = gain.tick(rate);
        assert!(l < 1e-3 && (r - 2.0).abs() < 1e-3);
    }
}
