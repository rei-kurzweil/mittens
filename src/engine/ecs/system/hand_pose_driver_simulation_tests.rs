use super::*;
use crate::engine::ecs::component::{
    AvatarControlComponent, ComponentRef, ControllerHand, ControllerPoseKind, ProxyArm,
    TransformComponent,
};
use crate::engine::ecs::IntentSignal;

#[derive(Default)]
struct Recorder {
    events: Vec<EventSignal>,
    intents: usize,
}

impl SignalEmitter for Recorder {
    fn push_event(&mut self, _scope: ComponentId, event: EventSignal) {
        self.events.push(event);
    }
    fn push_intent(&mut self, _scope: ComponentId, _intent: IntentSignal) {
        self.intents += 1;
    }
}

struct Arm {
    world: World,
    avatars: AvatarControlSystem,
    controller: ComponentId,
    proxy: ComponentId,
}

fn at(world: &mut World, parent: Option<ComponentId>, name: &str, position: [f32; 3]) -> ComponentId {
    let id = world.add_component_boxed_named(
        name,
        Box::new(TransformComponent::new().with_position(position[0], position[1], position[2])),
    );
    if let Some(parent) = parent {
        world.add_child(parent, id).unwrap();
    }
    let mut matrix = [[0.0; 4]; 4];
    for i in 0..4 {
        matrix[i][i] = 1.0;
    }
    // Every node here is placed in world space directly (no rotation, parents at the origin
    // unless stated), so the cached world matrix is its world position.
    matrix[3] = [position[0], position[1], position[2], 1.0];
    TransformSystem::set_cached_world(world, id, matrix);
    id
}

/// A right arm whose shoulder is at (0, 1.4, 0), reach 0.6, its hand bone at
/// `hand`, its XRHand tracked (or not) with the tracked transform at
/// `source`.
fn arm(tracked: bool, hand: [f32; 3], source: [f32; 3]) -> Arm {
    let mut world = World::default();
    let avatar = world.add_component(AvatarControlComponent::new());
    let controller = world.add_component(ControllerXRComponent::new(
        true,
        ControllerHand::Right,
        ControllerPoseKind::GripAim,
    ));
    world
        .get_component_by_id_as_mut::<ControllerXRComponent>(controller)
        .unwrap()
        .pose_valid = tracked;
    world.add_child(avatar, controller).unwrap();
    let raw = at(&mut world, Some(controller), "right_tracked", source);
    let target = at(&mut world, Some(raw), "right_hand_ik", source);
    let upper_arm = at(&mut world, Some(avatar), "upper_arm", [0.0, 1.4, 0.0]);
    let hand_bone = at(&mut world, Some(avatar), "hand", hand);
    let mut component = HandProxyComponent::new(
        ControllerHand::Right,
        ComponentRef::Query("[name='right_xr_hand']".into()),
    );
    component.arm = Some(ProxyArm {
        avatar,
        controller,
        upper_arm,
        hand: hand_bone,
        reach: 0.6,
    });
    let proxy = world.add_component(component);
    world.add_child(target, proxy).unwrap();
    world
        .get_component_by_id_as_mut::<AvatarControlComponent>(avatar)
        .unwrap()
        .hand_proxy_ids = [None, Some(proxy)];
    let mut avatars = AvatarControlSystem::default();
    avatars.register(avatar);
    Arm {
        world,
        avatars,
        controller,
        proxy,
    }
}

fn tick(arm: &mut Arm, system: &mut HandPoseDriverSimulationSystem, recorder: &mut Recorder) {
    system.tick(
        &mut arm.world,
        recorder,
        &arm.avatars,
        &PointerSystem::default(),
        &GrabbableSystem::default(),
        &RayCastSystem::default(),
        &crate::engine::user_input::InputState::default(),
        1.0 / 60.0,
    );
}

fn proxy(arm: &Arm) -> HandProxyComponent {
    arm.world
        .get_component_by_id_as::<HandProxyComponent>(arm.proxy)
        .unwrap()
        .clone()
}

fn data_names(recorder: &Recorder) -> Vec<String> {
    recorder
        .events
        .iter()
        .filter_map(|event| match event {
            EventSignal::DataEvent { name, .. } => Some(name.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_tracked_hand_passes_through_and_reports_leaving_and_rejoining_its_controller() {
    // The hand bone 0.5 m from the tracked controller: out of reach.
    let mut arm = arm(true, [0.5, 1.0, 0.0], [0.0, 1.0, 0.0]);
    let mut system = HandPoseDriverSimulationSystem::default();
    let mut recorder = Recorder::default();
    tick(&mut arm, &mut system, &mut recorder);
    assert!(!proxy(&arm).simulating);
    assert_eq!(recorder.intents, 0, "pass-through never moves the target");
    assert_eq!(data_names(&recorder), ["HandProxySeparated:right_hand_ik"]);

    // Reported once, not every frame.
    tick(&mut arm, &mut system, &mut recorder);
    assert_eq!(data_names(&recorder).len(), 1);

    // The hand catches up.
    let hand = proxy(&arm).arm.unwrap().hand;
    let mut matrix = TransformSystem::transform_world(&arm.world, hand).unwrap();
    matrix[3] = [0.02, 1.0, 0.0, 1.0];
    TransformSystem::set_cached_world(&mut arm.world, hand, matrix);
    tick(&mut arm, &mut system, &mut recorder);
    assert_eq!(
        data_names(&recorder),
        ["HandProxySeparated:right_hand_ik", "HandProxyJoined:right_hand_ik"]
    );
}

#[test]
fn an_untracked_hand_with_nothing_to_reach_for_rests_at_weight_zero() {
    let mut arm = arm(false, [0.3, 1.0, 0.0], [0.3, 1.0, 0.0]);
    let mut system = HandPoseDriverSimulationSystem::default();
    let mut recorder = Recorder::default();
    tick(&mut arm, &mut system, &mut recorder);
    let state = proxy(&arm);
    assert!(state.simulating);
    assert_eq!(state.weight, 0.0);
    assert_eq!(recorder.intents, 0, "at rest the target isn't moved");

    // Tracking returns: the target goes back on the controller.
    arm.world
        .get_component_by_id_as_mut::<ControllerXRComponent>(arm.controller)
        .unwrap()
        .pose_valid = true;
    tick(&mut arm, &mut system, &mut recorder);
    assert!(!proxy(&arm).simulating);
    assert_eq!(recorder.intents, 1, "one reset to the tracked transform");
}

#[test]
fn a_reach_pose_points_minus_z_along_the_direction_under_any_parent() {
    let mut world = World::default();
    // A parent turned a quarter about +Y and moved.
    let parent = world.add_component(TransformComponent::new());
    let quarter = crate::utils::math::quat_from_axis_angle([0.0, 1.0, 0.0], std::f32::consts::FRAC_PI_2);
    let parent_world = TransformTrs::new([1.0, 2.0, 3.0], quarter, [1.0; 3]).to_matrix().unwrap();
    TransformSystem::set_cached_world(&mut world, parent, parent_world);
    let position = [1.5, 1.2, 2.0];
    let direction = vec3_normalize([1.0, 0.0, -1.0]);
    let local = local_pose(&world, parent, position, direction).unwrap();
    let world_pose = mat4_mul(parent_world, local.to_matrix().unwrap());
    for i in 0..3 {
        assert!((world_pose[3][i] - position[i]).abs() < 1e-4);
        // The pose's -Z axis is the direction.
        assert!((-world_pose[2][i] - direction[i]).abs() < 1e-4);
    }
    // Its +Y leans to world up.
    assert!(world_pose[1][1] > 0.99);
}

#[test]
fn an_easing_hand_blends_onto_its_source_and_back_to_rest() {
    let mut arm = arm(false, [0.3, 1.0, 0.0], [0.3, 1.0, 0.0]);
    let easing = proxy(&arm).with_ease_tracking(true);
    *arm.world
        .get_component_by_id_as_mut::<HandProxyComponent>(arm.proxy)
        .unwrap() = easing;
    let mut system = HandPoseDriverSimulationSystem::default();
    let mut recorder = Recorder::default();
    let set_valid = |arm: &mut Arm, valid: bool| {
        arm.world
            .get_component_by_id_as_mut::<ControllerXRComponent>(arm.controller)
            .unwrap()
            .pose_valid = valid;
    };
    tick(&mut arm, &mut system, &mut recorder);
    assert_eq!(proxy(&arm).arm_weight(), Some(0.0));

    set_valid(&mut arm, true);
    tick(&mut arm, &mut system, &mut recorder);
    let first = proxy(&arm).arm_weight().unwrap();
    assert!(first > 0.0 && first < 0.5, "{first}");
    for _ in 0..90 {
        tick(&mut arm, &mut system, &mut recorder);
    }
    assert_eq!(proxy(&arm).arm_weight(), Some(1.0));

    set_valid(&mut arm, false);
    tick(&mut arm, &mut system, &mut recorder);
    let first = proxy(&arm).arm_weight().unwrap();
    assert!(first > 0.5 && first < 1.0, "{first}");
    for _ in 0..90 {
        tick(&mut arm, &mut system, &mut recorder);
    }
    assert_eq!(proxy(&arm).arm_weight(), Some(0.0));
}
