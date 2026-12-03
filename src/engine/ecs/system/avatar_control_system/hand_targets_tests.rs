//! Explicit hand targets (AVC.left_hand_target / right_hand_target) and the
//! HandProxy pass-through.
use super::*;
use crate::engine::ecs::CommandQueue;
use crate::engine::ecs::component::{
    ComponentRef, ControllerPoseKind, HandProxyComponent,
};

struct Rig {
    world: World,
    avatar: ComponentId,
    hands: [ComponentId; 2],
    tracked: [ComponentId; 2],
    targets: [ComponentId; 2],
}

/// An AVC with both XRHands as its children (each with its tracked
/// transform) and two named hand targets elsewhere in the rig.
fn rig() -> Rig {
    let mut world = World::default();
    let root = world.add_component(TransformComponent::new());
    let avatar = world.add_component(AvatarControlComponent::new());
    world.add_child(root, avatar).unwrap();
    let mut hands = Vec::new();
    let mut tracked = Vec::new();
    let mut targets = Vec::new();
    for (side, name) in [(ControllerHand::Left, "left"), (ControllerHand::Right, "right")] {
        let hand = world.add_component_boxed_named(
            &format!("{name}_xr_hand"),
            Box::new(ControllerXRComponent::new(true, side, ControllerPoseKind::GripAim)),
        );
        let raw = world.add_component(TransformComponent::new().with_position(0.3, 1.2, -0.4));
        world.add_child(avatar, hand).unwrap();
        world.add_child(hand, raw).unwrap();
        let target = world.add_component_boxed_named(
            &format!("{name}_hand_ik"),
            Box::new(TransformComponent::new().with_position(5.0, 5.0, 5.0)),
        );
        world.add_child(root, target).unwrap();
        hands.push(hand);
        tracked.push(raw);
        targets.push(target);
    }
    Rig {
        world,
        avatar,
        hands: [hands[0], hands[1]],
        tracked: [tracked[0], tracked[1]],
        targets: [targets[0], targets[1]],
    }
}

fn proxy(rig: &mut Rig, side: usize, source: &str) {
    let hand = [ControllerHand::Left, ControllerHand::Right][side];
    let proxy = rig.world.add_component(HandProxyComponent::new(
        hand,
        ComponentRef::Query(source.into()),
    ));
    rig.world.add_child(rig.targets[side], proxy).unwrap();
}

fn target_both(rig: &mut Rig) {
    rig.world
        .get_component_by_id_as_mut::<AvatarControlComponent>(rig.avatar)
        .unwrap()
        .hand_targets = [
        Some(ComponentRef::Query("[name='left_hand_ik']".into())),
        Some(ComponentRef::Query("[name='right_hand_ik']".into())),
    ];
}

#[test]
fn without_hand_targets_the_xr_hand_children_drive_the_arms() {
    let rig = rig();
    let drivers = resolve_hand_drivers(&rig.world, rig.avatar);
    assert_eq!(drivers, [(Some(rig.hands[0]), None), (Some(rig.hands[1]), None)]);
}

#[test]
fn hand_targets_bring_their_proxy_sources() {
    let mut rig = rig();
    proxy(&mut rig, 0, "[name='left_xr_hand']");
    proxy(&mut rig, 1, "[name='right_xr_hand']");
    target_both(&mut rig);
    let drivers = resolve_hand_drivers(&rig.world, rig.avatar);
    assert_eq!(
        drivers,
        [
            (Some(rig.hands[0]), Some(rig.targets[0])),
            (Some(rig.hands[1]), Some(rig.targets[1])),
        ]
    );
}

#[test]
fn a_target_without_a_usable_proxy_leaves_its_arm_without_a_driver() {
    let mut rig = rig();
    // Left: no HandProxy at all. Right: a proxy naming something that isn't an XRHand.
    proxy(&mut rig, 1, "[name='left_hand_ik']");
    target_both(&mut rig);
    let drivers = resolve_hand_drivers(&rig.world, rig.avatar);
    assert_eq!(
        drivers,
        [(None, Some(rig.targets[0])), (None, Some(rig.targets[1]))]
    );
}

#[test]
fn pass_through_puts_the_target_on_the_tracked_transform_and_uses_it_for_ik() {
    let mut rig = rig();
    let binding = ArmIkBinding {
        controller: rig.hands[0],
        raw_target: rig.tracked[0],
        upper_arm: rig.targets[1],
        lower_arm: rig.targets[1],
        hand: rig.targets[1],
    };
    let mut queue = CommandQueue::new();
    let bound = bind_hand_target(
        &mut rig.world,
        rig.avatar,
        ArmIkEligibility::Eligible(binding),
        Some(rig.targets[0]),
        &mut queue,
    );
    assert_eq!(
        bound,
        ArmIkEligibility::Eligible(ArmIkBinding {
            raw_target: rig.targets[0],
            ..binding
        })
    );
    assert_eq!(rig.world.parent_of(rig.targets[0]), Some(rig.tracked[0]));
    // The pose driver (validity) is still found above the target.
    assert_eq!(
        find_xr_pose_driver(&rig.world, rig.targets[0]),
        Some(rig.hands[0])
    );
    // Without a target, or for an ineligible arm, nothing changes.
    assert_eq!(
        bind_hand_target(
            &mut rig.world,
            rig.avatar,
            ArmIkEligibility::Eligible(binding),
            None,
            &mut queue
        ),
        ArmIkEligibility::Eligible(binding)
    );
    assert_eq!(
        bind_hand_target(
            &mut rig.world,
            rig.avatar,
            ArmIkEligibility::NoHandDriver,
            Some(rig.targets[1]),
            &mut queue
        ),
        ArmIkEligibility::NoHandDriver
    );
}
