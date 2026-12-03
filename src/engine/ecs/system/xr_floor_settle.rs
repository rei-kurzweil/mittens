//! Gravity for the tracked view: while the locally tracked avatar stands on
//! something, the gap between its rest-pose soles and that surface (from
//! the lower-body IK) lowers the tracked head and hands until the feet
//! touch. Only ever down: crouching sinks the rest soles below the floor
//! instead, and the crouch IK bends the legs as before, so nothing fights
//! it. Jumps, falls, rocket flight, riding a vehicle and kneeling report no
//! gap, and leave the settled offset alone.

/// Gaps smaller than this are contact.
const CONTACT: f32 = 0.01;
/// A gap must last this long before it counts (a tracking glitch, or the
/// moment stepping down a stair before the capsule drops, doesn't).
const PERSIST_SECONDS: f32 = 0.25;
/// How fast the view settles, metres per second.
const SETTLE_RATE: f32 = 0.6;

#[derive(Debug, Clone, Default)]
pub struct XrFloorSettle {
    /// Metres the tracked view is lowered by, on top of the manual floor
    /// correction (never negative).
    offset: f32,
    /// How long the current gap has lasted.
    floating_for: f32,
    /// The avatar it was settled for: another avatar starts again.
    avatar: Option<crate::engine::ecs::ComponentId>,
    disabled: bool,
}

impl XrFloorSettle {
    pub fn offset(&self) -> f32 {
        if self.disabled { 0.0 } else { self.offset }
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.disabled = !enabled;
        if !enabled {
            self.reset();
        }
    }

    pub fn reset(&mut self) {
        self.offset = 0.0;
        self.floating_for = 0.0;
    }

    /// One frame: `gap` is the tracked avatar's float above its support
    /// (positive: floating), or `None` when it isn't standing on anything.
    pub fn update(
        &mut self,
        avatar: Option<crate::engine::ecs::ComponentId>,
        gap: Option<f32>,
        dt: f32,
    ) {
        if self.disabled || !dt.is_finite() || dt <= 0.0 {
            return;
        }
        if avatar.is_some() && avatar != self.avatar {
            self.avatar = avatar;
            self.reset();
        }
        let Some(gap) = gap.filter(|gap| gap.is_finite() && *gap > CONTACT) else {
            self.floating_for = 0.0;
            return;
        };
        self.floating_for += dt;
        if self.floating_for < PERSIST_SECONDS {
            return;
        }
        let step = gap.min(SETTLE_RATE * dt);
        self.offset += step;
        if gap - step <= CONTACT {
            eprintln!(
                "[XrFloorSettle] view lowered {:.1} cm so the avatar stands on the floor",
                self.offset * 100.0
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ecs::ComponentId;

    /// Runs `seconds` of frames where the avatar floats by `float` minus
    /// what has been settled so far (the settled offset closes the gap).
    fn stand(settle: &mut XrFloorSettle, float: f32, seconds: f32) {
        let dt = 1.0 / 90.0;
        for _ in 0..(seconds / dt) as usize {
            let gap = float - settle.offset();
            settle.update(Some(ComponentId::default()), Some(gap), dt);
        }
    }

    #[test]
    fn a_floating_stand_settles_down_onto_the_floor_and_stays() {
        let mut settle = XrFloorSettle::default();
        stand(&mut settle, 0.15, 1.5);
        assert!((settle.offset() - 0.15).abs() < 0.011, "{}", settle.offset());
        // Crouching sinks the soles: nothing moves back up.
        let settled = settle.offset();
        stand(&mut settle, -0.30, 5.0);
        assert_eq!(settle.offset(), settled);
    }

    #[test]
    fn brief_gaps_and_airborne_frames_change_nothing() {
        let mut settle = XrFloorSettle::default();
        // A glitch shorter than the persistence window.
        stand(&mut settle, 0.2, 0.2);
        stand(&mut settle, 0.0, 0.1);
        stand(&mut settle, 0.2, 0.2);
        assert_eq!(settle.offset(), 0.0);
        // Jumping: no support, no gap.
        for _ in 0..200 {
            settle.update(Some(ComponentId::default()), None, 1.0 / 90.0);
        }
        assert_eq!(settle.offset(), 0.0);
    }

    #[test]
    fn disabling_or_changing_avatar_starts_again() {
        let mut settle = XrFloorSettle::default();
        stand(&mut settle, 0.1, 1.0);
        assert!(settle.offset() > 0.05);
        settle.set_enabled(false);
        assert_eq!(settle.offset(), 0.0);
        settle.set_enabled(true);
        stand(&mut settle, 0.1, 1.0);
        let other = Some(ComponentId::from(slotmap::KeyData::from_ffi((1 << 32) | 7)));
        settle.update(other, Some(0.0), 1.0 / 90.0);
        assert_eq!(settle.offset(), 0.0);
    }
}
