use super::*;
use crate::engine::ecs::component::{GravityComponent, GravityMode, VelocityComponent};
use crate::engine::ecs::system::{
    CameraSystem, LightSystem, TransformOperatorSystem, VelocitySystem,
};
use crate::engine::ecs::{CommandQueue, RxWorld};
fn attach<T: crate::engine::ecs::component::Component>(
    w: &mut World,
    parent: ComponentId,
    value: T,
) -> ComponentId {
    let id = w.add_component(value);
    w.add_child(parent, id).unwrap();
    id
}
struct Fixture {
    world: World,
    visuals: VisualWorld,
    system: InputXRGamepadSystem,
    velocity: ComponentId,
    target: ComponentId,
    input: ComponentId,
    xr: XrGamepadState,
}
impl Fixture {
    fn new(enable: bool) -> Self {
        let mut world = World::default();
        let gravity = world.add_component(GravityComponent::new());
        let velocity = attach(&mut world, gravity, VelocityComponent::new());
        let target = attach(&mut world, velocity, TransformComponent::new());
        let input_xr = attach(&mut world, target, InputXRComponent::on());
        let input = attach(
            &mut world,
            input_xr,
            InputXRGamepadComponent::new()
                .speed(1.4)
                .enable_flying(enable),
        );
        let mut system = InputXRGamepadSystem::default();
        system.register_input_xr_gamepad(input);
        let mut f = Self {
            world,
            visuals: VisualWorld::default(),
            system,
            velocity,
            target,
            input,
            xr: XrGamepadState {
                active: true,
                ..Default::default()
            },
        };
        f.propagate();
        f
    }
    fn propagate(&mut self) {
        TransformSystem::new().transform_changed(
            &mut self.world,
            &mut self.visuals,
            self.target,
            &mut TransformOperatorSystem::new(),
            &mut CameraSystem::new(),
            &mut LightSystem::new(),
        );
    }
    fn tick(&mut self, dt: f32, down: bool) {
        self.tick_with_preference(dt, down, XrStickMode::default());
    }
    fn tick_with_preference(&mut self, dt: f32, down: bool, mode: XrStickMode) {
        self.xr.hands[1].button_b = Some((down, if down { 1. } else { 0. }));
        self.system.tick_with_state(
            &mut self.world,
            &mut self.visuals,
            self.xr,
            mode,
            None,
            &mut CommandQueue::new(),
            dt,
        );
        self.propagate();
    }
    fn double_tap(&mut self) {
        self.tick(0.01, true);
        self.tick(0.05, false);
        self.tick(0.05, true);
        self.tick(0.01, false);
    }
    fn flying(&self) -> bool {
        self.world
            .get_component_by_id_as::<InputXRGamepadComponent>(self.input)
            .unwrap()
            .flying
    }
    fn position(&self) -> [f32; 3] {
        self.world
            .get_component_by_id_as::<TransformComponent>(self.target)
            .unwrap()
            .transform
            .translation
    }
}
#[test]
fn flight_double_tap_is_opt_in_edge_triggered_and_has_a_strict_window() {
    let mut f = Fixture::new(false);
    f.double_tap();
    assert!(!f.flying());
    f.world
        .get_component_by_id_as_mut::<InputXRGamepadComponent>(f.input)
        .unwrap()
        .enable_flying = true;
    f.tick(0.5, false);
    f.tick(0.01, true);
    f.tick(0.1, true);
    assert!(!f.flying(), "holding is not two taps");
    f.tick(0.01, false);
    f.tick(0.3, true);
    assert!(!f.flying(), "late taps do not activate flight");
    f.tick(0.05, false);
    f.tick(0.05, true);
    assert!(f.flying());
    f.tick(0.4, false);
    f.double_tap();
    assert!(!f.flying(), "another double tap restores walking/gravity");
}

#[test]
fn runtime_flight_permission_preserves_jump_and_requires_fresh_taps() {
    let mut f = Fixture::new(false);
    f.world
        .get_component_by_id_as_mut::<VelocityComponent>(f.velocity)
        .unwrap()
        .grounded = true;
    f.system.set_flight_enabled(&mut f.world, f.input, false);
    f.tick(0.01, true);
    assert_eq!(
        f.world
            .get_component_by_id_as::<VelocityComponent>(f.velocity)
            .unwrap()
            .linear_local_mps[1],
        crate::engine::ecs::system::input_xr_flying::JUMP_SPEED_MPS
    );
    f.system.set_flight_enabled(&mut f.world, f.input, true);
    f.tick(0.01, true);
    f.tick(0.05, false);
    f.tick(0.05, true);
    assert!(!f.flying(), "the held press before unlock does not count");
    f.tick(0.05, false);
    f.tick(0.05, true);
    assert!(f.flying());
    f.system.set_flight_enabled(&mut f.world, f.input, false);
    assert!(!f.flying());
    let gravity = VelocitySystem::gravity_provider(&f.world, f.velocity).unwrap();
    assert_ne!(
        f.world
            .get_component_by_id_as::<GravityComponent>(gravity)
            .unwrap()
            .mode(),
        GravityMode::Off
    );
}
#[test]
fn flight_moves_at_double_speed_can_rise_descend_and_suspends_gravity() {
    let mut walking = Fixture::new(false);
    walking.xr.hands[0].thumbstick = Some([1., 0.]);
    walking.tick(0.1, false);
    let mut flying = Fixture::new(true);
    flying.double_tap();
    flying
        .world
        .get_component_by_id_as_mut::<TransformComponent>(flying.target)
        .unwrap()
        .transform
        .translation = [0.; 3];
    flying.propagate();
    flying.xr.hands[0].thumbstick = Some([1., 0.]);
    flying.tick(0.1, false);
    assert!((flying.position()[0] - 2. * walking.position()[0]).abs() < 1e-5);
    let normal_step = flying.position()[0];
    flying
        .world
        .get_component_by_id_as_mut::<InputXRGamepadComponent>(flying.input)
        .unwrap()
        .flight_speed_scale = 1.5;
    flying.tick(0.1, false);
    assert!((flying.position()[0] - normal_step * 2.5).abs() < 1e-5);
    flying.xr.hands[0].thumbstick = Some([0.; 2]);
    let y = flying.position()[1];
    flying.tick(0.4, true);
    assert!(flying.position()[1] > y);
    flying.xr.hands[1].button_a = Some((true, 1.));
    flying.tick(0.1, false);
    let y = flying.position()[1];
    flying.tick(0.1, false);
    assert!(flying.position()[1] < y);
    flying.xr.hands[1].button_a = None;
    let before = flying.position();
    VelocitySystem::default().step(&mut flying.world, &mut RxWorld::default());
    assert_eq!(
        flying.position(),
        before,
        "gravity must not pull a flying avatar down"
    );
    flying
        .world
        .get_component_by_id_as_mut::<InputXRGamepadComponent>(flying.input)
        .unwrap()
        .enable_flying = false;
    flying.tick(0.1, false);
    assert!(!flying.flying());
    VelocitySystem::default().step(&mut flying.world, &mut RxWorld::default());
    assert!(flying.position()[1] < before[1]);
}
#[test]
fn single_tap_jumps_and_controller_removal_restores_gravity() {
    let mut f = Fixture::new(true);
    f.world
        .get_component_by_id_as_mut::<VelocityComponent>(f.velocity)
        .unwrap()
        .grounded = true;
    f.tick(0.01, true);
    assert_eq!(
        f.world
            .get_component_by_id_as::<VelocityComponent>(f.velocity)
            .unwrap()
            .linear_local_mps,
        [0., crate::engine::ecs::system::input_xr_flying::JUMP_SPEED_MPS, 0.]
    );
    f.tick(0.05, false);
    f.tick(0.05, true);
    assert!(f.flying());
    f.system.remove_input_xr_gamepad(&mut f.world, f.input);
    let provider = VelocitySystem::gravity_provider(&f.world, f.velocity).unwrap();
    assert!(
        f.world
            .get_component_by_id_as::<GravityComponent>(provider)
            .unwrap()
            .enabled
    );
    assert!(f.world.children_of(f.velocity).iter().all(|&id| {
        f.world
            .get_component_by_id_as::<GravityComponent>(id)
            .is_none()
    }));
}

#[test]
fn flying_still_hits_static_collidable_walls() {
    use crate::engine::ecs::component::{CollidableComponent, ZoneComponent};
    use crate::engine::ecs::system::static_contact_system::StaticContactSystem;
    let mut f = Fixture::new(true);
    f.double_tap();
    let zone = attach(&mut f.world, f.target, ZoneComponent::capsule_y(0.2, 0.4));
    attach(
        &mut f.world,
        zone,
        CollidableComponent::slide().with_runtime_movement_target(Some(f.target)),
    );
    let wall = f
        .world
        .add_component(TransformComponent::new().with_position(1., 0., 0.));
    let zone = attach(&mut f.world, wall, ZoneComponent::cube([0.1, 5., 5.]));
    attach(&mut f.world, zone, CollidableComponent::static_());
    f.propagate();
    TransformSystem::new().transform_changed(
        &mut f.world,
        &mut f.visuals,
        wall,
        &mut TransformOperatorSystem::new(),
        &mut CameraSystem::new(),
        &mut LightSystem::new(),
    );
    let mut contacts = StaticContactSystem::default();
    contacts.tick(&mut f.world);
    f.xr.hands[0].thumbstick = Some([1., 0.]);
    for _ in 0..20 {
        f.tick(0.05, false);
        contacts.tick(&mut f.world);
        f.propagate();
    }
    assert!(
        f.position()[0] > 0.6 && f.position()[0] < 0.71,
        "flight must stop at the wall: {:?}",
        f.position()
    );
    assert!(f.flying());
}

#[test]
fn flight_handles_exact_window_and_disabling_during_input_loss() {
    let mut f = Fixture::new(true);
    f.tick(0.01, true);
    f.tick(0.125, false);
    f.tick(0.125, true);
    assert!(
        !f.flying(),
        "exactly 250 ms is outside the strict double-tap window"
    );
    f.tick(0.4, false);
    f.double_tap();
    assert!(f.flying());
    f.xr.active = false;
    f.tick(0.05, false);
    assert!(f.flying(), "input loss should hover");
    f.world
        .get_component_by_id_as_mut::<InputXRGamepadComponent>(f.input)
        .unwrap()
        .enabled = false;
    f.tick(0.05, false);
    assert!(!f.flying());
    let provider = VelocitySystem::gravity_provider(&f.world, f.velocity).unwrap();
    assert!(
        f.world
            .get_component_by_id_as::<GravityComponent>(provider)
            .unwrap()
            .enabled
    );
    assert!(f.world.children_of(f.velocity).iter().all(|&id| {
        f.world
            .get_component_by_id_as::<GravityComponent>(id)
            .is_none()
    }));
}

#[test]
fn flight_owns_a_transient_gravity_override_and_releases_to_inheritance() {
    use crate::engine::ecs::component::GravityMode;
    let mut f = Fixture::new(true);
    let authored = VelocitySystem::gravity_provider(&f.world, f.velocity).unwrap();
    f.world
        .get_component_by_id_as_mut::<GravityComponent>(authored)
        .unwrap()
        .set_coefficient(0.35)
        .unwrap();
    let sibling = attach(&mut f.world, authored, VelocityComponent::new());
    attach(&mut f.world, sibling, TransformComponent::new());
    f.double_tap();
    assert!(f.flying());
    let local = VelocitySystem::gravity_provider(&f.world, f.velocity).unwrap();
    assert_ne!(local, authored);
    assert_eq!(f.world.parent_of(local), Some(f.velocity));
    assert_eq!(
        f.world
            .get_component_by_id_as::<GravityComponent>(local)
            .unwrap()
            .mode(),
        GravityMode::Off
    );
    assert_eq!(
        VelocitySystem::gravity_provider(&f.world, sibling),
        Some(authored)
    );
    let saved =
        crate::scripting::component_registry::filtered_roots_to_ce_ast(&f.world, &[authored])
            .unwrap()
            .iter()
            .map(crate::scripting::unparser::unparse_component)
            .collect::<Vec<_>>()
            .join("\n");
    assert_eq!(
        saved.matches("Gravity").count(),
        1,
        "the controller's override must not leak into saves"
    );
    f.world
        .get_component_by_id_as_mut::<GravityComponent>(authored)
        .unwrap()
        .set_coefficient(-0.2)
        .unwrap();
    f.tick(0.4, false);
    f.double_tap();
    assert!(!f.flying());
    assert_eq!(
        f.world
            .get_component_by_id_as::<GravityComponent>(local)
            .unwrap()
            .mode(),
        GravityMode::Auto
    );
    assert_eq!(
        VelocitySystem::gravity_provider(&f.world, f.velocity),
        Some(authored)
    );
    assert_eq!(
        f.world
            .get_component_by_id_as::<GravityComponent>(authored)
            .unwrap()
            .coefficient,
        -0.2
    );
    f.world
        .get_component_by_id_as_mut::<VelocityComponent>(f.velocity)
        .unwrap()
        .zero_linear();
    VelocitySystem::default().step(&mut f.world, &mut RxWorld::default());
    assert!(
        f.world
            .get_component_by_id_as::<VelocityComponent>(f.velocity)
            .unwrap()
            .linear_local_mps[1]
            > 0.,
        "returning to Auto must inherit the modified inverted gravity"
    );
}

#[test]
fn auto_override_does_not_clear_walking_momentum_when_xr_input_is_lost() {
    let mut f = Fixture::new(true);
    f.double_tap();
    f.tick(0.4, false);
    f.double_tap();
    assert!(!f.flying());
    f.world
        .get_component_by_id_as_mut::<VelocityComponent>(f.velocity)
        .unwrap()
        .linear_local_mps = [0., 2., 0.];
    f.xr.active = false;
    f.tick(0.1, false);
    assert_eq!(
        f.world
            .get_component_by_id_as::<VelocityComponent>(f.velocity)
            .unwrap()
            .linear_local_mps,
        [0., 2., 0.]
    );
}

#[test]
fn turn_stick_mode_moves_on_the_left_stick_and_turns_on_the_right() {
    let mut f = Fixture::new(false);
    f.world
        .get_component_by_id_as_mut::<InputXRGamepadComponent>(f.input)
        .unwrap()
        .stick_mode = XrStickMode::Turn;
    let rotation = |f: &Fixture| {
        f.world
            .get_component_by_id_as::<TransformComponent>(f.target)
            .unwrap()
            .transform
            .rotation
    };
    // Both controllers report a stick; a missing left stick would hand
    // locomotion to the right.
    f.xr.hands[0].thumbstick = Some([0., 0.]);
    f.xr.hands[1].thumbstick = Some([1., 0.]);
    f.tick(0.5, false);
    let (axis, angle) = math::quat_to_axis_angle(rotation(&f));
    assert!(
        (axis[1] * angle + 2.0 * 0.5).abs() < 1e-4,
        "full right stick turns clockwise at turn_speed: {axis:?} {angle}"
    );
    assert!(
        math::vec3_len(f.position()) < 1e-5,
        "turning about the rig itself does not translate it"
    );

    // The left stick strafes without turning; right stick Y does nothing, and
    // a slightly diagonal right push stays inside the turn deadzone.
    let before = rotation(&f);
    f.xr.hands[0].thumbstick = Some([1., 0.]);
    f.xr.hands[1].thumbstick = Some([0.15, 1.]);
    f.tick(0.1, false);
    assert_eq!(rotation(&f), before);
    assert!(f.position()[1].abs() < 1e-5 && math::vec3_len(f.position()) > 0.1);

    let mut strafe = Fixture::new(false);
    strafe.xr.hands[0].thumbstick = Some([1., 0.]);
    strafe.tick(0.1, false);
    assert_eq!(rotation(&strafe), [0., 0., 0., 1.]);
    assert!((strafe.position()[0] - 0.14).abs() < 1e-5);
}

#[test]
fn third_person_orbit_inherits_settings_and_respects_stick_overrides() {
    use crate::engine::ecs::component::AvatarControlComponent;

    let mut f = Fixture::new(false);
    let input_xr = f.world.parent_of(f.input).unwrap();
    let head = attach(&mut f.world, input_xr, TransformComponent::new());
    let mut avatar = AvatarControlComponent::new();
    avatar.third_person = true;
    avatar.camera_follow_root = Some(f.target);
    let avatar = attach(&mut f.world, head, avatar);
    let mut camera = CameraXRComponent::new(true);
    camera.avatar_view_owner = Some(avatar);
    let camera = attach(&mut f.world, head, camera);
    f.visuals.set_active_xr_camera(Some(camera));
    f.propagate();

    let orbit = |f: &Fixture| {
        f.world
            .get_component_by_id_as::<AvatarControlComponent>(avatar)
            .unwrap()
            .third_person_orbit
    };
    let rotation = |f: &Fixture| {
        f.world
            .get_component_by_id_as::<TransformComponent>(f.target)
            .unwrap()
            .transform
            .rotation
    };
    f.xr.hands[0].thumbstick = Some([0., 0.]);
    f.xr.hands[1].thumbstick = Some([0.1, 0.1]);
    f.tick(0.1, false);
    assert!(!orbit(&f).active);
    f.xr.hands[1].thumbstick = Some([0.7, 0.7]);
    f.tick(0.1, false);
    let initial_orbit = orbit(&f);
    assert!(initial_orbit.active && initial_orbit.yaw < 0. && initial_orbit.pitch < 0.29);
    assert_eq!(rotation(&f), [0., 0., 0., 1.]);
    assert_eq!(f.position(), [0.; 3]);

    f.tick_with_preference(0.1, false, XrStickMode::Turn);
    let turned = rotation(&f);
    assert_ne!(turned, [0., 0., 0., 1.]);
    assert_eq!(orbit(&f), initial_orbit);
    f.world
        .get_component_by_id_as_mut::<InputXRGamepadComponent>(f.input)
        .unwrap()
        .stick_mode = XrStickMode::Strafe;
    f.tick(0.1, false);
    assert_eq!(orbit(&f), initial_orbit);
    assert_eq!(rotation(&f), turned);

    f.world
        .get_component_by_id_as_mut::<InputXRGamepadComponent>(f.input)
        .unwrap()
        .stick_mode = XrStickMode::Inherit;
    f.xr.hands[0].thumbstick = None;
    f.tick(0.1, false);
    assert_eq!(orbit(&f), initial_orbit);
    assert_ne!(
        f.position(),
        [0.; 3],
        "one stick remains available for movement"
    );
}

#[test]
fn stick_locomotion_keeps_its_pace_in_body_lengths_on_a_scaled_rig() {
    let mut f = Fixture::new(false);
    let target = f
        .world
        .get_component_by_id_as_mut::<TransformComponent>(f.target)
        .unwrap();
    target.transform.scale = [0.1; 3];
    target.transform.recompute_model();
    f.propagate();
    f.xr.hands[0].thumbstick = Some([1., 0.]);
    f.tick(0.1, false);
    // 1.4 m/s for 0.1 s at a tenth of the size.
    assert!((f.position()[0] - 0.014).abs() < 1e-5, "{:?}", f.position());
}
