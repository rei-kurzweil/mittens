// A plasma bolt's impact: a bright white-cyan pop at the contact, a ring of
// thick cyan streaks splashing out flat across the surface, and a fan of
// longer streaks sprayed onward along it, the way the bolt was travelling,
// lifted a little off the surface. Glow splats only, on shared materials,
// from a small pool (as rocket explosions), so a hit builds nothing.
//
// The splash frame is a rotation: local +Z is the surface normal and local
// +X the bolt's direction along the surface (plasma_splash_rotation). It
// travels with the hit through shared_impact's oriented samples, so both
// peers spray the same way.
import { f32, vec3 } from "types"
import { gaussian_glow_material, glow_point, keep_shared } from "../materials/glow_splat.mms"
import { glow_burst } from "../materials/glow_burst.mms"

let POOL_SIZE = 6
let SECONDS = 0.32
let BEATS_PER_SECOND = 2.0
let CYAN = [0.3, 0.88, 1.0]
let POP = [0.8, 1.0, 1.0]
// How far the spray fan rises off the surface (radians).
let FAN_LIFT = 0.28

let shared = { pop = null instances = [] next = 0 }
fn pop_material() -> any {
    if !shared.pop { shared.pop = keep_shared(gaussian_glow_material(2.6)) }
    return shared.pop
}

fn normalize(v: vec3) -> any {
    let length = Math.sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2])
    if length < 0.000001 { return null }
    return [v[0] / length, v[1] / length, v[2] / length]
}

fn cross(a: vec3, b: vec3) -> any {
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

// The rotation whose columns are x, y and z (orthonormal), as [x, y, z, w].
fn basis_quaternion(x: vec3, y: vec3, z: vec3) -> any {
    let trace = x[0] + y[1] + z[2]
    if trace > 0.0 {
        let s = Math.sqrt(trace + 1.0) * 2.0
        return [(y[2] - z[1]) / s, (z[0] - x[2]) / s, (x[1] - y[0]) / s, 0.25 * s]
    }
    if x[0] > y[1] && x[0] > z[2] {
        let s = Math.sqrt(1.0 + x[0] - y[1] - z[2]) * 2.0
        return [0.25 * s, (y[0] + x[1]) / s, (z[0] + x[2]) / s, (y[2] - z[1]) / s]
    }
    if y[1] > z[2] {
        let s = Math.sqrt(1.0 + y[1] - x[0] - z[2]) * 2.0
        return [(y[0] + x[1]) / s, 0.25 * s, (z[1] + y[2]) / s, (z[0] - x[2]) / s]
    }
    let s = Math.sqrt(1.0 + z[2] - x[0] - y[1]) * 2.0
    return [(z[0] + x[2]) / s, (z[1] + y[2]) / s, 0.25 * s, (x[1] - y[0]) / s]
}

// The splash frame for a bolt travelling along `direction` into a surface
// with `normal` (either may be null: then straight up, and any heading).
export fn plasma_splash_rotation(normal: any, direction: any) -> any {
    let n = null
    if normal { n = normalize(normal) }
    if !n { n = [0.0, 1.0, 0.0] }
    let d = null
    if direction { d = normalize(direction) }
    // The normal faces back toward the bolt.
    if d && d[0] * n[0] + d[1] * n[1] + d[2] * n[2] > 0.0 { n = [-n[0], -n[1], -n[2]] }
    // Along the surface: the bolt's direction with the normal part removed.
    let x = null
    if d {
        let along = d[0] * n[0] + d[1] * n[1] + d[2] * n[2]
        x = normalize([d[0] - n[0] * along, d[1] - n[1] * along, d[2] - n[2] * along])
    }
    if !x {
        // Head-on (or unknown): any direction across the normal.
        let helper = [1.0, 0.0, 0.0]
        if Math.abs(n[0]) > 0.9 { helper = [0.0, 0.0, 1.0] }
        x = normalize(cross(helper, n))
    }
    let y = cross(n, x)
    return basis_quaternion(x, y, n)
}

fn instance(index: f32) -> any {
    let label = "plasma_explosion_" + index
    let bps = BEATS_PER_SECOND
    // A flat splash: thick streaks running out across the surface.
    let ring = glow_burst({
        name = label + "_ring" shape = "ring" color = CYAN intensity = 2.4
        count = 9 min_count = 7 start = 0.03 end = 0.34 length = 0.12 radius = 0.045 stretch = 2.2
        seconds = SECONDS beats_per_second = bps seed = index * 7.0
    })
    // The spray: longer streaks thrown onward along the bolt's path.
    let spray = glow_burst({
        name = label + "_spray" shape = "fan" spread = 0.75 color = CYAN intensity = 2.8
        count = 7 min_count = 6 start = 0.06 end = 0.75 length = 0.16 radius = 0.05 stretch = 2.8
        seconds = SECONDS beats_per_second = bps seed = index * 7.0 + 3.0
    })
    let pop_glow = pop_material()
    let pop = T.scale(0.0, 0.0, 0.0) {
        name = label + "_pop"
        pop_glow
        glow_point(0.16, [POP[0], POP[1], POP[2], 1.0])
    }
    let pop_parts = pop.query_all("renderable")
    fn pop_at(progress: f32) {
        pop.set_rendered(true)
        let s = 0.6 + 0.9 * progress
        pop.update_transform([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [s, s, s])
        for part in pop_parts { part.set_color([POP[0], POP[1], POP[2], 1.0 - progress]) }
    }
    fn pop_hide() {
        pop.update_transform([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 0.0])
        pop.set_rendered(false)
    }
    pop.set_rendered(false)
    // The pop is quicker than the streaks.
    let pop_seconds = SECONDS * 0.5
    let step = pop_seconds / 4.0
    let pop_clip = Animation.paused().length(pop_seconds * bps) {
        name = label + "_pop_clip"
        Keyframe.at(0.0) { pop_at(0.0) }
        Keyframe.at(step * bps) { pop_at(0.25) }
        Keyframe.at(2.0 * step * bps) { pop_at(0.5) }
        Keyframe.at(3.0 * step * bps) { pop_at(0.75) }
        Keyframe.at(pop_seconds * bps) { pop_hide() }
    }
    let ring_root = ring.root
    let spray_root = spray.root
    let root = T {
        name = label
        Raycastable.disabled()
        pop
        pop_clip
        // Just off the surface so the flat streaks don't sink into it.
        T.position(0.0, 0.0, 0.02) { ring_root }
        T.position(0.0, 0.0, 0.03).rotation(0.0, -FAN_LIFT, 0.0) { spray_root }
    }
    fn play() {
        ring.play()
        spray.play()
        pop_clip.play()
    }
    return { root = root play = play }
}

// Plays a pooled explosion at point, in the splash frame `rotation` (null:
// splash straight up).
export fn plasma_explosion(point: vec3, rotation: any) {
    let index = shared.next
    shared.next = (shared.next + 1) % POOL_SIZE
    if index >= len(shared.instances) {
        let built = instance(index)
        let root = built.root
        root
        shared.instances.push(built)
    }
    let q = rotation
    if !q { q = plasma_splash_rotation(null, null) }
    let explosion = shared.instances[index]
    explosion.root.world_trs({ translation = point rotation_quat_xyzw = q scale = [1.0, 1.0, 1.0] })
    explosion.play()
}
