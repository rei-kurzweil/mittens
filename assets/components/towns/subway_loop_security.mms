import { anime_surface } from "../materials/anime_surface.mms"
import { pool_tile_material } from "../materials/pool_tiles.mms"
import { ground_surface } from "../materials/ground_surfaces.mms"
import { fluorescent_light } from "../fluorescent_light.mms"
import { pipe_bundle } from "../pipe_bundle.mms"
import { indoor_pool } from "../rooms/indoor-pool.mms"
import { subway_wall_map } from "./subway_loop_wall_map.mms"
import { blast_door } from "../blast_door.mms"
import { surveillance_camera } from "../control_room/surveillance_camera.mms"
import { control_room } from "../control_room/control_room.mms"
import { toilet } from "../toilet.mms"
import { washroom_sink, hand_dryer, paper_towel_dispenser } from "../washroom_fixtures.mms"

// The Subway Station map's security wing (subway_loop_layout's security):
// from the upper platform a corridor runs west to a stairwell that goes back
// down (two flights, a landing between), then on to the security room
// (control_room: three monitors with keyboards, a stool, a viewing scope).
// Surveillance cameras on the ceilings round the stations feed its monitors
// and scope. A branch off the corridor leads north to a women's washroom,
// built the first time you come near it.
//
// dark: the walls' material (subway_dark_surface). player: the local player
// (make_rooftop_player's result; its head, XR camera and rider drive the
// scope). options (all optional): on_capture(camera_index) (passed to the
// control room).
// Returns { root, room, cameras, dispose() } (dispose before removing root).
let TILES = "assets/textures/pool/white-tiles-surface.png"
let WALL = [0.62, 0.62, 0.61]
let CEILING = [0.22, 0.23, 0.25]
// How long a choke-point door stays shut, and how long before it can be shut
// again (seconds).
let DOOR_SECONDS = 30.0
let TILE_COLOR = [0.92, 0.92, 0.90]
let STEP_COLOR = [0.62, 0.62, 0.62]
let CAUTION = [1.0, 0.80, 0.08]

fn box_span(x0, x1, y0, y1, z0, z1) {
    return { position = [(x0 + x1) / 2.0, (y0 + y1) / 2.0, (z0 + z1) / 2.0] size = [x1 - x0, y1 - y0, z1 - z0] }
}
fn cube(part, color) {
    return T.position(part.position[0], part.position[1], part.position[2]).scale(part.size[0], part.size[1], part.size[2]) {
        R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
    }
}
fn solid(part) {
    return T.position(part.position[0], part.position[1], part.position[2]).scale(part.size[0], part.size[1], part.size[2]) {
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
    }
}

// The washroom: walls with a doorway in its +Z side, a row of stalls with
// toilets along the back, sinks and a dryer by the door. Built in its own
// frame (spec: its middle x, z, width and depth) turned so the doorway faces
// east, onto the hallway.
fn washroom(spec, floor_y, ceiling, dark, tiles) {
    let room = { min_x = -spec.width / 2.0 max_x = spec.width / 2.0 min_z = -spec.depth / 2.0 max_z = spec.depth / 2.0 }
    let t = 0.3
    let door = [(room.min_x + room.max_x) / 2.0 - 0.7, (room.min_x + room.max_x) / 2.0 + 0.7]
    let walls = [
        box_span(room.min_x - t, room.max_x + t, floor_y, ceiling, room.min_z - t, room.min_z),
        box_span(room.min_x - t, room.min_x, floor_y, ceiling, room.min_z, room.max_z),
        box_span(room.max_x, room.max_x + t, floor_y, ceiling, room.min_z, room.max_z),
        box_span(room.min_x - t, door[0], floor_y, ceiling, room.max_z, room.max_z + t),
        box_span(door[1], room.max_x + t, floor_y, ceiling, room.max_z, room.max_z + t),
        box_span(door[0], door[1], floor_y + 2.4, ceiling, room.max_z, room.max_z + t),
    ]
    let ceiling_part = box_span(room.min_x - t, room.max_x + t, ceiling, ceiling + t, room.min_z - t, room.max_z + t)
    let floor = box_span(room.min_x, room.max_x, floor_y - 2.5, floor_y, room.min_z, room.max_z)
    // Three stalls along the back wall, 1.2 m wide, partitions between.
    let stall_parts = []
    let fixtures = T { name = "subway_washroom_fixtures" }
    for i in range(3) {
        let x0 = room.min_x + 0.4 + i * 1.3
        stall_parts.push(box_span(x0, x0 + 0.04, floor_y + 0.15, floor_y + 2.0, room.min_z, room.min_z + 1.6))
        let seat = T.position(x0 + 0.65, floor_y, room.min_z + 0.45).rotation(0.0, Math.pi, 0.0) { toilet() }
        fixtures.attach(seat)
    }
    stall_parts.push(box_span(room.min_x + 0.4 + 3.0 * 1.3, room.min_x + 0.44 + 3.0 * 1.3, floor_y + 0.15, floor_y + 2.0,
        room.min_z, room.min_z + 1.6))
    // Sinks along the east wall, facing west.
    stall_parts.push(box_span(room.max_x - 0.6, room.max_x, floor_y, floor_y + 0.85, room.min_z + 2.0, room.min_z + 5.0))
    for z in [room.min_z + 2.6, room.min_z + 4.4] {
        let sink = T.position(room.max_x - 0.3, floor_y + 0.86, z).rotation(0.0, -Math.pi / 2.0, 0.0) { washroom_sink() }
        fixtures.attach(sink)
    }
    let dryer = T.position(room.max_x - 0.05, floor_y + 1.2, room.max_z - 1.0).rotation(0.0, -Math.pi / 2.0, 0.0) { hand_dryer() }
    fixtures.attach(dryer)
    let towels = T.position(room.max_x - 0.05, floor_y + 1.3, room.min_z + 5.6).rotation(0.0, -Math.pi / 2.0, 0.0) { paper_towel_dispenser() }
    fixtures.attach(towels)
    let lamp = fluorescent_light({ name = "subway_washroom_light" intensity = 2.0 distance = 9.0 })
    let lamp_spot = T.position((room.min_x + room.max_x) / 2.0, ceiling, (room.min_z + room.max_z) / 2.0) { lamp }
    let sign = Text { "Women" C.rgba(0.95, 0.75, 0.85, 1.0) }
    let sign_spot = T.position(door[0], floor_y + 2.5, room.max_z + t + 0.01).scale(0.12, 0.12, 0.12) { Raycastable.disabled() sign }
    return T.position(spec.x, 0.0, spec.z).rotation(0.0, Math.pi / 2.0, 0.0) {
        name = "subway_washroom"
        CombineMesh {
            name = "subway_washroom_walls"
            tiles
            Texture.with_uri(TILES)
            TextureFiltering.linear()
            for part in walls { cube(part, TILE_COLOR) }
        }
        CombineMesh {
            name = "subway_washroom_fittings"
            dark
            for part in stall_parts { cube(part, [0.70, 0.72, 0.76]) }
            cube(ceiling_part, CEILING)
        }
        CombineMesh {
            name = "subway_washroom_floor"
            tiles
            Texture.with_uri(TILES)
            TextureFiltering.linear()
            cube(floor, TILE_COLOR)
        }
        for part in walls { solid(part) }
        for part in stall_parts { solid(part) }
        solid(floor)
        fixtures
        lamp_spot
        sign_spot
    }
}

export fn subway_loop_security(layout, dark, player, options) {
    let wing = layout.security
    let upper = layout.upper
    let tiles = pool_tile_material("middle", 0.0)
    let concrete = ground_surface("concrete", "middle")
    let paint = anime_surface()
    let t = 0.3
    let top = upper.platform_top
    let floor_y = 0.0
    let z0 = wing.min_z
    let z1 = wing.max_z
    let ceiling = wing.ceiling
    let corridor_x = [wing.stair_top_x, upper.hall.min_x - t]

    // The stairs: two flights west from the corridor's end, a landing
    // between, down to the floor.
    let drop = (top - floor_y) / (2.0 * wing.steps)
    let flight = wing.steps * wing.step_run
    let landing_x = [wing.stair_top_x - flight - wing.landing, wing.stair_top_x - flight]
    let bottom_x = landing_x[0] - flight
    let steps = []
    let fine_steps = []
    fn add_flight(start_x, start_y) {
        for i in range(wing.steps) {
            let x1 = start_x - i * wing.step_run
            let x0 = x1 - wing.step_run
            let height = start_y - (i + 1) * drop
            steps.push(box_span(x0, x1, floor_y, height, z0, z1))
            for k in range(5) {
                let f1 = x1 - k * wing.step_run / 5.0
                fine_steps.push(box_span(f1 - wing.step_run / 5.0, f1, floor_y, start_y - (i + (k + 1) / 5.0) * drop, z0, z1))
            }
        }
    }
    add_flight(wing.stair_top_x, top)
    let landing_y = top - wing.steps * drop
    add_flight(landing_x[0], landing_y)
    let landing = box_span(landing_x[0], landing_x[1], floor_y, landing_y, z0, z1)

    // The room, turned so its doorway faces east, onto the corridor's end.
    let room_spec = wing.room
    let room_door_x = room_spec.x + room_spec.depth / 2.0
    let branch = wing.washroom_hall
    let bend = wing.pool_hall
    let parts = [
        // The corridor's floor at the platform's height, its walls (the
        // north one open onto the washroom branch) and the ceiling over the
        // corridor, stairwell and lower hallway.
        box_span(corridor_x[0], corridor_x[1], upper.floor - 1.0, top, z0, z1),
        box_span(corridor_x[0], corridor_x[1], upper.floor - 1.0, ceiling, z1, z1 + t),
        box_span(corridor_x[0], branch.min_x, upper.floor - 1.0, ceiling, z0 - t, z0),
        box_span(branch.max_x, corridor_x[1], upper.floor - 1.0, ceiling, z0 - t, z0),
        box_span(room_door_x, corridor_x[0], floor_y, ceiling, z1, z1 + t),
        box_span(room_door_x, corridor_x[0], floor_y, ceiling, z0 - t, z0),
        // The end wall over the room's doorway.
        box_span(room_door_x, room_door_x + t, room_spec.height + t, ceiling, z0 - t, z1 + t),
    ]
    // Ceilings: darker than walls and floors.
    let ceilings = [
        box_span(room_door_x, corridor_x[1], ceiling, ceiling + t, z0 - t, z1 + t),
        box_span(branch.min_x - t, branch.max_x + t, ceiling, ceiling + t, branch.min_z - t, z0),
        box_span(bend.min_x, branch.min_x, ceiling, ceiling + t, bend.min_z - t, bend.max_z + t),
    ]
    // The tiled hallway: north off the corridor past the washroom's door (on
    // its west side), round the bend west to the pool hall's entrance.
    let washroom_door = [wing.washroom.z - 0.7, wing.washroom.z + 0.7]
    let tiled = [
        box_span(branch.min_x, branch.max_x, upper.floor - 1.0, top, branch.min_z, z0),
        box_span(bend.min_x, branch.min_x, upper.floor - 1.0, top, bend.min_z, bend.max_z),
        box_span(branch.max_x, branch.max_x + t, upper.floor - 1.0, ceiling, branch.min_z - t, z0),
        box_span(bend.min_x, branch.max_x + t, upper.floor - 1.0, ceiling, branch.min_z - t, branch.min_z),
        box_span(branch.min_x - t, branch.min_x, upper.floor - 1.0, ceiling, bend.max_z, washroom_door[0]),
        box_span(branch.min_x - t, branch.min_x, upper.floor - 1.0, ceiling, washroom_door[1], z0),
        box_span(branch.min_x - t, branch.min_x, top + 2.4, ceiling, washroom_door[0], washroom_door[1]),
        box_span(bend.min_x, branch.min_x - t, upper.floor - 1.0, ceiling, bend.max_z, bend.max_z + t),
    ]

    // Surveillance cameras round the stations, on their ceilings, each with a
    // gun beside it: a plasma rifle on the first, machine pistols on the rest.
    let hall = layout.hall
    let camera_specs = [
        { label = "Platform east" position = [hall.max_x - 4.0, layout.tunnel.height, layout.platform.min_z + 1.5] yaw = Math.pi / 2.0 pitch = -0.35 gun = "plasma" },
        { label = "Platform west" position = [hall.min_x + 3.0, layout.tunnel.height, layout.straight_z - 2.0] yaw = -Math.pi / 2.0 pitch = -0.35 },
        { label = "Upper platform" position = [upper.hall.min_x + 2.0, upper.ceiling, upper.hall.min_z + 2.0] yaw = -2.68 pitch = -0.4 },
        { label = "East portal" position = [58.9, layout.tunnel.height, -7.9] yaw = Math.pi pitch = -0.15 },
    ]
    // What armed turrets shoot at: the local player's head (players over the
    // network and NPCs join this list later).
    fn turret_targets() { return [player.head.world_trs().translation] }
    let cameras = []
    let mounts = T { name = "subway_surveillance_cameras" }
    for i in range(len(camera_specs)) {
        let spec = camera_specs[i]
        let camera = surveillance_camera({
            name = "subway_camera_" + i label = spec.label yaw = spec.yaw pitch = spec.pitch gun = spec["gun"]
            targets = turret_targets
        })
        let spot = T.position(spec.position[0], spec.position[1], spec.position[2]) { camera.root }
        mounts.attach(spot)
        cameras.push(camera)
    }

    let scope = null
    let view = player.xr_camera()
    let rider = query("#local_xr_rider")
    if view {
        scope = { head = player.head player_view = view rider = rider camera_view = player.camera_view }
    }
    // Blast doors at the choke points, shut from the map's buttons: the
    // lower platform's door into its stairwell and the upper station's door
    // into this corridor stay shut DOOR_SECONDS, then open and can't be shut
    // again for DOOR_SECONDS; the security room's door stays shut until
    // opened. Each slides into the wall beside its opening.
    let platform = layout.platform
    let well = layout.stairwell
    let door_specs = [
        { label = "Stairwell" timed = true position = [(well.min_x + well.foot_x) / 2.0, platform.top + 1.3, layout.hall.min_z - 0.15]
            yaw = 0.0 size = [well.foot_x - well.min_x, 2.6, 0.24] slide = [well.foot_x - well.min_x, 0.0, 0.0] },
        { label = "Corridor" timed = true position = [upper.hall.min_x - 0.15, top + 1.3, (z0 + z1) / 2.0]
            yaw = Math.pi / 2.0 size = [z1 - z0, 2.6, 0.24] slide = [z1 - z0, 0.0, 0.0] },
        { label = "Security" timed = false position = [room_door_x + 0.15, 1.2, room_spec.z]
            yaw = Math.pi / 2.0 size = [1.4, 2.4, 0.24] slide = [1.4, 0.0, 0.0] },
    ]
    let doors = []
    let door_spots = T { name = "subway_blast_doors" }
    let map_doors = []
    for i in range(len(door_specs)) {
        let spec = door_specs[i]
        let door = blast_door({ name = "subway_blast_door_" + i size = spec.size slide = spec.slide })
        let spot = T.position(spec.position[0], spec.position[1], spec.position[2]).rotation(0.0, spec.yaw, 0.0) { door.root }
        door_spots.attach(spot)
        doors.push(door)
        map_doors.push({ x = spec.position[0] z = spec.position[2] label = spec.label })
    }
    let wall_map = subway_wall_map(layout, map_doors)
    // Timers as animations (2 beats a second): each timed door's shut time,
    // then its wait before it can shut again.
    let door_events = T { name = "subway_door_events" }
    let door_state = {}
    fn door_timer(i, phase) {
        return Animation.paused().length(DOOR_SECONDS * 2.0) {
            Keyframe.at(0.0) {}
            Keyframe.at(DOOR_SECONDS * 2.0) { emit_data(door_events, phase + i) }
        }
    }
    for i in range(len(door_specs)) {
        let shut_timer = door_timer(i, "DoorOpen")
        let wait_timer = door_timer(i, "DoorReady")
        door_events.attach(shut_timer)
        door_events.attach(wait_timer)
        door_state["" + i] = { shut = false waiting = false shut_timer = shut_timer wait_timer = wait_timer }
    }
    on(door_events, "DataEvent", fn(event) {
        for i in range(len(door_specs)) {
            let state_of = door_state["" + i]
            if event == "DoorOpen" + i && state_of.shut {
                state_of.shut = false
                state_of.waiting = true
                doors[i].open()
                wall_map.set_blocked(i, false)
                state_of.wait_timer.play()
            }
            if event == "DoorReady" + i { state_of.waiting = false }
        }
    })
    fn press_door(i) {
        let state_of = door_state["" + i]
        if !door_specs[i].timed {
            state_of.shut = !state_of.shut
            if state_of.shut { doors[i].shut() } else { doors[i].open() }
            wall_map.set_blocked(i, state_of.shut)
            return
        }
        if state_of.shut || state_of.waiting { return }
        state_of.shut = true
        doors[i].shut()
        wall_map.set_blocked(i, true)
        state_of.shut_timer.play()
    }
    fn wire_door(i) { on(wall_map.buttons[i], "Click", fn(event) { press_door(i) }) }
    for i in range(len(door_specs)) { wire_door(i) }
    let room = control_room({
        name = "subway_security_room" cameras = cameras width = room_spec.width depth = room_spec.depth
        height = room_spec.height material = dark scope = scope on_capture = options["on_capture"]
        left_wall = wall_map.root
    })
    let room_spot = T.position(room_spec.x, floor_y, room_spec.z).rotation(0.0, Math.pi / 2.0, 0.0) { room.root }

    let lights = T { name = "subway_security_lights" }
    // The washroom branch: a light along it and a sign on the corridor wall
    // across from it.
    let branch_light = fluorescent_light({ name = "subway_washroom_branch_light" intensity = 1.6 distance = 8.0 })
    let branch_light_spot = T.position((branch.min_x + branch.max_x) / 2.0, ceiling, (branch.min_z + z0) / 2.0) { branch_light }
    let bend_light = fluorescent_light({ name = "subway_pool_hall_light" intensity = 1.6 distance = 8.0 })
    let bend_light_spot = T.position((bend.min_x + branch.min_x) / 2.0, ceiling, (bend.min_z + bend.max_z) / 2.0).rotation(0.0, Math.pi / 2.0, 0.0) { bend_light }
    lights.attach(bend_light_spot)
    lights.attach(branch_light_spot)
    let branch_sign = Text { "Washroom, pool" C.rgba(0.95, 0.9, 0.7, 1.0) }
    let branch_sign_spot = T.position(branch.min_x + 0.3, top + 2.1, z1 - 0.02).rotation(0.0, Math.pi, 0.0).scale(0.14, 0.14, 0.14) {
        Raycastable.disabled()
        branch_sign
    }
    lights.attach(branch_sign_spot)
    for spot_of in [[(corridor_x[0] + corridor_x[1]) / 2.0, top], [wing.stair_top_x - flight / 2.0, top - 1.0], [bottom_x + 1.0, landing_y]] {
        let fixture = fluorescent_light({ name = "subway_corridor_light_" + spot_of[0] intensity = 1.8 distance = 10.0 })
        let lamp_spot = T.position(spot_of[0], ceiling, (z0 + z1) / 2.0).rotation(0.0, Math.pi / 2.0, 0.0) { fixture }
        lights.attach(lamp_spot)
    }

    let washroom_holder = T { name = "subway_washroom_holder" }
    let pool_holder = T { name = "subway_pool_holder" }
    // Zones for the lazy builds (events on the player's movement root): the
    // whole tiled hallway's north leg; its west leg past the bend; and a box
    // round that leg and the pool hall.
    let leg_height = (ceiling - top) / 2.0
    let washroom_zone = Zone.cube([(branch.max_x - branch.min_x) / 2.0, leg_height, (z0 - branch.min_z) / 2.0]).enable_events() {
        name = "subway_washroom_hall_zone"
    }
    let washroom_zone_spot = T.position((branch.min_x + branch.max_x) / 2.0, top + leg_height, (z0 + branch.min_z) / 2.0) { washroom_zone }
    let pool_load_zone = Zone.cube([(branch.min_x - bend.min_x) / 2.0 - 1.0, leg_height, (bend.max_z - bend.min_z) / 2.0]).enable_events() {
        name = "subway_pool_load_zone"
    }
    let pool_load_spot = T.position((bend.min_x + branch.min_x) / 2.0 - 1.0, top + leg_height, (bend.min_z + bend.max_z) / 2.0) { pool_load_zone }
    let pool_spec = wing.pool
    let pool_keep_zone = Zone.cube([(branch.min_x - (pool_spec.x - pool_spec.length)) / 2.0 + 1.0, 6.0, pool_spec.width / 2.0 + 2.0]).enable_events() {
        name = "subway_pool_keep_zone"
    }
    let pool_keep_spot = T.position((branch.min_x + pool_spec.x - pool_spec.length) / 2.0, top + 4.0, pool_spec.z) { pool_keep_zone }

    // Four white pipes along the ceilings from the upper station, through
    // the corridor and down its stairwell, into the security room.
    let pipe_z = z0 + 0.3
    // Each drop keeps the bundle's heading (west), so the pipes stay side by
    // side through it (pipe_bundle's rule for vertical bends).
    let pipes = pipe_bundle([
        [upper.hall.min_x + 14.0, upper.ceiling - 0.2, upper.hall.min_z + 1.5],
        [upper.hall.min_x + 2.0, upper.ceiling - 0.2, upper.hall.min_z + 1.5],
        [upper.hall.min_x + 2.0, upper.ceiling - 0.2, pipe_z],
        [upper.hall.min_x + 1.0, upper.ceiling - 0.2, pipe_z],
        [upper.hall.min_x + 1.0, ceiling - 0.25, pipe_z],
        [room_door_x + 0.7, ceiling - 0.25, pipe_z],
        [room_door_x + 0.7, room_spec.height - 0.4, pipe_z],
        [room_spec.x - 1.5, room_spec.height - 0.4, pipe_z],
    ], { name = "subway_security_pipes" })
    let root = T {
        name = "subway_loop_security"
        CombineMesh {
            name = "subway_security_walls"
            concrete.material
            Texture.with_uri(concrete.uri)
            TextureFiltering.linear()
            for part in parts { cube(part, WALL) }
            for part in ceilings { cube(part, CEILING) }
        }
        CombineMesh {
            name = "subway_tiled_hallway"
            tiles
            Texture.with_uri(TILES)
            TextureFiltering.linear()
            for part in tiled { cube(part, TILE_COLOR) }
        }
        CombineMesh {
            name = "subway_security_stairs"
            paint
            for part in steps { cube(part, STEP_COLOR) }
            cube(landing, STEP_COLOR)
        }
        for part in parts { solid(part) }
        for part in tiled { solid(part) }
        for part in fine_steps { solid(part) }
        solid(landing)
        mounts
        room_spot
        lights
        pipes
        door_spots
        door_events
        washroom_holder
        pool_holder
        washroom_zone_spot
        pool_load_spot
        pool_keep_spot
    }

    // The washroom is built the first time you walk into the tiled hallway.
    // The pool hall is built when you're round the bend (in the hallway's
    // west leg), and removed when you leave that end of the hallway and the
    // hall.
    let state = { washroom = false pool = null stop_water = null }
    fn yours(event) { return event.movement_target == player.root }
    on(washroom_zone, "ZoneEntered", fn(event) {
        if !yours(event) || state.washroom { return }
        state.washroom = true
        let built = washroom(wing.washroom, top, ceiling, dark, tiles)
        washroom_holder.attach(built)
        print("[subway-station] washroom built")
    })
    fn unload_pool() {
        if !state.pool { return }
        if state.stop_water { state.stop_water() }
        state.pool.remove_subtree()
        state.pool = null
        state.stop_water = null
    }
    on(pool_load_zone, "ZoneEntered", fn(event) {
        if !yours(event) || state.pool { return }
        let spec = wing.pool
        let pool = indoor_pool([0.0, 0.0, 0.0], spec.width, spec.length, spec.basin_width, spec.basin_length, true, false)
        state.stop_water = pool.stop_water
        // Its entrance at the hallway's end, its length running west.
        let placed = T.position(spec.x, top, spec.z).rotation(0.0, -Math.pi / 2.0, 0.0) { pool }
        pool_holder.attach(placed)
        state.pool = placed
        print("[subway-station] pool hall built")
    })
    on(pool_keep_zone, "ZoneExited", fn(event) {
        if yours(event) { unload_pool() }
    })
    // Before removing the wing: stop the scope and the guns.
    fn dispose() {
        room.dispose()
        unload_pool()
        for door in doors { door.dispose() }
    }
    return { root = root room = room cameras = cameras dispose = dispose }
}
