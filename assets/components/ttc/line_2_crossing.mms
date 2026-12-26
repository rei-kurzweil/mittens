import { subway_station_platform, STATION_PLATFORM_WIDTH, subway_station_section } from "../subway_station_platform.mms"
import { subway_station_flare, FLARE_LENGTH } from "../subway_station_flare.mms"
import { subway_line_tunnel } from "../subway_line_tunnel.mms"
import { platform_concrete_surface } from "../materials/subway_platform_surfaces.mms"
import { fluorescent_light } from "../fluorescent_light.mms"
import { union_stairs, union_stairs_landing, union_stairs_walk } from "./union_stairs.mms"
import { SECURITY_DOORWAY, SECURITY_SHAFT } from "./security_stairs.mms"
import { hall_tiles, hall_concrete, hall_shell, hall_sign, span, HALL_WALL, HALL_CEILING } from "./hall_parts.mms"

// A bit of Line 2 under Bloor-Yonge, crossing Line 1 square on directly
// beneath it, as the real lines do: its centre platform (Yonge) between its
// two tracks, a flare and a walled-off stretch of tunnel each way, and
// stairs from it up to a doorway in Line 1's east platform. A doorway in the platform's end wall, across from the foot
// of those stairs, is for the stairs on down to the security corridor
// (security_stairs.mms). No trains yet.
//
// In Line 1's station frame (its tracks along Z, its platforms at y = 0);
// Line 2 runs along X. options: name, wall (the east platform's back wall's
// inside face), wall_thick, doorway (one of subway_station_platform's
// east_doorways, LINE_2_DOORWAY_WIDTH wide).
// Returns { station, stairwell } (each { root, region ([centre, half size,
// yaw]) }; the stairwell's also turret: where one hangs just inside the doorway,
// looking down the stairs), end ({ x, z, level }: that end wall's outside, for
// security_stairs), walk (points on the floors from Line 1's platform to that
// doorway) }; the flight itself draws with the station). The stairwell's has a
// second box, on Line 1's platform in front of the doorway: from further
// back nothing of Line 2 shows down the stairs, so it needn't be drawn.
type Line2CrossingOptions = { name: str, wall: f32, wall_thick: f32, doorway: any }
let STAIR_WIDTH = 2.4
// The stairwell hugs the stairs' 10 cm guards.
let SHAFT_HALF = 1.31
export let LINE_2_DOORWAY_WIDTH: f32 = 2.62
let LENGTH = 54.0
let STUB = 30.0
// Line 2's middle, east of Line 1's: leaves the stairs' foot room before
// the platform's end wall.
let CENTRE_X = 4.0
// Level floor from the doorway to the top of the stairs.
let NECK = 1.2
// The platform's ceiling starts over the stairs' lower flight this far up
// from their foot (2.3 m clear over the step there).
let UNDER_CEILING = 3.0
let APPROACH = 3.0
let HEIGHT = 3.0
let T_WALL = 0.3
let FLOOR_COLOR = [0.66, 0.67, 0.67]

export fn line_2_crossing(options: Line2CrossingOptions) -> any {
    let name = options.name
    let z = options.doorway.z
    let landing = union_stairs_landing(0.0, 1.0)
    let level = -landing.y
    let x0 = options.wall + options.wall_thick
    let top_x = x0 + NECK
    let foot_x = top_x + landing.far
    let hole_x = foot_x - UNDER_CEILING

    // Built along local Z, then turned a quarter so +Z runs along +X.
    let platform = subway_station_platform({
        name = name + "_station" label = "Yonge" length = LENGTH wall_tiles = "brick" layout = "island"
        end_doorway = SECURITY_DOORWAY
        ceiling_opening = { half_width = SHAFT_HALF z0 = top_x - CENTRE_X z1 = hole_x - CENTRE_X }
    })
    let section = subway_station_section("island", STATION_PLATFORM_WIDTH)
    let opening = Math.max(-section.opening[0], section.opening[1])
    let half = LENGTH / 2.0 + FLARE_LENGTH
    let line = T.position(CENTRE_X, level, z).rotation(0.0, Math.pi / 2.0, 0.0) {
        name = name + "_line"
        platform.root
    }
    for end in [-1.0, 1.0] {
        // A flare is built from its tunnel end in, a tunnel from the flare out.
        let hole = null
        if end > 0.0 { hole = SECURITY_SHAFT }
        let flare = subway_station_flare({ name = name + "_flare_" + end length = FLARE_LENGTH opening_half = opening track_x = section.track_x
            floor_opening = hole })
        let tunnel = subway_line_tunnel({ name = name + "_tunnel_" + end length = STUB alcove_side = 1.0 end_wall = true })
        let inward = 0.0
        let outward = Math.pi
        if end > 0.0 { inward = Math.pi outward = 0.0 }
        let flare_spot = T.position(0.0, 0.0, end * half).rotation(0.0, inward, 0.0) { flare.root }
        let tunnel_spot = T.position(0.0, 0.0, end * half).rotation(0.0, outward, 0.0) { tunnel.root }
        line.attach(flare_spot)
        line.attach(tunnel_spot)
    }
    // Climbing toward -X from the foot.
    let stairs = union_stairs({ name = name + "_stairs" center_x = 0.0 start_z = 0.0 direction = 1.0 width = STAIR_WIDTH
        concrete = platform_concrete_surface("middle", 3.0) open_end = true })
    let stairs_spot = T.position(foot_x, level, z).rotation(0.0, -Math.pi / 2.0, 0.0) { stairs }
    let station = T {
        name = name
        line
        stairs_spot
        hall_sign("Line 1", [hole_x + 0.02, level + platform.platform_ceiling - 0.2, z], Math.pi / 2.0, 0.2)
    }

    // The stairwell from Line 2's roof up past Line 1's platform level.
    let roof = level + platform.platform_ceiling + 0.3
    let a = z - SHAFT_HALF
    let b = z + SHAFT_HALF
    let shell = hall_shell(name + "_stairwell_shell", [
        { surface = hall_tiles() parts = [
            { color = HALL_WALL boxes = [
                span(x0, hole_x + T_WALL, roof, HEIGHT, a - T_WALL, a),
                span(x0, hole_x + T_WALL, roof, HEIGHT, b, b + T_WALL),
                span(hole_x, hole_x + T_WALL, roof, HEIGHT, a, b)
            ] },
            { color = FLOOR_COLOR boxes = [span(options.wall, top_x, -0.5, 0.0, a, b)] }
        ] },
        { surface = hall_concrete() parts = [
            { color = HALL_CEILING boxes = [span(x0, hole_x + T_WALL, HEIGHT, HEIGHT + T_WALL, a - T_WALL, b + T_WALL)] }
        ] }
    ])
    let stairwell = T {
        name = name + "_stairwell"
        shell
        hall_sign("Line 2", [options.wall - 0.02, options.doorway.height + 0.25, z], -Math.pi / 2.0, 0.16)
    }
    for x in [top_x + 1.5, hole_x - 2.0] {
        let lamp = fluorescent_light({ name = name + "_stairwell_light_" + x intensity = 1.8 distance = 10.0 })
        let spot = T.position(x, HEIGHT, z).rotation(0.0, Math.pi / 2.0, 0.0) { lamp }
        stairwell.attach(spot)
    }
    // The station's region up to its roof, the stairwell's on from a little
    // under that, so walking the stairs is never outside both.
    let bottom = level - 2.0
    // On foot from Line 1's platform down to the end wall's doorway.
    let walk = [[options.wall - 1.2, 0.0, z], [x0 + NECK / 2.0, 0.0, z]]
    for step in union_stairs_walk() { walk.push([foot_x - step[0], level + step[1], z]) }
    walk.push([CENTRE_X + LENGTH / 2.0 - 1.0, level, z])
    return {
        walk = walk
        end = { x = CENTRE_X + LENGTH / 2.0 z = z level = level }
        station = { root = station region = [[CENTRE_X, (bottom + roof) / 2.0, z], [half + STUB, (roof - bottom) / 2.0, opening + 1.0], 0.0] }
        stairwell = { root = stairwell turret = { at = [x0 + NECK / 2.0, HEIGHT, z] yaw = -Math.pi / 2.0 pitch = -0.45 arm = 0.0 }
            region = [[(x0 + hole_x) / 2.0, (roof - 0.4 + HEIGHT) / 2.0, z],
            [(hole_x - x0) / 2.0, (HEIGHT - roof + 0.4) / 2.0, SHAFT_HALF], 0.0,
            [[(options.wall - APPROACH + x0) / 2.0, HEIGHT / 2.0, z], [(x0 - options.wall + APPROACH) / 2.0, HEIGHT / 2.0 + 0.5, SHAFT_HALF + 1.5], 0.0]] }
    }
}
