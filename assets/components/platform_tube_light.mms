import { anime_surface } from "./materials/anime_surface.mms"
import { emissive_surface } from "./materials/emissive_surface.mms"
import { gaussian_glow_material, glow_line, keep_shared } from "./materials/glow_splat.mms"

// A train platform's tube light fixture (subway_station_platform.mms): the
// whole enclosure, not just a light. A continuous row along the ceiling of
// half-cylinder fluorescent lamps (`lamps`, two dozen by default) set end to end, a short
// half-cylinder of metal between each pair. The lamps are cylinders whose
// axis lies in the ceiling plane, so only their lower half shows under a
// ceiling slab. Each lamp has a soft glow line under it and the row a wider
// haze (one instanced draw for every tube light). One TubeLight along the
// whole row lights the room (light = false leaves it out); shaders on the
// shared light include light it evenly along its length
// (docs/task/tube-lights.md).
//
// The origin is on the ceiling, at the row's middle; it runs along local Z.
// Returns { root, length } (attach root).
type PlatformTubeLightOptions = {
    name: str,
    lamps?: f32,
    lamp_length?: f32,
    gap?: f32,
    radius?: f32,
    color?: vec3,
    light?: bool,
    intensity?: f32,
    distance?: f32,
    glow?: f32,
    haze?: f32
}
let GLOW_RADIUS = 0.22
let HAZE_RADIUS = 0.8
let LIGHT_DROP = -0.4
// The short spacers between the lamps: dark metal.
let METAL = [0.08, 0.08, 0.09]
// The spacers stand a little proud of the lamps.
let JOINT_SWELL = 1.12

let shared = { glow = null tube = null metal = null }
fn materials() -> any {
    if !shared.glow {
        shared.glow = keep_shared(gaussian_glow_material(2.6))
        shared.tube = keep_shared(emissive_surface())
        shared.metal = keep_shared(anime_surface())
    }
    return shared
}

// A cylinder of radius r along local Z from z0 to z1 (R.cylinder runs from
// its origin up +Y; turned onto Z).
// material is given per cylinder (not on a CombineMesh): the emissive
// lamps drew black when batched.
fn rod(z0: f32, z1: f32, r: f32, color: vec3, material: any) -> any {
    return T.position(0.0, 0.0, z0).rotation(Math.pi / 2.0, 0.0, 0.0).scale(r * 2.0, z1 - z0, r * 2.0) {
        R.cylinder() { material C.rgba(color[0], color[1], color[2], 1.0) }
    }
}

let DEFAULTS = { lamps = 24 lamp_length = 1.5 gap = 0.3 }

// The row's length, metal ends included, for these options.
export fn platform_tube_light_length(options: PlatformTubeLightOptions) -> f32 {
    let lamps = DEFAULTS.lamps
    let lamp_length = DEFAULTS.lamp_length
    let gap = DEFAULTS.gap
    if options.lamps != null { lamps = options.lamps }
    if options.lamp_length != null { lamp_length = options.lamp_length }
    if options.gap != null { gap = options.gap }
    return lamps * (lamp_length + gap) + gap
}

export fn platform_tube_light(options: PlatformTubeLightOptions) -> any {
    let lamps = DEFAULTS.lamps
    let lamp_length = DEFAULTS.lamp_length
    let gap = DEFAULTS.gap
    let radius = 0.06
    let color = [1.0, 0.98, 0.93]
    let with_light = true
    let intensity = 2.4
    let distance = 11.0
    let glow_alpha = 0.85
    let haze_alpha = 0.2
    if options.lamps != null { lamps = options.lamps }
    if options.lamp_length != null { lamp_length = options.lamp_length }
    if options.gap != null { gap = options.gap }
    if options.radius != null { radius = options.radius }
    if options.color != null { color = options.color }
    if options.light == false { with_light = false }
    if options.intensity != null { intensity = options.intensity }
    if options.distance != null { distance = options.distance }
    if options.glow != null { glow_alpha = options.glow }
    if options.haze != null { haze_alpha = options.haze }
    let m = materials()
    let pitch = lamp_length + gap
    // Metal at both ends as well as between the lamps.
    let length = platform_tube_light_length(options)
    let start = -length / 2.0
    let glow_y = -radius - 0.02
    let root = T {
        name = options.name
        Raycastable.disabled()
        // Every lamp shares one cylinder mesh and material, and every
        // spacer another: two instanced draws a row.
        for i in range(lamps) {
            let z0 = start + gap + i * pitch
            rod(z0, z0 + lamp_length, radius, color, m.tube)
        }
        for i in range(lamps + 1) {
            let z0 = start + i * pitch
            rod(z0, z0 + gap, radius * JOINT_SWELL, METAL, m.metal)
        }
        // Glow lines run along local X: turn them onto Z.
        T {
            m.glow
            for i in range(lamps) {
                let mid = start + gap + i * pitch + lamp_length / 2.0
                T.position(0.0, glow_y, mid).rotation(0.0, Math.pi / 2.0, 0.0) {
                    glow_line(lamp_length, GLOW_RADIUS, [color[0], color[1], color[2], glow_alpha])
                }
            }
            T.position(0.0, glow_y - 0.01, 0.0).rotation(0.0, Math.pi / 2.0, 0.0) {
                glow_line(length, HAZE_RADIUS, [color[0], color[1], color[2], haze_alpha])
            }
        }
    }
    if with_light {
        let lamp = T.position(0.0, LIGHT_DROP, 0.0) {
            TubeLight.color(color[0], color[1], color[2]).intensity(intensity).distance(distance).length(length) {
                name = options.name + "_light"
            }
        }
        root.attach(lamp)
    }
    return { root = root length = length }
}
