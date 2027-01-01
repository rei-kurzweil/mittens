//! Ground springs under bodies a Velocity moves.
//!
//! Each fixed step has two halves. `sense` finds the ground under every wheel
//! in the contact system's retained index, moves the wheels to it and draws
//! them. `support`, called as the body is integrated, turns the springs'
//! lengths into lift, pitch and roll.
//!
//! The springs push straight up, so a bump costs no forward speed. Above its
//! springs' reach a body still has its rigid contacts (a belly, bumpers).
use super::static_contact_system::StaticContactSystem;
use super::{TransformSystem, VelocitySystem};
use crate::engine::ecs::component::{
    GravityComponent, SpringComponent, TransformComponent, VelocityComponent,
};
use crate::engine::ecs::{ComponentId, IntentValue, SignalEmitter, World};
use crate::utils::math::{vec3_add, vec3_cross, vec3_len, vec3_normalize, vec3_scale, vec3_sub};

/// Where along a wheel's radius, ahead and behind, the ground is looked for.
/// The wheel's round shape over these eases it onto a kerb.
const SAMPLES: [f32; 5] = [-0.85, -0.45, 0.0, 0.45, 0.85];
/// How fast a wheel closes on the ground's height (per second, exponential):
/// the tyre's own give.
const WHEEL_RATE: f32 = 40.0;
/// The most wheel speed (m/s) the damper feels, so a kerb isn't a kick.
const MAX_WHEEL_SPEED: f32 = 1.5;
/// The last part of a wheel's rise is this many times as stiff again.
const BUMP_STOP: f32 = 3.0;
const BUMP_STOP_FROM: f32 = 0.7;
/// The fastest springs turn a body (rad/s).
const MAX_TILT_RATE: f32 = 2.5;
/// How much of its pitch and roll speed a body loses in the air, per second.
const AIR_DAMPING: f32 = 0.5;
/// Leaning further than this (the cosine of its tilt), a body is off its
/// wheels, and its rigid contacts right it.
const MIN_UPRIGHT: f32 = 0.5;
/// Under these a body on its springs is held still: speeds (m/s, rad/s) and
/// accelerations (m/s^2, rad/s^2).
const REST_SPEED: f32 = 0.02;
const REST_ACCELERATION: f32 = 0.25;
/// Wheel movement (m) too small to draw.
const DRAW_STEP: f32 = 5.0e-4;

#[derive(Debug, Clone, Copy)]
struct Wheel {
    velocity: ComponentId,
    /// World position of the wheel's centre at rest on this body.
    rest: [f32; 3],
    /// World height of its centre now, and how fast that changes.
    hub: f32,
    hub_speed: f32,
    rise: f32,
    frequency: f32,
    damping: f32,
    /// The ground's friction, while the wheel is on it.
    ground: Option<f32>,
}

/// What a body's springs did to it this step.
#[derive(Debug, Clone, Copy)]
pub(super) struct Support {
    pub on_ground: bool,
    /// World angular velocity (pitch and roll).
    pub tilt: [f32; 3],
    /// World velocity of the body's origin from tilting about its springs'
    /// centre rather than about that origin.
    pub swing: [f32; 3],
}

#[derive(Debug, Default)]
pub(super) struct SpringSystem {
    wheels: Vec<Wheel>,
    ids: Vec<ComponentId>,
    stack: Vec<usize>,
    found: Vec<usize>,
}

impl SpringSystem {
    /// Put every sprung body's wheels on the ground, ahead of its step.
    pub(super) fn sense(
        &mut self,
        world: &mut World,
        contacts: &mut StaticContactSystem,
        emit: &mut dyn SignalEmitter,
        dt: f32,
    ) {
        self.wheels.clear();
        self.ids.clear();
        self.ids.extend(world.ids_of::<SpringComponent>());
        if self.ids.is_empty() {
            return;
        }
        // In step with the last contact pass: takes in only what moved since.
        contacts.sync_index(world);
        let ids = std::mem::take(&mut self.ids);
        for &id in &ids {
            let wheel = self.sense_wheel(world, contacts, id, dt);
            let Some(spring) = world.get_component_by_id_as_mut::<SpringComponent>(id) else {
                continue;
            };
            spring.hub = wheel.map(|wheel| wheel.hub);
            let travel = wheel.map_or(0.0, |wheel| wheel.hub - wheel.rest[1]);
            if let Some(drawing) = &mut spring.drawing
                && ((travel - drawing.shown).abs() > DRAW_STEP
                    || (wheel.is_none() && drawing.shown != 0.0))
            {
                drawing.shown = travel;
                let drawing = *drawing;
                let stretch = ((drawing.length - travel) / drawing.length).max(0.05);
                place(emit, drawing.wheel, [0.0, travel, 0.0], [1.0; 3]);
                place(emit, drawing.coil, [0.0; 3], [1.0, stretch, 1.0]);
            }
            self.wheels.extend(wheel);
        }
        self.ids = ids;
    }

    /// The wheel's place on the ground below it, or None while its body isn't
    /// sprung: moved by something else, without gravity, or on its side.
    fn sense_wheel(
        &mut self,
        world: &World,
        contacts: &StaticContactSystem,
        id: ComponentId,
        dt: f32,
    ) -> Option<Wheel> {
        let spring = world.get_component_by_id_as::<SpringComponent>(id)?;
        let mut cursor = world.parent_of(id);
        let velocity = loop {
            let ancestor = cursor?;
            if let Some(velocity) = world.get_component_by_id_as::<VelocityComponent>(ancestor) {
                break velocity.enabled.then_some(ancestor)?;
            }
            cursor = world.parent_of(ancestor);
        };
        VelocitySystem::gravity_provider(world, velocity)
            .and_then(|provider| world.get_component_by_id_as::<GravityComponent>(provider))
            .filter(|gravity| gravity.enabled && gravity.coefficient > 0.0)?;
        let body = VelocitySystem::driven_transform(world, velocity).ok()?;
        let (forward, _) = heading(world, body)?;
        let rest = TransformSystem::world_position(world, id)?;
        let radius = spring.radius;
        // Ground from the wheel's lowest reach up to the highest it can climb.
        let low = rest[1] - spring.drop - radius;
        let high = rest[1] + spring.rise;
        let (middle, margin) = ((low + high) * 0.5, (high - low) * 0.5);
        let index = contacts.index();
        index.query(
            [rest[0] - radius, low, rest[2] - radius],
            [rest[0] + radius, high, rest[2] + radius],
            &mut self.stack,
            &mut self.found,
        );
        let mut best: Option<(f32, f32)> = None;
        for &candidate in &self.found {
            let surface = index.surface(candidate);
            if below(world, surface.zone, body) {
                continue;
            }
            for sample in SAMPLES {
                let along = sample * radius;
                let sole = vec3_add([rest[0], low, rest[2]], vec3_scale(forward, along));
                let center = [sole[0], high + 1.0e-3, sole[2]];
                let Some(top) = surface.flat_support(sole, center, middle, margin) else {
                    continue;
                };
                let hub = top + (radius * radius - along * along).sqrt();
                if best.is_none_or(|(highest, _)| hub > highest) {
                    best = Some((hub, surface.friction));
                }
            }
        }
        let lowest = rest[1] - spring.drop;
        let ground = best.filter(|&(hub, _)| hub >= lowest);
        let target = ground.map_or(lowest, |(hub, _)| hub.min(high));
        let (hub, hub_speed) = match spring.hub {
            Some(last) => {
                let eased = last + (target - last) * (1.0 - (-WHEEL_RATE * dt).exp());
                // Ease the last hundredth of a millimetre away: a body at
                // rest keeps its wheels exactly where they are.
                let hub = if (target - eased).abs() < 1.0e-5 { target } else { eased };
                let hub = hub.clamp(lowest, high);
                (hub, (hub - last) / dt)
            }
            None => (target, 0.0),
        };
        Some(Wheel {
            velocity,
            rest,
            hub,
            hub_speed: hub_speed.clamp(-MAX_WHEEL_SPEED, MAX_WHEEL_SPEED),
            rise: spring.rise,
            frequency: spring.frequency,
            damping: spring.damping,
            ground: ground.map(|(_, friction)| friction),
        })
    }

    /// Push `velocity`'s body with its springs. `linear` is its world
    /// velocity at the springs' centre with this step's `gravity` (m/s^2)
    /// already in it. None: it has no springs in use.
    pub(super) fn support(
        &self,
        world: &mut World,
        velocity: ComponentId,
        body: ComponentId,
        gravity: f32,
        linear: &mut [f32; 3],
        dt: f32,
    ) -> Option<Support> {
        let wheels = || self.wheels.iter().filter(move |wheel| wheel.velocity == velocity);
        let count = wheels().count() as f32;
        if count == 0.0 {
            return None;
        }
        let (forward, right) = heading(world, body)?;
        let origin = TransformSystem::world_position(world, body)?;
        let center = vec3_scale(
            wheels().fold([0.0; 3], |sum, wheel| vec3_add(sum, wheel.rest)),
            1.0 / count,
        );
        let lever = |wheel: &Wheel| {
            let offset = vec3_sub(wheel.rest, center);
            (flat_dot(offset, forward), flat_dot(offset, right))
        };
        let state = world.get_component_by_id_as::<VelocityComponent>(velocity)?;
        let [mut pitch, mut roll] = state.spring_tilt;
        let climb = linear[1] + gravity * dt;
        let (mut lift, mut pitching, mut rolling) = (0.0f32, 0.0f32, 0.0f32);
        let (mut pitch_size, mut roll_size, mut friction) = (0.0f32, 0.0f32, 0.0f32);
        let mut grounded = 0.0f32;
        for wheel in wheels() {
            let (ahead, side) = lever(wheel);
            pitch_size += ahead * ahead;
            roll_size += side * side;
            let Some(ground) = wheel.ground else {
                continue;
            };
            grounded += 1.0;
            friction += ground;
            let omega = std::f32::consts::TAU * wheel.frequency;
            let squeeze = wheel.hub - wheel.rest[1];
            let past = (squeeze - BUMP_STOP_FROM * wheel.rise).max(0.0);
            let mount_speed = climb + ahead * pitch - side * roll;
            // Per unit mass; a spring pushes and never pulls.
            let push = (gravity
                + omega * omega * (squeeze + BUMP_STOP * past)
                + 2.0 * wheel.damping * omega * (wheel.hub_speed - mount_speed))
                .max(0.0);
            lift += push;
            pitching += push * ahead;
            rolling -= push * side;
        }
        // The mass is spread as the wheels are, so the body pitches and rolls
        // at the rate it bounces.
        let lift = lift / count;
        let pitching = if pitch_size > 1.0e-4 { pitching / pitch_size } else { 0.0 };
        let rolling = if roll_size > 1.0e-4 { rolling / roll_size } else { 0.0 };
        let on_ground = grounded > 0.0;
        if on_ground {
            linear[1] += lift * dt;
            pitch += pitching * dt;
            roll += rolling * dt;
            // The tyres' grip on the ground under the body's weight, as its
            // rigid contact had: never more than stops it.
            let speed = linear[0].hypot(linear[2]);
            if speed > 0.0 {
                let grip = friction / grounded * lift.min(gravity) * dt;
                let kept = (1.0 - grip / speed).max(0.0);
                linear[0] *= kept;
                linear[2] *= kept;
            }
        } else {
            let kept = (-AIR_DAMPING * dt).exp();
            pitch *= kept;
            roll *= kept;
        }
        let still = grounded == count
            && vec3_len(*linear) < REST_SPEED
            && pitch.abs().max(roll.abs()) < REST_SPEED
            && (lift - gravity).abs().max(pitching.abs()).max(rolling.abs()) < REST_ACCELERATION
            && wheels().all(|wheel| wheel.hub_speed.abs() < REST_SPEED);
        if still {
            *linear = [0.0; 3];
            (pitch, roll) = (0.0, 0.0);
        }
        pitch = pitch.clamp(-MAX_TILT_RATE, MAX_TILT_RATE);
        roll = roll.clamp(-MAX_TILT_RATE, MAX_TILT_RATE);
        world
            .get_component_by_id_as_mut::<VelocityComponent>(velocity)?
            .spring_tilt = [pitch, roll];
        let tilt = vec3_add(vec3_scale(right, pitch), vec3_scale(forward, roll));
        Some(Support {
            on_ground,
            tilt,
            swing: vec3_cross(tilt, vec3_sub(origin, center)),
        })
    }
}

fn place(emit: &mut dyn SignalEmitter, id: ComponentId, translation: [f32; 3], scale: [f32; 3]) {
    emit.push_intent_now(
        id,
        IntentValue::UpdateTransform {
            component_id: id,
            translation,
            rotation_quat_xyzw: [0.0, 0.0, 0.0, 1.0],
            scale,
        },
    );
}

fn flat_dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[2] * b[2]
}

/// A body's level forward (its -Z) and right, while it is upright enough.
fn heading(world: &World, body: ComponentId) -> Option<([f32; 3], [f32; 3])> {
    let model = world
        .get_component_by_id_as::<TransformComponent>(body)?
        .transform
        .matrix_world();
    let up = vec3_normalize([model[1][0], model[1][1], model[1][2]]);
    let flat = [-model[2][0], 0.0, -model[2][2]];
    let length = vec3_len(flat);
    if !(up[1] > MIN_UPRIGHT) || !(length > 1.0e-6) {
        return None;
    }
    let forward = vec3_scale(flat, 1.0 / length);
    Some((forward, [-forward[2], 0.0, forward[0]]))
}

/// Whether `id` is `root` or under it.
fn below(world: &World, id: ComponentId, root: ComponentId) -> bool {
    let mut cursor = Some(id);
    while let Some(id) = cursor {
        if id == root {
            return true;
        }
        cursor = world.parent_of(id);
    }
    false
}
