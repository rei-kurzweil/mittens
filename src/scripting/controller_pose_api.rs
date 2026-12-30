//! Copied controller poses for MMS, using the same TRS table as Transform.world_trs.
use super::runtime_config::{MittensBinding, component_signature, host_method};
use crate::engine::ecs::component::{ControllerXRComponent, HandProxyComponent, TransformComponent};
use crate::engine::ecs::{ComponentId, World};
use crate::engine::transform::TransformTrs;
use crate::utils::math::mat4_mul;
use meow_meow_script as mms;

pub(super) fn configure(component: &mut mms::ComponentBuilder<'_, MittensBinding>) {
    component.constructor(
        mms::POSITIONAL_COMPONENT_CONSTRUCTOR,
        component_signature([
            mms::ValueType::Bool,
            mms::ValueType::String,
            mms::ValueType::String,
        ]),
    );
    component.builder_call("laser", component_signature([]));
    component.builder_call("external", component_signature([mms::ValueType::Bool]));
    component.builder_call("external_pose", component_signature([mms::ValueType::String]));
    component.builder_call("emote_wheel", component_signature([mms::ValueType::Bool]));
    host_method(
        component,
        "XRHand",
        "pose_valid",
        mms::ValueSignature::new(vec![], mms::ValueType::Bool),
    );
    host_method(
        component,
        "XRHand",
        "set_pose_valid",
        mms::ValueSignature::new(vec![mms::ValueType::Bool], mms::ValueType::Null),
    );
    host_method(
        component,
        "XRHand",
        "get_grip_pose",
        mms::ValueSignature::new(vec![], mms::ValueType::Any),
    );
}

pub(super) fn configure_hand_proxy(component: &mut mms::ComponentBuilder<'_, MittensBinding>) {
    component.builder_call("ease_tracking", component_signature([mms::ValueType::Bool]));
    host_method(
        component,
        "HandProxy",
        "simulated_pose",
        mms::ValueSignature::new(vec![], mms::ValueType::Any),
    );
}

/// `HandProxy.simulated_pose()`: where an untracked hand is reaching or
/// holding, as the pose its tracked transform would have to have (local to
/// that transform's parent, as its own `trs()` is); null when the hand is
/// tracked or at rest.
pub(super) fn simulated_pose(world: &World, id: ComponentId) -> Result<mms::Value, String> {
    let proxy = world
        .get_component_by_id_as::<HandProxyComponent>(id)
        .ok_or("receiver is not HandProxy")?;
    if !(proxy.simulating && proxy.reaching) {
        return Ok(mms::Value::Null);
    }
    // The target rides the tracked transform (AVC places it there).
    let local = |id: ComponentId| {
        let transform = &world.get_component_by_id_as::<TransformComponent>(id)?.transform;
        TransformTrs::new(transform.translation, transform.rotation, transform.scale)
            .to_matrix()
            .ok()
    };
    let target = world.parent_of(id);
    let (Some(target), Some(tracked)) = (
        target.and_then(local),
        target.and_then(|target| world.parent_of(target)).and_then(local),
    ) else {
        return Ok(mms::Value::Null);
    };
    let pose = TransformTrs::from_matrix(mat4_mul(tracked, target))
        .map_err(|error| format!("{error:?}"))?;
    Ok(pose_table(&pose))
}

pub(super) fn get_grip_pose(world: &World, id: ComponentId) -> Result<mms::Value, String> {
    let controller = world
        .get_component_by_id_as::<ControllerXRComponent>(id)
        .ok_or("receiver is not XRHand")?;
    let Some(pose) = controller.get_grip_pose(world) else {
        return Ok(mms::Value::Null);
    };
    Ok(pose_table(&pose))
}

fn pose_table(pose: &TransformTrs) -> mms::Value {
    let vector =
        |v: &[f32]| mms::Value::Array(v.iter().map(|v| mms::Value::Number(*v as f64)).collect());
    mms::Value::Map(std::collections::HashMap::from([
        ("translation".into(), vector(&pose.translation)),
        (
            "rotation_quat_xyzw".into(),
            vector(&pose.rotation_quat_xyzw),
        ),
        ("scale".into(), vector(&pose.scale)),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ecs::component::{ComponentRef, ControllerHand};

    #[test]
    fn a_reaching_simulated_hand_is_read_as_its_tracked_transforms_pose() {
        let mut world = World::default();
        // The tracked transform turned a quarter about +Y, the target 1 m
        // ahead of it (-Z).
        let quarter = crate::utils::math::quat_from_axis_angle(
            [0.0, 1.0, 0.0],
            std::f32::consts::FRAC_PI_2,
        );
        let tracked = world.add_component(
            TransformComponent::new()
                .with_position(0.35, 1.0, 0.0)
                .with_rotation_quat(quarter),
        );
        let target = world.add_component(TransformComponent::new().with_position(0.0, 0.0, -1.0));
        world.add_child(tracked, target).unwrap();
        let mut proxy = HandProxyComponent::new(
            ControllerHand::Right,
            ComponentRef::Query("[name='right_xr_hand']".into()),
        );
        proxy.simulating = true;
        let id = world.add_component(proxy);
        world.add_child(target, id).unwrap();
        assert!(
            matches!(simulated_pose(&world, id).unwrap(), mms::Value::Null),
            "at rest"
        );

        world
            .get_component_by_id_as_mut::<HandProxyComponent>(id)
            .unwrap()
            .reaching = true;
        let mms::Value::Map(pose) = simulated_pose(&world, id).unwrap() else {
            panic!("no pose while reaching");
        };
        let mms::Value::Array(translation) = &pose["translation"] else {
            panic!("no translation");
        };
        for (value, expected) in translation.iter().zip([-0.65, 1.0, 0.0]) {
            let mms::Value::Number(value) = value else {
                panic!("not a number");
            };
            assert!((value - expected).abs() < 1e-4, "{translation:?}");
        }
    }
}
