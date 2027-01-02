import { f32, str, vec3 } from "types"
import { anime_surface } from "../materials/anime_surface.mms"

// Grey steel garage furniture: a workbench, and a table on casters. Origins
// are on the floor under the middle; the long side runs along X.
let TOP = [0.56, 0.58, 0.61]
let FRAME = [0.36, 0.38, 0.41]
let DRAWER = [0.45, 0.47, 0.51]
let DARK = [0.10, 0.10, 0.11]
let STEEL = [0.72, 0.74, 0.77]

let shared = { surface = null }
fn surface() -> any {
    if shared.surface == null { shared.surface = anime_surface() }
    return shared.surface
}
fn box(position: vec3, size: vec3, color: vec3) -> any {
    return T.position(position[0], position[1], position[2]).scale(size[0], size[1], size[2]) {
        R.cube() { surface() C.rgba(color[0], color[1], color[2], 1.0) }
    }
}
fn solid(position: vec3, size: vec3) -> any {
    return T.position(position[0], position[1], position[2]) {
        Zone.cube([size[0] / 2.0, size[1] / 2.0, size[2] / 2.0]) { Collidable.static().friction(0.85) {} }
    }
}

export let WORKBENCH_HEIGHT: f32 = 0.92
export let WORKBENCH_DEPTH: f32 = 0.70
// Its front (the drawers and the vise) faces +Z.
export fn workbench(name: str, length: f32) -> any {
    let depth = WORKBENCH_DEPTH
    let height = WORKBENCH_HEIGHT
    let leg_x = length / 2.0 - 0.05
    let leg_z = depth / 2.0 - 0.05
    let drawers_x = length / 2.0 - 0.36
    return T {
        name = name
        box([0.0, height - 0.025, 0.0], [length, 0.05, depth], TOP)
        box([0.0, height + 0.05, -depth / 2.0 + 0.0125], [length, 0.10, 0.025], TOP)
        for x in [-leg_x, leg_x] {
            for z in [-leg_z, leg_z] { box([x, (height - 0.05) / 2.0, z], [0.06, height - 0.05, 0.06], FRAME) }
        }
        box([0.0, 0.20, 0.0], [length - 0.16, 0.03, depth - 0.10], FRAME)
        // A block of drawers under the right end.
        box([drawers_x, 0.62, 0.0], [0.50, 0.50, depth - 0.12], FRAME)
        for i in range(3) {
            let y = 0.455 + i * 0.16
            box([drawers_x, y, depth / 2.0 - 0.055], [0.46, 0.145, 0.02], DRAWER)
            box([drawers_x, y + 0.03, depth / 2.0 - 0.035], [0.18, 0.018, 0.02], STEEL)
        }
        // A vise at the left end: two jaws, the screw and its handle.
        T.position(-length / 2.0 + 0.28, height, depth / 2.0 - 0.13) {
            box([0.0, 0.05, -0.03], [0.14, 0.10, 0.10], FRAME)
            box([0.0, 0.135, -0.03], [0.16, 0.07, 0.04], STEEL)
            box([0.0, 0.135, 0.06], [0.16, 0.07, 0.04], STEEL)
            box([0.0, 0.08, 0.10], [0.03, 0.03, 0.20], STEEL)
            box([0.0, 0.08, 0.20], [0.20, 0.016, 0.016], STEEL)
        }
        solid([0.0, height / 2.0, 0.0], [length, height, depth])
    }
}

export let ROLLING_TABLE_HEIGHT: f32 = 0.86
// Its length along X and its depth, without the handle.
export let ROLLING_TABLE_SIZE: any = [0.95, 0.58]
let WHEEL = 0.05
fn caster(x: f32, z: f32) -> any {
    return T.position(x, WHEEL, z) {
        T.position(-0.012, 0.0, 0.0).rotation(0.0, 0.0, -Math.pi / 2.0) {
            R.cylinder(WHEEL, 0.024, 16) { surface() C.rgba(DARK[0], DARK[1], DARK[2], 1.0) }
        }
        box([0.0, 0.055, 0.0], [0.045, 0.02, 0.05], STEEL)
    }
}
export fn rolling_table(name: str) -> any {
    let leg_low = 2.0 * WHEEL + 0.015
    let leg_x = ROLLING_TABLE_SIZE[0] / 2.0 - 0.04
    let leg_z = ROLLING_TABLE_SIZE[1] / 2.0 - 0.04
    let top = ROLLING_TABLE_HEIGHT
    return T {
        name = name
        box([0.0, top - 0.015, 0.0], [ROLLING_TABLE_SIZE[0], 0.03, ROLLING_TABLE_SIZE[1]], TOP)
        box([0.0, 0.26, 0.0], [ROLLING_TABLE_SIZE[0] - 0.06, 0.02, ROLLING_TABLE_SIZE[1] - 0.06], FRAME)
        for x in [-leg_x, leg_x] {
            for z in [-leg_z, leg_z] {
                box([x, (leg_low + top - 0.03) / 2.0, z], [0.035, top - 0.03 - leg_low, 0.035], FRAME)
                caster(x, z)
            }
        }
        // The push handle at its left end.
        for z in [-leg_z, leg_z] { box([-ROLLING_TABLE_SIZE[0] / 2.0 - 0.04, top - 0.05, z], [0.08, 0.02, 0.02], STEEL) }
        box([-ROLLING_TABLE_SIZE[0] / 2.0 - 0.08, top - 0.05, 0.0], [0.025, 0.025, 2.0 * leg_z + 0.02], STEEL)
        solid([0.0, top / 2.0, 0.0], [ROLLING_TABLE_SIZE[0], top, ROLLING_TABLE_SIZE[1]])
    }
}
