import { rocket_explosion } from "./rocket_explosion.mms"
import { sta_rocket_body } from "./sta_rocket_ammo.mms"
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

// The cut reaches 3 m; the blast pushes debris and Blastable bodies out
// to 12 m (the outer blast ring), at up to 9 m/s and 8 rad/s.
export fn apply_rocket_impact(point, amount, rotation) {
    Damage.at(point[0], point[1], point[2], 3.0, amount).blast(12.0, 9.0, 8.0)
    rocket_explosion(point, rotation)
}

// All flight acceleration and collision checks run in native fixed steps.
export fn launch_rocket(round, spec) {
    let state = { alive = true }
    let zone = Zone.sphere(0.055) { ProjectileImpact {} }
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
    let trail = exhaust_trail(toon_rocket_exhaust(
        [launch[0], launch[1], launch[2]],
        forward_of(spec.pose.rotation_quat_xyzw),
        trail_length,
        trail_radius,
        width_scale,
        flame_length,
    ), width_scale)
    let motion = Velocity {}
    let acceleration = 12.0
    if spec["fast"] { acceleration = 18.0 }
    let damage = 9.6
    let root = T {
        name = "sta_rocket_flight"
        Raycastable.disabled()
        Acceleration.local([0.0, 0.0, -acceleration]).max_speed(18.0) { motion }
    }
    root
    model.attach(nozzle)
    round.attach(zone)
    round.attach(trail)
    motion.attach(round)
    root.world_trs({ translation = spec.pose.translation rotation_quat_xyzw = spec.pose.rotation_quat_xyzw scale = [1.0, 1.0, 1.0] })
    motion.translate([0.0, 0.0, -2.5])
    let expiry = Animation.paused().length(12.0) {
        Keyframe.at(0.0) {}
        Keyframe.at(12.0) {
            state.alive = false
            root.remove_subtree()
        }
    }
    on(zone, "ProjectileHit", fn(event) {
        if !state.alive { return }
        state.alive = false
        let point = event.point
        let rotation = root.world_trs().rotation_quat_xyzw
        if spec["impact"] { spec.impact(point, damage, rotation) }
        else { apply_rocket_impact(point, damage, rotation) }
        if spec["on_hit"] != null {
            spec.on_hit({ hit_point = point normal = event.normal other_zone = event.other_zone source_tool = spec.source_tool source_user = spec.source_user projectile = root damage = damage })
        }
        expiry.pause()
        // Velocity stopped at contact, so the same flight trail lingers in place.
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
    })
    root.attach(expiry)
    expiry.play()
    return root
}

export fn rocket(spec) {
    return launch_rocket(sta_rocket_body("sta_rocket_body", spec["fast"]), spec)
}
