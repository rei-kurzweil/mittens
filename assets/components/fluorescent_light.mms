import { f32, str, vec3 } from "types"
import { anime_surface } from "./materials/anime_surface.mms"
import { ui_unlit_material as unlit_surface } from "./materials/ui_unlit.mms"
import { gaussian_glow_material, glow_line, keep_shared } from "./materials/glow_splat.mms"

// A ceiling fluorescent fixture: two tube lamps under a silver reflector in
// an open-bottomed box housing. The tubes are unlit cylinders, each with
// a soft gaussian glow line along it (one instanced draw for every fixture);
// a point light under the middle lights the room, as lights from strips
// aren't modelled yet. Where fixtures hang in clusters, give them
// light = false and light the cluster with one cluster_light (a point light
// per fixture fills the 64-light buffer and every pixel loops over it).
//
// The origin is on the ceiling; the fixture hangs below it along local Z.
// options (all optional):
//   name, length (tube length, m; 1.2), color ([r, g, b] of the tubes),
//   intensity and distance of the point light (2.2, 9.0), light (false
//   leaves out the point light, e.g. to light every other fixture),
//   glow (alpha of the glow lines, 0.3), haze (alpha of the wider, fainter
//   glow round the fixture, 0.05; 0 for none)
//
// light.power(false) turns it off (dark tubes, no light), true on again.
let HOUSING = [0.30, 0.09]
let TUBE_RADIUS = 0.016
let TUBE_SPACING = 0.12
// The glow lines hang just under the housing (inside it, its walls hid
// them). Glows add up and clip to white over 1 (alpha times the material's
// 2.6), so each is narrow enough to leave a darker strip between the tubes.
let GLOW_RADIUS = 0.09
let GLOW_DROP = 0.03
// A wider, fainter haze round the whole fixture, under the tube glows.
let HAZE_RADIUS = 0.75
// The point light hangs this far under the ceiling.
let LIGHT_DROP = -0.35
let TUBE_COLOR = [1.0, 0.98, 0.93]
let TUBE_OFF = [0.50, 0.50, 0.49]

let shared = { glow = null tube = null housing = null }
fn materials() -> any {
    if !shared.glow {
        shared.glow = keep_shared(gaussian_glow_material(2.6))
        shared.tube = keep_shared(unlit_surface())
        shared.housing = keep_shared(anime_surface())
    }
    return shared
}

fn box(position: vec3, size: vec3, color: any, material: any) -> any {
    return T.position(position[0], position[1], position[2]).scale(size[0], size[1], size[2]) {
        R.cube() { material C.rgba(color[0], color[1], color[2], 1.0) }
    }
}

type FluorescentLightOptions = {
    name?: str
    length?: f32
    color?: any
    intensity?: f32
    distance?: f32
    light?: bool
    glow?: f32
    haze?: f32
}

export fn fluorescent_light(options: FluorescentLightOptions) -> any {
    let name = "fluorescent_light"
    let length = 1.2
    let color = TUBE_COLOR
    let intensity = 2.2
    let distance = 9.0
    let with_light = true
    let glow_alpha = 0.3
    let haze_alpha = 0.05
    if options {
        if options["name"] != null { name = options.name }
        if options["length"] != null { length = options.length }
        if options["color"] != null { color = options.color }
        if options["intensity"] != null { intensity = options.intensity }
        if options["distance"] != null { distance = options.distance }
        if options["light"] == false { with_light = false }
        if options["glow"] != null { glow_alpha = options.glow }
        if options["haze"] != null { haze_alpha = options.haze }
    }
    let m = materials()
    let body = [0.82, 0.83, 0.85]
    let silver = [0.93, 0.94, 0.96]
    let width = HOUSING[0]
    let depth = HOUSING[1]
    let housing_length = length + 0.12
    let tube_y = -depth + 0.035
    // The tubes: cylinders (R.cylinder runs from its origin up +Y)
    // turned onto local Z, starting at one end.
    let tubes = T {
        for side in [-1.0, 1.0] {
            T.position(side * TUBE_SPACING / 2.0, tube_y, -length / 2.0).rotation(Math.pi / 2.0, 0.0, 0.0)
                .scale(TUBE_RADIUS * 2.0, length, TUBE_RADIUS * 2.0) {
                R.cylinder() { m.tube C.rgba(color[0], color[1], color[2], 1.0) }
            }
        }
    }
    // Glow lines run along local X: turn them onto Z, one per tube.
    let glows = T {
        m.glow
        for side in [-1.0, 1.0] {
            T.position(side * TUBE_SPACING / 2.0, -depth - GLOW_DROP, 0.0).rotation(0.0, Math.pi / 2.0, 0.0) {
                glow_line(length, GLOW_RADIUS, [color[0], color[1], color[2], glow_alpha])
            }
        }
        T.position(0.0, -depth - GLOW_DROP - 0.01, 0.0).rotation(0.0, Math.pi / 2.0, 0.0) {
            glow_line(length, HAZE_RADIUS, [color[0], color[1], color[2], haze_alpha])
        }
    }
    let root = T {
        name = name
        Raycastable.disabled()
        // The housing: top, two sides and end caps, open underneath, with
        // the reflector just under the top.
        CombineMesh {
            m.housing
            box([0.0, -0.01, 0.0], [width, 0.02, housing_length], body, m.housing)
            for side in [-1.0, 1.0] {
                box([side * (width / 2.0 - 0.01), -depth / 2.0, 0.0], [0.02, depth, housing_length], body, m.housing)
                box([0.0, -depth / 2.0, side * (housing_length / 2.0 - 0.01)], [width, depth, 0.02], body, m.housing)
            }
            box([0.0, -0.025, 0.0], [width - 0.04, 0.01, housing_length - 0.04], silver, m.housing)
        }
        tubes
        glows
    }
    let lamp = null
    if with_light {
        lamp = T.position(0.0, LIGHT_DROP, 0.0) {
            PL.color(color[0], color[1], color[2]).intensity(intensity).distance(distance) { name = name + "_light" }
        }
        root.attach(lamp)
    }
    root.power = fn(on: bool) {
        let shade = TUBE_OFF
        if on { shade = color }
        for tube in tubes.query_all("renderable") { tube.set_color([shade[0], shade[1], shade[2], 1.0]) }
        glows.set_rendered(on)
        if lamp { lamp.set_rendered(on) }
    }
    return root
}

// One point light for a cluster of fixtures (built with light = false),
// at its middle: position is the ceiling point, as for a fixture.
export fn cluster_light(name: str, position: vec3, intensity: f32, distance: f32) -> any {
    // Bound with let so it is built (callers attach it).
    let light = T.position(position[0], position[1] + LIGHT_DROP, position[2]) {
        Raycastable.disabled()
        PL.color(TUBE_COLOR[0], TUBE_COLOR[1], TUBE_COLOR[2]).intensity(intensity).distance(distance) { name = name }
    }
    return light
}
