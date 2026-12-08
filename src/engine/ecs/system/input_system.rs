use crate::engine::ecs::ComponentId;
use crate::engine::ecs::World;
use crate::engine::ecs::component::{
    ComponentRef, ForwardAxis, InputComponent, InputTransformModeComponent, QueryRootMode,
    RollAxis, TransformComponent, resolve_component_ref,
};
use crate::engine::ecs::system::System;
use crate::engine::graphics::VisualWorld;
use crate::engine::user_input::InputState;
use crate::engine::user_input::{Key, NamedKey};
use crate::utils::math;
use std::collections::{HashMap, HashSet};

/// System that processes input components and updates transforms based on WASD input.
///
/// Intended topology (simple one-way data flow):
/// InputComponent -> TransformComponent -> (Camera2DComponent, RenderableComponent, ...)
#[derive(Debug, Default)]
pub struct InputSystem {
    inputs: Vec<ComponentId>,

    // Arrow keys are latched per InputComponent from fresh key transitions. Keeping
    // this state here (rather than consulting `keys_down` alone) means an input that
    // is disabled, replaced, or UI-captured cannot resume from a stale held key.
    held_arrows: HashMap<ComponentId, HashSet<NamedKey>>,

    // FPS mode needs stable yaw/pitch/bank without per-frame extraction.
    // Keyed by the controlled TransformComponent id.
    fps_yaw_pitch_roll: HashMap<ComponentId, (f32, f32, f32)>,

    // Each Input's resolved pitch target, checked before each use.
    pitch_targets: HashMap<ComponentId, ComponentId>,
}

impl InputSystem {
    pub fn new() -> Self {
        Self {
            inputs: Vec::new(),
            held_arrows: HashMap::new(),
            fps_yaw_pitch_roll: HashMap::new(),
            pitch_targets: HashMap::new(),
        }
    }

    fn arrow_rotation_delta(
        &mut self,
        input_cid: ComponentId,
        input: &InputState,
        captured_by_ui: bool,
        dt_sec: f32,
    ) -> (f32, f32) {
        if captured_by_ui {
            self.held_arrows.remove(&input_cid);
            return (0.0, 0.0);
        }

        let held = self.held_arrows.entry(input_cid).or_default();
        held.retain(|key| input.key_down(&Key::Named(*key)));
        for key in [
            NamedKey::ArrowLeft,
            NamedKey::ArrowRight,
            NamedKey::ArrowUp,
            NamedKey::ArrowDown,
        ] {
            let logical = Key::Named(key);
            if input.key_released(&logical) {
                held.remove(&key);
            }
            if input.key_pressed(&logical) {
                held.insert(key);
            }
        }

        const ARROW_LOOK_SPEED_RAD_PER_SEC: f32 = 1.5;
        let yaw_direction = (held.contains(&NamedKey::ArrowLeft) as i32
            - held.contains(&NamedKey::ArrowRight) as i32) as f32;
        let pitch_direction = (held.contains(&NamedKey::ArrowUp) as i32
            - held.contains(&NamedKey::ArrowDown) as i32) as f32;
        let safe_dt = if dt_sec.is_finite() {
            dt_sec.max(0.0)
        } else {
            0.0
        };
        let frame_scale = ARROW_LOOK_SPEED_RAD_PER_SEC * safe_dt;
        (yaw_direction * frame_scale, pitch_direction * frame_scale)
    }

    /// Register an InputComponent.
    pub fn register_input(&mut self, component: ComponentId) {
        // Registration also represents replacement/reinitialization of the input.
        self.held_arrows.remove(&component);
        if !self.inputs.iter().any(|c| *c == component) {
            self.inputs.push(component);
        }
    }

    /// Remove all retained state owned by an InputComponent.
    pub fn remove_input(&mut self, component: ComponentId) {
        self.inputs.retain(|candidate| *candidate != component);
        self.held_arrows.remove(&component);
    }

    fn compute_rotation(
        &self,
        roll_axis: RollAxis,
        input: &InputState,
        dt_sec: f32,
        arrow_yaw_delta: f32,
        arrow_pitch_delta: f32,
        rotation: &mut [f32; 4],
    ) {
        // Roll keys.
        let q = input.key_down(&Key::Character("q".into()));
        let e = input.key_down(&Key::Character("e".into()));

        // Mouse look (a right-button drag, or motion while the pointer is locked)
        // rotates the rig (yaw + pitch).
        let (drag_dx, drag_dy) = input.mouse_look_delta();

        // Sensitivity is radians per pixel.
        const MOUSE_SENS_RAD_PER_PX: f32 = 0.003;
        let yaw_delta = drag_dx * MOUSE_SENS_RAD_PER_PX + arrow_yaw_delta;
        let pitch_delta = drag_dy * MOUSE_SENS_RAD_PER_PX + arrow_pitch_delta;

        // Relative/flight-style semantics: apply local incremental rotations.
        if yaw_delta != 0.0 {
            let q_yaw = math::quat_from_axis_angle([0.0, 1.0, 0.0], yaw_delta);
            *rotation = math::quat_mul(*rotation, q_yaw);
        }
        if pitch_delta != 0.0 {
            let q_pitch = math::quat_from_axis_angle([1.0, 0.0, 0.0], pitch_delta);
            *rotation = math::quat_mul(*rotation, q_pitch);
        }

        if q || e {
            const ROT_SPEED_RAD_PER_SEC: f32 = 1.5;
            let dir = (q as i32) as f32 - (e as i32) as f32;
            let dtheta = dir * ROT_SPEED_RAD_PER_SEC * dt_sec;
            let axis = match roll_axis {
                RollAxis::X => [1.0, 0.0, 0.0],
                RollAxis::Y => [0.0, 1.0, 0.0],
                RollAxis::Z => [0.0, 0.0, 1.0],
            };
            let q_roll = math::quat_from_axis_angle(axis, dtheta);
            *rotation = math::quat_mul(*rotation, q_roll);
        }
    }

    fn compute_rotation_fps(
        &mut self,
        transform_cid: ComponentId,
        roll_axis: RollAxis,
        input: &InputState,
        dt_sec: f32,
        arrow_yaw_delta: f32,
        arrow_pitch_delta: f32,
        rotation: &mut [f32; 4],
    ) {
        // Roll keys.
        let q = input.key_down(&Key::Character("q".into()));
        let e = input.key_down(&Key::Character("e".into()));

        // Mouse look (a right-button drag, or motion while the pointer is locked)
        // rotates the rig (yaw + pitch).
        let (drag_dx, drag_dy) = input.mouse_look_delta();

        // Sensitivity is radians per pixel.
        const MOUSE_SENS_RAD_PER_PX: f32 = 0.003;
        let yaw_delta = drag_dx * MOUSE_SENS_RAD_PER_PX + arrow_yaw_delta;
        let pitch_delta = drag_dy * MOUSE_SENS_RAD_PER_PX + arrow_pitch_delta;

        // Allow Q/E rotation even without mouse drag.
        let qe_delta = if q || e {
            const ROT_SPEED_RAD_PER_SEC: f32 = 1.5;
            let dir = (q as i32) as f32 - (e as i32) as f32;
            dir * ROT_SPEED_RAD_PER_SEC * dt_sec
        } else {
            0.0
        };

        if yaw_delta == 0.0 && pitch_delta == 0.0 && qe_delta == 0.0 {
            return;
        }

        // Initialize once from current rotation.
        let (mut yaw, mut pitch, mut roll) = self
            .fps_yaw_pitch_roll
            .get(&transform_cid)
            .copied()
            .unwrap_or_else(|| {
                let right =
                    math::vec3_normalize(math::quat_rotate_vec3(*rotation, [1.0, 0.0, 0.0]));
                let fwd = math::vec3_normalize(math::quat_rotate_vec3(*rotation, [0.0, 0.0, -1.0]));

                // Yaw is global (world up): angle around +Y.
                let yaw = right[2].atan2(right[0]);
                // Pitch comes from forward Y.
                let pitch = fwd[1].clamp(-1.0, 1.0).asin();
                // Note: roll isn't extracted currently; it starts at 0 and is preserved
                // once the user rolls with Q/E.
                (yaw, pitch, 0.0)
            });

        // Apply deltas.
        yaw += yaw_delta;
        pitch += pitch_delta;

        // Q/E rotates around the configured axis.
        match roll_axis {
            RollAxis::Y => yaw += qe_delta,
            RollAxis::X => pitch += qe_delta,
            RollAxis::Z => roll += qe_delta,
        }

        const MAX_PITCH: f32 = 1.55; // ~88.8deg
        yaw = (yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        pitch = pitch.clamp(-MAX_PITCH, MAX_PITCH);

        // Persist state.
        self.fps_yaw_pitch_roll
            .insert(transform_cid, (yaw, pitch, roll));

        // Rebuild rotation from yaw/pitch/bank.
        // Yaw: global axis. Pitch: relative to yaw (around yaw-rotated right).
        // Bank (roll): around camera-forward axis.
        let q_yaw = math::quat_from_axis_angle([0.0, 1.0, 0.0], yaw);
        let right = math::quat_rotate_vec3(q_yaw, [1.0, 0.0, 0.0]);
        let q_pitch = math::quat_from_axis_angle(right, pitch);

        let q_base = math::quat_mul(q_pitch, q_yaw);
        let fwd_world = math::vec3_normalize(math::quat_rotate_vec3(q_base, [0.0, 0.0, -1.0]));
        let q_bank = math::quat_from_axis_angle(fwd_world, roll);

        *rotation = math::quat_mul(q_bank, q_base);
    }

    fn compute_translation(
        &self,
        forward_axis: ForwardAxis,
        fps_rotation: bool,
        fps_yaw: Option<f32>,
        speed_units_per_sec: f32,
        input: &InputState,
        dt_sec: f32,
        rotation: [f32; 4],
        translation: &mut [f32; 3],
    ) {
        // Read movement keys.
        let w = input.key_down(&Key::Character("w".into()));
        let a = input.key_down(&Key::Character("a".into()));
        let s = input.key_down(&Key::Character("s".into()));
        let d = input.key_down(&Key::Character("d".into()));
        let r: bool = input.key_down(&Key::Character("r".into()));
        let f: bool = input.key_down(&Key::Character("f".into()));

        // Holding Shift increases movement speed.
        let speed_multiplier = if input.key_down(&Key::Named(NamedKey::Shift)) {
            3.0
        } else {
            1.0
        };

        let speed = speed_units_per_sec * speed_multiplier * dt_sec;

        match forward_axis {
            ForwardAxis::Y => {
                // Legacy 2D-style translation delta (x/y).
                let mut dx = 0.0f32;
                let mut dy = 0.0f32;

                if w {
                    dy += 1.0;
                }
                if s {
                    dy -= 1.0;
                }
                if a {
                    dx -= 1.0;
                }
                if d {
                    dx += 1.0;
                }

                // Normalize diagonal movement.
                let len = (dx * dx + dy * dy).sqrt();
                if len > 0.0 {
                    dx /= len;
                    dy /= len;
                }

                // Translate in the transform's local (rotated) axes.
                let v = math::quat_rotate_vec3(rotation, [dx, dy, 0.0]);
                translation[0] += v[0] * speed;
                translation[1] += v[1] * speed;
            }

            ForwardAxis::Z => {
                let mut dx = 0.0f32;
                let mut dy: f32 = 0.0f32;
                let mut dz = 0.0f32;

                if a {
                    dx -= 1.0;
                }
                if d {
                    dx += 1.0;
                }
                if r {
                    dy += 1.0;
                }
                if f {
                    dy -= 1.0;
                }
                if w {
                    dz -= 1.0;
                }
                if s {
                    dz += 1.0;
                }

                // Normalize diagonal movement.
                let len = (dx * dx + dy * dy + dz * dz).sqrt();
                if len > 0.0 {
                    dx /= len;
                    dy /= len;
                    dz /= len;
                }

                if fps_rotation {
                    // FPS: yaw drives horizontal movement; pitch doesn't.
                    let yaw = fps_yaw.unwrap_or_else(|| {
                        let right = math::quat_rotate_vec3(rotation, [1.0, 0.0, 0.0]);
                        right[2].atan2(right[0])
                    });
                    let q_yaw = math::quat_from_axis_angle([0.0, 1.0, 0.0], yaw);
                    let v = math::quat_rotate_vec3(q_yaw, [dx, 0.0, dz]);
                    translation[0] += v[0] * speed;
                    translation[1] += dy * speed;
                    translation[2] += v[2] * speed;
                } else {
                    // Flight/relative: full rotation drives movement.
                    let v = math::quat_rotate_vec3(rotation, [dx, dy, dz]);
                    translation[0] += v[0] * speed;
                    translation[1] += v[1] * speed;
                    translation[2] += v[2] * speed;
                }
            }
        }
    }

    fn resolve_translation_basis_rotation(
        &self,
        world: &World,
        mode_component: Option<ComponentId>,
        source: Option<&ComponentRef>,
        fallback_rotation: [f32; 4],
    ) -> [f32; 4] {
        let Some(source) = source else {
            return fallback_rotation;
        };
        let Some(target) =
            resolve_component_ref(world, source, mode_component, QueryRootMode::SelfSubtree)
        else {
            return fallback_rotation;
        };
        self.nearest_transform_world_rotation(world, target)
            .unwrap_or(fallback_rotation)
    }

    fn nearest_transform_world_rotation(
        &self,
        world: &World,
        start: ComponentId,
    ) -> Option<[f32; 4]> {
        crate::engine::ecs::system::TransformSystem::world_model(world, start).map(math::mat_to_quat)
    }

    /// Process input and queue at most one transform update per InputComponent.
    ///
    /// This only supports the intended topology:
    /// InputComponent -> TransformComponent (child)
    pub fn process_input(
        &mut self,
        world: &mut World,
        input: &InputState,
        emit: &mut dyn crate::engine::ecs::SignalEmitter,
        dt_sec: f32,
    ) {
        self.process_input_with_capture(world, input, emit, dt_sec, false);
    }

    /// Process input while allowing a focused UI control to reserve arrow keys.
    pub fn process_input_with_capture(
        &mut self,
        world: &mut World,
        input: &InputState,
        emit: &mut dyn crate::engine::ecs::SignalEmitter,
        dt_sec: f32,
        arrows_captured_by_ui: bool,
    ) {
        let any_translation = input.key_down(&Key::Character("w".into()))
            || input.key_down(&Key::Character("a".into()))
            || input.key_down(&Key::Character("s".into()))
            || input.key_down(&Key::Character("d".into()))
            || input.key_down(&Key::Character("r".into()))
            || input.key_down(&Key::Character("f".into()));
        let any_rotation_key = input.key_down(&Key::Character("q".into()))
            || input.key_down(&Key::Character("e".into()));

        let any_drag = input.mouse_look_delta() != (0.0, 0.0);

        let inputs = self.inputs.clone();
        for input_cid in inputs {
            let (speed_units_per_sec, translation_enabled, input_rotation_enabled) =
                match world.get_component_by_id_as::<InputComponent>(input_cid) {
                    Some(input_comp) if input_comp.enabled => (
                        input_comp.speed,
                        input_comp.translation_enabled,
                        input_comp.rotation_enabled,
                    ),
                    Some(_) => {
                        self.held_arrows.remove(&input_cid);
                        continue;
                    }
                    None => {
                        self.held_arrows.remove(&input_cid);
                        continue;
                    }
                };

            // The Transform it drives (none: nothing to compute).
            let transform_child = driven_transform(world, input_cid);

            // Optional mode child.
            let (
                mode_component,
                forward_axis,
                roll_axis,
                rotation_enabled,
                fps_rotation,
                translation_basis_source,
                pitch_target_source,
            ) = world
                .children_of(input_cid)
                .iter()
                .copied()
                .find_map(|cid| {
                    world
                        .get_component_by_id_as::<InputTransformModeComponent>(cid)
                        .map(|m| {
                            (
                                Some(cid),
                                m.forward_axis,
                                m.roll_axis,
                                m.rotation_enabled,
                                m.fps_rotation,
                                m.translation_basis_source.clone(),
                                m.pitch_target.clone(),
                            )
                        })
                })
                .unwrap_or((None, ForwardAxis::Y, RollAxis::Z, true, false, None, None));

            let rotation_enabled = input_rotation_enabled && rotation_enabled;
            let (arrow_yaw_delta, arrow_pitch_delta) = if rotation_enabled {
                self.arrow_rotation_delta(input_cid, input, arrows_captured_by_ui, dt_sec)
            } else {
                self.held_arrows.remove(&input_cid);
                (0.0, 0.0)
            };
            let any_arrow = arrow_yaw_delta != 0.0 || arrow_pitch_delta != 0.0;
            let translation_active = translation_enabled && any_translation;
            let rotation_active = rotation_enabled && (any_rotation_key || any_drag || any_arrow);
            if !translation_active && !rotation_active {
                continue;
            }

            let Some(transform_cid) = transform_child else {
                continue;
            };

            let pitch_target = match pitch_target_source.as_ref() {
                Some(source) if fps_rotation => {
                    self.pitch_target(world, input_cid, mode_component, transform_cid, source)
                }
                _ => None,
            };
            let mut pitch_update = None;

            let external_basis_rotation = translation_basis_source.as_ref().map(|source| {
                self.resolve_translation_basis_rotation(
                    world,
                    mode_component,
                    Some(source),
                    [0.0, 0.0, 0.0, 1.0],
                )
            });

            if let Some(transform_comp_mut) =
                world.get_component_by_id_as_mut::<TransformComponent>(transform_cid)
            {
                if rotation_enabled && fps_rotation {
                    self.compute_rotation_fps(
                        transform_cid,
                        roll_axis,
                        input,
                        dt_sec,
                        arrow_yaw_delta,
                        arrow_pitch_delta,
                        &mut transform_comp_mut.transform.rotation,
                    );
                    // The root keeps the yaw; the pitch target looks up and down.
                    if pitch_target.is_some()
                        && let Some(&(yaw, pitch, _)) = self.fps_yaw_pitch_roll.get(&transform_cid)
                    {
                        transform_comp_mut.transform.rotation =
                            math::quat_from_axis_angle([0.0, 1.0, 0.0], yaw);
                        pitch_update = pitch_target.map(|target| (target, pitch));
                    }
                } else if rotation_enabled {
                    self.compute_rotation(
                        roll_axis,
                        input,
                        dt_sec,
                        arrow_yaw_delta,
                        arrow_pitch_delta,
                        &mut transform_comp_mut.transform.rotation,
                    );
                }
                let fps_yaw = if fps_rotation {
                    self.fps_yaw_pitch_roll
                        .get(&transform_cid)
                        .map(|(y, _, _)| *y)
                } else {
                    None
                };
                let translation_basis_rotation =
                    external_basis_rotation.unwrap_or(transform_comp_mut.transform.rotation);
                if translation_enabled {
                    self.compute_translation(
                        forward_axis,
                        fps_rotation,
                        fps_yaw,
                        speed_units_per_sec,
                        input,
                        dt_sec,
                        translation_basis_rotation,
                        &mut transform_comp_mut.transform.translation,
                    );
                }

                transform_comp_mut.transform.recompute_model();
                emit.push_intent_now(
                    transform_cid,
                    crate::engine::ecs::IntentValue::UpdateTransform {
                        component_id: transform_cid,
                        translation: transform_comp_mut.transform.translation,
                        rotation_quat_xyzw: transform_comp_mut.transform.rotation,
                        scale: transform_comp_mut.transform.scale,
                    },
                );
            }
            if let Some((target, pitch)) = pitch_update {
                set_pitch(world, emit, target, pitch);
            }
        }
    }

    /// The Transform taking an Input's pitch: its cached target while that is
    /// still a Transform under the Input, else `source` resolved afresh.
    fn pitch_target(
        &mut self,
        world: &World,
        input: ComponentId,
        mode_component: Option<ComponentId>,
        driven: ComponentId,
        source: &ComponentRef,
    ) -> Option<ComponentId> {
        let usable = |id: ComponentId| {
            id != driven
                && world.get_component_by_id_as::<TransformComponent>(id).is_some()
                && descends_from(world, id, input)
        };
        if let Some(&cached) = self.pitch_targets.get(&input)
            && usable(cached)
        {
            return Some(cached);
        }
        let target =
            resolve_component_ref(world, source, mode_component, QueryRootMode::SelfSubtree)
                .filter(|&id| usable(id));
        match target {
            Some(id) => self.pitch_targets.insert(input, id),
            None => self.pitch_targets.remove(&input),
        };
        target
    }
}

/// Pitch the target about local X. The native neck constraint owns the
/// visible head arc. The legacy head mount still needs pivot compensation.
fn set_pitch(
    world: &mut World,
    emit: &mut dyn crate::engine::ecs::SignalEmitter,
    target: ComponentId,
    pitch: f32,
) {
    let pivot = head_mount_offset(world, target);
    let Some(transform) = world.get_component_by_id_as_mut::<TransformComponent>(target) else {
        return;
    };
    let rotation = math::quat_from_axis_angle([1.0, 0.0, 0.0], pitch);
    if let Some(pivot) = pivot {
        // The pivot's place in the parent frame stays where it was.
        let before = math::quat_rotate_vec3(transform.transform.rotation, pivot);
        let after = math::quat_rotate_vec3(rotation, pivot);
        let t = &mut transform.transform.translation;
        *t = std::array::from_fn(|i| t[i] + before[i] - after[i]);
    }
    transform.transform.rotation = rotation;
    transform.transform.recompute_model();
    emit.push_intent_now(
        target,
        crate::engine::ecs::IntentValue::UpdateTransform {
            component_id: target,
            translation: transform.transform.translation,
            rotation_quat_xyzw: transform.transform.rotation,
            scale: transform.transform.scale,
        },
    );
}

/// Where an avatar driven by `target` hangs its head bone from it: the local
/// offset of the AVC's head mount, when the AVC is a child of `target`.
fn head_mount_offset(world: &World, target: ComponentId) -> Option<[f32; 3]> {
    use crate::engine::ecs::component::AvatarControlComponent;
    world.children_of(target).iter().find_map(|&child| {
        let avatar = world.get_component_by_id_as::<AvatarControlComponent>(child)?;
        if avatar.head_neck_body_enabled
            && avatar.neck_pin_enabled
            && avatar
                .head_neck_body_constraint
                .as_ref()
                .is_some_and(|constraint| constraint.is_active())
        {
            return None;
        }
        let mount = avatar
            .head_mount
            .filter(|&mount| world.parent_of(mount) == Some(target))?;
        let offset = world
            .get_component_by_id_as::<TransformComponent>(mount)?
            .transform
            .translation;
        offset.iter().all(|v| v.is_finite()).then_some(offset)
    })
}

/// Whether `ancestor` is above `id` (a few levels: a head under a player root).
fn descends_from(world: &World, mut id: ComponentId, ancestor: ComponentId) -> bool {
    const MAX_DEPTH: usize = 16;
    for _ in 0..MAX_DEPTH {
        let Some(parent) = world.parent_of(id) else {
            return false;
        };
        if parent == ancestor {
            return true;
        }
        id = parent;
    }
    false
}

impl System for InputSystem {
    fn tick(
        &mut self,
        _world: &mut World,
        _visuals: &mut VisualWorld,
        _input: &InputState,
        _dt_sec: f32,
    ) {
        // InputSystem is driven by SystemWorld::tick calling process_input with a CommandQueue.
    }
}

/// The Transform an Input drives: its nearest Transform descendant, looking
/// through non-Transform nodes (a player's Gravity and Velocity) but not into
/// Transforms, breadth first.
fn driven_transform(world: &World, input: ComponentId) -> Option<ComponentId> {
    // Non-Transform layers between an Input and its Transform are few.
    const MAX_VISITS: usize = 64;
    let mut queue: std::collections::VecDeque<ComponentId> =
        world.children_of(input).iter().copied().collect();
    let mut visits = 0;
    while let Some(id) = queue.pop_front() {
        if world.get_component_by_id_as::<TransformComponent>(id).is_some() {
            return Some(id);
        }
        visits += 1;
        if visits >= MAX_VISITS {
            return None;
        }
        queue.extend(world.children_of(id).iter().copied());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::user_input::MouseButton;

    #[test]
    fn input_drives_the_nearest_transform_through_gravity_and_velocity() {
        use crate::engine::ecs::component::{GravityComponent, InputComponent, VelocityComponent};
        let mut world = World::default();
        let input = world.add_component(InputComponent::new());
        let gravity = world.add_component(GravityComponent::new());
        let velocity = world.add_component(VelocityComponent::new());
        let root = world.add_component(TransformComponent::new());
        let child = world.add_component(TransformComponent::new());
        world.add_child(input, gravity).unwrap();
        world.add_child(gravity, velocity).unwrap();
        world.add_child(velocity, root).unwrap();
        world.add_child(root, child).unwrap();
        assert_eq!(driven_transform(&world, input), Some(root));
    }
    use crate::engine::ecs::CommandQueue;

    fn rig(
        mode: Option<InputTransformModeComponent>,
    ) -> (World, InputSystem, ComponentId, ComponentId) {
        let mut world = World::default();
        let input_id = world.add_component(InputComponent::new().with_speed(1.0));
        if let Some(mode) = mode {
            let mode_id = world.add_component(mode);
            world.add_child(input_id, mode_id).unwrap();
        }
        let transform_id = world.add_component(TransformComponent::new());
        world.add_child(input_id, transform_id).unwrap();

        let mut system = InputSystem::new();
        system.register_input(input_id);
        (world, system, input_id, transform_id)
    }

    fn press(input: &mut InputState, key: NamedKey) {
        let key = Key::Named(key);
        input.keys_down.insert(key.clone());
        input.keys_pressed.insert(key);
    }

    fn release(input: &mut InputState, key: NamedKey) {
        let key = Key::Named(key);
        input.keys_down.remove(&key);
        input.keys_pressed.remove(&key);
        input.keys_released.insert(key);
    }

    fn rotation(world: &World, transform: ComponentId) -> [f32; 4] {
        world
            .get_component_by_id_as::<TransformComponent>(transform)
            .unwrap()
            .transform
            .rotation
    }

    fn assert_quat_near(actual: [f32; 4], expected: [f32; 4]) {
        for (actual, expected) in actual.into_iter().zip(expected) {
            assert!((actual - expected).abs() < 1.0e-5, "{actual} != {expected}");
        }
    }

    #[test]
    fn held_arrows_apply_dt_scaled_local_yaw_and_pitch() {
        let (mut world, mut system, _, transform) = rig(None);
        let mut input = InputState::default();
        press(&mut input, NamedKey::ArrowLeft);
        press(&mut input, NamedKey::ArrowUp);

        system.process_input_with_capture(&mut world, &input, &mut CommandQueue::new(), 0.5, false);

        let yaw = math::quat_from_axis_angle([0.0, 1.0, 0.0], 0.75);
        let pitch = math::quat_from_axis_angle([1.0, 0.0, 0.0], 0.75);
        assert_quat_near(rotation(&world, transform), math::quat_mul(yaw, pitch));
    }

    #[test]
    fn fps_arrows_share_retained_state_wrap_yaw_and_clamp_pitch() {
        let (mut world, mut system, _, transform) = rig(Some(
            InputTransformModeComponent::forward_z().with_fps_rotation(),
        ));
        let mut input = InputState::default();
        press(&mut input, NamedKey::ArrowLeft);
        press(&mut input, NamedKey::ArrowUp);

        system.process_input_with_capture(
            &mut world,
            &input,
            &mut CommandQueue::new(),
            10.0,
            false,
        );

        let (yaw, pitch, roll) = system.fps_yaw_pitch_roll[&transform];
        assert!((-std::f32::consts::PI..std::f32::consts::PI).contains(&yaw));
        assert_eq!(pitch, 1.55);
        assert_eq!(roll, 0.0);
        assert!(rotation(&world, transform).into_iter().all(f32::is_finite));
    }

    #[test]
    fn fps_mouse_and_arrow_deltas_are_additive() {
        let (mut world, mut system, _, transform) = rig(Some(
            InputTransformModeComponent::forward_z().with_fps_rotation(),
        ));
        let mut input = InputState::default();
        input.cursor_pos = Some((0.0, 0.0));
        input.start_frame();
        input.cursor_pos = Some((10.0, 20.0));
        input.mouse_down.insert(MouseButton::Right);
        input.start_frame();
        press(&mut input, NamedKey::ArrowLeft);
        press(&mut input, NamedKey::ArrowUp);

        system.process_input_with_capture(&mut world, &input, &mut CommandQueue::new(), 0.1, false);

        let (yaw, pitch, _) = system.fps_yaw_pitch_roll[&transform];
        assert!((yaw - 0.18).abs() < 1.0e-5);
        assert!((pitch - 0.21).abs() < 1.0e-5);
    }

    #[test]
    fn fps_pitch_goes_to_the_pitch_target_and_the_root_keeps_the_yaw() {
        let (mut world, mut system, input_id, root) = rig(None);
        let head = world.add_component_boxed_named(
            "head_target",
            Box::new(TransformComponent::new().with_position(0.0, 1.6, 0.0)),
        );
        world.add_child(root, head).unwrap();
        let mode = world.add_component(
            InputTransformModeComponent::forward_z()
                .with_fps_rotation()
                .with_pitch_target(ComponentRef::Query("../#head_target".into())),
        );
        world.add_child(input_id, mode).unwrap();
        let mut input = InputState::default();
        press(&mut input, NamedKey::ArrowLeft);
        press(&mut input, NamedKey::ArrowUp);

        system.process_input_with_capture(&mut world, &input, &mut CommandQueue::new(), 0.2, false);

        let (yaw, pitch, _) = system.fps_yaw_pitch_roll[&root];
        assert!(pitch.abs() > 0.1);
        let turned = math::quat_from_axis_angle([0.0, 1.0, 0.0], yaw);
        let looked = math::quat_from_axis_angle([1.0, 0.0, 0.0], pitch);
        assert_quat_near(rotation(&world, root), turned);
        assert_quat_near(rotation(&world, head), looked);
        let translation = world
            .get_component_by_id_as::<TransformComponent>(head)
            .unwrap()
            .transform
            .translation;
        assert_eq!(translation, [0.0, 1.6, 0.0]);
    }

    #[test]
    fn pitching_an_avatars_head_target_keeps_its_head_mount_in_place() {
        use crate::engine::ecs::component::AvatarControlComponent;
        let mut world = World::default();
        let head = world.add_component(TransformComponent::new().with_position(0.0, 1.6, 0.0));
        let avatar = world.add_component(AvatarControlComponent::new());
        let mount = world.add_component(TransformComponent::new().with_position(0.0, -0.08, 0.12));
        world.add_child(head, avatar).unwrap();
        world.add_child(head, mount).unwrap();
        world
            .get_component_by_id_as_mut::<AvatarControlComponent>(avatar)
            .unwrap()
            .head_mount = Some(mount);
        let mount_in_parent = |world: &World| {
            let head = &world
                .get_component_by_id_as::<TransformComponent>(head)
                .unwrap()
                .transform;
            let offset = math::quat_rotate_vec3(head.rotation, [0.0, -0.08, 0.12]);
            std::array::from_fn::<f32, 3, _>(|i| head.translation[i] + offset[i])
        };
        let rest = mount_in_parent(&world);

        set_pitch(&mut world, &mut CommandQueue::new(), head, 0.6);
        let looked = mount_in_parent(&world);
        set_pitch(&mut world, &mut CommandQueue::new(), head, -0.4);
        let looked_again = mount_in_parent(&world);

        for i in 0..3 {
            assert!((looked[i] - rest[i]).abs() < 1.0e-5);
            assert!((looked_again[i] - rest[i]).abs() < 1.0e-5);
        }
        let head_y = world
            .get_component_by_id_as::<TransformComponent>(head)
            .unwrap()
            .transform
            .translation[1];
        assert!((head_y - 1.6).abs() > 1.0e-3, "the eyes swing round the mount");
    }

    #[test]
    fn rotation_disabled_keeps_translation_but_ignores_arrows() {
        let (mut world, mut system, input_id, transform) = rig(Some(
            InputTransformModeComponent::forward_z().with_rotation_disabled(),
        ));
        let mut input = InputState::default();
        press(&mut input, NamedKey::ArrowLeft);
        input.keys_down.insert(Key::Character("w".into()));

        system.process_input_with_capture(&mut world, &input, &mut CommandQueue::new(), 1.0, false);

        let transform_component = world
            .get_component_by_id_as::<TransformComponent>(transform)
            .unwrap();
        assert_eq!(transform_component.transform.rotation, [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(transform_component.transform.translation, [0.0, 0.0, -1.0]);

        let mode_id = world
            .children_of(input_id)
            .iter()
            .copied()
            .find(|child| {
                world
                    .get_component_by_id_as::<InputTransformModeComponent>(*child)
                    .is_some()
            })
            .unwrap();
        world
            .get_component_by_id_as_mut::<InputTransformModeComponent>(mode_id)
            .unwrap()
            .rotation_enabled = true;
        input.keys_pressed.clear();
        input.keys_down.remove(&Key::Character("w".into()));
        system.process_input_with_capture(&mut world, &input, &mut CommandQueue::new(), 1.0, false);
        assert_eq!(rotation(&world, transform), [0.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn translation_disabled_keeps_arrow_rotation_but_ignores_wasd() {
        let (mut world, mut system, input_id, transform) = rig(Some(
            InputTransformModeComponent::forward_z().with_fps_rotation(),
        ));
        world
            .get_component_by_id_as_mut::<InputComponent>(input_id)
            .unwrap()
            .translation_enabled = false;

        let mut input = InputState::default();
        press(&mut input, NamedKey::ArrowLeft);
        input.keys_down.insert(Key::Character("w".into()));
        system.process_input_with_capture(&mut world, &input, &mut CommandQueue::new(), 1.0, false);

        let transform_component = world
            .get_component_by_id_as::<TransformComponent>(transform)
            .unwrap();
        assert_eq!(transform_component.transform.translation, [0.0, 0.0, 0.0]);
        assert_ne!(transform_component.transform.rotation, [0.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn input_rotation_gate_keeps_translation_but_ignores_arrows() {
        let (mut world, mut system, input_id, transform) = rig(Some(
            InputTransformModeComponent::forward_z().with_fps_rotation(),
        ));
        world
            .get_component_by_id_as_mut::<InputComponent>(input_id)
            .unwrap()
            .rotation_enabled = false;

        let mut input = InputState::default();
        press(&mut input, NamedKey::ArrowLeft);
        input.keys_down.insert(Key::Character("w".into()));
        system.process_input_with_capture(&mut world, &input, &mut CommandQueue::new(), 1.0, false);

        let transform_component = world
            .get_component_by_id_as::<TransformComponent>(transform)
            .unwrap();
        assert_eq!(transform_component.transform.translation, [0.0, 0.0, -1.0]);
        assert_eq!(transform_component.transform.rotation, [0.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn ui_capture_and_disable_require_a_fresh_arrow_press() {
        let (mut world, mut system, input_id, transform) = rig(None);
        let mut input = InputState::default();
        press(&mut input, NamedKey::ArrowLeft);
        system.process_input_with_capture(&mut world, &input, &mut CommandQueue::new(), 0.1, false);
        let first = rotation(&world, transform);

        input.keys_pressed.clear();
        system.process_input_with_capture(&mut world, &input, &mut CommandQueue::new(), 0.1, true);
        system.process_input_with_capture(&mut world, &input, &mut CommandQueue::new(), 0.1, false);
        assert_quat_near(rotation(&world, transform), first);

        world
            .get_component_by_id_as_mut::<InputComponent>(input_id)
            .unwrap()
            .enabled = false;
        system.process_input_with_capture(&mut world, &input, &mut CommandQueue::new(), 0.1, false);
        world
            .get_component_by_id_as_mut::<InputComponent>(input_id)
            .unwrap()
            .enabled = true;
        system.process_input_with_capture(&mut world, &input, &mut CommandQueue::new(), 0.1, false);
        assert_quat_near(rotation(&world, transform), first);

        release(&mut input, NamedKey::ArrowLeft);
        system.process_input_with_capture(&mut world, &input, &mut CommandQueue::new(), 0.1, false);
        input.keys_released.clear();
        press(&mut input, NamedKey::ArrowLeft);
        system.process_input_with_capture(&mut world, &input, &mut CommandQueue::new(), 0.1, false);
        assert_ne!(rotation(&world, transform), first);
    }
}
