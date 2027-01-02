pub mod destroyable;
pub use destroyable::{Blast, CutGeometryComponent, DamageComponent, Dent, DestroyableComponent};
pub mod ambient_light;
pub mod ambient_occlusion;
pub mod amplitude;
pub mod animation;
pub mod asset_payload;
pub mod audio_band_pass_filter;
pub mod audio_buffer_size;
pub mod audio_clip;
pub mod audio_gain;
pub mod audio_high_pass_filter;
pub mod audio_input;
pub mod audio_limiter;
pub mod audio_low_pass_filter;
pub mod audio_mix;
pub mod audio_observer;
pub mod audio_oscillator;
pub mod audio_output;
pub mod audio_stream;
pub mod avatar_body_yaw;
pub mod avatar_control;
pub mod background;
pub mod background_color;
pub mod bloom;
pub mod blur_pass;
pub mod bone_rest_pose;
pub mod rigging;
pub use rigging::{ArmatureComponent, JointComponent};
pub mod bounds;
pub mod camera_2d;
pub mod camera_3d;
pub mod cube_camera;
pub mod camera_xr;
pub mod climbable;
pub mod lod;
pub mod view_follow;
pub mod clock;
pub mod pointer_lock;
pub mod color;
pub mod combine_mesh;
pub mod component_ref;
pub mod controller_xr;
pub mod data;
pub mod directional_light;
pub mod draggable;
pub mod editor;
pub mod editor_ui;
pub mod emissive;
pub mod emissive_pass;
pub mod fit_bounds;
pub mod gesture_coord_type;
pub mod gizmo;
pub mod gltf;
pub mod grabbable;
pub mod gravity;
pub mod grid;
pub mod group;
pub mod grid_binding;
pub mod hand_proxy;
pub mod hand_tracking;
pub mod haptic_actuator;
pub mod blastable;
pub mod pushable;
pub mod html_element;
pub mod http_client;
pub mod http_server;
pub mod humanoid_bone_map;
pub mod ik_chain;
pub mod implicit_surface;
pub mod input;
pub mod input_transform_mode;
pub mod input_xr;
pub mod input_xr_gamepad;
pub mod inspect_layout;
pub mod joint_retarget_basis;
pub mod keyframe;
pub mod layout;
pub mod layout_bounds;
pub mod layout_visual_placement;
pub mod light_quantization;
pub mod material;
pub mod mesh;
pub mod mirror;
pub mod morph_target;
pub mod mountable;
pub mod collision_context;
pub mod raycast_context;
pub mod path;
pub mod path_constraint;
pub mod integrity;
pub mod motion_blend;
pub mod multiplayer_session;
pub mod music_note;
pub mod normal_visualisation;
pub mod opacity;
pub mod option;
pub mod overlay;
pub mod pose_capture;
pub mod ragdoll;
pub mod render_graph;
pub mod replicated;
pub mod return_to_rest_when_still;
pub mod router;
pub mod scrolling;
pub mod secondary_motion;
pub mod selectable;
pub mod selection;
pub mod serialize;
pub mod signal_observer_router;
pub mod signal_route_upward;
pub mod stencil_clip;
pub mod style;
pub mod transmission;
pub mod transparent_cutout;
pub mod velocity;
pub mod volume_normalization;
pub mod voice_chat;
pub mod walking_ik;
pub mod xr;
pub mod xr_eye_tracking;
pub mod zone;

pub mod point_light;
pub mod pointer;
pub mod raycast;
pub mod raycastable;
pub mod raycastable_shape;
pub mod renderable;
pub mod renderer_settings;
pub mod renderer_stats;
pub mod rest_attachment;
pub mod rider;
pub mod room;
pub mod room_graph;
pub mod slider;
pub mod spot_light;
pub mod tube_light;
pub mod text;
pub mod text_input;
pub mod text_shadow;
pub mod texture;
pub mod texture_filtering;
pub mod toggle;
pub mod toon_outline;
pub mod transform;
pub mod transform_operator;
pub mod transition;
pub mod unlit;
pub mod uv;

pub use self::gltf::GLTFComponent;
pub use crate::engine::ecs::system::model::collision_types::CollisionShape;
pub use ambient_light::AmbientLightComponent;
pub use ambient_occlusion::{AmbientOcclusionComponent, AoStorage};
pub use amplitude::{AmplitudeComponent, AmplitudeSample, AmplitudeStatus};
pub use volume_normalization::{VolumeNormalizationComponent, VolumeNormalizationReason};

/// Current scalar diagnostics copied from a retained level provider.
///
/// This is deliberately a main-thread, read-only seam.  It does not drain an
/// audio handoff, access callback state, or imply a generic scalar graph.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LevelDiagnostics {
    pub rms: f32,
    pub gain_db: Option<f32>,
}

/// Read finite MMS-safe diagnostics from either supported level provider.
///
/// RMS is meaningful only for a current live sample.  A normalizer retains
/// its gain through a deliberate neutral/silence sample, so diagnostics can
/// continue to show its current controller decision between utterances.
pub(crate) fn read_level_diagnostics(
    world: &crate::engine::ecs::World,
    id: crate::engine::ecs::ComponentId,
) -> Option<LevelDiagnostics> {
    if let Some(amplitude) = world.get_component_by_id_as::<AmplitudeComponent>(id) {
        return Some(LevelDiagnostics {
            rms: retained_live_rms(amplitude.enabled, amplitude.generation, amplitude.retained),
            gain_db: None,
        });
    }
    world
        .get_component_by_id_as::<VolumeNormalizationComponent>(id)
        .map(|normalization| {
            let current_generation = normalization.retained.generation == normalization.generation;
            let gain_is_current = normalization.enabled
                && current_generation
                && matches!(
                    normalization.retained.status,
                    AmplitudeStatus::Live | AmplitudeStatus::Neutral
                )
                && normalization.current_gain_db.is_finite();
            LevelDiagnostics {
                rms: retained_live_rms(
                    normalization.enabled,
                    normalization.generation,
                    normalization.retained,
                ),
                gain_db: Some(
                    gain_is_current
                        .then_some(normalization.current_gain_db)
                        .unwrap_or(0.0),
                ),
            }
        })
}

fn retained_live_rms(enabled: bool, generation: u64, sample: AmplitudeSample) -> f32 {
    (enabled && sample.generation == generation && sample.is_live())
        .then_some(sample.rms)
        .unwrap_or(0.0)
}

/// Returns a current sample from either raw or normalized level provider.
/// This is the intentionally small shared seam used by AVC; consumers retain
/// their durable reference to the actual authored component.
pub(crate) fn retained_level_sample(
    world: &crate::engine::ecs::World,
    id: crate::engine::ecs::ComponentId,
) -> Option<AmplitudeSample> {
    if let Some(amplitude) = world.get_component_by_id_as::<AmplitudeComponent>(id) {
        return (amplitude.enabled
            && amplitude.retained.generation == amplitude.generation
            && amplitude.retained.is_live())
        .then_some(amplitude.retained);
    }
    world
        .get_component_by_id_as::<VolumeNormalizationComponent>(id)
        .filter(|normalization| {
            normalization.enabled
                && normalization.retained.generation == normalization.generation
                && normalization.retained.is_live()
        })
        .map(|normalization| normalization.retained)
}

pub(crate) fn is_level_provider(
    world: &crate::engine::ecs::World,
    id: crate::engine::ecs::ComponentId,
) -> bool {
    world
        .get_component_by_id_as::<AmplitudeComponent>(id)
        .is_some()
        || world
            .get_component_by_id_as::<VolumeNormalizationComponent>(id)
            .is_some()
}
pub use animation::AnimationComponent;
pub use animation::AnimationState;
pub use animation::AnimationStepDirection;
pub use material::ShadingModel;
pub use asset_payload::AssetPayloadComponent;
pub use audio_band_pass_filter::*;
pub use audio_buffer_size::AudioBufferSizeComponent;
pub use audio_clip::{AudioClipComponent, AudioClipLoadState, AudioTriggerMode};
pub use audio_gain::*;
pub use audio_high_pass_filter::*;
pub use audio_input::{AudioInputComponent, AudioInputDeviceSelector};
pub use audio_limiter::*;
pub use audio_low_pass_filter::*;
pub use audio_mix::AudioMixComponent;
pub use audio_observer::AudioObserverComponent;
pub use audio_oscillator::{AudioOscillator, AudioOscillatorComponent, OscillatorType};
pub use audio_output::AudioOutputComponent;
pub use audio_stream::{AudioStreamComponent, AudioStreamFeed};
pub use voice_chat::{VoiceChatComponent, VoiceGate, VoiceMode};
pub use avatar_body_yaw::AvatarBodyYawComponent;
pub use avatar_control::{
    ArmTwoBoneIkConfig, AvatarControlComponent, BodyPosture, CollisionDetail,
    HeadMotionGazePolicy,
};
pub use background::BackgroundComponent;
pub use background_color::BackgroundColorComponent;
pub use bloom::BloomComponent;
pub use blur_pass::BlurPassComponent;
pub use bone_rest_pose::BoneRestPoseComponent;
pub use bounds::BoundsComponent;
pub use camera_2d::Camera2DComponent;
pub use camera_3d::Camera3DComponent;
pub use cube_camera::CubeCameraComponent;
pub use camera_xr::{CameraXRComponent, XrLensType};
pub use clock::ClockComponent;
pub use pointer_lock::PointerLockComponent;
pub use walking_ik::WalkingIkComponent;
mod collidable;
pub use climbable::ClimbableComponent;
pub use lod::LodComponent;
pub use view_follow::ViewFollowComponent;
pub use collidable::{CollidableComponent, CollidableMode, CollidableRole, CollisionResponse};
pub use color::ColorComponent;
pub use combine_mesh::CombineMeshComponent;
pub use component_ref::{
    ComponentRef, QueryRootMode, ScopedQuery, parse_scoped_query, resolve_component_ref,
    resolve_scoped_query,
};
pub use controller_xr::{
    ControllerHand, ControllerPoseKind, ControllerPoseSource, ControllerXRComponent,
};
pub use data::{DataComponent, DataEntry, DataValue};
pub use directional_light::DirectionalLightComponent;
pub use draggable::{DraggableComponent, DraggablePlane, DraggableTarget};
pub use editor::EditorComponent;
pub use editor::EditorInteractionMode;
pub use editor::TransformGizmoCoordSpace;
pub use editor_ui::{
    EditorPanel, EditorUIComponent, EditorUIPanelConfig, EditorUIPanelSpec, SettingsPanelConfig,
};
pub use emissive::EmissiveComponent;
pub use emissive_pass::EmissivePassComponent;
pub use fit_bounds::{FitBoundsComponent, FitBoundsMode, FitBoundsTarget};
pub use gesture_coord_type::{GestureCoordType, GestureCoordTypeComponent};
pub use gizmo::{
    TransformGizmoAxis, TransformGizmoComponent, TransformGizmoControllerRotationState,
    TransformGizmoPlane, TransformGizmoRotateComponent, TransformGizmoScaleComponent,
    TransformGizmoTranslateComponent, TransformGizmoTranslatePlaneComponent,
};
pub use grabbable::GrabbableComponent;
pub use gravity::{GravityComponent, GravityMode};
pub use group::GroupComponent;
pub use grid::{GridComponent, GridVisualSpace};
pub use grid_binding::GridBindingComponent;
pub use hand_proxy::HandProxyComponent;
pub(crate) use hand_proxy::ProxyArm;
pub use hand_tracking::HandTrackingComponent;
pub use haptic_actuator::{HapticActuatorComponent, HapticDeviceSelector, HapticVibration};
pub use blastable::BlastableComponent;
pub use pushable::PushableComponent;
pub use html_element::{ElementType, HtmlElementComponent};
pub use http_client::HttpClientComponent;
pub use http_server::HttpServerComponent;
pub use humanoid_bone_map::{AuthoredSlot, HumanoidBoneMapComponent, HumanoidSlot};
pub use ik_chain::{IKChainComponent, IKSolver};
pub use implicit_surface::{ImplicitSphereComponent, ImplicitSurfaceComponent};
pub use input::InputComponent;
pub use input_transform_mode::{ForwardAxis, InputTransformModeComponent, RollAxis};
pub use input_xr::{HeadLock, InputXRComponent};
pub use input_xr_gamepad::{
    InputXRGamepadComponent, XrAxisControl, XrButtonControl, XrHandPreference, XrStickMode,
};
pub use inspect_layout::InspectLayoutComponent;
pub use joint_retarget_basis::JointRetargetBasisComponent;
pub use keyframe::KeyframeComponent;
pub use layout::LayoutComponent;
pub use layout_bounds::LayoutBoundsComponent;
pub use layout_visual_placement::LayoutVisualPlacementComponent;
pub use light_quantization::LightQuantizationComponent;
pub use mesh::MeshComponent;
pub use mirror::MirrorComponent;
pub use morph_target::{
    MorphFactorState, MorphTargetBindingComponent, MorphTargetInfo, MorphTargetKey,
    MorphTargetMapComponent,
};
pub use mountable::MountableComponent;
pub use collision_context::CollisionContextComponent;
pub use raycast_context::RaycastContextComponent;
pub use path::PathComponent;
pub use path_constraint::{PathCommand, PathConstraintComponent};
pub use integrity::IntegrityComponent;
pub use motion_blend::{
    MotionBlendComponent, MotionBlendState, MotionCorrection, MotionProbeComponent, MotionSpace,
};
pub use multiplayer_session::{
    MULTIPLAYER_DEFAULT_PORT, MultiplayerRole, MultiplayerSessionComponent,
};
pub(crate) use music_note::NotePitch;
pub use music_note::{MusicNote, MusicNoteComponent};
pub use normal_visualisation::NormalVisualisationComponent;
pub use opacity::OpacityComponent;
pub use option::OptionComponent;
pub use overlay::OverlayComponent;
pub use point_light::PointLightComponent;
pub use pointer::{PointerComponent, PointerGrabPose};
pub use pose_capture::*;
pub use raycast::{RayCastComponent, RayCastMode};
pub use raycastable::{
    DragContinuationPolicy, DragMappingPolicy, PointerEvents, RaycastableComponent,
};
pub use raycastable_shape::{RaycastableShapeComponent, RaycastableShapeType};
pub use render_graph::RenderGraphComponent;
pub use replicated::{ReplicatedComponent, ReplicatedPhysics, ReplicationScopeComponent};
pub use renderable::RenderableComponent;
pub use renderer_settings::RendererSettingsComponent;
pub use renderer_stats::RendererStatsComponent;
pub use rest_attachment::RestAttachmentComponent;
pub use ragdoll::RagdollComponent;
pub use return_to_rest_when_still::ReturnToRestWhenStillComponent;
pub use rider::{RiderComponent, SeatOffer};
pub use room::RoomComponent;
pub use room_graph::{RoomGraphComponent, RoomLinkSpec};
pub use router::RouterComponent;
pub use scrolling::ScrollingComponent;
pub use secondary_motion::{
    SecondaryMotionComponent, SpringBoneComponent, SpringColliderComponent,
    SpringCollidersComponent, SpringJointComponent, export_secondary_motion_sidecar,
};
pub use selectable::SelectableComponent;
pub use selection::{SelectionComponent, SelectionEntry, SelectionMode};
pub use serialize::SerializeComponent;
pub use signal_observer_router::SignalObserverRouterComponent;
pub use signal_route_upward::SignalRouteUpwardComponent;
pub use slider::SliderComponent;
pub use spot_light::SpotLightComponent;
pub use tube_light::TubeLightComponent;
pub use stencil_clip::StencilClipComponent;
pub use style::{
    AlignItems, BoxSizing, Display, EdgeInsets, FlexDirection, FlexWrap, JustifyContent, Overflow,
    Position, SizeDimension, StyleComponent, StylePatch, TextAlign, WordWrapMode,
};
pub use text::TextComponent;
pub use text_input::{TextInputComponent, TextInputGlyphHitComponent};
pub use text_shadow::TextShadowComponent;
pub use texture::{CatEngineTextureFormat, TextureComponent};
pub use texture_filtering::TextureFilteringComponent;
pub use toggle::ToggleComponent;
pub use toon_outline::{ToonOutlineComponent, ToonOutlineMatchRule, ToonOutlineOverride};
pub use transform::TransformComponent;
pub use transform_operator::{
    TransformCameraSpecificMode, TransformChannel, TransformForkTrsSettings,
    TransformFitSettings, TransformOperatorComponent, TransformOperatorKind, TransformQuatOp,
    TransformVec3Op,
};
pub use transition::{TransitionComponent, TransitionEasing, TransitionReplacePolicy};
pub use transmission::{
    RefractionComponent, RoughTransmissionComponent, TransmissionOptions, TransmissiveModel,
    resolve_immediate_transmissive_model, resolve_transmissive_model,
};
pub use transparent_cutout::TransparentCutoutComponent;
pub use unlit::UnlitComponent;
pub use uv::UVComponent;
pub use velocity::VelocityComponent;
pub use xr::XrComponent;
pub use xr_eye_tracking::{
    EyeRotationLimits, EyeTrackingSource, HTCEyeTrackingComponent, HeadRotationCompensation,
    MediaPipeEyeTrackingComponent, OpenXREyeTrackingComponent, VRChatOSCEyeTrackingComponent,
    XREyeTrackingComponent, XREyeTrackingHtcComponent, combined_eye_rotation_limits,
};
pub use zone::ZoneComponent;
pub type XRHandComponent = ControllerXRComponent;

/// For now, our "LightComponent" is a point light.
pub type LightComponent = point_light::PointLightComponent;

/// World-owned record for a component payload plus its topology.
///
/// This is the building block of the component-centric ECS: a single flat store of records
/// in `World`, each record carrying its own parent/children handles.

pub struct ComponentNode {
    pub guid: uuid::Uuid,
    /// Engine-side type identifier from `Component::name()` (e.g. `"transform"`, `"text"`).
    /// Set at construction, never changes.
    pub component_type: String,
    /// User-assigned label for this node (e.g. `name = "catgirl"` in MMS).
    /// Defaults to empty. Used for `#label` query selectors.
    pub name: String,
    /// CSS-style class membership (e.g. `class = "avatar"` in MMS).
    /// Used for `.class` query selectors.
    pub classes: Vec<String>,
    pub component: Box<dyn Component>,
    /// Structural links are mutated only through World's topology API.
    pub(super) parent: Option<crate::engine::ecs::ComponentId>,
    /// Changed by World whenever the incoming structural attachment changes.
    pub(super) attachment_revision: u64,
    /// True exactly when World stores additional incoming edges in its sidecar.
    /// Ordinary topology operations use this to skip sidecar lookups.
    pub(super) has_additional_parents: bool,
    pub(super) children: Vec<crate::engine::ecs::ComponentId>,
    pub initialized: bool,
}

impl ComponentNode {
    pub fn new(component: Box<dyn Component>) -> Self {
        let component_type = component.name().to_string();
        Self {
            guid: uuid::Uuid::new_v4(),
            component_type,
            name: String::new(),
            classes: Vec::new(),
            component,
            parent: None,
            attachment_revision: 0,
            has_additional_parents: false,
            children: Vec::new(),
            initialized: false,
        }
    }

    /// Create a node with a user-assigned label (`name`).
    /// `component_type` is still derived from `component.name()`.
    pub fn new_named(name: impl Into<String>, component: Box<dyn Component>) -> Self {
        let component_type = component.name().to_string();
        Self {
            guid: uuid::Uuid::new_v4(),
            component_type,
            name: name.into(),
            classes: Vec::new(),
            component,
            parent: None,
            attachment_revision: 0,
            has_additional_parents: false,
            children: Vec::new(),
            initialized: false,
        }
    }

    pub fn new_with_guid_named(
        guid: uuid::Uuid,
        name: impl Into<String>,
        component: Box<dyn Component>,
    ) -> Self {
        let component_type = component.name().to_string();
        Self {
            guid,
            component_type,
            name: name.into(),
            classes: Vec::new(),
            component,
            parent: None,
            attachment_revision: 0,
            has_additional_parents: false,
            children: Vec::new(),
            initialized: false,
        }
    }
}

/// Component interface.
/// `init` runs when the component is registered
pub trait Component: std::any::Any {
    fn as_any(&self) -> &dyn std::any::Any;
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any;

    /// Short debug/type name for this component kind (e.g. "transform", "camera").
    fn name(&self) -> &'static str;

    fn set_id(&mut self, _component: crate::engine::ecs::ComponentId) {}

    /// Called when component is added to the World
    fn init(
        &mut self,
        _emit: &mut dyn crate::engine::ecs::SignalEmitter,
        _component: crate::engine::ecs::ComponentId,
    ) {
    }

    /// Called when component is removed from the World.
    fn cleanup(
        &mut self,
        _emit: &mut dyn crate::engine::ecs::SignalEmitter,
        _component: crate::engine::ecs::ComponentId,
    ) {
    }

    /// Encode component data to a HashMap for serialization.
    ///
    /// Components should serialize their data fields (not runtime handles).
    fn encode(&self) -> std::collections::HashMap<String, serde_json::Value> {
        std::collections::HashMap::new()
    }

    /// Decode component data from a HashMap after deserialization.
    ///
    /// Components should restore their data fields from the map.
    fn decode(
        &mut self,
        _data: &std::collections::HashMap<String, serde_json::Value>,
    ) -> Result<(), String> {
        Ok(())
    }

    /// Encode this component as an MMS Component Expression AST node.
    ///
    /// The returned `ComponentExpression` should round-trip through the
    /// MMS pipeline: `unparse → parse → eval_ce → spawn_tree` reconstructs
    /// an equivalent component. Default impl emits a bare CE with no
    /// constructors/body, using `name()` (snake_case) as the type — this
    /// works for "tag" components with no state but most overrides will
    /// want to emit proper builder calls for their fields.
    fn to_mms_ast(
        &self,
        _world: &crate::engine::ecs::World,
    ) -> crate::scripting::ast::ComponentExpression {
        crate::scripting::ast::ComponentExpression {
            component_type: crate::scripting::ast::Ident(self.name().to_string()),
            constructors: Vec::new(),
            body: crate::scripting::ast::BlockStatement::new(Vec::new()),
        }
    }
}

// ---------------------------------------------------------------------------
// Helpers for component `to_mms_ast` implementations.
// Imported by each component file: `use super::ce_helpers::*;` (or fully qualified).
// ---------------------------------------------------------------------------

pub mod ce_helpers {
    use crate::scripting::ast::{
        BlockStatement, ComponentExpression, ConstructorCall, Expression, Ident, UnaryOpKind,
    };

    /// Empty CE: `Name {}` (no constructors, empty body).
    pub fn ce(type_name: &str) -> ComponentExpression {
        ComponentExpression {
            component_type: Ident(type_name.to_string()),
            constructors: Vec::new(),
            body: BlockStatement::new(Vec::new()),
        }
    }

    /// CE with a single primary constructor: `Name.method(args)`.
    pub fn ce_call(type_name: &str, method: &str, args: Vec<Expression>) -> ComponentExpression {
        ComponentExpression {
            component_type: Ident(type_name.to_string()),
            constructors: vec![ConstructorCall {
                method: Ident(method.to_string()),
                args,
            }],
            body: BlockStatement::new(Vec::new()),
        }
    }

    pub trait CeBuilder {
        fn with_call(self, method: &str, args: Vec<Expression>) -> Self;
    }

    impl CeBuilder for ComponentExpression {
        fn with_call(mut self, method: &str, args: Vec<Expression>) -> Self {
            self.constructors.push(ConstructorCall {
                method: Ident(method.to_string()),
                args,
            });
            self
        }
    }

    pub fn num(n: f64) -> Expression {
        if n < 0.0 {
            Expression::UnaryOp {
                op: UnaryOpKind::Neg,
                operand: Box::new(Expression::Number(-n)),
            }
        } else {
            Expression::Number(n)
        }
    }

    pub fn nums<I: IntoIterator<Item = f64>>(values: I) -> Vec<Expression> {
        values.into_iter().map(num).collect()
    }

    pub fn s(text: &str) -> Expression {
        Expression::String(text.to_string())
    }

    pub fn b(value: bool) -> Expression {
        Expression::Bool(value)
    }

    pub fn ident(name: &str) -> Expression {
        Expression::Identifier(Ident(name.to_string()))
    }

    pub fn array(items: Vec<Expression>) -> Expression {
        Expression::Array(items)
    }

    pub fn ls<I: IntoIterator<Item = S>, S: AsRef<str>>(values: I) -> Expression {
        Expression::Array(values.into_iter().map(|v| s(v.as_ref())).collect())
    }
}

pub mod spring;
pub use spring::SpringComponent;

pub mod rocket_motion;
pub use rocket_motion::{AccelerationComponent, ProjectileImpactComponent};

pub mod udp_channel;
pub use udp_channel::{UdpSocketComponent, UdpChannelComponent, UdpBinding};

pub mod pose_input;
pub use pose_input::PoseInputComponent;

pub mod mediapipe_tracking;
pub use mediapipe_tracking::MediaPipeTrackingComponent;

pub mod path_graph;
pub use path_graph::PathGraphComponent;

pub mod actor;
pub use actor::{ActorComponent, ActorKind, ActorRole, AgentBrain};
