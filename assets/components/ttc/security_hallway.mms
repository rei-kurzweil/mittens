import { hall_concrete, hall_shell, span, HALL_CONCRETE, HALL_CEILING } from "./hall_parts.mms"
import { fluorescent_light } from "../fluorescent_light.mms"
import { blast_door } from "../blast_door.mms"

// The way to Line 1's security room, off Bloor-Yonge's washroom hall: a
// concrete hallway to a blast door in a thick bulkhead, and the floor on
// under the room past it (ttc/line_security.mms builds the room).
//
// Frame: the hallway runs from the origin along local +Z, floor at y = 0;
// its opening is SECURITY_HALLWAY_WIDTH wide. options: name.
// Returns { root, region ([centre, half size, yaw], for a Room), room ({ at
// (the middle of a control_room's floor, its doorway facing -Z), width,
// depth, height }), door (the blast_door, open), door_root (its node, with
// its housing), buttons ([{ at, yaw }]: a spot each side of the door for
// its button) }.
type SecurityHallwayOptions = { name: str }
export let SECURITY_HALLWAY_WIDTH: f32 = 2.4
let HALF = SECURITY_HALLWAY_WIDTH / 2.0
let WALL = 0.3
let SLAB = 0.3
let LENGTH = 6.0
let HEIGHT = 2.8
// The blast door's bulkhead: DOOR_DEPTH thick, the slab sliding (+X) into
// the pocket between its two skins.
let DOOR_WIDTH = 1.4
let DOOR_HEIGHT = 2.4
let DOOR_DEPTH = 0.7
let SKIN = 0.1
let ROOM = [8.0, 7.0, 3.4]
let CONTROL_ROOM_WALL = 0.3

export fn security_hallway(options: SecurityHallwayOptions) -> any {
    let name = options.name
    let concrete = hall_concrete()
    let end = LENGTH + DOOR_DEPTH
    let door_half = DOOR_WIDTH / 2.0
    let pocket = door_half + 1.8
    let room_half = ROOM[0] / 2.0 + CONTROL_ROOM_WALL
    let shell = hall_shell(name + "_shell", [
        { surface = concrete parts = [
            { color = HALL_CONCRETE boxes = [
                span(-HALF - WALL, -HALF, 0.0, HEIGHT, 0.0, LENGTH),
                span(HALF, HALF + WALL, 0.0, HEIGHT, 0.0, LENGTH),
                span(-HALF - WALL, HALF + WALL, -SLAB, 0.0, 0.0, end),
                span(-room_half, room_half, -SLAB, 0.0, end, end + ROOM[1] + 2.0 * CONTROL_ROOM_WALL)
            ] },
            { color = HALL_CEILING boxes = [span(-HALF - WALL, HALF + WALL, HEIGHT, HEIGHT + SLAB, 0.0, LENGTH)] }
        ] }
    ])
    let housing = hall_shell(name + "_door_housing", [
        { surface = concrete parts = [{ color = HALL_CONCRETE boxes = [
            span(-HALF - WALL, -door_half, 0.0, HEIGHT + SLAB, LENGTH, end),
            span(-door_half, door_half, DOOR_HEIGHT, HEIGHT + SLAB, LENGTH, end),
            span(door_half, pocket, 0.0, HEIGHT + SLAB, LENGTH, LENGTH + SKIN),
            span(door_half, pocket, 0.0, HEIGHT + SLAB, end - SKIN, end)
        ] }] }
    ])
    // 5 cm into the jamb and the pocket when shut, clear of the opening
    // when open.
    let door = blast_door({ name = name + "_blast_door" size = [DOOR_WIDTH + 0.1, DOOR_HEIGHT, DOOR_DEPTH - 2.0 * SKIN - 0.1]
        slide = [DOOR_WIDTH + 0.2, 0.0, 0.0] })
    let door_root = T {
        name = name + "_door"
        housing
        T.position(0.0, DOOR_HEIGHT / 2.0, LENGTH + DOOR_DEPTH / 2.0) { door.root }
    }
    let root = T { name = name shell }
    for z in [1.5, 4.5] {
        let lamp = fluorescent_light({ name = name + "_light_" + z intensity = 1.6 distance = 9.0 })
        let spot = T.position(0.0, HEIGHT, z) { lamp }
        root.attach(spot)
    }
    // The region starts back through the wall it opens off.
    return {
        root = root region = [[0.0, HEIGHT / 2.0, (end - WALL) / 2.0], [HALF, HEIGHT / 2.0 + 0.2, (end + WALL) / 2.0], 0.0]
        room = { at = [0.0, 0.0, end + CONTROL_ROOM_WALL + ROOM[1] / 2.0] width = ROOM[0] depth = ROOM[1] height = ROOM[2] }
        door = door door_root = door_root
        buttons = [{ at = [-0.95, 1.2, LENGTH - 0.03] yaw = Math.pi },
            { at = [-1.05, 1.2, end + CONTROL_ROOM_WALL + 0.03] yaw = 0.0 }]
    }
}
