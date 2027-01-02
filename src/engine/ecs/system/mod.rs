pub mod amplitude_system;
mod xr_emote_system;
pub(crate) mod ancestor_index;
pub(crate) mod animation_keyframe_evaluator;
pub(crate) mod animation_scheduler;
pub mod animation_system;
pub(crate) mod armature_scope;
pub mod armature_visualization_system;
pub mod asset_system;
pub mod attachment_system;
pub(crate) mod audio_clip_lod;
pub mod audio_decode;
pub mod audio_decode_thread;
pub mod audio_graph_compiler;
pub mod audio_input_system;
pub mod audio_sample_format_convert;
pub mod audio_system;
pub(crate) mod audio_spatial;
pub(crate) mod audio_system_fundsp;
pub mod avatar_body_yaw_system;
pub mod avatar_control_system;
pub mod bounds_system;
pub mod bounds_visualization_system;
pub(crate) mod bvh_snapshot_mesh;
pub mod bvh_system;
pub mod bvh_visualization_system;
pub mod camera_system;
pub mod camera_visualization_system;
pub mod climbing_system;
pub mod clipping_system;
pub mod clock_system;
pub mod pointer_lock_system;
pub(crate) mod collidable_bvh;
pub(crate) mod collision_geometry;
pub(crate) mod geometry_bake;
pub mod collision_shape_inference;
pub mod combine_mesh_system;
pub mod csg_system;
pub mod cursor_3d;
pub mod data_renderer_system;
mod destroyable_appearance;
mod destroyable_breakaway;
mod destroyable_group;
pub mod destroyable_system;
pub mod draggable_system;
pub mod editor;
mod editor_asset_paths;
pub mod editor_inspector_system;
pub(crate) mod editor_inspector_system_stopgap_mms_adapter;
pub mod editor_paint_system;
pub mod editor_paint_system_state_manager;
pub mod editor_scene_hit;
pub mod editor_system;
pub mod external_xr_frame;
pub mod fit_bounds_system;
pub mod gesture_system;
pub mod gizmo_system;
pub mod gltf_bounds_visualization_system;
mod gltf_height;
pub mod gltf_system;
pub mod grabbable_system;
pub mod hand_pose_driver_simulation;
pub mod graphics_settings_system;
mod gravity_scope;
pub mod grid_gesture;
pub mod grid_system;
pub mod hand_tracking;
pub mod hand_tracking_system;
pub mod haptic_system;
pub mod http_client_system;
pub mod http_server_system;
pub mod humanoid_bone_map_system;
pub mod ik;
pub mod ik_system;
pub mod implicit_surface_system;
pub mod input_system;
mod input_xr_flying;
pub mod input_xr_gamepad_system;
pub mod joint_basis_retargeting_system;
pub mod keyboard_input_system;
pub mod layout;
pub mod light_system;
pub mod material_system;
pub mod mesh_bounds_system;
pub mod mirror_system;
pub mod model;
pub mod morph_target_system;
pub mod multiplayer_blending_system;
pub mod multiplayer_system;
mod replication_places;
pub mod replication_system;
pub mod music_system;
pub mod object_placement_preview;
pub mod openxr_system;
pub mod paint_placement;
pub mod panel_system;
pub mod path_finding_system;
pub mod path_samples;
pub(crate) mod path_constraint_system;
pub mod path_visualization_system;
pub mod pipeline_system;
pub mod pointer_system;
pub mod pose_capture_system;
pub mod raycast_system;
pub mod render_to_texture_system;
pub(crate) mod render_visibility;
pub mod renderable_system;
pub mod renderer_stats_system;
pub mod rest_attachment;
// The room graph core; RoomSystem drives it.
#[allow(dead_code)]
pub(crate) mod room_graph_core;
pub mod rigging_system;
pub mod room_system;
pub mod router_system;
pub mod particle_constraint_solver;
pub mod ragdoll_system;
pub mod scroll_system;
pub mod secondary_motion_constraint_system;
pub mod secondary_motion_system;
pub mod selection_system;
pub mod skinned_mesh_system;
pub use rigging_system::RiggingSystem;
pub mod slider_system;
pub(crate) mod spatial_bvh;
pub mod spring_bone_visualization_system;
pub mod static_contact_system;
pub(crate) mod integrity_system;
pub(crate) mod blast_system;
pub mod system_world;
mod system_world_grip;
mod system_world_raycastable;
mod system_world_transform;
pub(crate) mod transform_deferral;
mod system_world_render;
pub mod text_input_system;
pub mod text_system;
pub mod texture_system;
pub mod toggle_system;
pub mod transform_operator;
pub mod transform_system;
pub(crate) mod transform_tree;
pub mod transition_system;
pub(crate) mod triangle_collision;
pub mod velocity_system;
mod velocity_drive;
mod spring_system;
pub mod vr_types;
pub mod xr_eye_tracking_system;
pub(crate) mod xr_head_lock;
pub mod locomotion_contact;
pub mod lod_system;
pub mod view_follow_system;
#[cfg(feature = "voice")]
pub mod voice;
pub mod xr_settings_system;
pub mod avatar_settings_system;
pub mod input_settings_system;
pub mod zone_query;
pub(crate) mod world_raycast;
pub mod zone_visualization_system;
pub(crate) mod particle_system;
pub(crate) mod tube_trail_system;

pub use amplitude_system::{AmplitudeSnapshot, AmplitudeSystem};
pub use animation_system::AnimationSystem;
pub use armature_visualization_system::ArmatureVisualizationSystem;
pub use asset_system::AssetSystem;
pub use attachment_system::{AttachmentSystem, MountedRelationship};
pub(crate) use attachment_system::{AirFrame, CarryContact};
pub use audio_input_system::AudioInputSystem;
pub use audio_system::AudioSystem;
pub use avatar_body_yaw_system::AvatarBodyYawSystem;
pub use avatar_control_system::AvatarControlSystem;
pub use bounds_visualization_system::BoundsVisualizationSystem;
pub use bvh_system::BvhSystem;
pub use camera_system::{Camera3D, CameraHandle, CameraSystem};
pub use camera_visualization_system::{CameraVisualizationRequest, CameraVisualizationSystem};
pub use clipping_system::ClippingSystem;
pub use clock_system::{ClockDriver, ClockSystem};
pub use pointer_lock_system::PointerLockSystem;
pub use combine_mesh_system::CombineMeshSystem;
pub use cursor_3d::Cursor3dSystem;
pub use data_renderer_system::{
    DataRendererSystem, DetailRendererSpec, ItemRendererSpec, RendererSpec, UiDetailItem, UiItem,
    UiItemKind,
};
pub use draggable_system::DraggableSystem;
pub use editor::EditorContextSystem;
pub use editor_inspector_system::EditorInspectorSystem;
pub use editor_paint_system::EditorPaintSystem;
pub use editor_system::EditorSystem;
pub use fit_bounds_system::FitBoundsSystem;
pub use gesture_system::{GestureState, GestureSystem, GrabToggle};
pub use gizmo_system::TransformGizmoSystem;
pub use gltf_bounds_visualization_system::GltfBoundsVisualizationSystem;
pub use gltf_system::GLTFSystem;
pub use grabbable_system::GrabbableSystem;
pub use hand_pose_driver_simulation::HandPoseDriverSimulationSystem;
pub use graphics_settings_system::GraphicsSettingsSystem;
pub use grid_system::GridSystem;
pub use hand_tracking_system::HandTrackingSystem;
pub use haptic_system::HapticSystem;
pub use http_client_system::HttpClientSystem;
pub use http_server_system::HttpServerSystem;
pub use humanoid_bone_map_system::{
    HumanoidBoneMapReport, HumanoidBoneMapSystem, HumanoidSlotProvenance, HumanoidSlotReport,
    HumanoidSlotStatus, ResolvedHumanoidTarget, ResolvedHumanoidTargetKind,
};
pub use ik::HeadNeckBodyConstraintSystem;
pub use ik::LowerBodyIkSystem;
pub use ik_system::IKSystem;
pub use implicit_surface_system::ImplicitSurfaceSystem;
pub use input_system::InputSystem;
pub use input_xr_gamepad_system::InputXRGamepadSystem;
pub use joint_basis_retargeting_system::{
    JointBasisRetargetingSystem, LandmarkDirection, ResolvedRetargetBasis, RetargetBasisDefinition,
    RetargetBasisDiagnosticSnapshot, RetargetBasisProvenance, RetargetBasisStatus,
};
pub use keyboard_input_system::KeyboardInputSystem;
pub use layout::LayoutSystem;
pub use light_system::LightSystem;
pub use mesh_bounds_system::{MeshBoundsSystem, MeshOutputBounds, MeshOutputKind};
pub use mirror_system::MirrorSystem;
pub use multiplayer_blending_system::MultiplayerBlendingSystem;
pub use multiplayer_system::MultiplayerSystem;
pub use replication_system::ReplicationSystem;
pub use music_system::MusicSystem;
pub use openxr_system::OpenXRSystem as XrSystem;
pub use pipeline_system::PipelineSystem;
pub use pointer_system::{PointerActivations, PointerSystem, PointerTopologyContext};
pub use pose_capture_system::PoseCaptureSystem;
pub use raycast_system::{PointerRaySnapshot, RayCastSystem};
pub use render_to_texture_system::RenderToTextureSystem;
pub use renderable_system::RenderableSystem;
pub use renderer_stats_system::RendererStatsSystem;
pub use rest_attachment::ResolvedRestAttachment;
pub use router_system::RouterSystem;
pub use scroll_system::ScrollingSystem;
pub use secondary_motion_constraint_system::SecondaryMotionConstraintSystem;
pub use ragdoll_system::RagdollSystem;
pub use secondary_motion_system::SecondaryMotionSystem;
pub use secondary_motion_system::{
    SecondaryMotionChainSnapshot, SecondaryMotionColliderSnapshot, SecondaryMotionSegmentSnapshot,
};
pub use selection_system::SelectionSystem;
pub use skinned_mesh_system::SkinnedMeshSystem;
pub use slider_system::SliderSystem;
pub use spring_bone_visualization_system::{
    SpringBoneVisualizationRequest, SpringBoneVisualizationSystem,
};
pub use system_world::SystemWorld;
pub use text_input_system::TextInputSystem;
pub use text_system::TextSystem;
pub use texture_system::TextureSystem;
pub use toggle_system::ToggleSystem;
pub use transform_operator::TransformOperatorSystem;
pub use transform_system::{TransformAccessError, TransformSystem};
pub use transition_system::TransitionSystem;
pub use velocity_system::VelocitySystem;
pub use vr_types::{XrGamepadState, XrHandGamepadState, XrInputState};
pub use xr_eye_tracking_system::XREyeTrackingSystem;
pub use xr_settings_system::XrSettingsSystem;
pub use avatar_settings_system::AvatarSettingsSystem;
pub use input_settings_system::{ExpressionStick, GrabMode, InputSettingsSystem, SeatButton, VoiceButton};
pub use zone_query::{
    ZoneContact, ZoneOverlap, ZoneQueryError, ZoneRelation, ZoneSeparation, ZoneSweepHit,
    classify_point as classify_zone_point, contact_zones, overlap_zones, resolve_zone_frame,
    sweep_capsule_floor, zones_in_subtree,
};
pub use zone_visualization_system::{ZoneVisualizationRequest, ZoneVisualizationSystem};

use super::World;
use crate::engine::graphics::VisualWorld;
use crate::engine::user_input::InputState;

/// Individual system trait that processes specific component types.
///
/// This trait lives in `ecs/system/mod.rs` and is used by `SystemWorld` and all systems.
pub trait System: std::fmt::Debug {
    fn tick(
        &mut self,
        world: &mut World,
        visuals: &mut VisualWorld,
        input: &InputState,
        dt_sec: f32,
    );
}

pub mod zone_observation_system;

mod projectile_motion;
pub(crate) mod box_sweep;
mod swept_zone_events;

pub mod udp_channel_system;
pub mod mediapipe_tracking_system;

pub use crate::engine::udp::UdpSystem;
