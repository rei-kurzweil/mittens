import { anime_surface } from "./materials/anime_surface.mms"
import { ui_unlit_material as unlit_surface } from "./materials/ui_unlit.mms"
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
// platform_tube_lights(name, rows, options): several rows sharing two
// combined meshes, every lamp in one and every spacer in the other, so a
// station's lights are two draws (plus one instanced draw of glows). rows
// are each row's middle on the ceiling; every row runs along local Z.
// platform_tube_light(options): one row at the origin.
// Both return { root, length } (attach root; length is one row's).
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
// The glows add up, and anything over 1 clips to white (alpha times the
// material's 2.6): a lamp's glow peaks at 0.7 and the haze at 0.1, so where
// two lamps' glows meet on the dark spacer between them it stays near 0.3
// and the lamps read one by one.
let GLOW_RADIUS = 0.2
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
        shared.tube = keep_shared(unlit_surface())
        shared.metal = keep_shared(anime_surface())
    }
    return shared
}

// A cylinder of radius r along local Z from z0 to z1 at row (R.cylinder runs
// from its origin up +Y; turned onto Z).
fn rod(row: vec3, z0: f32, z1: f32, r: f32, color: vec3) -> any {
    return T.position(row[0], row[1], row[2] + z0).rotation(Math.pi / 2.0, 0.0, 0.0).scale(r * 2.0, z1 - z0, r * 2.0) {
        R.cylinder() {
            C.rgba(color[0], color[1], color[2], 1.0)
        }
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
    return platform_tube_lights(options.name, [[0.0, 0.0, 0.0]], options)
}

export fn platform_tube_lights(name: str, rows: any, options: PlatformTubeLightOptions) -> any {
    let lamps = DEFAULTS.lamps
    let lamp_length = DEFAULTS.lamp_length
    let gap = DEFAULTS.gap
    let radius = 0.06
    let color = [1.0, 0.98, 0.93]
    let with_light = true
    let intensity = 2.4
    let distance = 11.0
    let glow_alpha = 0.27
    let haze_alpha = 0.04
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
        name = name
        Raycastable.disabled()
        CombineMesh {
            name = name + "_lamps"
            m.tube
            for row in rows {
                for i in range(lamps) {
                    let z0 = start + gap + i * pitch
                    rod(row, z0, z0 + lamp_length, radius, color)
                }
            }
        }
        CombineMesh {
            name = name + "_spacers"
            m.metal
            for row in rows {
                for i in range(lamps + 1) {
                    let z0 = start + i * pitch
                    rod(row, z0, z0 + gap, radius * JOINT_SWELL, METAL)
                }
            }
        }
        // Glow lines run along local X: turn them onto Z.
        T {
            m.glow
            for row in rows {
                for i in range(lamps) {
                    let mid = start + gap + i * pitch + lamp_length / 2.0
                    T.position(row[0], row[1] + glow_y, row[2] + mid).rotation(0.0, Math.pi / 2.0, 0.0) {
                        glow_line(lamp_length, GLOW_RADIUS, [color[0], color[1], color[2], glow_alpha])
                    }
                }
                T.position(row[0], row[1] + glow_y - 0.01, row[2]).rotation(0.0, Math.pi / 2.0, 0.0) {
                    glow_line(length, HAZE_RADIUS, [color[0], color[1], color[2], haze_alpha])
                }
            }
        }
    }
    if with_light {
        for k in range(len(rows)) {
            let row = rows[k]
            let lamp = T.position(row[0], row[1] + LIGHT_DROP, row[2]) {
                TubeLight.color(color[0], color[1], color[2]).intensity(intensity).distance(distance).length(length) {
                    name = name + "_light_" + k
                }
            }
            root.attach(lamp)
        }
    }
    return { root = root length = length }
}
