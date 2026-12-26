import { platform_concrete_surface } from "../materials/subway_platform_surfaces.mms"
import { fluorescent_light } from "../fluorescent_light.mms"
import { union_stairs, union_stairs_landing, union_stairs_walk } from "./union_stairs.mms"
import { hall_concrete, hall_shell, hall_sign, span, HALL_CONCRETE, HALL_CEILING } from "./hall_parts.mms"

// The stairs down from Line 2's platform to the security corridor: through a
// doorway in the platform's end wall, straight across from the foot of the
// stairs from Line 1, then down between the two tracks (and through the
// flare's floor) to a lobby under them, open on its +Z side.
//
// In the station's frame (Line 2 along X). options: name, x (the end wall's
// outside face), z (the platform's middle), level (Line 2's platform).
// Returns { root, region ([centre, half size, yaw] and a second box, for a
// Room), exit ([x, y, z]: the middle of the lobby's opening, on the floor,
// at the wall's outside), walk (points on the floors, doorway to lobby) }. The opening is SECURITY_LOBBY_OPENING wide and
// SECURITY_LOBBY_HEIGHT high.
type SecurityStairsOptions = { name: str, x: f32, z: f32, level: f32 }
let WIDTH = 2.4
// The shaft hugs the stairs' 10 cm guards.
let SHAFT_HALF = 1.31
let T_WALL = 0.3
// The end wall's doorway.
export let SECURITY_DOORWAY: any = { width = 2.62 height = 2.4 }
// The hole through the flare's floor, from the platform's end: the shaft
// with its walls. It ends where the steps are 2.3 m under the trackbed.
export let SECURITY_SHAFT: any = { half_width = 1.61 length = 10.3 }
export let SECURITY_LOBBY_OPENING: f32 = 2.5
export let SECURITY_LOBBY_HEIGHT: f32 = 3.0
let LOBBY = 3.2
// The underside of Line 2's trackbed, from its platform.
let TRACKBED = -1.8

export fn security_stairs(options: SecurityStairsOptions) -> any {
    let name = options.name
    let level = options.level
    let z = options.z
    let landing = union_stairs_landing(0.0, 1.0)
    let floor = level - landing.y
    let x0 = options.x
    let foot = x0 + landing.far
    let x1 = foot + LOBBY
    let shaft_x = x0 + SECURITY_SHAFT.length
    let under = level + TRACKBED - 0.01
    let roof = level + SECURITY_DOORWAY.height
    let a = z - SHAFT_HALF
    let b = z + SHAFT_HALF
    let exit_x = foot + LOBBY - SECURITY_LOBBY_OPENING / 2.0 - 0.05
    let open0 = exit_x - SECURITY_LOBBY_OPENING / 2.0
    let open1 = exit_x + SECURITY_LOBBY_OPENING / 2.0
    let head = floor + SECURITY_LOBBY_HEIGHT
    let shell = hall_shell(name + "_shell", [
        { surface = hall_concrete() parts = [
            { color = HALL_CONCRETE boxes = [
                span(x0, shaft_x, under, roof, a - T_WALL, a),
                span(x0, shaft_x, under, roof, b, b + T_WALL),
                span(shaft_x - T_WALL, shaft_x, under, roof, a, b),
                span(x0, x1 + T_WALL, floor, under, a - T_WALL, a),
                span(x0, open0, floor, under, b, b + T_WALL),
                span(open0, open1, head, under, b, b + T_WALL),
                span(open1, x1 + T_WALL, floor, under, b, b + T_WALL),
                span(x1, x1 + T_WALL, floor, under, a, b),
                span(foot, x1 + T_WALL, floor - T_WALL, floor, a - T_WALL, b + T_WALL)
            ] },
            { color = HALL_CEILING boxes = [
                span(x0, shaft_x, roof, roof + T_WALL, a - T_WALL, b + T_WALL),
                span(shaft_x - T_WALL, x1, under - 0.1, under, a, b)
            ] }
        ] }
    ])
    // Climbing toward -X from the foot.
    let stairs = union_stairs({ name = name + "_flights" center_x = 0.0 start_z = 0.0 direction = 1.0 width = WIDTH
        concrete = platform_concrete_surface("middle", 3.0) open_end = true })
    let root = T {
        name = name
        shell
        T.position(foot, floor, z).rotation(0.0, -Math.pi / 2.0, 0.0) { stairs }
    }
    for at in [[x0 + 3.0, roof], [foot + LOBBY / 2.0, under - 0.1]] {
        let lamp = fluorescent_light({ name = name + "_light_" + at[0] intensity = 1.8 distance = 10.0 })
        let spot = T.position(at[0], at[1], z).rotation(0.0, Math.pi / 2.0, 0.0) { lamp }
        root.attach(spot)
    }
    // On Line 2's side of the doorway.
    let sign = hall_sign("Security", [x0 - 0.42, roof + 0.25, z], -Math.pi / 2.0, 0.16)
    root.attach(sign)
    let walk = []
    for step in union_stairs_walk() { walk.push([foot - step[0], floor + step[1], z]) }
    walk.push([exit_x, floor, z])
    return {
        walk = walk root = root exit = [exit_x, floor, b + T_WALL]
        region = [[(x0 + shaft_x) / 2.0, (under + roof) / 2.0, z], [(shaft_x - x0) / 2.0, (roof - under) / 2.0 + 0.1, SHAFT_HALF], 0.0,
            [[(x0 + x1) / 2.0, (floor - 1.0 + under) / 2.0, z], [(x1 - x0) / 2.0, (under - floor + 1.0) / 2.0, SHAFT_HALF], 0.0]]
    }
}
