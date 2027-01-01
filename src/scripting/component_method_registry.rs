use crate::engine::ecs::component::{
    AmbientLightComponent, AmplitudeComponent, AnimationComponent, AnimationState,
    AnimationStepDirection, AudioBandPassFilterComponent, AudioInputComponent,
    AvatarControlComponent, BoneRestPoseComponent, ColorComponent, DirectionalLightComponent,
    EmissiveComponent, InputComponent, InputXRGamepadComponent, PointLightComponent,
    PoseInputComponent, QueryRootMode, RayCastComponent, RiderComponent, SliderComponent,
    TextComponent, ToggleComponent, TransformComponent, TransformOperatorComponent,
    TransitionComponent, TubeLightComponent, VelocityComponent, VoiceChatComponent, VoiceMode,
    VolumeNormalizationComponent, resolve_component_ref,
};
use crate::engine::ecs::{ComponentId, IntentValue, PoseApplyMode, World};
use crate::engine::transform::TransformSpace;
use crate::scripting::object::Value;

fn arg_f32(args: &[Value], index: usize) -> Result<f32, String> {
    match args.get(index) {
        Some(Value::Number(value)) if value.is_finite() => Ok(*value as f32),
        Some(value) => Err(format!(
            "argument {index} must be a finite number, got {value:?}"
        )),
        None => Err(format!("missing argument {index}")),
    }
}

/// The desktop `Input` or `InputXRGamepad` a Rider names as its walking input.
fn rider_input(world: &World, rider: ComponentId) -> Option<ComponentId> {
    let source = world
        .get_component_by_id_as::<RiderComponent>(rider)?
        .input
        .clone()?;
    resolve_component_ref(
        world,
        &source,
        Some(rider),
        QueryRootMode::ParentScope { levels_up: 1 },
    )
}

/// Compatibility vocabulary used only by the legacy engine-owned evaluator.
/// Configured MMS runtimes validate methods through RuntimeSpec and dispatch
/// them by OperationId without consulting this predicate.
pub(crate) fn legacy_supports_component_method(component_type: &str, method: &str) -> bool {
    matches!(
        method,
        "attach"
            | "attach_clone"
            | "detach"
            | "detach_all"
            | "remove_child"
            | "remove_subtree"
            | "is_alive"
            | "set_color"
    ) || (matches!(component_type, "T" | "Transform" | "transform")
        && matches!(
            method,
            "update_transform"
                | "rest_relative_rotation"
                | "look_at"
                | "translation"
                | "carrier_velocity"
                | "parent_transform"
                | "trs"
                | "local_bounds"
                | "set_particle_emission"
                | "set_tube_trail"
                | "set_rendered"
        ))
        || (component_type == "TransformWorld" && method == "trs")
        || (component_type == "GLTF" && method == "humanoid_bone")
        || (matches!(component_type, "TOP" | "TransformOperator" | "transform_operator")
            && matches!(method, "axis_angle" | "set_angle"))
        || (matches!(component_type, "PoseCapturePose" | "pose_capture_pose")
            && matches!(method, "apply" | "overlay" | "apply_blended"))
        || (matches!(component_type, "EM" | "Emissive" | "emissive")
            && matches!(method, "set_intensity" | "on" | "off"))
        || (matches!(component_type, "AmbientLight" | "AL" | "ambient_light")
            && method == "set_rgb")
        || (matches!(component_type, "DirectionalLight" | "DL" | "directional_light")
            && matches!(method, "set_rgb" | "set_intensity"))
        || (matches!(component_type, "PointLight" | "PL" | "point_light")
            && matches!(method, "set_intensity" | "set_distance"))
        || (matches!(component_type, "TubeLight" | "TL" | "tube_light")
            && matches!(method, "set_intensity" | "set_distance"))
        || (matches!(component_type, "Toggle" | "toggle") && method == "sync_value")
        || (matches!(component_type, "Slider" | "slider")
            && matches!(
                method,
                "value" | "set_value" | "sync_value" | "track_mount" | "thumb_mount"
            ))
        || (matches!(component_type, "Amplitude" | "amplitude")
            && matches!(method, "value" | "set_highpass" | "set_highpass_resonance"))
        || (matches!(component_type, "Mirror" | "mirror") && method == "set_enabled")
        || (matches!(component_type, "Ragdoll" | "ragdoll")
            && matches!(method, "launch" | "push" | "set_floor" | "freeze" | "frozen" | "velocity" | "grab" | "release" | "grab_count"))
        || (matches!(component_type, "Camera3D" | "camera3d") && method == "capture")
        || (matches!(component_type, "CubeCamera" | "cube_camera") && method == "bake")
        || (matches!(component_type, "CameraXR" | "camera_xr") && matches!(method, "set_enabled" | "set_lens" | "make_active_camera"))
        || (matches!(component_type, "SecondaryMotion" | "secondary_motion") && method == "set_paused")
        || (matches!(component_type, "Room" | "room") && matches!(method, "loaded" | "adopt"))
        || (matches!(component_type, "PathConstraint" | "path_constraint")
            && crate::scripting::path_methods::CONSTRAINT_METHODS.contains(&method))
        || (matches!(component_type, "Path" | "path")
            && matches!(
                method,
                "length" | "sample_count" | "frame" | "frame_at_t" | "sample" | "frames" | "closest"
            ))
        || (matches!(component_type, "RoomGraph" | "room_graph")
            && matches!(
                method,
                "current" | "loaded" | "distance" | "rooms" | "links" | "locate" | "set_current"
                    | "hold" | "release" | "view_from" | "link" | "unlink"
            ))
        || (matches!(component_type, "Gravity" | "gravity") && matches!(method, "set_enabled" | "on" | "off" | "auto"))
        || (matches!(component_type, "PointerLock" | "pointer_lock") && matches!(method, "set_enabled" | "locked"))
        || (matches!(component_type, "Grabbable" | "grabbable" | "Raycastable" | "raycastable")
            && matches!(method, "set_enabled" | "is_enabled"))
        || (matches!(component_type, "Velocity" | "velocity")
            && matches!(
                method,
                "reset"
                    | "translate"
                    | "translate_world"
                    | "linear"
                    | "grounded"
                    | "rotate"
                    | "rotate_world"
                    | "angular"
            ))
        || (matches!(
            component_type,
            "VolumeNormalization" | "volume_normalization"
        ) && matches!(
            method,
            "value"
                | "gain_db"
                | "set_gain_limits"
                | "set_target_rms"
                | "set_activity_gate"
                | "set_quiet_hold"
                | "set_high_hold"
                | "set_gain_rise"
                | "set_gain_fall"
                | "set_peak_headroom"
        ))
        || (matches!(component_type, "Raycast" | "RayCast" | "raycast")
            && matches!(method, "request_raycast" | "request_raycast_from"))
        || (matches!(
            component_type,
            "AudioBandPassFilter" | "audio_band_pass_filter"
        ) && method == "set_center_hz")
        || (matches!(component_type, "HapticActuator" | "haptic_actuator")
            && matches!(method, "vibrate" | "stop"))
        || (matches!(component_type, "AudioInput" | "audio_input")
            && method == "select_device_number")
        || (matches!(component_type, "VoiceChat" | "voice_chat")
            && matches!(
                method,
                "set_muted"
                    | "set_talking"
                    | "set_mode"
                    | "set_threshold"
                    | "set_release_ms"
                    | "level"
                    | "transmitting"
                    | "is_muted"
            ))
        || (matches!(component_type, "I" | "Input" | "input")
            && matches!(method, "enable" | "disable"))
        || (matches!(
            component_type,
            "InputXRGamepad"
                | "InputXrGamepad"
                | "InputVRGamepad"
                | "InputVrGamepad"
                | "input_vr_gamepad"
        ) && matches!(
            method,
            "enable" | "disable" | "set_stick_mode" | "set_flight_enabled" | "flight_enabled" | "flying"
        ))
        || (matches!(component_type, "PoseInput" | "pose_input") && matches!(method, "set_flying" | "set_desktop_head"))
        || (matches!(component_type, "Integrity" | "integrity")
            && matches!(method, "fraction" | "repair" | "burning"))
        || (matches!(component_type, "Rider" | "rider")
            && matches!(method, "set_locomotion_enabled" | "locomotion_enabled" | "set_enabled" | "seat_offer"))
        || (matches!(component_type, "AvatarControl" | "AVC" | "avatar_control")
            && matches!(
                method,
                "mouth_open_from_amplitude"
                    | "set_mouth_open_rms_center_range"
                    | "set_mouth_open_amount"
                    | "capsule_ready"
                    | "posture_state"
                    | "bind_body_mount"
                    | "sit_on"
                    | "set_third_person"
                    | "set_legs_enabled"
                    | "set_paused"
            ))
        || (matches!(component_type, "HttpClient" | "http_client")
            && matches!(method, "get" | "post" | "put" | "delete"))
        || (matches!(component_type, "HttpServer" | "http_server")
            && matches!(method, "reply_text"))
        || (matches!(component_type, "MultiplayerSession" | "multiplayer_session")
            && matches!(
                method,
                "send" | "is_host" | "peer_id" | "local_name" | "peer_ip"
            ))
        || (matches!(component_type, "MediaPipeTracking" | "mediapipe_tracking")
            && matches!(method, "calibrate" | "tracking" | "calibrated" | "latency_ms"))
        || (matches!(component_type, "MotionBlend" | "motion_blend")
            && super::component_registry::motion_blend_registry::BLEND_METHODS.contains(&method))
        || (matches!(component_type, "MotionProbe" | "motion_probe")
            && super::component_registry::motion_blend_registry::PROBE_METHODS.contains(&method))
        || (matches!(component_type, "Replicated" | "replicated")
            && super::component_registry::replicated_registry::METHODS.contains(&method))
        || (matches!(component_type, "ReplicationScope" | "replication_scope")
            && super::component_registry::replicated_registry::SCOPE_METHODS.contains(&method))
}

fn transform_or_null(world: &World, id: Option<ComponentId>) -> Value {
    id.filter(|&id| world.get_component_by_id_as::<TransformComponent>(id).is_some())
        .map_or(Value::Null, |id| Value::ComponentObject {
            id,
            component_type: "Transform".into(),
        })
}

pub(crate) fn invoke_component_method(
    world: &mut World,
    id: ComponentId,
    component_type: &str,
    method: &str,
    args: &[Value],
    mut emit_intent: impl FnMut(IntentValue),
) -> Result<Value, String> {
    if let Some(result) =
        crate::scripting::room_methods::invoke(world, id, component_type, method, args)
    {
        return result;
    }
    if let Some(result) =
        crate::scripting::path_methods::invoke(world, id, component_type, method, args)
    {
        return result;
    }
    if let Some(result) =
        crate::scripting::path_methods::invoke_constraint(world, id, component_type, method, args)
    {
        return result;
    }
    match (component_type, method) {
        ("T" | "Transform" | "transform", "set_rendered") => {
            let [Value::Bool(rendered)] = args else {
                return Err("set_rendered(): expected one boolean".into());
            };
            world.set_subtree_rendered(id, *rendered);
            Ok(Value::Null)
        }
        ("T" | "Transform" | "transform", "set_tube_trail") => {
            let config = tube_trail(world, args)?.map(Box::new);
            emit_intent(IntentValue::SetTubeTrail {
                component_id: id,
                config,
            });
            Ok(Value::Null)
        }
        ("T" | "Transform" | "transform", "set_particle_emission") => {
            let config = particle_emission(world, args)?.map(Box::new);
            emit_intent(IntentValue::SetParticleEmission {
                component_id: id,
                config,
            });
            Ok(Value::Null)
        }
        (_, "is_alive") if args.is_empty() => {
            Ok(Value::Bool(world.get_component_record(id).is_some()))
        }
        ("TOP" | "TransformOperator" | "transform_operator", "axis_angle" | "set_angle") => {
            let hinge = world
                .get_component_by_id_as_mut::<TransformOperatorComponent>(id)
                .and_then(|operator| operator.hinge_settings_mut())
                .ok_or_else(|| format!("{method}(): expected a TOP.hinge"))?;
            match (method, args) {
                ("axis_angle", []) => Ok(Value::Map(std::collections::HashMap::from([
                    (
                        "axis".into(),
                        Value::Array(hinge.axis().map(|value| Value::Number(f64::from(value))).into()),
                    ),
                    ("angle".into(), Value::Number(f64::from(hinge.angle()))),
                ]))),
                ("set_angle", [_]) => {
                    if hinge.set_angle(arg_f32(args, 0)?)? {
                        emit_intent(IntentValue::UpdateTransformWorld { component_id: id });
                    }
                    Ok(Value::Null)
                }
                _ => Err(format!("{method}(): invalid arguments")),
            }
        }
        ("AvatarControl" | "AVC" | "avatar_control", "posture_state") => {
            if !args.is_empty() {
                return Err("posture_state(): expected no arguments".into());
            }
            let avatar = world
                .get_component_by_id_as::<AvatarControlComponent>(id)
                .ok_or("posture_state(): expected an AvatarControl")?;
            let mode = avatar.solved_posture;
            Ok(Value::Map(std::collections::HashMap::from([
                ("mode".into(), Value::String(mode.as_str().into())),
                ("pose".into(), Value::String(mode.pose().into())),
            ])))
        }
        ("AvatarControl" | "AVC" | "avatar_control", "bind_body_mount") => {
            let [Value::ComponentObject { id: mount, .. }] = args else {
                return Err("bind_body_mount(): expected a Transform under the avatar model root".into());
            };
            if world.get_component_by_id_as::<TransformComponent>(*mount).is_none() {
                return Err("bind_body_mount(): expected a Transform".into());
            }
            let avatar = world
                .get_component_by_id_as_mut::<AvatarControlComponent>(id)
                .ok_or("bind_body_mount(): expected an AvatarControl")?;
            avatar.body_mount = Some(*mount);
            Ok(Value::Null)
        }
        ("AvatarControl" | "AVC" | "avatar_control", "sit_on") => {
            let [Value::String(vehicle), Value::String(seat_name), Value::Number(lift), Value::Number(forward)] = args else {
                return Err("sit_on(): expected a vehicle's shared id, a seat's name and the metres above and ahead of it".into());
            };
            let current = world
                .get_component_by_id_as::<AvatarControlComponent>(id)
                .ok_or("sit_on(): expected an AvatarControl")?
                .seat;
            let seat = if vehicle.is_empty() || seat_name.is_empty() {
                None
            } else {
                crate::engine::ecs::system::attachment_system::shared_seat_named(
                    world, vehicle, seat_name, current,
                )
            };
            if let Some(avatar) = world.get_component_by_id_as_mut::<AvatarControlComponent>(id) {
                avatar.seat = seat;
                let metres = |v: f64| if v.is_finite() { v as f32 } else { 0.0 };
                avatar.seat_lift = metres(*lift);
                avatar.seat_forward = metres(*forward);
            }
            Ok(Value::Bool(seat.is_some()))
        }
        ("AvatarControl" | "AVC" | "avatar_control", "capsule_ready") => {
            if !args.is_empty() {
                return Err("capsule_ready(): expected no arguments".into());
            }
            let avatar = world
                .get_component_by_id_as::<AvatarControlComponent>(id)
                .ok_or("capsule_ready(): not an AvatarControl component")?;
            Ok(Value::Bool(
                avatar.collision_enabled && avatar.capsule_ready,
            ))
        }
        ("AvatarControl" | "AVC" | "avatar_control", "set_legs_enabled") => {
            let [Value::Bool(enabled)] = args else {
                return Err("set_legs_enabled(): expected a boolean".into());
            };
            // Both lower-body switches: off holds the legs in their authored
            // pose (seated), on returns them to crouch and walking IK.
            let avatar = world
                .get_component_by_id_as_mut::<AvatarControlComponent>(id)
                .ok_or("set_legs_enabled(): expected an AvatarControl component")?;
            avatar.crouch_enabled = *enabled;
            avatar.walking_enabled = *enabled;
            Ok(Value::Null)
        }
        ("AvatarControl" | "AVC" | "avatar_control", "set_paused") => {
            let [Value::Bool(paused)] = args else {
                return Err("set_paused(): expected a boolean".into());
            };
            // Paused, AvatarControl's solvers stop and the avatar keeps its
            // pose until a pose or a script changes it (e.g. lying down).
            let avatar = world
                .get_component_by_id_as_mut::<AvatarControlComponent>(id)
                .ok_or("set_paused(): expected an AvatarControl component")?;
            avatar.paused = *paused;
            Ok(Value::Null)
        }
        ("AvatarControl" | "AVC" | "avatar_control", "set_third_person") => {
            let [Value::Bool(enabled)] = args else {
                return Err("set_third_person(): expected a boolean".into());
            };
            let avatar = world
                .get_component_by_id_as_mut::<AvatarControlComponent>(id)
                .ok_or("set_third_person(): expected an AvatarControl component")?;
            avatar.third_person = *enabled;
            // Each switch to third person starts behind the player.
            avatar.third_person_orbit = Default::default();
            Ok(Value::Null)
        }
        ("Mirror" | "mirror", "set_enabled") => super::mirror_binding::set_enabled(world,id,args,emit_intent),
        ("Ragdoll" | "ragdoll", "launch" | "push" | "set_floor" | "freeze" | "frozen" | "velocity" | "grab" | "release" | "grab_count") => {
            super::ragdoll_binding::invoke(world, id, method, args)
        }
        ("CameraXR" | "camera_xr", "set_enabled") => super::camera_xr_binding::set_enabled(world, id, args),
        ("CameraXR" | "camera_xr", "set_lens") => super::camera_xr_binding::set_lens(world, id, args),
        ("CameraXR" | "camera_xr", "make_active_camera") => {
            super::camera_xr_binding::make_active_camera(world, id, emit_intent)
        }
        ("CubeCamera" | "cube_camera", "bake") => super::cube_camera_binding::bake(world, id),
        ("Camera3D" | "camera3d", "capture") => {
            let camera = world
                .get_component_by_id_as_mut::<crate::engine::ecs::component::Camera3DComponent>(id)
                .ok_or("capture(): expected a Camera3D")?;
            if camera.capture_extent.is_none() {
                return Err("capture(): the Camera3D needs capture_target(width, height)".into());
            }
            // Handed to the renderer on the next visual publication.
            camera.capture_requests = camera.capture_requests.saturating_add(1);
            Ok(Value::Null)
        }
        ("SecondaryMotion" | "secondary_motion", "set_paused") => {
            let [Value::Bool(paused)] = args else { return Err("set_paused(): expected a boolean".into()); };
            let motion = world.get_component_by_id_as_mut::<crate::engine::ecs::component::SecondaryMotionComponent>(id)
                .ok_or("set_paused(): expected SecondaryMotion")?;
            motion.paused = *paused;
            Ok(Value::Null)
        }
        ("PointerLock" | "pointer_lock", "set_enabled" | "locked") => {
            let lock = world
                .get_component_by_id_as_mut::<crate::engine::ecs::component::PointerLockComponent>(id)
                .ok_or("expected a PointerLock component")?;
            if method == "locked" {
                return Ok(Value::Bool(lock.locked));
            }
            let [Value::Bool(enabled)] = args else {
                return Err("set_enabled(): expected a boolean".into());
            };
            lock.enabled = *enabled;
            Ok(Value::Null)
        }
        ("Grabbable" | "grabbable", "set_enabled" | "is_enabled") => {
            let grabbable = world
                .get_component_by_id_as_mut::<crate::engine::ecs::component::GrabbableComponent>(id)
                .ok_or("expected a Grabbable component")?;
            if method == "is_enabled" {
                return Ok(Value::Bool(grabbable.enabled));
            }
            let [Value::Bool(enabled)] = args else {
                return Err("set_enabled(): expected a boolean".into());
            };
            let was = grabbable.enabled;
            grabbable.enabled = *enabled;
            if *enabled && !was {
                emit_intent(IntentValue::RegisterGrabbable { component_id: id });
            }
            Ok(Value::Null)
        }
        ("Raycastable" | "raycastable", "set_enabled" | "is_enabled") =>
            super::component_registry::raycastable_registry::call(world, id, method, args, emit_intent),
        ("Gravity" | "gravity", "set_enabled" | "on" | "off" | "auto") =>
            super::component_registry::gravity_registry::call(world, id, method, args),
        ("Spring" | "spring", "draw") =>
            super::component_registry::ground_spring_registry::draw(world, id, args),
        ("Acceleration" | "acceleration", "set_drive") => {
            let [_, _, Value::Bool(braking), limit @ ..] = args else {
                return Err("Acceleration.set_drive expects throttle, steering, braking and an optional speed limit".into());
            };
            let limit = if limit.is_empty() { None } else { Some(arg_f32(args, 3)?) };
            let acceleration = world.get_component_by_id_as_mut::<crate::engine::ecs::component::AccelerationComponent>(id)
                .ok_or("set_drive requires Acceleration")?;
            acceleration.set_drive(arg_f32(args, 0)?, arg_f32(args, 1)?, *braking, limit)?;
            Ok(Value::Null)
        }
        ("Acceleration" | "acceleration", "set_drag") => {
            let acceleration = world.get_component_by_id_as_mut::<crate::engine::ecs::component::AccelerationComponent>(id)
                .ok_or("set_drag requires Acceleration")?;
            acceleration.set_drive_drag(arg_f32(args, 0)?)?;
            Ok(Value::Null)
        }
        ("Acceleration" | "acceleration", "bind_wheel") => {
            let [Value::ComponentObject { id: steering, .. }, Value::ComponentObject { id: spin, .. }, _, Value::Bool(front)] = args else {
                return Err("Acceleration.bind_wheel expects steering and spin transforms, radius, and front flag".into());
            };
            for wheel in [*steering, *spin] {
                if world.get_component_by_id_as::<TransformComponent>(wheel).is_none() {
                    return Err("Acceleration.bind_wheel requires live transforms".into());
                }
            }
            let acceleration = world.get_component_by_id_as_mut::<crate::engine::ecs::component::AccelerationComponent>(id)
                .ok_or("bind_wheel requires Acceleration")?;
            acceleration.bind_drive_wheel(*steering, *spin, arg_f32(args, 2)?, *front)?;
            Ok(Value::Null)
        }
        ("InputXR" | "InputVR" | "input_xr", "lock_head") => {
            let [
                Value::ComponentObject { id: target, .. },
                Value::Number(translation),
                Value::Number(rotation),
            ] = args
            else {
                return Err(
                    "lock_head(): expected (target transform, translation_follow, rotation_follow)"
                        .into(),
                );
            };
            if !translation.is_finite() || !rotation.is_finite() {
                return Err("lock_head(): follow amounts must be finite".into());
            }
            if world.get_component_by_id_as::<TransformComponent>(*target).is_none() {
                return Err("lock_head(): the target must be a Transform".into());
            }
            let lock = crate::engine::ecs::component::HeadLock {
                target: *target,
                translation_follow: *translation as f32,
                rotation_follow: *rotation as f32,
                anchor: None,
            };
            crate::engine::ecs::system::xr_head_lock::lock(world, id, Some(lock))
                .map_err(|error| format!("lock_head(): {error}"))?;
            Ok(Value::Null)
        }
        ("InputXR" | "InputVR" | "input_xr", "unlock_head") => {
            crate::engine::ecs::system::xr_head_lock::lock(world, id, None)
                .map_err(|error| format!("unlock_head(): {error}"))?;
            Ok(Value::Null)
        }
        ("Velocity" | "velocity", "reset") => {
            if !args.is_empty() {
                return Err("reset(): expected no arguments".into());
            }
            world
                .get_component_by_id_as::<VelocityComponent>(id)
                .ok_or("reset(): not a Velocity component")?;
            emit_intent(IntentValue::VelocityReset { component_id: id });
            Ok(Value::Null)
        }
        ("Velocity" | "velocity", "grounded") => {
            if !args.is_empty() {
                return Err("grounded(): expected no arguments".into());
            }
            let velocity = world
                .get_component_by_id_as::<VelocityComponent>(id)
                .ok_or("grounded(): not a Velocity component")?;
            Ok(Value::Bool(velocity.enabled && velocity.grounded))
        }
        ("Velocity" | "velocity", "angular") => {
            let velocity = world
                .get_component_by_id_as::<VelocityComponent>(id)
                .ok_or("angular(): not a Velocity component")?;
            Ok(Value::Array(
                velocity
                    .angular_local_radps
                    .into_iter()
                    .map(|x| Value::Number(x as f64))
                    .collect(),
            ))
        }
        ("Velocity" | "velocity", "rotate" | "rotate_world") => {
            let [delta] = args else {
                return Err(format!("{method}(): expected one vec3 delta"));
            };
            let delta_radps = value_as_f32_array::<3>(delta)?;
            if !delta_radps.iter().all(|x| x.is_finite()) {
                return Err("angular velocity delta must be finite".into());
            }
            world
                .get_component_by_id_as::<VelocityComponent>(id)
                .ok_or("not a Velocity component")?;
            emit_intent(IntentValue::VelocityRotate {
                component_id: id,
                delta_radps,
                world_space: method == "rotate_world",
            });
            Ok(Value::Null)
        }
        ("Velocity" | "velocity", "linear") => {
            if !args.is_empty() {
                return Err("linear(): expected no arguments".into());
            }
            let velocity = world
                .get_component_by_id_as::<VelocityComponent>(id)
                .ok_or("linear(): not a Velocity component")?;
            Ok(Value::Array(
                velocity
                    .linear_local_mps
                    .into_iter()
                    .map(|value| Value::Number(value as f64))
                    .collect(),
            ))
        }
        ("Velocity" | "velocity", "translate" | "translate_world") => {
            let [delta] = args else {
                return Err(format!("{method}(): expected one vec3 delta"));
            };
            let delta_mps = value_as_f32_array::<3>(delta)?;
            if !delta_mps.iter().all(|v| v.is_finite()) {
                return Err(format!("{method}(): delta must be finite"));
            }
            world
                .get_component_by_id_as::<VelocityComponent>(id)
                .ok_or_else(|| format!("{method}(): not a Velocity component"))?;
            emit_intent(IntentValue::VelocityTranslate {
                component_id: id,
                delta_mps,
                world_space: method == "translate_world",
            });
            Ok(Value::Null)
        }
        ("Amplitude" | "amplitude", "value") => {
            if !args.is_empty() {
                return Err(format!("value(): expected no arguments, got {args:?}"));
            }
            world
                .get_component_by_id_as::<AmplitudeComponent>(id)
                .ok_or_else(|| "value(): not an AmplitudeComponent".to_string())?;
            let diagnostics = crate::engine::ecs::component::read_level_diagnostics(world, id)
                .expect("confirmed AmplitudeComponent has diagnostics");
            Ok(Value::Number(diagnostics.rms as f64))
        }
        ("Amplitude" | "amplitude", "set_highpass" | "set_highpass_resonance") => {
            let current = world
                .get_component_by_id_as::<AmplitudeComponent>(id)
                .ok_or_else(|| format!("{method}(): not an AmplitudeComponent"))?
                .clone();
            let value = arg_f32(args, 0)?;
            let updated = if method == "set_highpass" {
                current.with_highpass(value)?
            } else {
                current.with_highpass_resonance(value)?
            };
            *world
                .get_component_by_id_as_mut::<AmplitudeComponent>(id)
                .unwrap() = updated;
            Ok(Value::Null)
        }
        ("VolumeNormalization" | "volume_normalization", "value" | "gain_db") => {
            if !args.is_empty() {
                return Err(format!("{method}(): expected no arguments, got {args:?}"));
            }
            world
                .get_component_by_id_as::<VolumeNormalizationComponent>(id)
                .ok_or_else(|| format!("{method}(): not a VolumeNormalizationComponent"))?;
            let diagnostics = crate::engine::ecs::component::read_level_diagnostics(world, id)
                .expect("confirmed VolumeNormalizationComponent has diagnostics");
            let value = if method == "value" {
                diagnostics.rms
            } else {
                diagnostics
                    .gain_db
                    .expect("normalization diagnostics always include gain")
            };
            Ok(Value::Number(value as f64))
        }
        (
            "VolumeNormalization" | "volume_normalization",
            "set_gain_limits" | "set_target_rms" | "set_activity_gate" | "set_quiet_hold"
            | "set_high_hold" | "set_gain_rise" | "set_gain_fall" | "set_peak_headroom",
        ) => {
            let current = world
                .get_component_by_id_as::<VolumeNormalizationComponent>(id)
                .ok_or_else(|| format!("{method}(): not a VolumeNormalizationComponent"))?
                .clone();
            let updated = match method {
                "set_gain_limits" => {
                    current.with_gain_limits(arg_f32(args, 0)?, arg_f32(args, 1)?)?
                }
                "set_target_rms" => {
                    current.with_target_rms(arg_f32(args, 0)?, arg_f32(args, 1)?)?
                }
                "set_activity_gate" => {
                    current.with_nonnegative("activity_gate", arg_f32(args, 0)?)?
                }
                "set_quiet_hold" => current.with_nonnegative("quiet_hold", arg_f32(args, 0)?)?,
                "set_high_hold" => current.with_nonnegative("high_hold", arg_f32(args, 0)?)?,
                "set_gain_rise" => current.with_nonnegative("gain_rise", arg_f32(args, 0)?)?,
                "set_gain_fall" => current.with_nonnegative("gain_fall", arg_f32(args, 0)?)?,
                "set_peak_headroom" => current.with_peak_headroom(arg_f32(args, 0)?)?,
                _ => unreachable!("match arm restricts VolumeNormalization setters"),
            };
            *world
                .get_component_by_id_as_mut::<VolumeNormalizationComponent>(id)
                .expect("component was inspected above") = updated;
            Ok(Value::Null)
        }
        ("AvatarControl" | "AVC" | "avatar_control", "mouth_open_from_amplitude") => {
            let source = crate::scripting::component_registry::arg_component_ref(world, args, 0)?;
            if let Some(source_id) = crate::engine::ecs::component::resolve_component_ref(
                world,
                &source,
                Some(id),
                crate::engine::ecs::component::QueryRootMode::WorldRoot,
            ) && !crate::engine::ecs::component::is_level_provider(world, source_id)
            {
                return Err(
                    "AvatarControl.mouth_open_from_amplitude requires an Amplitude or VolumeNormalization component"
                        .into(),
                );
            }
            let avc = world
                .get_component_by_id_as_mut::<crate::engine::ecs::component::AvatarControlComponent>(id)
                .ok_or_else(|| "mouth_open_from_amplitude(): not an AvatarControlComponent".to_string())?;
            *avc = avc.clone().with_mouth_open_from_amplitude(source);
            Ok(Value::Null)
        }
        ("AvatarControl" | "AVC" | "avatar_control", "set_mouth_open_rms_center_range") => {
            let updated = world
                .get_component_by_id_as::<crate::engine::ecs::component::AvatarControlComponent>(id)
                .ok_or_else(|| {
                    "set_mouth_open_rms_center_range(): not an AvatarControlComponent".to_string()
                })?
                .clone()
                .with_mouth_open_rms_center_range(arg_f32(args, 0)?, arg_f32(args, 1)?)?;
            *world
                .get_component_by_id_as_mut::<crate::engine::ecs::component::AvatarControlComponent>(id)
                .expect("component was inspected above") = updated;
            Ok(Value::Null)
        }
        ("AvatarControl" | "AVC" | "avatar_control", "set_mouth_open_amount") => {
            let updated = world
                .get_component_by_id_as::<crate::engine::ecs::component::AvatarControlComponent>(id)
                .ok_or_else(|| {
                    "set_mouth_open_amount(): not an AvatarControlComponent".to_string()
                })?
                .clone()
                .with_mouth_open_amount(arg_f32(args, 0)?)?;
            *world
                .get_component_by_id_as_mut::<crate::engine::ecs::component::AvatarControlComponent>(id)
                .expect("component was inspected above") = updated;
            Ok(Value::Null)
        }
        ("T" | "Transform" | "transform", "local_bounds") => {
            if !args.is_empty() {
                return Err("local_bounds(): expected no arguments".into());
            }
            world
                .get_component_by_id_as::<TransformComponent>(id)
                .ok_or_else(|| "local_bounds(): not a TransformComponent".to_string())?;
            use crate::engine::ecs::component::{
                BoundsComponent, GLTFComponent, RenderableComponent,
            };
            use crate::engine::ecs::system::bounds_system::BoundsSystem;
            // Never return a partial box while an import or mesh upload is pending.
            let mut pending = vec![id];
            while let Some(node) = pending.pop() {
                if world
                    .get_component_by_id_as::<GLTFComponent>(node)
                    .is_some_and(|gltf| !gltf.spawned)
                {
                    return Ok(Value::Null);
                }
                if world
                    .get_component_by_id_as::<RenderableComponent>(node)
                    .is_some()
                    && !world.children_of(node).iter().any(|&child| {
                        world
                            .get_component_by_id_as::<BoundsComponent>(child)
                            .is_some()
                    })
                {
                    return Ok(Value::Null);
                }
                pending.extend(world.children_of(node).iter().copied());
            }
            let Some(bounds) =
                BoundsSystem::measure_cached_renderable_subtree_bounds(world, id, |_| false)
            else {
                return Ok(Value::Null);
            };
            let vector = |values: [f32; 3]| {
                Value::Array(
                    values
                        .into_iter()
                        .map(|v| Value::Number(v as f64))
                        .collect(),
                )
            };
            Ok(Value::Map(
                [
                    ("min".to_string(), vector(bounds.min)),
                    ("max".to_string(), vector(bounds.max)),
                ]
                .into_iter()
                .collect(),
            ))
        }

        ("A" | "Animation" | "animation", method @ ("play" | "loop_anim" | "pause")) => {
            if !args.is_empty() {
                return Err(format!("{method}(): expected no arguments, got {args:?}"));
            }
            world
                .get_component_by_id_as::<AnimationComponent>(id)
                .ok_or_else(|| format!("{method}(): not an AnimationComponent"))?;
            let state = match method {
                "play" => AnimationState::Playing,
                "loop_anim" => AnimationState::Looping,
                "pause" => AnimationState::Paused,
                _ => unreachable!(),
            };
            emit_intent(IntentValue::SetAnimationState {
                component_id: id,
                state,
            });
            Ok(Value::Null)
        }
        ("A" | "Animation" | "animation", method @ ("next" | "previous")) => {
            if !args.is_empty() {
                return Err(format!("{method}(): expected no arguments, got {args:?}"));
            }
            world
                .get_component_by_id_as::<AnimationComponent>(id)
                .ok_or_else(|| format!("{method}(): not an AnimationComponent"))?;
            emit_intent(IntentValue::StepAnimation {
                component_id: id,
                direction: if method == "next" {
                    AnimationStepDirection::Next
                } else {
                    AnimationStepDirection::Previous
                },
            });
            Ok(Value::Null)
        }
        ("I" | "Input" | "input", "enable" | "disable") => {
            if !args.is_empty() {
                return Err(format!("{method}(): expected no arguments, got {args:?}"));
            }
            let input = world
                .get_component_by_id_as_mut::<InputComponent>(id)
                .ok_or_else(|| format!("{method}(): not an InputComponent"))?;
            input.enabled = method == "enable";
            Ok(Value::Null)
        }
        (
            "I" | "Input" | "input",
            method @ ("set_translation_enabled" | "set_rotation_enabled"),
        ) => {
            if args.len() != 1 {
                return Err(format!(
                    "{method}(): expected one boolean argument, got {args:?}"
                ));
            }
            let enabled = match &args[0] {
                Value::Bool(enabled) => *enabled,
                value => return Err(format!("{method}(): expected boolean, got {value:?}")),
            };
            let input = world
                .get_component_by_id_as_mut::<InputComponent>(id)
                .ok_or_else(|| format!("{method}(): not an InputComponent"))?;
            if method == "set_translation_enabled" {
                input.translation_enabled = enabled;
            } else {
                input.rotation_enabled = enabled;
            }
            Ok(Value::Null)
        }
        (
            "InputXRGamepad" | "InputXrGamepad" | "InputVRGamepad" | "InputVrGamepad"
            | "input_vr_gamepad",
            "enable" | "disable",
        ) => {
            if !args.is_empty() {
                return Err(format!("{method}(): expected no arguments, got {args:?}"));
            }
            let input = world
                .get_component_by_id_as_mut::<InputXRGamepadComponent>(id)
                .ok_or_else(|| format!("{method}(): not an InputXRGamepadComponent"))?;
            // Keep the component and its canonical axis/button events live;
            // only transfer authority away from the built-in locomotion map.
            input.locomotion = method == "enable";
            Ok(Value::Null)
        }
        (
            "InputXRGamepad" | "InputXrGamepad" | "InputVRGamepad" | "InputVrGamepad"
            | "input_vr_gamepad",
            "set_stick_mode",
        ) => {
            let [Value::String(mode)] = args else {
                return Err(format!("set_stick_mode(): expected one string, got {args:?}"));
            };
            let mode = crate::engine::ecs::component::XrStickMode::parse(mode)
                .ok_or_else(|| format!("set_stick_mode(): expected default, orbit, strafe, or turn, got {mode}"))?;
            world
                .get_component_by_id_as_mut::<InputXRGamepadComponent>(id)
                .ok_or_else(|| format!("{method}(): not an InputXRGamepadComponent"))?
                .stick_mode = mode;
            Ok(Value::Null)
        }
        (
            "InputXRGamepad" | "InputXrGamepad" | "InputVRGamepad" | "InputVrGamepad"
            | "input_vr_gamepad",
            "set_flight_enabled",
        ) => {
            let (enabled, speed_scale) = match args {
                [Value::Bool(enabled)] => (*enabled, 1.0),
                [Value::Bool(enabled), Value::Number(scale)] if (0.01..=100.0).contains(scale) => {
                    (*enabled, *scale as f32)
                }
                _ => return Err(format!("{method}(): expected a bool and optional speed scale between 0.01 and 100")),
            };
            world
                .get_component_by_id_as::<InputXRGamepadComponent>(id)
                .ok_or_else(|| format!("{method}(): not an InputXRGamepadComponent"))?;
            emit_intent(IntentValue::SetXrFlightEnabled {
                component_id: id,
                enabled,
                speed_scale,
            });
            Ok(Value::Null)
        }
        (
            "InputXRGamepad" | "InputXrGamepad" | "InputVRGamepad" | "InputVrGamepad"
            | "input_vr_gamepad",
            "flight_enabled" | "flying",
        ) => {
            if !args.is_empty() {
                return Err(format!("{method}(): expected no arguments, got {args:?}"));
            }
            let input = world
                .get_component_by_id_as::<InputXRGamepadComponent>(id)
                .ok_or_else(|| format!("{method}(): not an InputXRGamepadComponent"))?;
            Ok(Value::Bool(if method == "flight_enabled" {
                input.flight_enabled()
            } else {
                input.is_flying()
            }))
        }
        ("Rider" | "rider", "set_locomotion_enabled") => {
            let [Value::Bool(enabled)] = args else {
                return Err(format!("{method}(): expected one bool, got {args:?}"));
            };
            // A vehicle script owns this; the rider or its input may already
            // be gone when a forced dismount runs MountEnded, so no-op then.
            if let Some(input) = rider_input(world, id) {
                if let Some(input) = world.get_component_by_id_as_mut::<InputComponent>(input) {
                    input.translation_enabled = *enabled;
                } else if let Some(input) =
                    world.get_component_by_id_as_mut::<InputXRGamepadComponent>(input)
                {
                    input.locomotion = *enabled;
                }
            }
            Ok(Value::Null)
        }
        ("Integrity" | "integrity", "fraction") => {
            let integrity = world
                .get_component_by_id_as::<crate::engine::ecs::component::IntegrityComponent>(id)
                .ok_or_else(|| format!("{method}(): not an Integrity"))?;
            Ok(Value::Number(integrity.fraction() as f64))
        }
        ("Integrity" | "integrity", "burning") => {
            let integrity = world
                .get_component_by_id_as::<crate::engine::ecs::component::IntegrityComponent>(id)
                .ok_or_else(|| format!("{method}(): not an Integrity"))?;
            Ok(Value::Bool(integrity.burning()))
        }
        ("Integrity" | "integrity", "repair") => {
            if let Some(integrity) = world
                .get_component_by_id_as_mut::<crate::engine::ecs::component::IntegrityComponent>(id)
            {
                integrity.repair();
            }
            Ok(Value::Null)
        }
        ("Rider" | "rider", "set_enabled") => {
            let [Value::Bool(enabled)] = args else {
                return Err(format!("{method}(): expected one bool, got {args:?}"));
            };
            // A disabled Rider's seat or deck connection ends on the next
            // attachment tick; it can't mount or board again until re-enabled.
            if let Some(rider) = world.get_component_by_id_as_mut::<RiderComponent>(id) {
                rider.enabled = *enabled;
            }
            Ok(Value::Null)
        }
        ("Rider" | "rider", "seat_offer") => {
            use crate::engine::ecs::component::MountableComponent;
            let offer = world
                .get_component_by_id_as::<RiderComponent>(id)
                .and_then(|rider| rider.seat_offer);
            let Some((offer, verb)) = offer.and_then(|offer| {
                let seat = world.get_component_by_id_as::<MountableComponent>(offer.mountable)?;
                Some((offer, seat.verb.clone()))
            }) else {
                return Ok(Value::Null);
            };
            let at = crate::engine::ecs::system::attachment_system::seat_position(world, offer.mountable);
            Ok(Value::Map(std::collections::HashMap::from([
                (
                    "mountable".into(),
                    Value::ComponentObject { id: offer.mountable, component_type: "Mountable".into() },
                ),
                ("verb".into(), Value::String(verb.into())),
                ("seated".into(), Value::Bool(offer.seated)),
                (
                    "at".into(),
                    at.map_or(Value::Null, |at| {
                        Value::Array(at.map(|value| Value::Number(f64::from(value))).into())
                    }),
                ),
            ])))
        }
        ("Rider" | "rider", "locomotion_enabled") => {
            if !args.is_empty() {
                return Err(format!("{method}(): expected no arguments, got {args:?}"));
            }
            let input = rider_input(world, id);
            Ok(Value::Bool(input.is_some_and(|input| {
                world
                    .get_component_by_id_as::<InputComponent>(input)
                    .map(|input| input.translation_enabled)
                    .or_else(|| {
                        world
                            .get_component_by_id_as::<InputXRGamepadComponent>(input)
                            .map(|input| input.locomotion)
                    })
                    .unwrap_or(false)
            })))
        }
        ("PoseInput" | "pose_input", "set_flying") => {
            let [Value::Bool(flying)] = args else {
                return Err(format!("set_flying(): expected one bool, got {args:?}"));
            };
            world
                .get_component_by_id_as_mut::<PoseInputComponent>(id)
                .ok_or_else(|| "set_flying(): not a PoseInputComponent".to_string())?
                .flying = *flying;
            Ok(Value::Null)
        }
        ("PoseInput" | "pose_input", "set_desktop_head") => {
            let [Value::Bool(desktop)] = args else {
                return Err(format!("set_desktop_head(): expected one bool, got {args:?}"));
            };
            world
                .get_component_by_id_as_mut::<PoseInputComponent>(id)
                .ok_or_else(|| "set_desktop_head(): not a PoseInputComponent".to_string())?
                .desktop_head = *desktop;
            Ok(Value::Null)
        }
        ("Text" | "TXT" | "text", "set_text") => {
            world
                .get_component_by_id_as::<TextComponent>(id)
                .ok_or_else(|| "set_text(): not a TextComponent".to_string())?;
            let [Value::String(text)] = args else {
                return Err(format!(
                    "set_text(): expected one string argument, got {args:?}"
                ));
            };
            emit_intent(IntentValue::SetText {
                component_id: id,
                text: text.clone(),
            });
            Ok(Value::Null)
        }
        ("Slider" | "slider", "value") => {
            if !args.is_empty() {
                return Err(format!("value(): expected no arguments, got {args:?}"));
            }
            let value = world
                .get_component_by_id_as::<SliderComponent>(id)
                .ok_or_else(|| "value(): not a SliderComponent".to_string())?
                .value();
            Ok(Value::Number(value as f64))
        }
        ("Toggle" | "toggle", "sync_value") => {
            let [Value::Bool(value)] = args else {
                return Err("sync_value(): expected one boolean".into());
            };
            world
                .get_component_by_id_as::<ToggleComponent>(id)
                .ok_or_else(|| "sync_value(): not a ToggleComponent".to_string())?;
            emit_intent(IntentValue::ToggleSyncValue {
                component_id: id,
                value: *value,
            });
            Ok(Value::Null)
        }
        ("Slider" | "slider", method @ ("set_value" | "sync_value")) => {
            let [Value::Number(value)] = args else {
                return Err(format!("{method}(): expected one number, got {args:?}"));
            };
            if !value.is_finite() {
                return Err(format!("{method}(): value must be finite"));
            }
            world
                .get_component_by_id_as::<SliderComponent>(id)
                .ok_or_else(|| format!("{method}(): not a SliderComponent"))?;
            emit_intent(IntentValue::SliderSet {
                component_id: id,
                value: *value as f32,
                emit_changed: method == "set_value",
            });
            Ok(Value::Null)
        }
        ("Slider" | "slider", method @ ("track_mount" | "thumb_mount")) => {
            if !args.is_empty() {
                return Err(format!("{method}(): expected no arguments, got {args:?}"));
            }
            let slider = world
                .get_component_by_id_as::<SliderComponent>(id)
                .ok_or_else(|| format!("{method}(): not a SliderComponent"))?;
            let mount = if method == "track_mount" {
                slider.track_mount
            } else {
                slider.thumb_mount
            }
            .ok_or_else(|| format!("{method}(): slider is not initialized"))?;
            Ok(Value::ComponentObject {
                id: mount,
                component_type: "Transform".into(),
            })
        }
        ("TransformWorld", "trs") => {
            world
                .get_component_by_id_as::<TransformComponent>(id)
                .ok_or_else(|| "world.trs(): not a TransformComponent".to_string())?;
            match args {
                [] => crate::engine::ecs::system::TransformSystem::world_trs(world, id)
                    .map(Value::TransformTrs)
                    .map_err(|error| format!("world.trs(): {error}")),
                [Value::TransformTrs(value)] => {
                    emit_intent(IntentValue::SetTransformTrs {
                        component_id: id,
                        space: TransformSpace::World,
                        value: *value,
                    });
                    Ok(Value::Null)
                }
                other => Err(format!(
                    "world.trs(): expected no arguments for a getter or one TransformTrs value for a setter, got {other:?}"
                )),
            }
        }
        (_, "attach") => {
            let child = match args {
                [Value::ComponentObject { id, .. }] => *id,
                other => {
                    return Err(format!(
                        "attach(): expected one component child argument, got {other:?}"
                    ));
                }
            };
            if world.get_component_record(id).is_none() {
                return Err("attach(): parent component does not exist".to_string());
            }
            if world.get_component_record(child).is_none() {
                return Err("attach(): child component does not exist".to_string());
            }
            emit_intent(IntentValue::Attach { parent: id, child });
            Ok(Value::Null)
        }
        (_, "attach_clone") => {
            let prefab_root = match args {
                [Value::ComponentObject { id, .. }] => *id,
                other => {
                    return Err(format!(
                        "attach_clone(): expected one component prefab argument, got {other:?}"
                    ));
                }
            };
            require_live_component(world, id, "attach_clone(): parent")?;
            require_live_component(world, prefab_root, "attach_clone(): prefab")?;
            emit_intent(IntentValue::AttachClone {
                parent: id,
                prefab_root,
            });
            Ok(Value::Null)
        }
        (_, "detach") => {
            require_live_component(world, id, "detach()")?;
            match args {
                [] => {
                    if world.parents_of(id).nth(1).is_some() {
                        return Err("detach(): shared components require parent.detach(child) or child.detach_all()".into());
                    }
                    emit_intent(IntentValue::Detach { component_id: id });
                }
                [Value::ComponentObject { id: child, .. }] => {
                    require_live_component(world, *child, "detach(child)")?;
                    emit_intent(IntentValue::DetachChild {
                        parent: id,
                        child: *child,
                    });
                }
                _ => return Err("detach(): expected zero arguments or one child component".into()),
            }
            Ok(Value::Null)
        }
        (_, "detach_all") => {
            if !args.is_empty() {
                return Err("detach_all(): expected no arguments".into());
            }
            require_live_component(world, id, "detach_all()")?;
            emit_intent(IntentValue::DetachAll { component_id: id });
            Ok(Value::Null)
        }
        (_, "remove_child") => {
            let index = match args {
                [Value::Number(index)]
                    if index.is_finite()
                        && *index >= 0.0
                        && index.fract() == 0.0
                        && *index <= usize::MAX as f64 =>
                {
                    *index as usize
                }
                other => {
                    return Err(format!(
                        "remove_child(): expected one non-negative integer index, got {other:?}"
                    ));
                }
            };
            require_live_component(world, id, "remove_child(): parent")?;
            emit_intent(IntentValue::RemoveChild { parent: id, index });
            Ok(Value::Null)
        }
        (_, "remove_subtree") => {
            if !args.is_empty() {
                return Err(format!(
                    "remove_subtree(): expected no arguments, got {args:?}"
                ));
            }
            require_live_component(world, id, "remove_subtree()")?;
            emit_intent(IntentValue::RemoveSubtree { component_id: id });
            Ok(Value::Null)
        }
        (_, "set_color") => {
            let rgba = match args {
                [rgba] => value_as_f32_array::<4>(rgba)?,
                other => {
                    return Err(format!(
                        "set_color(): expected one rgba array argument, got {other:?}"
                    ));
                }
            };
            require_live_component(world, id, "set_color()")?;
            emit_intent(IntentValue::SetColor {
                component_id: id,
                rgba,
            });
            Ok(Value::Null)
        }
        (
            "AmbientLight" | "AL" | "ambient_light" | "DirectionalLight" | "DL" | "directional_light",
            "set_rgb",
        ) => {
            if args.len() != 3 {
                return Err("set_rgb(): expected three color channels".into());
            }
            let rgb = [arg_f32(args, 0)?, arg_f32(args, 1)?, arg_f32(args, 2)?];
            if rgb.iter().any(|value| !value.is_finite() || *value < 0.0) {
                return Err("set_rgb(): expected finite non-negative color channels".into());
            }
            let intent = if let Some(ambient) =
                world.get_component_by_id_as_mut::<AmbientLightComponent>(id)
            {
                ambient.rgb = rgb;
                IntentValue::RegisterAmbientLight { component_id: id }
            } else {
                let light = world
                    .get_component_by_id_as_mut::<DirectionalLightComponent>(id)
                    .ok_or("set_rgb(): expected an ambient or directional light")?;
                light.color = rgb;
                IntentValue::RegisterLight { component_id: id }
            };
            let color = world.children_of(id).iter().copied().find(|&child| {
                world
                    .get_component_by_id_as::<ColorComponent>(child)
                    .is_some()
            });
            if let Some(color) =
                color.and_then(|child| world.get_component_by_id_as_mut::<ColorComponent>(child))
            {
                color.rgba[..3].copy_from_slice(&rgb);
            }
            emit_intent(intent);
            Ok(Value::Null)
        }
        (
            "DirectionalLight" | "DL" | "directional_light" | "PointLight" | "PL" | "point_light"
            | "TubeLight" | "TL" | "tube_light",
            "set_intensity",
        ) => {
            if args.len() != 1 {
                return Err("set_intensity(): expected one intensity".into());
            }
            let intensity = arg_f32(args, 0)?;
            if !intensity.is_finite() || intensity < 0.0 {
                return Err("set_intensity(): expected a finite non-negative intensity".into());
            }
            if let Some(light) = world.get_component_by_id_as_mut::<PointLightComponent>(id) {
                light.intensity = intensity;
            } else if let Some(light) = world.get_component_by_id_as_mut::<TubeLightComponent>(id) {
                light.intensity = intensity;
            } else {
                let light = world
                    .get_component_by_id_as_mut::<DirectionalLightComponent>(id)
                    .ok_or("set_intensity(): expected a point, tube or directional light")?;
                light.intensity = intensity;
            }
            emit_intent(IntentValue::RegisterLight { component_id: id });
            Ok(Value::Null)
        }
        (
            "PointLight" | "PL" | "point_light" | "TubeLight" | "TL" | "tube_light",
            "set_distance",
        ) => {
            if args.len() != 1 {
                return Err("set_distance(): expected one distance".into());
            }
            let distance = arg_f32(args, 0)?;
            if !distance.is_finite() || distance < 0.0 {
                return Err("set_distance(): expected a finite non-negative distance".into());
            }
            if let Some(light) = world.get_component_by_id_as_mut::<PointLightComponent>(id) {
                light.distance = distance;
            } else {
                let light = world
                    .get_component_by_id_as_mut::<TubeLightComponent>(id)
                    .ok_or("set_distance(): expected a point or tube light")?;
                light.distance = distance;
            }
            emit_intent(IntentValue::RegisterLight { component_id: id });
            Ok(Value::Null)
        }
        (
            "PoseCapturePose" | "pose_capture_pose",
            method @ ("apply" | "overlay" | "apply_blended"),
        ) => {
            world
                .get_component_by_id_as::<crate::engine::ecs::component::PoseCapturePoseComponent>(
                    id,
                )
                .ok_or_else(|| format!("{method}(): not a PoseCapturePoseComponent"))?;
            let target = match args.first() {
                Some(Value::ComponentObject { id, .. }) => *id,
                other => {
                    return Err(format!(
                        "{method}(): expected a component target, got {other:?}"
                    ));
                }
            };
            let expected = if method == "apply_blended" { 2 } else { 1 };
            if args.len() != expected {
                return Err(format!(
                    "{method}(): expected {expected} argument(s), got {}",
                    args.len()
                ));
            }
            let mode = match method {
                "apply" => PoseApplyMode::Replace,
                "overlay" => PoseApplyMode::Overlay,
                "apply_blended" => {
                    let amount = match args.get(1) {
                        Some(Value::Number(value)) => *value as f32,
                        other => {
                            return Err(format!(
                                "apply_blended(): expected numeric amount, got {other:?}"
                            ));
                        }
                    };
                    PoseApplyMode::RestBlend {
                        amount: amount.clamp(0.0, 1.0),
                    }
                }
                _ => unreachable!(),
            };
            emit_intent(IntentValue::PoseApply {
                target,
                pose: id,
                mode,
            });
            Ok(Value::Null)
        }
        ("T" | "Transform" | "transform", "translation") => {
            if !args.is_empty() {
                return Err(format!(
                    "translation(): expected no arguments, got {args:?}"
                ));
            }
            let translation = world
                .get_component_by_id_as::<TransformComponent>(id)
                .ok_or_else(|| "translation(): not a TransformComponent".to_string())?
                .transform
                .translation;
            Ok(Value::Array(
                translation
                    .into_iter()
                    .map(|value| Value::Number(value as f64))
                    .collect(),
            ))
        }
        ("GLTF", "humanoid_bone") => {
            let [Value::String(slot)] = args else {
                return Err("humanoid_bone(): expected a slot name such as \"left_upper_leg\"".into());
            };
            let slot: crate::engine::ecs::component::HumanoidSlot =
                slot.parse().map_err(|error| format!("humanoid_bone(): {error}"))?;
            let bone = world
                .get_component_by_id_as::<crate::engine::ecs::component::GLTFComponent>(id)
                .ok_or("humanoid_bone(): not a GLTF")?
                .humanoid_bones
                .get(&slot)
                .copied();
            Ok(transform_or_null(world, bone))
        }
        ("T" | "Transform" | "transform", "parent_transform") => {
            if !args.is_empty() {
                return Err("parent_transform(): expected no arguments".into());
            }
            let mut parent = world.parent_of(id);
            while let Some(node) = parent
                && world.get_component_by_id_as::<TransformComponent>(node).is_none()
            {
                parent = world.parent_of(node);
            }
            Ok(transform_or_null(world, parent))
        }
        ("T" | "Transform" | "transform", "carrier_velocity") => {
            if !args.is_empty() {
                return Err("carrier_velocity(): expected no arguments".into());
            }
            Ok(Value::Array(
                crate::engine::ecs::system::attachment_system::carrier_velocity(world, id)
                    .into_iter()
                    .map(|value| Value::Number(value as f64))
                    .collect(),
            ))
        }
        ("T" | "Transform" | "transform", "trs") => {
            let current = world
                .get_component_by_id_as::<TransformComponent>(id)
                .ok_or_else(|| "trs(): not a TransformComponent".to_string())?
                .trs();

            match args {
                [] => Ok(Value::TransformTrs(current)),
                [Value::TransformTrs(replacement)] => {
                    emit_intent(IntentValue::UpdateTransform {
                        component_id: id,
                        translation: replacement.translation,
                        rotation_quat_xyzw: replacement.rotation_quat_xyzw,
                        scale: replacement.scale,
                    });
                    Ok(Value::Null)
                }
                other => Err(format!(
                    "trs(): expected no arguments for a getter or one TransformTrs value for a setter, got {other:?}"
                )),
            }
        }
        ("T" | "Transform" | "transform", "update_transform") => {
            if args.len() == 1 || args.len() == 2 {
                let translation = value_as_f32_array::<3>(&args[0])?;
                if !translation.iter().all(|v| v.is_finite()) {
                    return Err("update_transform(): position must be finite".into());
                }
                let t = world
                    .get_component_by_id_as::<TransformComponent>(id)
                    .ok_or("update_transform(): not a Transform")?;
                let rotation_quat_xyzw = if let Some(rotation) = args.get(1) {
                    let euler = value_as_f32_array::<3>(rotation)?;
                    if !euler.iter().all(|v| v.is_finite()) {
                        return Err("update_transform(): rotation must be finite".into());
                    }
                    TransformComponent::new()
                        .with_rotation_euler(euler[0], euler[1], euler[2])
                        .transform
                        .rotation
                } else {
                    t.transform.rotation
                };
                emit_intent(IntentValue::UpdateTransform {
                    component_id: id,
                    translation,
                    rotation_quat_xyzw,
                    scale: t.transform.scale,
                });
                return Ok(Value::Null);
            }
            let [translation, rotation_euler, scale] = match args {
                [translation, rotation, scale] => [
                    value_as_f32_array::<3>(translation)?,
                    value_as_f32_array::<3>(rotation)?,
                    value_as_f32_array::<3>(scale)?,
                ],
                other => {
                    return Err(format!(
                        "update_transform: expected one to three vec3 array arguments, got {:?}",
                        other
                    ));
                }
            };

            world
                .get_component_by_id_as::<TransformComponent>(id)
                .ok_or_else(|| "update_transform(): not a TransformComponent".to_string())?;

            emit_intent(IntentValue::UpdateTransform {
                component_id: id,
                translation,
                rotation_quat_xyzw: TransformComponent::new()
                    .with_rotation_euler(rotation_euler[0], rotation_euler[1], rotation_euler[2])
                    .transform
                    .rotation,
                scale,
            });
            Ok(Value::Null)
        }
        ("T" | "Transform" | "transform", "rest_relative_rotation") => {
            let [pitch, yaw, roll] = match args {
                [rotation] => value_as_f32_array::<3>(rotation)?,
                other => {
                    return Err(format!(
                        "rest_relative_rotation: expected one vec3 Euler-radians argument, got {other:?}"
                    ));
                }
            };
            let current = world
                .get_component_by_id_as::<TransformComponent>(id)
                .ok_or_else(|| "rest_relative_rotation(): not a TransformComponent".to_string())?
                .transform;
            let rest = world.children_of(id).iter().find_map(|child| {
                world
                    .get_component_by_id_as::<BoneRestPoseComponent>(*child)
                    .copied()
            });
            let (translation, rotation, scale) = rest.map_or(
                (current.translation, current.rotation, current.scale),
                |rest| (rest.translation, rest.rotation, rest.scale),
            );
            let offset = TransformComponent::new()
                .with_rotation_euler(pitch, yaw, roll)
                .transform
                .rotation;
            emit_intent(IntentValue::UpdateTransform {
                component_id: id,
                translation,
                rotation_quat_xyzw: crate::utils::math::quat_mul(offset, rotation),
                scale,
            });
            Ok(Value::Null)
        }
        ("T" | "Transform" | "transform", "look_at") => {
            let [target_world] = match args {
                [target_world] => [value_as_f32_array::<3>(target_world)?],
                other => {
                    return Err(format!(
                        "look_at: expected one vec3 array argument, got {:?}",
                        other
                    ));
                }
            };

            world
                .get_component_by_id_as::<TransformComponent>(id)
                .ok_or_else(|| "look_at(): not a TransformComponent".to_string())?;

            emit_intent(IntentValue::LookAt {
                component_id: id,
                target_world,
            });
            Ok(Value::Null)
        }
        ("EM" | "Emissive" | "emissive", "set_intensity" | "on" | "off") => {
            let intensity = match method {
                "on" => 1.0,
                "off" => 0.0,
                "set_intensity" => match args.first() {
                    Some(Value::Number(n)) => (*n as f32).max(0.0),
                    Some(other) => {
                        return Err(format!(
                            "set_intensity: expected number argument, got {:?}",
                            other
                        ));
                    }
                    None => return Err("set_intensity: missing number argument".into()),
                },
                _ => unreachable!(),
            };

            world
                .get_component_by_id_as::<EmissiveComponent>(id)
                .ok_or_else(|| format!("{method}(): not an EmissiveComponent"))?;

            let has_transition_child = world.children_of(id).iter().any(|&child| {
                world
                    .get_component_by_id_as::<TransitionComponent>(child)
                    .is_some()
            });
            let is_attached = world.parent_of(id).is_some();
            if !(is_attached && has_transition_child) {
                let emissive = world
                    .get_component_by_id_as_mut::<EmissiveComponent>(id)
                    .ok_or_else(|| format!("{method}(): not an EmissiveComponent"))?;
                emissive.intensity = intensity;
            }

            emit_intent(IntentValue::SetEmissiveIntensity {
                component_id: id,
                intensity,
            });
            Ok(Value::Null)
        }
        ("Raycast" | "RayCast" | "raycast", "request_raycast") => {
            if !args.is_empty() {
                return Err(format!(
                    "request_raycast(): expected no arguments, got {args:?}"
                ));
            }
            world
                .get_component_by_id_as::<RayCastComponent>(id)
                .ok_or_else(|| "request_raycast(): not a RayCastComponent".to_string())?;
            emit_intent(IntentValue::RequestRaycast { component_id: id });
            Ok(Value::Null)
        }
        // The ray starts as far from `source` as it does now, wherever that
        // has moved to by the time it is cast.
        ("Raycast" | "RayCast" | "raycast", "request_raycast_from") => {
            let [Value::ComponentObject { id: source, .. }] = args else {
                return Err(format!(
                    "request_raycast_from(source): expected a transform, got {args:?}"
                ));
            };
            let at = crate::engine::ecs::system::TransformSystem::world_trs(world, *source)
                .map_err(|e| format!("request_raycast_from(): {e:?}"))?
                .translation;
            world
                .get_component_by_id_as_mut::<RayCastComponent>(id)
                .ok_or_else(|| "request_raycast_from(): not a RayCastComponent".to_string())?
                .start_moves_with = Some((*source, at));
            emit_intent(IntentValue::RequestRaycast { component_id: id });
            Ok(Value::Null)
        }
        ("AudioBandPassFilter" | "audio_band_pass_filter", "set_center_hz") => {
            let center_hz = match args {
                [Value::Number(value)] if value.is_finite() && *value >= 0.0 => *value as f32,
                other => {
                    return Err(format!(
                        "set_center_hz(): expected one finite non-negative number, got {other:?}"
                    ));
                }
            };
            world
                .get_component_by_id_as::<AudioBandPassFilterComponent>(id)
                .ok_or_else(|| {
                    "set_center_hz(): not an AudioBandPassFilterComponent".to_string()
                })?;
            emit_intent(IntentValue::AudioBandPassSetCenterHz {
                component_id: id,
                center_hz,
            });
            Ok(Value::Null)
        }
        ("VoiceChat" | "voice_chat", _) => {
            let chat = world
                .get_component_by_id_as::<VoiceChatComponent>(id)
                .ok_or_else(|| format!("{method}(): not a VoiceChat component"))?;
            let gate = &chat.gate;
            let flag = |name: &str| match args {
                [Value::Bool(value)] => Ok(*value),
                other => Err(format!("{name}(): expected one boolean, got {other:?}")),
            };
            match method {
                "set_muted" => gate.set_muted(flag(method)?),
                "set_talking" => gate.set_talking(flag(method)?),
                "set_mode" => {
                    let mode = value_as_string(args.first().unwrap_or(&Value::Null), method)?;
                    gate.set_mode(VoiceMode::parse(&mode)?);
                }
                "set_threshold" => chat.set_threshold(arg_f32(args, 0)?)?,
                "set_release_ms" => chat.set_release_ms(arg_f32(args, 0)?)?,
                "level" => return Ok(Value::Number(gate.level() as f64)),
                "transmitting" => return Ok(Value::Bool(gate.transmitting())),
                "is_muted" => return Ok(Value::Bool(gate.muted())),
                other => return Err(format!("unknown VoiceChat method '{other}'")),
            }
            Ok(Value::Null)
        }
        ("HapticActuator" | "haptic_actuator", "vibrate" | "stop") => {
            let vibration = match method {
                "vibrate" => Some(crate::scripting::haptic_api::vibration(args)?),
                _ => None,
            };
            emit_intent(IntentValue::SetHapticVibration {
                component_id: id,
                vibration,
            });
            Ok(Value::Null)
        }
        ("AudioInput" | "audio_input", "select_device_number") => {
            let device_number = match args {
                [Value::Number(value)]
                    if value.is_finite()
                        && *value >= 0.0
                        && value.fract() == 0.0
                        && *value <= usize::MAX as f64 =>
                {
                    *value as usize
                }
                other => {
                    return Err(format!(
                        "select_device_number(): expected one non-negative integer, got {other:?}"
                    ));
                }
            };
            let input = world
                .get_component_by_id_as_mut::<AudioInputComponent>(id)
                .ok_or_else(|| "select_device_number(): not an AudioInputComponent".to_string())?;
            input.select_device_number(device_number);
            Ok(Value::Null)
        }
        ("HttpClient" | "http_client", "get" | "delete") => {
            let [url] = match args {
                [url] => [value_as_string(url, method)?],
                other => {
                    return Err(format!(
                        "{method}: expected one string url argument, got {:?}",
                        other
                    ));
                }
            };
            emit_intent(IntentValue::HttpClientRequest {
                component_id: id,
                method: method.to_ascii_uppercase(),
                url,
                headers: vec![],
                body_text: None,
            });
            Ok(Value::Null)
        }
        ("HttpClient" | "http_client", "post" | "put") => {
            let (url, body_text) = match args {
                [url, body_text] => (
                    value_as_string(url, method)?,
                    value_as_string(body_text, method)?,
                ),
                other => {
                    return Err(format!(
                        "{method}: expected url and body_text string arguments, got {:?}",
                        other
                    ));
                }
            };
            emit_intent(IntentValue::HttpClientRequest {
                component_id: id,
                method: method.to_ascii_uppercase(),
                url,
                headers: vec![],
                body_text: Some(body_text),
            });
            Ok(Value::Null)
        }
        (
            "MultiplayerSession" | "multiplayer_session",
            "send" | "is_host" | "peer_id" | "local_name" | "peer_ip",
        ) => super::component_registry::multiplayer_registry::call(
            world,
            id,
            method,
            args,
            emit_intent,
        ),
        (
            "MotionBlend" | "motion_blend",
            "correct" | "snap_to" | "set_enabled" | "error",
        )
        | (
            "MotionProbe" | "motion_probe",
            "linear" | "acceleration" | "angular" | "carrier" | "seat" | "seat_lift" | "seat_forward" | "pose",
        ) => super::component_registry::motion_blend_registry::call(world, id, method, args),
        (
            "Replicated" | "replicated",
            "claim" | "set_enabled" | "set_claimable" | "is_mine" | "owner",
        )
        | ("ReplicationScope" | "replication_scope", "objects") => {
            super::component_registry::replicated_registry::call(world, id, method, args)
        }
        (
            "MediaPipeTracking" | "mediapipe_tracking",
            "calibrate" | "tracking" | "calibrated" | "latency_ms",
        ) => super::component_registry::mediapipe_tracking_registry::call(world, id, method),
        ("HttpServer" | "http_server", "reply_text") => {
            let (request_id, status, body_text) = match args {
                [request, status, body_text] => (
                    request_id_from_value(request)?,
                    value_as_u16(status, method)?,
                    value_as_string(body_text, method)?,
                ),
                other => {
                    return Err(format!(
                        "reply_text: expected request, status, body_text arguments, got {:?}",
                        other
                    ));
                }
            };
            emit_intent(IntentValue::HttpServerReply {
                component_id: id,
                request_id,
                status,
                headers: vec![],
                body_text,
            });
            Ok(Value::Null)
        }
        _ => Err(format!(
            "unsupported live component method '{}.{}'",
            component_type, method
        )),
    }
}

fn tube_trail(
    world: &World,
    args: &[Value],
) -> Result<Option<crate::engine::ecs::system::tube_trail_system::TubeTrail>, String> {
    use crate::engine::ecs::component::material::MaterialComponent;
    use crate::engine::ecs::system::tube_trail_system::TubeTrail;

    let (material, options) = match args {
        [] => return Ok(None),
        [Value::ComponentObject { id, .. }] => (*id, None),
        [Value::ComponentObject { id, .. }, Value::Map(options)] => (*id, Some(options)),
        _ => {
            return Err(
                "set_tube_trail(): expected no arguments or a material and optional options".into(),
            );
        }
    };
    if world
        .get_component_by_id_as::<MaterialComponent>(material)
        .is_none()
    {
        return Err("set_tube_trail(): expected a Material".into());
    }
    let mut config = TubeTrail {
        material,
        offset: [0.0; 3],
        speed: 1.0,
        lifetime: 0.48,
        source_radius: 0.06,
        tail_radius: 0.25,
        opacity: 0.6,
        edge_wobble: 0.0,
        flow_wavelength: None,
        stop_fade: 0.30,
        rigid_source_length: 0.0,
    };
    for (key, value) in options.into_iter().flatten() {
        let number = |min: f64, max: f64| match value {
            Value::Number(n) if *n >= min && *n <= max => Ok(*n as f32),
            _ => Err(format!(
                "set_tube_trail(): {key} must be between {min} and {max}"
            )),
        };
        match key.as_str() {
            "offset" => {
                config.offset = value_as_f32_array::<3>(value)?;
                if config.offset.iter().any(|n| !n.is_finite()) {
                    return Err("set_tube_trail(): offset requires finite values".into());
                }
            }
            "speed" => config.speed = number(0.01, 100.0)?,
            "lifetime" => config.lifetime = number(0.05, 2.0)?,
            "source_radius" => config.source_radius = number(0.001, 10.0)?,
            "tail_radius" => config.tail_radius = number(0.001, 10.0)?,
            "opacity" => config.opacity = number(0.0, 0.98)?,
            "edge_wobble" => config.edge_wobble = number(0.0, 0.5)?,
            "flow_wavelength" => config.flow_wavelength = Some(number(0.01, 10.0)?),
            "stop_fade" => config.stop_fade = number(0.01, 2.0)?,
            "rigid_source_length" => config.rigid_source_length = number(0.0, 10.0)?,
            _ => return Err(format!("set_tube_trail(): unknown option {key}")),
        }
    }
    Ok(Some(config))
}

fn particle_emission(
    world: &World,
    args: &[Value],
) -> Result<Option<crate::engine::ecs::system::particle_system::ParticleEmission>, String> {
    use crate::engine::ecs::component::material::MaterialComponent;
    use crate::engine::ecs::system::particle_system::ParticleEmission;
    let (material, options) =
        match args {
            [] => return Ok(None),
            [Value::ComponentObject { id, .. }] => (*id, None),
            [Value::ComponentObject { id, .. }, Value::Map(options)] => (*id, Some(options)),
            _ => return Err(
                "set_particle_emission(): expected no arguments or a material and optional options"
                    .into(),
            ),
        };
    if world
        .get_component_by_id_as::<MaterialComponent>(material)
        .is_none()
    {
        return Err("set_particle_emission(): expected a Material".into());
    }
    let mut config = ParticleEmission {
        material,
        ..Default::default()
    };
    if let Some(options) = options {
        for (key, value) in options {
            let vector = |value| {
                let vector = value_as_f32_array::<3>(value)?;
                if vector.iter().any(|value| !value.is_finite()) {
                    return Err(format!(
                        "set_particle_emission(): {key} requires finite values"
                    ));
                }
                Ok(vector)
            };
            let number = |min: f64, max: f64| match value {
                Value::Number(number) if (*number >= min && *number <= max) => Ok(*number as f32),
                _ => Err(format!(
                    "set_particle_emission(): {key} must be between {min} and {max}"
                )),
            };
            match key.as_str() {
                "capacity" => {
                    let capacity = number(1.0, 64.0)?;
                    if capacity.fract() != 0.0 {
                        return Err("set_particle_emission(): capacity must be an integer".into());
                    }
                    config.capacity = capacity as usize;
                }
                "interval" => config.interval = number(0.005, 10.0)?,
                "lifetime" => config.lifetime = number(0.01, 20.0)?,
                "diameter" => config.diameter = number(0.0001, 10.0)?,
                "growth" => config.growth = number(0.01, 20.0)?,
                "opacity" => config.opacity = number(0.0, 0.98)?,
                "fade_start" => config.fade_start = number(0.0, 0.99)?,
                "spread" => config.spread = number(0.0, 100.0)?,
                "offset" => config.offset = vector(value)?,
                "velocity" => config.velocity = vector(value)?,
                "acceleration" => config.acceleration = vector(value)?,
                "color_times" => {
                    let [middle, end] = value_as_f32_array::<2>(value)?;
                    if !(0.0 < middle && middle < end && end <= 1.0) {
                        return Err("set_particle_emission(): color_times must satisfy 0 < middle < end <= 1".into());
                    }
                    config.color_times = [middle, end];
                }
                "colors" => {
                    let Value::Array(colors) = value else {
                        return Err(
                            "set_particle_emission(): colors must contain three RGB arrays".into(),
                        );
                    };
                    if colors.len() != 3 {
                        return Err(
                            "set_particle_emission(): colors must contain three RGB arrays".into(),
                        );
                    }
                    for (color, value) in config.colors.iter_mut().zip(colors) {
                        *color = vector(value)?;
                    }
                }
                _ => return Err(format!("set_particle_emission(): unknown option {key}")),
            }
        }
    }
    Ok(Some(config))
}

fn require_live_component(world: &World, id: ComponentId, context: &str) -> Result<(), String> {
    if world.get_component_record(id).is_some() {
        Ok(())
    } else {
        Err(format!("{context}: component does not exist"))
    }
}

fn value_as_f32_array<const N: usize>(value: &Value) -> Result<[f32; N], String> {
    let Value::Array(values) = value else {
        return Err(format!("expected array, got {:?}", value));
    };
    if values.len() != N {
        return Err(format!("expected array of len {}, got {}", N, values.len()));
    }
    let mut out = [0.0_f32; N];
    for (i, value) in values.iter().enumerate() {
        match value {
            Value::Number(n) => out[i] = *n as f32,
            other => return Err(format!("expected numeric array element, got {:?}", other)),
        }
    }
    Ok(out)
}

fn value_as_string(value: &Value, method: &str) -> Result<String, String> {
    match value {
        Value::String(s) => Ok(s.clone()),
        other => Err(format!("{method}: expected string, got {:?}", other)),
    }
}

fn value_as_u16(value: &Value, method: &str) -> Result<u16, String> {
    match value {
        Value::Number(n) if *n >= 0.0 && *n <= u16::MAX as f64 => Ok(*n as u16),
        other => Err(format!("{method}: expected status number, got {:?}", other)),
    }
}

fn request_id_from_value(value: &Value) -> Result<u64, String> {
    let Value::Map(map) = value else {
        return Err(format!(
            "reply_text: expected request object, got {:?}",
            value
        ));
    };
    let Some(Value::Number(request_id)) = map.get("request_id") else {
        return Err("reply_text: request missing numeric request_id".to_string());
    };
    if *request_id < 0.0 {
        return Err("reply_text: request_id must be non-negative".to_string());
    }
    Ok(*request_id as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ecs::component::{
        AmplitudeSample, AmplitudeStatus, AudioBandPassFilterComponent, ColorComponent,
        ComponentRef, RayCastComponent, TransformComponent, VolumeNormalizationComponent,
    };

    #[test]
    fn audio_analysis_scalar_reads_are_finite_and_expose_only_normalizer_gain() {
        let mut world = World::default();
        let raw_id = world.add_component(AmplitudeComponent::rolling_window(0.08).unwrap());
        let normalization_id = world.add_component(VolumeNormalizationComponent::from(
            ComponentRef::Query("#raw".into()),
        ));

        let live = AmplitudeSample {
            generation: 0,
            sequence: 1,
            timestamp_sec: 1.0,
            valid_frames: 480,
            rms: 0.04,
            peak: 0.10,
            status: AmplitudeStatus::Live,
        };
        world
            .get_component_by_id_as_mut::<AmplitudeComponent>(raw_id)
            .unwrap()
            .retained = live;
        let normalized = world
            .get_component_by_id_as_mut::<VolumeNormalizationComponent>(normalization_id)
            .unwrap();
        normalized.retained = AmplitudeSample { rms: 0.08, ..live };
        normalized.current_gain_db = 6.0;

        for (id, ty, method, expected) in [
            (raw_id, "Amplitude", "value", 0.04),
            (normalization_id, "VolumeNormalization", "value", 0.08),
            (normalization_id, "VolumeNormalization", "gain_db", 6.0),
        ] {
            let Value::Number(value) =
                invoke_component_method(&mut world, id, ty, method, &[], |_| {}).unwrap()
            else {
                panic!("{ty}.{method}() should return a number");
            };
            assert!(
                (value - expected).abs() < 1e-6,
                "{ty}.{method}() returned {value}"
            );
        }

        for status in [
            AmplitudeStatus::Pending,
            AmplitudeStatus::Neutral,
            AmplitudeStatus::Invalid,
        ] {
            let sample_for = |generation| match status {
                AmplitudeStatus::Pending => AmplitudeSample::pending(generation),
                AmplitudeStatus::Neutral | AmplitudeStatus::Invalid => {
                    AmplitudeSample::neutral(generation, status)
                }
                AmplitudeStatus::Live => unreachable!(),
            };
            let raw = world
                .get_component_by_id_as_mut::<AmplitudeComponent>(raw_id)
                .unwrap();
            raw.retained = sample_for(raw.generation);
            let normalization = world
                .get_component_by_id_as_mut::<VolumeNormalizationComponent>(normalization_id)
                .unwrap();
            normalization.retained = sample_for(normalization.generation);
            normalization.current_gain_db = f32::NAN;

            for (id, ty, method) in [
                (raw_id, "Amplitude", "value"),
                (normalization_id, "VolumeNormalization", "value"),
                (normalization_id, "VolumeNormalization", "gain_db"),
            ] {
                let Value::Number(value) =
                    invoke_component_method(&mut world, id, ty, method, &[], |_| {}).unwrap()
                else {
                    panic!("{ty}.{method}() should return a number");
                };
                assert!(
                    value.is_finite(),
                    "{status:?}: {ty}.{method}() returned {value}"
                );
                assert_eq!(value, 0.0);
            }
        }

        let error =
            invoke_component_method(&mut world, raw_id, "Amplitude", "gain_db", &[], |_| {})
                .expect_err("Amplitude must not invent a gain diagnostic");
        assert!(error.contains("unsupported live component method 'Amplitude.gain_db'"));
    }

    #[test]
    fn humanoid_bone_and_parent_transform_return_transforms_or_null() {
        use crate::engine::ecs::component::{GLTFComponent, HumanoidSlot, OpacityComponent};
        let mut world = World::default();
        let hips = world.add_component(TransformComponent::new());
        let between = world.add_component(OpacityComponent::new());
        let thigh = world.add_component(TransformComponent::new());
        world.add_child(hips, between).unwrap();
        world.add_child(between, thigh).unwrap();
        let mut gltf = GLTFComponent::new("model.glb");
        gltf.humanoid_bones.insert(HumanoidSlot::LeftUpperLeg, thigh);
        let model = world.add_component(gltf);
        let mut call = |id, kind: &str, method: &str, args: &[Value]| {
            invoke_component_method(&mut world, id, kind, method, args, |_| {})
        };
        let is = |value: Value, wanted| matches!(value, Value::ComponentObject { id, .. } if id == wanted);
        let slot = |name: &str| [Value::String(name.into())];
        assert!(is(call(model, "GLTF", "humanoid_bone", &slot("left_upper_leg")).unwrap(), thigh));
        assert!(matches!(call(model, "GLTF", "humanoid_bone", &slot("head")), Ok(Value::Null)));
        assert!(call(model, "GLTF", "humanoid_bone", &slot("tail")).is_err());
        assert!(is(call(thigh, "Transform", "parent_transform", &[]).unwrap(), hips));
        assert!(matches!(call(hips, "Transform", "parent_transform", &[]), Ok(Value::Null)));
    }

    #[test]
    fn transform_local_bounds_waits_for_complete_geometry_and_uses_root_local_space() {
        use crate::engine::ecs::component::{BoundsComponent, GLTFComponent, RenderableComponent};
        use crate::engine::graphics::bounds::Aabb;
        let mut world = World::default();
        let root = world.add_component(
            TransformComponent::new()
                .with_position(100.0, 0.0, 0.0)
                .with_scale(5.0, 5.0, 5.0),
        );
        let child = world.add_component(
            TransformComponent::new()
                .with_position(2.0, 3.0, -4.0)
                .with_scale(2.0, 1.0, 3.0),
        );
        world.add_child(root, child).unwrap();
        let mesh = world.add_component(RenderableComponent::cube());
        world.add_child(child, mesh).unwrap();
        let read = |world: &mut World| {
            invoke_component_method(world, root, "Transform", "local_bounds", &[], |_| {
                panic!("read-only query")
            })
        };
        assert_eq!(read(&mut world).unwrap(), Value::Null);
        let bounds = world.add_component(BoundsComponent::new(Aabb {
            min: [-1.0, 0.0, -1.0],
            max: [1.0, 2.0, 1.0],
        }));
        world.add_child(mesh, bounds).unwrap();
        let Value::Map(measured) = read(&mut world).unwrap() else {
            panic!("bounds map expected")
        };
        assert_eq!(
            measured["min"],
            Value::Array(vec![
                Value::Number(0.0),
                Value::Number(3.0),
                Value::Number(-7.0)
            ])
        );
        assert_eq!(
            measured["max"],
            Value::Array(vec![
                Value::Number(4.0),
                Value::Number(5.0),
                Value::Number(-1.0)
            ])
        );
        let loading = world.add_component(GLTFComponent::new("pending.glb"));
        world.add_child(root, loading).unwrap();
        assert_eq!(
            read(&mut world).unwrap(),
            Value::Null,
            "never return partial import bounds"
        );
    }

    fn object(id: ComponentId, ty: &str) -> Value {
        Value::ComponentObject {
            id,
            component_type: ty.to_string(),
        }
    }

    #[test]
    fn input_live_master_gate_and_xr_locomotion_gate() {
        let mut world = World::default();
        let desktop = world.add_component(InputComponent::new());
        let xr_gamepad = world.add_component(InputXRGamepadComponent::new());

        invoke_component_method(&mut world, desktop, "Input", "disable", &[], |_| {}).unwrap();
        invoke_component_method(
            &mut world,
            xr_gamepad,
            "InputXRGamepad",
            "disable",
            &[],
            |_| {},
        )
        .unwrap();

        assert!(
            !world
                .get_component_by_id_as::<InputComponent>(desktop)
                .unwrap()
                .enabled
        );
        let xr = world
            .get_component_by_id_as::<InputXRGamepadComponent>(xr_gamepad)
            .unwrap();
        assert!(xr.enabled, "raw XR gamepad observation remains enabled");
        assert!(!xr.locomotion, "built-in XR locomotion is relinquished");

        invoke_component_method(&mut world, desktop, "Input", "enable", &[], |_| {}).unwrap();
        invoke_component_method(
            &mut world,
            xr_gamepad,
            "InputXRGamepad",
            "enable",
            &[],
            |_| {},
        )
        .unwrap();

        assert!(
            world
                .get_component_by_id_as::<InputComponent>(desktop)
                .unwrap()
                .enabled
        );
        assert!(
            world
                .get_component_by_id_as::<InputXRGamepadComponent>(xr_gamepad)
                .unwrap()
                .locomotion
        );
    }

    #[test]
    fn input_live_translation_and_rotation_gates_are_independent() {
        let mut world = World::default();
        let input = world.add_component(InputComponent::new());

        invoke_component_method(
            &mut world,
            input,
            "Input",
            "set_translation_enabled",
            &[Value::Bool(false)],
            |_| {},
        )
        .unwrap();
        let state = world
            .get_component_by_id_as::<InputComponent>(input)
            .unwrap();
        assert!(state.enabled);
        assert!(!state.translation_enabled);
        assert!(state.rotation_enabled);

        invoke_component_method(
            &mut world,
            input,
            "Input",
            "set_rotation_enabled",
            &[Value::Bool(false)],
            |_| {},
        )
        .unwrap();
        let state = world
            .get_component_by_id_as::<InputComponent>(input)
            .unwrap();
        assert!(state.enabled);
        assert!(!state.translation_enabled);
        assert!(!state.rotation_enabled);
    }

    #[test]
    fn transform_trs_is_an_opaque_copied_value_and_setter_emits_existing_update_intent() {
        let mut world = World::default();
        let source = world.add_component(
            TransformComponent::new()
                .with_position(1.0, 2.0, 3.0)
                .with_rotation_quat([0.0, 0.0, 0.70710677, 0.70710677])
                .with_scale(4.0, 5.0, 6.0),
        );
        let target = world.add_component(TransformComponent::new());
        let component_count = world.all_components().count();

        let pose = invoke_component_method(&mut world, source, "Transform", "trs", &[], |_| {})
            .expect("local TRS getter");
        assert_eq!(
            pose,
            Value::TransformTrs(crate::engine::transform::TransformTrs::new(
                [1.0, 2.0, 3.0],
                [0.0, 0.0, 0.70710677, 0.70710677],
                [4.0, 5.0, 6.0],
            ))
        );

        let mut emitted = Vec::new();
        invoke_component_method(&mut world, target, "Transform", "trs", &[pose], |intent| {
            emitted.push(intent)
        })
        .expect("local TRS setter");

        assert!(matches!(
            emitted.as_slice(),
            [IntentValue::UpdateTransform {
                component_id,
                translation: [1.0, 2.0, 3.0],
                rotation_quat_xyzw: [0.0, 0.0, 0.70710677, 0.70710677],
                scale: [4.0, 5.0, 6.0],
            }] if *component_id == target
        ));
        assert_eq!(world.all_components().count(), component_count);

        let error = invoke_component_method(
            &mut world,
            target,
            "Transform",
            "trs",
            &[Value::Array(Vec::new())],
            |_| {},
        )
        .expect_err("an array is not an opaque TransformTrs value");
        assert!(error.contains("one TransformTrs value"), "{error}");
    }

    #[test]
    fn transform_world_trs_reads_cached_pose_and_emits_a_world_space_setter() {
        let mut world = World::default();
        let source = world.add_component(TransformComponent::new().with_position(3.0, 4.0, 5.0));
        let target = world.add_component(TransformComponent::new());
        let source_transform = world
            .get_component_by_id_as_mut::<TransformComponent>(source)
            .unwrap();
        source_transform.transform.set_matrix_world(source_transform.transform.model);

        let pose =
            invoke_component_method(&mut world, source, "TransformWorld", "trs", &[], |_| {})
                .expect("world TRS getter");
        let mut emitted = Vec::new();
        invoke_component_method(
            &mut world,
            target,
            "TransformWorld",
            "trs",
            &[pose],
            |intent| emitted.push(intent),
        )
        .expect("world TRS setter");

        assert!(matches!(
            emitted.as_slice(),
            [IntentValue::SetTransformTrs {
                component_id,
                space: TransformSpace::World,
                value,
            }] if *component_id == target && value.translation == [3.0, 4.0, 5.0]
        ));
    }

    #[test]
    fn new_live_methods_validate_and_emit_scalar_recipients() {
        let mut world = World::default();
        let parent = world.add_component(TransformComponent::new());
        let child = world.add_component(ColorComponent::rgba(1.0, 1.0, 1.0, 1.0));
        let prefab = world.add_component(TransformComponent::new());
        let raycaster = world.add_component(RayCastComponent::event_driven());
        let band_pass = world.add_component(AudioBandPassFilterComponent::default());
        let mut emitted = Vec::new();

        invoke_component_method(
            &mut world,
            parent,
            "Transform",
            "set_color",
            &[Value::Array(vec![
                Value::Number(0.1),
                Value::Number(0.2),
                Value::Number(0.3),
                Value::Number(1.0),
            ])],
            |intent| emitted.push(intent),
        )
        .unwrap();
        invoke_component_method(&mut world, child, "Color", "detach", &[], |intent| {
            emitted.push(intent)
        })
        .unwrap();
        invoke_component_method(
            &mut world,
            parent,
            "Transform",
            "attach_clone",
            &[object(prefab, "Transform")],
            |intent| emitted.push(intent),
        )
        .unwrap();
        invoke_component_method(
            &mut world,
            parent,
            "Transform",
            "remove_child",
            &[Value::Number(2.0)],
            |intent| emitted.push(intent),
        )
        .unwrap();
        invoke_component_method(
            &mut world,
            prefab,
            "Transform",
            "remove_subtree",
            &[],
            |intent| emitted.push(intent),
        )
        .unwrap();
        invoke_component_method(
            &mut world,
            raycaster,
            "Raycast",
            "request_raycast",
            &[],
            |intent| emitted.push(intent),
        )
        .unwrap();
        invoke_component_method(
            &mut world,
            band_pass,
            "AudioBandPassFilter",
            "set_center_hz",
            &[Value::Number(880.0)],
            |intent| emitted.push(intent),
        )
        .unwrap();

        assert!(matches!(
            emitted[0],
            IntentValue::SetColor { component_id, .. } if component_id == parent
        ));
        assert!(matches!(
            emitted[1],
            IntentValue::Detach { component_id } if component_id == child
        ));
        assert!(matches!(
            emitted[2],
            IntentValue::AttachClone { parent: id, prefab_root }
                if id == parent && prefab_root == prefab
        ));
        assert!(matches!(
            emitted[3],
            IntentValue::RemoveChild { parent: id, index: 2 } if id == parent
        ));
        assert!(matches!(
            emitted[4],
            IntentValue::RemoveSubtree { component_id } if component_id == prefab
        ));
        assert!(matches!(
            emitted[5],
            IntentValue::RequestRaycast { component_id } if component_id == raycaster
        ));
        assert!(matches!(
            emitted[6],
            IntentValue::AudioBandPassSetCenterHz { component_id, center_hz }
                if component_id == band_pass && center_hz == 880.0
        ));

        assert!(
            invoke_component_method(
                &mut world,
                parent,
                "Transform",
                "remove_child",
                &[Value::Number(-1.0)],
                |_| {},
            )
            .is_err()
        );
        world.remove_component_leaf(child).unwrap();
        assert!(
            invoke_component_method(&mut world, child, "Color", "detach", &[], |_| {}).is_err()
        );
    }
}
