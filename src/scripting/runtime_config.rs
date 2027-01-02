//! The crate-owned MMS runtime specification used by Mittens.
//!
//! Component names, aliases, and the migrated constructor/body vocabulary are
//! authoritative here. The legacy registry remains the host implementation
//! while its declarations move into this specification.

#[path = "runtime_component_common.rs"]
pub(super) mod component_common;
#[path = "registries/eye_tracking_runtime_config.rs"]
mod eye_tracking_runtime_config;
#[path = "registries/multiplayer_runtime_config.rs"]
mod multiplayer_runtime_config;
#[path = "registries/motion_blend_runtime_config.rs"]
mod motion_blend_runtime_config;
#[path = "registries/replicated_runtime_config.rs"]
mod replicated_runtime_config;
#[path = "registries/mediapipe_tracking_runtime_config.rs"]
mod mediapipe_tracking_runtime_config;
#[path = "registries/actor_runtime_config.rs"]
mod actor_runtime_config;
#[path = "registries/renderable_runtime_config.rs"]
mod renderable_runtime_config;
#[path = "registries/spring_runtime_config.rs"]
mod spring_runtime_config;
use meow_meow_script as mms;
#[path = "builtin_api_config.rs"]
mod builtin_api_config;
#[path = "registries/interaction_runtime_config.rs"]
mod interaction_runtime_config;
#[path = "registries/material_runtime_config.rs"]
mod material_runtime_config;

#[path = "runtime_bindings.rs"]
mod runtime_bindings;
pub use runtime_bindings::{ComponentInitializerKind, MittensApi, MittensBinding};

/// The crate-owned runtime and matching Mittens bindings from one build.
pub type MittensRuntime = mms::ConfiguredRuntime<MittensBinding>;

pub(super) fn component_signature(arguments: impl Into<Vec<mms::ValueType>>) -> mms::ValueSignature {
    mms::ValueSignature::new(arguments, mms::ValueType::Component)
}

fn optional_component_signature(
    arguments: impl Into<Vec<mms::ValueType>>,
    minimum_arguments: usize,
) -> mms::ValueSignature {
    mms::ValueSignature::with_optional(arguments, minimum_arguments, mms::ValueType::Component)
}

fn constructor_and_builder(
    component: &mut mms::ComponentBuilder<'_, MittensBinding>,
    name: &str,
    signature: mms::ValueSignature,
) {
    component
        .constructor(name, signature.clone())
        .builder_call(name, signature);
}

fn host_constructor(
    component: &mut mms::ComponentBuilder<'_, MittensBinding>,
    canonical: &'static str,
    name: &'static str,
    signature: mms::ValueSignature,
) {
    component.host_constructor(
        name,
        signature,
        MittensBinding::ComponentConstructor {
            component: canonical,
            name: Some(name),
        },
    );
}

fn host_builder_call(
    component: &mut mms::ComponentBuilder<'_, MittensBinding>,
    canonical: &'static str,
    name: &'static str,
    signature: mms::ValueSignature,
) {
    component.host_builder_call(
        name,
        signature,
        MittensBinding::ComponentInitializer {
            component: canonical,
            name,
            kind: ComponentInitializerKind::Call,
        },
    );
}

fn host_property(
    component: &mut mms::ComponentBuilder<'_, MittensBinding>,
    canonical: &'static str,
    name: &'static str,
    value_type: mms::ValueType,
) {
    component.host_property(
        name,
        value_type,
        MittensBinding::ComponentInitializer {
            component: canonical,
            name,
            kind: ComponentInitializerKind::Property,
        },
    );
}

pub(super) fn host_method(
    component: &mut mms::ComponentBuilder<'_, MittensBinding>,
    canonical: &'static str,
    name: &'static str,
    signature: mms::ValueSignature,
) {
    component.method(
        name,
        signature,
        MittensBinding::ComponentMethod {
            component: canonical,
            name,
        },
    );
}

fn host_constructor_and_builder(
    component: &mut mms::ComponentBuilder<'_, MittensBinding>,
    canonical: &'static str,
    name: &'static str,
    signature: mms::ValueSignature,
) {
    host_constructor(component, canonical, name, signature.clone());
    host_builder_call(component, canonical, name, signature);
}

fn no_arg_constructors(component: &mut mms::ComponentBuilder<'_, MittensBinding>, names: &[&str]) {
    for name in names {
        component.constructor(*name, component_signature([]));
    }
}

fn no_arg_builders(component: &mut mms::ComponentBuilder<'_, MittensBinding>, names: &[&str]) {
    for name in names {
        component.builder_call(*name, component_signature([]));
    }
}

fn no_arg_constructors_and_builders(
    component: &mut mms::ComponentBuilder<'_, MittensBinding>,
    names: &[&str],
) {
    no_arg_constructors(component, names);
    no_arg_builders(component, names);
}

/// Build the strict MMS vocabulary and its opaque engine binding table.
pub fn build_mittens_runtime() -> Result<MittensRuntime, mms::RuntimeSpecError> {
    let mut builder = mms::RuntimeSpec::builder::<MittensBinding>();
    builder
        .component_name_policy(mms::ComponentNamePolicy::StrictRegistered)
        .with_standard_builtins()
        // MusicNote.c(octave, beats, voice): a note table, Mittens' own. Its
        // calls schedule audio, so a keyframe runs them in its audio pass.
        .pure_builtin("MusicNote", mms::ValueSignature::any())
        .receiver_effect("MusicNote", mms::Effect::Audio);
    // Methods whose only effect is on the world or what's drawn: a keyframe
    // made of just these skips its audio pass.
    for method in [
        "update_transform", "set_intensity", "set_text", "attach", "detach", "remove",
        "set_visible", "set_enabled",
    ] {
        builder.method_effect(method, mms::Effect::Visual);
    }

    crate::scripting::rigging_binding::register(&mut builder);

    for &canonical in crate::scripting::component_registry::SUPPORTED_COMPONENT_NAMES {
        // `MusicNote` is both Mittens' note table (a builtin, above) and an
        // engine component name. The RuntimeSpec correctly rejects that
        // ambiguous global declaration; resolving the spelling is a separate
        // vocabulary decision. The `NOTE` component shortform stays
        // on the legacy path until then.
        if canonical == "MusicNote" {
            continue;
        }
        builder.component(canonical, |component| {
            component_common::register(component, canonical);
            // Calls on a variable holding one run in a keyframe's audio pass.
            if matches!(canonical, "AudioClip" | "AudioOscillator" | "AudioGain") {
                component.effect(mms::Effect::Audio);
            }

            let floats = |count| component_signature(vec![mms::ValueType::F32; count]);
            let unsigned = |count| component_signature(vec![mms::ValueType::U32; count]);
            let booleans = |count| component_signature(vec![mms::ValueType::Bool; count]);
            let strings = |count| component_signature(vec![mms::ValueType::String; count]);
            let any = |count| component_signature(vec![mms::ValueType::Any; count]);
            let no_args = || component_signature([]);

            let method = |arguments, result| mms::ValueSignature::new(arguments, result);
            match canonical {
                "Transform" => {
                    for name in ["set_particle_emission", "set_tube_trail"] {
                        host_method(
                            component,
                            canonical,
                            name,
                            mms::ValueSignature::with_optional(
                                vec![mms::ValueType::Component, mms::ValueType::Table],
                                0,
                                mms::ValueType::Null,
                            ),
                        );
                    }
                    for name in ["set_translation", "set_rotation_quat"] {
                        host_method(
                            component,
                            canonical,
                            name,
                            mms::ValueSignature::with_optional(
                                vec![mms::ValueType::Array, mms::ValueType::String],
                                1,
                                mms::ValueType::Null,
                            ),
                        );
                    }
                    host_method(
                        component,
                        canonical,
                        "local_bounds",
                        method(vec![], mms::ValueType::Any),
                    );
                    // Switch drawing of this subtree off and on; it keeps
                    // its state, scripts and collision meanwhile.
                    host_method(
                        component,
                        canonical,
                        "set_rendered",
                        method(vec![mms::ValueType::Bool], mms::ValueType::Null),
                    );
                    host_method(
                        component,
                        canonical,
                        "update_transform",
                        mms::ValueSignature::with_optional(
                            vec![mms::ValueType::Array; 3],
                            1,
                            mms::ValueType::Null,
                        ),
                    );
                    host_method(
                        component,
                        canonical,
                        "rest_relative_rotation",
                        method(vec![mms::ValueType::Array], mms::ValueType::Null),
                    );
                    host_method(
                        component,
                        canonical,
                        "look_at",
                        method(vec![mms::ValueType::Array], mms::ValueType::Null),
                    );
                    host_method(
                        component,
                        canonical,
                        "translation",
                        method(vec![], mms::ValueType::Array),
                    );
                    // Null at the top of a tree.
                    host_method(
                        component,
                        canonical,
                        "parent_transform",
                        method(vec![], mms::ValueType::Any),
                    );
                    host_method(
                        component,
                        canonical,
                        "carrier_velocity",
                        method(vec![], mms::ValueType::Array),
                    );
                    host_method(
                        component,
                        canonical,
                        "trs",
                        mms::ValueSignature::with_optional(
                            vec![mms::ValueType::Any],
                            0,
                            mms::ValueType::Any,
                        ),
                    );
                    host_method(
                        component,
                        canonical,
                        "world_trs",
                        mms::ValueSignature::with_optional(
                            vec![mms::ValueType::Any],
                            0,
                            mms::ValueType::Any,
                        ),
                    );
                }
                "TransformWorld" => {
                    host_method(
                        component,
                        canonical,
                        "trs",
                        mms::ValueSignature::with_optional(
                            vec![mms::ValueType::Any],
                            0,
                            mms::ValueType::Any,
                        ),
                    );
                }
                "PoseCapturePose" => {
                    for name in ["apply", "overlay"] {
                        host_method(
                            component,
                            canonical,
                            name,
                            method(vec![mms::ValueType::Component], mms::ValueType::Null),
                        );
                    }
                    host_method(
                        component,
                        canonical,
                        "apply_blended",
                        method(
                            vec![mms::ValueType::Component, mms::ValueType::F32],
                            mms::ValueType::Null,
                        ),
                    );
                }
                "Emissive" => {
                    host_method(
                        component,
                        canonical,
                        "set_intensity",
                        method(vec![mms::ValueType::F32], mms::ValueType::Null),
                    );
                    for name in ["on", "off"] {
                        host_method(
                            component,
                            canonical,
                            name,
                            method(vec![], mms::ValueType::Null),
                        );
                    }
                }
                "Raycast" => {
                    host_method(
                        component,
                        canonical,
                        "request_raycast",
                        method(vec![], mms::ValueType::Null),
                    );
                    host_method(
                        component,
                        canonical,
                        "request_raycast_from",
                        method(vec![mms::ValueType::Component], mms::ValueType::Null),
                    );
                }
                "AudioBandPassFilter" => host_method(
                    component,
                    canonical,
                    "set_center_hz",
                    method(vec![mms::ValueType::F32], mms::ValueType::Null),
                ),
                "HttpClient" => {
                    for name in ["get", "delete"] {
                        host_method(
                            component,
                            canonical,
                            name,
                            method(vec![mms::ValueType::String], mms::ValueType::Null),
                        );
                    }
                    for name in ["post", "put"] {
                        host_method(
                            component,
                            canonical,
                            name,
                            method(vec![mms::ValueType::String; 2], mms::ValueType::Null),
                        );
                    }
                }
                "HttpServer" => host_method(
                    component,
                    canonical,
                    "reply_text",
                    method(
                        vec![
                            mms::ValueType::Table,
                            mms::ValueType::U16,
                            mms::ValueType::String,
                        ],
                        mms::ValueType::Null,
                    ),
                ),
                _ => {}
            }

            match canonical {
                "Transform" => {
                    for method in ["position", "scale", "rotation", "rotation_euler"] {
                        host_constructor_and_builder(component, canonical, method, floats(3));
                    }
                    for method in ["rotation_quat", "quaternion", "quat"] {
                        constructor_and_builder(component, method, floats(4));
                    }
                    constructor_and_builder(component, "looking_at", any(1));
                }
                "Renderable" => renderable_runtime_config::configure(component),
                "CombineMesh" => no_arg_constructors(component, &["keep_transforms"]),
                "ImplicitSurface" | "ImplicitSphere" | "Destroyable" | "Damage" | "Blastable"
                | "Pushable" => {
                    geometry_binding::register(component, canonical)
                }
                "Color" => {
                    host_constructor(component, canonical, "rgba", floats(4));
                }
                "ViewFollow" => {
                    component.constructor("source", any(1));
                }
                "LOD" => {
                    for method in ["level", "hysteresis", "radius"] {
                        host_constructor_and_builder(component, canonical, method, floats(1));
                    }
                }
                "Refraction" | "RoughTransmission" => {
                    for method in ["ior", "thickness", "strength", "edge_fade"] {
                        host_constructor_and_builder(component, canonical, method, floats(1));
                    }
                    if canonical == "RoughTransmission" {
                        host_constructor_and_builder(component, canonical, "roughness", floats(1));
                    }
                }
                "BackgroundColor" => {
                    host_constructor(component, canonical, "rgba", floats(4));
                }
                "Camera3D" => {
                    for method in ["enabled"] {
                        host_constructor_and_builder(component, canonical, method, booleans(1));
                    }
                    for method in ["fov", "near", "far"] {
                        host_constructor_and_builder(component, canonical, method, floats(1));
                    }
                    constructor_and_builder(component, "target", strings(1));
                    // A capture target renders only into its texture, on capture().
                    host_constructor_and_builder(component, canonical, "capture_target", floats(2));
                    host_method(component, "Camera3D", "capture", mms::ValueSignature::new([], mms::ValueType::Null));
                }
                "Camera2D" => constructor_and_builder(component, "target", strings(1)),
                "CameraXR" => super::camera_xr_binding::configure(component),
                "Emissive" => {
                    host_constructor(component, canonical, "on", no_args());
                    host_constructor(component, canonical, "off", no_args());
                    host_builder_call(component, canonical, "intensity", floats(1));
                }
                "AmbientLight" => {
                    host_constructor(component, canonical, "rgb", floats(3));
                    host_method(
                        component,
                        canonical,
                        "set_rgb",
                        method(vec![mms::ValueType::F32; 3], mms::ValueType::Null),
                    );
                }
                "DirectionalLight" | "PointLight" | "SpotLight" | "TubeLight" => {
                    if canonical == "DirectionalLight" {
                        host_constructor_and_builder(component, canonical, "intensity", floats(1));
                        host_constructor_and_builder(component, canonical, "color", floats(3));
                        host_method(
                            component,
                            canonical,
                            "set_rgb",
                            method(vec![mms::ValueType::F32; 3], mms::ValueType::Null),
                        );
                    } else {
                        constructor_and_builder(component, "intensity", floats(1));
                        constructor_and_builder(component, "color", floats(3));
                    }
                    if canonical != "SpotLight" {
                        host_method(
                            component,
                            canonical,
                            "set_intensity",
                            method(vec![mms::ValueType::F32], mms::ValueType::Null),
                        );
                    }
                    if canonical != "DirectionalLight" {
                        constructor_and_builder(component, "distance", floats(1));
                    }
                    if matches!(canonical, "PointLight" | "TubeLight") {
                        host_method(
                            component,
                            canonical,
                            "set_distance",
                            method(vec![mms::ValueType::F32], mms::ValueType::Null),
                        );
                    }
                    if canonical == "SpotLight" {
                        constructor_and_builder(component, "angle", floats(1));
                        constructor_and_builder(component, "penumbra", floats(1));
                    }
                    if canonical == "TubeLight" {
                        constructor_and_builder(component, "length", floats(1));
                        constructor_and_builder(component, "frequency", floats(1));
                        constructor_and_builder(component, "phase", floats(1));
                    }
                }
                "Bloom" => {
                    host_constructor(component, canonical, "on", no_args());
                    host_constructor(component, canonical, "off", no_args());
                    host_constructor(component, canonical, "intensity", floats(1));
                    host_constructor(component, canonical, "radius_ndc", floats(1));
                    host_constructor(component, canonical, "emissive_scale", floats(1));
                    host_constructor(component, canonical, "half_res", booleans(1));
                    host_constructor(component, canonical, "output_texture", strings(1));
                    host_builder_call(component, canonical, "enabled", booleans(1));
                    host_builder_call(component, canonical, "intensity", floats(1));
                    host_builder_call(component, canonical, "radius_ndc", floats(1));
                    host_builder_call(component, canonical, "emissive_scale", floats(1));
                    host_builder_call(component, canonical, "half_res", booleans(1));
                    host_builder_call(component, canonical, "output_texture", strings(1));
                }
                "BlurPass" => {
                    host_constructor(component, canonical, "on", no_args());
                    host_constructor(component, canonical, "off", no_args());
                    host_constructor(component, canonical, "enabled", booleans(1));
                    host_constructor(component, canonical, "radius_ndc", floats(1));
                    host_constructor(component, canonical, "half_res", booleans(1));
                    host_builder_call(component, canonical, "enabled", booleans(1));
                    host_builder_call(component, canonical, "radius_ndc", floats(1));
                    host_builder_call(component, canonical, "half_res", booleans(1));
                }
                "RenderGraph" => {
                    host_constructor(component, canonical, "on", no_args());
                    host_constructor(component, canonical, "off", no_args());
                    component.builder_call("enabled", booleans(1));
                }
                "RendererSettings" => renderer_settings_binding::register(component, canonical),
                "WalkingIK" => walking_ik_binding::register(component),
                "Grid" => {
                    constructor_and_builder(component, "spacing", floats(1));
                    for method in ["size_x", "size_z"] {
                        constructor_and_builder(component, method, unsigned(1));
                    }
                    constructor_and_builder(component, "hidden", booleans(1));
                    component
                        .builder_call("enabled", booleans(1))
                        .builder_call("selectable", booleans(1))
                        .builder_call("visual_space", strings(1));
                }
                "HttpClient" => {
                    constructor_and_builder(component, "enabled", booleans(1));
                    constructor_and_builder(
                        component,
                        "timeout_ms",
                        component_signature([mms::ValueType::U64]),
                    );
                }
                "HttpServer" => {
                    constructor_and_builder(component, "bind", strings(1));
                    constructor_and_builder(component, "enabled", booleans(1));
                }
                "XREyeTracking"
                | "XREyeTrackingHTC"
                | "VRChatOSCEyeTracking"
                | "HTCEyeTracking"
                | "MediaPipeEyeTracking" => {
                    eye_tracking_runtime_config::configure(component, canonical)
                }
                "UdpSocket" | "UdpPublication" | "UdpSubscription" => {
                    super::udp_channel_api::configure(component, canonical)
                }
                "MultiplayerSession" => {
                    multiplayer_runtime_config::configure(component, canonical)
                }
                "MotionBlend" | "MotionProbe" => {
                    motion_blend_runtime_config::configure(component, canonical)
                }
                "Replicated" | "ReplicationScope" => {
                    replicated_runtime_config::configure(component, canonical)
                }
                "MediaPipeTracking" => {
                    mediapipe_tracking_runtime_config::configure(component, canonical)
                }
                "PathGraph" => super::path_graph_api::configure(component, canonical),
                "Actor" | "Player" | "Agent" => actor_runtime_config::configure(component, canonical),
                "GridBinding" => {
                    component.constructor("grid", any(1));
                }
                "Opacity" => {
                    constructor_and_builder(component, "opacity", floats(1));
                    no_arg_constructors(component, &["multiple_layers"]);
                    no_arg_builders(component, &["multiple_layers"]);
                }
                "Input" => {
                    constructor_and_builder(component, "speed", floats(1));
                    component.builder_call("enabled", booleans(1));
                    component.builder_call("translation_enabled", booleans(1));
                    component.builder_call("rotation_enabled", booleans(1));
                    for method_name in ["enable", "disable"] {
                        host_method(
                            component,
                            canonical,
                            method_name,
                            method(vec![], mms::ValueType::Null),
                        );
                    }
                    for method_name in ["set_translation_enabled", "set_rotation_enabled"] {
                        host_method(
                            component,
                            canonical,
                            method_name,
                            method(vec![mms::ValueType::Bool], mms::ValueType::Null),
                        );
                    }
                }
                "InputXR" => {
                    no_arg_constructors(component, &["on", "off"]);
                    // Holds the head at a transform, letting through a share
                    // of the headset's motion (0 freezes, 1 follows).
                    host_method(
                        component,
                        canonical,
                        "lock_head",
                        method(
                            vec![
                                mms::ValueType::Component,
                                mms::ValueType::F32,
                                mms::ValueType::F32,
                            ],
                            mms::ValueType::Null,
                        ),
                    );
                    host_method(
                        component,
                        canonical,
                        "unlock_head",
                        method(vec![], mms::ValueType::Null),
                    );
                }
                "Velocity" => {
                    host_method(
                        component,
                        canonical,
                        "reset",
                        method(vec![], mms::ValueType::Null),
                    );
                    host_method(
                        component,
                        canonical,
                        "grounded",
                        method(vec![], mms::ValueType::Bool),
                    );
                    constructor_and_builder(component, "rotation_basis", any(1));
                    component.builder_call("horizontal", no_args());
                    component.builder_call("enabled", booleans(1));
                    host_method(
                        component,
                        canonical,
                        "linear",
                        method(vec![], mms::ValueType::Array),
                    );
                    host_method(
                        component,
                        canonical,
                        "angular",
                        method(vec![], mms::ValueType::Array),
                    );
                    for method_name in ["translate", "translate_world", "rotate", "rotate_world"] {
                        host_method(
                            component,
                            canonical,
                            method_name,
                            method(vec![mms::ValueType::Any], mms::ValueType::Null),
                        );
                    }
                }
                "XR" => no_arg_constructors(component, &["on", "off", "auto", "openxr"]),
                "InputXRGamepad" => xr_gamepad_binding::register(component, canonical),
                "PoseInput" => {
                    for name in ["set_flying", "set_desktop_head"] {
                        host_method(
                            component,
                            canonical,
                            name,
                            method(vec![mms::ValueType::Bool], mms::ValueType::Null),
                        );
                    }
                }
                "InputTransformMode" => {
                    no_arg_constructors(component, &["forward_y", "forward_z"]);
                    no_arg_builders(
                        component,
                        &[
                            "fps_rotation",
                            "roll_axis_y",
                            "roll_axis_z",
                            "rotation_disabled",
                        ],
                    );
                    component.builder_call("translation_basis", any(1));
                    component.builder_call("pitch_target", any(1));
                }
                "Pointer" => {
                    host_constructor_and_builder(
                        component,
                        canonical,
                        "grab_attachment",
                        strings(1),
                    );
                    host_constructor_and_builder(component, canonical, "grab_pose", strings(1));
                    host_constructor(component, canonical, "disabled", no_args());
                    host_constructor_and_builder(component, canonical, "debug_enable", booleans(1));
                    for method in [
                        "min_grab_distance",
                        "click_max_screen_distance_px",
                        "click_max_ray_angle_deg",
                        "click_max_origin_distance",
                    ] {
                        host_constructor_and_builder(component, canonical, method, floats(1));
                    }
                }
                "TransformOperator" => {
                    component.constructor("fork_trs", no_args());
                    component.constructor("hinge", component_signature([mms::ValueType::Array]));
                    component.constructor("fit", floats(1));
                    component.builder_call("shrink_only", no_args());
                    component.builder_call("on_top", no_args());
                    component.builder_call("limits", floats(2));
                    component.builder_call("initial_angle", floats(1));
                    component.builder_call("steered", no_args());
                    host_method(
                        component, canonical, "axis_angle", method(vec![], mms::ValueType::Table),
                    );
                    host_method(
                        component, canonical, "set_angle",
                        method(vec![mms::ValueType::F32], mms::ValueType::Null),
                    );
                    component.constructor("sample_translation", no_args());
                    component.builder_call("axes", strings(1));
                    component.constructor(
                        "parent",
                        optional_component_signature([mms::ValueType::Any], 0),
                    );
                    component.constructor("inverse_local", any(1));
                    component.constructor("camera_specific", strings(1));
                    constructor_and_builder(component, "drop", strings(1));
                    component.builder_call("pass", strings(1));
                    constructor_and_builder(
                        component,
                        "smooth",
                        component_signature([mms::ValueType::String, mms::ValueType::F32]),
                    );
                    constructor_and_builder(
                        component,
                        "sample_ancestor",
                        component_signature([mms::ValueType::String, mms::ValueType::U32]),
                    );
                    constructor_and_builder(component, "extract_yaw", no_args());
                    constructor_and_builder(component, "yaw_follow", floats(2));
                    component.builder_call("initial_yaw", floats(1));
                    component.builder_call("forward_plus_z", booleans(1));
                    component.builder_call("source", any(1));
                    component.builder_call("root", any(1));
                }
                "GLTF" => {
                    super::morph_api::configure(component, canonical);
                    component.constructor(mms::POSITIONAL_COMPONENT_CONSTRUCTOR, strings(1));
                    component.builder_call("with_visualized_transforms", booleans(1));
                    component.builder_call("default_height_if_outside", floats(3));
                    component.builder_call("target_height", floats(1));
                    host_method(
                        component,
                        canonical,
                        "import_scale",
                        mms::ValueSignature::new(vec![], mms::ValueType::F32),
                    );
                    // Null for a slot the model's bone map leaves empty.
                    host_method(
                        component,
                        canonical,
                        "humanoid_bone",
                        method(vec![mms::ValueType::String], mms::ValueType::Any),
                    );
                }
                "Clock" => constructor_and_builder(component, "bpm", floats(1)),
                "Animation" => {
                    for name in ["playing", "paused", "looping"] {
                        host_constructor_and_builder(component, canonical, name, no_args());
                    }
                    host_constructor_and_builder(component, canonical, "length", floats(1));
                    host_constructor_and_builder(component, canonical, "scope", any(1));
                    for name in ["play", "loop_anim", "pause", "next", "previous"] {
                        host_method(component, canonical, name, no_args());
                    }
                }
                "TextureFiltering" => {
                    no_arg_constructors(component, &["linear", "nearest_magnification", "nearest"]);
                }
                "Texture" => {
                    for method in ["render_image", "with_uri", "uri", "from_png", "from_dds"] {
                        constructor_and_builder(component, method, strings(1));
                    }
                    // A capture-target Camera3D's texture.
                    constructor_and_builder(component, "camera", any(1));
                }
                "Transition" => {
                    no_arg_constructors(component, &["on", "off"]);
                    no_arg_builders(
                        component,
                        &[
                            "on",
                            "off",
                            "step",
                            "linear",
                            "ease_in_quad",
                            "ease_out_quad",
                            "ease_in_out_quad",
                            "ease_in_cubic",
                            "ease_out_cubic",
                            "ease_in_out_cubic",
                            "ease_in_out_sine",
                            "replace_same_target",
                            "allow_parallel",
                        ],
                    );
                    for method in ["enabled", "capture_from_current"] {
                        constructor_and_builder(component, method, booleans(1));
                    }
                    constructor_and_builder(component, "duration_beats", floats(1));
                }
                "UV" => host_constructor_and_builder(component, canonical, "uv", floats(2)),
                "Text" => {
                    component.positional(mms::ValueType::String);
                    component.builder_call("font_size", floats(1));
                    constructor_and_builder(component, "sdf", booleans(1));
                    constructor_and_builder(component, "separate_glyphs", booleans(1));
                    host_method(
                        component,
                        canonical,
                        "set_text",
                        method(vec![mms::ValueType::String], mms::ValueType::Null),
                    );
                }
                "TextInput" => {
                    component
                        .positional(mms::ValueType::String)
                        .builder_call("read_only", booleans(1));
                }
                "FitBounds" => {
                    no_arg_constructors_and_builders(
                        component,
                        &["renderable_only", "layout_aware", "to_container"],
                    );
                    constructor_and_builder(component, "to", floats(6));
                }
                "LayoutBounds" => {
                    for method in ["content_box", "padding_box"] {
                        constructor_and_builder(component, method, any(2));
                    }
                }
                "Background" => {
                    no_arg_constructors_and_builders(
                        component,
                        &["occlusion_and_lighting", "ray_casting"],
                    );
                }
                "StencilClip" => {
                    constructor_and_builder(
                        component,
                        "stencil_ref",
                        component_signature([mms::ValueType::U8]),
                    );
                }
                "XRHand" => super::controller_pose_api::configure(component),
                "JointRetargetBasis" => {
                    component.constructor(mms::POSITIONAL_COMPONENT_CONSTRUCTOR, any(5));
                }
                "HumanoidBoneMap" => {
                    component.constructor(mms::POSITIONAL_COMPONENT_CONSTRUCTOR, no_args());
                    component
                        .builder_call(
                            "slot",
                            component_signature([mms::ValueType::String, mms::ValueType::Any]),
                        )
                        .builder_call("absent", strings(1))
                        .builder_call("automap_disable", no_args());
                }
                "HandProxy" => {
                    component.constructor("left", any(1)).constructor("right", any(1));
                    component.builder_call("pointer", any(1));
                    super::controller_pose_api::configure_hand_proxy(component);
                }
                "HandTracking" => {
                    component.constructor(mms::POSITIONAL_COMPONENT_CONSTRUCTOR, no_args());
                    component.builder_call("source", strings(1));
                    for name in ["timeout", "release_duration"] {
                        component.builder_call(name, floats(1));
                    }
                }
                "MorphTargetMap" => {
                    component.constructor(mms::POSITIONAL_COMPONENT_CONSTRUCTOR, no_args());
                    component.builder_call(
                        "slot",
                        component_signature([mms::ValueType::String, mms::ValueType::String]),
                    );
                }
                "RestAttachment" => {
                    component.constructor(mms::POSITIONAL_COMPONENT_CONSTRUCTOR, any(2));
                }
                "SpringCollider" => {
                    component
                        .constructor(
                            "sphere",
                            component_signature([mms::ValueType::Any, mms::ValueType::F32]),
                        )
                        .constructor(
                            "spheres",
                            component_signature([mms::ValueType::Any, mms::ValueType::F32]),
                        );
                }
                "SecondaryMotion" => {
                    component.alias("secondary_motion");
                    host_method(component, canonical, "set_paused", mms::ValueSignature::new(vec![mms::ValueType::Bool], mms::ValueType::Null));
                }
                "SpringBone" => spring_runtime_config::configure(component),
                "ReturnToRestWhenStill" => {
                    component
                        .builder_call("motion_threshold", floats(1))
                        .builder_call("still_for", floats(1));
                }
                "SpringJoint" => {
                    component.constructor(mms::POSITIONAL_COMPONENT_CONSTRUCTOR, any(1));
                    for method in ["stiffness", "drag_force", "max_swing"] {
                        component.builder_call(method, floats(1));
                    }
                    component.builder_call("gravity", any(2));
                }
                "RendererStats" => {
                    for method in ["enabled", "emissive", "sdf"] {
                        constructor_and_builder(component, method, booleans(1));
                    }
                    for method in ["update_interval_sec", "smoothing"] {
                        constructor_and_builder(component, method, floats(1));
                    }
                    constructor_and_builder(component, "color", any(1));
                    constructor_and_builder(component, "camera_target", strings(1));
                }
                "TextShadow" => {
                    for method in ["offset_xy", "offset", "rgba"] {
                        constructor_and_builder(component, method, any(1));
                    }
                    for method in ["z_offset", "scale"] {
                        constructor_and_builder(component, method, floats(1));
                    }
                }
                "AssetPayload" => {
                    component.constructor(mms::POSITIONAL_COMPONENT_CONSTRUCTOR, strings(2));
                    for method in ["asset_key", "title"] {
                        constructor_and_builder(component, method, strings(1));
                    }
                }
                "Router" => {
                    constructor_and_builder(component, "target", strings(1));
                    constructor_and_builder(component, "ignore", any(1));
                    component
                        .property("target", mms::ValueType::String)
                        .property("ignore", mms::ValueType::Array);
                }
                "Selectable" | "Toggle" | "Serialize" => {
                    no_arg_constructors(component, &["on", "off"]);
                    if canonical == "Toggle" {
                        host_method(
                            component,
                            canonical,
                            "sync_value",
                            mms::ValueSignature::new(
                                vec![mms::ValueType::Bool],
                                mms::ValueType::Null,
                            ),
                        );
                    }
                }
                "Selection" => {
                    no_arg_constructors(component, &["multiple", "optional"]);
                    no_arg_builders(component, &["optional"]);
                    component
                        .constructor("root", any(1))
                        .builder_call("root", any(1))
                        .property("root", mms::ValueType::Any)
                        .builder_call(
                            "visual_feedback",
                            component_signature([mms::ValueType::Bool]),
                        )
                        .property("visual_feedback", mms::ValueType::Bool);
                }
                "ObserverRouter" => {
                    for method in ["blacklist", "whitelist"] {
                        constructor_and_builder(component, method, any(1));
                    }
                }
                "Scrolling" => {
                    component.constructor(mms::POSITIONAL_COMPONENT_CONSTRUCTOR, floats(2));
                }
                "HtmlElement" => {
                    no_arg_constructors(
                        component,
                        &[
                            "div", "span", "body", "header", "p", "section", "article", "footer",
                            "nav", "aside", "main", "h1", "h2", "h3", "h4", "h5", "h6",
                        ],
                    );
                }
                "LayoutRoot" => {
                    for method in ["width", "available_width", "height", "available_height"] {
                        component.builder_call(method, any(1));
                    }
                    component.builder_call("unit_scale", floats(1));
                }
                "Style" => {
                    for method in [
                        "display",
                        "box_sizing",
                        "flex_direction",
                        "justify_content",
                        "align_items",
                        "text_align",
                        "vertical_align",
                        "position",
                        "overflow",
                        "flex_wrap",
                        "word_wrap",
                    ] {
                        component.builder_call(method, strings(1));
                    }
                    for method in [
                        "width",
                        "height",
                        "padding",
                        "margin",
                        "font_size",
                        "top",
                        "right",
                        "bottom",
                        "left",
                    ] {
                        component.builder_call(method, any(1));
                    }
                    for method in ["padding_xy", "margin_xy"] {
                        component.builder_call(method, any(2));
                    }
                    for method in ["margin_top", "margin_right", "margin_bottom", "margin_left"] {
                        component.builder_call(method, any(1));
                    }
                    for method in [
                        "background_z",
                        "flex_grow",
                        "flex_shrink",
                        "gap",
                        "row_gap",
                        "column_gap",
                    ] {
                        component.builder_call(method, floats(1));
                    }
                    for method in ["background_color", "color"] {
                        component
                            .builder_call(method, any(1))
                            .property(method, mms::ValueType::Any);
                    }
                    component
                        .property("background_z", mms::ValueType::F32)
                        .builder_call("z_index", component_signature([mms::ValueType::I32]))
                        .builder_call("word_wrap_tokens", any(1));
                }
                "Grabbable" | "Climbable" => {
                    interaction_runtime_config::configure(canonical, component);
                }
                "Rider" => {
                    component
                        .constructor("anchor", any(1))
                        .builder_call("anchor", any(1))
                        .builder_call("movement_root", any(1))
                        .builder_call("input", any(1))
                        .builder_call("enabled", booleans(1));
                    // Vehicle scripts own whether a mounted rider can walk.
                    host_method(
                        component,
                        canonical,
                        "set_locomotion_enabled",
                        method(vec![mms::ValueType::Bool], mms::ValueType::Null),
                    );
                    host_method(
                        component,
                        canonical,
                        "locomotion_enabled",
                        method(vec![], mms::ValueType::Bool),
                    );
                    host_method(
                        component,
                        canonical,
                        "set_enabled",
                        method(vec![mms::ValueType::Bool], mms::ValueType::Null),
                    );
                    host_method(
                        component,
                        canonical,
                        "seat_offer",
                        method(vec![], mms::ValueType::Any),
                    );
                }
                "Integrity" => {
                    component
                        .constructor("max", floats(1))
                        .builder_call("max", floats(1))
                        .builder_call("reach", floats(1))
                        .builder_call("threshold", any(2))
                        .builder_call("burns_below", floats(2))
                        .builder_call("enabled", booleans(1));
                    host_method(component, canonical, "fraction", method(vec![], mms::ValueType::F32));
                    host_method(component, canonical, "burning", method(vec![], mms::ValueType::Bool));
                    host_method(component, canonical, "repair", method(vec![], mms::ValueType::Null));
                }
                "CollisionContext" => {
                    component
                        .constructor("passthrough", booleans(1))
                        .constructor("overlay", booleans(1))
                        .constructor("step_barrier", booleans(1))
                        .builder_call("passthrough", booleans(1))
                        .builder_call("enabled", booleans(1))
                        .builder_call("overlay", booleans(1))
                        .builder_call("step_barrier", booleans(1))
                        .builder_call("exclude", any(1));
                }
                "Path" => {
                    component
                        .constructor("spacing", floats(1))
                        .constructor("points", any(1))
                        .constructor("segments", any(1))
                        .builder_call("spacing", floats(1))
                        .builder_call("up", any(1))
                        .builder_call("points", any(1))
                        .builder_call("segments", any(1))
                        .builder_call("start", any(2));
                    use mms::ValueType::{Any, F32};
                    host_method(component, canonical, "length", method(vec![], F32));
                    host_method(component, canonical, "sample_count", method(vec![], F32));
                    host_method(component, canonical, "frame", method(vec![F32], Any));
                    host_method(component, canonical, "frame_at_t", method(vec![F32], Any));
                    host_method(component, canonical, "sample", method(vec![F32], Any));
                    host_method(component, canonical, "frames", method(vec![F32, F32, F32], Any));
                    host_method(component, canonical, "closest", method(vec![Any], Any));
                }
                "PathConstraint" => {
                    component
                        .constructor("path", any(1))
                        .builder_call("path", any(1))
                        .builder_call("at", floats(1))
                        .builder_call("max_speed", floats(1))
                        .builder_call("accel", floats(1))
                        .builder_call("brake", floats(1))
                        .builder_call("contacts", any(1))
                        .builder_call("follow", any(2))
                        .builder_call("enabled", booleans(1));
                    use mms::ValueType::{Bool, F32, Null};
                    host_method(component, canonical, "s", method(vec![], F32));
                    host_method(component, canonical, "speed", method(vec![], F32));
                    host_method(component, canonical, "velocity", method(vec![], F32));
                    host_method(component, canonical, "arrived", method(vec![], Bool));
                    host_method(component, canonical, "go_to", method(vec![F32], Null));
                    host_method(component, canonical, "run", method(vec![F32], Null));
                    host_method(component, canonical, "hold", method(vec![], Null));
                    host_method(component, canonical, "set_s", method(vec![F32], Null));
                    host_method(component, canonical, "set_speed", method(vec![F32], Null));
                    host_method(component, canonical, "set_velocity", method(vec![F32], Null));
                    host_method(component, canonical, "set_max_speed", method(vec![F32], Null));
                }
                "RaycastContext" => {
                    component
                        .constructor("reach_zone", any(1))
                        .builder_call("reach_zone", any(1))
                        .builder_call("enabled", booleans(1));
                }
                "Room" => {
                    component
                        .constructor("region", any(1))
                        .constructor("with", any(1))
                        .constructor("label", strings(1))
                        .builder_call("region", any(1))
                        .builder_call("with", any(1))
                        .builder_call("label", strings(1));
                    host_method(component, canonical, "loaded", method(vec![], mms::ValueType::Bool));
                    // adopt(node): take node's place in the tree, node under the room.
                    host_method(component, canonical, "adopt", method(vec![mms::ValueType::Any], mms::ValueType::Null));
                }
                "RoomGraph" => {
                    // link(a, b, part?, data?): data is reserved, not read yet.
                    let link = || {
                        mms::ValueSignature::with_optional(
                            vec![mms::ValueType::Any; 4],
                            2,
                            mms::ValueType::Component,
                        )
                    };
                    component
                        .constructor("load_distance", unsigned(1))
                        .constructor("link", link())
                        .builder_call("load_distance", unsigned(1))
                        .builder_call("min_load_distance", unsigned(1))
                        .builder_call("max_load_distance", unsigned(1))
                        .builder_call("link", link());
                    let any_arg = |result| method(vec![mms::ValueType::Any], result);
                    host_method(component, canonical, "current", method(vec![], mms::ValueType::Any));
                    host_method(component, canonical, "loaded", any_arg(mms::ValueType::Bool));
                    host_method(component, canonical, "distance", any_arg(mms::ValueType::F32));
                    host_method(component, canonical, "rooms", method(vec![], mms::ValueType::Array));
                    host_method(component, canonical, "links", method(vec![], mms::ValueType::Array));
                    host_method(component, canonical, "locate", method(vec![mms::ValueType::Array], mms::ValueType::Any));
                    host_method(component, canonical, "set_current", any_arg(mms::ValueType::Null));
                    host_method(component, canonical, "view_from", any_arg(mms::ValueType::Null));
                    host_method(
                        component,
                        canonical,
                        "link",
                        mms::ValueSignature::with_optional(vec![mms::ValueType::Any; 4], 2, mms::ValueType::Null),
                    );
                    host_method(
                        component,
                        canonical,
                        "unlink",
                        method(vec![mms::ValueType::Any; 2], mms::ValueType::Null),
                    );
                    for name in ["hold", "release"] {
                        host_method(
                            component,
                            canonical,
                            name,
                            method(vec![mms::ValueType::Any, mms::ValueType::F32], mms::ValueType::Null),
                        );
                    }
                }
                "Mountable" => {
                    component
                        .constructor("entry_zone", any(1))
                        .constructor("carry", no_args())
                        .builder_call("entry_zone", any(1))
                        .builder_call("mount_anchor", any(1))
                        .builder_call("dismount_anchor", any(1))
                        .builder_call("auto_mount_zone", any(1))
                        .builder_call("carry", no_args())
                        .builder_call("context", any(1))
                        .builder_call("air", floats(1))
                        .builder_call("shared", strings(1))
                        .builder_call("verb", strings(1))
                        .builder_call("seat", any(1))
                        .builder_call("cushion", any(1))
                        .builder_call("on_grip", no_args())
                        .builder_call("enabled", booleans(1));
                }
                "Draggable" => {
                    no_arg_constructors(component, &["parent", "off", "on"]);
                    component
                        .constructor("target", any(1))
                        .constructor("plane", any(1))
                        .builder_call("target", any(1))
                        .builder_call("plane", any(1));
                }
                "Slider" => {
                    constructor_and_builder(component, "range", floats(2));
                    constructor_and_builder(component, "step", floats(1));
                    constructor_and_builder(component, "value", floats(1));
                    constructor_and_builder(component, "width", floats(1));
                    constructor_and_builder(component, "disabled", booleans(1));
                    constructor_and_builder(component, "track", any(1));
                    constructor_and_builder(component, "thumb", any(1));
                    for (name, signature) in [
                        ("value", method(vec![], mms::ValueType::F32)),
                        (
                            "set_value",
                            method(vec![mms::ValueType::F32], mms::ValueType::Null),
                        ),
                        (
                            "sync_value",
                            method(vec![mms::ValueType::F32], mms::ValueType::Null),
                        ),
                        ("track_mount", method(vec![], mms::ValueType::Component)),
                        ("thumb_mount", method(vec![], mms::ValueType::Component)),
                    ] {
                        host_method(component, canonical, name, signature);
                    }
                }
                "Raycastable" => {
                    for constructor in ["disabled", "drag_only", "click_only", "enabled"] {
                        host_constructor(component, canonical, constructor, no_args());
                    }
                    for method in ["pointer_events", "drag_continuation", "drag_mapping"] {
                        component.builder_call(method, strings(1));
                    }
                    component.builder_call(
                        "interaction_priority",
                        component_signature([mms::ValueType::U8]),
                    );
                    host_method(
                        component,
                        canonical,
                        "set_enabled",
                        mms::ValueSignature::new(vec![mms::ValueType::Bool], mms::ValueType::Null),
                    );
                    host_method(
                        component,
                        canonical,
                        "is_enabled",
                        mms::ValueSignature::new(vec![], mms::ValueType::Bool),
                    );
                }
                "PoseCapture" => {
                    for method in ["with_label", "label", "with_asset_name", "asset_name"] {
                        constructor_and_builder(component, method, strings(1));
                    }
                }
                "PoseCapturePose" => {
                    component.constructor(mms::POSITIONAL_COMPONENT_CONSTRUCTOR, strings(1)).builder_call(
                        "joint",
                        component_signature([
                            mms::ValueType::String,
                            mms::ValueType::Any,
                            mms::ValueType::Any,
                            mms::ValueType::Any,
                        ]),
                    );
                }
                "Keyframe" => {
                    host_constructor(component, canonical, "at", floats(1));
                }
                "NormalVis" => {
                    component.constructor("thickness", floats(1));
                }
                "TransparentCutout" => {
                    component.constructor("disabled", no_args());
                }
                "LightQuantization" => {
                    component.constructor("steps", floats(1));
                }
                "AmbientOcclusion" => {
                    no_arg_constructors_and_builders(
                        component,
                        &[
                            "vertices",
                            "texcoord0",
                            "one_sided",
                            "debug_checker",
                            "debug_proximity",
                            "debug_cavity",
                        ],
                    );
                    for method in [
                        "resolution",
                        "strength",
                        "proximity_radius",
                        "cavity_radius",
                        "cavity_angle",
                    ] {
                        constructor_and_builder(component, method, floats(1));
                    }
                }
                "ToonOutline" => {
                    constructor_and_builder(component, "width", floats(1));
                    constructor_and_builder(component, "color", any(1));
                    constructor_and_builder(component, "excluding_renderables", any(1));
                    constructor_and_builder(component, "for_matching", any(2));
                }
                "Bounds" => {
                    component.constructor("aabb", any(2));
                }
                "Mesh" => {
                    component.constructor(mms::POSITIONAL_COMPONENT_CONSTRUCTOR, strings(1));
                }
                "Mirror" => super::mirror_binding::configure(component),
                "Ragdoll" => super::ragdoll_binding::configure(component),
                "CubeCamera" => super::cube_camera_binding::configure(component),
                "GestureCoordType" => {
                    no_arg_constructors(component, &["screen_space_1d_slider", "world_plane"]);
                }
                "Zone" => {
                    component
                        .constructor("cube", any(1))
                        .constructor("sphere", floats(1))
                        .constructor("capsule_y", floats(2))
                        .builder_call("at", any(1))
                        .builder_call("role", strings(1))
                        .builder_call("enable_events", any(0))
                        .builder_call("receive_drops", component_signature([mms::ValueType::I32]))
                        .builder_call("enabled", booleans(1));
                }
                "Collidable" => {
                    no_arg_constructors(component, &["static", "slide", "sensor", "obstacle"]);
                    component.builder_call("response", strings(1));
                    component
                        .builder_call("friction", floats(1))
                        .builder_call("movement_only", no_args())
                        .builder_call("support_only", no_args())
                        .builder_call("hit_only", no_args())
                        .builder_call("movement_target", any(1))
                        .builder_call("velocity", any(1))
                        .builder_call("enabled", booleans(1));
                }
                "RaycastableShape" => {
                    no_arg_constructors(
                        component,
                        &[
                            "aabb",
                            "cone",
                            "ring_2d",
                            "circle_2d",
                            "quad_2d",
                            "triangle_2d",
                            "tetrahedron",
                            "box",
                        ],
                    );
                }
                "Acceleration" => {
                    constructor_and_builder(component, "drive", no_args());
                    constructor_and_builder(component, "local", any(1));
                    constructor_and_builder(component, "max_speed", any(1));
                    constructor_and_builder(component, "reach_in", any(1));
                    host_method(component, canonical, "set_drive", mms::ValueSignature::with_optional(
                        vec![mms::ValueType::F32, mms::ValueType::F32, mms::ValueType::Bool, mms::ValueType::F32], 3, mms::ValueType::Null));
                    host_method(component, canonical, "set_drag", mms::ValueSignature::new(
                        vec![mms::ValueType::F32], mms::ValueType::Null));
                    host_method(component, canonical, "bind_wheel", mms::ValueSignature::new(
                        vec![mms::ValueType::Component, mms::ValueType::Component, mms::ValueType::F32, mms::ValueType::Bool], mms::ValueType::Null));
                }
                "ProjectileImpact" => {
                    component.constructor("target", floats(1));
                }
                "Spring" => ground_spring_binding::register(component, canonical),
                "Gravity" => gravity_binding::register(component, canonical),
                // Desktop pointer lock; see PointerLockComponent.
                "PointerLock" => {
                    component.constructor(mms::POSITIONAL_COMPONENT_CONSTRUCTOR, no_args());
                    constructor_and_builder(component, "enabled", booleans(1));
                    host_method(component, canonical, "set_enabled", method(vec![mms::ValueType::Bool], mms::ValueType::Null));
                    host_method(component, canonical, "locked", method(vec![], mms::ValueType::Bool));
                }
                "SignalRouteUpward" => {
                    component.constructor(mms::POSITIONAL_COMPONENT_CONSTRUCTOR, strings(2));
                }
                "AvatarBodyYaw" => {
                    for method in ["threshold", "rate"] {
                        constructor_and_builder(component, method, floats(1));
                    }
                    no_arg_constructors_and_builders(component, &["forward_plus_z"]);
                }
                "Raycast" => {
                    for name in ["parent_forward", "nearest_hit_only"] {
                        host_builder_call(component, canonical, name, booleans(1));
                    }
                    for name in ["continuous", "event_driven"] {
                        host_constructor(component, canonical, name, no_args());
                    }
                    for name in ["min_distance", "max_distance"] {
                        host_builder_call(component, canonical, name, floats(1));
                    }
                }
                "AudioOutput" => {
                    component.constructor("off", no_args());
                    component.constructor("flat", no_args());
                    constructor_and_builder(component, "range", floats(2));
                }
                "AudioObserver" => {
                    component.constructor("off", no_args());
                }
                "AudioStream" => {
                    no_arg_constructors(component, &["default"]);
                    component
                        .constructor("voice_loopback", any(1))
                        .constructor("voice", unsigned(1));
                }
                "VoiceChat" => {
                    component
                        .constructor("from", any(1))
                        .builder_call("mode", strings(1))
                        .builder_call("threshold", floats(1))
                        .builder_call("release_ms", floats(1))
                        .builder_call("muted", booleans(1))
                        .builder_call("enabled", booleans(1))
                        .builder_call("ports", unsigned(2));
                    for (name, argument) in [
                        ("set_muted", mms::ValueType::Bool),
                        ("set_talking", mms::ValueType::Bool),
                        ("set_mode", mms::ValueType::String),
                        ("set_threshold", mms::ValueType::F32),
                        ("set_release_ms", mms::ValueType::F32),
                    ] {
                        host_method(
                            component,
                            canonical,
                            name,
                            method(vec![argument], mms::ValueType::Null),
                        );
                    }
                    host_method(component, canonical, "level", method(vec![], mms::ValueType::F32));
                    for name in ["transmitting", "is_muted"] {
                        host_method(component, canonical, name, method(vec![], mms::ValueType::Bool));
                    }
                }
                "HapticActuator" => {
                    no_arg_constructors(component, &["default"]);
                    component
                        .constructor("device_number", unsigned(1))
                        .constructor("device", strings(1));
                    host_method(component, canonical, "vibrate", mms::ValueSignature::with_optional(
                        vec![mms::ValueType::Table], 0, mms::ValueType::Null));
                    host_method(component, canonical, "stop", method(vec![], mms::ValueType::Null));
                }
                "AudioInput" => {
                    no_arg_constructors(component, &["default"]);
                    component
                        .constructor("device_number", unsigned(1))
                        .builder_call("enabled", booleans(1));
                    host_method(
                        component,
                        canonical,
                        "select_device_number",
                        method(vec![mms::ValueType::U32], mms::ValueType::Null),
                    );
                }
                "MaterialBase" | "MaterialDefinition" | "Material" => {
                    material_runtime_config::register(component, canonical);
                }
                "Amplitude" => {
                    component
                        .constructor("rolling_window", floats(1))
                        .builder_call("from", any(1))
                        .builder_call("enabled", booleans(1))
                        .builder_call("highpass", floats(1))
                        .builder_call("highpass_resonance", floats(1));
                    host_method(
                        component,
                        canonical,
                        "value",
                        method(vec![], mms::ValueType::F32),
                    );
                    host_method(
                        component,
                        canonical,
                        "set_highpass",
                        method(vec![mms::ValueType::F32], mms::ValueType::Null),
                    );
                    host_method(
                        component,
                        canonical,
                        "set_highpass_resonance",
                        method(vec![mms::ValueType::F32], mms::ValueType::Null),
                    );
                }
                "VolumeNormalization" => {
                    component
                        .constructor("from", any(1))
                        .builder_call("enabled", booleans(1))
                        .builder_call("gain_limits", floats(2))
                        .builder_call("target_rms", floats(2));
                    for method in [
                        "activity_gate",
                        "quiet_hold",
                        "high_hold",
                        "gain_rise",
                        "gain_fall",
                        "peak_headroom",
                    ] {
                        component.builder_call(method, floats(1));
                    }
                    for name in ["value", "gain_db"] {
                        host_method(
                            component,
                            canonical,
                            name,
                            method(vec![], mms::ValueType::F32),
                        );
                    }
                    for name in [
                        "set_activity_gate",
                        "set_quiet_hold",
                        "set_high_hold",
                        "set_gain_rise",
                        "set_gain_fall",
                        "set_peak_headroom",
                    ] {
                        host_method(
                            component,
                            canonical,
                            name,
                            method(vec![mms::ValueType::F32], mms::ValueType::Null),
                        );
                    }
                    for name in ["set_gain_limits", "set_target_rms"] {
                        host_method(
                            component,
                            canonical,
                            name,
                            method(
                                vec![mms::ValueType::F32, mms::ValueType::F32],
                                mms::ValueType::Null,
                            ),
                        );
                    }
                }
                "AudioGain" => {
                    // AudioGain(gain): legacy construction uses the first
                    // argument regardless of constructor spelling.
                    component.constructor(mms::POSITIONAL_COMPONENT_CONSTRUCTOR, floats(1));
                }
                "AudioBandPassFilter" | "AudioLimiter" => {
                    component.constructor(mms::POSITIONAL_COMPONENT_CONSTRUCTOR, floats(3));
                }
                "AudioOscillator" => {
                    no_arg_constructors(
                        component,
                        &[
                            "sin", "triangle", "square", "square_3", "saw", "noise", "drum",
                        ],
                    );
                    component
                        .builder_call("frequency", floats(1))
                        .builder_call("amplitude", floats(1))
                        .builder_call("enabled", booleans(1));
                }
                "AudioClip" => {
                    component.alias("audio_clip");
                    host_method(
                        component,
                        canonical,
                        "play",
                        mms::ValueSignature::new(vec![], mms::ValueType::Null),
                    );
                    host_method(
                        component,
                        canonical,
                        "play_for",
                        mms::ValueSignature::new(vec![mms::ValueType::F32], mms::ValueType::Null),
                    );
                    for method in [
                        mms::POSITIONAL_COMPONENT_CONSTRUCTOR, "wav", "opus", "ogg", "mp3", "flac",
                        "one_shot", "latched",
                    ] {
                        component.constructor(method, strings(1));
                    }
                    no_arg_builders(component, &["one_shot", "latched", "retrigger"]);
                }
                "IKChain" => {
                    component
                        .constructor("aim_constraint", any(3))
                        .constructor("two_bone_ik", any(2))
                        .constructor("fabrik", any(3))
                        .builder_call("weight", floats(1))
                        .builder_call("target", any(1))
                        .builder_call("end_effector", any(1));
                }
                "TransformGizmo" => {
                    constructor_and_builder(component, "scale", floats(1));
                }
                "TransformGizmoTranslate" | "TransformGizmoRotate" | "TransformGizmoScale" => {
                    no_arg_constructors(component, &["x", "y", "z"]);
                }
                "TransformGizmoTranslatePlane" => {
                    no_arg_constructors(component, &["xy", "yz", "xz"]);
                }
                "Editor" => {
                    no_arg_constructors_and_builders(component, &["active"]);
                    for method in [
                        "interaction_mode",
                        "translation_space",
                        "rotation_space",
                        "asset_dir",
                    ] {
                        constructor_and_builder(component, method, strings(1));
                    }
                    for method in ["panels", "serialize_editor_panels"] {
                        constructor_and_builder(component, method, booleans(1));
                    }
                }
                "EditorUI" => {
                    constructor_and_builder(component, "panels", any(1));
                }
                "AvatarControl" => {
                    eye_tracking_runtime_config::configure_blink(component);
                    component.alias("avatar_control");
                    host_method(
                        component,
                        canonical,
                        "posture_state",
                        method(vec![], mms::ValueType::Table),
                    );
                    host_method(
                        component,
                        canonical,
                        "bind_body_mount",
                        method(vec![mms::ValueType::Component], mms::ValueType::Null),
                    );
                    host_method(
                        component,
                        canonical,
                        "sit_on",
                        method(
                            vec![
                                mms::ValueType::String,
                                mms::ValueType::String,
                                mms::ValueType::F32,
                                mms::ValueType::F32,
                            ],
                            mms::ValueType::Bool,
                        ),
                    );
                    host_method(
                        component,
                        canonical,
                        "capsule_ready",
                        method(vec![], mms::ValueType::Bool),
                    );
                    host_method(
                        component,
                        canonical,
                        "set_third_person",
                        method(vec![mms::ValueType::Bool], mms::ValueType::Null),
                    );
                    host_method(
                        component,
                        canonical,
                        "set_legs_enabled",
                        method(vec![mms::ValueType::Bool], mms::ValueType::Null),
                    );
                    host_method(
                        component,
                        canonical,
                        "set_paused",
                        method(vec![mms::ValueType::Bool], mms::ValueType::Null),
                    );
                    constructor_and_builder(component, "movement_target", any(1));
                    for method in ["left_hand_target", "right_hand_target"] {
                        constructor_and_builder(component, method, any(1));
                    }
                    for method in ["arm_ik", "left_two_bone_ik", "right_two_bone_ik"] {
                        constructor_and_builder(component, method, any(1));
                    }
                    for method in [
                        "initial_yaw",
                        "capsule_radius",
                        "body_yaw_threshold",
                        "body_yaw_rate",
                        "hand_rotation_smoothing",
                        "avatar_height",
                        "eye_height_from_head_bone",
                        "head_ik_eye_height",
                        "mouth_open_rms_floor",
                        "mouth_open_rms_ceiling",
                        "mouth_open_amount",
                        "mouth_open_smoothing",
                    ] {
                        constructor_and_builder(component, method, floats(1));
                    }
                    constructor_and_builder(component, "eye_offset", any(1));
                    constructor_and_builder(component, "collision_response", strings(1));
                    constructor_and_builder(component, "head_motion_gaze_policy", strings(1));
                    constructor_and_builder(component, "mouth_open_from_amplitude", any(1));
                    constructor_and_builder(component, "mouth_open_rms_center_range", floats(2));
                    host_method(
                        component,
                        canonical,
                        "mouth_open_from_amplitude",
                        method(vec![mms::ValueType::Component], mms::ValueType::Null),
                    );
                    host_method(
                        component,
                        canonical,
                        "set_mouth_open_rms_center_range",
                        method(
                            vec![mms::ValueType::F32, mms::ValueType::F32],
                            mms::ValueType::Null,
                        ),
                    );
                    host_method(
                        component,
                        canonical,
                        "set_mouth_open_amount",
                        method(vec![mms::ValueType::F32], mms::ValueType::Null),
                    );
                    no_arg_constructors_and_builders(
                        component,
                        &[
                            "forward_plus_z",
                            "ik_debug",
                            "collision_disabled",
                            "neck_pin_disabled",
                        ],
                    );
                    constructor_and_builder(component, "neck_pin_enabled", booleans(1));
                    constructor_and_builder(component, "head_neck_body_enabled", booleans(1));
                    constructor_and_builder(component, "neck_pitch", floats(3));
                    constructor_and_builder(component, "neck_roll", floats(2));
                    constructor_and_builder(component, "posture", strings(1));
                    constructor_and_builder(component, "third_person", booleans(1));
                    constructor_and_builder(component, "collision_detail", strings(1));
                    constructor_and_builder(component, "crouch_enabled", booleans(1));
                    walking_ik_binding::register_legacy(component);
                    constructor_and_builder(
                        component,
                        "crouch_sole_offsets",
                        component_signature(vec![mms::ValueType::Array; 2]),
                    );
                    constructor_and_builder(
                        component,
                        "crouch_knee_pole",
                        component_signature(vec![mms::ValueType::Array]),
                    );
                    constructor_and_builder(component, "crouch_knee_limit", floats(1));
                    constructor_and_builder(component, "crouch_support_margin", floats(1));
                }
                _ => {}
            }
        });
    }

    // Signals are event kinds whose optional component receiver is a routing
    // scope, not an owning component type.
    for name in [
        "FrameTick",
        "KeyDown",
        "KeyUp",
        "KeyPress",
        "MouseWheel",
        "MouseLook",
        "MouseButtonDown",
        "MouseButtonUp",
        "GLTFInitialized",
        "Click",
        "ActorChanged",
        "ActorsChanged",
        "ToggleChanged",
        "CaptureReady",
        "RoomChanged",
        "RoomLoaded",
        "SliderChanged",
        "SliderCommitted",
        "DataEvent",
        "DragStart",
        "DragMove",
        "DragEnd",
        "GrabStart",
        "GrabEnd",
        "HoverStart",
        "HoverEnd",
        "PointerGrabbed",
        "PointerReleased",
        "ProjectileHit",
        "ZoneEntered",
        "ZoneExited",
        "ZoneDropped",
        "ZoneContact",
        "PostureChanged",
        "MountStarted",
        "MountEnded",
        "ParentChanged",
        "AttachmentChanged",
        "RayIntersected",
        "RayMissed",
        "Scrolling",
        "TextInputChanged",
        "TextInputFocusChanged",
        "SelectionAdded",
        "SelectionRemoved",
        "SelectionChanged",
        "SelectionCleared",
        "XrButtonDown",
        "XrButtonUp",
        "XrButtonChanged",
        "XrAxisChanged",
        "XrGamepadLocomotion",
        "XrGamepadFlightChanged",
        "HttpRequest",
        "HttpResponse",
        "HttpError",
        "UdpSample",
        "UdpState",
        "MultiplayerConnected",
        "MultiplayerPeerJoined",
        "MultiplayerPeerLeft",
        "MultiplayerMessage",
        "MultiplayerError",
        "ReplicatedAdded",
        "ReplicatedRemoved",
        "ReplicatedMatched",
        "ReplicatedUnknown",
        "ReplicatedOwnerChanged",
        "XrEyeTrackingUpdated",
        "XrEyeTrackingHtcUpdated",
    ] {
        builder.signal(name, Vec::new(), MittensBinding::Signal { name });
    }

    builtin_api_config::register(&mut builder);

    builder.build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strict_spec_contains_registry_names_and_supported_shortforms() {
        let configured = build_mittens_runtime().unwrap();
        let spec = configured.runtime().spec();

        for name in crate::scripting::component_registry::SUPPORTED_COMPONENT_NAMES {
            if *name == "MusicNote" {
                continue;
            }
            assert!(spec.component(name).is_some(), "missing component {name}");
            configured
                .runtime()
                .materialize_component(&format!("{name} {{}}"))
                .unwrap_or_else(|error| panic!("component {name} is not parseable: {error}"));
            let declaration = spec.component(name).unwrap();
            let operation_id = declaration
                .default_constructor_operation_id()
                .unwrap_or_else(|| panic!("component {name} has no host default constructor"));
            assert_eq!(
                configured.bindings().get(operation_id),
                Some(&MittensBinding::ComponentConstructor {
                    component: name,
                    name: None,
                }),
                "component {name} has the wrong host default constructor binding"
            );
        }
        for &(short, full) in crate::scripting::component_shortforms::COMPONENT_SHORTFORMS {
            if full != "MusicNote"
                && crate::scripting::component_registry::SUPPORTED_COMPONENT_NAMES.contains(&full)
            {
                assert!(
                    spec.component(short).is_some(),
                    "missing alias {short} for {full}"
                );
                configured
                    .runtime()
                    .materialize_component(&format!("{short} {{}}"))
                    .unwrap_or_else(|error| panic!("alias {short} is not parseable: {error}"));
            }
        }
        let smoke_id = spec.api(Some("mittens"), "smoke").unwrap().operation_id();
        assert_eq!(
            configured.bindings().get(smoke_id),
            Some(&MittensBinding::Api(MittensApi::Smoke))
        );
        for (name, binding) in [
            ("parse", MittensApi::JsonParse),
            ("stringify", MittensApi::JsonStringify),
        ] {
            let id = spec.api(Some("JSON"), name).unwrap().operation_id();
            assert_eq!(
                configured.bindings().get(id),
                Some(&MittensBinding::Api(binding))
            );
        }
        let file_read_text = spec.api(Some("File"), "read_text").unwrap().operation_id();
        assert_eq!(
            configured.bindings().get(file_read_text),
            Some(&MittensBinding::Api(MittensApi::FileReadText))
        );
        for (component, binding) in [
            ("AudioInput", MittensApi::AudioInputDevices),
            ("HapticActuator", MittensApi::HapticActuatorDevices),
            ("AudioOutput", MittensApi::AudioOutputDevices),
        ] {
            let id = spec.api(Some(component), "devices").unwrap().operation_id();
            assert_eq!(
                configured.bindings().get(id),
                Some(&MittensBinding::Api(binding))
            );
        }
        assert!(spec.api(Some("Audio"), "input_devices").is_none());
        assert!(spec.component("DefinitelyNotAMittensComponent").is_none());
        assert!(
            configured
                .runtime()
                .materialize_component("DefinitelyNotAMittensComponent {}")
                .is_err()
        );
        assert!(
            configured
                .runtime()
                .materialize_component("RendererSettings.window_size(960, 720) {}")
                .is_ok()
        );
        assert!(
            configured
                .runtime()
                .materialize_component("RendererSettings.transmission_depth_compare(false) {}")
                .is_ok()
        );
        configured
            .runtime()
            .materialize_component(
                "RenderGraph { EmissivePass { BlurPass { radius_ndc(0.05) half_res(true) } } Bloom { intensity(1.2) } }"
            )
            .unwrap();
        configured
            .runtime()
            .materialize_component(
                "Transform { Camera3D { enabled(true) fov(55.0) near(0.05) far(250.0) } DirectionalLight { intensity(1.5) color(1.0, 0.92, 0.82) } }",
            )
            .unwrap();
        for valid in [
            "Renderable.cone() {}",
            "Renderable.cone(24) {}",
            "Renderable.heart() {}",
            "Renderable.heart(48) {}",
            "Renderable.star() {}",
            "Renderable.polygon(\"ui/test/triangle/v1\", [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]) {}",
            "Renderable.partial_annulus_2d() {}",
            "Renderable.wireframe_sphere() {}",
        ] {
            configured
                .runtime()
                .materialize_component(valid)
                .unwrap_or_else(|error| panic!("optional constructor rejected {valid}: {error}"));
        }
        for invalid in ["720.5", "-1", "4294967296"] {
            let error = configured
                .runtime()
                .materialize_component(&format!(
                    "RendererSettings.window_size(960, {invalid}) {{}}"
                ))
                .unwrap_err()
                .to_string();
            assert!(error.contains("expected u32"), "{error}");
        }
        for invalid in [
            "Bloom.intensity(\"bright\") {}",
            "BlurPass.half_res(1) {}",
            "RenderGraph { enabled(1) }",
            "Camera3D { fov(\"wide\") }",
            "DirectionalLight { color(1.0, 0.5) }",
            "Renderable.cone(12, 24) {}",
        ] {
            assert!(
                configured.runtime().materialize_component(invalid).is_err(),
                "invalid post-processing declaration was accepted: {invalid}"
            );
        }
    }

    #[test]
    fn collidable_velocity_builder_accepts_component_references() {
        let configured = build_mittens_runtime().unwrap();
        for source in [
            "Collidable.slide().velocity(\"/[name='motion']\") {}",
            "Collidable.slide().velocity(\"@uuid:00000000-0000-0000-0000-000000000001\") {}",
        ] {
            configured
                .runtime()
                .materialize_component(source)
                .unwrap_or_else(|error| panic!("Collidable.velocity rejected {source}: {error}"));
        }
    }

    #[test]
    fn non_marker_components_have_declarative_schema() {
        const MARKER_OR_DYNAMIC_COMPONENTS: &[&str] = &[
            "BackgroundColor",
            "Data",
            "EmissivePass",
            "InspectLayout",
            "Option",
            "Overlay",
            "PoseCaptureLibrary",
            "SecondaryMotion",
            "SpringColliders",
            "Unlit",
        ];
        let configured = build_mittens_runtime().unwrap();

        let mut missing = Vec::new();
        for declaration in configured.spec().components() {
            if declaration.name() == "MusicNote"
                || MARKER_OR_DYNAMIC_COMPONENTS.contains(&declaration.name())
            {
                continue;
            }
            let component_properties = declaration
                .properties()
                .filter(|property| !matches!(property.name(), "name" | "id" | "guid" | "class"))
                .count();
            let component_methods = declaration
                .methods()
                .filter(|method| {
                    !matches!(
                        method.name(),
                        "attach"
                            | "attach_clone"
                            | "detach"
                            | "detach_all"
                            | "remove_child"
                            | "remove_subtree"
                            | "set_color"
                    )
                })
                .count();
            let has_schema = declaration.constructors().len() > 0
                || declaration.builder_calls().len() > 0
                || declaration.positionals().len() > 0
                || component_properties > 0
                || component_methods > 0;
            if !has_schema {
                missing.push(declaration.name());
            }
        }
        assert!(
            missing.is_empty(),
            "components silently fell back to names-only registration: {missing:?}"
        );
    }

    #[test]
    fn direct_component_operations_resolve_to_matching_bindings() {
        let configured = build_mittens_runtime().unwrap();
        let tree = configured
            .runtime()
            .materialize_component(
                "T.position(1.0, 2.0, 3.0).scale(2.0, 2.0, 2.0) { name = \"root\" }",
            )
            .unwrap();

        assert_eq!(
            configured
                .bindings()
                .get(tree.constructor.operation_id.unwrap()),
            Some(&MittensBinding::ComponentConstructor {
                component: "Transform",
                name: Some("position"),
            })
        );
        assert_eq!(tree.constructor.name.as_deref(), Some("position"));
        let call = &tree.initializer_calls[0];
        assert_eq!(call.name, "scale");
        assert_eq!(
            configured.bindings().get(call.operation_id.unwrap()),
            Some(&MittensBinding::ComponentInitializer {
                component: "Transform",
                name: "scale",
                kind: ComponentInitializerKind::Call,
            })
        );
        let property = &tree.properties[0];
        assert_eq!(property.name, "name");
        assert_eq!(
            configured.bindings().get(property.operation_id.unwrap()),
            Some(&MittensBinding::ComponentInitializer {
                component: "Transform",
                name: "name",
                kind: ComponentInitializerKind::Property,
            })
        );

        for name in ["translation", "attach"] {
            let method = configured
                .spec()
                .component("Transform")
                .unwrap()
                .method(name)
                .unwrap();
            assert_eq!(
                configured.bindings().get(method.operation_id().unwrap()),
                Some(&MittensBinding::ComponentMethod {
                    component: "Transform",
                    name,
                })
            );
        }
    }
}
#[path = "component_bindings/renderer_settings.rs"]
mod renderer_settings_binding;
#[path = "component_bindings/walking_ik.rs"]
mod walking_ik_binding;

#[path = "component_bindings/geometry.rs"]
mod geometry_binding;

#[path = "component_bindings/xr_gamepad.rs"]
mod xr_gamepad_binding;

#[path = "component_bindings/ground_spring.rs"]
mod ground_spring_binding;

#[path = "component_bindings/gravity.rs"]
mod gravity_binding;
