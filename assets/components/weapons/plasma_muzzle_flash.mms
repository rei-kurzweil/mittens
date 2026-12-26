// The plasma muzzle flash: a white-cyan pop at the coil tip that swells and
// fades, a short cyan cone forward, and 5-6 thin cyan rays flying out across
// the barrel (a "ring" glow_burst). Glow splats only, all on shared
// materials, so one flash per weapon is cheap and plays again on each shot.
//
// For the hand-held plasma rifle and, with a larger options.scale, a
// vehicle-mounted plasma cannon. Attach root under the muzzle (forward -Z)
// and call play() per shot. Options (all optional): name, scale (1),
// seconds (0.1), color ([0.3, 0.88, 1.0]), beats_per_second (2).
// Returns { root, play, stop }.
import { f32, str } from "types"
import { gaussian_glow_material, glow_cone, glow_cone_material, glow_point, keep_shared } from "../materials/glow_splat.mms"
import { glow_burst } from "../materials/glow_burst.mms"

let shared = { cone = null pop = null }
fn cone_material() -> any {
    if !shared.cone { shared.cone = keep_shared(glow_cone_material(2.4, 0.25)) }
    return shared.cone
}
fn pop_material() -> any {
    if !shared.pop { shared.pop = keep_shared(gaussian_glow_material(2.6)) }
    return shared.pop
}

fn option(options: any, key: str, fallback: any) -> any {
    if options && options[key] != null { return options[key] }
    return fallback
}

export fn plasma_muzzle_flash(options: any) -> any {
    let label = option(options, "name", "plasma")
    let size = option(options, "scale", 1.0)
    let seconds = option(options, "seconds", 0.1)
    let color = option(options, "color", [0.3, 0.88, 1.0])
    let bps = option(options, "beats_per_second", 2.0)
    let pop_color = [0.75, 1.0, 1.0]

    // The pop: a round glow at the tip. It and the cone are drawn only while
    // they show (set_rendered): at scale zero they'd still be drawn.
    let pop_glow = pop_material()
    let pop = T.scale(0.0, 0.0, 0.0) {
        name = label + "_flash_pop"
        pop_glow
        glow_point(0.05 * size, [pop_color[0], pop_color[1], pop_color[2], 1.0])
    }
    let pop_parts = pop.query_all("renderable")
    // The cone runs along +Z from its base; turned to point down the barrel.
    let cone_glow = cone_material()
    let cone = T.rotation(0.0, Math.pi, 0.0).scale(0.0, 0.0, 0.0) {
        name = label + "_flash_cone"
        cone_glow
        glow_cone(0.16 * size, 0.045 * size, [color[0], color[1], color[2], 0.9])
    }
    let rays = glow_burst({
        name = label + "_flash_rays" color = color intensity = 3.0 shape = "ring"
        count = 6 min_count = 5 start = 0.02 * size end = 0.11 * size length = 0.05 * size
        radius = 0.012 * size stretch = 2.2 seconds = seconds beats_per_second = bps
    })
    let rays_root = rays.root

    // progress 0..1: the pop swells and fades; the cone shows for the first
    // half, shrinking.
    fn at(progress: f32) {
        pop.set_rendered(true)
        cone.set_rendered(progress < 0.5)
        let swell = 0.7 + 0.9 * progress
        pop.update_transform([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [swell, swell, swell])
        for part in pop_parts { part.set_color([pop_color[0], pop_color[1], pop_color[2], 1.0 - progress]) }
        let c = 0.0
        if progress < 0.5 { c = 1.0 - progress }
        cone.update_transform([0.0, 0.0, 0.0], [0.0, Math.pi, 0.0], [c, c, c])
    }
    fn hide() {
        pop.set_rendered(false)
        cone.set_rendered(false)
        pop.update_transform([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 0.0])
        cone.update_transform([0.0, 0.0, 0.0], [0.0, Math.pi, 0.0], [0.0, 0.0, 0.0])
    }
    pop.set_rendered(false)
    cone.set_rendered(false)
    let step = seconds / 4.0
    let animation = Animation.paused().length(seconds * bps) {
        name = label + "_flash_clip"
        Keyframe.at(0.0) { at(0.0) }
        Keyframe.at(step * bps) { at(0.25) }
        Keyframe.at(2.0 * step * bps) { at(0.5) }
        Keyframe.at(3.0 * step * bps) { at(0.75) }
        Keyframe.at(seconds * bps) { hide() }
    }
    let root = T {
        name = label + "_plasma_flash"
        Raycastable.disabled()
        pop
        cone
        T.position(0.0, 0.0, -0.01 * size) { rays_root }
        animation
    }
    fn play() {
        rays.play()
        animation.play()
    }
    fn stop() {
        animation.pause()
        hide()
        rays.stop()
    }
    return { root = root play = play stop = stop }
}
