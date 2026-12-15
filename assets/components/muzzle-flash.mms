import { gaussian_glow_material, glow_cone, glow_cone_material, glow_point, keep_shared } from "./materials/glow_splat.mms"
import { glow_burst } from "./materials/glow_burst.mms"

// One cone material for every muzzle, owned by keep_shared so removing one
// weapon's flash never removes it from the others (glow_burst shares the
// rays' material the same way).
let shared = { cone = null halo = null }
fn halo_material() {
    if !shared.halo {
        shared.halo = keep_shared(gaussian_glow_material(HALO_INTENSITY))
    }
    return shared.halo
}
fn cone_material() {
    if !shared.cone {
        shared.cone = keep_shared(glow_cone_material(2.2, 0.3))
    }
    return shared.cone
}

// After the cone, 3 or 4 rays across the barrel (a "ring" glow_burst) fly
// out, lengthen and fade over RAY_SECONDS. A flash may keep several ray sets
// (ray_sets), each seeded apart: play_shot(index) uses set index, so shots
// close together each leave their own rays instead of restarting one set. Under it all a large round glow
// centred on the muzzle swells and fades over HALO_SECONDS.
let RAY_SECONDS = 0.12
let RAY_INTENSITY = 4.2
let RAY_RADIUS = 0.034
let HALO_SECONDS = 0.09
let HALO_RADIUS = 0.24
let HALO_INTENSITY = 2.4

fn glow_flash(label, glow, beats_per_second, frame_seconds, ray_sets) {
    // Hidden (not drawn) between shots, shown for its moment. The root is
    // turned to face back down the muzzle, so turn the cone forward.
    let cone_glow = cone_material()
    let cone = T.rotation(0.0, Math.pi, 0.0) {
        name = label + "_muzzle_glow"
        T { cone_glow glow_cone(glow.length, glow.radius, glow.color) }
    }
    fn show_cone(shown) { cone.set_rendered(shown) }
    let cone_seconds = 2.0 * frame_seconds
    // The rays lie in the plane across the barrel, just ahead of the muzzle
    // (forward is -Z here), starting as the cone goes out.
    let ray_bursts = []
    let rays_root = T { name = label + "_muzzle_ray_sets" }
    for set in range(ray_sets) {
        let name = label + "_muzzle_rays"
        if set > 0 { name = name + "_" + set }
        let rays = glow_burst({
            name = name color = glow.color intensity = RAY_INTENSITY shape = "ring"
            count = 4 min_count = 3 start = 0.05 end = 0.16 length = 0.08 radius = RAY_RADIUS stretch = 2.0
            seconds = RAY_SECONDS delay = cone_seconds beats_per_second = beats_per_second seed = set * 7.31
        })
        ray_bursts.push(rays)
        rays_root.attach(rays.root)
    }
    // The halo: hidden between shots, swelling and fading through its
    // colour's alpha while shown.
    let halo_glow = halo_material()
    let halo = T {
        name = label + "_muzzle_halo"
        halo_glow
        glow_point(HALO_RADIUS, [glow.color[0], glow.color[1], glow.color[2], 1.0])
    }
    let halo_parts = halo.query_all("renderable")
    fn halo_at(progress) {
        if progress >= 1.0 {
            halo.set_rendered(false)
            return
        }
        let s = 0.7 + 0.5 * progress
        halo.set_rendered(true)
        halo.update_transform([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [s, s, s])
        for part in halo_parts { part.set_color([glow.color[0], glow.color[1], glow.color[2], 1.0 - progress]) }
    }
    let halo_step = HALO_SECONDS / 3.0 * beats_per_second
    let animation = Animation.paused().length(HALO_SECONDS * beats_per_second) {
        name = label + "_muzzle_flash_clip"
        Keyframe.at(0.0) { show_cone(true) halo_at(0.0) }
        Keyframe.at(cone_seconds * beats_per_second) { show_cone(false) }
        Keyframe.at(halo_step) { halo_at(0.33) }
        Keyframe.at(2.0 * halo_step) { halo_at(0.66) }
        Keyframe.at(HALO_SECONDS * beats_per_second) { halo_at(1.0) }
    }
    let root = T.rotation(0.0, 3.14159265, 0.0) {
        name = label + "_muzzle_flash"
        Raycastable.disabled()
        cone
        halo
        T.position(0.0, 0.0, -0.02) { rays_root }
        animation
    }
    cone.set_rendered(false)
    halo.set_rendered(false)
    fn play_shot(index) {
        ray_bursts[index % ray_sets].play()
        animation.play()
    }
    fn play() { play_shot(0) }
    fn stop() {
        animation.pause()
        show_cone(false)
        halo_at(1.0)
        for rays in ray_bursts { rays.stop() }
    }
    return { root = root animation = animation play = play play_shot = play_shot stop = stop }
}

// Attach root beneath the muzzle to play the cone and Gaussian ray burst.
// options.ray_sets (default 1): separate ray sets for play_shot(index).
export fn muzzle_flash(options) {
    let label = "laser"
    if options["name"] != null { label = options.name }
    let beats_per_second = 2.0
    if options["beats_per_second"] != null { beats_per_second = options.beats_per_second }
    let frame_seconds = 1.0 / 75.0
    if options["frame_seconds"] != null { frame_seconds = options.frame_seconds }
    let glow = options["glow"]
    if glow == null { glow = { length = 0.45 radius = 0.07 color = [1.0, 0.16, 0.1] } }
    let ray_sets = 1
    if options["ray_sets"] != null { ray_sets = options.ray_sets }
    return glow_flash(label, glow, beats_per_second, frame_seconds, ray_sets)
}
