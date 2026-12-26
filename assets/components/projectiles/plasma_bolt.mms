// A plasma bolt: a fast, accelerating projectile drawn as 12 additive
// gaussian splats. The front (a white core, then a light cyan one) leads;
// ten translucent cyan streaks trail at their own lag, offset across the
// flight line, lengthening as the bolt speeds up. Only the front carries a
// hit sensor; on a hit the whole bolt goes, the damage lands at the contact
// and a plasma_explosion splashes across the surface, sprayed along the
// bolt's direction. The world damage dents rather than holes: it cuts a
// flattened sphere, DAMAGE_RADIUS across the surface but only DENT_DEPTH
// into it (pistols and rockets cut round ones).
//
// Motion is native (Velocity under Acceleration, as rocket.mms). The speed
// curve is fixed, so the trail's shape is a function of time since launch:
// one clip sets every splat's offset and stretch each TRAIL_STEP, and a
// linear Transition per splat tweens between keyframes. Nothing runs per
// frame in MMS.
import { f32, str, vec3 } from "types"
import { gaussian_glow_material, glow_line, glow_point, keep_shared } from "../materials/glow_splat.mms"
import { launch_motion } from "./inherited_velocity.mms"
import { plasma_explosion, plasma_splash_rotation } from "./plasma_explosion.mms"

let START_SPEED = 12.0
let ACCELERATION = 70.0
let MAX_SPEED = 48.0
let LIFETIME_SECONDS = 3.0
let HIT_RADIUS = 0.06
// World damage (Destroyable): a pistol single shot does 3.0.
export let PLASMA_DAMAGE: f32 = 4.0
// A third as deep as it is across: the flattest a cut gets.
let DAMAGE_RADIUS = 0.30
let DENT_DEPTH = 0.10
// What a bolt does to a player or a Mitten, from any plasma gun (the
// hand-held rifle and the mounted cannon alike): mostly shield. While a
// shield is charged it takes PLASMA_SHIELD integrity (of 100; a pistol hit
// is 7 to 14, see machine_pistol_shield_damage); otherwise health takes
// PLASMA_HEALTH (of 10; a pistol hit is 1.3 to 1.56, see LASER_HEALTH).
export let PLASMA_HEALTH: f32 = 0.5
export let PLASMA_SHIELD: f32 = 20.0
let TRAIL_STEP = 0.05
let BEATS_PER_SECOND = 2.0

let WHITE = [1.0, 1.0, 1.0]
let LIGHT_CYAN = [0.72, 1.0, 1.0]
let CYAN = [0.3, 0.88, 1.0]
// Each splat: colour, alpha, lag (seconds of travel behind the front),
// length (0: round), radius, offset across the flight line, and stretch
// (extra length at top speed, as a multiple).
let PARTS = [
    { color = WHITE alpha = 1.0 lag = 0.0 length = 0.0 radius = 0.055 x = 0.0 y = 0.0 stretch = 0.0 },
    { color = LIGHT_CYAN alpha = 0.9 lag = 0.003 length = 0.0 radius = 0.075 x = 0.0 y = 0.0 stretch = 0.0 },
    { color = CYAN alpha = 0.6 lag = 0.006 length = 0.10 radius = 0.035 x = 0.012 y = -0.008 stretch = 1.5 },
    { color = CYAN alpha = 0.55 lag = 0.009 length = 0.12 radius = 0.03 x = -0.015 y = 0.01 stretch = 1.6 },
    { color = CYAN alpha = 0.5 lag = 0.012 length = 0.14 radius = 0.03 x = 0.006 y = 0.018 stretch = 1.8 },
    { color = CYAN alpha = 0.45 lag = 0.016 length = 0.16 radius = 0.028 x = -0.02 y = -0.012 stretch = 2.0 },
    { color = CYAN alpha = 0.42 lag = 0.020 length = 0.18 radius = 0.026 x = 0.022 y = 0.004 stretch = 2.2 },
    { color = CYAN alpha = 0.38 lag = 0.025 length = 0.20 radius = 0.024 x = -0.008 y = 0.024 stretch = 2.4 },
    { color = CYAN alpha = 0.34 lag = 0.030 length = 0.22 radius = 0.022 x = 0.018 y = -0.022 stretch = 2.6 },
    { color = CYAN alpha = 0.3 lag = 0.036 length = 0.24 radius = 0.02 x = -0.026 y = -0.004 stretch = 2.8 },
    { color = CYAN alpha = 0.26 lag = 0.043 length = 0.26 radius = 0.018 x = 0.03 y = 0.016 stretch = 3.0 },
    { color = CYAN alpha = 0.22 lag = 0.050 length = 0.28 radius = 0.016 x = -0.004 y = -0.03 stretch = 3.2 },
]

let shared = { material = null }
fn bolt_material() -> any {
    if !shared.material { shared.material = keep_shared(gaussian_glow_material(2.2)) }
    return shared.material
}

fn speed_at(seconds: f32) -> f32 {
    let speed = START_SPEED + ACCELERATION * seconds
    if speed > MAX_SPEED { speed = MAX_SPEED }
    return speed
}

// A rotated vector: q is [x, y, z, w].
fn rotate(q: any, v: vec3) -> any {
    let t = [2.0 * (q[1] * v[2] - q[2] * v[1]), 2.0 * (q[2] * v[0] - q[0] * v[2]), 2.0 * (q[0] * v[1] - q[1] * v[0])]
    return [v[0] + q[3] * t[0] + q[1] * t[2] - q[2] * t[1],
        v[1] + q[3] * t[1] + q[2] * t[0] - q[0] * t[2],
        v[2] + q[3] * t[2] + q[0] * t[1] - q[1] * t[0]]
}

// rotation: the splash frame (plasma_splash_rotation); null splashes
// straight up. Impacts shared with oriented = true carry it to the peer.
// The splash alone, for hits that shouldn't damage the world.
export fn show_plasma_impact(point: vec3, rotation: any) {
    plasma_explosion(point, rotation)
}

// Damage and the splash at a hit, on whichever peer applies it. The splash
// frame's +Z is the surface normal, which the dent is squashed along.
export fn apply_plasma_impact(point: vec3, amount: f32, rotation: any) {
    if rotation {
        let n = rotate(rotation, [0.0, 0.0, 1.0])
        Damage.at(point[0], point[1], point[2], DAMAGE_RADIUS, amount).dent(n[0], n[1], n[2], DENT_DEPTH)
    } else {
        Damage.at(point[0], point[1], point[2], DAMAGE_RADIUS, amount)
    }
    plasma_explosion(point, rotation)
}

// One splat of the bolt. A slide node carries the offset and stretch (its Z
// is the flight line; forward is -Z, so lag is +Z); a linear Transition
// tweens it between keyframes.
fn bolt_part(part: any, index: f32) -> any {
    let rgba = [part.color[0], part.color[1], part.color[2], part.alpha]
    let tween = TRAIL_STEP * BEATS_PER_SECOND
    if part.length <= 0.0 {
        return T.position(part.x, part.y, 0.0) {
            name = "plasma_bolt_part_" + index
            Transition { duration_beats(tween) linear() replace_same_target() }
            glow_point(part.radius, rgba)
        }
    }
    return T.position(part.x, part.y, 0.0) {
        name = "plasma_bolt_part_" + index
        Transition { duration_beats(tween) linear() replace_same_target() }
        // Turned so the segment (local X) lies along the flight line.
        T.rotation(0.0, Math.pi / 2.0, 0.0) { glow_line(part.length, part.radius, rgba) }
    }
}

// spec: { pose (muzzle world TRS; flies along its -Z), impact(point, amount,
// rotation) to apply or share a hit (default apply_plasma_impact), on_hit(hit),
// source_tool, source_user, source_velocity (the gun's carrier_velocity(),
// added to the bolt's own), ghost (a copy of a peer's bolt: it only shows) }.
// A bolt sets off a rocket it meets in flight. Returns the bolt's root.
export fn launch_plasma_bolt(spec: any) -> any {
    let state = { alive = true }
    let zone = Zone.sphere(HIT_RADIUS) { ProjectileImpact {} }
    let material = bolt_material()
    let parts = []
    for i in range(len(PARTS)) {
        // Bind with let so the part is built and can be moved later.
        let built = bolt_part(PARTS[i], i)
        parts.push(built)
    }
    // The trail at `seconds` after launch: lag behind the front at the
    // current speed, and stretch with it.
    fn trail_at(seconds: f32) {
        let speed = speed_at(seconds)
        for i in range(len(PARTS)) {
            let part = PARTS[i]
            let stretch = 1.0 + part.stretch * speed / MAX_SPEED
            parts[i].update_transform([part.x, part.y, part.lag * speed], [0.0, 0.0, 0.0], [1.0, 1.0, stretch])
        }
    }
    let beats = BEATS_PER_SECOND
    let shape = Animation.paused().length(10.0 * TRAIL_STEP * beats) {
        name = "plasma_bolt_trail"
        Keyframe.at(0.0) { trail_at(0.0) }
        Keyframe.at(TRAIL_STEP * beats) { trail_at(TRAIL_STEP) }
        Keyframe.at(2.0 * TRAIL_STEP * beats) { trail_at(2.0 * TRAIL_STEP) }
        Keyframe.at(3.0 * TRAIL_STEP * beats) { trail_at(3.0 * TRAIL_STEP) }
        Keyframe.at(4.0 * TRAIL_STEP * beats) { trail_at(4.0 * TRAIL_STEP) }
        Keyframe.at(5.0 * TRAIL_STEP * beats) { trail_at(5.0 * TRAIL_STEP) }
        Keyframe.at(6.0 * TRAIL_STEP * beats) { trail_at(6.0 * TRAIL_STEP) }
        Keyframe.at(7.0 * TRAIL_STEP * beats) { trail_at(7.0 * TRAIL_STEP) }
        Keyframe.at(8.0 * TRAIL_STEP * beats) { trail_at(8.0 * TRAIL_STEP) }
        Keyframe.at(9.0 * TRAIL_STEP * beats) { trail_at(9.0 * TRAIL_STEP) }
        Keyframe.at(10.0 * TRAIL_STEP * beats) { trail_at(10.0 * TRAIL_STEP) }
    }
    let head = T {
        name = "plasma_bolt_head"
        material
        zone
        for part in parts { part }
        shape
    }
    let start = launch_motion(spec.pose.rotation_quat_xyzw, spec["source_velocity"], START_SPEED, MAX_SPEED)
    let motion = Velocity {}
    let root = T {
        name = "plasma_bolt"
        Raycastable.disabled()
        Acceleration.local([0.0, 0.0, -ACCELERATION]).max_speed(start.max_speed) { motion }
    }
    root
    motion.attach(head)
    root.world_trs({ translation = spec.pose.translation rotation_quat_xyzw = spec.pose.rotation_quat_xyzw scale = [1.0, 1.0, 1.0] })
    motion.translate(start.local)
    shape.play()
    let expiry = Animation.paused().length(LIFETIME_SECONDS * beats) {
        Keyframe.at(0.0) {}
        Keyframe.at(LIFETIME_SECONDS * beats) {
            if state.alive {
                state.alive = false
                root.remove_subtree()
            }
        }
    }
    root.attach(expiry)
    expiry.play()
    on(zone, "ProjectileHit", fn(event) {
        if !state.alive { return }
        state.alive = false
        let point = event.point
        // The splash sprays along the bolt's heading across the surface.
        let heading = rotate(root.world_trs().rotation_quat_xyzw, [0.0, 0.0, -1.0])
        let rotation = plasma_splash_rotation(event.normal, heading)
        if spec["impact"] != null { spec.impact(point, PLASMA_DAMAGE, rotation) }
        else { apply_plasma_impact(point, PLASMA_DAMAGE, rotation) }
        let shot_down = null
        if spec["ghost"] != true && event.other_zone.is_alive() { shot_down = event.other_zone["shot_down"] }
        if spec["on_hit"] != null {
            spec.on_hit({ hit_point = point normal = event.normal other_zone = event.other_zone
                source_tool = spec["source_tool"] source_user = spec["source_user"] projectile = root damage = PLASMA_DAMAGE })
        }
        if shot_down != null { shot_down() }
        expiry.pause()
        root.remove_subtree()
    })
    return root
}
