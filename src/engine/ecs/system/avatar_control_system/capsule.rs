//! Avatar collision capsule: routing, contact validity, init, readiness, diagnostics.
use crate::engine::ecs::system::TransformSystem;
use super::*;

pub(super) fn refresh_capsule_routing(avc_id: ComponentId, world: &mut World) {
    let Some(avatar) = world.get_component_by_id_as::<AvatarControlComponent>(avc_id) else {
        return;
    };
    let Some(collidable) = avatar.capsule_collidable_id else {
        return;
    };
    if avatar.capsule_routing_revision == world.query_revision()
        && avatar.capsule_route_ref == avatar.movement_target
        && avatar.capsule_route_response == Some(avatar.collision_response)
    {
        return;
    }
    let response = avatar.collision_response;
    let previous_response = avatar.capsule_route_response;
    let sample = avatar.capsule_sample_id;
    let previous_source = avatar.capsule_vertical_source;
    let previous_target = world
        .get_component_by_id_as::<CollidableComponent>(collidable)
        .and_then(|component| component.movement_target_id);
    let target = cached_avc_movement_target(world, avatar)
        .or_else(|| automatic_avc_movement_target(world, avc_id));
    let source = capsule_height_source(world, avc_id, response, target);
    let source = source.filter(|source| {
        response == CollisionResponse::ReadOnly
            || target.is_some_and(|target| ancestor_or_self(world, target, *source))
    });
    let authored_target = avatar.movement_target.clone();
    if let Some(sample) = sample {
        let reference = source
            .and_then(|source| world.get_component_record(source))
            .map(|node| super::super::super::component::ComponentRef::Guid(node.guid));
        // Mutable borrows bump the operator revision and mark the collider
        // changed for the contact index, so write only on a difference.
        let stale = world
            .get_component_by_id_as::<TransformOperatorComponent>(sample)
            .and_then(|operator| operator.sample_translation_settings())
            .is_some_and(|settings| settings.source != reference);
        if stale
            && let Some(settings) = world
                .get_component_by_id_as_mut::<TransformOperatorComponent>(sample)
                .and_then(|operator| operator.sample_translation_settings_mut())
        {
            settings.source = reference;
        }
    }
    let stale = world
        .get_component_by_id_as::<CollidableComponent>(collidable)
        .is_some_and(|c| (c.movement_target_id, c.movement_target_required, c.response) != (target, true, response));
    if stale && let Some(component) = world.get_component_by_id_as_mut::<CollidableComponent>(collidable) {
        component.movement_target_id = target;
        component.movement_target_required = true;
        component.response = response;
    }
    let revision = world.query_revision();
    if let Some(avatar) = world.get_component_by_id_as_mut::<AvatarControlComponent>(avc_id) {
        avatar.capsule_vertical_source = source;
        avatar.capsule_routing_revision = revision;
        avatar.capsule_route_ref = authored_target;
        avatar.capsule_route_target = target;
        avatar.capsule_route_response = Some(response);
        avatar.capsule_reset_contact_history |= previous_source != source
            || previous_target != target
            || previous_response != Some(response);
    }
    super::detail_collision::sync_detail_spheres(avc_id, world, None, false);
}

/// Where the capsule takes its height from (its sample's source): the XR
/// locomotion root, which stays at floor level while the head moves. A
/// read-only avatar without one (another player's copy, a scripted NPC)
/// follows its movement target, the replicated root at the feet. Without
/// that its capsule followed the body down when crouching, the floor search
/// under the capsule found nothing and the legs stopped solving, through
/// the floor (docs/task/body-solver-horizontal-mode.md).
fn capsule_height_source(
    world: &World,
    avc_id: ComponentId,
    response: CollisionResponse,
    movement_target: Option<ComponentId>,
) -> Option<ComponentId> {
    match owning_input_xr(world, avc_id) {
        Some(input) => xr_locomotion_target_transform(world, input),
        None => movement_target.filter(|_| response == CollisionResponse::ReadOnly),
    }
}

pub(super) fn capsule_contact_valid(
    world: &World,
    avatar: &AvatarControlComponent,
    operators: &super::super::TransformOperatorSystem,
) -> bool {
    if !avatar.collision_enabled
        || (avatar.collision_response == CollisionResponse::Slide
            && avatar.capsule_route_response != Some(CollisionResponse::Slide))
        || avatar.model_root_id.is_none_or(|id| {
            world
                .get_component_by_id_as::<TransformComponent>(id)
                .is_none()
        })
    {
        return false;
    }
    if avatar.humanoid_map_gltf.is_some_and(|id| {
        world
            .get_component_by_id_as::<GLTFComponent>(id)
            .is_none_or(|gltf| !gltf.spawned)
    }) {
        return false;
    }
    let Some(sample) = avatar.capsule_sample_id else {
        return true;
    }; // Preserve desktop routing.
    let Some(source) = avatar.capsule_vertical_source else {
        return false;
    };
    let Some(settings) = world
        .get_component_by_id_as::<TransformOperatorComponent>(sample)
        .and_then(|operator| operator.sample_translation_settings())
    else {
        return false;
    };
    let expected = world
        .get_component_record(source)
        .map(|node| super::super::super::component::ComponentRef::Guid(node.guid));
    if settings.source != expected
        || settings.axes != super::super::super::component::transform_operator::TranslationAxes::Y
    {
        return false;
    }
    world
        .get_component_by_id_as::<TransformComponent>(source)
        .is_some()
        && avatar
            .model_root_id
            .and_then(|id| uniform_world_scale(world, id))
            .is_some_and(|scale| (scale - avatar.capsule_world_scale).abs() <= scale * 1e-4)
        && operators.translation_sample_status(world, sample)
            == super::super::transform_operator::TranslationSampleStatus::Ready
}

/// The rest pose's lower sole and its neck (heights in the model root's
/// space), for an avatar with calibrated soles.
fn rest_landmarks(
    world: &World,
    model_root: ComponentId,
    avatar: &AvatarControlComponent,
    rig: &HumanoidBoneMapReport,
) -> Option<(f32, f32)> {
    let offsets = avatar.crouch_sole_offsets?;
    let height = |slot, [x, y, z]: [f32; 3]| {
        let bone = rest_model_relative_to(world, model_root, map_target(rig, slot)?)?;
        Some(mat4_mul_vec4(bone, [x, y, z, 1.0])[1]).filter(|y| y.is_finite())
    };
    let sole = height(HumanoidSlot::LeftFoot, offsets[0])?
        .min(height(HumanoidSlot::RightFoot, offsets[1])?);
    Some((sole, height(HumanoidSlot::Neck, [0.0; 3])?)).filter(|(sole, neck)| neck > sole)
}

/// Mesh bounds further than this from the soles aren't where the feet are.
const SOLE_TOLERANCE: f32 = 0.05;

/// Mesh bounds can miss the body: a skinned mesh's are its raw vertices',
/// before its joints place them, and hair or a skirt can hang below the
/// feet. The capsule rests on the floor, so a bottom below the soles holds
/// the whole avatar up in the air (Miku on desktop). The calibrated soles
/// win when the two disagree; the top at least clears the neck.
fn fit_bounds_to_rig(
    mut bounds: crate::engine::graphics::bounds::Aabb,
    sole: f32,
    neck: f32,
) -> crate::engine::graphics::bounds::Aabb {
    let measured = [bounds.min[1], bounds.max[1]];
    if (bounds.min[1] - sole).abs() > SOLE_TOLERANCE {
        bounds.min[1] = sole;
    }
    if bounds.max[1] < neck {
        // A head is about a fifth of the height below it.
        bounds.max[1] = neck + (neck - sole) * 0.2;
    }
    if measured != [bounds.min[1], bounds.max[1]] {
        eprintln!(
            "[AVC][capsule][fitted] mesh bounds y {measured:?} -> {:?} (soles {sole:.4}, neck {neck:.4})",
            [bounds.min[1], bounds.max[1]]
        );
    }
    bounds
}

pub(super) fn try_init_or_route_capsule(
    avc_id: ComponentId,
    world: &mut World,
    render_assets: &RenderAssets,
    rig: Option<&HumanoidBoneMapReport>,
    emit: &mut dyn SignalEmitter,
) {
    let Some(avatar) = world.get_component_by_id_as::<AvatarControlComponent>(avc_id) else {
        return;
    };
    if !avatar.collision_enabled {
        return;
    }
    if avatar.capsule_collidable_id.is_some_and(|id| {
        world
            .get_component_by_id_as::<CollidableComponent>(id)
            .is_some()
    }) {
        refresh_capsule_routing(avc_id, world);
        return;
    }
    let avc = avatar.clone();
    let model_root_id = avc.model_root_id.or_else(|| {
        world.children_of(avc_id).iter().copied().find(|child| {
            world
                .get_component_by_id_as::<TransformComponent>(*child)
                .is_some()
        })
    });
    let Some(model_root_id) = model_root_id else {
        return;
    };
    let movement_target = automatic_avc_movement_target(world, avc_id);
    let xr = owning_input_xr(world, avc_id);
    let vertical_source =
        capsule_height_source(world, avc_id, avc.collision_response, movement_target);
    if xr.is_some()
        && vertical_source.is_none_or(|source| {
            avc.collision_response == CollisionResponse::Slide
                && movement_target.is_none_or(|target| !ancestor_or_self(world, target, source))
        })
    {
        return;
    }
    // Bounds are measured in the model root's space; a scaled rig (a tiny
    // player) scales its capsule with it. Desktop keeps the unscaled capsule
    // under a non-uniform scale, as before.
    let world_scale = match (xr.is_some(), uniform_world_scale(world, model_root_id)) {
        (_, Some(scale)) => scale,
        (true, None) => return,
        (false, None) => 1.0,
    };

    let measured_bounds = BoundsSystem::measure_renderable_subtree_bounds_pruned(
        world,
        render_assets,
        model_root_id,
        |node| Some(node) == avc.body_mount,
    );
    let measured_inference = match measured_bounds {
        RenderableBoundsMeasure::Measured(bounds) => {
            let bounds = match rig.and_then(|rig| rest_landmarks(world, model_root_id, &avc, rig)) {
                Some((sole, neck)) => fit_bounds_to_rig(bounds, sole, neck),
                None => bounds,
            };
            infer_upright_capsule(&bounds, avc.capsule_radius).map(|inferred| (bounds, inferred))
        }
        RenderableBoundsMeasure::Unmeasurable => None,
    };
    let (bounds_source, inference_bounds, inferred) =
        if let Some((bounds, inferred)) = measured_inference {
            ("aggregate_render_bounds", bounds, inferred)
        } else {
            let Some(height) = spawned_gltf_exists(world, model_root_id)
                .then(|| {
                    if xr.is_some() {
                        avc.avatar_height.or_else(|| {
                            (avc.model_root_local_y < 0.0).then_some(-avc.model_root_local_y)
                        })
                    } else {
                        fallback_avatar_height(world, avc_id, model_root_id, &avc)
                    }
                })
                .flatten()
            else {
                return;
            };
            let bounds = crate::engine::graphics::bounds::Aabb {
                min: [0.0, 0.0, 0.0],
                max: [0.0, height.max(0.0), 0.0],
            };
            let Some(inferred) = infer_upright_capsule(&bounds, avc.capsule_radius) else {
                return;
            };
            ("fallback_avatar_height", bounds, inferred)
        };
    // STAGE's floor-relative origin is the pre-tracking frame's Y. Geometry
    // supplies a stable rest-pose offset; never calibrate from live head Y.
    let inferred = if world_scale != 1.0 {
        let scaled = crate::engine::graphics::bounds::Aabb {
            min: inference_bounds.min.map(|value| value * world_scale),
            max: inference_bounds.max.map(|value| value * world_scale),
        };
        let Some(inferred) = infer_upright_capsule(&scaled, avc.capsule_radius) else {
            return;
        };
        inferred
    } else {
        inferred
    };
    let (radius, half_segment) = match inferred.shape {
        CollisionShape::CapsuleY {
            radius,
            half_segment,
        } => (radius, half_segment),
        _ => unreachable!("upright capsule inference returned a non-capsule shape"),
    };
    let half_height = radius + half_segment;
    eprintln!(
        "[AVC][capsule][inferred] avc={avc_id:?} model_root={model_root_id:?} source={bounds_source} bounds_min={:?} bounds_max={:?} center_y={:.6} radius={radius:.6} half_segment={half_segment:.6} local_bottom={:.6} local_top={:.6} movement_target={movement_target:?}",
        inference_bounds.min,
        inference_bounds.max,
        inferred.center_y,
        inferred.center_y - half_height,
        inferred.center_y + half_height,
    );

    use crate::engine::ecs::component::transform_operator::TransformChannel;
    let fork = world.add_component(
        TransformOperatorComponent::fork_trs()
            .with_drop(TransformChannel::Rotation)
            .with_drop(TransformChannel::Scale),
    );
    let capsule_t =
        world.add_component(TransformComponent::new().with_position(0.0, inferred.center_y, 0.0));
    let serialize = world.add_component(SerializeComponent::off());
    let zone = world.add_component(ZoneComponent::new(inferred.shape));
    let mut collider = CollidableComponent::slide().with_runtime_movement_target(movement_target);
    collider.response = avc.collision_response;
    collider.query_owner = Some(avc_id);
    // The generic unresolved-source fallback preserves tracked Y. Never let
    // an XR proxy use it for contact while its sample is still pending.
    collider.enabled = xr.is_none();
    let collidable = world.add_component(collider);

    let _ = world.set_parent(fork, Some(model_root_id));
    let sample = vertical_source.map(|source| {
        let guid = world.get_component_record(source).unwrap().guid;
        let sample = world.add_component(
            TransformOperatorComponent::sample_translation(
                super::super::super::component::ComponentRef::Guid(guid),
            )
            .with_axes(super::super::super::component::transform_operator::TranslationAxes::Y),
        );
        let _ = world.set_parent(sample, Some(fork));
        emit.push_intent_now(
            sample,
            IntentValue::UpdateTransformWorld {
                component_id: sample,
            },
        );
        sample
    });
    let _ = world.set_parent(capsule_t, Some(sample.unwrap_or(fork)));
    // Omit the entire generated XR branch from scene saves, including its
    // source reference. Desktop keeps the previous serialization boundary.
    let _ = world.set_parent(serialize, Some(if xr.is_some() { fork } else { capsule_t }));
    let _ = world.set_parent(zone, Some(capsule_t));
    let _ = world.set_parent(collidable, Some(zone));

    if let Some(avc) = world.get_component_by_id_as_mut::<AvatarControlComponent>(avc_id) {
        avc.model_root_id = Some(model_root_id);
        avc.capsule_transform_id = Some(capsule_t);
        avc.capsule_collidable_id = Some(collidable);
        avc.capsule_sample_id = sample;
        avc.capsule_vertical_source = vertical_source;
        avc.capsule_world_scale = world_scale;
        avc.capsule_standing = Some((inferred.shape, inferred.center_y));
        avc.capsule_crawling = false;
    }
    refresh_capsule_routing(avc_id, world);
    // Untracked rigs do not emit head/body splice transforms. Publish the new
    // proxy's world frame explicitly before contact can consume it; otherwise
    // its identity cache would push a correctly placed NPC up from the floor.
    emit.push_intent_now(
        model_root_id,
        IntentValue::UpdateTransformWorld {
            component_id: model_root_id,
        },
    );
}

pub(super) fn publish_capsule_readiness(
    avc_id: ComponentId,
    world: &mut World,
    emit: &mut dyn SignalEmitter,
    operators: &super::super::TransformOperatorSystem,
) {
    let Some(avatar) = world.get_component_by_id_as::<AvatarControlComponent>(avc_id) else {
        return;
    };
    let previously_ready = avatar.capsule_ready;
    let usable_zone = (|| {
        if !capsule_contact_valid(world, avatar, operators) {
            return None;
        }
        let collidable_id = avatar.capsule_collidable_id?;
        let collidable = world.get_component_by_id_as::<CollidableComponent>(collidable_id)?;
        if !collidable.enabled {
            return None;
        }
        if avatar.capsule_routing_revision != world.query_revision()
            || avatar.capsule_route_ref != avatar.movement_target
        {
            return None;
        }
        if avatar.collision_response == CollisionResponse::Slide {
            let target = collidable.movement_target_id?;
            if super::super::static_contact_system::movement_target(
                world,
                collidable_id,
                world.parent_of(collidable_id)?,
            ) != Some(target)
            {
                return None;
            }
        }
        let zone_id = world.parent_of(collidable_id)?;
        let zone = world.get_component_by_id_as::<ZoneComponent>(zone_id)?;
        if !zone.enabled {
            return None;
        }
        let frame = super::super::zone_query::resolve_zone_frame(world, zone_id, zone).ok()?;
        let model = super::super::TransformSystem::world_model(world, frame)?;
        super::super::collision_geometry::axis_aligned_world_shape(zone.shape, model)?;
        Some(zone_id)
    })();
    world
        .get_component_by_id_as_mut::<AvatarControlComponent>(avc_id)
        .unwrap()
        .capsule_ready = usable_zone.is_some();
    if !previously_ready {
        if let Some(zone) = usable_zone {
            emit.push_event(
                avc_id,
                crate::engine::ecs::EventSignal::DataEvent {
                    name: "CapsuleReady".into(),
                    payload: Some(zone),
                },
            );
        }
    }
}

/// The crawling collider's radius, as a share of the standing capsule's.
const CRAWL_RADIUS_FRACTION: f32 = 0.75;

/// The capsule transform's local height for the collider it has now: the
/// standing capsule's centre, or the crawling sphere's on the same base.
pub(crate) fn posture_collider_height(avatar: &AvatarControlComponent) -> Option<f32> {
    let (standing, center_y) = avatar.capsule_standing?;
    let CollisionShape::CapsuleY {
        radius,
        half_segment,
    } = standing
    else {
        return None;
    };
    Some(if avatar.capsule_crawling {
        center_y - radius - half_segment + radius * CRAWL_RADIUS_FRACTION
    } else {
        center_y
    })
}

/// Crawling and hands-and-knees (horizontal posture) collide as a low,
/// narrow sphere resting where the standing capsule's base was, instead of
/// the full-height capsule, so the avatar fits under what a kneeling body
/// would. The torso detail spheres, which follow the pitched hips and chest,
/// give it length along the body. Standing back up restores the capsule;
/// it doesn't yet check for headroom first.
pub(crate) fn set_crawling_collider(world: &mut World, avc_id: ComponentId, crawling: bool) {
    let Some(avc) = world.get_component_by_id_as::<AvatarControlComponent>(avc_id) else {
        return;
    };
    if avc.capsule_crawling == crawling {
        return;
    }
    let (Some((standing, center_y)), Some(capsule_transform)) =
        (avc.capsule_standing, avc.capsule_transform_id)
    else {
        return;
    };
    let CollisionShape::CapsuleY {
        radius,
        half_segment,
    } = standing
    else {
        return;
    };
    let Some(zone) = world
        .children_of(capsule_transform)
        .iter()
        .copied()
        .find(|id| world.get_component_by_id_as::<ZoneComponent>(*id).is_some())
    else {
        return;
    };
    let crawl_radius = radius * CRAWL_RADIUS_FRACTION;
    let bottom = center_y - radius - half_segment;
    let (shape, y) = if crawling {
        (CollisionShape::Sphere { radius: crawl_radius }, bottom + crawl_radius)
    } else {
        (standing, center_y)
    };
    if let Some(zone) = world.get_component_by_id_as_mut::<ZoneComponent>(zone) {
        zone.shape = shape;
    }
    if let Some(t) = world.get_component_by_id_as_mut::<TransformComponent>(capsule_transform) {
        // The capsule's parent fork drops rotation and scale, so its world
        // matrix is a translation: move the cached one with the local offset
        // until the next propagation recomputes it.
        let delta = y - t.transform.translation[1];
        t.transform.translation[1] = y;
        t.transform.recompute_model();
        if let Some(mut cached) = TransformSystem::transform_world(world, capsule_transform) {
            cached[3][1] += delta;
            TransformSystem::set_cached_world(world, capsule_transform, cached);
        }
    }
    if let Some(avc) = world.get_component_by_id_as_mut::<AvatarControlComponent>(avc_id) {
        avc.capsule_crawling = crawling;
        // The shape changed under the same zone; forget its old contacts.
        avc.capsule_reset_contact_history = true;
    }
}

pub(super) fn log_settled_capsule_diagnostics(avc_id: ComponentId, world: &World) {
    let Some(avc) = world.get_component_by_id_as::<AvatarControlComponent>(avc_id) else {
        return;
    };
    let Some(capsule_transform) = avc.capsule_transform_id else {
        return;
    };
    let Some(zone) = world
        .children_of(capsule_transform)
        .iter()
        .copied()
        .find(|id| world.get_component_by_id_as::<ZoneComponent>(*id).is_some())
    else {
        return;
    };
    let Some(shape) = world
        .get_component_by_id_as::<ZoneComponent>(zone)
        .map(|zone| zone.shape)
    else {
        return;
    };
    let CollisionShape::CapsuleY {
        radius,
        half_segment,
    } = shape
    else {
        return;
    };
    let local_center_y = world
        .get_component_by_id_as::<TransformComponent>(capsule_transform)
        .map(|transform| transform.transform.translation[1]);
    let world_center =
        crate::engine::ecs::system::TransformSystem::world_position(world, capsule_transform);
    let world_extents = world_center.map(|center| {
        let half_height = radius + half_segment;
        (center[1] - half_height, center[1] + half_height)
    });
    eprintln!(
        "[AVC][capsule][settled] avc={avc_id:?} capsule_transform={capsule_transform:?} zone={zone:?} local_center_y={local_center_y:?} world_center={world_center:?} radius={radius:.6} half_segment={half_segment:.6} world_bottom_top={world_extents:?}"
    );
}

/// The previously resolved movement target, while the authored reference is
/// unchanged and the target is still a Transform that matches it. The query
/// revision moves on any add, reparent, rename or removal anywhere (every
/// rocket and effect in a battle), and a world-root selector search scans the
/// whole world, so each avatar would repeat it several times a frame.
fn cached_avc_movement_target(world: &World, avatar: &AvatarControlComponent) -> Option<ComponentId> {
    let target = avatar.capsule_route_target?;
    let authored = avatar.movement_target.as_ref()?;
    if avatar.capsule_route_ref.as_ref() != Some(authored)
        || world.get_component_by_id_as::<TransformComponent>(target).is_none()
    {
        return None;
    }
    let still_matches = match authored {
        crate::engine::ecs::component::ComponentRef::Guid(guid) => world.get_component_record(target).is_some_and(|node| node.guid == *guid),
        crate::engine::ecs::component::ComponentRef::Query(query) => {
            let selector = crate::engine::ecs::component::parse_scoped_query(query).selector.trim();
            !selector.is_empty()
                && !selector.starts_with('>')
                && world.component_matches_selector(target, selector)
        }
    };
    still_matches.then_some(target)
}

pub(super) fn automatic_avc_movement_target(
    world: &World,
    avc_id: ComponentId,
) -> Option<ComponentId> {
    if let Some(source) = world
        .get_component_by_id_as::<AvatarControlComponent>(avc_id)
        .and_then(|avc| avc.movement_target.as_ref())
    {
        return resolve_component_ref(world, source, Some(avc_id), QueryRootMode::WorldRoot)
            .filter(|id| {
                world
                    .get_component_by_id_as::<TransformComponent>(*id)
                    .is_some()
            });
    }

    let mut current = Some(avc_id);
    while let Some(id) = current {
        if world
            .get_component_by_id_as::<InputXRComponent>(id)
            .is_some()
        {
            return xr_locomotion_target_transform(world, id);
        }
        current = world.parent_of(id);
    }
    world.parent_of(avc_id).filter(|id| {
        world
            .get_component_by_id_as::<TransformComponent>(*id)
            .is_some()
    })
}

pub(super) fn spawned_gltf_exists(world: &World, root: ComponentId) -> bool {
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        if world
            .get_component_by_id_as::<GLTFComponent>(id)
            .is_some_and(|gltf| gltf.spawned)
        {
            return true;
        }
        stack.extend(world.children_of(id).iter().copied());
    }
    false
}

pub(super) fn fallback_avatar_height(
    world: &World,
    _avc_id: ComponentId,
    model_root_id: ComponentId,
    avc: &AvatarControlComponent,
) -> Option<f32> {
    if let Some(height) = avc.avatar_height {
        return Some(height.max(0.0));
    }
    let bone = avc.splice_camera_bone.or(avc.displaced_head)?;
    let root_y = TransformSystem::transform_world(world, model_root_id)?[3][1];
    let bone_y = TransformSystem::transform_world(world, bone)?[3][1];
    // World distance back to model-root units; the caller applies the scale.
    let scale = uniform_world_scale(world, model_root_id).unwrap_or(1.0);
    Some((bone_y - root_y).abs() / scale)
}

pub(super) fn ancestor_input_xr_is_ready(world: &World, start: ComponentId) -> bool {
    let mut current = Some(start);
    while let Some(component) = current {
        if let Some(input) = world
            .get_component_by_id_as::<crate::engine::ecs::component::InputXRComponent>(component)
        {
            return input.pose_valid;
        }
        current = world.parent_of(component);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::fit_bounds_to_rig;
    use crate::engine::graphics::bounds::Aabb;

    #[test]
    fn a_capsule_ends_at_the_soles_when_the_mesh_bounds_miss_them() {
        let aabb = |low: f32, high: f32| Aabb {
            min: [-0.3, low, -0.2],
            max: [0.3, high, 0.2],
        };
        let fitted = |low, high| {
            let bounds = fit_bounds_to_rig(aabb(low, high), 0.01, 1.3);
            [bounds.min[1], bounds.max[1]]
        };
        assert_eq!(fitted(0.029, 1.86), [0.029, 1.86], "close enough: as measured");
        assert_eq!(fitted(-0.25, 1.7), [0.01, 1.7], "hair below the feet");
        let [low, high] = fitted(-0.29, 0.29);
        assert_eq!(low, 0.01);
        assert!((high - 1.558).abs() < 1e-4, "taller than the neck: {high}");
    }
}
