//! XR eye projection and render-only stage placement.
use super::OpenXRSystem;
use crate::engine::ecs::system::avatar_control_system::camera_view::third_person_model;
use crate::engine::ecs::system::TransformSystem;
use crate::engine::ecs::{ComponentId, World, component::{CameraXRComponent, XrLensType}};
use crate::engine::graphics::{CameraData, VisualWorld};

/// How far the headset may move from the third-person view's centre before
/// the centre follows it (stage metres): the eyes stay inside the camera's
/// collision sphere (CAMERA_RADIUS 0.25), so leaning can't put them through
/// a wall the camera stopped short of.
const THIRD_PERSON_HEAD_SLACK: f32 = 0.2;

#[derive(Default)]
pub(super) struct EyeView {
    /// The third-person view's centre: the headset's pose when it began,
    /// its position dragged along once the headset moves past the slack.
    third_person_center: Option<(ComponentId, openxr::Posef)>,
    /// A centred lens's head pose (position and yaw) when it became active.
    lens_center: Option<(ComponentId, openxr::Posef)>,
    /// The last frame's third-person view relative to the tracked frame:
    /// world (as seen) from world (as tracked); None in first person.
    view_offset: Option<[[f32; 4]; 4]>,
}

impl EyeView {
    pub(super) fn view_offset(&self) -> Option<[[f32; 4]; 4]> {
        self.view_offset
    }

    pub(super) fn cameras(
        &mut self,
        world: &World,
        visuals: &VisualWorld,
        raw_head: openxr::Posef,
        views: &[openxr::View],
    ) -> Option<Vec<CameraData>> {
        self.view_offset = None;
        let tracked_frame = OpenXRSystem::tracking_world_frame(world, visuals, raw_head)?;
        let camera_id = visuals
            .active_xr_camera()
            .or_else(|| OpenXRSystem::first_enabled_camera_xr(world))?;
        let camera = world.get_component_by_id_as::<CameraXRComponent>(camera_id)?;
        // A rig-less camera with a lens type puts the eyes at the camera.
        let lens = Some(camera.lens_type)
            .filter(|lens| *lens != XrLensType::Stage)
            .filter(|_| OpenXRSystem::input_xr_ancestor(world, camera_id).is_none());
        if lens != Some(XrLensType::Centered) {
            self.lens_center = None;
        }
        let world_from_stage = if let Some(lens) = lens {
            self.third_person_center = None;
            let camera_world = TransformSystem::world_model(world, camera_id)?;
            let head = if lens == XrLensType::Centered {
                let center = match self.lens_center {
                    Some((id, pose)) if id == camera_id => pose,
                    _ => level_pose(raw_head),
                };
                self.lens_center = Some((camera_id, center));
                center
            } else {
                raw_head
            };
            OpenXRSystem::mul_mat4(
                &camera_world,
                &OpenXRSystem::invert_affine_transform(&OpenXRSystem::mat4_from_pose(head)),
            )
        } else if let Some(model) = third_person_model(world, camera.avatar_view_owner) {
            // Center the view at entry, then preserve headset movement
            // (within the slack) and both eyes' offsets in OpenXR stage
            // space.
            let mut center = match self.third_person_center {
                Some((id, pose)) if id == camera_id => pose,
                _ => raw_head,
            };
            center.position = follow_within(center.position, raw_head.position, THIRD_PERSON_HEAD_SLACK);
            self.third_person_center = Some((camera_id, center));
            let view_from_stage =
                OpenXRSystem::invert_affine_transform(&OpenXRSystem::mat4_from_pose(center));
            let world_from_stage = OpenXRSystem::mul_mat4(&model, &view_from_stage);
            self.view_offset = Some(OpenXRSystem::mul_mat4(
                &world_from_stage,
                &OpenXRSystem::invert_affine_transform(&tracked_frame),
            ));
            world_from_stage
        } else {
            self.third_person_center = None;
            tracked_frame
        };
        let z_far = view_far(camera, &world_from_stage);
        Some(
            views
                .iter()
                .map(|v| {
                    let world_from_eye = OpenXRSystem::mul_mat4(
                        &world_from_stage,
                        &OpenXRSystem::mat4_from_pose(v.pose),
                    );
                    CameraData {
                        view: OpenXRSystem::invert_affine_transform(&world_from_eye),
                        proj: OpenXRSystem::proj_from_fov_rh_zo(v.fov, camera.z_near, z_far),
                        transform: OpenXRSystem::transform_from_matrix_world(world_from_eye),
                    }
                })
                .collect(),
        )
    }
}

/// A scaled rig (a tiny player) scales view space with it. Far is a world
/// distance, so it reaches as far into the world at any scale; near stays in
/// view space so it stays close to a shrunken viewer.
fn view_far(camera: &CameraXRComponent, world_from_stage: &[[f32; 4]; 4]) -> f32 {
    let column = world_from_stage[1];
    let rig_scale = (column[0] * column[0] + column[1] * column[1] + column[2] * column[2]).sqrt();
    if !rig_scale.is_finite() || rig_scale <= 0.0 {
        return camera.z_far;
    }
    (camera.z_far / rig_scale).max(camera.z_near * 2.0)
}

/// The pose's position and its heading about the vertical (no pitch or
/// roll): looking level from a centred lens looks along the camera.
fn level_pose(pose: openxr::Posef) -> openxr::Posef {
    let q = pose.orientation;
    // Forward (-Z) rotated by q, on the ground plane.
    let fx = -2.0 * (q.x * q.z + q.w * q.y);
    let fz = -(1.0 - 2.0 * (q.x * q.x + q.y * q.y));
    let yaw = (-fx).atan2(-fz);
    let (sin, cos) = (0.5 * yaw).sin_cos();
    openxr::Posef {
        orientation: openxr::Quaternionf { x: 0.0, y: sin, z: 0.0, w: cos },
        position: pose.position,
    }
}

/// `center` moved toward `head` just enough that `head` is within `slack`.
fn follow_within(center: openxr::Vector3f, head: openxr::Vector3f, slack: f32) -> openxr::Vector3f {
    let d = [head.x - center.x, head.y - center.y, head.z - center.z];
    let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if length <= slack || !length.is_finite() {
        return center;
    }
    let k = 1.0 - slack / length;
    openxr::Vector3f { x: center.x + d[0] * k, y: center.y + d[1] * k, z: center.z + d[2] * k }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ecs::component::TransformComponent;

    #[test]
    fn far_plane_is_a_world_distance_under_a_scaled_rig() {
        let camera = CameraXRComponent::new(true);
        let rig = |s: f32| TransformComponent::new().with_scale(s, s, s).transform.model;
        assert_eq!(view_far(&camera, &rig(1.0)), camera.z_far);
        // A rig at a tenth of the size sees the same 100 m of world.
        assert!((view_far(&camera, &rig(0.1)) - camera.z_far / 0.1).abs() < 1e-2);
        // A degenerate rig keeps the authored far plane.
        assert_eq!(view_far(&camera, &rig(0.0)), camera.z_far);
    }

    #[test]
    fn a_centred_lens_keeps_only_the_heads_heading() {
        // Turned 0.6 rad left (about +Y), then pitched down 0.4 rad.
        let (ys, yc) = (0.3f32).sin_cos();
        let (ps, pc) = (-0.2f32).sin_cos();
        let yaw = [0.0, ys, 0.0, yc];
        let pitch = [ps, 0.0, 0.0, pc];
        // yaw * pitch
        let q = [
            yaw[3] * pitch[0] + yaw[0] * pitch[3] + yaw[1] * pitch[2] - yaw[2] * pitch[1],
            yaw[3] * pitch[1] - yaw[0] * pitch[2] + yaw[1] * pitch[3] + yaw[2] * pitch[0],
            yaw[3] * pitch[2] + yaw[0] * pitch[1] - yaw[1] * pitch[0] + yaw[2] * pitch[3],
            yaw[3] * pitch[3] - yaw[0] * pitch[0] - yaw[1] * pitch[1] - yaw[2] * pitch[2],
        ];
        let pose = openxr::Posef {
            orientation: openxr::Quaternionf { x: q[0], y: q[1], z: q[2], w: q[3] },
            position: openxr::Vector3f { x: 0.2, y: 1.6, z: -0.1 },
        };
        let level = level_pose(pose);
        let o = level.orientation;
        assert!(o.x.abs() < 1e-5 && o.z.abs() < 1e-5, "{o:?}");
        assert!((o.y - ys).abs() < 1e-4 && (o.w - yc).abs() < 1e-4, "{o:?}");
        assert_eq!(level.position.y, 1.6);
    }

    #[test]
    fn third_person_center_follows_the_head_only_past_the_slack() {
        let v = |x: f32, y: f32, z: f32| openxr::Vector3f { x, y, z };
        let center = v(0.0, 1.6, 0.0);
        // Within the slack: the centre holds.
        let held = follow_within(center, v(0.1, 1.6, 0.0), 0.2);
        assert_eq!((held.x, held.y, held.z), (0.0, 1.6, 0.0));
        // Half a metre out: dragged along to 0.2 m behind the head.
        let dragged = follow_within(center, v(0.5, 1.6, 0.0), 0.2);
        assert!((dragged.x - 0.3).abs() < 1e-5 && (dragged.y - 1.6).abs() < 1e-5, "{}", dragged.x);
    }
}
