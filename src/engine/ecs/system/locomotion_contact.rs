//! The vertical physics layer of tracked locomotion. Gravity and static
//! contact put the locomotion root's capsule on the floor; the avatar's
//! body hangs from the tracked head, so where its feet end up depends on
//! the user's headset height, not on the floor. This closes that loop: the
//! leg IK reaches for the support static contact found under the posture's
//! contact points (standing soles upright, knees kneeling or crawling), and
//! whatever gap remains after it (floating where a leg can't reach down,
//! sinking where knees can't bend further) shifts the tracked world, head
//! and hands together, until those points rest on the support. The camera
//! stays on the user's head; the world moves under it, so the view can
//! step a little as the posture changes.
//!
//! No gap is reported while the avatar isn't standing on anything near its
//! capsule (jumping, falling, rocket flight), rides a mount or has no
//! collision: the offset holds still until contact returns.

/// Gaps smaller than this are contact.
const CONTACT: f32 = 0.01;
/// A gap must last this long before it moves the world (a tracking glitch,
/// or a foot passing over a stair's edge, doesn't).
const PERSIST_SECONDS: f32 = 0.15;
/// How fast the world shifts, metres per second.
const RATE: f32 = 0.8;
/// The furthest it shifts either way. 1 m saturated with an avatar shorter
/// than the user (Miku) on top of a manual floor correction of -0.5 m,
/// leaving her feet 12 cm above the floor.
const LIMIT: f32 = 2.0;

#[derive(Debug, Clone, Default)]
pub struct LocomotionContactSystem {
    /// Metres the tracked head and hands are lowered by (negative: raised),
    /// on top of the manual floor correction.
    offset: f32,
    /// How long the current gap has lasted.
    gap_for: f32,
    /// The avatar it was found for: another avatar starts again.
    avatar: Option<crate::engine::ecs::ComponentId>,
    disabled: bool,
    /// Seconds since the last diagnostic line (MITTENS_FLOOR_DEBUG=1).
    debug_elapsed: f32,
}

/// MITTENS_FLOOR_DEBUG=1 prints the tracked avatar's contact once a second
/// (read once).
pub fn debug_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var("MITTENS_FLOOR_DEBUG").is_ok_and(|v| v == "1"))
}

impl LocomotionContactSystem {
    /// True when the shift is at its limit: the gap can't close further.
    pub fn saturated(&self) -> bool {
        !self.disabled && self.offset.abs() >= LIMIT - 1e-4
    }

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
        self.gap_for = 0.0;
    }

    /// One frame: `gap` is how far the tracked avatar's contacts are from
    /// their support after the leg IK (positive floats, negative sinks), or
    /// `None` when it isn't standing on anything.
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
        let Some(gap) = gap.filter(|gap| gap.is_finite() && gap.abs() > CONTACT) else {
            self.gap_for = 0.0;
            return;
        };
        self.gap_for += dt;
        if self.gap_for < PERSIST_SECONDS {
            return;
        }
        // Lowering the world's tracked head by the gap closes it: a float
        // lowers, a sink raises.
        let step = gap.clamp(-RATE * dt, RATE * dt);
        self.offset = (self.offset + step).clamp(-LIMIT, LIMIT);
    }

    /// True about once a second while diagnostics are on.
    pub fn debug_due(&mut self, dt: f32) -> bool {
        if !debug_enabled() {
            return false;
        }
        self.debug_elapsed += dt;
        if self.debug_elapsed < 1.0 {
            return false;
        }
        self.debug_elapsed = 0.0;
        true
    }
}

/// One diagnostic line: the tracked avatar's lower-body status, each
/// foot's rest sole, the support under it, where the leg put the sole and
/// the knee, the gap, and the manual and contact offsets (metres, world Y).
pub fn print_debug(
    world: &crate::engine::ecs::World,
    lower_body: &super::ik::lower_body::LowerBodyIkSystem,
    manual: f32,
    contact: &LocomotionContactSystem,
    tracked: Option<crate::engine::ecs::ComponentId>,
    gap: Option<f32>,
) {
    let fmt = |value: Option<f32>| value.map_or("-".to_string(), |v| format!("{v:.3}"));
    let Some(id) = tracked else {
        // Which avatars the leg IK has, and why none counts as XR-tracked
        // (an InputXR ancestor with a valid pose this frame).
        let avatars = lower_body
            .avatar_statuses()
            .into_iter()
            .map(|(id, status)| {
                let mut node = Some(id);
                let mut input = None;
                while let Some(current) = node {
                    if let Some(xr) = world
                        .get_component_by_id_as::<crate::engine::ecs::component::InputXRComponent>(current)
                    {
                        input = Some(format!("InputXR enabled {} pose_valid {}", xr.enabled, xr.pose_valid));
                        break;
                    }
                    node = world.parent_of(current);
                }
                format!("{id:?} {status:?} {}", input.unwrap_or_else(|| "no InputXR above".into()))
            })
            .collect::<Vec<_>>()
            .join("; ");
        eprintln!(
            "[LocomotionContact] no XR-tracked avatar in the leg IK ({avatars}); manual {:.3} contact {:.3}",
            manual,
            contact.offset()
        );
        return;
    };
    let avatar = world.get_component_by_id_as::<crate::engine::ecs::component::AvatarControlComponent>(id);
    let collision = avatar.map(|a| a.collision_enabled);
    let capsule_ready = avatar.map(|a| a.capsule_ready);
    // The capsule's bottom (world Y), where contacts rest it.
    let capsule_bottom = avatar.and_then(|a| {
        let zone = world.parent_of(a.capsule_collidable_id?)?;
        let shape = world
            .get_component_by_id_as::<crate::engine::ecs::component::ZoneComponent>(zone)?
            .shape;
        let frame = super::TransformSystem::world_model(world, a.capsule_transform_id?)?;
        let (center, shape) = super::collision_geometry::axis_aligned_world_shape(shape, frame)?;
        Some(center[1] + shape.aabb_local().0[1])
    });
    let feet = lower_body.feet(id).map(|feet| {
        feet.iter()
            .map(|foot| {
                format!(
                    "{:?} rest {:.3} floor {} sole {:.3} knee {:.3}",
                    foot.phase,
                    foot.base_sole[1],
                    fmt(foot.support_height),
                    foot.solved_sole[1],
                    foot.knee[1]
                )
            })
            .collect::<Vec<_>>()
            .join(" | ")
    });
    eprintln!(
        "[LocomotionContact] status {:?} collision {:?} capsule_ready {:?} capsule_bottom {} deck {:?} gap {} manual {:.3} contact {:.3}{} feet [{}]",
        lower_body.status(id),
        collision,
        capsule_ready,
        fmt(capsule_bottom),
        lower_body.deck(id),
        fmt(gap),
        manual,
        contact.offset(),
        if contact.saturated() { " (AT LIMIT)" } else { "" },
        feet.unwrap_or_else(|| "none".into())
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ecs::ComponentId;

    /// Runs `seconds` of frames where the contacts are `gap` from support
    /// before any offset (the offset closes it as it grows).
    fn hold(contact: &mut LocomotionContactSystem, gap: f32, seconds: f32) {
        let dt = 1.0 / 90.0;
        for _ in 0..(seconds / dt) as usize {
            let remaining = gap - contact.offset();
            contact.update(Some(ComponentId::default()), Some(remaining), dt);
        }
    }

    #[test]
    fn floating_lowers_and_sinking_raises_until_contact() {
        let mut contact = LocomotionContactSystem::default();
        hold(&mut contact, 0.15, 1.0);
        assert!((contact.offset() - 0.15).abs() < 0.011, "{}", contact.offset());
        // Sinking 10 cm past what the knees can bend: the world rises.
        hold(&mut contact, 0.05, 1.0);
        assert!((contact.offset() - 0.05).abs() < 0.011, "{}", contact.offset());
        // In contact: nothing moves.
        let held = contact.offset();
        hold(&mut contact, held, 2.0);
        assert_eq!(contact.offset(), held);
    }

    #[test]
    fn brief_gaps_and_airborne_frames_change_nothing() {
        let mut contact = LocomotionContactSystem::default();
        hold(&mut contact, 0.2, 0.1);
        hold(&mut contact, 0.0, 0.1);
        hold(&mut contact, -0.2, 0.1);
        assert_eq!(contact.offset(), 0.0);
        for _ in 0..200 {
            contact.update(Some(ComponentId::default()), None, 1.0 / 90.0);
        }
        assert_eq!(contact.offset(), 0.0);
    }

    #[test]
    fn disabling_or_changing_avatar_starts_again() {
        let mut contact = LocomotionContactSystem::default();
        hold(&mut contact, 0.1, 1.0);
        assert!(contact.offset() > 0.05);
        contact.set_enabled(false);
        assert_eq!(contact.offset(), 0.0);
        contact.set_enabled(true);
        hold(&mut contact, 0.1, 1.0);
        let other = Some(ComponentId::from(slotmap::KeyData::from_ffi((1 << 32) | 7)));
        contact.update(other, Some(0.0), 1.0 / 90.0);
        assert_eq!(contact.offset(), 0.0);
    }
}
