import { puppy_room_shell, puppy_surface } from "./shell.mms"
import { puppy_room_windows } from "./windows.mms"
import { puppy_room_door } from "./door.mms"
import { puppy_room_bed } from "./bed.mms"
import { puppy_room_bears } from "./bears.mms"
import { puppy_room_outside } from "./outside.mms"

// The puppy room (docs/task/puppy-room-scene.md): a pink princess bedroom
// upstairs, entered from a beige hallway through a door left a little open.
// Inside, the bed is on the left with its headboard against the wall, and
// three windows in the far wall pour golden light across the room, onto
// teddy bears sitting against the door wall.
//
// Built in a frame where the windows face -z and the door wall is at z = 0
// with the hall beyond it (+z); the whole room is turned a quarter about +Y
// so a player spawned in the hall faces the door (players spawn facing -x).
//
// player: the local player's movement root (for the outside's level of
// detail). Returns { root, sky (attach both), door (tick(dt) every frame,
// connect and disconnect for multiplayer), spawn, peer_spawn (world points
// in the hall, facing the door) }.

export fn puppy_room_layout() {
    return {
        // x0, x1, z0 (window wall), z1 (door wall).
        room = [-3.0, 3.0, -5.5, 0.0]
        height = 2.7
        wall = 0.12
        door = { x0 = -0.45 x1 = 0.45 height = 2.05 }
        // The hall runs from x_left to x_right, out to z1; at its left end it
        // turns away from the room between x_left and turn_x, to turn_z.
        hall = { z1 = 1.52 x_left = -4.4 x_right = 14.0 turn_x = -3.0 turn_z = 9.0 }
        hall_light = [0.0, 0.0, 0.82]
        hall_light_reach = 7.0
        windows = [-1.9, 0.0, 1.9]
        window_width = 1.1
        sill = 0.85
        window_top = 2.2
        outside_y = -3.2
    }
}

export fn puppy_room(player) {
    let layout = puppy_room_layout()
    let material = puppy_surface(0.35)
    let shell = puppy_room_shell(layout)
    let windows = puppy_room_windows(layout, material)
    let door = puppy_room_door(layout, material)
    let bed = puppy_room_bed(layout.room[0], -2.9, material)
    let bears = puppy_room_bears(layout, material)
    let outside = puppy_room_outside(layout, player)
    let root = T.rotation(0.0, Math.pi / 2.0, 0.0) {
        name = "puppy_room"
        shell.root
        windows.root
        door.root
        bed.root
        bears.root
        outside.root
    }
    // The quarter turn takes local (x, y, z) to world (z, y, -x).
    fn to_world(p) { return [p[2], p[1], -p[0]] }
    return { root = root sky = outside.sky door = door
        spawn = to_world([0.0, 0.0, 1.0]) peer_spawn = to_world([0.9, 0.0, 0.9]) }
}
