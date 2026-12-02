import { glow_cone, glow_cone_material } from "./materials/glow_splat.mms"
import { glow_burst } from "./materials/glow_burst.mms"

// One cone material for every muzzle, mounted in the scene so removing one
// weapon's flash never removes it from the others (the rays' material is
// shared the same way by glow_burst).
let shared = { cone = null }
fn cone_material() {
    if !shared.cone {
        let material = glow_cone_material(2.2, 0.3)
        material
        shared.cone = material
    }
    return shared.cone
}

// After the cone, 3 or 4 rays across the barrel (a "ring" glow_burst) fly
// out, lengthen and fade over RAY_SECONDS.
let RAY_SECONDS = 0.12
let RAY_INTENSITY = 3.0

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
    let cone_seconds = 2.0 * frame_seconds
    // The rays lie in the plane across the barrel, just ahead of the muzzle
    // (forward is -Z here), starting as the cone goes out.
    let rays = glow_burst({
        name = label + "_muzzle_rays" color = glow.color intensity = RAY_INTENSITY shape = "ring"
        count = 4 min_count = 3 start = 0.05 end = 0.16 length = 0.07 radius = 0.022 stretch = 2.0
        seconds = RAY_SECONDS delay = cone_seconds beats_per_second = beats_per_second
    })
    let rays_root = rays.root
    let animation = Animation.paused().length(cone_seconds * beats_per_second) {
        name = label + "_muzzle_flash_clip"
        Keyframe.at(0.0) { show_cone(true) }
        Keyframe.at(cone_seconds * beats_per_second) { show_cone(false) }
    }
    let root = T.rotation(0.0, 3.14159265, 0.0) {
        name = label + "_muzzle_flash"
        Raycastable.disabled()
        cone
        T.position(0.0, 0.0, -0.02) { rays_root }
        animation
    }
    fn play() {
        rays.play()
        animation.play()
    }
    fn stop() {
        animation.pause()
        show_cone(false)
        rays.stop()
    }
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
