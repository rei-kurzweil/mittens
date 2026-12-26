import { hall_tiles, hall_concrete, hall_shell, hall_sign, span, HALL_WALL, HALL_CEILING } from "./hall_parts.mms"
import { station_washroom } from "../station_washroom.mms"
import { subway_dark_surface } from "../towns/subway_loop_terrain.mms"
import { fluorescent_light } from "../fluorescent_light.mms"

// Bloor-Yonge's washrooms: a tiled hall running east (+X) from a doorway in
// the east platform's back wall, a washroom off each side of it past a
// short neck (which keeps them clear of the station's own room region), and
// an opening in its far end for the security hallway.
//
// In the station's frame. options: name, wall (the back wall's inside
// face), wall_thick, doorway (one of subway_station_platform's
// east_doorways).
// end_width: the far opening's width.
// Returns { end ([x, z], the far opening's outside, on the floor), hall,
// women, men } (each { root, region ([centre, half size,
// yaw], for a Room) }; women and men also { washroom }, a
// station_washroom result).
type WashroomHallOptions = { name: str, wall: f32, wall_thick: f32, doorway: any, end_width: f32 }
let NECK = 1.5
let T_WALL = 0.3
let HEIGHT = 3.0
let END_HEIGHT = 2.4
let WASHROOM_WIDTH = 8.0
let WASHROOM_DEPTH = 7.5
let FLOOR_COLOR = [0.66, 0.67, 0.67]

export fn washroom_hall(options: WashroomHallOptions) -> any {
    let name = options.name
    let tiles = hall_tiles()
    let dark = subway_dark_surface()
    let half = options.doorway.width / 2.0
    let z = options.doorway.z
    let x0 = options.wall + options.wall_thick
    let x1 = x0 + NECK
    let x2 = x1 + WASHROOM_WIDTH + 2.0 * T_WALL
    let x3 = x2 + T_WALL
    let end_half = options.end_width / 2.0
    // The washrooms' own walls are the hall's sides past the neck.
    let shell = hall_shell(name + "_shell", [
        { surface = tiles parts = [
            { color = HALL_WALL boxes = [
                span(x0, x1, 0.0, HEIGHT, z - half - T_WALL, z - half),
                span(x0, x1, 0.0, HEIGHT, z + half, z + half + T_WALL),
                span(x2, x3, 0.0, HEIGHT, z - half - T_WALL, z - end_half),
                span(x2, x3, 0.0, HEIGHT, z + end_half, z + half + T_WALL),
                span(x2, x3, END_HEIGHT, HEIGHT, z - end_half, z + end_half)
            ] },
            // Under the station's wall and every doorway too.
            { color = FLOOR_COLOR boxes = [span(options.wall, x3, -0.5, 0.0, z - half - T_WALL, z + half + T_WALL)] }
        ] },
        { surface = hall_concrete() parts = [
            { color = HALL_CEILING boxes = [span(x0, x2 + T_WALL, HEIGHT, HEIGHT + T_WALL, z - half, z + half)] }
        ] }
    ])
    let hall = T {
        name = name
        shell
        hall_sign("Security", [x2 - 0.02, END_HEIGHT + 0.25, z], -Math.pi / 2.0, 0.16)
        hall_sign("Washrooms, security", [options.wall - 0.02, options.doorway.height + 0.25, z], -Math.pi / 2.0, 0.16)
    }
    for x in [x1 + 1.5, x2 - 1.5] {
        let lamp = fluorescent_light({ name = name + "_light_" + x intensity = 1.4 distance = 8.0 })
        let spot = T.position(x, HEIGHT, z).rotation(0.0, Math.pi / 2.0, 0.0) { lamp }
        hall.attach(spot)
    }
    // side -1: off the hall's -Z side, its doorway facing +Z; 1 the other way.
    fn off(side: f32, id: str, sign: str) -> any {
        let built = station_washroom({ name = name + "_" + id sign = sign width = WASHROOM_WIDTH depth = WASHROOM_DEPTH
            floor_y = 0.0 ceiling = HEIGHT dark = dark tiles = tiles.material })
        let centre = [(x1 + x2) / 2.0, 0.0, z + side * (half + T_WALL + WASHROOM_DEPTH / 2.0)]
        let yaw = 0.0
        if side > 0.0 { yaw = Math.pi }
        let root = T.position(centre[0], 0.0, centre[2]).rotation(0.0, yaw, 0.0) { built.root }
        return { root = root washroom = built
            region = [[centre[0], HEIGHT / 2.0, centre[2]], [WASHROOM_WIDTH / 2.0, HEIGHT / 2.0 + 0.5, WASHROOM_DEPTH / 2.0], 0.0] }
    }
    return {
        end = [x3, z]
        hall = { root = hall region = [[(x0 + x2) / 2.0, HEIGHT / 2.0, z], [(x2 - x0) / 2.0, HEIGHT / 2.0 + 0.5, half], 0.0] }
        women = off(-1.0, "women", "Women")
        men = off(1.0, "men", "Men")
    }
}
