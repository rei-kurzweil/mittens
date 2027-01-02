#[path = "registries/eye_tracking_registry.rs"]
mod eye_tracking_registry;
#[path = "registries/pointer_registry.rs"]
mod pointer_registry;
#[path = "registries/renderable_registry.rs"]
mod renderable_registry;
#[path = "registries/spring_registry.rs"]
mod spring_registry;
use crate::engine::ecs::SignalEmitter;
use meow_meow_script as mms;
use crate::engine::ecs::component::AmbientOcclusionComponent;
use crate::engine::ecs::component::AssetPayloadComponent;
use crate::engine::ecs::component::TransformCameraSpecificMode;
use crate::engine::ecs::component::style::VerticalAlign;
/// Component registry: maps MMS type names to engine component constructors.
///
/// This is the bridge between a `MaterializedCE` (fully-evaluated on the MMS thread)
/// and live engine components (created on the main thread).
///
/// `spawn_tree` is the only public entry point. It creates the component from the
/// ctor info, applies builder calls, named assignments, and positionals, then
/// recurses into children.
use crate::engine::ecs::component::{
    AlignItems, AmbientLightComponent, AmplitudeComponent, AnimationComponent, AnimationState,
    ArmTwoBoneIkConfig, AudioBandPassFilterComponent, AudioClipComponent,
    AudioGainComponent, AudioInputComponent, AudioLimiterComponent, AudioOscillator,
    AudioObserverComponent, AudioOscillatorComponent, AudioOutputComponent, AudioStreamComponent,
    AudioTriggerMode, AvatarBodyYawComponent, VoiceChatComponent, VoiceMode,
    AvatarControlComponent, BackgroundColorComponent, BackgroundComponent, BloomComponent,
    BlurPassComponent, BoundsComponent, BoxSizing, Camera2DComponent, Camera3DComponent,
    CameraXRComponent, ClockComponent, CollidableComponent, ColorComponent, CombineMeshComponent,
    ControllerHand, ControllerPoseKind, DataComponent, DataValue, DirectionalLightComponent,
    Display, DragContinuationPolicy, DragMappingPolicy, DraggableComponent, DraggablePlane,
    EdgeInsets, EditorComponent, EditorInteractionMode, EditorPanel, EditorUIComponent,
    EditorUIPanelConfig, EditorUIPanelSpec, ElementType, EmissiveComponent, EmissivePassComponent,
    EyeTrackingSource, FitBoundsComponent, FitBoundsMode, FitBoundsTarget, FlexDirection, FlexWrap,
    GLTFComponent, GestureCoordTypeComponent, GrabbableComponent, GravityComponent,
    GridBindingComponent, GridComponent, GridVisualSpace, HTCEyeTrackingComponent,
    HandTrackingComponent, HtmlElementComponent, HttpClientComponent, HttpServerComponent,
    HumanoidBoneMapComponent, IKChainComponent, IKSolver, ImplicitSphereComponent,
    ImplicitSurfaceComponent, InputComponent, InputTransformModeComponent, InputXRComponent,
    InputXRGamepadComponent, InspectLayoutComponent, JointRetargetBasisComponent, JustifyContent,
    KeyframeComponent, LayoutBoundsComponent, LayoutComponent, LightQuantizationComponent,
    MediaPipeEyeTrackingComponent, MeshComponent, MirrorComponent, MorphTargetMapComponent,
    MountableComponent, MusicNote, MusicNoteComponent, NormalVisualisationComponent,
    OpacityComponent, OptionComponent, OscillatorType, Overflow, OverlayComponent,
    PointLightComponent, PointerComponent, PointerEvents, PoseCaptureComponent,
    PoseCaptureLibraryComponent, PoseCapturePoseComponent, Position, RayCastComponent,
    RaycastableComponent, RaycastableShapeComponent, RaycastableShapeType, RefractionComponent,
    RenderGraphComponent, RenderableComponent, RendererSettingsComponent, RendererStatsComponent,
    RestAttachmentComponent, ReturnToRestWhenStillComponent, RiderComponent,
    RoughTransmissionComponent, RouterComponent, ScrollingComponent, SecondaryMotionComponent,
    GroupComponent, SelectableComponent, SelectionComponent, SerializeComponent, SettingsPanelConfig,
    SignalObserverRouterComponent, SignalRouteUpwardComponent, SizeDimension, SliderComponent,
    SpotLightComponent, TubeLightComponent, SpringBoneComponent, SpringColliderComponent, SpringCollidersComponent,
    SpringJointComponent, StencilClipComponent, StyleComponent, TextAlign, TextComponent,
    TextInputComponent, TextShadowComponent, TextureComponent, TextureFilteringComponent,
    ToggleComponent, ToonOutlineComponent, ToonOutlineOverride, TransformComponent,
    TransformGizmoAxis, TransformGizmoComponent, TransformGizmoCoordSpace, TransformGizmoPlane,
    TransformGizmoRotateComponent, TransformGizmoScaleComponent, TransformGizmoTranslateComponent,
    TransformGizmoTranslatePlaneComponent, TransformOperatorComponent, TransitionComponent,
    TransitionEasing, TransitionReplacePolicy, TransparentCutoutComponent, UVComponent,
    UnlitComponent, VRChatOSCEyeTrackingComponent, VelocityComponent, VolumeNormalizationComponent,
    WordWrapMode, XREyeTrackingComponent, XREyeTrackingHtcComponent, XRHandComponent, XrComponent,
    ZoneComponent,
};
use crate::engine::ecs::{ComponentId, World};
use crate::engine::graphics::CameraTarget;
use crate::engine::graphics::bounds::Aabb;
use crate::engine::graphics::render_assets::RenderAssets;
use crate::scripting::ast::{
    BlockStatement, ComponentExpression, Expression, Ident, Statement, UnaryOpKind,
};
use crate::scripting::host::MittensHost;
use crate::scripting::object::Value;
use crate::scripting::component_shortforms::expand_component_shortform;
use std::cell::RefCell;
#[path = "registries/editor_ui_registry.rs"]
mod editor_ui_registry;
#[path = "registries/geometry_registry.rs"]
mod geometry_registry;
#[path = "registries/ground_spring_registry.rs"]
pub(super) mod ground_spring_registry;
#[path = "registries/gravity_registry.rs"]
pub(super) mod gravity_registry;
#[path = "registries/raycastable_registry.rs"]
pub(super) mod raycastable_registry;
#[path = "registries/multiplayer_registry.rs"]
pub(super) mod multiplayer_registry;
#[path = "registries/motion_blend_registry.rs"]
pub(super) mod motion_blend_registry;
#[path = "registries/replicated_registry.rs"]
pub(super) mod replicated_registry;
#[path = "registries/mediapipe_tracking_registry.rs"]
pub(super) mod mediapipe_tracking_registry;
#[path = "registries/actor_registry.rs"]
pub(super) mod actor_registry;
#[path = "registries/xr_gamepad_registry.rs"]
mod xr_gamepad_registry;
#[path = "registries/room_registry.rs"]
mod room_registry;
#[path = "registries/path_registry.rs"]
mod path_registry;
#[path = "registries/path_constraint_registry.rs"]
mod path_constraint_registry;
use editor_ui_registry::parse_editor_ui_panel_specs;
#[path = "registries/interaction_registry.rs"]
mod interaction_registry;
#[path = "registries/renderer_settings_legacy.rs"]
mod renderer_settings_legacy;
#[path = "registries/walking_ik_registry.rs"]
mod walking_ik_registry;

thread_local! {
    static LIVE_RENDER_ASSETS: RefCell<Option<*mut RenderAssets>> = const { RefCell::new(None) };
}

pub fn with_live_render_assets<R>(render_assets: &mut RenderAssets, f: impl FnOnce() -> R) -> R {
    LIVE_RENDER_ASSETS.with(|slot| {
        let prev = slot.replace(Some(render_assets as *mut RenderAssets));
        let result = f();
        let _ = slot.replace(prev);
        result
    })
}

pub const SUPPORTED_COMPONENT_NAMES: &[&str] = &[
    "MaterialBase",
    "MaterialDefinition",
    "Material",
    "AmbientLight",
    "AmbientOcclusion",
    "Amplitude",
    "VolumeNormalization",
    "VoiceChat",
    "ToonOutline",
    "Animation",
    "AssetPayload",
    "AudioBandPassFilter",
    "AudioClip",
    "AudioGain",
    "AudioInput",
    "AudioLimiter",
    "AudioObserver",
    "AudioOscillator",
    "AudioOutput",
    "AudioStream",
    "AvatarBodyYaw",
    "AvatarControl",
    "WalkingIK",
    "Background",
    "BackgroundColor",
    "Bloom",
    "BlurPass",
    "Bounds",
    "Camera2D",
    "Camera3D",
    "CameraXR",
    "CubeCamera",
    "Clock",
    "Collidable",
    "Color",
    "Data",
    "DirectionalLight",
    "Climbable",
    "LOD",
    "ViewFollow",
    "Draggable",
    "Editor",
    "EditorUI",
    "Emissive",
    "EmissivePass",
    "FitBounds",
    "GLTF",
    "GestureCoordType",
    "Gravity",
    "PointerLock",
    "Acceleration",
    "ProjectileImpact",
    "Spring",
    "Grabbable",
    "HapticActuator",
    "Grid",
    "Group",
    "GridBinding",
    "HtmlElement",
    "HttpClient",
    "HttpServer",
    "PoseInput",
    "MediaPipeTracking",
    "UdpSocket",
    "UdpPublication",
    "UdpSubscription",
    "MultiplayerSession",
    "MotionBlend",
    "MotionProbe",
    "Replicated",
    "ReplicationScope",
    "PathGraph",
    "Actor",
    "Player",
    "Agent",
    "XREyeTracking",
    "Zone",
    "XREyeTrackingHTC",
    "VRChatOSCEyeTracking",
    "HTCEyeTracking",
    "MediaPipeEyeTracking",
    "HumanoidBoneMap",
    "HandProxy",
    "HandTracking",
    "MorphTargetMap",
    "IKChain",
    "ImplicitSphere",
    "ImplicitSurface",
    "Destroyable",
    "Damage",
    "Blastable",
    "Pushable",
    "Input",
    "InputTransformMode",
    "InputXR",
    "InputXRGamepad",
    "Velocity",
    "JointRetargetBasis",
    "InspectLayout",
    "Keyframe",
    "CombineMesh",
    "LayoutBounds",
    "LayoutRoot",
    "LightQuantization",
    "Mesh",
    "Mirror",
    "Ragdoll",
    "Mountable",
    "Room",
    "RoomGraph",
    "CollisionContext",
    "RaycastContext",
    "Path",
    "PathConstraint",
    "Integrity",
    "MusicNote",
    "NormalVis",
    "ObserverRouter",
    "Opacity",
    "Option",
    "Overlay",
    "PointLight",
    "Pointer",
    "RestAttachment",
    "Rider",
    "PoseCapture",
    "PoseCaptureLibrary",
    "PoseCapturePose",
    "Raycast",
    "Raycastable",
    "RaycastableShape",
    "Refraction",
    "RenderGraph",
    "Renderable",
    "RendererSettings",
    "RendererStats",
    "RoughTransmission",
    "Router",
    "Scrolling",
    "SecondaryMotion",
    "ReturnToRestWhenStill",
    "Selectable",
    "Selection",
    "Serialize",
    "SignalRouteUpward",
    "Slider",
    "SpotLight",
    "SpringBone",
    "SpringCollider",
    "SpringColliders",
    "SpringJoint",
    "StencilClip",
    "Style",
    "Text",
    "TextInput",
    "Toggle",
    "TextShadow",
    "Texture",
    "TextureFiltering",
    "Unlit",
    "Transform",
    "TransformOperator",
    "TransformGizmo",
    "TransformGizmoRotate",
    "TransformGizmoScale",
    "TransformGizmoTranslate",
    "TransformGizmoTranslatePlane",
    "Transition",
    "TransparentCutout",
    "TubeLight",
    "UV",
    "XR",
    "XRHand",
];

fn with_render_assets_mut<R>(
    f: impl FnOnce(&mut RenderAssets) -> Result<R, String>,
) -> Result<R, String> {
    LIVE_RENDER_ASSETS.with(|slot| {
        let ptr = (*slot.borrow()).ok_or_else(|| {
            "procedural Renderable constructors require live RenderAssets".to_string()
        })?;
        // SAFETY: callers install the pointer for the duration of spawn/materialization on the
        // main thread, and no nested aliasing mutable access to the same RenderAssets occurs.
        unsafe { f(&mut *ptr) }
    })
}

// ---------------------------------------------------------------------------
// Public entry point
// ---------------------------------------------------------------------------

/// Spawn the component tree `ce`, attach it to `parent` (if any), and
/// initialise it when `parent` is absent or already initialised. Returns the
/// root `ComponentId`.
pub fn spawn_tree(
    ce: &mms::MaterializedCE,
    parent: Option<ComponentId>,
    world: &mut World,
    emit: &mut dyn SignalEmitter,
) -> Result<ComponentId, String> {
    reject_animation_or_keyframe_tree(ce)?;
    let id = build_tree(ce, parent, world)?;
    let parent_initialised = parent.map(|p| world.is_initialized(p)).unwrap_or(false);
    if parent.is_none() || parent_initialised {
        world.init_component_tree(id, emit);
    }
    Ok(id)
}

/// Like `spawn_tree`, but does **not** attach to a parent and does **not**
/// run `init_component_tree`. The resulting subtree exists in the `World`'s
/// component slotmap as a detached, uninitialised tree, addressable by the
/// returned `ComponentId`.
///
/// Used for `let x = CE`, so a script holds a live `ComponentId` before the
/// tree joins the world graph. A later attach (or a `CeChild::Attach` inside
/// another tree) places it and runs init.
pub fn spawn_tree_uninitialized(
    ce: &mms::MaterializedCE,
    world: &mut World,
    _emit: &mut dyn SignalEmitter,
) -> Result<ComponentId, String> {
    reject_animation_or_keyframe_tree(ce)?;
    build_tree(ce, None, world)
}

/// Create `ce`'s component, apply its calls, properties and positionals,
/// attach it to `parent`, then build its children below it. Nothing is
/// initialised.
fn build_tree(
    ce: &mms::MaterializedCE,
    parent: Option<ComponentId>,
    world: &mut World,
) -> Result<ComponentId, String> {
    let type_name = resolve_type_name(&ce.component_type);
    let ctor_args = engine_values(&ce.constructor.arguments)?;
    let id = create_component(world, &type_name, ce.constructor.name.as_deref(), &ctor_args)?;

    // Extra ctor calls + body builder calls (already evaluated).
    for call in &ce.initializer_calls {
        apply_call(world, id, &call.name, &engine_values(&call.arguments)?)?;
    }
    for property in &ce.properties {
        apply_node_property(world, id, &property.name, &engine_value(&property.value)?)?;
    }

    validate_operator_configuration(world, id)?;
    // Positional content (strings etc).
    for value in &ce.positionals {
        apply_positional(world, id, &engine_value(value)?)?;
    }

    // Attach to parent before recursing into children.
    if let Some(p) = parent {
        if let Err(e) = world.add_child(p, id) {
            return Err(format!("attach failed: {e}"));
        }
    }

    // Spawn-children create fresh subtrees; Attach-children splice an
    // already-registered (detached, uninitialised) subtree into place.
    for child in &ce.children {
        match child {
            mms::CeChild::Spawn(child_ce) => {
                build_tree(child_ce, Some(id), world)?;
            }
            mms::CeChild::Attach(handle) => {
                let existing_id = MittensHost::component_id(*handle);
                if let Err(e) = world.add_child(id, existing_id) {
                    return Err(format!(
                        "attach existing child {:?} failed: {e}",
                        existing_id
                    ));
                }
            }
        }
    }

    Ok(id)
}

/// Named property assignments: node-level fields first, then the component.
fn apply_node_property(
    world: &mut World,
    id: ComponentId,
    prop: &str,
    val: &Value,
) -> Result<(), String> {
    match prop {
        "name" | "id" => {
            if let Some(node) = world.get_component_record_mut(id) {
                node.name = val_as_str(val).unwrap_or("").to_string();
            }
        }
        "guid" => apply_guid_named_prop(world, id, val)?,
        "class" => {
            if let Some(node) = world.get_component_record_mut(id) {
                match val {
                    Value::String(s) => {
                        node.classes = s.split_whitespace().map(str::to_string).collect();
                    }
                    Value::Array(arr) => {
                        node.classes = arr
                            .iter()
                            .filter_map(|v| {
                                if let Value::String(s) = v {
                                    Some(s.clone())
                                } else {
                                    None
                                }
                            })
                            .collect();
                    }
                    _ => {}
                }
            }
        }
        _ => apply_named_assignment(world, id, prop, val)?,
    }
    Ok(())
}

fn engine_value(value: &mms::Value) -> Result<Value, String> {
    crate::scripting::host::engine_value(value)
}

fn engine_values(values: &[mms::Value]) -> Result<Vec<Value>, String> {
    values.iter().map(engine_value).collect()
}

// ---------------------------------------------------------------------------
// Type name resolution
// ---------------------------------------------------------------------------

/// Resolve a raw type identifier to the canonical PascalCase name used by
/// `create_component`.
///
/// Accepts these forms:
/// - Shortform: `"T"` -> `"Transform"` (from `COMPONENT_SHORTFORMS`).
/// - PascalCase: `"Transform"` -> `"Transform"` (already canonical).
/// - snake_case: `"transform"` -> `"Transform"` (from `Component::name()`).
/// - Loose case-insensitive match against canonical names: handles acronyms
///   that don't survive a mechanical snake_to_pascal (`"camera3d"` ->
///   `"Camera3D"`, `"gltf"` -> `"GLTF"`).
fn resolve_type_name(raw: &str) -> String {
    if let Some(full) = expand_component_shortform(raw) {
        return full.to_string();
    }
    if raw
        .chars()
        .next()
        .map(|c| c.is_uppercase())
        .unwrap_or(false)
    {
        return raw.to_string();
    }
    let stripped: String = raw.chars().filter(|c| *c != '_').collect();
    let lowered = stripped.to_lowercase();
    for (_, full) in crate::scripting::component_shortforms::COMPONENT_SHORTFORMS {
        if full.to_lowercase() == lowered {
            return full.to_string();
        }
    }
    snake_to_pascal(raw)
}

fn reject_animation_or_keyframe_tree(ce: &mms::MaterializedCE) -> Result<(), String> {
    let component = resolve_type_name(&ce.component_type);
    if matches!(component.as_str(), "Animation" | "Keyframe")
        || ce.deferred_block.is_some()
        || ce.deferred_callback.is_some()
    {
        return Err(format!(
            "{component} needs the configured RuntimeSpec construction path; the component registry does not run executable animation"
        ));
    }
    for child in &ce.children {
        if let mms::CeChild::Spawn(child) = child {
            reject_animation_or_keyframe_tree(child)?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Subtree → AST encoding (the reverse direction of `spawn_tree`)
// ---------------------------------------------------------------------------

/// Walk a live component subtree and emit a `ComponentExpression` AST node
/// (root + nested children in the body). Each component contributes its own
/// `to_mms_ast()` for its header; children are appended as
/// `Statement::Expression(Expression::Component(...))` in the body.
///
/// Used by:
/// - `attach_clone` intent: subtree → CE → MaterializedCE → spawn_tree (clone).
/// - REPL `dump` and scene save: subtree → CE → unparser → text.
pub fn subtree_to_ce_ast(world: &World, root: ComponentId) -> Result<ComponentExpression, String> {
    subtree_to_ce_ast_limited(world, root, usize::MAX)
}

pub fn filtered_world_to_ce_ast(world: &World) -> Result<Vec<ComponentExpression>, String> {
    let roots: Vec<ComponentId> = world
        .all_components()
        .filter(|&cid| world.parents_of(cid).next().is_none())
        .collect();
    filtered_roots_to_ce_ast(world, &roots)
}

pub fn filtered_world_root_ids(world: &World) -> Vec<ComponentId> {
    let roots: Vec<ComponentId> = world
        .all_components()
        .filter(|&cid| world.parents_of(cid).next().is_none())
        .collect();
    filtered_root_ids_for_roots(world, &roots)
}

pub fn filtered_roots_to_ce_ast(
    world: &World,
    roots: &[ComponentId],
) -> Result<Vec<ComponentExpression>, String> {
    let mut referenced_guids: std::collections::HashSet<uuid::Uuid> =
        std::collections::HashSet::new();
    for &root in roots {
        collect_referenced_guids_filtered(world, root, &mut referenced_guids);
    }

    let mut out = Vec::new();
    for &root in roots {
        ensure_subtree_has_no_opaque_keyframe_callback(world, root)?;
        out.extend(filtered_ce_ast_inner(world, root, &referenced_guids)?);
    }
    Ok(out)
}

pub fn filtered_root_ids_for_roots(world: &World, roots: &[ComponentId]) -> Vec<ComponentId> {
    let mut out = Vec::new();
    for &root in roots {
        collect_filtered_root_ids(world, root, &mut out);
    }
    out
}

fn immediate_child_serialize_override(world: &World, node: ComponentId) -> Option<bool> {
    world.children_of(node).iter().find_map(|&child| {
        world
            .get_component_by_id_as::<SerializeComponent>(child)
            .map(|serialize| serialize.enabled)
    })
}

fn nearest_serialize_override(world: &World, node: ComponentId) -> Option<bool> {
    let mut current = Some(node);
    while let Some(component_id) = current {
        if let Some(enabled) = immediate_child_serialize_override(world, component_id) {
            return Some(enabled);
        }
        current = world.parent_of(component_id);
    }
    None
}

fn filtered_save_visibility(world: &World, node: ComponentId) -> bool {
    nearest_serialize_override(world, node).unwrap_or(true)
}

fn collect_filtered_root_ids(world: &World, node: ComponentId, out: &mut Vec<ComponentId>) {
    let visible = filtered_save_visibility(world, node);
    if visible {
        out.push(node);
        return;
    }

    let children: Vec<ComponentId> = world.children_of(node).to_vec();
    for child in children {
        collect_filtered_root_ids(world, child, out);
    }
}

/// The components a Room or RoomGraph refers to (regions, `with` rooms,
/// linked rooms and link parts), so a saved subtree keeps them.
fn collect_room_guids(
    world: &World,
    node: ComponentId,
    out: &mut std::collections::HashSet<uuid::Uuid>,
) {
    use crate::engine::ecs::component::{ComponentRef, RoomComponent, RoomGraphComponent};
    let mut add = |source: &ComponentRef| {
        if let ComponentRef::Guid(guid) = source {
            out.insert(*guid);
        }
    };
    if let Some(room) = world.get_component_by_id_as::<RoomComponent>(node) {
        room.regions.iter().chain(room.with.iter()).for_each(&mut add);
    }
    if let Some(graph) = world.get_component_by_id_as::<RoomGraphComponent>(node) {
        for link in &graph.links {
            add(&link.a);
            add(&link.b);
            if let Some(part) = &link.part {
                add(part);
            }
        }
    }
}

fn collect_referenced_guids_filtered(
    world: &World,
    node: ComponentId,
    out: &mut std::collections::HashSet<uuid::Uuid>,
) {
    use crate::engine::ecs::component::{
        CollidableComponent, ComponentRef, GridBindingComponent, IKChainComponent,
        MountableComponent, RiderComponent, SliderComponent, TransformOperatorComponent,
        ZoneComponent,
    };

    let visible = filtered_save_visibility(world, node);
    if visible {
        collect_translation_sample_guids(world, node, out);
        if let Some(ik) = world.get_component_by_id_as::<IKChainComponent>(node) {
            for src in [&ik.target_source, &ik.end_effector_source]
                .iter()
                .copied()
                .flatten()
            {
                if let ComponentRef::Guid(u) = src {
                    out.insert(*u);
                }
            }
        }
        if let Some(tp) = world
            .get_component_by_id_as::<TransformOperatorComponent>(node)
            .and_then(|operator| operator.parent_settings())
        {
            for src in [&tp.target_source, &tp.root_source]
                .iter()
                .copied()
                .flatten()
            {
                if let ComponentRef::Guid(u) = src {
                    out.insert(*u);
                }
            }
        }
        if let Some(operator) = world
            .get_component_by_id_as::<TransformOperatorComponent>(node)
            .and_then(|operator| operator.inverse_local_settings())
            && let ComponentRef::Guid(guid) = &operator.source
        {
            out.insert(*guid);
        }
        if let Some(binding) = world.get_component_by_id_as::<GridBindingComponent>(node)
            && let ComponentRef::Guid(guid) = &binding.grid
        {
            out.insert(*guid);
        }
        if let Some(zone) = world.get_component_by_id_as::<ZoneComponent>(node)
            && let Some(ComponentRef::Guid(guid)) = &zone.frame_source
        {
            out.insert(*guid);
        }
        if let Some(collidable) = world.get_component_by_id_as::<CollidableComponent>(node) {
            for source in [
                &collidable.movement_target_source,
                &collidable.velocity_source,
            ]
            .into_iter()
            .flatten()
            {
                if let ComponentRef::Guid(guid) = source {
                    out.insert(*guid);
                }
            }
        }
        if let Some(rider) = world.get_component_by_id_as::<RiderComponent>(node) {
            for source in [
                rider.anchor.as_ref(),
                rider.movement_root.as_ref(),
                rider.input.as_ref(),
            ]
            .into_iter()
            .flatten()
            {
                if let ComponentRef::Guid(guid) = source {
                    out.insert(*guid);
                }
            }
        }
        collect_room_guids(world, node, out);
        if let Some(mountable) = world.get_component_by_id_as::<MountableComponent>(node) {
            for source in [
                mountable.entry_zone.as_ref(),
                mountable.mount_anchor.as_ref(),
                mountable.dismount_anchor.as_ref(),
                mountable.auto_mount_zone.as_ref(),
                mountable.context.as_ref(),
                mountable.seat.as_ref(),
                mountable.cushion.as_ref(),
            ]
            .into_iter()
            .flatten()
            {
                if let ComponentRef::Guid(guid) = source {
                    out.insert(*guid);
                }
            }
        }
        if let Some(slider) = world.get_component_by_id_as::<SliderComponent>(node) {
            for source in [slider.track.as_ref(), slider.thumb.as_ref()]
                .into_iter()
                .flatten()
            {
                if let ComponentRef::Guid(guid) = source {
                    out.insert(*guid);
                }
            }
        }
    }

    let children: Vec<ComponentId> = world.children_of(node).to_vec();
    for child in children {
        collect_referenced_guids_filtered(world, child, out);
    }
}

fn filtered_ce_ast_inner(
    world: &World,
    root: ComponentId,
    referenced_guids: &std::collections::HashSet<uuid::Uuid>,
) -> Result<Vec<ComponentExpression>, String> {
    let node = world
        .get_component_record(root)
        .ok_or_else(|| format!("filtered_ce_ast_inner: missing component {root:?}"))?;
    let visible = filtered_save_visibility(world, root);

    let mut child_components = Vec::new();
    for &child_id in world.children_of(root) {
        child_components.extend(filtered_ce_ast_inner(world, child_id, referenced_guids)?);
    }

    if !visible {
        return Ok(child_components);
    }

    let mut ce = node.component.to_mms_ast(world);

    if !node.name.is_empty() {
        ce.body.statements.push(Statement::Reassign {
            target: Expression::Identifier(crate::scripting::ast::Ident("name".to_string())),
            value: Expression::String(node.name.clone()),
        });
    }

    if referenced_guids.contains(&node.guid) {
        ce.body.statements.push(Statement::Reassign {
            target: Expression::Identifier(crate::scripting::ast::Ident("guid".to_string())),
            value: Expression::String(node.guid.to_string()),
        });
    }

    for child_ce in child_components {
        ce.body
            .statements
            .push(Statement::Expression(Expression::Component(child_ce)));
    }

    Ok(vec![ce])
}

pub fn subtree_to_ce_ast_limited(
    world: &World,
    root: ComponentId,
    max_depth: usize,
) -> Result<ComponentExpression, String> {
    ensure_subtree_has_no_opaque_keyframe_callback(world, root)?;
    // First pass: collect GUIDs referenced by serializable component references.
    let mut referenced_guids: std::collections::HashSet<uuid::Uuid> =
        std::collections::HashSet::new();
    collect_referenced_guids_limited(world, root, 0, max_depth, &mut referenced_guids);

    subtree_to_ce_ast_inner_limited(world, root, &referenced_guids, 0, max_depth)
}

fn ensure_subtree_has_no_opaque_keyframe_callback(
    world: &World,
    root: ComponentId,
) -> Result<(), String> {
    if world.get_component_by_id_as::<crate::engine::ecs::component::material::MaterialComponent>(root).is_some()
        || world.get_component_by_id_as::<crate::engine::ecs::component::material::MaterialDefinitionComponent>(root).is_some() {
        return Err("custom material reference-preserving serialization is not implemented yet".into());
    }
    if world.parents_of(root).nth(1).is_some() {
        return Err(format!(
            "cannot serialize shared component {root:?}: graph-preserving save/clone is not supported by this first sharing slice"
        ));
    }
    if world
        .get_component_by_id_as::<KeyframeComponent>(root)
        .is_some_and(|keyframe| keyframe.session_callback.is_some())
    {
        return Err(format!(
            "cannot serialize callback-bearing Keyframe {root:?}: its executable body is owned by a RuntimeSpecSession"
        ));
    }
    for &child in world.children_of(root) {
        ensure_subtree_has_no_opaque_keyframe_callback(world, child)?;
    }
    Ok(())
}

fn collect_referenced_guids_limited(
    world: &World,
    node: ComponentId,
    depth: usize,
    max_depth: usize,
    out: &mut std::collections::HashSet<uuid::Uuid>,
) {
    collect_translation_sample_guids(world, node, out);
    use crate::engine::ecs::component::{
        CollidableComponent, ComponentRef, GridBindingComponent, IKChainComponent,
        MountableComponent, RiderComponent, SliderComponent, TransformOperatorComponent,
        ZoneComponent,
    };
    if let Some(ik) = world.get_component_by_id_as::<IKChainComponent>(node) {
        for src in [&ik.target_source, &ik.end_effector_source]
            .iter()
            .copied()
            .flatten()
        {
            if let ComponentRef::Guid(u) = src {
                out.insert(*u);
            }
        }
    }
    if let Some(tp) = world
        .get_component_by_id_as::<TransformOperatorComponent>(node)
        .and_then(|operator| operator.parent_settings())
    {
        for src in [&tp.target_source, &tp.root_source]
            .iter()
            .copied()
            .flatten()
        {
            if let ComponentRef::Guid(u) = src {
                out.insert(*u);
            }
        }
    }
    if let Some(operator) = world
        .get_component_by_id_as::<TransformOperatorComponent>(node)
        .and_then(|operator| operator.inverse_local_settings())
        && let ComponentRef::Guid(guid) = &operator.source
    {
        out.insert(*guid);
    }
    if let Some(binding) = world.get_component_by_id_as::<GridBindingComponent>(node)
        && let ComponentRef::Guid(guid) = &binding.grid
    {
        out.insert(*guid);
    }
    if let Some(zone) = world.get_component_by_id_as::<ZoneComponent>(node)
        && let Some(ComponentRef::Guid(guid)) = &zone.frame_source
    {
        out.insert(*guid);
    }
    if let Some(collidable) = world.get_component_by_id_as::<CollidableComponent>(node) {
        for source in [
            &collidable.movement_target_source,
            &collidable.velocity_source,
        ]
        .into_iter()
        .flatten()
        {
            if let ComponentRef::Guid(guid) = source {
                out.insert(*guid);
            }
        }
    }
    if let Some(rider) = world.get_component_by_id_as::<RiderComponent>(node) {
        for source in [
            rider.anchor.as_ref(),
            rider.movement_root.as_ref(),
            rider.input.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            if let ComponentRef::Guid(guid) = source {
                out.insert(*guid);
            }
        }
    }
    collect_room_guids(world, node, out);
    if let Some(mountable) = world.get_component_by_id_as::<MountableComponent>(node) {
        for source in [
            mountable.entry_zone.as_ref(),
            mountable.mount_anchor.as_ref(),
            mountable.dismount_anchor.as_ref(),
            mountable.auto_mount_zone.as_ref(),
            mountable.context.as_ref(),
            mountable.seat.as_ref(),
            mountable.cushion.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            if let ComponentRef::Guid(guid) = source {
                out.insert(*guid);
            }
        }
    }
    if let Some(slider) = world.get_component_by_id_as::<SliderComponent>(node) {
        for source in [slider.track.as_ref(), slider.thumb.as_ref()]
            .into_iter()
            .flatten()
        {
            if let ComponentRef::Guid(guid) = source {
                out.insert(*guid);
            }
        }
    }
    let children = world.children_of(node);
    if depth >= max_depth {
        return;
    }
    for &child in children {
        collect_referenced_guids_limited(world, child, depth + 1, max_depth, out);
    }
}

fn subtree_to_ce_ast_inner_limited(
    world: &World,
    root: ComponentId,
    referenced_guids: &std::collections::HashSet<uuid::Uuid>,
    depth: usize,
    max_depth: usize,
) -> Result<ComponentExpression, String> {
    let node = world
        .get_component_record(root)
        .ok_or_else(|| format!("subtree_to_ce_ast: missing component {root:?}"))?;
    let mut ce = node.component.to_mms_ast(world);

    // Preserve `name` if the author set one. `name` lets `#name`
    // selectors keep resolving across reload; it is independent of
    // `guid` (which serves `@uuid:` selectors). Both are emitted when
    // both apply.
    if !node.name.is_empty() {
        ce.body.statements.push(Statement::Reassign {
            target: Expression::Identifier(crate::scripting::ast::Ident("name".to_string())),
            value: Expression::String(node.name.clone()),
        });
    }

    // Preserve `guid` whenever this component is referenced by some
    // components via `ComponentRef::Guid`. The dumped `@uuid:<g>` selector
    // can only resolve on reload if `spawn_tree` restores the same GUID.
    // Whether `name` is also set is irrelevant — names don't help
    // `@uuid:` lookups.
    if referenced_guids.contains(&node.guid) {
        ce.body.statements.push(Statement::Reassign {
            target: Expression::Identifier(crate::scripting::ast::Ident("guid".to_string())),
            value: Expression::String(node.guid.to_string()),
        });
    }

    let children = world.children_of(root);
    if depth >= max_depth {
        return Ok(ce);
    }
    for &child_id in children {
        let child_ce = subtree_to_ce_ast_inner_limited(
            world,
            child_id,
            referenced_guids,
            depth + 1,
            max_depth,
        )?;
        ce.body
            .statements
            .push(Statement::Expression(Expression::Component(child_ce)));
    }
    Ok(ce)
}

/// Convert a *ground* `ComponentExpression` (literals only — no binops,
/// no function calls in args other than nested component expressions) into
/// a `MaterializedCE` that `spawn_tree` consumes. This is the synchronous
/// bridge between `to_mms_ast` output and the live spawn path; it does not
/// involve the MMS evaluator thread.
pub fn ce_ast_to_materialized(ce: &ComponentExpression) -> Result<mms::MaterializedCE, String> {
    use crate::scripting::tree_build::{TreeBuild, operation, tree};
    let is_keyframe = matches!(ce.component_type.0.as_str(), "KF" | "Keyframe");
    if is_keyframe {
        return Err(
            "legacy Keyframe evaluation is unsupported: executable animation requires the RuntimeSpec runtime (use RuntimeSpecSession)"
                .into(),
        );
    }
    let mut out = tree(&ce.component_type.0);
    let property_assignment_only = out.component_property_assignment_only;

    let mut ctor_iter = ce.constructors.iter();
    if let Some(first) = ctor_iter.next() {
        let args = first
            .args
            .iter()
            .map(expression_to_value)
            .collect::<Result<Vec<_>, _>>()?;
        out = out.ctor(&first.method.0, args);
    }
    for ctor in ctor_iter {
        let args = ctor
            .args
            .iter()
            .map(expression_to_value)
            .collect::<Result<Vec<_>, _>>()?;
        out.initializer_calls.push(operation(&ctor.method.0, args));
    }

    for stmt in &ce.body.statements {
        match stmt {
            Statement::Expression(Expression::Component(child_ce)) => {
                out = out.child(ce_ast_to_materialized(child_ce)?);
            }
            Statement::Expression(Expression::Call(c)) => {
                // Body builder call, e.g. `scale(0.5, 0.5, 0.5)`.
                if let Expression::Identifier(Ident(name)) = &*c.callee {
                    let args = c
                        .args
                        .iter()
                        .map(expression_to_value)
                        .collect::<Result<Vec<_>, _>>()?;
                    out = out.call(name, args);
                }
            }
            Statement::Reassign { target, value } => {
                let Expression::Identifier(name) = target else {
                    continue;
                };
                if property_assignment_only || is_universal_component_named_prop(&name.0) {
                    // Named-prop in a property-bag CE body, e.g. `row_name = "hero"`,
                    // as the evaluator records it, so a dump round-trips.
                    out = out.prop(&name.0, expression_to_value(value)?);
                }
            }
            _ => {
                // Skip other statement kinds (control flow, lets) —
                // `to_mms_ast` impls should not emit these. If one slips
                // through, we drop it rather than fail the clone.
            }
        }
    }

    Ok(out)
}

pub fn component_expr_uses_property_assignment_only(raw: &str) -> bool {
    matches!(resolve_type_name(raw).as_str(), "Data" | "Style")
}

pub fn is_universal_component_named_prop(name: &str) -> bool {
    matches!(name, "name" | "id" | "guid" | "class")
}

fn expression_to_value(e: &Expression) -> Result<mms::Value, String> {
    match e {
        Expression::Number(n) => Ok(mms::Value::Number(*n)),
        Expression::String(s) => Ok(mms::Value::String(s.clone())),
        Expression::Bool(b) => Ok(mms::Value::Bool(*b)),
        Expression::Null => Ok(mms::Value::Null),
        Expression::Dimension(n, u) => Ok(mms::Value::Dimension {
            value: *n,
            unit: *u,
        }),
        Expression::Identifier(Ident(s)) => Ok(mms::Value::Identifier(s.clone())),
        Expression::Array(items) => {
            let vals: Vec<mms::Value> = items
                .iter()
                .map(expression_to_value)
                .collect::<Result<_, _>>()?;
            Ok(mms::Value::Array(vals))
        }
        Expression::Table(fields) => Ok(mms::Value::Map(
            fields
                .iter()
                .map(|field| Ok((field.name.0.clone(), expression_to_value(&field.value)?)))
                .collect::<Result<_, String>>()?,
        )),
        Expression::Type(_) => Err("type expressions require the RuntimeSpec runtime".into()),
        Expression::Index { base, index } => {
            let base = expression_to_value(base)?;
            let index = expression_to_value(index)?;
            match (base, index) {
                (mms::Value::Array(items), mms::Value::Number(n)) => {
                    if n.fract() != 0.0 || n < 0.0 {
                        return Err(format!("index: expected non-negative integer, got {n}"));
                    }
                    items.get(n as usize).cloned().ok_or_else(|| {
                        format!("index: {n} out of bounds for array of {}", items.len())
                    })
                }
                (mms::Value::Map(fields), mms::Value::String(key))
                | (mms::Value::Map(fields), mms::Value::Identifier(key)) => {
                    Ok(fields.get(&key).cloned().unwrap_or(mms::Value::Null))
                }
                (base, index) => Err(format!(
                    "index: expected array + numeric index or table + string key, got {:?}[{:?}]",
                    base, index
                )),
            }
        }
        Expression::UnaryOp {
            op: UnaryOpKind::Neg,
            operand,
        } => match expression_to_value(operand)? {
            mms::Value::Number(n) => Ok(mms::Value::Number(-n)),
            mms::Value::Dimension { value, unit } => Ok(mms::Value::Dimension {
                value: -value,
                unit,
            }),
            v => Err(format!("cannot negate value: {v:?}")),
        },
        Expression::Component(child_ce) => {
            let m = ce_ast_to_materialized(child_ce)?;
            Ok(mms::Value::ComponentExpr(Box::new(m)))
        }
        other => Err(format!(
            "expression_to_value: unsupported expression {other:?}"
        )),
    }
}

// Silence unused-import warnings if a builder cycle removes the only consumer.
#[allow(dead_code)]
fn _ce_ast_helpers_used(_: BlockStatement) {}

/// Convert `snake_case` (the form returned by `Component::name()`) to the
/// `PascalCase` form recognized by `create_component`.
///
/// `"transform"` -> `"Transform"`, `"audio_output"` -> `"AudioOutput"`,
/// `"camera_3d"` -> `"Camera3d"` (note: GLTF uses caps, see fallback below).
fn snake_to_pascal(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut capitalize_next = true;
    for ch in s.chars() {
        if ch == '_' {
            capitalize_next = true;
        } else if capitalize_next {
            out.extend(ch.to_uppercase());
            capitalize_next = false;
        } else {
            out.push(ch);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Value conversion helpers
// ---------------------------------------------------------------------------

fn val_as_f32(v: &Value) -> Result<f32, String> {
    match v {
        Value::Number(n) => Ok(*n as f32),
        other => Err(format!("expected number, got {other:?}")),
    }
}

fn val_as_world_f32(v: &Value) -> Result<f32, String> {
    use crate::scripting::token::Unit;
    match v {
        Value::Number(n) => Ok(*n as f32),
        Value::Dimension {
            value,
            unit: Unit::WorldUnits,
        } => Ok(*value as f32),
        Value::Dimension { unit, .. } => {
            Err(format!("expected number or wu dimension, got {:?}", unit))
        }
        other => Err(format!("expected number or wu dimension, got {other:?}")),
    }
}

fn val_as_bool(v: &Value) -> Result<bool, String> {
    match v {
        Value::Bool(b) => Ok(*b),
        other => Err(format!("expected bool, got {other:?}")),
    }
}

fn val_as_str(v: &Value) -> Result<&str, String> {
    match v {
        Value::String(s) => Ok(s.as_str()),
        Value::Identifier(s) => Ok(s.as_str()),
        other => Err(format!("expected string/ident, got {other:?}")),
    }
}

fn val_as_str_vec(v: &Value) -> Result<Vec<String>, String> {
    match v {
        Value::Array(items) => items
            .iter()
            .map(|it| val_as_str(it).map(|s| s.to_string()))
            .collect(),
        Value::String(s) | Value::Identifier(s) => Ok(vec![s.clone()]),
        other => Err(format!("expected string/array, got {other:?}")),
    }
}

fn val_as_f32_array<const N: usize>(v: &Value) -> Result<[f32; N], String> {
    match v {
        Value::Array(items) => {
            if items.len() != N {
                return Err(format!("expected array of {N}, got {}", items.len()));
            }
            let mut out = [0.0f32; N];
            for (i, item) in items.iter().enumerate() {
                out[i] = val_as_f32(item)?;
            }
            Ok(out)
        }
        other => Err(format!("expected array, got {other:?}")),
    }
}

fn polygon_args(args: &[Value]) -> Result<(&str, Vec<[f32; 2]>), String> {
    if args.len() != 2 {
        return Err(format!(
            "Renderable.polygon expects (mesh_key: str, points: [[f32; 2]]); got {} argument(s)",
            args.len()
        ));
    }
    let Value::String(mesh_key) = &args[0] else {
        return Err(format!(
            "Renderable.polygon mesh_key must be a string; got {:?}",
            args[0]
        ));
    };
    let Value::Array(values) = &args[1] else {
        return Err(format!(
            "Renderable.polygon points must be an array of [x, y] arrays; got {:?}",
            args[1]
        ));
    };
    let mut points = Vec::with_capacity(values.len());
    for (index, value) in values.iter().enumerate() {
        let Value::Array(coordinates) = value else {
            return Err(format!(
                "Renderable.polygon point {index} must be a [x, y] array; got {value:?}"
            ));
        };
        if coordinates.len() != 2 {
            return Err(format!(
                "Renderable.polygon point {index} must contain exactly two numbers; got {}",
                coordinates.len()
            ));
        }
        let x = val_as_f32(&coordinates[0])
            .map_err(|error| format!("Renderable.polygon point {index} x coordinate: {error}"))?;
        let y = val_as_f32(&coordinates[1])
            .map_err(|error| format!("Renderable.polygon point {index} y coordinate: {error}"))?;
        points.push([x, y]);
    }
    Ok((mesh_key, points))
}

fn parse_draggable_plane(args: &[Value]) -> Result<DraggablePlane, String> {
    let value = arg(args, 0)?;
    if let Ok(name) = val_as_str(value) {
        return match name {
            "object" => Ok(DraggablePlane::Object),
            "camera" => Ok(DraggablePlane::Camera),
            _ => Err(format!(
                "Draggable.plane expected \"camera\", \"object\", or two world axes; got {name:?}"
            )),
        };
    }
    let Value::Array(axes) = value else {
        return Err("Draggable.plane expected a string or [[f32; 3]; 2]".to_string());
    };
    if axes.len() != 2 {
        return Err(format!(
            "Draggable.plane expected exactly two world axes, got {}",
            axes.len()
        ));
    }
    let axes = [
        val_as_f32_array::<3>(&axes[0])?,
        val_as_f32_array::<3>(&axes[1])?,
    ];
    let length_sq = |axis: [f32; 3]| axis.iter().map(|value| value * value).sum::<f32>();
    let cross = [
        axes[0][1] * axes[1][2] - axes[0][2] * axes[1][1],
        axes[0][2] * axes[1][0] - axes[0][0] * axes[1][2],
        axes[0][0] * axes[1][1] - axes[0][1] * axes[1][0],
    ];
    if length_sq(axes[0]) <= 1e-8 || length_sq(axes[1]) <= 1e-8 || length_sq(cross) <= 1e-8 {
        return Err("Draggable.plane world axes must be non-zero and non-parallel".to_string());
    }
    Ok(DraggablePlane::WorldAxes(axes))
}

// ---------------------------------------------------------------------------
// Argument helpers
// ---------------------------------------------------------------------------

fn arg(args: &[Value], i: usize) -> Result<&Value, String> {
    args.get(i)
        .ok_or_else(|| format!("expected at least {} arg(s), got {}", i + 1, args.len()))
}

fn arg_f32(args: &[Value], i: usize) -> Result<f32, String> {
    val_as_f32(arg(args, i)?)
}
fn arg_u32(args: &[Value], i: usize) -> Result<u32, String> {
    match arg(args, i)? {
        Value::Number(n) if *n >= 0.0 && *n <= u32::MAX as f64 && n.fract() == 0.0 => Ok(*n as u32),
        other => Err(format!(
            "arg {i}: expected non-negative integer, got {other:?}"
        )),
    }
}
fn arg_world_f32(args: &[Value], i: usize) -> Result<f32, String> {
    val_as_world_f32(arg(args, i)?)
}
fn arg_bool(args: &[Value], i: usize) -> Result<bool, String> {
    val_as_bool(arg(args, i)?)
}

fn arg_str(args: &[Value], i: usize) -> Result<&str, String> {
    val_as_str(arg(args, i)?)
}
fn arg_f32_arr<const N: usize>(args: &[Value], i: usize) -> Result<[f32; N], String> {
    val_as_f32_array(arg(args, i)?)
}

fn parse_arm_two_bone_ik(value: &Value, side: &str) -> Result<ArmTwoBoneIkConfig, String> {
    let fields = match value {
        Value::Map(fields) => fields.clone(),
        _ => return Err(format!("{side}_two_bone_ik expects a table")),
    };
    let mut config = if side == "left" {
        ArmTwoBoneIkConfig::left_default()
    } else {
        ArmTwoBoneIkConfig::right_default()
    };
    for (key, value) in fields {
        let invalid = |reason: &str| format!("{side}_two_bone_ik.{key}: {reason}");
        match key.as_str() {
            "pole_direction" => {
                let pole = val_as_f32_array::<3>(&value).map_err(|e| invalid(&e))?;
                if !pole.iter().all(|n| n.is_finite())
                    || pole.iter().map(|n| n * n).sum::<f32>() <= 1e-12
                {
                    return Err(invalid("expected a finite, nonzero three-number direction"));
                }
                config.pole_direction = pole;
            }
            "copy_end_rotation" => {
                config.copy_end_rotation = val_as_bool(&value).map_err(|e| invalid(&e))?;
            }
            "weight" => {
                let weight = val_as_f32(&value).map_err(|e| invalid(&e))?;
                if !weight.is_finite() || !(0.0..=1.0).contains(&weight) {
                    return Err(invalid("expected a finite number in [0, 1]"));
                }
                config.weight = weight;
            }
            "forbidden_bend_normal_z_degrees" => {
                let Value::Array(ranges) = value else {
                    return Err(invalid("expected an array of [start, end] degree pairs"));
                };
                let mut parsed = Vec::with_capacity(ranges.len());
                for range in &ranges {
                    let mut pair = val_as_f32_array::<2>(range).map_err(|e| invalid(&e))?;
                    if !pair
                        .iter()
                        .all(|n| n.is_finite() && (-180.0..=180.0).contains(n))
                        || pair[0] == pair[1]
                    {
                        return Err(invalid("expected distinct finite endpoints in [-180, 180]"));
                    }
                    if pair[0] > pair[1] {
                        pair.swap(0, 1);
                    }
                    parsed.push(pair);
                }
                config.forbidden_bend_normal_z_degrees = parsed;
            }
            _ => return Err(invalid("unknown field")),
        }
    }
    Ok(config)
}
fn validate_rotation_limits(
    values: [f32; 4],
    component: &str,
) -> Result<crate::engine::ecs::component::EyeRotationLimits, String> {
    if values
        .iter()
        .all(|value| value.is_finite() && *value >= 0.0)
    {
        Ok(crate::engine::ecs::component::EyeRotationLimits::from_array(values))
    } else {
        Err(format!(
            "{component}.rotation_limits expects four finite, non-negative radians"
        ))
    }
}
fn rotation_limits_call_args(
    args: &[Value],
    component: &str,
) -> Result<crate::engine::ecs::component::EyeRotationLimits, String> {
    if args.len() != 4 {
        return Err(format!("{component}.rotation_limits expects four radians"));
    }
    validate_rotation_limits(
        [
            arg_f32(args, 0)?,
            arg_f32(args, 1)?,
            arg_f32(args, 2)?,
            arg_f32(args, 3)?,
        ],
        component,
    )
}
fn rotation_limits_array_arg(
    args: &[Value],
    i: usize,
    component: &str,
) -> Result<crate::engine::ecs::component::EyeRotationLimits, String> {
    validate_rotation_limits(arg_f32_arr::<4>(args, i)?, component)
}
fn arg_str_vec(args: &[Value], i: usize) -> Result<Vec<String>, String> {
    val_as_str_vec(arg(args, i)?)
}

fn eye_tracking_priority_arg(args: &[Value]) -> Result<Vec<EyeTrackingSource>, String> {
    let names = arg_str_vec(args, 0)?;
    if names.is_empty() {
        return Err("XREyeTracking.priority expects at least one source".to_string());
    }
    let mut priority = Vec::with_capacity(names.len());
    for name in names {
        let source = EyeTrackingSource::parse(&name).ok_or_else(|| {
            format!(
                "XREyeTracking.priority unknown source '{name}'; expected 'htc', 'vrchat_osc', or 'mediapipe'"
            )
        })?;
        if priority.contains(&source) {
            return Err(format!(
                "XREyeTracking.priority contains duplicate source '{name}'"
            ));
        }
        priority.push(source);
    }
    Ok(priority)
}

/// Produce an `ComponentRef` (authoring metadata) from the i-th arg.
///
/// Mapping:
/// - `Value::ComponentObject { id, .. }` → `Guid(world.guid_of(id))`. The
///   live handle case collapses to a guid so dump emits `@uuid:<g>` and
///   runtime resolution uses the O(1) guid index instead of a selector walk.
/// - String starting `@uuid:<hex>` → `Guid(parsed)`. Pre-parsing here means
///   runtime resolution skips selector parsing entirely for the common
///   guid-reference case.
/// - Any other string / identifier → `Query(s)` verbatim.
pub(crate) fn arg_component_ref(
    world: &World,
    args: &[Value],
    i: usize,
) -> Result<crate::engine::ecs::component::ComponentRef, String> {
    value_to_component_ref(world, arg(args, i)?)
}

/// Vec form of `arg_component_ref`. Mixed handle / string elements OK.
pub(crate) fn arg_component_ref_vec(
    world: &World,
    args: &[Value],
    i: usize,
) -> Result<Vec<crate::engine::ecs::component::ComponentRef>, String> {
    match arg(args, i)? {
        Value::Array(items) => items
            .iter()
            .map(|v| value_to_component_ref(world, v))
            .collect(),
        other => value_to_component_ref(world, other).map(|t| vec![t]),
    }
}

fn toon_outline_override_arg(args: &[Value], i: usize) -> Result<ToonOutlineOverride, String> {
    let fields = match arg(args, i)? {
        Value::Map(fields) => fields.clone(),
        other => {
            return Err(format!(
                "ToonOutline.for_matching settings must be a table, got {other:?}"
            ));
        }
    };

    if fields.is_empty() {
        return Err("ToonOutline.for_matching settings must contain width or color".to_string());
    }
    if let Some(key) = fields
        .keys()
        .find(|key| key.as_str() != "width" && key.as_str() != "color")
    {
        return Err(format!(
            "ToonOutline.for_matching has unknown setting '{key}'"
        ));
    }

    let width = fields
        .get("width")
        .map(val_as_f32)
        .transpose()?
        .map(|width| {
            if width.is_finite() && width >= 0.0 {
                Ok(width)
            } else {
                Err("ToonOutline.for_matching width must be finite and non-negative".to_string())
            }
        })
        .transpose()?;
    let color = fields
        .get("color")
        .map(val_as_f32_array::<4>)
        .transpose()?
        .map(|color| {
            if color.iter().all(|value| value.is_finite()) {
                Ok(color.map(|value| value.clamp(0.0, 1.0)))
            } else {
                Err("ToonOutline.for_matching color must contain finite channels".to_string())
            }
        })
        .transpose()?;

    Ok(ToonOutlineOverride { width, color })
}

/// Handle `guid = "8c4f3e72-..."` on a component CE. Replaces the freshly
/// minted GUID with the authored one so `@uuid:` selectors saved against
/// this component still resolve across save/load.
fn apply_guid_named_prop(world: &mut World, id: ComponentId, val: &Value) -> Result<(), String> {
    let s = val_as_str(val).map_err(|e| format!("guid prop: {e}"))?;
    let parsed =
        uuid::Uuid::parse_str(s).map_err(|e| format!("guid prop: invalid uuid '{s}': {e}"))?;
    world.set_component_guid(id, parsed)
}

/// Best-effort resolution of an `ComponentRef` to a ComponentId at
/// registry-call time. Returns `None` when the referent doesn't exist
/// yet — caller is expected to leave the resolved id as a null sentinel
/// and have a later system pass fill it in (for example,
/// `AvatarControlSystem` handles `IKChain`).
pub(crate) fn resolve_component_ref(
    world: &World,
    src: &crate::engine::ecs::component::ComponentRef,
) -> Option<ComponentId> {
    use crate::engine::ecs::component::ComponentRef;
    match src {
        ComponentRef::Guid(uuid) => world.component_id_by_guid(*uuid),
        ComponentRef::Query(selector) => {
            let roots: Vec<ComponentId> = world
                .all_components()
                .filter(|&cid| world.parents_of(cid).next().is_none())
                .collect();
            roots
                .into_iter()
                .find_map(|root| world.find_component(root, selector))
        }
    }
}

fn value_to_component_ref(
    world: &World,
    v: &Value,
) -> Result<crate::engine::ecs::component::ComponentRef, String> {
    use crate::engine::ecs::component::ComponentRef;
    match v {
        Value::ComponentObject { id, .. } => {
            let guid = world
                .get_component_record(*id)
                .map(|n| n.guid)
                .ok_or_else(|| format!("component handle {id:?} not found in world"))?;
            Ok(ComponentRef::Guid(guid))
        }
        Value::String(s) | Value::Identifier(s) => {
            if let Some(hex) = s.strip_prefix("@uuid:") {
                let uuid = uuid::Uuid::parse_str(hex)
                    .map_err(|e| format!("invalid uuid in '@uuid:{hex}': {e}"))?;
                Ok(ComponentRef::Guid(uuid))
            } else {
                Ok(ComponentRef::Query(s.clone()))
            }
        }
        other => Err(format!(
            "expected component handle or selector string, got {other:?}"
        )),
    }
}

fn parse_gizmo_axis(ctor: Option<&str>) -> TransformGizmoAxis {
    match ctor {
        Some("x") | Some("X") => TransformGizmoAxis::X,
        Some("y") | Some("Y") => TransformGizmoAxis::Y,
        Some("z") | Some("Z") => TransformGizmoAxis::Z,
        _ => TransformGizmoAxis::X,
    }
}

fn parse_gizmo_plane(ctor: Option<&str>) -> TransformGizmoPlane {
    match ctor {
        Some("yz") | Some("YZ") => TransformGizmoPlane::YZ,
        Some("xz") | Some("XZ") => TransformGizmoPlane::XZ,
        _ => TransformGizmoPlane::XY,
    }
}

/// Accept either a unit-literal (`50%`, `20gu`, `0.08wu`) or a bare number
/// (interpreted as glyph units) and produce a `SizeDimension`. Used by Style
/// sizing setters.
fn arg_size_dimension(args: &[Value], i: usize) -> Result<SizeDimension, String> {
    use crate::scripting::token::Unit;
    match arg(args, i)? {
        Value::Number(n) => Ok(SizeDimension::GlyphUnits(*n as f32)),
        Value::Dimension { value, unit } => match unit {
            Unit::Percent => Ok(SizeDimension::Percent(*value as f32)),
            Unit::GlyphUnits => Ok(SizeDimension::GlyphUnits(*value as f32)),
            Unit::WorldUnits => Ok(SizeDimension::WorldUnits(*value as f32)),
            Unit::Degrees | Unit::Radians => Err(format!(
                "expected length unit (gu, wu, %) for size, got {:?}",
                unit
            )),
        },
        v => Err(format!(
            "expected number or dimension for size, got {:?}",
            v
        )),
    }
}

fn arg_layout_length(args: &[Value], i: usize) -> Result<SizeDimension, String> {
    match arg_size_dimension(args, i)? {
        SizeDimension::GlyphUnits(v) => Ok(SizeDimension::GlyphUnits(v)),
        SizeDimension::WorldUnits(v) => Ok(SizeDimension::WorldUnits(v)),
        SizeDimension::Percent(_) => {
            Err("expected gu or wu length for LayoutRoot size, got percent".into())
        }
        SizeDimension::Auto => Err("expected gu or wu length for LayoutRoot size, got auto".into()),
    }
}

// ---------------------------------------------------------------------------
// Component creation
// ---------------------------------------------------------------------------

fn collect_translation_sample_guids(
    world: &World,
    node: ComponentId,
    out: &mut std::collections::HashSet<uuid::Uuid>,
) {
    if let Some(settings) = world
        .get_component_by_id_as::<TransformOperatorComponent>(node)
        .and_then(|operator| operator.sample_translation_settings())
    {
        for source in [&settings.source, &settings.root_source]
            .into_iter()
            .flatten()
        {
            if let crate::engine::ecs::component::ComponentRef::Guid(guid) = source {
                out.insert(*guid);
            }
        }
    }
}

fn validate_operator_configuration(world: &World, id: ComponentId) -> Result<(), String> {
    if world
        .get_component_by_id_as::<TransformOperatorComponent>(id)
        .and_then(|operator| operator.sample_translation_settings())
        .is_some_and(|settings| settings.source.is_none())
    {
        return Err("TOP.sample_translation requires .source(transform)".into());
    }
    Ok(())
}

fn create_component(
    world: &mut World,
    type_name: &str,
    ctor: Option<&str>,
    args: &[Value],
) -> Result<ComponentId, String> {
    macro_rules! add {
        ($component:expr) => {
            Ok(world.add_component($component))
        };
    }

    match type_name {
        "WalkingIK" => walking_ik_registry::create(world, ctor, args),
        "Climbable" => add!(crate::engine::ecs::component::ClimbableComponent { enabled: ctor != Some("off") }),
        "Transform" => {
            let mut c = TransformComponent::new();
            if let Some(method) = ctor {
                c = apply_transform_builder(c, method, args)?;
            }
            add!(c)
        }
        "FitBounds" => {
            let mut c = FitBoundsComponent::new();
            if let Some(method) = ctor {
                apply_fit_bounds_ctor(&mut c, method, args)?;
            }
            add!(c)
        }
        "LayoutBounds" => {
            let mut c = LayoutBoundsComponent::new(
                crate::engine::graphics::bounds::Aabb {
                    min: [0.0, 0.0, 0.0],
                    max: [0.0, 0.0, 0.0],
                },
                crate::engine::graphics::bounds::Aabb {
                    min: [0.0, 0.0, 0.0],
                    max: [0.0, 0.0, 0.0],
                },
            );
            if let Some(method) = ctor {
                apply_layout_bounds_ctor(&mut c, method, args)?;
            }
            add!(c)
        }
        "Color" => match ctor {
            Some("rgba") => add!(ColorComponent::rgba(
                arg_f32(args, 0)?,
                arg_f32(args, 1)?,
                arg_f32(args, 2)?,
                arg_f32(args, 3)?
            )),
            _ => add!(ColorComponent::new()),
        },
        "ViewFollow" => match ctor {
            Some("source") if args.len() == 1 => add!(crate::engine::ecs::component::ViewFollowComponent::new(
                arg_component_ref(world, args, 0)?,
            )),
            _ => Err("ViewFollow requires .source(ref)".into()),
        },
        "LOD" => {
            let id = world.add_component(crate::engine::ecs::component::LodComponent::new());
            if let Some(method) = ctor {
                if let Err(error) = apply_call(world, id, method, args) {
                    let _ = world.remove_component_subtree(id);
                    return Err(error);
                }
            }
            Ok(id)
        }
        "Refraction" => {
            let id = world.add_component(RefractionComponent::new());
            if let Some(method) = ctor {
                apply_call(world, id, method, args)?;
            }
            Ok(id)
        }
        "RoughTransmission" => {
            let id = world.add_component(RoughTransmissionComponent::new());
            if let Some(method) = ctor {
                apply_call(world, id, method, args)?;
            }
            Ok(id)
        }
        "Unlit" => add!(UnlitComponent),
        "Renderable" => renderable_registry::create(world,ctor,args),
        "Grid" => {
            let mut c = GridComponent::default();
            if let Some(method) = ctor {
                match method {
                    "spacing" => c = c.with_spacing(arg_f32(args, 0)?),
                    "size_x" => c = c.with_size_x(arg_f32(args, 0)? as u32),
                    "size_z" => c = c.with_size_z(arg_f32(args, 0)? as u32),
                    "hidden" => c = c.with_hidden(arg_bool(args, 0)?),
                    "visual_space" => c = c.with_visual_space(
                        GridVisualSpace::parse(arg_str(args, 0)?).ok_or_else(|| {
                            "Grid.visual_space expects 'local' or 'world'".to_string()
                        })?,
                    ),
                    _ => return Err(format!("Grid: unknown constructor '{method}'")),
                }
            }
            add!(c)
        }
        "GridBinding" => match ctor {
            Some("grid") => add!(GridBindingComponent::new(arg_component_ref(world, args, 0)?)),
            Some(method) => Err(format!("GridBinding: unknown constructor '{method}'")),
            None => Err("GridBinding requires .grid(reference)".to_string()),
        },
        "HttpClient" => {
            let mut c = HttpClientComponent::new();
            if let Some(method) = ctor {
                match method {
                    "enabled" => c = c.with_enabled(arg_bool(args, 0)?),
                    "timeout_ms" => c = c.with_timeout_ms(arg_f32(args, 0)? as u64),
                    _ => return Err(format!("HttpClient: unknown constructor '{method}'")),
                }
            }
            add!(c)
        }
        "HttpServer" => {
            let mut c = HttpServerComponent::new();
            if let Some(method) = ctor {
                match method {
                    "bind" => c = c.with_bind_addr(arg_str(args, 0)?),
                    "enabled" => c = c.with_enabled(arg_bool(args, 0)?),
                    _ => return Err(format!("HttpServer: unknown constructor '{method}'")),
                }
            }
            add!(c)
        }
        "PoseInput" => {
            Ok(world.add_component(crate::engine::ecs::component::PoseInputComponent::default()))
        }
        "UdpSocket" => {
            if ctor != Some("bind") || args.len() != 1 { return Err("UdpSocket.bind expects a numeric IP:port".into()); }
            let address = arg_str(args, 0)?.to_string();
            address.parse::<std::net::SocketAddr>().map_err(|e| e.to_string())?;
            Ok(world.add_component(crate::engine::ecs::component::UdpSocketComponent::new(address)))
        }
        "UdpPublication" | "UdpSubscription" => Err("create channels through a socket's publish/subscribe methods".into()),
        "MultiplayerSession" => multiplayer_registry::create(world, type_name, ctor, args),
        "MotionBlend" | "MotionProbe" => motion_blend_registry::create(world, type_name, ctor, args),
        "Replicated" | "ReplicationScope" => replicated_registry::create(world, type_name, ctor, args),
        "MediaPipeTracking" => mediapipe_tracking_registry::create(world, ctor, args),
        "Actor" | "Player" | "Agent" => actor_registry::create(world, type_name, ctor, args),
        "PathGraph" => super::path_graph_api::create(world, ctor, args),
        "XREyeTracking" => match ctor { Some("on") | None => add!(XREyeTrackingComponent::on()), Some("listen") => add!(XREyeTrackingComponent::listen(arg_str(args, 0)?, arg_f32(args, 1)? as u16)), Some(method) => Err(format!("XREyeTracking: unknown constructor '{method}'")) },
        "XREyeTrackingHTC" => match ctor { Some("on") | None => add!(XREyeTrackingHtcComponent::on()), Some("listen") => add!(XREyeTrackingHtcComponent::listen(arg_str(args, 0)?, arg_f32(args, 1)? as u16)), Some(method) => Err(format!("XREyeTrackingHTC: unknown constructor '{method}'")) },
        "VRChatOSCEyeTracking" => match ctor { Some("on") | None => add!(VRChatOSCEyeTrackingComponent::on()), Some("listen") => add!(VRChatOSCEyeTrackingComponent::listen(arg_str(args, 0)?, arg_f32(args, 1)? as u16)), Some(method) => Err(format!("VRChatOSCEyeTracking: unknown constructor '{method}'")) },
        "HTCEyeTracking" => match ctor { Some("on") | None => add!(HTCEyeTrackingComponent::on()), Some("listen") => add!(HTCEyeTrackingComponent::listen(arg_str(args, 0)?, arg_f32(args, 1)? as u16)), Some(method) => Err(format!("HTCEyeTracking: unknown constructor '{method}'")) },
        "MediaPipeEyeTracking" => match ctor { Some("on") | None => add!(MediaPipeEyeTrackingComponent::on()), Some(method) => Err(format!("MediaPipeEyeTracking: unknown constructor '{method}'")) },
        "StencilClip" => {
            let id = world.add_component(StencilClipComponent::new());
            if let Some(method) = ctor {
                apply_call(world, id, method, args)?;
            }
            Ok(id)
        }
        "CombineMesh" => match ctor {
            Some("keep_transforms") => add!(CombineMeshComponent::keep_transforms()),
            None => add!(CombineMeshComponent::default()),
            Some(method) => return Err(format!("CombineMesh: unknown constructor '{method}'")),
        },
        "ImplicitSurface" | "ImplicitSphere" | "Destroyable" | "Damage" | "Blastable" | "Pushable" => geometry_registry::create(world, type_name, ctor, args),
        "Background" => {
            let id = world.add_component(BackgroundComponent::new());
            if let Some(method) = ctor {
                apply_call(world, id, method, args)?;
            }
            Ok(id)
        }
        "Overlay" => add!(OverlayComponent::new()),
        "InspectLayout" => add!(InspectLayoutComponent::new()),
        "BackgroundColor" => match ctor {
            Some("rgba") => {
                let background = world.add_component(BackgroundColorComponent::new());
                let color = world.add_component(ColorComponent::rgba(
                    arg_f32(args, 0)?,
                    arg_f32(args, 1)?,
                    arg_f32(args, 2)?,
                    arg_f32(args, 3)?,
                ));
                world
                    .add_child(background, color)
                    .map_err(|error| format!("attach BackgroundColor color: {error}"))?;
                Ok(background)
            }
            _ => add!(BackgroundColorComponent::new()),
        },
        "AmbientLight" => match ctor {
            Some("rgb") => add!(AmbientLightComponent::rgb(
                arg_f32(args, 0)?,
                arg_f32(args, 1)?,
                arg_f32(args, 2)?
            )),
            _ => add!(AmbientLightComponent::new()),
        },
        "AmbientOcclusion" => {
            let id = world.add_component(AmbientOcclusionComponent::new());
            if let Some(method) = ctor {
                apply_call(world, id, method, args)?;
            }
            Ok(id)
        }
        "RenderGraph" => match ctor {
            Some("off") => add!(RenderGraphComponent::off()),
            Some("on") => add!(RenderGraphComponent::on()),
            _ => add!(RenderGraphComponent::new()),
        },
        "EmissivePass" => add!(EmissivePassComponent::new()),
        "BlurPass" => {
            let id = world.add_component(BlurPassComponent::new());
            if let Some(method) = ctor {
                apply_call(world, id, method, args)?;
            }
            Ok(id)
        }
        "Bloom" => {
            let id = world.add_component(BloomComponent::new());
            if let Some(method) = ctor {
                apply_call(world, id, method, args)?;
            }
            Ok(id)
        }
        "DirectionalLight" => {
            let id = world.add_component(DirectionalLightComponent::new());
            if let Some(method) = ctor {
                apply_call(world, id, method, args)?;
            }
            Ok(id)
        }
        "PointLight" => {
            let id = world.add_component(PointLightComponent::new());
            if let Some(method) = ctor {
                apply_call(world, id, method, args)?;
            }
            Ok(id)
        }
        "SpotLight" => {
            let id = world.add_component(SpotLightComponent::new());
            if let Some(method) = ctor {
                apply_call(world, id, method, args)?;
            }
            Ok(id)
        }
        "TubeLight" => {
            let id = world.add_component(TubeLightComponent::new());
            if let Some(method) = ctor {
                apply_call(world, id, method, args)?;
            }
            Ok(id)
        }
        "Emissive" => match ctor {
            Some("on") => add!(EmissiveComponent::on()),
            Some("off") => add!(EmissiveComponent::off()),
            _ => add!(EmissiveComponent::on()),
        },
        "Opacity" => {
            let id = world.add_component(OpacityComponent::new());
            if let Some(method) = ctor {
                apply_call(world, id, method, args)?;
            }
            Ok(id)
        }
        "Input" => {
            let mut c = InputComponent::new();
            if let Some("speed") = ctor {
                c = c.with_speed(arg_f32(args, 0)?);
            }
            add!(c)
        }
        "InputXR" | "InputVR" => match ctor {
            Some("on") => add!(InputXRComponent::on()),
            Some("off") => add!(InputXRComponent::off()),
            _ => add!(InputXRComponent::on()),
        },
        "Velocity" => {
            let id = world.add_component(VelocityComponent::new());
            if let Some(method) = ctor {
                apply_call(world, id, method, args)?;
            }
            Ok(id)
        }
        "InputXRGamepad" | "InputXrGamepad" | "InputVRGamepad" | "InputVrGamepad" => {
            let id = world.add_component(InputXRGamepadComponent::new());
            if let Some(method) = ctor {
                if method != mms::POSITIONAL_COMPONENT_CONSTRUCTOR {
                    apply_call(world, id, method, args)?;
                }
            }
            Ok(id)
        }
        "InputTransformMode" => {
            let c = match ctor {
                Some("forward_y") => InputTransformModeComponent::forward_y(),
                Some("forward_z") => InputTransformModeComponent::forward_z(),
                _ => InputTransformModeComponent::forward_z(),
            };
            let id = world.add_component(c);
            // Remaining builder calls (e.g. roll_axis_y, fps_rotation) get applied
            // by spawn_tree's normal call-list pass via apply_call.
            Ok(id)
        }
        "Camera3D" => {
            let id = world.add_component(Camera3DComponent::new());
            if let Some(method) = ctor {
                apply_call(world, id, method, args)?;
            }
            Ok(id)
        }
        "Camera2D" => {
            let id = world.add_component(Camera2DComponent::new());
            if let Some(method) = ctor {
                apply_call(world, id, method, args)?;
            }
            Ok(id)
        }
        "CameraXR" => add!(super::camera_xr_binding::construct(ctor, args)?),
        "Pointer" => pointer_registry::create(world,ctor,args),
        "XR" | "VR" | "OpenXR" => match ctor {
            Some("off") => add!(XrComponent::off()),
            Some("on") | Some("auto") | Some("openxr") => add!(XrComponent::on()),
            _ => add!(XrComponent::on()),
        },
        "XRHand" | "XrHand" | "VRHand" | "VrHand" => match ctor {
            Some(mms::POSITIONAL_COMPONENT_CONSTRUCTOR) => {
                let enabled = arg_bool(args, 0)?;
                let hand = match arg_str(args, 1)? {
                    "Left" => ControllerHand::Left,
                    "Right" => ControllerHand::Right,
                    s => return Err(format!("unknown ControllerHand: {s}")),
                };
                let pose = match arg_str(args, 2)? {
                    "Aim" => ControllerPoseKind::Aim,
                    "Grip" => ControllerPoseKind::Grip,
                    "GripAim" => ControllerPoseKind::GripAim,
                    s => return Err(format!("unknown ControllerPoseKind: {s}")),
                };
                add!(XRHandComponent::new(enabled, hand, pose))
            }
            _ => Err("XRHand requires XRHand(enabled, hand, pose)".into()),
        },
        "TransformOperator" => match ctor {
            Some("parent") => {
                let mut operator = TransformOperatorComponent::parent();
                if !args.is_empty() { operator = operator.with_source(arg_component_ref(world, args, 0)?); }
                add!(operator)
            },
            Some("inverse_local") => add!(TransformOperatorComponent::inverse_local(arg_component_ref(world, args, 0)?)),
            Some("camera_specific") => add!(match arg_str(args, 0)? {
                "monoscopic" => TransformOperatorComponent::camera_specific(TransformCameraSpecificMode::Monoscopic),
                "stereoscopic" => TransformOperatorComponent::camera_specific(TransformCameraSpecificMode::Stereoscopic),
                mode => return Err(format!("TOP.camera_specific: unknown mode {mode:?}")),
            }),
            Some("fork_trs") => add!(TransformOperatorComponent::fork_trs()),
            Some("hinge") => add!(TransformOperatorComponent::hinge(arg_f32_arr::<3>(args, 0)?)?),
            Some("fit") => add!(TransformOperatorComponent::fit(arg_f32(args, 0)?)?),
            Some("sample_translation") => add!(TransformOperatorComponent { kind: crate::engine::ecs::component::transform_operator::TransformOperatorKind::SampleTranslation(Default::default()) }),
            Some(method @ ("drop" | "smooth" | "sample_ancestor" | "extract_yaw" | "yaw_follow")) => {
                let id = world.add_component(TransformOperatorComponent::fork_trs());
                apply_call(world, id, method, args)?;
                Ok(id)
            }
            _ => Err("TOP requires an operator constructor (fork_trs, hinge, fit, parent, inverse_local, camera_specific, sample_translation, drop, smooth, sample_ancestor, extract_yaw, or yaw_follow)".into()),
        },
        "GLTF" => match ctor {
            Some(mms::POSITIONAL_COMPONENT_CONSTRUCTOR) => add!(GLTFComponent::new(arg_str(args, 0)?)),
            _ => Err("GLTF requires .new(\"uri\")".into()),
        },
        "JointRetargetBasis" => match ctor {
            Some(mms::POSITIONAL_COMPONENT_CONSTRUCTOR) if args.len() == 5 => add!(JointRetargetBasisComponent::new(
                arg_component_ref(world, args, 0)?,
                arg_component_ref(world, args, 1)?,
                arg_component_ref(world, args, 2)?,
                arg_component_ref(world, args, 3)?,
                arg_component_ref(world, args, 4)?,
            )),
            _ => Err("JointRetargetBasis requires .new(target, forward_start, forward_end, up_start, up_end)".into()),
        },
        "HandProxy" => match ctor {
            Some("left") if args.len() == 1 => add!(crate::engine::ecs::component::HandProxyComponent::new(
                ControllerHand::Left,
                arg_component_ref(world, args, 0)?,
            )),
            Some("right") if args.len() == 1 => add!(crate::engine::ecs::component::HandProxyComponent::new(
                ControllerHand::Right,
                arg_component_ref(world, args, 0)?,
            )),
            _ => Err("HandProxy requires .left(source) or .right(source)".into()),
        },
        "HandTracking" => {
            let id = world.add_component(HandTrackingComponent::new());
            if let Some(method) = ctor {
                if method != mms::POSITIONAL_COMPONENT_CONSTRUCTOR { apply_call(world, id, method, args)?; }
                else if !args.is_empty() { return Err("HandTracking() takes no arguments".into()); }
            }
            Ok(id)
        }
        "HumanoidBoneMap" => {
            let id = world.add_component(HumanoidBoneMapComponent::new());
            if let Some(method) = ctor {
                if method != mms::POSITIONAL_COMPONENT_CONSTRUCTOR { apply_call(world, id, method, args)?; }
                else if !args.is_empty() { return Err("HumanoidBoneMap() takes no arguments".into()); }
            }
            Ok(id)
        }
        "MorphTargetMap" => {
            let id = world.add_component(MorphTargetMapComponent::new());
            if let Some(method) = ctor {
                if method != mms::POSITIONAL_COMPONENT_CONSTRUCTOR { apply_call(world, id, method, args)?; }
                else if !args.is_empty() { return Err("MorphTargetMap() takes no arguments".into()); }
            }
            Ok(id)
        }
        "RestAttachment" => match ctor {
            Some(mms::POSITIONAL_COMPONENT_CONSTRUCTOR) if args.len() == 2 => add!(RestAttachmentComponent::new(
                arg_component_ref(world, args, 0)?,
                arg_component_ref(world, args, 1)?,
            )),
            _ => Err("RestAttachment requires .new(anchor, target)".into()),
        },
        "SecondaryMotion" => add!(SecondaryMotionComponent::new()),
        "ReturnToRestWhenStill" => add!(ReturnToRestWhenStillComponent::new()),
        "SpringColliders" => add!(SpringCollidersComponent::new()),
        "SpringCollider" => match ctor {
            Some("sphere") => add!(SpringColliderComponent::sphere(
                arg_component_ref(world, args, 0)?,
                arg_f32(args, 1)?,
            )),
            Some("spheres") => add!(SpringColliderComponent::spheres(
                arg_component_ref_vec(world, args, 0)?,
                arg_f32(args, 1)?,
            )),
            _ => Err(
                "SpringCollider requires .sphere(target, radius) or .spheres(targets, radius)"
                    .into(),
            ),
        },
        "SpringBone" => match ctor {
            Some(mms::POSITIONAL_COMPONENT_CONSTRUCTOR) => add!(SpringBoneComponent::new(arg_str(args, 0)?)),
            Some("from_root") => add!(SpringBoneComponent::from_root(arg_component_ref(
                world, args, 0,
            )?)),
            _ => Err("SpringBone requires .new(\"stable_name\") or .from_root(selector)".into()),
        },
        "SpringJoint" => match ctor {
            Some(mms::POSITIONAL_COMPONENT_CONSTRUCTOR) => add!(SpringJointComponent::new(arg_component_ref(
                world, args, 0
            )?)),
            _ => Err("SpringJoint requires .new(\"node/path[0]\")".into()),
        },
        "RendererSettings" => {
            let c = match ctor {
                Some("msaa_off") => RendererSettingsComponent::msaa_off(),
                _ => RendererSettingsComponent::new(),
            };
            let id = world.add_component(c);
            // Builder calls (e.g. `.window_size(...)`) chained after the ctor go
            // through apply_call in spawn_tree's call-list pass. The non-`msaa_off`
            // path may pass through a builder name as the first ctor; route it.
            if let Some(method) = ctor {
                if method != "msaa_off" {
                    apply_call(world, id, method, args)?;
                }
            }
            Ok(id)
        }
        "RendererStats" => {
            let id = world.add_component(RendererStatsComponent::new());
            if let Some(method) = ctor {
                apply_call(world, id, method, args)?;
            }
            Ok(id)
        }
        "Text" => {
            let mut text = TextComponent::new("");
            if ctor == Some("sdf") {
                text = text.with_sdf(arg_bool(args, 0)?);
            }
            if ctor == Some("separate_glyphs") {
                text = text.with_separate_glyphs(arg_bool(args, 0)?);
            }
            add!(text)
        }
        "TextInput" => add!(TextInputComponent::new("")),
        "TextShadow" => {
            let id = world.add_component(TextShadowComponent::new());
            if let Some(method) = ctor {
                apply_call(world, id, method, args)?;
            }
            Ok(id)
        }
        "AvatarControl" => {
            let id = world.add_component(AvatarControlComponent::new());
            if let Some(method) = ctor {
                apply_call(world, id, method, args)?;
            }
            Ok(id)
        }
        "Editor" => {
            let id = world.add_component(EditorComponent::new());
            if let Some(method) = ctor {
                apply_call(world, id, method, args)?;
            }
            Ok(id)
        }
        "EditorUI" => {
            let id = world.add_component(EditorUIComponent::new());
            if let Some(method) = ctor {
                apply_call(world, id, method, args)?;
            }
            Ok(id)
        }
        "AssetPayload" => {
            let id = world.add_component(match ctor {
                Some(mms::POSITIONAL_COMPONENT_CONSTRUCTOR) => AssetPayloadComponent::new(arg_str(args, 0)?, arg_str(args, 1)?),
                _ => AssetPayloadComponent::new("", ""),
            });
            if let Some(method) = ctor {
                if method != mms::POSITIONAL_COMPONENT_CONSTRUCTOR {
                    apply_call(world, id, method, args)?;
                }
            }
            Ok(id)
        }
        "Router" => {
            let id = world.add_component(RouterComponent::new());
            if let Some(method) = ctor {
                apply_call(world, id, method, args)?;
            }
            Ok(id)
        }
        "Group" => add!(GroupComponent::new()),
        "Selectable" => match ctor {
            Some("off") => add!(SelectableComponent::off()),
            _ => add!(SelectableComponent::on()),
        },
        "Selection" => {
            let id = world.add_component(match ctor {
                Some("multiple") => SelectionComponent::multiple(),
                Some("optional") => SelectionComponent::optional(),
                _ => SelectionComponent::new(),
            });
            if let Some(method) = ctor {
                if method != "multiple" && method != "optional" {
                    apply_call(world, id, method, args)?;
                }
            }
            Ok(id)
        }
        "Option" => add!(OptionComponent::new()),
        "Toggle" => add!(match ctor {
            Some("on") => ToggleComponent::on(),
            _ => ToggleComponent::off(),
        }),
        "ObserverRouter" => {
            let id = world.add_component(SignalObserverRouterComponent::new());
            if let Some(method) = ctor {
                apply_call(world, id, method, args)?;
            }
            Ok(id)
        }
        "Serialize" => match ctor {
            Some("off") => add!(SerializeComponent::off()),
            _ => add!(SerializeComponent::on()),
        },
        "Scrolling" => match ctor {
            Some(mms::POSITIONAL_COMPONENT_CONSTRUCTOR) => add!(ScrollingComponent::new(
                arg_f32(args, 0)?,
                arg_f32(args, 1)?
            )),
            _ => add!(ScrollingComponent::new(0.1, 0.1)),
        },
        "HtmlElement" => {
            let c = match ctor {
                Some("div") => HtmlElementComponent::div(),
                Some("span") => HtmlElementComponent::span(),
                Some("body") => HtmlElementComponent::body(),
                Some("header") => HtmlElementComponent::header(),
                Some("p") => HtmlElementComponent::p(),
                Some("section") => HtmlElementComponent::new(ElementType::Section),
                Some("article") => HtmlElementComponent::new(ElementType::Article),
                Some("footer") => HtmlElementComponent::new(ElementType::Footer),
                Some("nav") => HtmlElementComponent::new(ElementType::Nav),
                Some("aside") => HtmlElementComponent::new(ElementType::Aside),
                Some("main") => HtmlElementComponent::new(ElementType::Main),
                Some("h1") => HtmlElementComponent::new(ElementType::H1),
                Some("h2") => HtmlElementComponent::new(ElementType::H2),
                Some("h3") => HtmlElementComponent::new(ElementType::H3),
                Some("h4") => HtmlElementComponent::new(ElementType::H4),
                Some("h5") => HtmlElementComponent::new(ElementType::H5),
                Some("h6") => HtmlElementComponent::new(ElementType::H6),
                _ => HtmlElementComponent::new(ElementType::Element),
            };
            add!(c)
        }
        "Style" => add!(StyleComponent::new()),
        "LayoutRoot" => {
            let mut layout = LayoutComponent::new(80.0);
            if !args.is_empty() {
                layout.set_available_width_dimension(arg_layout_length(args, 0)?);
            }
            add!(layout)
        }
        "Grabbable" => interaction_registry::create_grabbable(world, ctor, args),
        "Rider" => match ctor {
            Some("anchor") => add!(RiderComponent::new().anchor(arg_component_ref(
                world, args, 0
            )?)),
            _ => add!(RiderComponent::new()),
        },
        "Integrity" => {
            let mut integrity = crate::engine::ecs::component::IntegrityComponent::new();
            if ctor == Some("max") {
                integrity.max = arg_f32(args, 0)?.max(0.0);
                integrity.current = integrity.max;
            }
            add!(integrity)
        }
        "CollisionContext" => match ctor {
            Some("passthrough") => add!(
                crate::engine::ecs::component::CollisionContextComponent::new()
                    .passthrough(arg_bool(args, 0)?)
            ),
            Some("overlay") => add!(
                crate::engine::ecs::component::CollisionContextComponent::new()
                    .overlay(arg_bool(args, 0)?)
            ),
            Some("step_barrier") => add!(
                crate::engine::ecs::component::CollisionContextComponent::new()
                    .step_barrier(arg_bool(args, 0)?)
            ),
            _ => add!(crate::engine::ecs::component::CollisionContextComponent::new()),
        },
        "RaycastContext" => match ctor {
            Some("reach_zone") => add!(
                crate::engine::ecs::component::RaycastContextComponent::new()
                    .reach_zone(arg_component_ref(world, args, 0)?)
            ),
            _ => add!(crate::engine::ecs::component::RaycastContextComponent::new()),
        },
        "Room" => room_registry::create_room(world, ctor, args),
        "Path" => path_registry::create(world, ctor, args),
        "PathConstraint" => path_constraint_registry::create(world, ctor, args),
        "RoomGraph" => room_registry::create_graph(world, ctor, args),
        "Mountable" => match ctor {
            Some("entry_zone") => add!(MountableComponent::new().entry_zone(arg_component_ref(
                world, args, 0
            )?)),
            Some("carry") => add!(MountableComponent::new().carry()),
            _ => add!(MountableComponent::new()),
        },
        "Draggable" => match ctor {
            Some("parent") => add!(DraggableComponent::parent()),
            Some("off") => add!(DraggableComponent::off()),
            Some("on") => add!(DraggableComponent::on()),
            Some("target") => {
                add!(DraggableComponent::explicit(arg_component_ref(
                    world, args, 0
                )?))
            }
            Some("plane") => {
                add!(DraggableComponent::new().with_plane(parse_draggable_plane(args)?))
            }
            _ => add!(DraggableComponent::new()),
        },
        "Slider" => {
            let id = world.add_component(SliderComponent::new());
            if let Some(method) = ctor {
                apply_call(world, id, method, args)?;
            }
            Ok(id)
        }
        "Raycastable" => match ctor {
            Some("disabled") => add!(RaycastableComponent::disabled()),
            Some("drag_only") => add!(RaycastableComponent::drag_only()),
            Some("click_only") => add!(RaycastableComponent::click_only()),
            Some("enabled") => add!(RaycastableComponent::enabled()),
            Some(method @ ("drag_continuation" | "drag_mapping")) => {
                let id = world.add_component(RaycastableComponent::enabled());
                apply_call(world, id, method, args)?;
                Ok(id)
            }
            _ => add!(RaycastableComponent::enabled()),
        },
        "PoseCapture" => add!(PoseCaptureComponent::new()),
        "PoseCaptureLibrary" => {
            add!(PoseCaptureLibraryComponent::new(
                crate::engine::ecs::component::PoseTargetRef::Query("TODO".to_string())
            ))
        }
        "PoseCapturePose" => {
            add!(PoseCapturePoseComponent::new(
                arg_str(args, 0)?,
                crate::engine::ecs::component::PoseTargetRef::Query("TODO".to_string()),
                Vec::new()
            ))
        }
        "TextureFiltering" => match ctor {
            Some("linear") => add!(TextureFilteringComponent::linear()),
            Some("nearest_magnification") => {
                add!(TextureFilteringComponent::nearest_magnification())
            }
            Some("nearest") => add!(TextureFilteringComponent::nearest()),
            _ => add!(TextureFilteringComponent::linear()),
        },
        "Texture" => match ctor {
            Some("render_image") => add!(TextureComponent::render_image(arg_str(args, 0)?)),
            Some("camera") => {
                let selector = camera_capture_selector(world, args)?;
                add!(TextureComponent::render_image(selector))
            }
            Some("with_uri") | Some("uri") => add!(TextureComponent::with_uri(arg_str(args, 0)?)),
            Some("from_png") => add!(TextureComponent::from_png(arg_str(args, 0)?)),
            Some("from_dds") => add!(TextureComponent::from_dds(arg_str(args, 0)?)),
            _ => add!(TextureComponent::unresolved()),
        },
        "Transition" => {
            let id = world.add_component(TransitionComponent::new());
            if let Some(method) = ctor {
                apply_call(world, id, method, args)?;
            }
            Ok(id)
        }
        "UV" => {
            let id = world.add_component(UVComponent::new());
            if let Some(method) = ctor {
                apply_call(world, id, method, args)?;
            }
            Ok(id)
        }
        "Clock" => {
            let mut c = ClockComponent::new();
            if let Some("bpm") = ctor {
                c = c.with_bpm(arg_f32(args, 0)? as f64);
            }
            add!(c)
        }
        "Animation" | "Keyframe" => Err(format!(
            "legacy {type_name} evaluation is unsupported: executable animation requires the RuntimeSpec runtime (use RuntimeSpecSession)"
        )),
        "NormalVis" => {
            let mut c = NormalVisualisationComponent::new();
            if let Some("thickness") = ctor {
                c = c.with_thickness(arg_f32(args, 0)?);
            }
            add!(c)
        }
        "TransparentCutout" => match ctor {
            Some("disabled") => add!(TransparentCutoutComponent::new().with_enabled(false)),
            _ => add!(TransparentCutoutComponent::new()),
        },
        "LightQuantization" => match ctor {
            Some("steps") => add!(LightQuantizationComponent::steps(arg_f32(args, 0)?)),
            _ => add!(LightQuantizationComponent::new()),
        },
        "ToonOutline" => {
            let id = world.add_component(ToonOutlineComponent::new());
            if let Some(method) = ctor {
                apply_call(world, id, method, args)?;
            }
            Ok(id)
        }
        "Bounds" => {
            let (min, max) = match ctor {
                Some("aabb") => (arg_f32_arr::<3>(args, 0)?, arg_f32_arr::<3>(args, 1)?),
                _ => ([0.0; 3], [0.0; 3]),
            };
            add!(BoundsComponent::new(Aabb { min, max }))
        }
        "Mesh" => match ctor {
            Some(mms::POSITIONAL_COMPONENT_CONSTRUCTOR) => add!(MeshComponent::new(arg_str(args, 0)?)),
            _ => add!(MeshComponent::new("")),
        },
        "Mirror" => add!(super::mirror_binding::construct(ctor,args)?),
        "Ragdoll" => add!(super::ragdoll_binding::construct(ctor, args)?),
        "CubeCamera" => add!(super::cube_camera_binding::construct(ctor, args)?),
        "GestureCoordType" => match ctor {
            Some("screen_space_1d_slider") => {
                add!(GestureCoordTypeComponent::screen_space_1d_slider())
            }
            Some("world_plane") => add!(GestureCoordTypeComponent::world_plane()),
            _ => add!(GestureCoordTypeComponent::world_plane()),
        },
        "Zone" => {
            let zone = match ctor {
                Some("cube") => ZoneComponent::cube(arg_f32_arr::<3>(args, 0)?),
                Some("sphere") => ZoneComponent::sphere(arg_f32(args, 0)?),
                Some("capsule_y") => {
                    ZoneComponent::capsule_y(arg_f32(args, 0)?, arg_f32(args, 1)?)
                }
                _ => return Err("Zone requires .cube(...), .sphere(...), or .capsule_y(...)".into()),
            };
            let id = world.add_component(zone);
            Ok(id)
        }
        "Collidable" => {
            let collidable = match ctor {
                Some("static") => CollidableComponent::static_(),
                Some("slide") => CollidableComponent::slide(),
                Some("sensor") => CollidableComponent::sensor(),
                Some("obstacle") => CollidableComponent::obstacle(),
                _ => {
                    return Err(
                        "Collidable requires .static(), .slide(), .sensor() or .obstacle()".into(),
                    );
                }
            };
            Ok(world.add_component(collidable))
        }
        "RaycastableShape" => {
            let shape = match ctor {
                Some("aabb") => RaycastableShapeType::Aabb,
                Some("cone") => RaycastableShapeType::Cone,
                Some("ring_2d") => RaycastableShapeType::Ring2D,
                Some("circle_2d") => RaycastableShapeType::Circle2D,
                Some("quad_2d") => RaycastableShapeType::Quad2D,
                Some("triangle_2d") => RaycastableShapeType::Triangle2D,
                Some("tetrahedron") => RaycastableShapeType::Tetrahedron,
                Some("box") => RaycastableShapeType::Box,
                _ => RaycastableShapeType::InferFromBaseMesh,
            };
            add!(RaycastableShapeComponent::new(shape))
        }
        "Acceleration" => {
            let id = world.add_component(crate::engine::ecs::component::AccelerationComponent::default());
            if let Some(method) = ctor {
                apply_call(world, id, method, args)?;
            }
            Ok(id)
        }
        "Spring" => ground_spring_registry::construct(world, ctor, args),
        "ProjectileImpact" => {
            let mut c = crate::engine::ecs::component::ProjectileImpactComponent::default();
            if ctor == Some("target") {
                c.target_radius = arg_f32(args, 0)?;
                if !c.target_radius.is_finite() || c.target_radius < 0.0 {
                    return Err("ProjectileImpact.target requires a finite nonnegative radius".into());
                }
            }
            add!(c)
        }
        "PointerLock" => {
            let id = world.add_component(crate::engine::ecs::component::PointerLockComponent::new());
            if let Some(method) = ctor {
                apply_call(world, id, method, args)?;
            }
            Ok(id)
        }
        "Gravity" => {
            let id = world.add_component(GravityComponent::new());
            if let Some(method) = ctor {
                apply_call(world, id, method, args)?;
            }
            Ok(id)
        }
        "SignalRouteUpward" => match ctor {
            Some(mms::POSITIONAL_COMPONENT_CONSTRUCTOR) => add!(SignalRouteUpwardComponent::new(
                arg_str(args, 0)?,
                arg_str(args, 1)?
            )),
            _ => add!(SignalRouteUpwardComponent::default()),
        },
        "AvatarBodyYaw" => {
            let id = world.add_component(AvatarBodyYawComponent::new());
            if let Some(method) = ctor {
                apply_call(world, id, method, args)?;
            }
            Ok(id)
        }
        "Raycast" => match ctor {
            Some("continuous") => add!(RayCastComponent::continuous()),
            Some("event_driven") => add!(RayCastComponent::event_driven()),
            _ => add!(RayCastComponent::event_driven()),
        },
        "MusicNote" => {
            let pitch = match ctor {
                Some("a") | Some("b") | Some("c") | Some("d") | Some("e") | Some("f")
                | Some("g") => ctor.unwrap(),
                _ => "a",
            };
            let octave = arg_f32(args, 0)? as u16;
            let duration = arg_f32(args, 1)?;
            let note = match pitch {
                "a" => MusicNote::a(octave, duration),
                "b" => MusicNote::b(octave, duration),
                "c" => MusicNote::c(octave, duration),
                "d" => MusicNote::d(octave, duration),
                "e" => MusicNote::e(octave, duration),
                "f" => MusicNote::f(octave, duration),
                "g" => MusicNote::g(octave, duration),
                _ => MusicNote::default(),
            };
            let mut mn = MusicNoteComponent::new(note);
            // Optional 3rd positional arg: target audio source ref/query.
            if let Ok(v) = arg(args, 2) {
                if let Ok(src) = value_to_component_ref(world, v) {
                    mn.target_source = Some(src);
                }
            }
            add!(mn)
        }
        "AudioOutput" => match ctor {
            Some("off") => add!(AudioOutputComponent::off()),
            Some("flat") => add!(AudioOutputComponent::flat()),
            Some("range") => {
                let mut output = AudioOutputComponent::new();
                output.set_range(arg_f32(args, 0)?, arg_f32(args, 1)?)?;
                add!(output)
            }
            _ => add!(AudioOutputComponent::new()),
        },
        "AudioObserver" => match ctor {
            Some("off") => add!(AudioObserverComponent::off()),
            _ => add!(AudioObserverComponent::new()),
        },
        "HapticActuator" => {
            use crate::engine::ecs::component::{HapticActuatorComponent, HapticDeviceSelector};
            let device = match ctor {
                None | Some("default") => HapticDeviceSelector::Number(0),
                Some("device_number") => {
                    let index = arg_f32(args, 0)?;
                    if !index.is_finite() || index < 0.0 || index.fract() != 0.0 {
                        return Err("HapticActuator.device_number(index) requires a non-negative integer".into());
                    }
                    HapticDeviceSelector::Number(index as usize)
                }
                Some("device") => HapticDeviceSelector::Id(arg_str(args, 0)?.to_string()),
                Some(other) => return Err(format!("unknown HapticActuator constructor '.{other}'")),
            };
            add!(HapticActuatorComponent { device })
        }
        "AudioInput" => match ctor {
            None | Some("default") => add!(AudioInputComponent::new()),
            Some("device_number") => {
                let index = arg_f32(args, 0)?;
                if !index.is_finite() || index < 0.0 || index.fract() != 0.0 { return Err("AudioInput.device_number(index) requires a non-negative integer".into()); }
                add!(AudioInputComponent::device_number(index as usize))
            }
            Some(other) => Err(format!("unknown AudioInput constructor '.{other}'")),
        },
        "AudioStream" => match ctor {
            None | Some("default") => add!(AudioStreamComponent::new()),
            Some("voice_loopback") => {
                let input = arg_component_ref(world, args, 0)?;
                if let Some(input_id) = resolve_component_ref(world, &input) {
                    if world
                        .get_component_by_id_as::<AudioInputComponent>(input_id)
                        .is_none()
                    {
                        return Err(
                            "AudioStream.voice_loopback(input) requires an AudioInput component"
                                .into(),
                        );
                    }
                }
                add!(AudioStreamComponent::voice_loopback(input))
            }
            Some("voice") => {
                let peer = arg_f32(args, 0)?;
                if !peer.is_finite() || peer < 1.0 || peer.fract() != 0.0 {
                    return Err("AudioStream.voice(peer_id) requires a session peer id (1 or more)".into());
                }
                add!(AudioStreamComponent::voice(peer as u32))
            }
            Some(other) => Err(format!("unknown AudioStream constructor '.{other}'")),
        },
        "VoiceChat" => match ctor {
            Some("from") => {
                let input = arg_component_ref(world, args, 0)?;
                if let Some(input_id) = resolve_component_ref(world, &input) {
                    if world
                        .get_component_by_id_as::<AudioInputComponent>(input_id)
                        .is_none()
                    {
                        return Err("VoiceChat.from(input) requires an AudioInput component".into());
                    }
                }
                add!(VoiceChatComponent::from(input))
            }
            None | Some("default") => Err("VoiceChat requires .from(audio_input)".into()),
            Some(other) => Err(format!("unknown VoiceChat constructor '.{other}'")),
        },
        "Amplitude" => match ctor {
            Some("rolling_window") => add!(AmplitudeComponent::rolling_window(arg_f32(args, 0)?)?),
            None | Some("default") => add!(AmplitudeComponent::default()),
            Some(other) => Err(format!("unknown Amplitude constructor '.{other}'")),
        },
        "VolumeNormalization" => match ctor {
            Some("from") => {
                let source = arg_component_ref(world, args, 0)?;
                if let Some(source_id) = resolve_component_ref(world, &source) {
                    if world
                        .get_component_by_id_as::<AmplitudeComponent>(source_id)
                        .is_none()
                    {
                        return Err(
                            "VolumeNormalization.from(source) requires an Amplitude component"
                                .into(),
                        );
                    }
                }
                add!(VolumeNormalizationComponent::from(source))
            }
            None | Some("default") => Err("VolumeNormalization requires .from(amplitude)".into()),
            Some(other) => Err(format!("unknown VolumeNormalization constructor '.{other}'")),
        },
        "AudioGain" => {
            add!(AudioGainComponent::new(arg_f32(args, 0)?))
        }
        "AudioBandPassFilter" => {
            add!(AudioBandPassFilterComponent::new(
                arg_f32(args, 0)?,
                arg_f32(args, 1)?,
                arg_f32(args, 2)?,
            ))
        }
        "AudioLimiter" => {
            add!(AudioLimiterComponent::new(
                arg_f32(args, 0)?,
                arg_f32(args, 1)?,
                arg_f32(args, 2)?,
            ))
        }
        "AudioOscillator" => {
            let kind = match ctor {
                Some("sin") => OscillatorType::Sin,
                Some("triangle") => OscillatorType::Triangle,
                Some("square") => OscillatorType::Square,
                Some("square_3") => OscillatorType::Square3,
                Some("saw") => OscillatorType::Saw,
                Some("noise") => OscillatorType::Noise,
                Some("drum") => OscillatorType::Drum,
                _ => OscillatorType::Sin,
            };
            add!(AudioOscillatorComponent::single(AudioOscillator::new(kind)))
        }
        "AudioClip" => {
            // Cloning is a *method* on a live AudioClip handle, not a
            // ctor — see `eval_method_call` + `HostCallKind::AudioClipInstance`.
            //
            // Constructor variants accept the URI as positional arg 0. The
            // ctor name (`wav`/`opus`/`ogg`/`mp3`/`flac`, or AudioClip(uri)) is purely
            // documentation — codec is detected from the file by the
            // decode pipeline. `latched`/`one_shot` flip the trigger mode.
            let uri = arg_str(args, 0).unwrap_or("").to_string();
            let mut c = match ctor {
                None => AudioClipComponent::from_lod(),
                Some(_) => AudioClipComponent::new(uri),
            };
            match ctor {
                Some("one_shot") => c = c.with_trigger_mode(AudioTriggerMode::OneShot),
                Some("latched") => c = c.with_trigger_mode(AudioTriggerMode::Latched),
                _ => {}
            }
            add!(c)
        }
        "IKChain" => {
            let solver = match ctor {
                Some("aim_constraint") => IKSolver::AimConstraint {
                    offset_yaw: arg_f32(args, 0)?,
                    copy_position: arg_bool(args, 1).unwrap_or(false),
                    target_position_offset: arg_f32_arr::<3>(args, 2).unwrap_or([0.0, 0.0, 0.0]),
                },
                Some("two_bone_ik") => {
                    use slotmap::Key;
                    IKSolver::TwoBoneIK {
                        // root_joint_id and mid_joint_id are runtime-wired by
                        // AvatarControlSystem; MMS-authored TwoBoneIK chains are
                        // not currently supported (would need name resolution).
                        root_joint_id: ComponentId::null(),
                        mid_joint_id: ComponentId::null(),
                        pole_direction: arg_f32_arr::<3>(args, 0)?,
                        copy_end_rotation: arg_bool(args, 1)?,
                    }
                }
                Some("fabrik") => IKSolver::Fabrik {
                    max_iterations: arg_f32(args, 0)? as u32,
                    tolerance: arg_f32(args, 1)?,
                    target_position_offset: arg_f32_arr::<3>(args, 2).unwrap_or([0.0, 0.0, 0.0]),
                },
                _ => IKSolver::AimConstraint {
                    offset_yaw: 0.0,
                    copy_position: false,
                    target_position_offset: [0.0, 0.0, 0.0],
                },
            };
            // target_id and end_effector_id are runtime-wired by AvatarControlSystem;
            // pass a sentinel for now.
            use slotmap::Key;
            let sentinel = ComponentId::null();
            add!(IKChainComponent::new(solver, sentinel, sentinel))
        }
        "TransformGizmo" => {
            let id = world.add_component(TransformGizmoComponent::new());
            if let Some(method) = ctor {
                apply_call(world, id, method, args)?;
            }
            Ok(id)
        }
        "TransformGizmoTranslate" => add!(TransformGizmoTranslateComponent::new(parse_gizmo_axis(
            ctor
        ))),
        "TransformGizmoTranslatePlane" => add!(TransformGizmoTranslatePlaneComponent::new(
            parse_gizmo_plane(ctor)
        )),
        "TransformGizmoRotate" => add!(TransformGizmoRotateComponent::new(parse_gizmo_axis(ctor))),
        "TransformGizmoScale" => add!(TransformGizmoScaleComponent::new(parse_gizmo_axis(ctor))),
        "Data" => {
            add!(DataComponent::new())
        }
        other => Err(format!("unknown component type: '{other}'")),
    }
}

fn apply_named_assignment(
    world: &mut World,
    id: ComponentId,
    name: &str,
    val: &Value,
) -> Result<(), String> {
    if let Some(style) = world.get_component_by_id_as_mut::<StyleComponent>(id) {
        match name {
            "background_color" => {
                style.background_color = Some(val_as_f32_array::<4>(val)?);
                return Ok(());
            }
            "background_z" => {
                style.background_z = Some(val_as_f32(val)?);
                return Ok(());
            }
            "color" => {
                style.color = Some(val_as_f32_array::<4>(val)?);
                return Ok(());
            }
            _ => {}
        }
    }

    if let Some(data) = world.get_component_by_id_as_mut::<DataComponent>(id) {
        data.insert(
            name.to_string(),
            match val {
                Value::String(s) => DataValue::Text(s.clone()),
                Value::Bool(b) => DataValue::Bool(*b),
                Value::Number(n) => DataValue::Integer(*n as i64),
                _ => DataValue::Text(format!("{val:?}")),
            },
        );
        return Ok(());
    }

    if name == "root"
        && world
            .get_component_by_id_as::<SelectionComponent>(id)
            .is_some()
    {
        let src = value_to_component_ref(world, val)?;
        if let Some(selection) = world.get_component_by_id_as_mut::<SelectionComponent>(id) {
            selection.target_root_source = Some(src);
        }
        return Ok(());
    }

    if name == "visual_feedback"
        && world
            .get_component_by_id_as::<SelectionComponent>(id)
            .is_some()
    {
        let enabled = val_as_bool(val)?;
        if let Some(selection) = world.get_component_by_id_as_mut::<SelectionComponent>(id) {
            selection.visual_feedback = enabled;
        }
        return Ok(());
    }

    if let Some(router) = world.get_component_by_id_as_mut::<RouterComponent>(id) {
        match name {
            "target" => {
                router.target_name = Some(val_as_str(val)?.to_string());
            }
            "ignore" => {
                let Value::Array(items) = val else {
                    return Err(format!("expected array for Router.ignore, got {val:?}"));
                };
                router.ignore_names = items
                    .iter()
                    .map(val_as_str)
                    .collect::<Result<Vec<_>, _>>()?
                    .into_iter()
                    .map(str::to_string)
                    .collect();
            }
            _ => {}
        }
        return Ok(());
    }

    if let Some(t) = world.get_component_by_id_as_mut::<TransformComponent>(id) {
        if name == "rotation" {
            let arr = val_as_f32_array::<3>(val)?;
            *t = t.clone().with_rotation_euler(arr[0], arr[1], arr[2]);
        }
        return Ok(());
    }
    println!("[registry] unhandled named assignment '{name}' on component {id:?}");
    Ok(())
}

fn apply_call(
    world: &mut World,
    id: ComponentId,
    method: &str,
    args: &[Value],
) -> Result<(), String> {
    if let Some(grabbable) = world.get_component_by_id_as_mut::<GrabbableComponent>(id) {
        match method {
            "to_hand" => grabbable.to_hand = arg_bool(args, 0)?,
            "tool" => grabbable.tool = arg_bool(args, 0)?,
            "while_mounted" => grabbable.while_mounted = arg_bool(args, 0)?,
            "attachment_index" => grabbable.attachment_index = Some(interaction_registry::attachment_index(args)?),
            "hand_offset" => {
                let offset = arg_f32_arr::<3>(args, 0)?;
                if !offset.iter().all(|v| v.is_finite()) {
                    return Err("Grabbable.hand_offset requires finite values".into());
                }
                grabbable.hand_offset = offset;
            }
            _ => {}
        }
        return Ok(());
    }

    if let Some(output) = world.get_component_by_id_as_mut::<AudioOutputComponent>(id) {
        return match (method, args.len()) {
            ("range", 2) => output.set_range(arg_f32(args, 0)?, arg_f32(args, 1)?),
            _ => Ok(()),
        };
    }

    if let Some(fit) = world
        .get_component_by_id_as_mut::<TransformOperatorComponent>(id)
        .and_then(|operator| operator.fit_settings_mut())
    {
        return match (method, args.len()) {
            ("shrink_only", 0) => {
                fit.shrink_only = true;
                Ok(())
            }
            ("on_top", 0) => {
                fit.on_top = true;
                Ok(())
            }
            _ => Err(format!("TOP.fit does not support builder {method:?} with {} arguments", args.len())),
        };
    }
    if let Some(hinge) = world
        .get_component_by_id_as_mut::<TransformOperatorComponent>(id)
        .and_then(|operator| operator.hinge_settings_mut())
    {
        return match (method, args.len()) {
            ("limits", 2) => hinge.set_limits(arg_f32(args, 0)?, arg_f32(args, 1)?),
            ("initial_angle", 1) => hinge.set_angle(arg_f32(args, 0)?).map(|_| ()),
            ("steered", 0) => {
                hinge.set_steered(true);
                Ok(())
            }
            _ => Err(format!("TOP.hinge does not support builder {method:?} with {} arguments", args.len())),
        };
    }
    if world
        .get_component_by_id_as::<TransformOperatorComponent>(id)
        .and_then(|operator| operator.sample_translation_settings())
        .is_some()
    {
        match method {
            "source" | "root" => {
                let source = arg_component_ref(world, args, 0)?;
                let settings = world
                    .get_component_by_id_as_mut::<TransformOperatorComponent>(id)
                    .unwrap()
                    .sample_translation_settings_mut()
                    .unwrap();
                if method == "source" {
                    settings.source = Some(source);
                } else {
                    settings.root_source = Some(source);
                }
            }
            "axes" => {
                let axes =
                    crate::engine::ecs::component::transform_operator::TranslationAxes::parse(
                        arg_str(args, 0)?,
                    )?;
                world
                    .get_component_by_id_as_mut::<TransformOperatorComponent>(id)
                    .unwrap()
                    .sample_translation_settings_mut()
                    .unwrap()
                    .axes = axes;
            }
            _ => {
                return Err(format!(
                    "TOP.sample_translation does not support builder {method:?}"
                ));
            }
        }
        return Ok(());
    }
    if world
        .get_component_by_id_as::<TransformOperatorComponent>(id)
        .and_then(|operator| operator.fork_trs_settings())
        .is_some()
    {
        use crate::engine::ecs::component::transform_operator::{
            TransformChannel, TransformQuatOp, TransformVec3Op,
        };
        match method {
            "drop" | "pass" => {
                let channel = TransformChannel::parse(arg_str(args, 0)?)?;
                world
                    .get_component_by_id_as_mut::<TransformOperatorComponent>(id)
                    .and_then(|operator| operator.fork_trs_settings_mut())
                    .unwrap()
                    .set_channel(channel, method == "drop");
            }
            "smooth" => {
                let channel = TransformChannel::parse(arg_str(args, 0)?)?;
                let factor = arg_f32(args, 1)?;
                if !factor.is_finite() || factor < 0.0 {
                    return Err("TOP.smooth requires a finite non-negative smoothing factor".into());
                }
                let fork = world
                    .get_component_by_id_as_mut::<TransformOperatorComponent>(id)
                    .and_then(|operator| operator.fork_trs_settings_mut())
                    .unwrap();
                if channel == TransformChannel::Rotation {
                    fork.push_rotation(TransformQuatOp::TemporalFilter {
                        smoothing_factor: factor,
                    });
                } else {
                    fork.push_vec3(
                        channel,
                        TransformVec3Op::TemporalSmooth {
                            smoothing_factor: factor,
                        },
                    )?;
                }
            }
            "sample_ancestor" => {
                let channel = TransformChannel::parse(arg_str(args, 0)?)?;
                let skip = arg_u32(args, 1)? as usize;
                let fork = world
                    .get_component_by_id_as_mut::<TransformOperatorComponent>(id)
                    .and_then(|operator| operator.fork_trs_settings_mut())
                    .unwrap();
                if channel == TransformChannel::Rotation {
                    fork.push_rotation(TransformQuatOp::SampleAncestorRotation { skip });
                } else if channel == TransformChannel::Translation {
                    fork.push_vec3(channel, TransformVec3Op::SampleAncestorTranslation { skip })?;
                } else {
                    return Err(
                        "TOP.sample_ancestor supports translation or rotation, not scale".into(),
                    );
                }
            }
            "extract_yaw" => world
                .get_component_by_id_as_mut::<TransformOperatorComponent>(id)
                .and_then(|operator| operator.fork_trs_settings_mut())
                .unwrap()
                .push_rotation(TransformQuatOp::ExtractYaw),
            "yaw_follow" => {
                let threshold = arg_f32(args, 0)?;
                let rate = arg_f32(args, 1)?;
                if !threshold.is_finite() || !rate.is_finite() || threshold < 0.0 || rate < 0.0 {
                    return Err(
                        "TOP.yaw_follow requires finite non-negative threshold and rate".into(),
                    );
                }
                world
                    .get_component_by_id_as_mut::<TransformOperatorComponent>(id)
                    .and_then(|operator| operator.fork_trs_settings_mut())
                    .unwrap()
                    .push_rotation(TransformQuatOp::YawFollow {
                        threshold,
                        rate,
                        initial_yaw: 0.0,
                        forward_plus_z: false,
                    });
            }
            "initial_yaw" | "forward_plus_z" => {
                let yaw = if method == "initial_yaw" {
                    Some(arg_f32(args, 0)?)
                } else {
                    None
                };
                let forward = if method == "forward_plus_z" {
                    Some(arg_bool(args, 0)?)
                } else {
                    None
                };
                if yaw.is_some_and(|v| !v.is_finite()) {
                    return Err("TOP.initial_yaw requires a finite angle".into());
                }
                let fork = world
                    .get_component_by_id_as_mut::<TransformOperatorComponent>(id)
                    .and_then(|operator| operator.fork_trs_settings_mut())
                    .unwrap();
                let Some(TransformQuatOp::YawFollow {
                    initial_yaw,
                    forward_plus_z,
                    ..
                }) = fork.rotation_ops.last_mut()
                else {
                    return Err(format!(
                        "TOP.{method} requires a preceding yaw_follow operation"
                    ));
                };
                if let Some(yaw) = yaw {
                    *initial_yaw = yaw;
                }
                if let Some(forward) = forward {
                    *forward_plus_z = forward;
                }
            }
            _ => {
                return Err(format!(
                    "TOP fork operator does not support builder {method:?}"
                ));
            }
        }
        return Ok(());
    }
    if world
        .get_component_by_id_as::<SliderComponent>(id)
        .is_some()
    {
        let current = world
            .get_component_by_id_as::<SliderComponent>(id)
            .unwrap()
            .clone();
        let updated = match method {
            "range" => current.range(arg_f32(args, 0)?, arg_f32(args, 1)?)?,
            "step" => current.with_step(arg_f32(args, 0)?)?,
            "value" => current.with_value(arg_f32(args, 0)?)?,
            "width" => current.with_width(arg_f32(args, 0)?)?,
            "disabled" => current.with_disabled(arg_bool(args, 0)?),
            "track" => current.with_track(arg_component_ref(world, args, 0)?),
            "thumb" => current.with_thumb(arg_component_ref(world, args, 0)?),
            _ => return Err(format!("Slider: unknown builder '{method}'")),
        };
        *world
            .get_component_by_id_as_mut::<SliderComponent>(id)
            .unwrap() = updated;
        return Ok(());
    }
    if let Some(component) = world.get_component_by_id_as::<ToonOutlineComponent>(id) {
        let component = component.clone();
        let updated = match method {
            "width" => component.with_width(arg_f32(args, 0)?),
            "color" => component.with_color(arg_f32_arr::<4>(args, 0)?),
            "excluding_renderables" => {
                component.with_excluded_renderables(arg_component_ref_vec(world, args, 0)?)
            }
            "for_matching" => component.with_matching_rule(
                arg_component_ref(world, args, 0)?,
                toon_outline_override_arg(args, 1)?,
            ),
            _ => return Err(format!("ToonOutline: unknown builder '{method}'")),
        };
        *world
            .get_component_by_id_as_mut::<ToonOutlineComponent>(id)
            .unwrap() = updated;
        return Ok(());
    }
    if world
        .get_component_by_id_as::<AmbientOcclusionComponent>(id)
        .is_some()
    {
        let value = if args.is_empty() { None } else { Some(arg_f32(args, 0)?) };
        return world
            .get_component_by_id_as_mut::<AmbientOcclusionComponent>(id)
            .unwrap()
            .apply_builder(method, value);
    }
    if let Some(component) = world.get_component_by_id_as_mut::<RefractionComponent>(id) {
        component.apply_builder(method, arg_f32(args, 0)?)?;
        return Ok(());
    }
    if world
        .get_component_by_id_as::<crate::engine::ecs::component::LodComponent>(id)
        .is_some()
    {
        let value = arg_f32(args, 0)?;
        return world
            .get_component_by_id_as_mut::<crate::engine::ecs::component::LodComponent>(id)
            .unwrap()
            .apply_builder(method, value);
    }
    if let Some(component) = world.get_component_by_id_as_mut::<RoughTransmissionComponent>(id) {
        component.apply_builder(method, arg_f32(args, 0)?)?;
        return Ok(());
    }
    if world
        .get_component_by_id_as::<ImplicitSurfaceComponent>(id)
        .is_some()
        || world
            .get_component_by_id_as::<ImplicitSphereComponent>(id)
            .is_some()
        || world
            .get_component_by_id_as::<crate::engine::ecs::component::DestroyableComponent>(id)
            .is_some()
        || world
            .get_component_by_id_as::<crate::engine::ecs::component::DamageComponent>(id)
            .is_some()
        || world
            .get_component_by_id_as::<crate::engine::ecs::component::BlastableComponent>(id)
            .is_some()
        || world
            .get_component_by_id_as::<crate::engine::ecs::component::PushableComponent>(id)
            .is_some()
    {
        return geometry_registry::apply(world, id, method, args);
    }
    if world
        .get_component_by_id_as::<crate::engine::ecs::component::MultiplayerSessionComponent>(id)
        .is_some()
    {
        return multiplayer_registry::apply(world, id, method, args);
    }
    if world
        .get_component_by_id_as::<crate::engine::ecs::component::MotionBlendComponent>(id)
        .is_some()
        || world
            .get_component_by_id_as::<crate::engine::ecs::component::MotionProbeComponent>(id)
            .is_some()
    {
        return motion_blend_registry::apply(world, id, method, args);
    }
    if world
        .get_component_by_id_as::<crate::engine::ecs::component::ReplicatedComponent>(id)
        .is_some()
    {
        return replicated_registry::apply(world, id, method, args);
    }
    if world
        .get_component_by_id_as::<crate::engine::ecs::component::MediaPipeTrackingComponent>(id)
        .is_some()
    {
        return mediapipe_tracking_registry::apply(world, id, method, args);
    }
    if world
        .get_component_by_id_as::<crate::engine::ecs::component::ActorComponent>(id)
        .is_some()
    {
        return actor_registry::apply(world, id, method, args);
    }
    if world
        .get_component_by_id_as::<XREyeTrackingComponent>(id)
        .is_some()
        || world
            .get_component_by_id_as::<XREyeTrackingHtcComponent>(id)
            .is_some()
        || world
            .get_component_by_id_as::<VRChatOSCEyeTrackingComponent>(id)
            .is_some()
        || world
            .get_component_by_id_as::<HTCEyeTrackingComponent>(id)
            .is_some()
        || world
            .get_component_by_id_as::<MediaPipeEyeTrackingComponent>(id)
            .is_some()
        || (matches!(method, "idle_blink" | "blink_interval" | "blink_duration")
            && world
                .get_component_by_id_as::<AvatarControlComponent>(id)
                .is_some())
    {
        return eye_tracking_registry::apply(world, id, method, args);
    }
    if world
        .get_component_by_id_as::<DraggableComponent>(id)
        .is_some()
    {
        let target_source = (method == "target")
            .then(|| arg_component_ref(world, args, 0))
            .transpose()?;
        let draggable = world
            .get_component_by_id_as_mut::<DraggableComponent>(id)
            .expect("draggable checked above");
        match method {
            "plane" => draggable.plane = parse_draggable_plane(args)?,
            "target" => {
                let source = target_source.expect("target source parsed above");
                draggable.target = crate::engine::ecs::component::DraggableTarget::Explicit(source);
                draggable.target_id = None;
                draggable.target_was_bound = false;
            }
            _ => {}
        }
        return Ok(());
    }

    if world
        .get_component_by_id_as::<PointerComponent>(id)
        .is_some()
    {
        return pointer_registry::apply(world, id, method, args);
    }

    if let Some(hand) = world.get_component_by_id_as_mut::<XRHandComponent>(id) {
        if method == "emote_wheel" {
            hand.emote_wheel_enabled = arg_bool(args, 0)?;
        }
        if method == "external" {
            hand.externally_driven = arg_bool(args, 0)?;
            hand.pose_valid = hand.externally_driven;
        }
        if method == "external_pose" {
            use crate::engine::ecs::component::ControllerPoseSource;
            hand.external_pose_source = match arg_str(args, 0)? {
                "Aim" => ControllerPoseSource::ControllerAim,
                "Grip" => ControllerPoseSource::ControllerGrip,
                "GripAim" => ControllerPoseSource::ControllerGripAim,
                "WristPalm" => ControllerPoseSource::WristPalm,
                other => {
                    return Err(format!(
                        "XRHand.external_pose: expected Aim, Grip, GripAim or WristPalm, \
                         got {other:?}"
                    ));
                }
            };
        }
        if method == "laser" {
            hand.laser = true;
        }
        return Ok(());
    }

    if let Some(fit_bounds) = world.get_component_by_id_as_mut::<FitBoundsComponent>(id) {
        match method {
            "renderable_only" => fit_bounds.mode = FitBoundsMode::RenderableOnly,
            "layout_aware" => fit_bounds.mode = FitBoundsMode::LayoutAware,
            "to" => {
                fit_bounds.target = FitBoundsTarget::ExplicitBounds;
                fit_bounds.target_bounds = val_as_f32_array::<6>(&Value::Array(args.to_vec()))?;
            }
            "to_container" => fit_bounds.target = FitBoundsTarget::ParentPaddingBox,
            _ => {}
        }
        return Ok(());
    }

    if let Some(layout_bounds) = world.get_component_by_id_as_mut::<LayoutBoundsComponent>(id) {
        match method {
            "content_box" => {
                layout_bounds.content_local = crate::engine::graphics::bounds::Aabb {
                    min: val_as_f32_array::<3>(&args[0])?,
                    max: val_as_f32_array::<3>(&args[1])?,
                }
            }
            "padding_box" => {
                layout_bounds.padding_local = crate::engine::graphics::bounds::Aabb {
                    min: val_as_f32_array::<3>(&args[0])?,
                    max: val_as_f32_array::<3>(&args[1])?,
                }
            }
            _ => {}
        }
        return Ok(());
    }

    if let Some(pc) = world.get_component_by_id_as_mut::<PoseCaptureComponent>(id) {
        match method {
            "with_label" | "label" => pc.label = Some(arg_str(args, 0)?.to_string()),
            "with_asset_name" | "asset_name" => {
                let asset_name = arg_str(args, 0)?;
                if !crate::engine::ecs::component::is_valid_pose_asset_name(asset_name) {
                    return Err(
                        "PoseCapture asset_name must contain only ASCII letters, digits, '_' or '-'"
                            .to_string(),
                    );
                }
                pc.asset_name = Some(asset_name.to_string());
            }
            _ => {}
        }
        return Ok(());
    }

    if let Some(pose) = world.get_component_by_id_as_mut::<PoseCapturePoseComponent>(id) {
        match method {
            "joint" => {
                let entry = crate::engine::ecs::component::PoseBoneEntry {
                    query: arg_str(args, 0)?.to_string(),
                    translation: val_as_f32_array::<3>(arg(args, 1)?)?,
                    rotation: val_as_f32_array::<4>(arg(args, 2)?)?,
                    scale: val_as_f32_array::<3>(arg(args, 3)?)?,
                };
                pose.push_joint(entry)?;
            }
            _ => {}
        }
        return Ok(());
    }

    // Transform builders
    if let Some(t) = world.get_component_by_id_as_mut::<TransformComponent>(id) {
        match method {
            "position" => {
                *t = t.clone().with_position(
                    arg_world_f32(args, 0)?,
                    arg_world_f32(args, 1)?,
                    arg_world_f32(args, 2)?,
                )
            }
            "scale" => {
                *t = t.clone().with_scale(
                    arg_world_f32(args, 0)?,
                    arg_world_f32(args, 1)?,
                    arg_world_f32(args, 2)?,
                )
            }
            "rotation" | "rotation_euler" => {
                *t = t.clone().with_rotation_euler(
                    arg_f32(args, 0)?,
                    arg_f32(args, 1)?,
                    arg_f32(args, 2)?,
                )
            }
            "rotation_quat" | "quaternion" | "quat" => {
                *t = t.clone().with_rotation_quat(arg_f32_quat(args)?)
            }
            "looking_at" => *t = t.clone().with_looking_at(arg_f32_arr::<3>(args, 0)?),
            _ => {}
        }
        return Ok(());
    }
    if let Some(l) = world.get_component_by_id_as_mut::<LayoutComponent>(id) {
        match method {
            "width" | "available_width" => {
                l.set_available_width_dimension(arg_layout_length(args, 0)?);
            }
            "height" | "available_height" => {
                l.set_available_height_dimension(arg_layout_length(args, 0)?);
            }
            "unit_scale" => l.set_unit_scale(arg_f32(args, 0)?),
            _ => {}
        }
        return Ok(());
    }
    if let Some(text_input) = world.get_component_by_id_as_mut::<TextInputComponent>(id) {
        match method {
            "read_only" => text_input.read_only = arg_bool(args, 0)?,
            _ => {}
        }
        return Ok(());
    }
    if let Some(http_client) = world.get_component_by_id_as_mut::<HttpClientComponent>(id) {
        match method {
            "enabled" => http_client.enabled = arg_bool(args, 0)?,
            "timeout_ms" => http_client.timeout_ms = Some(arg_f32(args, 0)? as u64),
            _ => {}
        }
        return Ok(());
    }
    if let Some(http_server) = world.get_component_by_id_as_mut::<HttpServerComponent>(id) {
        match method {
            "bind" => http_server.bind_addr = arg_str(args, 0)?.to_string(),
            "enabled" => http_server.enabled = arg_bool(args, 0)?,
            _ => {}
        }
        return Ok(());
    }
    if let Some(asset_payload) = world.get_component_by_id_as_mut::<AssetPayloadComponent>(id) {
        match method {
            "asset_key" => asset_payload.asset_key = arg_str(args, 0)?.to_string(),
            "title" => asset_payload.title = arg_str(args, 0)?.to_string(),
            _ => {}
        }
        return Ok(());
    }
    if world
        .get_component_by_id_as::<SelectionComponent>(id)
        .is_some()
    {
        match method {
            "optional" => {
                if let Some(selection) = world.get_component_by_id_as_mut::<SelectionComponent>(id)
                {
                    selection.allow_empty_single = true;
                }
            }
            "root" => {
                let src = arg_component_ref(world, args, 0)?;
                if let Some(selection) = world.get_component_by_id_as_mut::<SelectionComponent>(id)
                {
                    selection.target_root_source = Some(src);
                }
            }
            "visual_feedback" => {
                let enabled = arg_bool(args, 0)?;
                if let Some(selection) = world.get_component_by_id_as_mut::<SelectionComponent>(id)
                {
                    selection.visual_feedback = enabled;
                }
            }
            _ => {}
        }
        return Ok(());
    }
    if let Some(router) = world.get_component_by_id_as_mut::<SignalObserverRouterComponent>(id) {
        match method {
            "blacklist" => {
                router.blacklist = arg_str_vec(args, 0)?;
            }
            "whitelist" => {
                router.whitelist = arg_str_vec(args, 0)?;
            }
            _ => {}
        }
        return Ok(());
    }
    if let Some(dl) = world.get_component_by_id_as_mut::<DirectionalLightComponent>(id) {
        match method {
            "intensity" => *dl = dl.clone().with_intensity(arg_f32(args, 0)?),
            "color" => {
                *dl = dl
                    .clone()
                    .with_color(arg_f32(args, 0)?, arg_f32(args, 1)?, arg_f32(args, 2)?)
            }
            _ => {}
        }
        return Ok(());
    }
    if let Some(pl) = world.get_component_by_id_as_mut::<PointLightComponent>(id) {
        match method {
            "intensity" => *pl = pl.clone().with_intensity(arg_f32(args, 0)?),
            "distance" => *pl = pl.clone().with_distance(arg_f32(args, 0)?),
            "color" => {
                *pl = pl
                    .clone()
                    .with_color(arg_f32(args, 0)?, arg_f32(args, 1)?, arg_f32(args, 2)?)
            }
            _ => {}
        }
        return Ok(());
    }
    if let Some(sl) = world.get_component_by_id_as_mut::<SpotLightComponent>(id) {
        match method {
            "intensity" => *sl = sl.clone().with_intensity(arg_f32(args, 0)?),
            "distance" => *sl = sl.clone().with_distance(arg_f32(args, 0)?),
            "angle" => *sl = sl.clone().with_angle(arg_f32(args, 0)?),
            "penumbra" => *sl = sl.clone().with_penumbra(arg_f32(args, 0)?),
            "color" => {
                *sl = sl
                    .clone()
                    .with_color(arg_f32(args, 0)?, arg_f32(args, 1)?, arg_f32(args, 2)?)
            }
            _ => {}
        }
        return Ok(());
    }
    if let Some(tl) = world.get_component_by_id_as_mut::<TubeLightComponent>(id) {
        match method {
            "intensity" => *tl = tl.clone().with_intensity(arg_f32(args, 0)?),
            "distance" => *tl = tl.clone().with_distance(arg_f32(args, 0)?),
            "length" => *tl = tl.clone().with_length(arg_f32(args, 0)?)?,
            "frequency" => *tl = tl.clone().with_frequency(arg_f32(args, 0)?)?,
            "phase" => *tl = tl.clone().with_phase(arg_f32(args, 0)?)?,
            "color" => {
                *tl = tl
                    .clone()
                    .with_color(arg_f32(args, 0)?, arg_f32(args, 1)?, arg_f32(args, 2)?)
            }
            _ => {}
        }
        return Ok(());
    }
    if let Some(render_graph) = world.get_component_by_id_as_mut::<RenderGraphComponent>(id) {
        match method {
            "on" => *render_graph = render_graph.clone().with_enabled(true),
            "off" => *render_graph = render_graph.clone().with_enabled(false),
            "enabled" => *render_graph = render_graph.clone().with_enabled(arg_bool(args, 0)?),
            _ => {}
        }
        return Ok(());
    }
    if let Some(blur_pass) = world.get_component_by_id_as_mut::<BlurPassComponent>(id) {
        match method {
            "on" => *blur_pass = blur_pass.clone().with_enabled(true),
            "off" => *blur_pass = blur_pass.clone().with_enabled(false),
            "enabled" => *blur_pass = blur_pass.clone().with_enabled(arg_bool(args, 0)?),
            "radius_ndc" => *blur_pass = blur_pass.clone().with_radius_ndc(arg_f32(args, 0)?),
            "half_res" => *blur_pass = blur_pass.clone().with_half_res(arg_bool(args, 0)?),
            _ => {}
        }
        return Ok(());
    }
    if let Some(bloom) = world.get_component_by_id_as_mut::<BloomComponent>(id) {
        match method {
            "on" => *bloom = bloom.clone().with_enabled(true),
            "off" => *bloom = bloom.clone().with_enabled(false),
            "enabled" => *bloom = bloom.clone().with_enabled(arg_bool(args, 0)?),
            "intensity" => *bloom = bloom.clone().with_intensity(arg_f32(args, 0)?),
            "radius_ndc" => *bloom = bloom.clone().with_radius_ndc(arg_f32(args, 0)?),
            "emissive_scale" => *bloom = bloom.clone().with_emissive_scale(arg_f32(args, 0)?),
            "half_res" => *bloom = bloom.clone().with_half_res(arg_bool(args, 0)?),
            "output_texture" => {
                *bloom = bloom.clone().with_output_texture(arg_str(args, 0)?);
            }
            _ => {}
        }
        return Ok(());
    }
    if let Some(sc) = world.get_component_by_id_as_mut::<StencilClipComponent>(id) {
        if method == "stencil_ref" {
            sc.stencil_ref = arg_f32(args, 0)? as u8;
        }
        return Ok(());
    }
    if let Some(a) =
        world.get_component_by_id_as_mut::<crate::engine::ecs::component::AccelerationComponent>(id)
    {
        match method {
            "drive" => a.configure_drive(),
            "local" => a.local = arg_f32_arr::<3>(args, 0)?,
            "max_speed" => a.max_speed = arg_f32(args, 0)?,
            "reach_in" => a.set_reach_seconds(arg_f32(args, 0)?)?,
            _ => return Err(format!("Acceleration: unknown builder {method}")),
        }
        if !a.local.iter().all(|x| x.is_finite()) || !a.max_speed.is_finite() || a.max_speed < 0.0 {
            return Err("Acceleration requires finite values and nonnegative max_speed".into());
        }
        return Ok(());
    }
    if let Some(spring) =
        world.get_component_by_id_as_mut::<crate::engine::ecs::component::SpringComponent>(id)
    {
        return ground_spring_registry::apply(spring, method, args);
    }
    if let Some(g) = world.get_component_by_id_as_mut::<GravityComponent>(id) {
        return gravity_registry::apply(g, method, args);
    }
    if let Some(lock) =
        world.get_component_by_id_as_mut::<crate::engine::ecs::component::PointerLockComponent>(id)
    {
        return match method {
            mms::POSITIONAL_COMPONENT_CONSTRUCTOR => Ok(()),
            "enabled" | "set_enabled" => {
                lock.enabled = arg_bool(args, 0)?;
                Ok(())
            }
            _ => Err(format!("PointerLock: unknown builder '{method}'")),
        };
    }
    if let Some(aby) = world.get_component_by_id_as_mut::<AvatarBodyYawComponent>(id) {
        match method {
            "threshold" => *aby = aby.clone().with_threshold(arg_f32(args, 0)?),
            "rate" => *aby = aby.clone().with_rate(arg_f32(args, 0)?),
            "forward_plus_z" => *aby = aby.clone().with_forward_plus_z(),
            _ => {}
        }
        return Ok(());
    }
    if let Some(gz) = world.get_component_by_id_as_mut::<TransformGizmoComponent>(id) {
        if method == "scale" {
            *gz = gz.clone().with_scale(arg_f32(args, 0)?);
        }
        return Ok(());
    }
    if let Some(rs) = world.get_component_by_id_as_mut::<RendererStatsComponent>(id) {
        match method {
            "enabled" => rs.enabled = arg_bool(args, 0)?,
            "update_interval_sec" => rs.update_interval_sec = arg_f32(args, 0)?,
            "smoothing" => rs.smoothing = arg_f32(args, 0)?,
            "color" => rs.color = arg_f32_arr::<4>(args, 0)?,
            "emissive" => rs.emissive = arg_bool(args, 0)?,
            "sdf" => rs.sdf = Some(arg_bool(args, 0)?),
            "camera_target" => {
                let target = match arg_str(args, 0)? {
                    "Xr" | "xr" => CameraTarget::Xr,
                    _ => CameraTarget::Window,
                };
                *rs = rs.clone().with_camera_target(target);
            }
            _ => {}
        }
        return Ok(());
    }
    if world
        .get_component_by_id_as::<MusicNoteComponent>(id)
        .is_some()
    {
        match method {
            "velocity" => {
                if let Some(mn) = world.get_component_by_id_as_mut::<MusicNoteComponent>(id) {
                    mn.note = mn.note.with_velocity(arg_f32(args, 0)?);
                }
            }
            "play_on_attach" => {
                if let Some(mn) = world.get_component_by_id_as_mut::<MusicNoteComponent>(id) {
                    mn.play_on_attach = true;
                }
            }
            "at_beat" => {
                let b = arg_f32(args, 0)? as f64;
                if let Some(mn) = world.get_component_by_id_as_mut::<MusicNoteComponent>(id) {
                    mn.scheduled_beat = Some(b);
                }
            }
            "target" => {
                // target(ref) — explicit ComponentRef override.
                let src = arg_component_ref(world, args, 0)?;
                if let Some(mn) = world.get_component_by_id_as_mut::<MusicNoteComponent>(id) {
                    mn.target_source = Some(src);
                }
            }
            _ => {}
        }
        return Ok(());
    }
    if world
        .get_component_by_id_as::<AudioOscillatorComponent>(id)
        .is_some()
    {
        match method {
            "frequency" => {
                let hz = arg_f32(args, 0)?;
                if let Some(c) = world.get_component_by_id_as_mut::<AudioOscillatorComponent>(id) {
                    for o in c.oscillators.iter_mut() {
                        o.frequency = hz;
                    }
                }
            }
            "amplitude" => {
                let a = arg_f32(args, 0)?;
                if let Some(c) = world.get_component_by_id_as_mut::<AudioOscillatorComponent>(id) {
                    for o in c.oscillators.iter_mut() {
                        o.amplitude = a;
                    }
                }
            }
            "enabled" => {
                let en = arg_bool(args, 0)?;
                if let Some(c) = world.get_component_by_id_as_mut::<AudioOscillatorComponent>(id) {
                    for o in c.oscillators.iter_mut() {
                        o.enabled = en;
                    }
                }
            }
            _ => {}
        }
        return Ok(());
    }
    if world
        .get_component_by_id_as::<AudioClipComponent>(id)
        .is_some()
    {
        match method {
            "one_shot" => {
                if let Some(c) = world.get_component_by_id_as_mut::<AudioClipComponent>(id) {
                    c.trigger_mode = AudioTriggerMode::OneShot;
                }
            }
            "latched" => {
                if let Some(c) = world.get_component_by_id_as_mut::<AudioClipComponent>(id) {
                    c.trigger_mode = AudioTriggerMode::Latched;
                }
            }
            "retrigger" => {
                if let Some(c) = world.get_component_by_id_as_mut::<AudioClipComponent>(id) {
                    c.trigger_mode = AudioTriggerMode::Retrigger;
                }
            }
            _ => {}
        }
        return Ok(());
    }
    if world
        .get_component_by_id_as::<IKChainComponent>(id)
        .is_some()
    {
        match method {
            "weight" => {
                let w = arg_f32(args, 0)?;
                if let Some(ik) = world.get_component_by_id_as_mut::<IKChainComponent>(id) {
                    *ik = ik.clone().with_weight(w);
                }
            }
            "target" => {
                let src = arg_component_ref(world, args, 0)?;
                let resolved = resolve_component_ref(world, &src);
                if let Some(ik) = world.get_component_by_id_as_mut::<IKChainComponent>(id) {
                    ik.target_source = Some(src);
                    if let Some(r) = resolved {
                        ik.target_id = r;
                    }
                }
            }
            "end_effector" => {
                let src = arg_component_ref(world, args, 0)?;
                let resolved = resolve_component_ref(world, &src);
                if let Some(ik) = world.get_component_by_id_as_mut::<IKChainComponent>(id) {
                    ik.end_effector_source = Some(src);
                    if let Some(r) = resolved {
                        ik.end_effector_id = r;
                    }
                }
            }
            _ => {}
        }
        return Ok(());
    }
    if world
        .get_component_by_id_as::<TransformOperatorComponent>(id)
        .and_then(|operator| operator.parent_settings())
        .is_some()
    {
        match method {
            "source" => {
                let src = arg_component_ref(world, args, 0)?;
                if let Some(tp) = world
                    .get_component_by_id_as_mut::<TransformOperatorComponent>(id)
                    .and_then(|operator| operator.parent_settings_mut())
                {
                    tp.target_source = Some(src);
                }
            }
            "root" => {
                let src = arg_component_ref(world, args, 0)?;
                if let Some(tp) = world
                    .get_component_by_id_as_mut::<TransformOperatorComponent>(id)
                    .and_then(|operator| operator.parent_settings_mut())
                {
                    tp.root_source = Some(src);
                }
            }
            _ => return Err(format!("TOP.parent does not support builder {method:?}")),
        }
        return Ok(());
    }
    if world.get_component_by_id_as::<ZoneComponent>(id).is_some() {
        let current = world
            .get_component_by_id_as::<ZoneComponent>(id)
            .expect("checked zone")
            .clone();
        let updated = match method {
            "at" => current.at(arg_component_ref(world, args, 0)?),
            "enable_events" => current.enable_events(),
            "receive_drops" => current.receive_drops(interaction_registry::attachment_index(args)?),
            "role" => current.role(arg_str(args, 0)?),
            "enabled" => current.enabled(arg_bool(args, 0)?),
            _ => return Err(format!("Zone: unknown builder '{method}'")),
        };
        *world
            .get_component_by_id_as_mut::<ZoneComponent>(id)
            .expect("checked zone") = updated;
        world.refresh_drop_zone_index(id);
        return Ok(());
    }
    if world
        .get_component_by_id_as::<CollidableComponent>(id)
        .is_some()
    {
        let current = world
            .get_component_by_id_as::<CollidableComponent>(id)
            .unwrap()
            .clone();
        let updated = match method {
            "movement_target" => current.movement_target(arg_component_ref(world, args, 0)?),
            "velocity" => current.velocity(arg_component_ref(world, args, 0)?),
            "enabled" => current.enabled(arg_bool(args, 0)?),
            "friction" => current.with_friction(arg_f32(args, 0)?)?,
            "movement_only" => CollidableComponent { role: crate::engine::ecs::component::CollidableRole::MovementOnly, ..current },
            "support_only" => CollidableComponent { role: crate::engine::ecs::component::CollidableRole::SupportOnly, ..current },
            "hit_only" => CollidableComponent { role: crate::engine::ecs::component::CollidableRole::HitOnly, ..current },
            "response" => current.with_response(crate::engine::ecs::component::CollisionResponse::parse(arg_str(args, 0)?)?)?,
            _ => return Err(format!("Collidable: unknown builder '{method}'")),
        };
        *world
            .get_component_by_id_as_mut::<CollidableComponent>(id)
            .unwrap() = updated;
        return Ok(());
    }
    if world.get_component_by_id_as::<RiderComponent>(id).is_some() {
        let current = world
            .get_component_by_id_as::<RiderComponent>(id)
            .expect("checked rider")
            .clone();
        let updated = match method {
            "anchor" => current.anchor(arg_component_ref(world, args, 0)?),
            "movement_root" => current.movement_root(arg_component_ref(world, args, 0)?),
            "input" => current.input(arg_component_ref(world, args, 0)?),
            "enabled" => current.enabled(arg_bool(args, 0)?),
            _ => return Err(format!("Rider: unknown builder '{method}'")),
        };
        *world
            .get_component_by_id_as_mut::<RiderComponent>(id)
            .expect("checked rider") = updated;
        return Ok(());
    }
    if let Some(integrity) =
        world.get_component_by_id_as_mut::<crate::engine::ecs::component::IntegrityComponent>(id)
    {
        match method {
            "max" => {
                integrity.max = arg_f32(args, 0)?.max(0.0);
                integrity.current = integrity.max;
            }
            "reach" => integrity.reach = arg_f32(args, 0)?.max(0.0),
            "threshold" => {
                let name = arg_str(args, 0)?.to_string();
                let fraction = arg_f32(args, 1)?.clamp(0.0, 1.0);
                integrity.thresholds.push((name, fraction, false));
            }
            // burns_below(fraction, rate): rate is the fraction of max lost per
            // second below it; see IntegrityComponent::burn.
            "burns_below" => {
                let fraction = arg_f32(args, 0)?.clamp(0.0, 1.0);
                let rate = arg_f32(args, 1)?.max(0.0);
                integrity.burn = Some((fraction, rate));
            }
            "enabled" => integrity.enabled = arg_bool(args, 0)?,
            _ => return Err(format!("Integrity: unknown builder '{method}'")),
        }
        return Ok(());
    }
    if let Some(context) = world
        .get_component_by_id_as_mut::<crate::engine::ecs::component::CollisionContextComponent>(id)
    {
        match method {
            "passthrough" => context.passthrough = arg_bool(args, 0)?,
            "enabled" => context.enabled = arg_bool(args, 0)?,
            "overlay" => context.overlay = arg_bool(args, 0)?,
            "step_barrier" => context.step_barrier = arg_bool(args, 0)?,
            "exclude" => {
                use crate::engine::ecs::component::CollisionContextComponent as Context;
                let reference = arg_component_ref(world, args, 0)?;
                if let Some(context) = world.get_component_by_id_as_mut::<Context>(id) {
                    context.exclude = Some(reference);
                }
            }
            _ => return Err(format!("CollisionContext: unknown builder '{method}'")),
        }
        return Ok(());
    }
    if world
        .get_component_by_id_as::<crate::engine::ecs::component::RaycastContextComponent>(id)
        .is_some()
    {
        use crate::engine::ecs::component::RaycastContextComponent as Context;
        match method {
            "enabled" => {
                let value = arg_bool(args, 0)?;
                if let Some(context) = world.get_component_by_id_as_mut::<Context>(id) {
                    context.enabled = value;
                }
            }
            "reach_zone" => {
                let reference = arg_component_ref(world, args, 0)?;
                if let Some(context) = world.get_component_by_id_as_mut::<Context>(id) {
                    context.reach_zone = Some(reference);
                }
            }
            _ => return Err(format!("RaycastContext: unknown builder '{method}'")),
        }
        return Ok(());
    }
    if world
        .get_component_by_id_as::<MountableComponent>(id)
        .is_some()
    {
        let current = world
            .get_component_by_id_as::<MountableComponent>(id)
            .expect("checked mountable")
            .clone();
        let updated = match method {
            "entry_zone" => current.entry_zone(arg_component_ref(world, args, 0)?),
            "mount_anchor" => current.mount_anchor(arg_component_ref(world, args, 0)?),
            "dismount_anchor" => current.dismount_anchor(arg_component_ref(world, args, 0)?),
            "auto_mount_zone" => current.auto_mount_zone(arg_component_ref(world, args, 0)?),
            "carry" => current.carry(),
            "context" => current.context(arg_component_ref(world, args, 0)?),
            "air" => current.air(arg_f32(args, 0)?),
            "shared" => current.shared(arg_str(args, 0)?),
            // Null is no seat, for a mountable built with an optional one.
            "seat" if matches!(args, [Value::Null]) => current,
            "seat" => current.seat(arg_component_ref(world, args, 0)?),
            "cushion" if matches!(args, [Value::Null]) => current,
            "cushion" => current.cushion(arg_component_ref(world, args, 0)?),
            "verb" => current.verb(arg_str(args, 0)?),
            "on_grip" => current.on_grip(),
            "enabled" => current.enabled(arg_bool(args, 0)?),
            _ => return Err(format!("Mountable: unknown builder '{method}'")),
        };
        *world
            .get_component_by_id_as_mut::<MountableComponent>(id)
            .expect("checked mountable") = updated;
        return Ok(());
    }
    if world
        .get_component_by_id_as::<TransformOperatorComponent>(id)
        .and_then(|operator| operator.inverse_local_settings())
        .is_some()
    {
        if method != "source" {
            return Err(format!(
                "TOP.inverse_local does not support builder {method:?}"
            ));
        }
        let source = arg_component_ref(world, args, 0)?;
        if let Some(operator) = world
            .get_component_by_id_as_mut::<TransformOperatorComponent>(id)
            .and_then(|operator| operator.inverse_local_settings_mut())
        {
            operator.source = source;
        }
        return Ok(());
    }
    if world
        .get_component_by_id_as::<TransformOperatorComponent>(id)
        .and_then(|operator| operator.camera_settings())
        .is_some()
    {
        return Err(format!(
            "TOP.camera_specific does not support builder {method:?}"
        ));
    }
    if let Some(rc) = world.get_component_by_id_as_mut::<RayCastComponent>(id) {
        match method {
            "min_distance" => {
                let value = arg_f32(args, 0)?;
                if !RayCastComponent::valid_distance_interval(value, rc.max_distance) {
                    return Err(
                        "Raycast.min_distance requires a finite non-negative value no greater than max_distance"
                            .into(),
                    );
                }
                rc.min_distance = value;
            }
            "max_distance" => {
                let value = arg_f32(args, 0)?;
                if !RayCastComponent::valid_distance_interval(rc.min_distance, value) {
                    return Err(
                        "Raycast.max_distance requires a finite non-negative value no less than min_distance"
                            .into(),
                    );
                }
                rc.max_distance = value;
            }
            _ => {}
        }
        return Ok(());
    }
    if let Some(c3) = world.get_component_by_id_as_mut::<Camera3DComponent>(id) {
        match method {
            "enabled" => *c3 = c3.clone().with_enabled(arg_bool(args, 0)?),
            "fov" => *c3 = c3.clone().with_fov(arg_f32(args, 0)?),
            "near" => *c3 = c3.clone().with_near(arg_f32(args, 0)?),
            "far" => *c3 = c3.clone().with_far(arg_f32(args, 0)?),
            "capture_target" => {
                let width = arg_f32(args, 0)?;
                let height = arg_f32(args, 1)?;
                if !(width >= 1.0 && height >= 1.0 && width <= 4096.0 && height <= 4096.0) {
                    return Err("Camera3D.capture_target expects a width and height from 1 to 4096".into());
                }
                c3.capture_extent = Some([width as u32, height as u32]);
            }
            "target" => {
                c3.target = match arg_str(args, 0)? {
                    "xr" => CameraTarget::Xr,
                    _ => CameraTarget::Window,
                };
            }
            _ => {}
        }
        return Ok(());
    }
    if let Some(c2) = world.get_component_by_id_as_mut::<Camera2DComponent>(id) {
        if method == "target" {
            c2.target = match arg_str(args, 0)? {
                "xr" => CameraTarget::Xr,
                _ => CameraTarget::Window,
            };
        }
        return Ok(());
    }
    if let Some(mirror) = world.get_component_by_id_as_mut::<MirrorComponent>(id) {
        return super::mirror_binding::apply(mirror,method,args);
    }
    if let Some(ragdoll) = world
        .get_component_by_id_as_mut::<crate::engine::ecs::component::RagdollComponent>(id)
    {
        return super::ragdoll_binding::apply(ragdoll, method, args);
    }
    if let Some(probe) = world
        .get_component_by_id_as_mut::<crate::engine::ecs::component::CubeCameraComponent>(id)
    {
        return super::cube_camera_binding::apply(probe, method, args);
    }
    if let Some(cxr) = world.get_component_by_id_as_mut::<CameraXRComponent>(id) {
        return super::camera_xr_binding::apply(cxr, method, args);
    }
    if let Some(bg) = world.get_component_by_id_as_mut::<BackgroundComponent>(id) {
        match method {
            "occlusion_and_lighting" => bg.occlusion_and_lighting = true,
            "ray_casting" => bg.ray_casting = true,
            _ => {}
        }
        return Ok(());
    }
    if let Some(ed) = world.get_component_by_id_as_mut::<EditorComponent>(id) {
        match method {
            "active" => ed.active = true,
            "interaction_mode" => {
                ed.interaction_mode = match arg_str(args, 0)? {
                    "cursor_3d" => EditorInteractionMode::Cursor3d,
                    "select_cursor" => EditorInteractionMode::SelectAndCursor,
                    "paint" => EditorInteractionMode::Paint,
                    _ => EditorInteractionMode::Select,
                };
            }
            "translation_space" => {
                let space = match arg_str(args, 0)? {
                    "local" => TransformGizmoCoordSpace::Local,
                    _ => TransformGizmoCoordSpace::World,
                };
                ed.transform_gizmo_translation_space = space;
            }
            "rotation_space" => {
                let space = match arg_str(args, 0)? {
                    "local" => TransformGizmoCoordSpace::Local,
                    _ => TransformGizmoCoordSpace::World,
                };
                ed.transform_gizmo_rotation_space = space;
            }
            "panels" => ed.spawn_panels = arg_bool(args, 0)?,
            "serialize_editor_panels" => ed.serialize_editor_panels = arg_bool(args, 0)?,
            "asset_dir" => ed.asset_dir = Some(arg_str(args, 0)?.to_string()),
            _ => {}
        }
        return Ok(());
    }
    if let Some(editor_ui) = world.get_component_by_id_as_mut::<EditorUIComponent>(id) {
        if method == "panels" {
            let specs = parse_editor_ui_panel_specs(args)?;
            editor_ui.set_panel_specs(specs);
        }
        return Ok(());
    }
    if let Some(rc) = world.get_component_by_id_as_mut::<RaycastableComponent>(id) {
        if method == "pointer_events" {
            rc.pointer_events = match arg_str(args, 0)? {
                "drag_only" => PointerEvents::DragOnly,
                "click_only" => PointerEvents::ClickOnly,
                "pass_through" => PointerEvents::PassThrough,
                _ => PointerEvents::All,
            };
        } else if method == "interaction_priority" {
            rc.interaction_priority = arg_f32(args, 0)?.clamp(0.0, u8::MAX as f32) as u8;
        } else if method == "drag_continuation" {
            rc.drag_continuation = match arg_str(args, 0)? {
                "auto" => DragContinuationPolicy::Auto,
                "require_target_contact" => DragContinuationPolicy::RequireTargetContact,
                "captured" => DragContinuationPolicy::Captured,
                value => {
                    return Err(format!(
                        "Raycastable.drag_continuation expected \"auto\", \"require_target_contact\", or \"captured\"; got {value:?}"
                    ));
                }
            };
        } else if method == "drag_mapping" {
            rc.drag_mapping = match arg_str(args, 0)? {
                "auto" => DragMappingPolicy::Auto,
                "contact_hit" => DragMappingPolicy::ContactHit,
                "start_ray_plane" => DragMappingPolicy::StartRayPlane,
                value => {
                    return Err(format!(
                        "Raycastable.drag_mapping expected \"auto\", \"contact_hit\", or \"start_ray_plane\"; got {value:?}"
                    ));
                }
            };
        }
        return Ok(());
    }
    if let Some(op) = world.get_component_by_id_as_mut::<OpacityComponent>(id) {
        match method {
            "opacity" => *op = op.with_opacity(arg_f32(args, 0)?),
            "multiple_layers" => *op = op.with_multiple_layers(),
            _ => {}
        }
        return Ok(());
    }
    if let Some(em) = world.get_component_by_id_as_mut::<EmissiveComponent>(id) {
        if method == "intensity" {
            em.intensity = arg_f32(args, 0)?.max(0.0);
        }
        return Ok(());
    }
    if let Some(gltf) = world.get_component_by_id_as_mut::<GLTFComponent>(id) {
        if method == "with_visualized_transforms" {
            *gltf = gltf.clone().with_visualized_transforms(arg_bool(args, 0)?);
        }
        if method == "target_height" {
            let meters = arg_f32(args, 0)?;
            if !meters.is_finite() || meters <= 0.0 {
                return Err("GLTF.target_height expects a positive finite height in meters".into());
            }
            *gltf = gltf.clone().target_height(meters);
        }
        if method == "default_height_if_outside" {
            let (min, max, target) = (arg_f32(args, 0)?, arg_f32(args, 1)?, arg_f32(args, 2)?);
            if ![min, max, target].iter().all(|h| h.is_finite() && *h > 0.0) || min > max {
                return Err(
                    "GLTF.default_height_if_outside expects positive heights with min <= max"
                        .into(),
                );
            }
            *gltf = gltf.clone().default_height_if_outside(min, max, target);
        }
        return Ok(());
    }
    if world.get_component_by_id_as::<SpringBoneComponent>(id).is_some()
        || world.get_component_by_id_as::<SpringJointComponent>(id).is_some()
        || world.get_component_by_id_as::<ReturnToRestWhenStillComponent>(id).is_some()
    {
        return spring_registry::apply(world, id, method, args);
    }
    if let Some(inp) = world.get_component_by_id_as_mut::<InputComponent>(id) {
        match method {
            "speed" => inp.speed = arg_f32(args, 0)?,
            "enabled" => inp.enabled = arg_bool(args, 0)?,
            "translation_enabled" => inp.translation_enabled = arg_bool(args, 0)?,
            "rotation_enabled" => inp.rotation_enabled = arg_bool(args, 0)?,
            _ => {}
        }
        return Ok(());
    }
    if world
        .get_component_by_id_as::<VelocityComponent>(id)
        .is_some()
    {
        let basis = (method == "rotation_basis")
            .then(|| arg_component_ref(world, args, 0))
            .transpose()?;
        let velocity = world
            .get_component_by_id_as_mut::<VelocityComponent>(id)
            .unwrap();
        match method {
            "rotation_basis" => velocity.rotation_basis = basis,
            "horizontal" => {
                velocity.horizontal = if args.is_empty() {
                    true
                } else {
                    arg_bool(args, 0)?
                }
            }
            "enabled" => velocity.enabled = arg_bool(args, 0)?,
            _ => {}
        }
        return Ok(());
    }
    if let Some(inp) = world.get_component_by_id_as_mut::<InputXRGamepadComponent>(id) {
        return xr_gamepad_registry::apply(inp, method, args);
    }
    if world
        .get_component_by_id_as::<InputTransformModeComponent>(id)
        .is_some()
    {
        let reference = if method == "translation_basis" || method == "pitch_target" {
            Some(arg_component_ref(world, args, 0)?)
        } else {
            None
        };
        let updated = {
            let itm = world
                .get_component_by_id_as::<InputTransformModeComponent>(id)
                .expect("checked above")
                .clone();
            match method {
                "fps_rotation" => itm.with_fps_rotation(),
                "roll_axis_y" => itm.with_roll_axis_y(),
                "roll_axis_z" => itm.with_roll_axis_z(),
                "rotation_disabled" => itm.with_rotation_disabled(),
                "translation_basis" => {
                    itm.with_translation_basis_source(reference.expect("computed above"))
                }
                "pitch_target" => itm.with_pitch_target(reference.expect("computed above")),
                _ => itm,
            }
        };
        if let Some(itm) = world.get_component_by_id_as_mut::<InputTransformModeComponent>(id) {
            *itm = updated;
        }
        return Ok(());
    }
    if let Some(s) = world.get_component_by_id_as_mut::<RendererSettingsComponent>(id) {
        renderer_settings_legacy::apply(s, method, args)?;
        return Ok(());
    }
    if let Some(config) =
        world.get_component_by_id_as_mut::<crate::engine::ecs::component::WalkingIkComponent>(id)
    {
        return walking_ik_registry::apply(config, method, args);
    }
    if let Some(path) =
        world.get_component_by_id_as_mut::<crate::engine::ecs::component::PathComponent>(id)
    {
        return path_registry::apply(path, method, args);
    }
    if world
        .get_component_by_id_as::<crate::engine::ecs::component::PathConstraintComponent>(id)
        .is_some()
    {
        return path_constraint_registry::apply(world, id, method, args);
    }
    if let Some(room) =
        world.get_component_by_id_as::<crate::engine::ecs::component::RoomComponent>(id)
    {
        let updated = room_registry::apply_room(world, room.clone(), method, args)?;
        *world
            .get_component_by_id_as_mut::<crate::engine::ecs::component::RoomComponent>(id)
            .expect("checked room") = updated;
        return Ok(());
    }
    if let Some(graph) =
        world.get_component_by_id_as::<crate::engine::ecs::component::RoomGraphComponent>(id)
    {
        let updated = room_registry::apply_graph(world, graph.clone(), method, args)?;
        *world
            .get_component_by_id_as_mut::<crate::engine::ecs::component::RoomGraphComponent>(id)
            .expect("checked room graph") = updated;
        return Ok(());
    }
    if let Some(ts) = world.get_component_by_id_as_mut::<TextShadowComponent>(id) {
        match method {
            "offset_xy" => {
                let arr = arg_f32_arr::<2>(args, 0)?;
                *ts = ts.clone().with_offset_xy(arr);
            }
            "z_offset" => *ts = ts.clone().with_z_offset(arg_f32(args, 0)?),
            "offset" => {
                let arr = arg_f32_arr::<3>(args, 0)?;
                *ts = ts.clone().with_offset(arr);
            }
            "rgba" => {
                let arr = arg_f32_arr::<4>(args, 0)?;
                *ts = ts.clone().with_rgba(arr);
            }
            "scale" => *ts = ts.clone().with_scale(arg_f32(args, 0)?),
            _ => {}
        }
        return Ok(());
    }
    if let Some(router) = world.get_component_by_id_as_mut::<RouterComponent>(id) {
        match method {
            "target" => router.target_name = Some(arg_str(args, 0)?.to_string()),
            "ignore" => router.ignore_names = arg_str_vec(args, 0)?,
            _ => {}
        }
        return Ok(());
    }
    if let Some(text) = world.get_component_by_id_as_mut::<TextComponent>(id) {
        match method {
            "font_size" => text.set_font_size(arg_f32(args, 0)?),
            "sdf" => text.sdf = Some(arg_bool(args, 0)?),
            "separate_glyphs" => text.separate_glyphs = arg_bool(args, 0)?,
            _ => {}
        }
        return Ok(());
    }
    if let Some(rs) = world.get_component_by_id_as_mut::<RendererStatsComponent>(id) {
        if method == "camera_target" {
            let target = match arg_str(args, 0)? {
                "Xr" => CameraTarget::Xr,
                _ => CameraTarget::Window,
            };
            *rs = rs.clone().with_camera_target(target);
        }
        return Ok(());
    }

    if world
        .get_component_by_id_as::<AvatarControlComponent>(id)
        .is_some()
        && method == "mouth_open_from_amplitude"
    {
        let source = arg_component_ref(world, args, 0)?;
        if let Some(source_id) = resolve_component_ref(world, &source) {
            if !crate::engine::ecs::component::is_level_provider(world, source_id) {
                return Err(
                    "AvatarControl.mouth_open_from_amplitude requires an Amplitude or VolumeNormalization component"
                        .into(),
                );
            }
        }
        let avc = world
            .get_component_by_id_as_mut::<AvatarControlComponent>(id)
            .unwrap();
        *avc = avc.clone().with_mouth_open_from_amplitude(source);
        return Ok(());
    }
    if method == "pointer"
        && world
            .get_component_by_id_as::<crate::engine::ecs::component::HandProxyComponent>(id)
            .is_some()
    {
        let pointer = arg_component_ref(world, args, 0)?;
        let proxy = world
            .get_component_by_id_as_mut::<crate::engine::ecs::component::HandProxyComponent>(id)
            .unwrap();
        *proxy = proxy.clone().with_pointer(pointer);
        return Ok(());
    }
    if method == "ease_tracking"
        && let Some(proxy) = world
            .get_component_by_id_as_mut::<crate::engine::ecs::component::HandProxyComponent>(id)
    {
        *proxy = proxy.clone().with_ease_tracking(arg_bool(args, 0)?);
        return Ok(());
    }
    if (method == "left_hand_target" || method == "right_hand_target")
        && world
            .get_component_by_id_as::<AvatarControlComponent>(id)
            .is_some()
    {
        let target = arg_component_ref(world, args, 0)?;
        let side = usize::from(method == "right_hand_target");
        world
            .get_component_by_id_as_mut::<AvatarControlComponent>(id)
            .unwrap()
            .hand_targets[side] = Some(target);
        return Ok(());
    }
    if method == "movement_target"
        && world
            .get_component_by_id_as::<AvatarControlComponent>(id)
            .is_some()
    {
        let source = arg_component_ref(world, args, 0)?;
        world
            .get_component_by_id_as_mut::<AvatarControlComponent>(id)
            .unwrap()
            .movement_target = Some(source);
        return Ok(());
    }
    if let Some(avc) = world.get_component_by_id_as_mut::<AvatarControlComponent>(id) {
        if walking_ik_registry::apply_legacy(avc, method, args)? {
            return Ok(());
        }
        match method {
            "arm_ik" => {
                let fields = match arg(args, 0)? {
                    Value::Map(fields) => fields.clone(),
                    _ => return Err("arm_ik expects a table with left and/or right".to_string()),
                };
                let mut left = None;
                let mut right = None;
                for (side, value) in fields {
                    let slot = match side.as_str() {
                        "left" => &mut left,
                        "right" => &mut right,
                        _ => {
                            return Err(format!(
                                "arm_ik.{side}: unknown field; expected left or right"
                            ));
                        }
                    };
                    *slot = Some(parse_arm_two_bone_ik(&value, &side)?);
                }
                if left.is_some() && avc.left_two_bone_ik.is_some() {
                    return Err(
                        "left_two_bone_ik may only be set once per AVC (including arm_ik.left)"
                            .to_string(),
                    );
                }
                if right.is_some() && avc.right_two_bone_ik.is_some() {
                    return Err(
                        "right_two_bone_ik may only be set once per AVC (including arm_ik.right)"
                            .to_string(),
                    );
                }
                if let Some(config) = left {
                    avc.left_two_bone_ik = Some(config);
                }
                if let Some(config) = right {
                    avc.right_two_bone_ik = Some(config);
                }
            }
            "left_two_bone_ik" | "right_two_bone_ik" => {
                let side = if method.starts_with("left") {
                    "left"
                } else {
                    "right"
                };
                let config = parse_arm_two_bone_ik(arg(args, 0)?, side)?;
                let slot = if side == "left" {
                    &mut avc.left_two_bone_ik
                } else {
                    &mut avc.right_two_bone_ik
                };
                if slot.is_some() {
                    return Err(format!("{side}_two_bone_ik may only be set once per AVC"));
                }
                *slot = Some(config);
            }
            "initial_yaw" => *avc = avc.clone().with_initial_yaw(arg_f32(args, 0)?),
            "forward_plus_z" => *avc = avc.clone().with_forward_plus_z(),
            "ik_debug" => *avc = avc.clone().with_ik_debug(),
            "collision_disabled" => *avc = avc.clone().with_collision_disabled(),
            "collision_response" => *avc = avc.clone().with_collision_response(crate::engine::ecs::component::CollisionResponse::parse(arg_str(args, 0)?)?),
            "capsule_radius" => *avc = avc.clone().with_capsule_radius(arg_f32(args, 0)?),
            "body_yaw_threshold" => *avc = avc.clone().with_body_yaw_threshold(arg_f32(args, 0)?),
            "body_yaw_rate" => *avc = avc.clone().with_body_yaw_rate(arg_f32(args, 0)?),
            "hand_rotation_smoothing" => {
                *avc = avc.clone().with_hand_rotation_smoothing(arg_f32(args, 0)?)
            }
            "avatar_height" => *avc = avc.clone().with_avatar_height(arg_f32(args, 0)?),
            "eye_height_from_head_bone" => {
                *avc = avc
                    .clone()
                    .with_eye_height_from_head_bone(arg_f32(args, 0)?)
            }
            "eye_offset" => *avc = avc.clone().with_eye_offset(arg_f32_arr::<3>(args, 0)?)?,
            "head_ik_eye_height" => *avc = avc.clone().with_head_ik_eye_height(arg_f32(args, 0)?),
            "head_motion_gaze_policy" => {
                *avc = avc.clone().with_head_motion_gaze_policy(
                    crate::engine::ecs::component::HeadMotionGazePolicy::parse(arg_str(args, 0)?)
                        .ok_or_else(|| {
                        "AvatarControl.head_motion_gaze_policy expects 'live' or 'freeze'"
                            .to_string()
                    })?,
                )
            }
            "neck_pin_disabled" => *avc = avc.clone().without_neck_pin(),
            "collision_detail" => {
                *avc = avc.clone().with_collision_detail(
                    crate::engine::ecs::component::CollisionDetail::parse(arg_str(args, 0)?)
                        .ok_or_else(|| {
                            "AvatarControl.collision_detail expects 'simple' or 'detailed'"
                                .to_string()
                        })?,
                )
            }
            "posture" => {
                *avc = avc.clone().with_posture(
                    crate::engine::ecs::component::BodyPosture::parse(arg_str(args, 0)?)
                        .ok_or_else(|| {
                            "AvatarControl.posture expects 'vertical', 'auto', or 'horizontal'"
                                .to_string()
                        })?,
                )
            }
            "third_person" => avc.third_person = arg_bool(args, 0)?,
            "crouch_enabled" => *avc = avc.clone().with_crouch_enabled(arg_bool(args, 0)?),
            "crouch_sole_offsets" => {
                *avc = avc
                    .clone()
                    .with_crouch_sole_offsets(arg_f32_arr(args, 0)?, arg_f32_arr(args, 1)?)?
            }
            "crouch_knee_pole" => {
                *avc = avc.clone().with_crouch_knee_pole(arg_f32_arr(args, 0)?)?
            }
            "crouch_knee_limit" => *avc = avc.clone().with_crouch_knee_limit(arg_f32(args, 0)?)?,
            "crouch_support_margin" => {
                *avc = avc.clone().with_crouch_support_margin(arg_f32(args, 0)?)?
            }
            "neck_pin_enabled" => *avc = avc.clone().with_neck_pin_enabled(arg_bool(args, 0)?),
            "head_neck_body_enabled" => {
                *avc = avc.clone().with_head_neck_body_enabled(arg_bool(args, 0)?)
            }
            "neck_pitch" => {
                *avc = avc.clone().with_neck_pitch(
                    arg_f32(args, 0)?,
                    arg_f32(args, 1)?,
                    arg_f32(args, 2)?,
                )?
            }
            "neck_roll" => {
                *avc = avc
                    .clone()
                    .with_neck_roll(arg_f32(args, 0)?, arg_f32(args, 1)?)?
            }
            "mouth_open_rms_floor" => {
                *avc = avc.clone().with_mouth_open_rms_floor(arg_f32(args, 0)?)?
            }
            "mouth_open_rms_ceiling" => {
                *avc = avc.clone().with_mouth_open_rms_ceiling(arg_f32(args, 0)?)?
            }
            "mouth_open_rms_center_range" => {
                *avc = avc
                    .clone()
                    .with_mouth_open_rms_center_range(arg_f32(args, 0)?, arg_f32(args, 1)?)?
            }
            "mouth_open_amount" => *avc = avc.clone().with_mouth_open_amount(arg_f32(args, 0)?)?,
            "mouth_open_smoothing" => {
                *avc = avc.clone().with_mouth_open_smoothing(arg_f32(args, 0)?)?
            }
            _ => {}
        }
        return Ok(());
    }
    if let Some(config) = world
        .get_component_by_id_as::<HandTrackingComponent>(id)
        .cloned()
    {
        let updated = match method {
            "source" => config.source(arg_str(args, 0)?)?,
            "timeout" => config.timeout(arg_f32(args, 0)?)?,
            "release_duration" => config.release_duration(arg_f32(args, 0)?)?,
            _ => return Err(format!("unknown HandTracking builder '.{method}'")),
        };
        *world
            .get_component_by_id_as_mut::<HandTrackingComponent>(id)
            .unwrap() = updated;
        return Ok(());
    }
    if world
        .get_component_by_id_as::<HumanoidBoneMapComponent>(id)
        .is_some()
    {
        let updated = {
            let map = world
                .get_component_by_id_as::<HumanoidBoneMapComponent>(id)
                .unwrap()
                .clone();
            match method {
                "slot" => map.slot(arg_str(args, 0)?, arg_component_ref(world, args, 1)?)?,
                "absent" => map.absent(arg_str(args, 0)?)?,
                "automap_disable" => map.automap_disable(),
                _ => return Err(format!("unknown HumanoidBoneMap builder '.{method}'")),
            }
        };
        *world
            .get_component_by_id_as_mut::<HumanoidBoneMapComponent>(id)
            .unwrap() = updated;
        return Ok(());
    }
    if world
        .get_component_by_id_as::<MorphTargetMapComponent>(id)
        .is_some()
    {
        let updated = {
            let map = world
                .get_component_by_id_as::<MorphTargetMapComponent>(id)
                .unwrap()
                .clone();
            match method {
                "slot" => map.slot(arg_str(args, 0)?, arg_str(args, 1)?)?,
                _ => return Err(format!("unknown MorphTargetMap builder '.{method}'")),
            }
        };
        *world
            .get_component_by_id_as_mut::<MorphTargetMapComponent>(id)
            .unwrap() = updated;
        return Ok(());
    }
    if let Some(chat) = world.get_component_by_id_as_mut::<VoiceChatComponent>(id) {
        match method {
            "mode" => chat.gate.set_mode(VoiceMode::parse(arg_str(args, 0)?)?),
            "threshold" => chat.set_threshold(arg_f32(args, 0)?)?,
            "release_ms" => chat.set_release_ms(arg_f32(args, 0)?)?,
            "muted" => chat.gate.set_muted(arg_bool(args, 0)?),
            "enabled" => chat.enabled = arg_bool(args, 0)?,
            "ports" => {
                let port = |value: f32| {
                    if value.is_finite() && value.fract() == 0.0 && (1.0..=65_535.0).contains(&value) {
                        Ok(value as u16)
                    } else {
                        Err("VoiceChat.ports(host, client) requires UDP ports 1 to 65535".to_string())
                    }
                };
                let host = port(arg_f32(args, 0)?)?;
                let client = port(arg_f32(args, 1)?)?;
                if host == client {
                    return Err("VoiceChat.ports(host, client) requires two different ports".into());
                }
                chat.ports = (host, client);
            }
            _ => return Err(format!("unknown VoiceChat builder '.{method}'")),
        }
        return Ok(());
    }
    if let Some(input) = world.get_component_by_id_as_mut::<AudioInputComponent>(id) {
        match method {
            "enabled" => *input = input.clone().with_enabled(arg_bool(args, 0)?),
            _ => return Err(format!("unknown AudioInput builder '.{method}'")),
        }
        return Ok(());
    }
    if world
        .get_component_by_id_as::<AmplitudeComponent>(id)
        .is_some()
    {
        match method {
            "from" => {
                let source = arg_component_ref(world, args, 0)?;
                let resolved = resolve_component_ref(world, &source);
                if let Some(source_id) = resolved {
                    let is_audio_source = world
                        .get_component_by_id_as::<AudioInputComponent>(source_id)
                        .is_some()
                        || world
                            .get_component_by_id_as::<AudioClipComponent>(source_id)
                            .is_some()
                        || world
                            .get_component_by_id_as::<AudioOscillatorComponent>(source_id)
                            .is_some();
                    if !is_audio_source {
                        return Err("Amplitude.from(source) requires an AudioInput, AudioClip, or AudioOscillator".into());
                    }
                }
                let amplitude = world
                    .get_component_by_id_as_mut::<AmplitudeComponent>(id)
                    .unwrap();
                amplitude.source = Some(source);
                amplitude.resolved_source = None;
                amplitude.bump_generation(crate::engine::ecs::component::AmplitudeStatus::Pending);
            }
            "enabled" => {
                let enabled = arg_bool(args, 0)?;
                let amplitude = world
                    .get_component_by_id_as_mut::<AmplitudeComponent>(id)
                    .unwrap();
                *amplitude = amplitude.clone().with_enabled(enabled);
            }
            "highpass" => {
                let updated = world
                    .get_component_by_id_as::<AmplitudeComponent>(id)
                    .unwrap()
                    .clone()
                    .with_highpass(arg_f32(args, 0)?)?;
                *world
                    .get_component_by_id_as_mut::<AmplitudeComponent>(id)
                    .unwrap() = updated;
            }
            "highpass_resonance" => {
                let updated = world
                    .get_component_by_id_as::<AmplitudeComponent>(id)
                    .unwrap()
                    .clone()
                    .with_highpass_resonance(arg_f32(args, 0)?)?;
                *world
                    .get_component_by_id_as_mut::<AmplitudeComponent>(id)
                    .unwrap() = updated;
            }
            _ => return Err(format!("unknown Amplitude builder '.{method}'")),
        }
        return Ok(());
    }
    if world
        .get_component_by_id_as::<VolumeNormalizationComponent>(id)
        .is_some()
    {
        let current = world
            .get_component_by_id_as::<VolumeNormalizationComponent>(id)
            .unwrap()
            .clone();
        let updated = match method {
            "enabled" => current.with_enabled(arg_bool(args, 0)?),
            "gain_limits" => current.with_gain_limits(arg_f32(args, 0)?, arg_f32(args, 1)?)?,
            "target_rms" => current.with_target_rms(arg_f32(args, 0)?, arg_f32(args, 1)?)?,
            "activity_gate" => current.with_nonnegative("activity_gate", arg_f32(args, 0)?)?,
            "quiet_hold" => current.with_nonnegative("quiet_hold", arg_f32(args, 0)?)?,
            "high_hold" => current.with_nonnegative("high_hold", arg_f32(args, 0)?)?,
            "gain_rise" => current.with_nonnegative("gain_rise", arg_f32(args, 0)?)?,
            "gain_fall" => current.with_nonnegative("gain_fall", arg_f32(args, 0)?)?,
            "peak_headroom" => current.with_peak_headroom(arg_f32(args, 0)?)?,
            _ => return Err(format!("unknown VolumeNormalization builder '.{method}'")),
        };
        *world
            .get_component_by_id_as_mut::<VolumeNormalizationComponent>(id)
            .unwrap() = updated;
        return Ok(());
    }

    // Texture.camera(feed): resolve the camera before borrowing the texture.
    if method == "camera" && world.get_component_by_id_as::<TextureComponent>(id).is_some() {
        let selector = camera_capture_selector(world, args)?;
        if let Some(tex) = world.get_component_by_id_as_mut::<TextureComponent>(id) {
            *tex = TextureComponent::render_image(selector);
        }
        return Ok(());
    }
    if let Some(tex) = world.get_component_by_id_as_mut::<TextureComponent>(id) {
        match method {
            "render_image" => *tex = TextureComponent::render_image(arg_str(args, 0)?),
            "uri" | "with_uri" => *tex = TextureComponent::with_uri(arg_str(args, 0)?),
            "from_png" => *tex = TextureComponent::from_png(arg_str(args, 0)?),
            "from_dds" => *tex = TextureComponent::from_dds(arg_str(args, 0)?),
            _ => {}
        }
        return Ok(());
    }
    if let Some(grid) = world.get_component_by_id_as_mut::<GridComponent>(id) {
        match method {
            "spacing" => *grid = grid.with_spacing(arg_f32(args, 0)?),
            "size_x" => *grid = grid.with_size_x(arg_f32(args, 0)? as u32),
            "size_z" => *grid = grid.with_size_z(arg_f32(args, 0)? as u32),
            "enabled" => *grid = grid.with_enabled(arg_bool(args, 0)?),
            "hidden" => *grid = grid.with_hidden(arg_bool(args, 0)?),
            "selectable" => *grid = grid.with_selectable(arg_bool(args, 0)?),
            "visual_space" => {
                *grid =
                    grid.with_visual_space(GridVisualSpace::parse(arg_str(args, 0)?).ok_or_else(
                        || "Grid.visual_space expects 'local' or 'world'".to_string(),
                    )?)
            }
            _ => {}
        }
        return Ok(());
    }
    if let Some(transition) = world.get_component_by_id_as_mut::<TransitionComponent>(id) {
        match method {
            "on" => *transition = transition.on(),
            "off" => *transition = transition.off(),
            "enabled" => *transition = transition.enabled(arg_bool(args, 0)?),
            "duration_beats" => {
                *transition = transition.with_duration_beats(arg_f32(args, 0)? as f64)
            }
            "capture_from_current" => {
                *transition = transition.with_capture_from_current(arg_bool(args, 0)?)
            }
            "step" => *transition = transition.with_easing(TransitionEasing::Step),
            "linear" => *transition = transition.with_easing(TransitionEasing::Linear),
            "ease_in_quad" => *transition = transition.with_easing(TransitionEasing::EaseInQuad),
            "ease_out_quad" => *transition = transition.with_easing(TransitionEasing::EaseOutQuad),
            "ease_in_out_quad" => {
                *transition = transition.with_easing(TransitionEasing::EaseInOutQuad)
            }
            "ease_in_cubic" => *transition = transition.with_easing(TransitionEasing::EaseInCubic),
            "ease_out_cubic" => {
                *transition = transition.with_easing(TransitionEasing::EaseOutCubic)
            }
            "ease_in_out_cubic" => {
                *transition = transition.with_easing(TransitionEasing::EaseInOutCubic)
            }
            "ease_in_out_sine" => {
                *transition = transition.with_easing(TransitionEasing::EaseInOutSine)
            }
            "replace_same_target" => {
                *transition = transition.with_replace(TransitionReplacePolicy::ReplaceSameTarget)
            }
            "allow_parallel" => {
                *transition = transition.with_replace(TransitionReplacePolicy::AllowParallel)
            }
            _ => {}
        }
        return Ok(());
    }
    if let Some(uv) = world.get_component_by_id_as_mut::<UVComponent>(id) {
        if method == "uv" {
            *uv = uv.clone().with_uv(arg_f32(args, 0)?, arg_f32(args, 1)?);
        }
        return Ok(());
    }
    if let Some(ck) = world.get_component_by_id_as_mut::<ClockComponent>(id) {
        if method == "bpm" {
            *ck = ck.clone().with_bpm(arg_f32(args, 0)? as f64);
        }
        return Ok(());
    }
    if world
        .get_component_by_id_as::<AnimationComponent>(id)
        .is_some()
    {
        let scope_src = if method == "scope" {
            Some(arg_component_ref(world, args, 0)?)
        } else {
            None
        };
        let Some(anim) = world.get_component_by_id_as_mut::<AnimationComponent>(id) else {
            return Ok(());
        };
        match method {
            "playing" => *anim = anim.clone().with_state(AnimationState::Playing),
            "looping" => *anim = anim.clone().with_state(AnimationState::Looping),
            "paused" => *anim = anim.clone().with_state(AnimationState::Paused),
            "length" => {
                let n = arg_f32(args, 0)? as f64;
                *anim = anim.clone().with_length_beats(n);
            }
            "scope" => {
                *anim = anim
                    .clone()
                    .with_scope_source(scope_src.expect("scope arg pre-parsed"));
            }
            _ => {}
        }
        return Ok(());
    }
    if let Some(st) = world.get_component_by_id_as_mut::<StyleComponent>(id) {
        match method {
            "display" => {
                st.display = match arg_str(args, 0)? {
                    "block" => Some(Display::Block),
                    "inline" => Some(Display::Inline),
                    "inline_block" | "inline-block" => Some(Display::InlineBlock),
                    "flex" => Some(Display::Flex),
                    "none" => Some(Display::None),
                    _ => None,
                };
            }
            "width" => st.width = arg_size_dimension(args, 0)?,
            "height" => st.height = arg_size_dimension(args, 0)?,
            "box_sizing" => {
                st.box_sizing = match arg_str(args, 0)? {
                    "border_box" | "border-box" => BoxSizing::BorderBox,
                    "content_box" | "content-box" => BoxSizing::ContentBox,
                    _ => return Ok(()),
                };
            }
            "padding" => st.padding = EdgeInsets::all_dim(arg_size_dimension(args, 0)?),
            "padding_xy" => {
                st.padding =
                    EdgeInsets::axes_dim(arg_size_dimension(args, 0)?, arg_size_dimension(args, 1)?)
            }
            "margin" => st.margin = EdgeInsets::all_dim(arg_size_dimension(args, 0)?),
            "margin_xy" => {
                st.margin =
                    EdgeInsets::axes_dim(arg_size_dimension(args, 0)?, arg_size_dimension(args, 1)?)
            }
            "margin_top" => st.margin.top = arg_size_dimension(args, 0)?,
            "margin_right" => st.margin.right = arg_size_dimension(args, 0)?,
            "margin_bottom" => st.margin.bottom = arg_size_dimension(args, 0)?,
            "margin_left" => st.margin.left = arg_size_dimension(args, 0)?,
            "background_color" => st.background_color = Some(arg_f32_arr::<4>(args, 0)?),
            "background_z" => st.background_z = Some(arg_f32(args, 0)?),
            "color" => st.color = Some(arg_f32_arr::<4>(args, 0)?),
            "flex_direction" => {
                st.flex_direction = match arg_str(args, 0)? {
                    "row" | "Row" => FlexDirection::Row,
                    "column" | "Column" => FlexDirection::Column,
                    "row_reverse" | "RowReverse" => FlexDirection::RowReverse,
                    "column_reverse" | "ColumnReverse" => FlexDirection::ColumnReverse,
                    _ => return Ok(()),
                };
            }
            "justify_content" => {
                st.justify_content = match arg_str(args, 0)? {
                    "flex_start" | "start" => JustifyContent::FlexStart,
                    "flex_end" | "end" => JustifyContent::FlexEnd,
                    "center" => JustifyContent::Center,
                    "space_between" => JustifyContent::SpaceBetween,
                    "space_around" => JustifyContent::SpaceAround,
                    "space_evenly" => JustifyContent::SpaceEvenly,
                    _ => return Ok(()),
                };
            }
            "align_items" => {
                st.align_items = match arg_str(args, 0)? {
                    "stretch" => AlignItems::Stretch,
                    "flex_start" | "start" => AlignItems::FlexStart,
                    "flex_end" | "end" => AlignItems::FlexEnd,
                    "center" => AlignItems::Center,
                    "baseline" => AlignItems::Baseline,
                    _ => return Ok(()),
                };
            }
            "text_align" => {
                st.text_align = match arg_str(args, 0)? {
                    "left" => TextAlign::Left,
                    "center" => TextAlign::Center,
                    "right" => TextAlign::Right,
                    "auto" | "none" => TextAlign::Auto,
                    _ => return Ok(()),
                };
            }
            "font_size" => st.font_size = arg_size_dimension(args, 0)?,
            "vertical_align" => {
                st.vertical_align = match arg_str(args, 0)? {
                    "top" => VerticalAlign::Top,
                    "middle" | "center" => VerticalAlign::Middle,
                    "bottom" => VerticalAlign::Bottom,
                    "auto" | "none" => VerticalAlign::Auto,
                    _ => return Ok(()),
                };
            }
            "flex_grow" => st.flex_grow = arg_f32(args, 0)?,
            "flex_shrink" => st.flex_shrink = arg_f32(args, 0)?,
            "gap" => {
                st.row_gap = arg_f32(args, 0)?;
                st.column_gap = st.row_gap;
            }
            "row_gap" => st.row_gap = arg_f32(args, 0)?,
            "column_gap" => st.column_gap = arg_f32(args, 0)?,
            "position" => {
                st.position = match arg_str(args, 0)? {
                    "static" => Position::Static,
                    "relative" => Position::Relative,
                    "absolute" => Position::Absolute,
                    "fixed" => Position::Fixed,
                    _ => return Ok(()),
                };
            }
            "top" => st.top = Some(arg_size_dimension(args, 0)?),
            "right" => st.right = Some(arg_size_dimension(args, 0)?),
            "bottom" => st.bottom = Some(arg_size_dimension(args, 0)?),
            "left" => st.left = Some(arg_size_dimension(args, 0)?),
            "overflow" => {
                st.overflow = match arg_str(args, 0)? {
                    "visible" => Overflow::Visible,
                    "hidden" => Overflow::Hidden,
                    "scroll" => Overflow::Scroll,
                    "auto" => Overflow::Auto,
                    _ => return Ok(()),
                };
            }
            "z_index" => st.z_index = Some(arg_f32(args, 0)? as i32),
            "flex_wrap" => {
                st.flex_wrap = match arg_str(args, 0)? {
                    "nowrap" | "no_wrap" => FlexWrap::NoWrap,
                    "wrap" => FlexWrap::Wrap,
                    "wrap_reverse" => FlexWrap::WrapReverse,
                    _ => return Ok(()),
                };
            }
            "word_wrap" => {
                st.word_wrap = match arg_str(args, 0)? {
                    "normal" => Some(WordWrapMode::Normal),
                    "break_word" | "break-word" => Some(WordWrapMode::BreakWord),
                    "break_all" | "break-all" => Some(WordWrapMode::BreakAll),
                    _ => None,
                };
            }
            "word_wrap_tokens" => {
                st.word_wrap_tokens = Some(arg_str_vec(args, 0)?);
            }
            _ => {}
        }
        return Ok(());
    }
    println!("[registry] unhandled call '{method}' on component {id:?}");
    Ok(())
}

fn apply_positional(world: &mut World, id: ComponentId, val: &Value) -> Result<(), String> {
    if let Value::String(s) = val {
        if let Some(t) = world.get_component_by_id_as_mut::<TextComponent>(id) {
            t.text = s.clone();
            return Ok(());
        }
        if let Some(ti) = world.get_component_by_id_as_mut::<TextInputComponent>(id) {
            ti.set_text(s.clone());
            return Ok(());
        }
    }
    println!("[registry] unhandled positional on component {id:?}");
    Ok(())
}

// ---------------------------------------------------------------------------
// Transform builder helper
// ---------------------------------------------------------------------------

fn apply_transform_builder(
    c: TransformComponent,
    method: &str,
    args: &[Value],
) -> Result<TransformComponent, String> {
    match method {
        "position" => Ok(c.with_position(
            arg_world_f32(args, 0)?,
            arg_world_f32(args, 1)?,
            arg_world_f32(args, 2)?,
        )),
        "scale" => Ok(c.with_scale(
            arg_world_f32(args, 0)?,
            arg_world_f32(args, 1)?,
            arg_world_f32(args, 2)?,
        )),
        "rotation" | "rotation_euler" => {
            Ok(c.with_rotation_euler(arg_f32(args, 0)?, arg_f32(args, 1)?, arg_f32(args, 2)?))
        }
        "looking_at" => Ok(c.with_looking_at(arg_f32_arr::<3>(args, 0)?)),
        // Lossless quaternion form — used by `to_mms_ast` so saved/cloned
        // transforms reproduce exactly, including arbitrary axis rotations.
        "rotation_quat" | "quaternion" | "quat" => Ok(c.with_rotation_quat(arg_f32_quat(args)?)),
        other => {
            println!("[registry] unknown Transform builder: '{other}'");
            Ok(c)
        }
    }
}

fn arg_f32_quat(args: &[Value]) -> Result<[f32; 4], String> {
    match args {
        [Value::Array(_)] => val_as_f32_array::<4>(&args[0]),
        [_, _, _, _] => Ok([
            arg_f32(args, 0)?,
            arg_f32(args, 1)?,
            arg_f32(args, 2)?,
            arg_f32(args, 3)?,
        ]),
        other => Err(format!(
            "expected quaternion as four numeric args or one vec4 array, got {:?}",
            other
        )),
    }
}

fn apply_fit_bounds_ctor(
    c: &mut FitBoundsComponent,
    method: &str,
    args: &[Value],
) -> Result<(), String> {
    match method {
        "renderable_only" => c.mode = FitBoundsMode::RenderableOnly,
        "layout_aware" => c.mode = FitBoundsMode::LayoutAware,
        "to" => {
            c.target = FitBoundsTarget::ExplicitBounds;
            c.target_bounds = val_as_f32_array::<6>(&Value::Array(args.to_vec()))?;
        }
        "to_container" => c.target = FitBoundsTarget::ParentPaddingBox,
        other => {
            println!("[registry] unknown FitBounds builder: '{other}'");
        }
    }
    Ok(())
}

fn apply_layout_bounds_ctor(
    c: &mut LayoutBoundsComponent,
    method: &str,
    args: &[Value],
) -> Result<(), String> {
    match method {
        "content_box" => {
            c.content_local = crate::engine::graphics::bounds::Aabb {
                min: val_as_f32_array::<3>(&args[0])?,
                max: val_as_f32_array::<3>(&args[1])?,
            };
        }
        "padding_box" => {
            c.padding_local = crate::engine::graphics::bounds::Aabb {
                min: val_as_f32_array::<3>(&args[0])?,
                max: val_as_f32_array::<3>(&args[1])?,
            };
        }
        other => {
            println!("[registry] unknown LayoutBounds builder: '{other}'");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ecs::component::RayCastComponent;
    use crate::scripting::tree_build::{TreeBuild, n, s, tree};
    #[test]
    fn legacy_eye_offset_without_arguments_returns_error() {
        let ce = tree("AVC").call("eye_offset", []);
        let mut world = World::default();
        let mut emit = crate::engine::ecs::RxWorld::default();
        assert!(spawn_tree(&ce, None, &mut world, &mut emit).is_err());
    }

    #[test]
    fn legacy_keyframe_spawn_is_rejected_before_world_mutation() {
        let ce = tree("Keyframe").ctor("at", [n(1.0)]);

        let mut world = World::default();
        let mut emit = crate::engine::ecs::RxWorld::default();
        let error = spawn_tree(&ce, None, &mut world, &mut emit).unwrap_err();
        assert!(error.contains("RuntimeSpec"), "{error}");
        assert_eq!(world.all_components().count(), 0);
    }

    #[test]
    fn raycast_distance_builders_require_a_valid_interval() {
        let mut world = World::default();
        let raycast = world.add_component(RayCastComponent::event_driven());

        apply_call(&mut world, raycast, "min_distance", &[Value::Number(0.75)]).unwrap();
        assert_eq!(
            world
                .get_component_by_id_as::<RayCastComponent>(raycast)
                .unwrap()
                .min_distance,
            0.75
        );

        for (method, value) in [
            ("min_distance", -0.1),
            ("min_distance", 201.0),
            ("max_distance", 0.5),
            ("max_distance", f64::NAN),
        ] {
            assert!(
                apply_call(&mut world, raycast, method, &[Value::Number(value)]).is_err(),
                "{method}({value}) should be rejected"
            );
        }
    }

    #[test]
    fn eye_tracking_head_rotation_compensation_builder_is_applied() {
        let ce = tree("XREyeTracking")
            .ctor("on", [])
            .call("head_rotation_compensation", [s("cancel")]);

        let mut world = World::default();
        let mut emit = crate::engine::ecs::RxWorld::default();
        let id = spawn_tree(&ce, None, &mut world, &mut emit).expect("spawn eye tracker");

        assert_eq!(
            world
                .get_component_by_id_as::<XREyeTrackingComponent>(id)
                .unwrap()
                .head_rotation_compensation,
            crate::engine::ecs::component::HeadRotationCompensation::CancelHeadRotation,
        );
    }

    #[test]
    fn pupil_direction_tracking_builder_is_shared_by_generic_and_direct_trackers() {
        let mut world = World::default();
        for component in ["XREyeTracking", "VRChatOSCEyeTracking", "HTCEyeTracking"] {
            let id = create_component(&mut world, component, Some("on"), &[]).unwrap();
            apply_call(
                &mut world,
                id,
                "enable_pupil_direction_tracking",
                &[Value::Bool(true)],
            )
            .unwrap();
            let enabled = world
                .get_component_by_id_as::<XREyeTrackingComponent>(id)
                .map(|tracker| tracker.enable_pupil_direction_tracking)
                .or_else(|| {
                    world
                        .get_component_by_id_as::<VRChatOSCEyeTrackingComponent>(id)
                        .map(|tracker| tracker.enable_pupil_direction_tracking)
                })
                .or_else(|| {
                    world
                        .get_component_by_id_as::<HTCEyeTrackingComponent>(id)
                        .map(|tracker| tracker.enable_pupil_direction_tracking)
                });
            assert_eq!(enabled, Some(true), "{component}");
        }
    }

    #[test]
    fn canonical_eye_tracking_source_components_are_constructible() {
        let mut world = World::default();

        let osc = create_component(&mut world, "VRChatOSCEyeTracking", Some("on"), &[])
            .expect("spawn canonical VRChat OSC tracker");
        assert!(
            world
                .get_component_by_id_as::<VRChatOSCEyeTrackingComponent>(osc)
                .is_some()
        );

        let htc = create_component(&mut world, "HTCEyeTracking", Some("on"), &[])
            .expect("spawn canonical HTC tracker");
        assert!(
            world
                .get_component_by_id_as::<HTCEyeTrackingComponent>(htc)
                .is_some()
        );

        let mediapipe = create_component(&mut world, "MediaPipeEyeTracking", Some("on"), &[])
            .expect("spawn MediaPipe configuration placeholder");
        assert!(
            world
                .get_component_by_id_as::<MediaPipeEyeTrackingComponent>(mediapipe)
                .is_some()
        );
    }

    #[test]
    fn generic_eye_tracking_priority_builder_is_strict_and_ordered() {
        let mut world = World::default();
        let selector = world.add_component(XREyeTrackingComponent::on());
        apply_call(
            &mut world,
            selector,
            "priority",
            &[Value::Array(vec![
                Value::String("vrchat_osc".into()),
                Value::String("htc".into()),
                Value::String("mediapipe".into()),
            ])],
        )
        .unwrap();
        assert_eq!(
            world
                .get_component_by_id_as::<XREyeTrackingComponent>(selector)
                .unwrap()
                .priority,
            vec![
                EyeTrackingSource::VrChatOsc,
                EyeTrackingSource::Htc,
                EyeTrackingSource::MediaPipe,
            ]
        );

        for invalid in [
            Value::Array(vec![]),
            Value::Array(vec![Value::String("unknown".into())]),
            Value::Array(vec![
                Value::String("htc".into()),
                Value::String("htc".into()),
            ]),
        ] {
            assert!(apply_call(&mut world, selector, "priority", &[invalid]).is_err());
        }
    }

    #[test]
    fn eye_tracking_rotation_limit_builders_match_for_both_trackers() {
        let mut world = World::default();
        for htc in [false, true] {
            let id = if htc {
                world.add_component(XREyeTrackingHtcComponent::on())
            } else {
                world.add_component(XREyeTrackingComponent::on())
            };
            apply_call(
                &mut world,
                id,
                "rotation_limits",
                &[
                    Value::Number(0.1),
                    Value::Number(0.2),
                    Value::Number(0.3),
                    Value::Number(0.4),
                ],
            )
            .unwrap();
            apply_call(
                &mut world,
                id,
                "rotation_limits_per_eye",
                &[
                    Value::Array(vec![
                        Value::Number(0.5),
                        Value::Number(0.6),
                        Value::Number(0.7),
                        Value::Number(0.8),
                    ]),
                    Value::Array(vec![
                        Value::Number(0.9),
                        Value::Number(1.0),
                        Value::Number(1.1),
                        Value::Number(1.2),
                    ]),
                ],
            )
            .unwrap();
            let limits = if htc {
                let tracker = world
                    .get_component_by_id_as::<XREyeTrackingHtcComponent>(id)
                    .unwrap();
                (tracker.rotation_limits, tracker.rotation_limits_per_eye)
            } else {
                let tracker = world
                    .get_component_by_id_as::<XREyeTrackingComponent>(id)
                    .unwrap();
                (tracker.rotation_limits, tracker.rotation_limits_per_eye)
            };
            assert_eq!(limits.0.unwrap().right, 0.2);
            assert_eq!(limits.1[0].unwrap().up, 0.7);
            assert_eq!(limits.1[1].unwrap().down, 1.2);
        }
    }

    #[test]
    fn eye_tracking_rotation_limits_reject_negative_and_non_finite_values() {
        let mut world = World::default();
        let id = world.add_component(XREyeTrackingComponent::on());
        assert!(
            apply_call(
                &mut world,
                id,
                "rotation_limits",
                &[
                    Value::Number(-0.1),
                    Value::Number(0.0),
                    Value::Number(0.0),
                    Value::Number(0.0)
                ],
            )
            .is_err()
        );
        assert!(
            apply_call(
                &mut world,
                id,
                "rotation_limits",
                &[
                    Value::Number(f64::INFINITY),
                    Value::Number(0.0),
                    Value::Number(0.0),
                    Value::Number(0.0)
                ],
            )
            .is_err()
        );
    }

    #[test]
    fn avatar_control_head_motion_gaze_policy_builder_is_applied() {
        let ce = tree("AvatarControl").call("head_motion_gaze_policy", [s("freeze")]);

        let mut world = World::default();
        let mut emit = crate::engine::ecs::RxWorld::default();
        let id = spawn_tree(&ce, None, &mut world, &mut emit).expect("spawn avatar control");

        assert_eq!(
            world
                .get_component_by_id_as::<AvatarControlComponent>(id)
                .unwrap()
                .head_motion_gaze_policy,
            crate::engine::ecs::component::HeadMotionGazePolicy::Freeze,
        );
    }
}

/// `Texture.camera(feed)`: the runtime texture a capture-target Camera3D
/// publishes into (`Camera3DComponent::capture_selector`).
fn camera_capture_selector(world: &World, args: &[Value]) -> Result<String, String> {
    let Some(Value::ComponentObject { id, .. }) = args.first() else {
        return Err("Texture.camera expects a Camera3D component".into());
    };
    if world.get_component_by_id_as::<Camera3DComponent>(*id).is_none() {
        return Err("Texture.camera expects a Camera3D component".into());
    }
    let guid = world
        .get_component_node(*id)
        .map(|node| node.guid)
        .ok_or("Texture.camera: the camera has no identity")?;
    Ok(Camera3DComponent::capture_selector(guid))
}
