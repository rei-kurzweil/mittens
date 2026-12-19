import { anime_surface } from "./materials/anime_surface.mms"
import { ground_surface } from "./materials/ground_surfaces.mms"
import { gaussian_glow_material, glow_point } from "./materials/glow_splat.mms"
import { far_stand_in } from "./far_stand_in.mms"

// Radio Morning's outdoor halt: a platform beside the lower line at its
// west end, where the train stops (its west end stop), with a yellow
// caution line, and a parking lot below it on the south side where the
// pickup road ends. A step runs along the lot side of the platform.
// Concrete cylinders on the platform and at the lot's far corners carry
// tall street lights. Platform, step and cylinders are textured concrete
// (ground_surfaces.mms), laid by world position. From LOD_DISTANCE on, lot
// and platform are two boxes; their collision stays.
//
// options: x0, x1 (the platform's west and east ends), track_z (the
// track's centre line: the platform's edge is EDGE m south of it, toward
// -z, and it is DEPTH m deep), platform_top (the car floor's height).
// Returns { root, lot_top, lot (x0, x1, z0, z1), entry ([x, y, z] where
// the road meets the lot), park ([x, y, z] where the truck stops, facing
// the platform), steps ([x, y, z] on the step), waits ([[x, y, z]] on the
// platform, one per raider), spot (the platform's middle, at the back),
// alight(offset) (a point on the lot beside the
// parked truck) }.
let EDGE = 1.6
let DEPTH = 3.0
let LOT_DEPTH = 9.4
let LOT_DROP = 0.36
// The unseen ramp over the step: this long (lot to platform), this thick.
let RAMP_LENGTH = 2.0
let RAMP_THICK = 0.1
let LOD_DISTANCE = 70.0
let CONCRETE = [0.70, 0.71, 0.70]
let TILE = [0.86, 0.87, 0.86]
let ASPHALT = [0.28, 0.30, 0.33]

export fn radio_morning_halt(options) {
    let material = anime_surface()
    let concrete = ground_surface("concrete", "middle")
    let glow = gaussian_glow_material(2.4)
    let x0 = options.x0
    let x1 = options.x1
    let top = options.platform_top
    let edge_z = options.track_z - EDGE
    let back_z = edge_z - DEPTH
    let lot_top = top - LOT_DROP
    let lot_x0 = (x0 + x1) / 2.0 - 8.0
    let lot_x1 = (x0 + x1) / 2.0 + 8.0
    let lot_z0 = back_z - LOT_DEPTH
    let mid_x = (lot_x0 + lot_x1) / 2.0
    fn slab(name, a, b, color) {
        return T.position((a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (a[2] + b[2]) / 2.0)
            .scale(b[0] - a[0], b[1] - a[1], b[2] - a[2]) {
            name = name
            R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
            Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
        }
    }
    // A street light: a concrete cylinder (light_base, in the concrete
    // batch) carrying a pole, an arm out over (+x) and a lamp. R.cylinder
    // runs from its origin up +Y: the base stands on y, the pole on the base.
    fn light_base(x, y, z) {
        return T.position(x, y, z) {
            R.cylinder(0.34, 0.9, 16) { C.rgba(CONCRETE[0], CONCRETE[1], CONCRETE[2], 1.0) }
            T.position(0.0, 0.45, 0.0) { Zone.cube([0.34, 0.45, 0.34]) { Collidable.static().friction(0.85) {} } }
        }
    }
    fn street_light(x, y, z, yaw) {
        return T.position(x, y, z).rotation(0.0, yaw, 0.0) {
            T.position(0.0, 0.9, 0.0) { R.cylinder(0.07, 6.0, 10) { C.rgba(0.36, 0.38, 0.42, 1.0) } }
            T.position(0.55, 6.85, 0.0).scale(1.2, 0.08, 0.08) { R.cube() { C.rgba(0.36, 0.38, 0.42, 1.0) } }
            T.position(1.1, 6.78, 0.0).scale(0.42, 0.10, 0.22) { R.cube() { C.rgba(0.95, 0.93, 0.84, 1.0) } }
        }
    }
    let lights = [
        [x0 + 2.0, top, back_z + 0.6, 0.0], [x1 - 2.0, top, back_z + 0.6, Math.pi],
        [lot_x0 + 0.6, lot_top, lot_z0 + 0.6, 0.0], [lot_x1 - 0.6, lot_top, lot_z0 + 0.6, Math.pi],
    ]
    let built = T {
        name = "radio_morning_halt"
        CombineMesh.keep_transforms() {
            name = "radio_morning_halt_concrete"
            concrete.material
            Texture.with_uri(concrete.uri)
            TextureFiltering.linear()
            slab("radio_morning_halt_platform", [x0, top - 1.1, back_z], [x1, top, edge_z], TILE)
            slab("radio_morning_halt_step", [lot_x0 + 1.0, lot_top, back_z - 0.45], [lot_x1 - 1.0, (lot_top + top) / 2.0, back_z], CONCRETE)
            for light in lights { light_base(light[0], light[1], light[2]) }
        }
        CombineMesh.keep_transforms() {
            name = "radio_morning_halt_asphalt"
            material
            slab("radio_morning_halt_lot", [lot_x0, lot_top - 0.36, lot_z0], [lot_x1, lot_top, back_z], ASPHALT)
            for light in lights { street_light(light[0], light[1], light[2], light[3]) }
        }
        // An unseen ramp over the step, lot to platform: the raiders walk
        // under gravity and can't climb its two risers.
        T.position((lot_x0 + lot_x1) / 2.0, (lot_top + top) / 2.0 - RAMP_THICK / 2.0, back_z - RAMP_LENGTH / 2.0 + 0.4)
            .rotation(-Math.atan2(top - lot_top, RAMP_LENGTH), 0.0, 0.0)
            .scale(lot_x1 - lot_x0 - 2.0, RAMP_THICK, RAMP_LENGTH) {
            name = "radio_morning_halt_ramp"
            Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
        }
        // The caution line, 0.45 m in from the edge.
        CombineMesh {
            name = "radio_morning_halt_lines"
            material
            Raycastable.disabled()
            T.position((x0 + x1) / 2.0, top + 0.004, edge_z - 0.45).scale(x1 - x0, 0.008, 0.12) {
                R.cube() { C.rgba(0.98, 0.84, 0.18, 1.0) }
            }
            // Two parking bays' white lines either side of the truck.
            for dx in [-3.0, 3.0] {
                T.position(mid_x + dx, lot_top + 0.004, back_z - 3.4).scale(0.10, 0.008, 5.0) {
                    R.cube() { C.rgba(0.94, 0.94, 0.92, 1.0) }
                }
            }
        }
        for light in lights {
            let dir = 1.0
            if light[3] != 0.0 { dir = -1.0 }
            T.position(light[0] + dir * 1.1, light[1] + 6.66, light[2]) { glow glow_point(0.6, [1.0, 0.92, 0.72, 0.9]) }
        }
    }
    let origin = [mid_x, lot_top, (lot_z0 + edge_z) / 2.0]
    let root = far_stand_in("radio_morning_halt", built, origin, [
        { position = [0.0, -0.18, (lot_z0 + back_z) / 2.0 - origin[2]] size = [lot_x1 - lot_x0, 0.36, back_z - lot_z0] color = ASPHALT },
        { position = [(x0 + x1) / 2.0 - mid_x, top - 0.55 - lot_top, (back_z + edge_z) / 2.0 - origin[2]] size = [x1 - x0, 1.1, DEPTH] color = TILE },
    ], LOD_DISTANCE, 20.0)
    let waits = []
    for k in range(4) { waits.push([x0 + 4.0 + k * ((x1 - x0) - 8.0) / 3.0, top, edge_z - 1.4]) }
    return { root = root lot_top = lot_top lot = [lot_x0, lot_x1, lot_z0, back_z]
        entry = [mid_x, lot_top, lot_z0] park = [mid_x, lot_top, back_z - 3.4]
        steps = [mid_x, (lot_top + top) / 2.0, back_z - 0.22] waits = waits spot = [mid_x, top, back_z + 0.8]
        alight = fn(offset) { return [mid_x + 2.2 + offset, lot_top, back_z - 1.2] } }
}
