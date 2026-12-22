//! Direct component construction for the RuntimeSpec launch-scene slice.
//!
//! This consumes the crate-owned MMS DTO directly. Components outside the
//! bounded slice return `None`, allowing the caller to use the frozen legacy
//! compatibility path without partially mutating the world.

use meow_meow_script as mms;

use crate::engine::ecs::component::{
    AmbientLightComponent, AnimationComponent, AnimationState, BackgroundColorComponent,
    BloomComponent, BlurPassComponent, Camera3DComponent, ColorComponent,
    DirectionalLightComponent, EmissiveComponent, EmissivePassComponent, KeyframeComponent,
    PointerComponent, RayCastComponent, RaycastableComponent, RefractionComponent,
    RenderGraphComponent, RenderableComponent, RendererSettingsComponent,
    RoughTransmissionComponent, TransformComponent, UnlitComponent,
};
use crate::engine::ecs::{ComponentId, SignalEmitter, World};

use super::host::MittensHost;
use super::runtime_config::{ComponentInitializerKind, MittensBinding};
use crate::engine::ecs::component::material::{
    MaterialBaseComponent, MaterialComponent, MaterialDefinitionComponent,
};

const DIRECT_COMPONENTS: &[&str] = &[
    "Armature",
    "Joint",
    "Raycast",
    "MaterialBase",
    "MaterialDefinition",
    "Material",
    "UV",
    "AmbientLight",
    "Animation",
    "BackgroundColor",
    "Bloom",
    "BlurPass",
    "Camera3D",
    "Color",
    "DirectionalLight",
    "Emissive",
    "EmissivePass",
    "Pointer",
    "Keyframe",
    "Raycastable",
    "Refraction",
    "RenderGraph",
    "Renderable",
    "RendererSettings",
    "RoughTransmission",
    "Unlit",
    "Transform",
];

pub(crate) fn try_spawn_tree(
    tree: &mms::MaterializedCE,
    bindings: &mms::ImplementationBindings<MittensBinding>,
    world: &mut World,
    emit: &mut dyn SignalEmitter,
    initialize: bool,
) -> Option<Result<ComponentId, String>> {
    match tree_is_direct(tree, bindings) {
        Ok(true) => {}
        Ok(false) => return None,
        Err(error) => return Some(Err(error)),
    }
    Some(spawn_tree_uninitialized(tree, bindings, world).map(|root| {
        if initialize {
            world.init_component_tree(root, emit);
        }
        root
    }))
}

/// Material resources have no legacy constructor. Materialize them through the
/// configured host before an enclosing legacy scene subtree is converted.
/// The enclosing spawn owns initialization after attaching these children.
pub(crate) fn materialize_material_children(
    tree: &mut mms::MaterializedCE,
    bindings: &mms::ImplementationBindings<MittensBinding>,
    world: &mut World,
    emit: &mut dyn SignalEmitter,
) -> Result<(), String> {
    for child in &mut tree.children {
        let mms::CeChild::Spawn(subtree) = child else {
            continue;
        };
        if matches!(
            subtree.component_type.as_str(),
            "Material" | "MaterialDefinition" | "MaterialBase" | "Armature" | "Joint"
        ) {
            let id = try_spawn_tree(subtree, bindings, world, emit, false)
                .ok_or("material resources require configured construction")??;
            *child = mms::CeChild::Attach(MittensHost::component_handle(id));
        } else {
            materialize_material_children(subtree, bindings, world, emit)?;
        }
    }
    Ok(())
}

fn tree_is_direct(
    tree: &mms::MaterializedCE,
    bindings: &mms::ImplementationBindings<MittensBinding>,
) -> Result<bool, String> {
    if tree.deferred_block.is_some() || !tree.positionals.is_empty() {
        return Ok(false);
    }
    if tree.deferred_callback.is_some() && tree.component_type != "Keyframe" {
        return Err(format!(
            "{} is not declared to own a deferred callback",
            tree.component_type
        ));
    }
    if tree.deferred_callback.is_some() != tree.deferred_callback_effect_profile.is_some() {
        return Err(format!(
            "{} deferred callback and effect profile must be supplied together",
            tree.component_type
        ));
    }
    let Some(operation_id) = tree.constructor.operation_id else {
        return Ok(false);
    };
    let component = match bindings.get(operation_id) {
        Some(MittensBinding::ComponentConstructor { component, name })
            if *name == tree.constructor.name.as_deref() =>
        {
            *component
        }
        Some(binding) => {
            return Err(format!(
                "{operation_id:?} resolved to {binding:?}, not the selected constructor for {}",
                tree.component_type,
            ));
        }
        None => return Err(format!("unknown component constructor ID {operation_id:?}")),
    };
    if component != tree.component_type {
        return Err(format!(
            "component constructor {operation_id:?} creates {component}, not {}",
            tree.component_type
        ));
    }
    if !DIRECT_COMPONENTS.contains(&component) {
        return Ok(false);
    }
    for call in &tree.initializer_calls {
        let Some(id) = call.operation_id else {
            return Ok(false);
        };
        match bindings.get(id) {
            Some(MittensBinding::ComponentInitializer {
                component: bound_component,
                name,
                kind: ComponentInitializerKind::Call,
            }) if *bound_component == component && *name == call.name => {}
            Some(binding) => {
                return Err(format!(
                    "{id:?} resolved to {binding:?}, not {component} call initializer '{}'",
                    call.name
                ));
            }
            None => return Err(format!("unknown call initializer ID {id:?}")),
        }
    }
    for property in &tree.properties {
        let Some(id) = property.operation_id else {
            return Ok(false);
        };
        match bindings.get(id) {
            Some(MittensBinding::ComponentInitializer {
                component: bound_component,
                name,
                kind: ComponentInitializerKind::Property,
            }) if *bound_component == component && *name == property.name => {}
            Some(binding) => {
                return Err(format!(
                    "{id:?} resolved to {binding:?}, not {component} property initializer '{}'",
                    property.name
                ));
            }
            None => return Err(format!("unknown property initializer ID {id:?}")),
        }
    }
    for child in &tree.children {
        if let mms::CeChild::Spawn(child) = child {
            if !tree_is_direct(child, bindings)? {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

fn spawn_tree_uninitialized(
    tree: &mms::MaterializedCE,
    bindings: &mms::ImplementationBindings<MittensBinding>,
    world: &mut World,
) -> Result<ComponentId, String> {
    let operation_id = tree.constructor.operation_id.ok_or_else(|| {
        format!(
            "{} has no configured constructor operation",
            tree.component_type
        )
    })?;
    let component = match bindings.get(operation_id) {
        Some(MittensBinding::ComponentConstructor { component, name })
            if *name == tree.constructor.name.as_deref() =>
        {
            *component
        }
        _ => {
            return Err(format!(
                "{operation_id:?} is not the selected Mittens component constructor"
            ));
        }
    };
    // An explicitly bucketed built-in definition owns metadata independently.
    let isolated_builtin = component == "MaterialDefinition"
        && tree
            .initializer_calls
            .iter()
            .any(|call| call.name == "opaque_bucket");
    let id = if isolated_builtin {
        crate::scripting::material_definition_binding::create(
            world,
            tree.constructor.name.as_deref(),
            &tree.constructor.arguments,
            true,
        )?
    } else {
        create_component(
            world,
            component,
            tree.constructor.name.as_deref(),
            &tree.constructor.arguments,
            tree.deferred_callback,
            tree.deferred_callback_effect_profile,
        )?
    };

    for call in &tree.initializer_calls {
        apply_call(world, id, component, &call.name, &call.arguments)?;
    }
    apply_node_properties(world, id, &tree.properties)?;

    if !tree.positionals.is_empty() {
        return Err(format!(
            "direct {component} construction does not accept positional values"
        ));
    }
    for child in &tree.children {
        let child = match child {
            mms::CeChild::Spawn(child) => spawn_tree_uninitialized(child, bindings, world)?,
            mms::CeChild::Attach(handle) => MittensHost::component_id(*handle),
        };
        world
            .add_child(id, child)
            .map_err(|error| format!("attach child to {component} failed: {error}"))?;
    }
    if matches!(component, "MaterialDefinition" | "Material") {
        world.mark_material_changed(id);
    }
    Ok(id)
}

fn create_component(
    world: &mut World,
    component: &str,
    constructor: Option<&str>,
    args: &[mms::Value],
    deferred_callback: Option<mms::SessionCallbackRef>,
    deferred_callback_effect_profile: Option<mms::KeyframeEffectProfile>,
) -> Result<ComponentId, String> {
    let id = match component {
        "Armature" | "Joint" => {
            crate::scripting::rigging_binding::create(world, component, constructor, args)?
        }
        "UV" => world.add_component(crate::engine::ecs::component::UVComponent::new()),
        "MaterialBase" => world.add_component(MaterialBaseComponent(match constructor {
            Some("planar_reflective") => {
                crate::engine::graphics::materials::MaterialBaseKind::PlanarReflective
            }
            Some("extracted_emissive") => {
                crate::engine::graphics::materials::MaterialBaseKind::ExtractedEmissive
            }
            Some("billboard") => crate::engine::graphics::materials::MaterialBaseKind::Billboard,
            Some("axial_billboard") => {
                crate::engine::graphics::materials::MaterialBaseKind::AxialBillboard
            }
            Some("vertex_lambert") => {
                crate::engine::graphics::materials::MaterialBaseKind::VertexLambert
            }
            Some("splat") => crate::engine::graphics::materials::MaterialBaseKind::Splat,
            Some("wave_grid") => crate::engine::graphics::materials::MaterialBaseKind::WaveGrid,
            _ => crate::engine::graphics::materials::MaterialBaseKind::Surface,
        })),
        "MaterialDefinition" => {
            crate::scripting::material_definition_binding::create(world, constructor, args, false)?
        }
        "Material" => {
            let definition = material_reference(args, 0)?;
            if world
                .get_component_by_id_as::<MaterialDefinitionComponent>(definition)
                .is_none()
            {
                return Err("Material requires a MaterialDefinition".into());
            }
            world.add_component(MaterialComponent {
                definition,
                environment: None,
                values: Default::default(),
            })
        }
        "Transform" => world.add_component(TransformComponent::new()),
        "Animation" => {
            let mut animation = AnimationComponent::new();
            match constructor {
                Some("playing") => animation = animation.with_state(AnimationState::Playing),
                Some("paused") => animation = animation.with_state(AnimationState::Paused),
                Some("looping") | None => animation = animation.with_state(AnimationState::Looping),
                Some("length") => animation = animation.with_length_beats(f64_arg(args, 0)?),
                Some("scope") => {
                    animation = animation.with_scope_source(component_ref_arg(world, args, 0)?)
                }
                Some(other) => {
                    return Err(format!(
                        "unsupported direct Animation constructor '{other}'"
                    ));
                }
            }
            world.add_component(animation)
        }
        "Keyframe" if constructor == Some("at") => {
            let callback = deferred_callback.ok_or_else(|| {
                "direct Keyframe.at requires a session-owned deferred callback".to_string()
            })?;
            let effect_profile = deferred_callback_effect_profile.ok_or_else(|| {
                "direct Keyframe.at requires the session-computed callback effect profile"
                    .to_string()
            })?;
            world.add_component(KeyframeComponent::new_with_session_callback(
                f64_arg(args, 0)?,
                callback,
                effect_profile,
            ))
        }
        "Keyframe" => return Err("direct Keyframe requires .at(beat)".into()),
        "Renderable" if constructor == Some("cube") => {
            world.add_component(RenderableComponent::cube())
        }
        "Renderable" => {
            return Err("direct Renderable slice currently supports only .cube()".into());
        }
        "Color" if constructor == Some("rgba") => world.add_component(ColorComponent::rgba(
            f32_arg(args, 0)?,
            f32_arg(args, 1)?,
            f32_arg(args, 2)?,
            f32_arg(args, 3)?,
        )),
        "Color" => world.add_component(ColorComponent::new()),
        "Refraction" => world.add_component(RefractionComponent::new()),
        "RoughTransmission" => world.add_component(RoughTransmissionComponent::new()),
        "Unlit" => world.add_component(UnlitComponent),
        "Emissive" => world.add_component(match constructor {
            Some("off") => EmissiveComponent::off(),
            _ => EmissiveComponent::on(),
        }),
        "AmbientLight" if constructor == Some("rgb") => world.add_component(
            AmbientLightComponent::rgb(f32_arg(args, 0)?, f32_arg(args, 1)?, f32_arg(args, 2)?),
        ),
        "AmbientLight" => world.add_component(AmbientLightComponent::new()),
        "BackgroundColor" if constructor == Some("rgba") => {
            let background = world.add_component(BackgroundColorComponent::new());
            let color = world.add_component(ColorComponent::rgba(
                f32_arg(args, 0)?,
                f32_arg(args, 1)?,
                f32_arg(args, 2)?,
                f32_arg(args, 3)?,
            ));
            world
                .add_child(background, color)
                .map_err(|error| format!("attach BackgroundColor color: {error}"))?;
            background
        }
        "BackgroundColor" => world.add_component(BackgroundColorComponent::new()),
        "RenderGraph" => world.add_component(match constructor {
            Some("off") => RenderGraphComponent::off(),
            _ => RenderGraphComponent::on(),
        }),
        "EmissivePass" => world.add_component(EmissivePassComponent::new()),
        "Bloom" => world.add_component(BloomComponent::new()),
        "BlurPass" => world.add_component(BlurPassComponent::new()),
        "Camera3D" => world.add_component(Camera3DComponent::new()),
        "Raycast" => world.add_component(match constructor {
            Some("continuous") => RayCastComponent::continuous(),
            _ => RayCastComponent::event_driven(),
        }),
        "Pointer" => world.add_component(match constructor {
            Some("disabled") => PointerComponent::disabled(),
            _ => PointerComponent::new(),
        }),
        "Raycastable" => world.add_component(match constructor {
            Some("disabled") => RaycastableComponent::disabled(),
            Some("drag_only") => RaycastableComponent::drag_only(),
            Some("click_only") => RaycastableComponent::click_only(),
            _ => RaycastableComponent::enabled(),
        }),
        "DirectionalLight" => world.add_component(DirectionalLightComponent::new()),
        "RendererSettings" => world.add_component(match constructor {
            Some("msaa_off") => RendererSettingsComponent::msaa_off(),
            _ => RendererSettingsComponent::new(),
        }),
        _ => {
            return Err(format!(
                "component {component} is outside the direct launch-scene slice"
            ));
        }
    };

    if let Some(constructor) = constructor {
        let factory_only = matches!(
            (component, constructor),
            ("MaterialBase" | "MaterialDefinition" | "Material", mms::POSITIONAL_COMPONENT_CONSTRUCTOR)
                | (
                    "MaterialBase",
                    "extracted_emissive" | "planar_reflective" | "billboard" | "axial_billboard" | "vertex_lambert"
                        | "splat" | "wave_grid"
                )
                | ("MaterialDefinition", "anime" | "toon")
                | (
                    "Animation",
                    "playing" | "paused" | "looping" | "length" | "scope"
                )
                | ("Keyframe", "at")
                | ("Renderable", "cube")
                | ("Color", "rgba")
                | ("BackgroundColor", "rgba")
                | ("Emissive", "on" | "off")
                | ("AmbientLight", "rgb")
                | ("RenderGraph", "on" | "off")
                | ("Pointer", "disabled")
                | ("Raycast", "continuous" | "event_driven")
                | (
                    "Raycastable",
                    "disabled" | "drag_only" | "click_only" | "enabled"
                )
                | ("RendererSettings", "msaa_off")
        );
        if !factory_only {
            apply_call(world, id, component, constructor, args)?;
        }
    }
    Ok(id)
}

fn apply_call(
    world: &mut World,
    id: ComponentId,
    component: &str,
    method: &str,
    args: &[mms::Value],
) -> Result<(), String> {
    match component {
        "Armature" => crate::scripting::rigging_binding::apply(world, id, method, args)?,
        "UV" if method == "uv" => {
            let uv = [f32_arg(args, 0)?, f32_arg(args, 1)?];
            world
                .get_component_by_id_as_mut::<crate::engine::ecs::component::UVComponent>(id)
                .ok_or("missing UV component")?
                .uvs
                .push(uv);
        }
        "MaterialDefinition" => {
            crate::scripting::material_definition_binding::apply(world, id, method, args)?
        }
        "Material" if matches!(method, "inputs" | "descriptor_set") => {
            let fields = match args.first() {
                Some(mms::Value::Map(map)) => map.clone(),
                Some(mms::Value::Object(id)) => id
                    .with_map(Clone::clone)
                    .ok_or("stale material values table")?,
                _ => {
                    return Err(format!(
                        "Material.{method} requires a table of numeric material values"
                    ));
                }
            };
            for (name, value) in fields {
                set_material_input(world, id, &name, &value)?;
            }
        }
        "Animation" => {
            let scope = if method == "scope" {
                Some(component_ref_arg(world, args, 0)?)
            } else {
                None
            };
            let animation = world
                .get_component_by_id_as_mut::<AnimationComponent>(id)
                .ok_or("missing Animation after construction")?;
            match method {
                "playing" => animation.state = AnimationState::Playing,
                "paused" => animation.state = AnimationState::Paused,
                "looping" => animation.state = AnimationState::Looping,
                "length" => animation.length_beats = Some(f64_arg(args, 0)?),
                "scope" => {
                    animation.scope_source = scope;
                    animation.resolved_scope = None;
                }
                _ => return Err(format!("unsupported direct Animation call '{method}'")),
            }
        }
        "Transform" => {
            let current = world
                .get_component_by_id_as::<TransformComponent>(id)
                .ok_or("missing Transform after construction")?
                .clone();
            let updated = match method {
                "position" => {
                    current.with_position(f32_arg(args, 0)?, f32_arg(args, 1)?, f32_arg(args, 2)?)
                }
                "scale" => {
                    current.with_scale(f32_arg(args, 0)?, f32_arg(args, 1)?, f32_arg(args, 2)?)
                }
                "rotation" | "rotation_euler" => current.with_rotation_euler(
                    f32_arg(args, 0)?,
                    f32_arg(args, 1)?,
                    f32_arg(args, 2)?,
                ),
                _ => return Err(format!("unsupported direct Transform call '{method}'")),
            };
            *world
                .get_component_by_id_as_mut::<TransformComponent>(id)
                .ok_or("missing Transform after construction")? = updated;
        }
        "Raycast" => {
            let mut ray = *world
                .get_component_by_id_as::<RayCastComponent>(id)
                .ok_or("missing Raycast")?;
            match method {
                "parent_forward" => ray.parent_forward = bool_arg(args, 0)?,
                "nearest_hit_only" => ray.nearest_hit_only = bool_arg(args, 0)?,
                "min_distance" => ray.min_distance = f32_arg(args, 0)?,
                "max_distance" => ray.max_distance = f32_arg(args, 0)?,
                _ => return Err(format!("unsupported Raycast call {method}")),
            }
            if !RayCastComponent::valid_distance_interval(ray.min_distance, ray.max_distance) {
                return Err(
                    "raycast distance interval requires finite non-negative bounds with min <= max"
                        .into(),
                );
            }
            *world
                .get_component_by_id_as_mut::<RayCastComponent>(id)
                .unwrap() = ray;
        }
        "Pointer" if method == "grab_pose" => {
            let pose = match args.first().and_then(|v| if let mms::Value::String(s) = v {Some(s.as_str())} else {None}) {
                Some("hand_bone") => crate::engine::ecs::component::PointerGrabPose::HandBone,
                Some("controller_grip") => crate::engine::ecs::component::PointerGrabPose::ControllerGrip,
                _ => return Err("Pointer.grab_pose expects hand_bone or controller_grip".into()),
            };
            world.get_component_by_id_as_mut::<PointerComponent>(id).ok_or("missing Pointer")?.grab_pose = pose;
        }
        "Pointer" if method == "grab_attachment" => {
            let reference = component_ref_arg(world, args, 0)?;
            world
                .get_component_by_id_as_mut::<PointerComponent>(id)
                .ok_or("missing Pointer")?
                .grab_attachment = Some(reference);
        }
        "Pointer" => {
            let updated = world
                .get_component_by_id_as::<PointerComponent>(id)
                .ok_or("missing Pointer")?
                .clone();
            let updated = if method == "debug_enable" {
                updated.debug_enable(bool_arg(args, 0)?)
            } else {
                let value = f32_arg(args, 0)?;
                if value < 0. || (method == "click_max_ray_angle_deg" && value > 180.) {
                    return Err(format!("invalid Pointer.{method} value"));
                }
                match method {
                    "min_grab_distance" => updated.min_grab_distance(value),
                    "click_max_screen_distance_px" => updated.click_max_screen_distance_px(value),
                    "click_max_ray_angle_deg" => updated.click_max_ray_angle_deg(value),
                    "click_max_origin_distance" => updated.click_max_origin_distance(value),
                    _ => return Err(format!("unsupported Pointer call {method}")),
                }
            };
            *world
                .get_component_by_id_as_mut::<PointerComponent>(id)
                .unwrap() = updated;
        }
        "Emissive" if method == "intensity" => {
            world
                .get_component_by_id_as_mut::<EmissiveComponent>(id)
                .ok_or("missing Emissive after construction")?
                .intensity = f32_arg(args, 0)?.max(0.0);
        }
        "Refraction" => {
            world
                .get_component_by_id_as_mut::<RefractionComponent>(id)
                .ok_or("missing Refraction after construction")?
                .apply_builder(method, f32_arg(args, 0)?)?;
        }
        "RoughTransmission" => {
            world
                .get_component_by_id_as_mut::<RoughTransmissionComponent>(id)
                .ok_or("missing RoughTransmission after construction")?
                .apply_builder(method, f32_arg(args, 0)?)?;
        }
        "Bloom" => {
            let bloom = world
                .get_component_by_id_as_mut::<BloomComponent>(id)
                .ok_or("missing Bloom after construction")?;
            match method {
                "on" => bloom.enabled = true,
                "off" => bloom.enabled = false,
                "enabled" => bloom.enabled = bool_arg(args, 0)?,
                "intensity" => bloom.intensity = f32_arg(args, 0)?.max(0.0),
                "radius_ndc" => bloom.radius_ndc = f32_arg(args, 0)?.max(0.0),
                "emissive_scale" => bloom.emissive_scale = f32_arg(args, 0)?.max(0.0),
                "half_res" => bloom.half_res = bool_arg(args, 0)?,
                "output_texture" => bloom.output_texture = Some(string_arg(args, 0)?.into()),
                _ => return Err(format!("unsupported direct Bloom call '{method}'")),
            }
        }
        "BlurPass" => {
            let blur = world
                .get_component_by_id_as_mut::<BlurPassComponent>(id)
                .ok_or("missing BlurPass after construction")?;
            match method {
                "on" => blur.enabled = true,
                "off" => blur.enabled = false,
                "enabled" => blur.enabled = bool_arg(args, 0)?,
                "radius_ndc" => blur.radius_ndc = f32_arg(args, 0)?.max(0.0),
                "half_res" => blur.half_res = bool_arg(args, 0)?,
                _ => return Err(format!("unsupported direct BlurPass call '{method}'")),
            }
        }
        "Camera3D" => {
            let camera = world
                .get_component_by_id_as_mut::<Camera3DComponent>(id)
                .ok_or("missing Camera3D after construction")?;
            match method {
                "enabled" => camera.enabled = bool_arg(args, 0)?,
                "fov" => camera.fov_y_degrees = f32_arg(args, 0)?,
                "near" => camera.z_near = f32_arg(args, 0)?,
                "far" => camera.z_far = f32_arg(args, 0)?,
                "capture_target" => {
                    let width = f32_arg(args, 0)?;
                    let height = f32_arg(args, 1)?;
                    if !(1.0..=4096.0).contains(&width) || !(1.0..=4096.0).contains(&height) {
                        return Err("Camera3D.capture_target expects a width and height from 1 to 4096".into());
                    }
                    camera.capture_extent = Some([width as u32, height as u32]);
                }
                _ => return Err(format!("unsupported direct Camera3D call '{method}'")),
            }
        }
        "DirectionalLight" => {
            let light = world
                .get_component_by_id_as_mut::<DirectionalLightComponent>(id)
                .ok_or("missing DirectionalLight after construction")?;
            match method {
                "intensity" => light.intensity = f32_arg(args, 0)?,
                "color" => light.color = [f32_arg(args, 0)?, f32_arg(args, 1)?, f32_arg(args, 2)?],
                _ => {
                    return Err(format!(
                        "unsupported direct DirectionalLight call '{method}'"
                    ));
                }
            }
        }
        "RendererSettings" if method == "preferred_xr_refresh_rate" => {
            let hz = f32_arg(args, 0)?;
            let settings = world
                .get_component_by_id_as_mut::<RendererSettingsComponent>(id)
                .ok_or("missing RendererSettings after construction")?;
            *settings = settings.with_preferred_xr_refresh_rate(hz)?;
        }
        "RendererSettings" if method == "window_visible" => {
            let settings = world
                .get_component_by_id_as_mut::<RendererSettingsComponent>(id)
                .ok_or("missing RendererSettings after construction")?;
            *settings = settings.with_window_visible(bool_arg(args, 0)?);
        }
        "RendererSettings" if method == "window_size" => {
            let settings = world
                .get_component_by_id_as::<RendererSettingsComponent>(id)
                .ok_or("missing RendererSettings after construction")?;
            let updated = settings.with_window_size(u32_arg(args, 0)?, u32_arg(args, 1)?);
            *world
                .get_component_by_id_as_mut::<RendererSettingsComponent>(id)
                .ok_or("missing RendererSettings after construction")? = updated;
        }
        "RendererSettings" if method == "desired_xr_resolution" => {
            let Some(mms::Value::Array(values)) = args.first() else {
                return Err("desired_xr_resolution requires a two-element array".into());
            };
            if values.len() != 2 {
                return Err("desired_xr_resolution requires a two-element array".into());
            }
            let resolution = RendererSettingsComponent::validate_xr_resolution([
                f64_arg(values, 0)?,
                f64_arg(values, 1)?,
            ])?;
            let settings = world
                .get_component_by_id_as::<RendererSettingsComponent>(id)
                .ok_or("missing RendererSettings after construction")?;
            *world
                .get_component_by_id_as_mut::<RendererSettingsComponent>(id)
                .ok_or("missing RendererSettings after construction")? =
                settings.with_desired_xr_resolution(resolution);
        }
        "RendererSettings" if method == "transmission_depth_compare" => {
            let settings = world
                .get_component_by_id_as::<RendererSettingsComponent>(id)
                .ok_or("missing RendererSettings after construction")?;
            let updated = settings.with_transmission_depth_compare(bool_arg(args, 0)?);
            *world
                .get_component_by_id_as_mut::<RendererSettingsComponent>(id)
                .ok_or("missing RendererSettings after construction")? = updated;
        }
        _ => return Err(format!("unsupported direct call {component}.{method}")),
    }
    Ok(())
}

fn apply_node_properties(
    world: &mut World,
    id: ComponentId,
    properties: &[mms::MaterializedProperty],
) -> Result<(), String> {
    for property in properties {
        match property.name.as_str() {
            "name" | "id" => {
                world
                    .get_component_record_mut(id)
                    .ok_or("component disappeared during construction")?
                    .name = value_as_string(&property.value)?.into();
            }
            "guid" => {
                let value = value_as_string(&property.value)?;
                let guid = uuid::Uuid::parse_str(&value)
                    .map_err(|error| format!("guid prop: invalid uuid '{value}': {error}"))?;
                world.set_component_guid(id, guid)?;
            }
            "class" => {
                let record = world
                    .get_component_record_mut(id)
                    .ok_or("component disappeared during construction")?;
                record.classes = match &property.value {
                    mms::Value::String(value) => {
                        value.split_whitespace().map(str::to_owned).collect()
                    }
                    mms::Value::Array(values) => values
                        .iter()
                        .map(value_as_string)
                        .collect::<Result<Vec<_>, _>>()?
                        .into_iter()
                        .map(str::to_owned)
                        .collect(),
                    value => {
                        return Err(format!(
                            "class expects a string or string array, got {value:?}"
                        ));
                    }
                };
            }
            other => return Err(format!("unsupported direct node property '{other}'")),
        }
    }
    Ok(())
}

pub(super) fn material_reference(args: &[mms::Value], index: usize) -> Result<ComponentId, String> {
    match args.get(index) {
        Some(mms::Value::ComponentObject { id, .. }) => Ok(MittensHost::component_id(*id)),
        _ => Err("material constructor requires a live component reference".into()),
    }
}

fn set_material_input(
    world: &mut World,
    id: ComponentId,
    name: &str,
    value: &mms::Value,
) -> Result<bool, String> {
    let definition = world
        .get_component_by_id_as::<MaterialComponent>(id)
        .ok_or("missing material")?
        .definition;
    let schema = world
        .get_component_by_id_as::<MaterialDefinitionComponent>(definition)
        .ok_or("missing material definition")?;
    let field = schema
        .fields
        .iter()
        .find(|field| field.name == name)
        .ok_or_else(|| format!("unknown material field '{name}'"))?;
    if field.ty == crate::engine::graphics::materials::MaterialFieldType::Cube {
        // The material keeps the probe's id; the renderer binds whatever
        // cube that probe holds.
        let probe = match value {
            mms::Value::ComponentObject { id, .. } => Some(MittensHost::component_id(*id)),
            _ => None,
        }
        .filter(|&probe| {
            world
                .get_component_by_id_as::<crate::engine::ecs::component::CubeCameraComponent>(probe)
                .is_some()
        });
        if probe.is_none() && !matches!(value, mms::Value::Null) {
            return Err(format!("material field '{name}' requires a CubeCamera"));
        }
        let material = world
            .get_component_by_id_as_mut::<MaterialComponent>(id)
            .unwrap();
        let changed = material.environment != probe;
        material.environment = probe;
        return Ok(changed);
    }
    let components: Vec<&mms::Value> = match value {
        mms::Value::Number(_) if field.ty.width() == 1 => vec![value],
        mms::Value::Array(values) if field.ty.width() > 1 && values.len() == field.ty.width() => {
            values.iter().collect()
        }
        _ => {
            return Err(format!(
                "material field '{name}' requires {:?} ({} finite f32 components)",
                field.ty,
                field.ty.width()
            ));
        }
    };
    let value = components
        .into_iter()
        .map(|value| match value {
            mms::Value::Number(number) if number.is_finite() && (*number as f32).is_finite() => {
                Ok(*number as f32)
            }
            _ => Err(format!(
                "material field '{name}' requires finite f32 components"
            )),
        })
        .collect::<Result<Vec<_>, _>>()?;
    let material = world
        .get_component_by_id_as_mut::<MaterialComponent>(id)
        .unwrap();
    if material.values.get(name) != Some(&value) {
        material.values.insert(name.to_owned(), value);
        return Ok(true);
    }
    Ok(false)
}

pub(crate) fn material_method(
    world: &mut World,
    id: ComponentId,
    method: &str,
    args: &[mms::Value],
) -> Result<mms::Value, String> {
    let name = string_arg(args, 0)?;
    match method {
        "set_input" => {
            if set_material_input(world, id, name, args.get(1).ok_or("missing input value")?)? {
                world.mark_material_changed(id);
            }
            Ok(mms::Value::Null)
        }
        "get_input" => {
            let material = world
                .get_component_by_id_as::<MaterialComponent>(id)
                .ok_or("missing material")?;
            let schema = world
                .get_component_by_id_as::<MaterialDefinitionComponent>(material.definition)
                .ok_or("missing material definition")?;
            let parameter_schema = schema.parameter_schema();
            let field = parameter_schema
                .field(name)
                .ok_or_else(|| format!("unknown material field '{name}'"))?;
            if field.ty.width() == 0 {
                // A cube input has no numeric value to read back.
                return Ok(mms::Value::Null);
            }
            let defaults = schema.default_values();
            let values = material
                .values
                .get(name)
                .map(Vec::as_slice)
                .unwrap_or(&defaults[field.slot..field.slot + field.ty.width()]);
            if field.ty.width() == 1 {
                Ok(mms::Value::Number(values[0] as f64))
            } else {
                Ok(mms::Value::Array(
                    values
                        .iter()
                        .map(|value| mms::Value::Number(*value as f64))
                        .collect(),
                ))
            }
        }
        _ => Err(format!("unknown material method '{method}'")),
    }
}

fn f32_arg(args: &[mms::Value], index: usize) -> Result<f32, String> {
    match args.get(index) {
        Some(mms::Value::Number(value)) => Ok(*value as f32),
        value => Err(format!(
            "expected f32 argument {}, got {value:?}",
            index + 1
        )),
    }
}

fn f64_arg(args: &[mms::Value], index: usize) -> Result<f64, String> {
    match args.get(index) {
        Some(mms::Value::Number(value)) => Ok(*value),
        value => Err(format!(
            "expected f64 argument {}, got {value:?}",
            index + 1
        )),
    }
}

fn component_ref_arg(
    world: &World,
    args: &[mms::Value],
    index: usize,
) -> Result<crate::engine::ecs::component::ComponentRef, String> {
    use crate::engine::ecs::component::ComponentRef;
    match args.get(index) {
        Some(mms::Value::ComponentObject { id, .. }) => {
            let id = MittensHost::component_id(*id);
            let guid = world
                .get_component_record(id)
                .ok_or_else(|| format!("Animation.scope component {id:?} is stale"))?
                .guid;
            Ok(ComponentRef::Guid(guid))
        }
        Some(mms::Value::String(value)) | Some(mms::Value::Identifier(value)) => {
            if let Some(raw) = value.strip_prefix("@uuid:") {
                uuid::Uuid::parse_str(raw)
                    .map(ComponentRef::Guid)
                    .map_err(|error| format!("invalid component UUID '{value}': {error}"))
            } else {
                Ok(ComponentRef::Query(value.clone()))
            }
        }
        value => Err(format!(
            "expected component or selector argument {}, got {value:?}",
            index + 1
        )),
    }
}

fn u32_arg(args: &[mms::Value], index: usize) -> Result<u32, String> {
    match args.get(index) {
        Some(mms::Value::Number(value)) => Ok(*value as u32),
        value => Err(format!(
            "expected u32 argument {}, got {value:?}",
            index + 1
        )),
    }
}

fn bool_arg(args: &[mms::Value], index: usize) -> Result<bool, String> {
    match args.get(index) {
        Some(mms::Value::Bool(value)) => Ok(*value),
        value => Err(format!(
            "expected bool argument {}, got {value:?}",
            index + 1
        )),
    }
}

pub(super) fn string_arg(args: &[mms::Value], index: usize) -> Result<&str, String> {
    args.get(index)
        .ok_or_else(|| format!("missing string argument {}", index + 1))
        .and_then(value_as_string)
}

fn value_as_string(value: &mms::Value) -> Result<&str, String> {
    match value {
        mms::Value::String(value) => Ok(value),
        value => Err(format!("expected string, got {value:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mismatched_operation_id_is_rejected_before_world_mutation() {
        let configured = crate::scripting::runtime_config::build_mittens_runtime().unwrap();
        let mut tree = configured
            .runtime()
            .materialize_component("Transform.position(1.0, 2.0, 3.0).scale(2.0, 2.0, 2.0) {}")
            .unwrap();
        tree.constructor.operation_id = tree.initializer_calls[0].operation_id;

        let mut world = World::default();
        let mut emit = crate::engine::ecs::CommandQueue::new();
        let error = try_spawn_tree(&tree, configured.bindings(), &mut world, &mut emit, false)
            .expect("a configured-ID mismatch must not use the legacy fallback")
            .unwrap_err();

        assert!(error.contains("not the selected constructor"), "{error}");
        assert_eq!(world.all_components().count(), 0);
    }

    #[test]
    fn universal_properties_use_bound_ids_on_the_direct_path() {
        let configured = crate::scripting::runtime_config::build_mittens_runtime().unwrap();
        let tree = configured
            .runtime()
            .materialize_component("Transform { name = \"root\" class = [\"scene\", \"visible\"] }")
            .unwrap();
        assert!(
            tree.properties
                .iter()
                .all(|property| property.operation_id.is_some())
        );

        let mut world = World::default();
        let mut emit = crate::engine::ecs::CommandQueue::new();
        let id = try_spawn_tree(&tree, configured.bindings(), &mut world, &mut emit, false)
            .expect("bound universal properties should stay on the direct path")
            .unwrap();
        let record = world.get_component_record(id).unwrap();
        assert_eq!(record.name, "root");
        assert_eq!(record.classes, ["scene", "visible"]);
    }

    #[test]
    fn transmissive_material_builders_use_the_direct_runtime_path() {
        use crate::engine::ecs::component::{
            ColorComponent, TransmissiveModel, resolve_transmissive_model,
        };

        let configured = crate::scripting::runtime_config::build_mittens_runtime().unwrap();
        let tree = configured
            .runtime()
            .materialize_component(
                "Renderable.cube() { Color.rgba(0.8, 0.9, 1.0, 0.7) Refraction.ior(1.45).thickness(0.08).strength(0.9).edge_fade(0.03) }",
            )
            .unwrap();

        let mut world = World::default();
        let mut emit = crate::engine::ecs::CommandQueue::new();
        let renderable = try_spawn_tree(&tree, configured.bindings(), &mut world, &mut emit, false)
            .expect("transmission components should stay on the direct path")
            .unwrap();

        let model = resolve_transmissive_model(&world, renderable).unwrap();
        let Some(TransmissiveModel::Refraction(options)) = model else {
            panic!("expected Refraction, got {model:?}");
        };
        assert_eq!(options.ior, 1.45);
        assert_eq!(options.thickness, 0.08);
        assert_eq!(options.strength, 0.9);
        assert_eq!(options.edge_fade, 0.03);
        assert!(world.children_of(renderable).iter().any(|&child| {
            world
                .get_component_by_id_as::<ColorComponent>(child)
                .is_some_and(|color| color.rgba == [0.8, 0.9, 1.0, 0.7])
        }));
    }

    #[test]
    fn runtime_vocabulary_rejects_roughness_on_sharp_refraction() {
        let configured = crate::scripting::runtime_config::build_mittens_runtime().unwrap();
        let error = configured
            .runtime()
            .materialize_component("Refraction.roughness(0.5) {}")
            .unwrap_err();
        assert!(error.to_string().contains("roughness"), "{error}");
    }
}

#[cfg(test)]
mod material_input_tests {
    use super::*;
    use crate::engine::ecs::system::material_system::MaterialSystem;
    use crate::engine::ecs::{CommandQueue, RxWorld};
    use crate::engine::graphics::{RenderAssets, VisualWorld};
    use crate::scripting::runner::RuntimeSpecSession;
    #[test]
    fn typed_material_inputs_and_builtin_definitions_share_one_runtime_path() {
        let source = r#"
import { f32, vec2, vec3, vec4 } from "types"
let schema = { gain: f32
    uv: vec2
    tint: vec3
    color: vec4 }
let custom = MaterialDefinition(MaterialBase()).fragment("assets/shaders/youtuber-led-wave.frag").inputs(schema)
let sample = Material(custom).inputs({ gain = 2.0
    uv = [0.1, 0.2]
    tint = [0.2, 0.3, 0.4]
    color = [1.0, 0.5, 0.0, 1.0] }) { name = "typed_sample" }
let anime = MaterialDefinition.anime()
let another_anime = MaterialDefinition.anime()
let shared = Material(anime).inputs({ shade_color = [0.2, 0.3, 0.4]
    shade_strength = 0.7 }) { name = "shared_anime" }
let independent = Material(another_anime) { name = "independent_anime" }
R.cube() { shared }
R.cube() { shared }
R.cube() { independent }
shared.set_input("rim_color", [0.4, 0.5, 0.6])
shared.set_input("rim_strength", 0.25)
let readback = shared.get_input("rim_color")
shared.set_input("shade_color", readback)
"#;
        let mut world = World::default();
        let mut rx = RxWorld::default();
        let mut queue = CommandQueue::new();
        let mut assets = RenderAssets::new();
        let (_session, _) = RuntimeSpecSession::start_at_path(
            source,
            "examples/typed-material-test.mms",
            &mut world,
            &mut rx,
            Some(&mut assets),
            &mut queue,
        )
        .unwrap();
        let named = |name| {
            world
                .all_components()
                .find(|&id| world.component_label(id) == Some(name))
                .unwrap()
        };
        let shared = named("shared_anime");
        let independent = named("independent_anime");
        let sample = named("typed_sample");
        let material = world
            .get_component_by_id_as::<MaterialComponent>(sample)
            .unwrap();
        let definition = world
            .get_component_by_id_as::<MaterialDefinitionComponent>(material.definition)
            .unwrap();
        assert_eq!(definition.fields.len(), 4);
        assert_eq!(
            definition
                .fields
                .iter()
                .find(|field| field.name == "tint")
                .unwrap()
                .ty,
            crate::engine::graphics::materials::MaterialFieldType::Vec3
        );
        assert_eq!(material.values["color"], [1., 0.5, 0., 1.]);
        assert_eq!(world.parents_of(shared).count(), 2);
        let mut visuals = VisualWorld::default();
        let a = MaterialSystem::ensure_source(&world, &mut visuals, shared).unwrap();
        let b = MaterialSystem::ensure_source(&world, &mut visuals, independent).unwrap();
        assert_ne!(a, b);
        let a_record = visuals.materials.instance(a).unwrap();
        let b_record = visuals.materials.instance(b).unwrap();
        assert_eq!(a_record.definition, visuals.materials.anime_definition);
        assert_eq!(a_record.definition, b_record.definition);
        let schema = &visuals
            .materials
            .definition(a_record.definition)
            .unwrap()
            .parameter_schema;
        assert_eq!(
            schema.read(&a_record.values, "shade_color").unwrap(),
            [0.4, 0.5, 0.6]
        );
        assert_eq!(
            schema.read(&a_record.values, "rim_strength").unwrap(),
            [0.25]
        );
        let expected = std::sync::Arc::<[f32]>::from(
            crate::engine::graphics::visual_world::AnimeShadingParams::default(),
        );
        assert_eq!(b_record.values, expected);
        let before = a_record.revision;
        let args = [
            meow_meow_script::Value::String("rim_color".into()),
            meow_meow_script::Value::Array(vec![meow_meow_script::Value::Number(1.0); 3]),
        ];
        material_method(&mut world, shared, "set_input", &args).unwrap();
        MaterialSystem::publish_source(&mut world, &mut visuals, shared).unwrap();
        assert_eq!(visuals.materials.source_instance(shared), Some(a));
        assert!(visuals.materials.instance(a).unwrap().revision > before);
        assert_eq!(visuals.materials.instance(b).unwrap().values, expected);
        for value in [
            meow_meow_script::Value::Number(1.0),
            meow_meow_script::Value::Array(vec![meow_meow_script::Value::Number(1.0); 2]),
            meow_meow_script::Value::Array(vec![meow_meow_script::Value::Number(f64::INFINITY); 3]),
        ] {
            assert!(
                material_method(
                    &mut world,
                    shared,
                    "set_input",
                    &[meow_meow_script::Value::String("rim_color".into()), value]
                )
                .is_err()
            );
        }
    }
}
