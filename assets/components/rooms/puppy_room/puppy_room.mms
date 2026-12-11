import { room_graph, room_box } from "../../room_graph.mms"
import { puppy_room_shell, puppy_surface } from "./shell.mms"
import { puppy_room_windows } from "./windows.mms"
import { puppy_room_door } from "./door.mms"
import { puppy_room_bed } from "./bed.mms"
import { puppy_room_bears } from "./bears.mms"
import { puppy_room_outside } from "./outside.mms"
import { puppy_room_pool_wing } from "./pool_wing.mms"

// The puppy room (docs/task/puppy-room-scene.md): a pink princess bedroom
// upstairs, entered from a beige hallway through a door left a little open.
// Inside, the bed is on the left with its headboard against the wall, and
// three windows in the far wall pour golden light across the room, onto
// teddy bears sitting against the door wall. The hall's right end turns away
// into a long leg that lightens toward two open-air pool rooms.
//
// Built in a frame where the windows face -z and the door wall is at z = 0
// with the hall beyond it (+z); the whole room is turned a quarter about +Y
// so a player spawned in the hall faces the door (players spawn facing -x).
//
// A room graph (room_graph.mms) draws your room and the rooms next to it:
// puppy_room, hall (the door's hall and its left leg), hall_right (the leg
// to the pools), pool_front and pool_back, in that chain. Everything keeps
// its collision either way. The sky turns golden from hall_right on, and
// the pool glow is drawn from the halls only, brighter the closer you are.
//
// player: the local player's movement root (the graph's zones and the
// outside's level of detail). Returns { root, sky (attach both), door
// (tick(dt) every frame, connect and disconnect for multiplayer), tick(dt)
// (every frame: the pool glow), graph, spawn, peer_spawn (world points in
// the hall, facing the door), dock_at, dock_yaw (player_dock's at and yaw:
// tucked in the hall's left leg, facing its dead end) }.

export fn puppy_room_layout() {
    return {
        // x0, x1, z0 (window wall), z1 (door wall).
        room = [-3.0, 3.0, -5.5, 0.0]
        height = 2.7
        wall = 0.12
        door = { x0 = -0.45 x1 = 0.45 height = 2.05 }
        // The hall runs from x_left to x_right, out to z1; at its left end it
        // turns away from the room between x_left and turn_x, to turn_z, and
        // at its right end between right_turn_x and x_right, to right_turn_z,
        // where the pool rooms begin.
        hall = { z1 = 1.52 x_left = -4.4 x_right = 10.0 turn_x = -3.0 turn_z = 9.0
            right_turn_x = 8.6 right_turn_z = 13.5 }
        // The Panels dock (player_dock's at: where its player stands) in the
        // hall's left leg, facing its dead end, the dock itself 0.35 m off it.
        dock_at = [-4.1, 0.0, 7.0]
        hall_light = [0.0, 0.0, 0.82]
        hall_light_reach = 7.0
        // The warm light by the leg's far end: dark at the corner, brighter
        // toward the pools.
        leg_light_intensity = 2.2
        leg_light_reach = 10.0
        windows = [-1.9, 0.0, 1.9]
        window_width = 1.1
        sill = 0.85
        window_top = 2.2
        outside_y = -3.2
        // Each pool hall (indoor-pool.mms), open to the sky.
        pool = { width = 8.2 length = 17.0 basin_width = 3.5 basin_length = 9.0 hall_height = 6.0 sun_intensity = 4.0 }
        // The pool glow's brightness: glow_near at the opening, falling to
        // glow_far at glow_reach m away or more.
        glow_near = 1.6
        glow_far = 0.25
        glow_reach = 14.0
    }
}

export fn puppy_room(player, options) {
    // options (optional): pools (true: the right leg leads to the two pool
    // rooms; false ends it in a wall), mobile (lamps unlit instead of
    // emissive, for renderers without the emissive base, e.g. Android).
    let pools = true
    let mobile = false
    if options {
        if options["pools"] != null { pools = options.pools }
        if options["mobile"] != null { mobile = options.mobile }
    }
    let layout = puppy_room_layout()
    layout.pools = pools
    layout.mobile = mobile
    let material = puppy_surface(0.35)
    let shell = puppy_room_shell(layout)
    let windows = puppy_room_windows(layout, material)
    let door = puppy_room_door(layout, material, "puppy_room")
    let bed = puppy_room_bed(layout.room[0], -2.9, material)
    let bears = puppy_room_bears(layout)
    let outside = puppy_room_outside(layout, player)
    let wing = null
    if pools { wing = puppy_room_pool_wing(layout) }

    // Room zones, from a little under each floor to its ceiling.
    let r = layout.room
    let hall = layout.hall
    let h = layout.height
    let room_zone = room_box("puppy_room_zone", r[0], r[1], -0.5, h, r[2], r[3])
    let hall_zone = room_box("puppy_room_hall_zone", hall.x_left, hall.x_right, -0.5, h, r[3], hall.z1)
    let left_leg_zone = room_box("puppy_room_left_leg_zone", hall.x_left, hall.turn_x, -0.5, h, hall.z1, hall.turn_z)
    let right_leg_zone = room_box("puppy_room_right_leg_zone", hall.right_turn_x, hall.x_right, -0.5, h, hall.z1, hall.right_turn_z)
    let zones = [room_zone, hall_zone, left_leg_zone, right_leg_zone]
    let front_zone = null
    let back_zone = null
    if pools {
        let f = wing.front_box
        front_zone = room_box("puppy_room_pool_front_zone", f[0], f[1], f[2], f[3], f[4], f[5])
        let b = wing.back_box
        back_zone = room_box("puppy_room_pool_back_zone", b[0], b[1], b[2], b[3], b[4], b[5])
        zones.push(front_zone)
        zones.push(back_zone)
    }

    let root = T.rotation(0.0, Math.pi / 2.0, 0.0) {
        name = "puppy_room"
        shell.root
        windows.root
        door.root
        bed.root
        bears.root
        outside.root
        for zone in zones { zone.spot }
    }
    if pools { root.attach(wing.root) }
    // The quarter turn takes local (x, y, z) to world (z, y, -x), and back.
    fn to_world(p) { return [p[2], p[1], -p[0]] }
    fn to_local(p) { return [-p[2], p[1], p[0]] }

    let graph = room_graph({ player = player local_point = to_local })
    graph.room({ id = "puppy_room" label = "Puppy room" zones = [room_zone.zone]
        views = [shell.room, windows.root, bed.root, bears.root, outside.root] })
    graph.room({ id = "hall" label = "Hall" zones = [hall_zone.zone, left_leg_zone.zone] views = [shell.hall] })
    graph.room({ id = "hall_right" label = "Hall to the pools" zones = [right_leg_zone.zone] views = [shell.right_hall] })
    graph.link("puppy_room", "hall")
    graph.link("hall", "hall_right")
    graph.draw_with(door.root, ["puppy_room", "hall"])
    if pools {
        graph.room({ id = "pool_front" label = "Pool" zones = [front_zone.zone] views = [wing.front]
            on_load = wing.build_front })
        graph.room({ id = "pool_back" label = "Back pool" zones = [back_zone.zone] views = [wing.back]
            on_load = wing.build_back })
        graph.link("hall_right", "pool_front")
        graph.link("pool_front", "pool_back")
        graph.draw_with(wing.entrance, ["hall_right", "pool_front"])
    }

    // The glow is the pools seen from the dark: drawn from the halls only.
    let glow = { on = false strength = -1.0 }
    fn set_glow(on) {
        glow.on = on && pools
        if pools { wing.glow.set_rendered(on) }
    }
    graph.on_change(fn(current) {
        set_glow(current == "hall" || current == "hall_right")
        outside.set_golden(current == "hall_right" || current == "pool_front" || current == "pool_back")
    })
    set_glow(false)
    graph.start("hall")

    fn tick(dt) {
        if !glow.on { return }
        let at = to_local(player.world_trs().translation)
        let dx = at[0] - wing.doorway[0]
        let dz = at[2] - wing.doorway[2]
        let t = Math.min(Math.sqrt(dx * dx + dz * dz) / layout.glow_reach, 1.0)
        let strength = layout.glow_near + (layout.glow_far - layout.glow_near) * t
        if Math.abs(strength - glow.strength) < 0.01 { return }
        glow.strength = strength
        wing.glow_material.set_input("intensity", strength)
    }

    return { root = root sky = outside.sky door = door tick = tick graph = graph
        spawn = to_world([0.0, 0.0, 1.0]) peer_spawn = to_world([0.9, 0.0, 0.9])
        // Facing local +Z (world +X): the dock frame's -Z turned there.
        dock_at = to_world(layout.dock_at) dock_yaw = -Math.pi / 2.0 }
}
