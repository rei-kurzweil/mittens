import { platform_concrete_surface } from "../materials/subway_platform_surfaces.mms"
import { fluorescent_light } from "../fluorescent_light.mms"
import { union_stairs, union_stairs_landing, union_stairs_walk } from "./union_stairs.mms"
import { hall_tiles, hall_concrete, hall_shell, hall_sign, span, HALL_WALL, HALL_CEILING } from "./hall_parts.mms"

// The stairs up from Bloor-Yonge's east platform to the old upper station
// (towns/subway_upper_station.mms): through a doorway in the platform's back
// wall, then two flights straight on (+X), coming up through a hole in the
// upper platform's floor.
//
// In the station's frame. options: name, wall (the back wall's inside face),
// wall_thick, doorway (one of subway_station_platform's east_doorways,
// UPPER_DOORWAY_WIDTH wide), underside (the upper floor slab's), platform
// (the upper platform's floor: union_stairs_landing's height).
// Returns { root, region ([centre, half size, yaw] and a second box, on the
// platform in front of the doorway: from further back nothing upstairs
// shows), hole ({ x0, x1, half_width }: the hole they come up through), turret
// (where one hangs just inside the doorway, looking up the stairs), walk
// (points on the floors from the platform to the top) }.
type UpperStairsOptions = { name: str, wall: f32, wall_thick: f32, doorway: any, underside: f32, platform: f32 }
export let UPPER_DOORWAY_WIDTH: f32 = 2.62
let WIDTH = 2.4
// The stairwell hugs the stairs' 10 cm guards.
let SHAFT_HALF = 1.31
let NECK = 1.2
// The hole starts this far along from the foot (2.2 m clear over the step
// there).
let UNDER_CEILING = 3.4
let APPROACH = 3.0
let T_WALL = 0.3
let FLOOR_COLOR = [0.66, 0.67, 0.67]

export fn upper_stairs(options: UpperStairsOptions) -> any {
    let name = options.name
    let z = options.doorway.z
    let landing = union_stairs_landing(0.0, 1.0)
    let x0 = options.wall + options.wall_thick
    let foot = x0 + NECK
    let hole_x = foot + UNDER_CEILING
    let top_x = foot + landing.far
    let under = options.underside - 0.01
    let ceiling = under - T_WALL
    let a = z - SHAFT_HALF
    let b = z + SHAFT_HALF
    let shell = hall_shell(name + "_shell", [
        { surface = hall_tiles() parts = [
            { color = HALL_WALL boxes = [
                span(x0, top_x, 0.0, under, a - T_WALL, a),
                span(x0, top_x, 0.0, under, b, b + T_WALL)
            ] },
            { color = FLOOR_COLOR boxes = [span(options.wall, foot, -0.5, 0.0, a, b)] }
        ] },
        { surface = hall_concrete() parts = [
            { color = HALL_CEILING boxes = [span(x0, hole_x, ceiling, under, a, b)] }
        ] }
    ])
    let stairs = union_stairs({ name = name + "_flights" center_x = 0.0 start_z = 0.0 direction = 1.0 width = WIDTH
        concrete = platform_concrete_surface("middle", 3.0) open_end = true })
    let root = T {
        name = name
        shell
        T.position(foot, 0.0, z).rotation(0.0, Math.pi / 2.0, 0.0) { stairs }
        hall_sign("Washrooms, security", [options.wall - 0.02, options.doorway.height + 0.25, z], -Math.pi / 2.0, 0.16)
    }
    for x in [foot + 0.8, hole_x - 0.8] {
        let lamp = fluorescent_light({ name = name + "_light_" + x intensity = 1.8 distance = 10.0 })
        let spot = T.position(x, ceiling, z).rotation(0.0, Math.pi / 2.0, 0.0) { lamp }
        root.attach(spot)
    }
    // Up them: the reverse of union_stairs_walk.
    let steps = union_stairs_walk()
    let walk = [[options.wall - 1.2, 0.0, z]]
    for i in range(len(steps)) {
        let step = steps[len(steps) - 1 - i]
        walk.push([foot + step[0], step[1], z])
    }
    // Up to eye height above the upper floor's zone, so the climb is never
    // outside both.
    let high = options.platform - 1.0
    return {
        root = root walk = walk hole = { x0 = hole_x x1 = top_x half_width = SHAFT_HALF }
        turret = { at = [x0 + NECK / 2.0, ceiling, z] yaw = -Math.pi / 2.0 pitch = -0.1 arm = 0.0 }
        region = [[(x0 + top_x) / 2.0, high / 2.0, z], [(top_x - x0) / 2.0, high / 2.0 + 0.5, SHAFT_HALF], 0.0,
            [[(options.wall - APPROACH + x0) / 2.0, ceiling / 2.0, z], [(x0 - options.wall + APPROACH) / 2.0, ceiling / 2.0 + 0.5, SHAFT_HALF + 1.5], 0.0]]
    }
}
