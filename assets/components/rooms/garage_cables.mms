import { f32, str, vec3 } from "types"
import { anime_surface } from "../materials/anime_surface.mms"
import { cable_parts, cable_piece } from "../cable_run.mms"
import { CONTROL } from "./garage_control_room.mms"
import { PIT, WELL, STAIR_LIGHTS, pit_light_x, stair_slope, stair_ceiling } from "./garage_pit.mms"

// The wiring of repair_garage.mms's lights, from the button panel in the
// control room: down behind its desk, up the wall and over the ceiling. Two go
// through the front wall onto a tray along the garage's +X wall, and up to the
// rows of ceiling lights. The other two go down to the vent (garage_vent.mms)
// and through it into the stairwell, under its ceiling, one to the stair lights
// and one on down into the trench, along its wall, to each red light.
//
// The four lie side by side all the way, in an order where none cross.
let RADIUS = 0.01
let BEND = 0.018
let APART = 0.03
let BACK = 0
let FRONT = 1
let STAIRS = 2
let TRENCH = 3
let COLORS = [[0.10, 0.10, 0.11], [0.10, 0.10, 0.11], [0.36, 0.38, 0.40], [0.46, 0.07, 0.06]]
let STEEL = [0.60, 0.62, 0.65]

// On the base board behind the desk, up the wall between window and door.
let BOARD_Z = CONTROL.z0 + 0.035
let RISER_X = 4.24
let OVER = CONTROL.height - 0.015
// Along the garage's +X wall.
let TRAY_X = CONTROL.x1 - 0.02
// In the vent and the stairwell: under the top, against the garage's wall.
let WELL_X = 6.74
let WELL_Y = WELL.headroom - 0.02
// In the trench: on its +Z wall, and under the slabs.
let TRENCH_Z = PIT.z1 - 0.02
let TRENCH_Y = -0.36
let SLAB_Y = -0.042
let UNDER = 0.02

fn tray_x(i: f32) -> f32 { return TRAY_X - i * APART }

// How far over each starts to run along +X, on the control room's ceiling.
fn over_z(i: f32) -> f32 { return 9.99 - i * APART }

// The path every cable starts with, from the panel to the +X wall.
fn trunk(i: f32) -> any {
    let o = i * APART
    let from_x = CONTROL.panel[0] + 0.045 - o
    let lying = CONTROL.panel[1] + 0.012
    return [
        [from_x, lying, CONTROL.panel_back], [from_x, lying, BOARD_Z], [from_x, 0.40 - o, BOARD_Z],
        [RISER_X + o, 0.40 - o, BOARD_Z], [RISER_X + o, OVER, BOARD_Z], [RISER_X + o, OVER, over_z(i)],
        [tray_x(i), OVER, over_z(i)],
    ]
}
fn add_run(parts: any, points: any) {
    for part in cable_parts(points, RADIUS, BEND) { parts.push(part) }
}
fn bundle(name: str, parts: any, color: vec3) -> any {
    return CombineMesh {
        name = name
        anime_surface()
        for part in parts { cable_piece(part, color) }
    }
}
fn block(position: vec3, size: vec3) -> any {
    return T.position(position[0], position[1], position[2]).scale(size[0], size[1], size[2]) {
        R.cube() { C.rgba(STEEL[0], STEEL[1], STEEL[2], 1.0) }
    }
}

// rows: where the garage's ceiling lights are.
type LightRows = { front_z: f32, back_z: f32, xs: any, ceiling: f32 }
export fn garage_cables(name: str, rows: LightRows) -> any {
    let runs = [[], [], [], []]
    // Joints and clips.
    let boxes = []

    // Up to a row of lights, from its first to its last.
    for row in [[BACK, rows.back_z], [FRONT, rows.front_z]] {
        let i = row[0]
        let z = row[1]
        let points = trunk(i)
        points.push([tray_x(i), OVER, z])
        points.push([tray_x(i), rows.ceiling - 0.015, z])
        points.push([rows.xs[0], rows.ceiling - 0.015, z])
        add_run(runs[i], points)
    }
    // Through the vent, to the top of the stairwell's sloped ceiling.
    for i in [STAIRS, TRENCH] {
        let x = WELL_X + (TRENCH - i) * APART
        let points = trunk(i)
        points.push([tray_x(i), WELL_Y, over_z(i)])
        points.push([x, WELL_Y, over_z(i)])
        points.push([x, WELL_Y, WELL.top])
        add_run(runs[i], points)
    }
    // From the foot of the stairs into the trench, to its farthest light.
    let foot_y = WELL.headroom - PIT.depth - UNDER
    add_run(runs[TRENCH], [
        [WELL_X, foot_y, WELL.foot + 0.01], [WELL_X, foot_y, TRENCH_Z],
        [WELL_X, TRENCH_Y, TRENCH_Z], [pit_light_x(0), TRENCH_Y, TRENCH_Z],
    ])
    for i in range(PIT.lights) {
        let x = pit_light_x(i)
        add_run(runs[TRENCH], [[x, TRENCH_Y, TRENCH_Z], [x, SLAB_Y, TRENCH_Z], [x, SLAB_Y, (PIT.z0 + PIT.z1) / 2.0]])
        boxes.push([[x, TRENCH_Y, TRENCH_Z], [0.05, 0.05, 0.035]])
    }
    // Where the straight runs meet the slope.
    boxes.push([[WELL_X + APART / 2.0, WELL_Y, WELL.top], [0.09, 0.035, 0.06]])
    boxes.push([[WELL_X, foot_y, WELL.foot], [0.05, 0.035, 0.05]])
    // And down to the vent.
    boxes.push([[CONTROL.x1 - 0.06, 2.95, over_z(2.5)], [0.14, 0.02, 0.08]])
    // Clips up the wall behind the desks.
    for y in [0.9, 1.8, 2.7] { boxes.push([[RISER_X + 1.5 * APART, y, BOARD_Z - 0.0125], [0.13, 0.025, 0.05]]) }

    // Along the slope: +Z is up it, y 0 the ceiling.
    let slope = stair_slope()
    let low = stair_ceiling(0.0, 0.0)
    let down = []
    let stairs = []
    add_run(down, [[WELL_X, -UNDER, 0.0], [WELL_X, -UNDER, slope.length]])
    let stair_x = WELL_X + APART
    let light_x = low[0]
    let last = STAIR_LIGHTS[0] * slope.length
    add_run(stairs, [[stair_x, -UNDER, slope.length], [stair_x, -UNDER, last], [light_x, -UNDER, last]])
    let first = STAIR_LIGHTS[1] * slope.length
    add_run(stairs, [[stair_x, -UNDER, first], [light_x, -UNDER, first]])

    let tray_middle = tray_x(0.5)
    let tray_end = CONTROL.z0 - 0.2
    let tray_length = tray_end - rows.front_z
    return T {
        name = name
        Raycastable.disabled()
        for i in range(4) { bundle(name + "_" + i, runs[i], COLORS[i]) }
        CombineMesh {
            name = name + "_fittings"
            anime_surface()
            for b in boxes { block(b[0], b[1]) }
            // The tray: a strip under the cables, held to the wall.
            block([tray_middle, OVER - RADIUS - 0.004, (tray_end + rows.front_z) / 2.0], [0.07, 0.008, tray_length])
            for k in range(6) {
                block([tray_middle + 0.01, OVER - RADIUS - 0.03, rows.front_z + (k + 0.5) * tray_length / 6.0], [0.07, 0.05, 0.03])
            }
        }
        T.position(0.0, low[1], low[2]).rotation(-slope.angle, 0.0, 0.0) {
            bundle(name + "_slope_trench", down, COLORS[TRENCH])
            bundle(name + "_slope_stairs", stairs, COLORS[STAIRS])
        }
    }
}
