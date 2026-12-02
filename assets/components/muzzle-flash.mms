import { glow_cone, glow_cone_material, gaussian_glow_material, glow_line } from "./materials/glow_splat.mms"

// One cone material and one ray material for every muzzle, mounted in the
// scene so removing one weapon's flash never removes them from the others.
let shared = { cone = null rays = null }
fn cone_material() {
    if !shared.cone {
        let material = glow_cone_material(1.2, 0.3)
        material
        shared.cone = material
    }
    return shared.cone
}
fn ray_material() {
    if !shared.rays {
        let material = gaussian_glow_material(1.6)
        material
        shared.rays = material
    }
    return shared.rays
}

// The glow flash's burst: after the cone, RAY_MAX rays (3 or 4 used per shot)
// spread outward around the barrel at random angles, each a gaussian
// segment long along its ray and narrow across it, moving out, lengthening
// and fading over RAY_SECONDS.
let RAY_MAX = 4
let RAY_SECONDS = 0.12
let RAY_LENGTH = 0.07
let RAY_RADIUS = 0.022
let RAY_START = 0.05
let RAY_END = 0.16

fn noise(value) {
    let raw = Math.sin(value * 12.9898 + 78.233) * 43758.5453
    return raw - Math.floor(raw)
}

fn glow_flash(label, glow, beats_per_second, frame_seconds) {
    // Shown by scale: at zero a halo has no area and draws nothing. The root
    // is turned to face back down the muzzle, so turn the cone forward.
    let cone_glow = cone_material()
    let cone = T.rotation(0.0, Math.pi, 0.0).scale(0.0, 0.0, 0.0) {
        name = label + "_muzzle_glow"
        T { cone_glow glow_cone(glow.length, glow.radius, glow.color) }
    }
    fn show_cone(shown) {
        let s = 0.0
        if shown { s = 1.0 }
        cone.update_transform([0.0, 0.0, 0.0], [0.0, Math.pi, 0.0], [s, s, s])
    }
    // Rays lie in the plane across the barrel, just ahead of the muzzle
    // (forward is -Z here). spin turns a ray to its angle; reach moves it out
    // and stretches it along the ray.
    let rays = []
    let ray_glow = ray_material()
    let burst = T.position(0.0, 0.0, -0.02) {
        name = label + "_muzzle_rays"
        ray_glow
        for i in range(RAY_MAX) {
            let reach = T.scale(0.0, 0.0, 0.0) {
                glow_line(RAY_LENGTH, RAY_RADIUS, glow.color)
            }
            let spin = T { name = label + "_muzzle_ray_" + i reach }
            spin
            rays.push({ spin = spin reach = reach parts = reach.query_all("renderable") })
        }
    }
    let state = { shots = 0 count = 0 }
    fn hide_rays() {
        for ray in rays { ray.reach.update_transform([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]) }
    }
    // A new pattern per shot: 3 or 4 rays spaced round the barrel, jittered.
    fn scatter() {
        state.shots = state.shots + 1
        let seed = state.shots * 3.17
        state.count = 3
        if noise(seed) > 0.5 { state.count = 4 }
        let start = noise(seed + 1.0) * 2.0 * Math.pi
        for i in range(state.count) {
            let angle = start + i * 2.0 * Math.pi / state.count + (noise(seed + 2.0 + i) - 0.5) * 0.7
            rays[i].spin.update_transform([0.0, 0.0, 0.0], [0.0, 0.0, angle], [1.0, 1.0, 1.0])
        }
    }
    // progress 0..1 through the burst: out, longer, fainter.
    fn rays_at(progress) {
        let distance = RAY_START + (RAY_END - RAY_START) * progress
        let stretch = 1.0 + progress
        let alpha = 1.0 - progress
        for i in range(state.count) {
            let ray = rays[i]
            ray.reach.update_transform([distance, 0.0, 0.0], [0.0, 0.0, 0.0], [stretch, 1.0, 1.0])
            for part in ray.parts { part.set_color([glow.color[0], glow.color[1], glow.color[2], alpha]) }
        }
    }
    fn hide() {
        show_cone(false)
        hide_rays()
    }
    let rays_begin = 2.0 * frame_seconds
    let step = RAY_SECONDS / 4.0
    let animation = Animation.paused().length((rays_begin + RAY_SECONDS) * beats_per_second) {
        name = label + "_muzzle_flash_clip"
        Keyframe.at(0.0) {
            hide_rays()
            show_cone(true)
        }
        Keyframe.at(rays_begin * beats_per_second) {
            show_cone(false)
            rays_at(0.0)
        }
        Keyframe.at((rays_begin + step) * beats_per_second) { rays_at(0.25) }
        Keyframe.at((rays_begin + 2.0 * step) * beats_per_second) { rays_at(0.5) }
        Keyframe.at((rays_begin + 3.0 * step) * beats_per_second) { rays_at(0.75) }
        Keyframe.at((rays_begin + RAY_SECONDS) * beats_per_second) { hide() }
    }
    let root = T.rotation(0.0, 3.14159265, 0.0) {
        name = label + "_muzzle_flash"
        Raycastable.disabled()
        cone
        burst
        animation
    }
    fn play() {
        scatter()
        animation.play()
    }
    fn stop() { animation.pause() hide() }
    return { root = root animation = animation play = play stop = stop }
}

// Attach root beneath the muzzle to play the cone and Gaussian ray burst.
export fn muzzle_flash(options) {
    let label = "laser"
    if options["name"] != null { label = options.name }
    let beats_per_second = 2.0
    if options["beats_per_second"] != null { beats_per_second = options.beats_per_second }
    let frame_seconds = 1.0 / 75.0
    if options["frame_seconds"] != null { frame_seconds = options.frame_seconds }
    let glow = options["glow"]
    if glow == null { glow = { length = 0.45 radius = 0.07 color = [1.0, 0.16, 0.1] } }
    return glow_flash(label, glow, beats_per_second, frame_seconds)
}
