import { vec3 } from "types"
import { rocket_blast, sta_rocket_damage, track_flight, blast_from } from "./rocket_explosion.mms"
import { sta_rocket_body } from "./sta_rocket_ammo.mms"
import { launch_motion } from "./inherited_velocity.mms"
import { rocket_flame } from "./rocket_exhaust.mms"
import { toon_rocket_exhaust } from "../materials/toon_rocket_exhaust.mms"

let trail_length = 3.0
// Leave room for the original ribbon's full lateral sway.
let trail_radius = 0.75
// The recentered GLB's rear face ends at z=0.17875 with a diameter of 0.0385.
let nozzle_z = 0.18

// World direction of local -Z, the rocket's flight axis.
fn forward_of(q) {
    let x = q[0]
    let y = q[1]
    let z = q[2]
    let w = q[3]
    return [-2.0 * (x * z + w * y), -2.0 * (y * z - w * x), -(1.0 - 2.0 * (x * x + y * y))]
}

// The capsule's +Y cap points toward the nozzle. Its profile is visible from
// behind the rocket as well as from the side of the flight line.
fn exhaust_trail(material, width_scale) {
    return T.position(0.0, 0.0, nozzle_z + trail_length * 0.5) {
        name = "sta_rocket_trail"
        T.rotation(-Math.pi / 2.0, 0.0, 0.0).scale(width_scale, 1.0, width_scale) {
            R.capsule_y(trail_radius, trail_length * 0.5 - trail_radius) {
                material C.rgba(1.0, 1.0, 1.0, 0.95)
            }
        }
    }
}

// See rocket_blast for the cut and blast reach.
export fn apply_rocket_impact(point, amount, rotation) {
    rocket_blast(point, amount, rotation)
}

// The exhaust hides smoke still behind the launcher by the launch line. A
// rocket fired from something moving drifts off that line, so its smoke
// grows out of the nozzle instead, over about the time it takes to fly the
// smoke's length.
let GROW_BEATS = 1.0
fn growing(trail: any) -> any {
    let grow = T.position(0.0, 0.0, nozzle_z).scale(1.0, 1.0, 0.02) {
        name = "sta_rocket_trail_growth"
        Transition { duration_beats(GROW_BEATS) linear() replace_same_target() }
        T.position(0.0, 0.0, -nozzle_z) { trail }
    }
    return grow
}

// A flying rocket can be shot down: a pistol's ray, a plasma bolt or another
// rocket within this radius (35 cm across), or another blast, sets it off
// where it is. One hit does it, from ARMING_SECONDS after launch, so it
// doesn't go up in its shooter's face.
let TARGET_RADIUS = 0.175
let ARMING_SECONDS = 0.2

// All flight acceleration and collision checks run in native fixed steps.
// spec.source_velocity: the launcher's carrier_velocity(), added to the
// rocket's own. Returns the rocket's root; root.flight is its flight, a table
// that outlives it: { flying(), armed(), flight_point(), land(),
// shoot_down(), source, damage }. land() ends the flight without a hit
// (a peer's copy, once the shooter's rocket has landed); shoot_down() sets it
// off in the air. spec.impact(point, damage, rotation, flight) applies or
// shares its hit. spec.ghost: a copy of a peer's rocket, which decides nothing;
// shot here, it ends and calls spec.shot_down(point, damage, rotation, flight).
export fn launch_rocket(round, spec) {
    let state = { alive = true armed = false body = null }
    let ghost = spec["ghost"] == true
    let zone = Zone.sphere(0.055) { ProjectileImpact.target(TARGET_RADIUS) {} }
    let model = round.query("[name='sta_rocket_model']")
    model.set_fast(spec["fast"])
    let nozzle = rocket_flame("sta_rocket_nozzle", nozzle_z, 1.0)
    let launch = spec.pose.translation
    let width_scale = 1.0
    let flame_length = 0.0
    if spec["launcher_exhaust"] {
        width_scale = 3.0
        flame_length = 0.9
    }
    let start = launch_motion(spec.pose.rotation_quat_xyzw, spec["source_velocity"], 2.5, 18.0)
    let drift = 0.0
    if start.inherited { drift = 1.0 }
    let trail = exhaust_trail(toon_rocket_exhaust(
        [launch[0], launch[1], launch[2]],
        forward_of(spec.pose.rotation_quat_xyzw),
        trail_length,
        trail_radius,
        width_scale,
        flame_length,
        drift,
    ), width_scale)
    let motion = Velocity {}
    let acceleration = 12.0
    if spec["fast"] { acceleration = 18.0 }
    let damage = sta_rocket_damage(spec["fast"])
    let root = T {
        name = "sta_rocket_flight"
        Raycastable.disabled()
        Acceleration.local([0.0, 0.0, -acceleration]).max_speed(start.max_speed) { motion }
    }
    root
    model.attach(nozzle)
    round.attach(zone)
    let plume = null
    if start.inherited {
        plume = growing(trail)
        round.attach(plume)
    } else { round.attach(trail) }
    motion.attach(round)
    root.world_trs({ translation = spec.pose.translation rotation_quat_xyzw = spec.pose.rotation_quat_xyzw scale = [1.0, 1.0, 1.0] })
    motion.translate(start.local)
    if plume { plume.update_transform([0.0, 0.0, nozzle_z], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0]) }
    // What rays hit: attached once armed.
    fn arm() {
        if state.armed || !state.alive { return }
        state.armed = true
        let body = Zone.sphere(TARGET_RADIUS) { name = "sta_rocket_target" Raycastable.enabled() }
        body.shot_down = root.flight.shoot_down
        state.body = body
        round.attach(body)
    }
    let expiry = Animation.paused().length(12.0) {
        Keyframe.at(0.0) {}
        Keyframe.at(ARMING_SECONDS * 2.0) { arm() }
        Keyframe.at(12.0) {
            state.alive = false
            root.remove_subtree()
        }
    }
    fn end_flight() {
        expiry.pause()
        // Nothing left to hit while the smoke fades.
        zone.remove_subtree()
        if state.body { state.body.remove_subtree() state.body = null }
        model.remove_subtree()
        let fade_beats = 1.0
        if spec["linger_trail"] { fade_beats = 2.0 }
        let fade = Animation.paused().length(fade_beats) {
            Keyframe.at(fade_beats * 0.25) { trail.set_color([1.0, 1.0, 1.0, 0.7]) }
            Keyframe.at(fade_beats * 0.5) { trail.set_color([1.0, 1.0, 1.0, 0.45]) }
            Keyframe.at(fade_beats * 0.75) { trail.set_color([1.0, 1.0, 1.0, 0.2]) }
            Keyframe.at(fade_beats) { root.remove_subtree() }
        }
        root.attach(fade)
        fade.play()
    }
    let flight = { source = spec["source_tool"] damage = damage }
    flight.flying = fn() -> bool { return state.alive && root.is_alive() }
    flight.armed = fn() -> bool { return state.armed }
    // Where it is in flight (root stays at the launch pose).
    flight.flight_point = fn() -> vec3 { return round.world_trs().translation }
    flight.land = fn() {
        if !state.alive { return }
        state.alive = false
        // Off its Velocity, where it is, so the smoke lingers in place.
        root.attach(round)
        motion.remove_subtree()
        end_flight()
    }
    fn strike(point: vec3, rotation: any) {
        blast_from(spec["source_tool"], fn() {
            if spec["impact"] { spec.impact(point, damage, rotation, flight) }
            else { apply_rocket_impact(point, damage, rotation) }
        })
    }
    flight.shoot_down = fn() {
        if !state.alive || !state.armed { return }
        let point = flight.flight_point()
        let rotation = root.world_trs().rotation_quat_xyzw
        flight.land()
        if ghost {
            if spec["shot_down"] { spec.shot_down(point, damage, rotation, flight) }
            return
        }
        strike(point, rotation)
    }
    root.flight = flight
    // What another projectile's hit on this one calls.
    zone.shot_down = flight.shoot_down
    if !ghost { track_flight(flight) }
    on(zone, "ProjectileHit", fn(event) {
        if !state.alive { return }
        state.alive = false
        let point = event.point
        let rotation = root.world_trs().rotation_quat_xyzw
        // A rocket it ran into goes up with it (read before the blast, which
        // may end that one first; its zone is gone by on_hit).
        let other_zone = event.other_zone
        let other_shot_down = null
        if !ghost && other_zone.is_alive() { other_shot_down = other_zone["shot_down"] }
        if other_shot_down != null { other_zone = null }
        strike(point, rotation)
        if other_shot_down != null { other_shot_down() }
        if spec["on_hit"] != null {
            spec.on_hit({ hit_point = point normal = event.normal other_zone = other_zone source_tool = spec.source_tool source_user = spec.source_user projectile = root damage = damage })
        }
        // Velocity stopped at contact, so the same flight trail lingers in place.
        end_flight()
    })
    root.attach(expiry)
    expiry.play()
    return root
}

export fn rocket(spec) {
    return launch_rocket(sta_rocket_body("sta_rocket_body", spec["fast"]), spec)
}
