// Radial glow bursts: gaussian rays (glow_line segments, long along the ray
// and narrow across it, turned to face the viewer) that fly out from a
// centre, lengthening and fading. For sparks in an explosion and the
// machine pistol's muzzle rays.
//
// glow_burst(options) builds one reusable burst; play() picks new random
// directions and runs it (playing again restarts it). Options (all optional):
//   name, color ([r, g, b]), material (a glow material; by default one shared
//   gaussian material per intensity, owned by keep_shared so no burst removes it),
//   intensity (2.5),
//   shape: "sphere" (random directions in 3D, the default), "ring" (in the
//     local XY plane, spaced evenly round with jitter) or "fan" (in the local
//     XY plane, spaced across +-spread radians either side of +X),
//   spread: the fan's half-angle (0.6),
//   count (16) and min_count (count): each play uses a random count between,
//   start and end: each ray's distance from the centre over the burst (m),
//   length and radius: the ray at the start; stretch: its length at the end,
//     times length (2),
//   seconds (0.4) and delay (0): run time and wait after play(),
//   beats_per_second (2): the scene's animation tempo,
//   seed: varies the pattern between bursts built alike.
// Its rays are drawn only while they fly: an idle burst costs no drawing.
// Returns { root, play, stop }.
import { f32, str } from "types"
import { gaussian_glow_material, glow_line, keep_shared } from "./glow_splat.mms"

let shared = { materials = {} }
fn shared_material(intensity: f32) -> any {
    let key = "" + intensity
    if !shared.materials[key] {
        shared.materials[key] = keep_shared(gaussian_glow_material(intensity))
    }
    return shared.materials[key]
}

fn noise(value: f32) -> f32 {
    let raw = Math.sin(value * 12.9898 + 78.233) * 43758.5453
    return raw - Math.floor(raw)
}

fn option(options: any, key: str, fallback: any) -> any {
    if options[key] != null { return options[key] }
    return fallback
}

export fn glow_burst(options: any) -> any {
    let label = option(options, "name", "glow_burst")
    let color = option(options, "color", [1.0, 0.7, 0.3])
    let count = option(options, "count", 16)
    let min_count = option(options, "min_count", count)
    let shape = option(options, "shape", "sphere")
    let ring = shape == "ring"
    let fan = shape == "fan"
    let spread = option(options, "spread", 0.6)
    let start = option(options, "start", 0.2)
    let end = option(options, "end", 2.0)
    let length = option(options, "length", 0.4)
    let radius = option(options, "radius", 0.05)
    let stretch = option(options, "stretch", 2.0)
    let seconds = option(options, "seconds", 0.4)
    let delay = option(options, "delay", 0.0)
    let bps = option(options, "beats_per_second", 2.0)
    let material = options["material"]
    if !material { material = shared_material(option(options, "intensity", 2.5)) }

    // Per ray: yaw turns about Y, tilt about Z, so the ray's local X points
    // along its direction; reach moves it out along X and stretches it.
    let rays = []
    let root = T {
        name = label
        Raycastable.disabled()
        material
        for i in range(count) {
            let reach = T.scale(0.0, 0.0, 0.0) { glow_line(length, radius, color) }
            let tilt = T { reach }
            let yaw = T { name = label + "_ray_" + i tilt }
            yaw
            rays.push({ yaw = yaw tilt = tilt reach = reach parts = reach.query_all("renderable") })
        }
    }
    let state = { plays = 0 active = 0 seed = option(options, "seed", 0.0) }

    fn scatter() {
        state.plays = state.plays + 1
        let seed = state.seed * 101.0 + state.plays * 3.17
        state.active = count
        if min_count < count {
            state.active = min_count + Math.floor(noise(seed) * (count - min_count + 1))
            if state.active > count { state.active = count }
        }
        let turn = noise(seed + 1.0) * 2.0 * Math.pi
        for i in range(state.active) {
            let a = noise(seed + 2.0 + i * 1.7)
            let b = noise(seed + 3.0 + i * 2.3)
            if fan {
                // Spaced across the fan, each jittered by up to a third of the gap.
                let angle = -spread + (i + 0.5 + (a - 0.5) * 0.7) * 2.0 * spread / state.active
                rays[i].yaw.update_transform([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0])
                rays[i].tilt.update_transform([0.0, 0.0, 0.0], [0.0, 0.0, angle], [1.0, 1.0, 1.0])
            } else if ring {
                // Even spacing round the plane, each jittered by up to a third
                // of the gap.
                let angle = turn + (i + (a - 0.5) * 0.7) * 2.0 * Math.pi / state.active
                rays[i].yaw.update_transform([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0])
                rays[i].tilt.update_transform([0.0, 0.0, 0.0], [0.0, 0.0, angle], [1.0, 1.0, 1.0])
            } else {
                // A uniform direction on the sphere: height, then heading.
                let y = 2.0 * a - 1.0
                let heading = 2.0 * Math.pi * b
                rays[i].yaw.update_transform([0.0, 0.0, 0.0], [0.0, heading, 0.0], [1.0, 1.0, 1.0])
                rays[i].tilt.update_transform([0.0, 0.0, 0.0], [0.0, 0.0, Math.atan2(y, Math.sqrt(1.0 - y * y))], [1.0, 1.0, 1.0])
            }
        }
    }
    fn hide() {
        for ray in rays { ray.reach.update_transform([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]) }
        root.set_rendered(false)
    }
    // progress 0..1: out, longer, fainter.
    fn at(progress: f32) {
        let distance = start + (end - start) * progress
        let grow = 1.0 + (stretch - 1.0) * progress
        let alpha = 1.0 - progress
        root.set_rendered(true)
        for i in range(state.active) {
            let ray = rays[i]
            ray.reach.update_transform([distance, 0.0, 0.0], [0.0, 0.0, 0.0], [grow, 1.0, 1.0])
            for part in ray.parts { part.set_color([color[0], color[1], color[2], alpha]) }
        }
    }
    let step = seconds / 4.0
    let animation = Animation.paused().length((delay + seconds) * bps) {
        name = label + "_clip"
        Keyframe.at(0.0) { hide() }
        Keyframe.at(delay * bps) { at(0.0) }
        Keyframe.at((delay + step) * bps) { at(0.25) }
        Keyframe.at((delay + 2.0 * step) * bps) { at(0.5) }
        Keyframe.at((delay + 3.0 * step) * bps) { at(0.75) }
        Keyframe.at((delay + seconds) * bps) { hide() }
    }
    root.attach(animation)
    root.set_rendered(false)
    fn play() {
        scatter()
        animation.play()
    }
    fn stop() {
        animation.pause()
        hide()
    }
    return { root = root play = play stop = stop }
}
