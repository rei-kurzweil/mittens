import { anime_surface } from "../materials/anime_surface.mms"
import { pool_tile_material } from "../materials/pool_tiles.mms"
import { ground_surface } from "../materials/ground_surfaces.mms"
import { fluorescent_light } from "../fluorescent_light.mms"
import { pipe_bundle } from "../pipe_bundle.mms"
import { indoor_pool } from "../rooms/indoor-pool.mms"
import { pool_cube_water } from "../rooms/pool_cube_water.mms"
import { blast_door } from "../blast_door.mms"
import { surveillance_camera } from "../control_room/surveillance_camera.mms"
import { control_room } from "../control_room/control_room.mms"
import { toilet } from "../toilet.mms"
import { hand_dryer } from "../washroom_fixtures.mms"
import { sink_counter } from "../sink_counter.mms"
import { paper_towel_machine } from "../paper_towel_machine.mms"
import { stall_door } from "../stall_door.mms"
import { room_box } from "../room_graph.mms"
import { destroyable_boxes } from "../destroyable_boxes.mms"
import { subway_pool_footprint } from "./subway_loop_layout.mms"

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
// scope). options: control (subway_control_state with this wing's three
// doors (two timed, then one held), four cameras and three monitors; kept by
// the scene, since this wing comes and goes), on_capture(camera_index)
// (optional, passed to the control room), on_scope_view(camera_index or -1)
// (optional, from the scope), player_alive() (optional), extra_targets()
// (optional, target entries with point, kind and alive()), socket (optional:
// the stall doors and faucet valves sync
// between players through connect and disconnect), room_vent (optional:
// control_room's vent, an opening at the floor of its back wall),
// room_side_door (optional: control_room's right_door), extra_doors
// (optional: more blast door specs, { label, rooms, position, yaw, width,
// height, side }, after the two in the control state's doors),
// extra_monitor (optional: true puts a fourth monitor station on the
// doorway wall, right of the door, for a fourth camera; the control state
// then needs four monitors). A camera spec may carry fast_rocket,
// rocket_cooldown and health_scale (surveillance_camera), and post (an
// outdoor mast's height).
// Returns { root, map_slot (a spot on the security room's right-hand wall
// for a map), rooms ({ corridor, security_room, tiled_hall, washroom, pool }:
// native Rooms) and links ([[room, room]]) for the scene's RoomGraph (the
// cameras and doors round the stations stay out of them), room_changed(from,
// to) (call it from the graph's RoomChanged), room (the control room), cameras, pool_cap (attach it outside the interior, so it draws from
// outside), room_extras (a world-space node drawn with the security room),
// connect(group, address), disconnect(), dispose() }
// (dispose before removing root).
let TILES = "assets/textures/pool/white-tiles-surface.png"
let WALL = [0.62, 0.62, 0.61]
let CEILING = [0.22, 0.23, 0.25]

// How far behind an outdoor turret its mast stands (camera_specs' post).
let POST_SETBACK = 0.35
let TILE_COLOR = [0.92, 0.92, 0.90]
let STEP_COLOR = [0.62, 0.62, 0.62]
// Blast doors: slab thickness, how far past its opening a slab reaches on
// each side, and the frame that thickens the 0.3 m wall round each door
// (jambs, lintel and the pocket it slides into) on both faces, so the wall
// is 0.3 + 2 * DOOR_FRAME thick there and buries the slab open or shut.
let DOOR_THICKNESS = 0.5
let DOOR_LAP = 0.05
let DOOR_FRAME = 0.2
let CAUTION = [1.0, 0.80, 0.08]

// MMS's Math has no min or max.
fn lesser(a, b) {
    if a < b { return a }
    return b
}
fn greater(a, b) {
    if a > b { return a }
    return b
}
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
// A stair's two collisions: fine rises the capsule glides up, which feet
// ignore, and the drawn steps, which only feet stand on.
fn glide_solid(part) {
    return T.position(part.position[0], part.position[1], part.position[2]).scale(part.size[0], part.size[1], part.size[2]) {
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85).movement_only() {} }
    }
}
fn tread_solid(part) {
    return T.position(part.position[0], part.position[1], part.position[2]).scale(part.size[0], part.size[1], part.size[2]) {
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().support_only() {} }
    }
}

// The washroom: walls with a doorway in its +Z side, a row of stalls with
// toilets along the back (each with a hinged door, synced between players),
// sinks with a mirror over them and a dryer by the door. Built in its own
// frame (spec: its middle x, z, width and depth) turned so the doorway faces
// east, onto the hallway. Returns { root, mirror (its Mirror, off until
// enabled), doors (stall_door results) }.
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
    let doors = []
    for i in range(3) {
        let x0 = room.min_x + 0.4 + i * 1.3
        stall_parts.push(box_span(x0, x0 + 0.04, floor_y + 0.15, floor_y + 2.0, room.min_z, room.min_z + 1.6))
        // The front: a narrow panel either side of a 0.7 m door hung from
        // the left one.
        let front_z = room.min_z + 1.6
        stall_parts.push(box_span(x0 + 0.04, x0 + 0.32, floor_y + 0.15, floor_y + 2.0, front_z - 0.03, front_z))
        stall_parts.push(box_span(x0 + 1.02, x0 + 1.3, floor_y + 0.15, floor_y + 2.0, front_z - 0.03, front_z))
        let door = stall_door({ name = "subway_stall_door_" + i width = 0.7 material = dark })
        let door_spot = T.position(x0 + 0.32, floor_y, front_z - 0.015) { door.root }
        fixtures.attach(door_spot)
        doors.push(door)
        let seat = T.position(x0 + 0.65, floor_y, room.min_z + 0.45).rotation(0.0, Math.pi, 0.0) { toilet() }
        fixtures.attach(seat)
    }
    stall_parts.push(box_span(room.min_x + 0.4 + 3.0 * 1.3, room.min_x + 0.44 + 3.0 * 1.3, floor_y + 0.15, floor_y + 2.0,
        room.min_z, room.min_z + 1.6))
    // Two basins set into a counter along the east wall, facing west (its
    // back to the wall); one box stands for it in collision.
    let counter = box_span(room.max_x - 0.6, room.max_x, floor_y, floor_y + 0.85, room.min_z + 2.0, room.min_z + 5.0)
    // Their faucets' valves sync like the stall doors and are read only
    // while the washroom is your room.
    let basins = sink_counter({ name = "subway_washroom_sinks" length = 3.0 depth = 0.6 height = 0.85 basins = 2 color = [0.62, 0.64, 0.66] })
    for tap in basins.faucets { tap.set_active(false) }
    let sinks = T.position(room.max_x - 0.3, floor_y, room.min_z + 3.5).rotation(0.0, -Math.pi / 2.0, 0.0) { basins }
    fixtures.attach(sinks)
    let dryer = T.position(room.max_x - 0.05, floor_y + 1.2, room.max_z - 1.0).rotation(0.0, -Math.pi / 2.0, 0.0) { hand_dryer() }
    fixtures.attach(dryer)
    let towels = T.position(room.max_x - 0.05, floor_y + 1.3, room.min_z + 5.6).rotation(0.0, -Math.pi / 2.0, 0.0) { paper_towel_machine({ name = "subway_paper_towels" }) }
    fixtures.attach(towels)
    // A mirror over the sinks (switched on while someone's in the room).
    let mirror = Mirror.quality(512).enabled(false) { name = "subway_washroom_mirror" }
    let mirror_spot = T.position(room.max_x - 0.02, floor_y + 1.75, room.min_z + 3.5).rotation(0.0, -Math.pi / 2.0, 0.0) {
        T.scale(2.6, 0.9, 1.0) { R.plane() { mirror Raycastable.enabled() } }
    }
    fixtures.attach(mirror_spot)
    // Dimmer than the halls: a small tiled room is easily over-lit.
    let lamp = fluorescent_light({ name = "subway_washroom_light" intensity = 1.0 distance = 7.0 haze = 0.12 })
    let lamp_spot = T.position((room.min_x + room.max_x) / 2.0, ceiling, (room.min_z + room.max_z) / 2.0) { lamp }
    let sign = Text { "Women" C.rgba(0.95, 0.75, 0.85, 1.0) }
    let sign_spot = T.position(door[0], floor_y + 2.5, room.max_z + t + 0.01).scale(0.12, 0.12, 0.12) { Raycastable.disabled() sign }
    let root = T.position(spec.x, 0.0, spec.z).rotation(0.0, Math.pi / 2.0, 0.0) {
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
        destroyable_boxes("subway_washroom_floor", [floor], TILE_COLOR, tiles, TILES, 1.0)
        for part in walls { solid(part) }
        for part in stall_parts { solid(part) }
        solid(counter)
        fixtures
        lamp_spot
        sign_spot
    }
    // Everything synced between players: the stall doors and the faucets.
    let synced = []
    for door in doors { synced.push(door) }
    for tap in basins.faucets { synced.push(tap) }
    return { root = root mirror = mirror doors = doors faucets = basins.faucets synced = synced }
}

export fn subway_loop_security(layout, dark, player, options) {
    let wing = layout.security
    let upper = layout.upper
    // As the stations' tiles: unlit ones 30% darker than the default.
    let tiles = pool_tile_material("middle", 0.0, 0.34)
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
    let link = wing.link
    let boiler_hall = layout.boiler.hall
    // The corridor's floor at the platform's height (destroyable), its
    // walls (the south one open onto the boiler room's hall) and the
    // ceiling over the corridor, stairwell and lower hallway.
    let corridor_floor = box_span(corridor_x[0], corridor_x[1], upper.floor - 1.0, top, z0, z1)
    let parts = [
        box_span(corridor_x[0], boiler_hall.min_x, upper.floor - 1.0, ceiling, z1, z1 + t),
        box_span(boiler_hall.max_x, corridor_x[1], upper.floor - 1.0, ceiling, z1, z1 + t),
        box_span(boiler_hall.min_x, boiler_hall.max_x, top + 2.4, ceiling, z1, z1 + t),
        box_span(corridor_x[0], corridor_x[1], upper.floor - 1.0, ceiling, z0 - t, z0),
        box_span(room_door_x, corridor_x[0], floor_y, ceiling, z1, z1 + t),
        box_span(room_door_x, corridor_x[0], floor_y, ceiling, z0 - t, z0),
        // The end wall over the room's doorway.
        box_span(room_door_x, room_door_x + t, room_spec.height + t, ceiling, z0 - t, z1 + t),
    ]
    // Ceilings: darker than walls and floors.
    let ceilings = [
        box_span(room_door_x, corridor_x[1], ceiling, ceiling + t, z0 - t, z1 + t),
    ]
    let tiled_ceilings = [
        box_span(branch.min_x - t, branch.max_x + t, ceiling, ceiling + t, branch.min_z - t, branch.max_z + t),
        box_span(branch.max_x + t, corridor_x[1], ceiling, ceiling + t, link.min_z - t, link.max_z + t),
        box_span(bend.min_x, branch.min_x, ceiling, ceiling + t, bend.min_z - t, bend.max_z + t),
    ]
    // The tiled hallway: west from the upper station (the link) across its
    // north-south leg to the washroom's door (on the leg's west side); the
    // leg runs north to the bend, then west to the pool hall's entrance.
    let washroom_door = [wing.washroom.z - 0.7, wing.washroom.z + 0.7]
    let base = upper.floor - 1.0
    let east_x = corridor_x[1]
    // Its floors (destroyable), then its walls.
    let tiled_floors = [
        box_span(branch.min_x, branch.max_x, base, top, branch.min_z, branch.max_z),
        box_span(bend.min_x, branch.min_x, base, top, bend.min_z, bend.max_z),
        box_span(branch.max_x, east_x, base, top, link.min_z, link.max_z),
    ]
    let tiled = [
        // The leg's east wall (open onto the link), its north end, the
        // link's north wall and one south wall along both.
        box_span(branch.max_x, branch.max_x + t, base, ceiling, branch.min_z - t, link.min_z),
        box_span(bend.min_x, branch.max_x + t, base, ceiling, branch.min_z - t, branch.min_z),
        box_span(branch.max_x + t, east_x, base, ceiling, link.min_z - t, link.min_z),
        box_span(branch.min_x - t, east_x, base, ceiling, link.max_z, link.max_z + t),
        // The leg's west wall round the washroom's door.
        box_span(branch.min_x - t, branch.min_x, base, ceiling, bend.max_z, washroom_door[0]),
        box_span(branch.min_x - t, branch.min_x, base, ceiling, washroom_door[1], link.max_z),
        box_span(branch.min_x - t, branch.min_x, top + 2.4, ceiling, washroom_door[0], washroom_door[1]),
        box_span(bend.min_x, branch.min_x - t, base, ceiling, bend.max_z, bend.max_z + t),
    ]

    // Surveillance cameras round the stations, on their ceilings: the lower
    // platform has a plasma rifle in the east and a rocket launcher in the
    // west. The upper platform has a pistol and the east portal just watches.
    let hall = layout.hall
    let camera_specs = options["camera_specs"]
    if camera_specs == null { camera_specs = [
        { label = "Platform east" position = [hall.max_x - 4.0, layout.tunnel.height, layout.platform.min_z + 1.5] yaw = Math.pi / 2.0 pitch = -0.35 gun = "plasma" },
        { label = "Platform west" position = [hall.min_x + 3.0, layout.tunnel.height, layout.straight_z - 2.0] yaw = -Math.pi / 2.0 pitch = -0.35 gun = "rocket" },
        { label = "Upper platform" position = [upper.hall.min_x + 2.0, upper.ceiling, upper.hall.min_z + 2.0] yaw = -2.68 pitch = -0.4 },
        { label = "East portal" position = [58.9, layout.tunnel.height, -7.9] yaw = Math.pi pitch = -0.15 gun = false },
    ] }
    // Each turret has its own two hostility flags. Each machine's turrets
    // watch its local player, and the shared state applies to both.
    // Who the turrets may shoot: you, and the raiders. Each turret guards
    // its rooms (options.camera_rooms, by camera; options.locate finds a
    // point's room) and knows about anyone in them, seen or not; a turret
    // without a room only notices what it sees. Shots that land on you
    // (on_shot) cost options.on_local_shot.
    // Looked up once for every turret, five times a second: who is where
    // (each target's room by options.locate), so each turret only compares
    // rooms instead of locating every target itself.
    let watch = { entries = [] wait = 0.0 }
    fn refresh_watch() {
        let entries = []
        let alive = options["player_alive"]
        if !alive || alive() {
            entries.push({ point = player.head.world_trs().translation kind = "local" alive = alive room = null })
        }
        if options["extra_targets"] {
            for entry in options.extra_targets() { entries.push(entry) }
        }
        if options["locate"] {
            for entry in entries { entry.room = options.locate(entry.point) }
        }
        watch.entries = entries
    }
    let watch_tick = on(world, "FrameTick", fn(event) {
        watch.wait = watch.wait - event.dt_sec
        if watch.wait > 0.0 { return }
        watch.wait = 0.2
        Profile.begin("security.watch")
        refresh_watch()
        Profile.end("security.watch")
    })
    fn turret_targets() { return watch.entries }
    fn turret_hostility(index) {
        return fn(entry) {
            let turret = options.control.state.turrets[index]
            if entry.kind == "local" { return turret.attack_players }
            if entry.kind == "npc" { return turret.attack_raiders }
            return entry["hostile"] != false
        }
    }
    fn turret_hit(index) {
        return fn(hit) {
            if options.control.state.turrets[index].attack_raiders && options["on_turret_hit_ray"] {
                options.on_turret_hit_ray(hit)
            }
        }
    }
    fn turret_rocket(index) {
        return fn(point) {
            if options["on_rocket_explosion"] { options.on_rocket_explosion(point, options.control.state.turrets[index]) }
        }
    }
    fn turret_area(index) {
        let rooms = options["camera_rooms"]
        if !rooms || !options["locate"] || index >= len(rooms) || rooms[index] == null { return null }
        let room = rooms[index]
        return fn(entry) { return entry.room == room }
    }
    // A camera with someone in sight captures to the monitors now and every
    // 2 s after, when the scene says so (on_camera_sighting(index) returns
    // whether to: the scene captures only while someone could see the
    // monitors, and keeps the camera's room drawn for it first).
    let capture_ref = { room = null }
    fn turret_sighting(index) {
        return fn() {
            let wanted = true
            if options["on_camera_sighting"] { wanted = options.on_camera_sighting(index) }
            if wanted && capture_ref.room { capture_ref.room.capture(index) }
        }
    }
    fn turret_shot(entry) {
        if entry.kind == "local" && options["on_local_shot"] { options.on_local_shot() }
    }
    fn camera_damage_callbacks(index) {
        return {
            stun = fn() { options.control.stun_camera(index) }
            destroy = fn(ammo) { options.control.destroy_camera(index, ammo) }
        }
    }
    let cameras = []
    // Each camera's spot (world placed): the scene can move it under the
    // view of the room it watches, so it's drawn only with that room.
    let camera_spots = []
    let mounts = T { name = "subway_surveillance_cameras" }
    for i in range(len(camera_specs)) {
        let spec = camera_specs[i]
        let damage = camera_damage_callbacks(i)
        let camera = surveillance_camera({
            name = "subway_camera_" + i label = spec.label yaw = spec.yaw pitch = spec.pitch gun = spec["gun"]
            fast_rocket = spec["fast_rocket"] rocket_cooldown = spec["rocket_cooldown"] health_scale = spec["health_scale"]
            targets = turret_targets in_area = turret_area(i) hostile = turret_hostility(i) on_shot = turret_shot
            on_sighting = turret_sighting(i) on_hit = turret_hit(i)
            on_rocket_explosion = turret_rocket(i)
            on_stun = damage.stun on_destroy = damage.destroy
        })
        let spot = T.position(spec.position[0], spec.position[1], spec.position[2]) { camera.root }
        // Outdoors (spec.post: its height), the turret hangs from an arm on
        // a mast standing just behind it, not from a ceiling.
        if spec["post"] != null {
            let back = [Math.sin(spec.yaw) * POST_SETBACK, 0.0, Math.cos(spec.yaw) * POST_SETBACK]
            let mast = T {
                name = "subway_camera_" + i + "_mast"
                T.position(back[0], -spec.post / 2.0, back[2]).scale(0.08, spec.post, 0.08) {
                    R.cube() { dark C.rgba(0.30, 0.31, 0.33, 1.0) }
                }
                T.position(back[0] / 2.0, 0.03, back[2] / 2.0).rotation(0.0, spec.yaw, 0.0).scale(0.06, 0.06, POST_SETBACK + 0.06) {
                    R.cube() { dark C.rgba(0.30, 0.31, 0.33, 1.0) }
                }
            }
            spot.attach(mast)
        }
        mounts.attach(spot)
        camera_spots.push(spot)
        cameras.push(camera)
    }

    let scope = null
    let view = player.xr_camera()
    let rider = query("#local_xr_rider")
    if view {
        scope = { head = player.head head_target = player.head_target left = player.left right = player.right player_view = player.xr_camera rider = rider
            camera_view = player.camera_view on_view = options["on_scope_view"]
            // Walking back on when you come out, unless you're down (downed.mms).
            walking_allowed = fn() { return player["downed"] == null } }
    }
    // Two blast doors, shut from the map's buttons, each staying shut until
    // opened: the lower platform's door into its stairwell (the way up to
    // the upper station; the upper line's tunnel has no door) and the
    // security room's door. Each slides into a pocket in the wall beside
    // its opening. The control state's doors are these, in this order:
    // [{ timed = false }, { timed = false }].
    let platform = layout.platform
    let well = layout.stairwell
    // Each slab is DOOR_THICKNESS thick and DOOR_LAP wider than its opening
    // each side, inside its frame (door_frame), so no face or end of it
    // ever lies in a wall's surface: shut, its ends are in the jamb and the
    // pocket; open, it slides DOOR_LAP past its own width into the pocket.
    // side: 1 slides along the door's +X, -1 along -X.
    fn door_size(width, height) { return [width + 2.0 * DOOR_LAP, height, DOOR_THICKNESS] }
    fn door_slide(width, side) { return [side * (width + 3.0 * DOOR_LAP), 0.0, 0.0] }
    // The frame round a door (in its spot's frame: X along the opening,
    // Y up from the middle, Z through the wall): on both faces of the
    // wall, a jamb beyond the opening's far end, a lintel over it, and the
    // pocket's cover from its near end out past where the slab rests open.
    fn door_frame(width, height, side) {
        let pocket = width / 2.0 + width + 4.0 * DOOR_LAP + 0.1
        let top = height / 2.0 + 0.2
        let parts = []
        for face in [-1.0, 1.0] {
            let z0 = face * 0.15
            let z1 = face * (0.15 + DOOR_FRAME)
            let za = lesser(z0, z1)
            let zb = greater(z0, z1)
            // The jamb, the lintel, the pocket (x along the slide).
            let jamb = [-side * (width / 2.0 + 0.2), -side * width / 2.0]
            let cover = [side * width / 2.0, side * pocket]
            parts.push(box_span(lesser(jamb[0], jamb[1]), greater(jamb[0], jamb[1]), -height / 2.0, top, za, zb))
            parts.push(box_span(-width / 2.0, width / 2.0, height / 2.0, top, za, zb))
            parts.push(box_span(lesser(cover[0], cover[1]), greater(cover[0], cover[1]), -height / 2.0, top, za, zb))
        }
        return T {
            CombineMesh {
                concrete.material
                Texture.with_uri(concrete.uri)
                TextureFiltering.linear()
                for part in parts { cube(part, WALL) }
            }
            for part in parts { solid(part) }
        }
    }
    let stair_width = well.foot_x - well.min_x
    let door_specs = [
        // West into the platform's back wall: east of the opening, behind
        // the wall, the stairs' first flight starts.
        { label = "Stairwell" rooms = ["lower", "stairwell"] timed = false position = [(well.min_x + well.foot_x) / 2.0, platform.top + 1.3, layout.hall.min_z - 0.15]
            yaw = 0.0 width = stair_width height = 2.6 side = -1.0 },
        { label = "Security" rooms = ["corridor", "security_room"] timed = false position = [room_door_x + 0.15, 1.2, room_spec.z]
            yaw = Math.pi / 2.0 width = 1.4 height = 2.4 side = 1.0 },
    ]
    // More doors from the scene (the silo's), after these two in the
    // control state's doors.
    if options["extra_doors"] { for spec in options.extra_doors { door_specs.push(spec) } }
    let doors = []
    let door_spots = T { name = "subway_blast_doors" }
    let map_doors = []
    // Each door with the two rooms it stands between (room_graph draw_with).
    let door_parts = []
    for i in range(len(door_specs)) {
        let spec = door_specs[i]
        let door = blast_door({ name = "subway_blast_door_" + i size = door_size(spec.width, spec.height) slide = door_slide(spec.width, spec.side) })
        let frame = door_frame(spec.width, spec.height, spec.side)
        let spot = T.position(spec.position[0], spec.position[1], spec.position[2]).rotation(0.0, spec.yaw, 0.0) { door.root frame }
        door_spots.attach(spot)
        door_parts.push({ node = spot rooms = spec.rooms })
        doors.push(door)
        map_doors.push({ between = spec.rooms label = spec.label at = [spec.position[0], spec.position[2]] })
    }
    // Maps showing the doors (the scene's station map, attach_door_map):
    // their buttons press a door, their lights follow it.
    let door_maps = []
    // The doors follow the shared control state (it runs their timers and
    // agrees them with the other player): now, and on every change.
    let control = options.control
    fn apply_door(i) {
        let shut = control.state.doors[i].shut
        if shut { doors[i].shut() } else { doors[i].open() }
        for map in door_maps { map.set_blocked(i, shut) }
    }
    for i in range(len(door_specs)) { apply_door(i) }
    let door_watch = control.listen(fn(kind, index) {
        if kind == "door" && index < len(doors) { apply_door(index) }
    })
    fn press_door(i) { control.press_door(i) }
    fn wire_door(map, i) {
        let button = map.door_buttons[i]
        if button { on(button, "Click", fn(event) { press_door(i) }) }
    }
    fn attach_door_map(map) {
        door_maps.push(map)
        for i in range(len(door_specs)) {
            wire_door(map, i)
            map.set_blocked(i, control.state.doors[i].shut)
        }
    }
    // The long left-hand wall holds the station's map (the room graph's,
    // with the line, the doors' buttons and who is where), which the scene
    // hangs here once its graph has all its rooms (map_slot).
    let map_slot = T { name = "subway_room_graph_map_slot" }
    // The room's walls, ceiling and a floor in the corridor's concrete (the
    // same material instance, so the same texel scale) and its colours.
    // The doorway wall right of the door (room space: the door spans x
    // +-0.7, the right-hand wall is at width / 2), facing into the room.
    let extra_stations = null
    if options["extra_monitor"] == true {
        extra_stations = [{ position = [(0.7 + room_spec.width / 2.0) / 2.0, room_spec.depth / 2.0] yaw = Math.pi }]
    }
    let room = control_room({
        name = "subway_security_room" cameras = cameras width = room_spec.width depth = room_spec.depth
        height = room_spec.height material = dark scope = scope on_capture = options["on_capture"]
        surface = concrete wall_color = WALL ceiling_color = CEILING floor_color = WALL
        mitten_spawner = options["mitten_spawner"] != false monitor_static = options["monitor_static"]
        left_wall = map_slot control = control vent = options["room_vent"] right_door = options["room_side_door"]
        extra_stations = extra_stations
    })
    capture_ref.room = room
    let room_spot = T.position(room_spec.x, floor_y, room_spec.z).rotation(0.0, Math.pi / 2.0, 0.0) { room.root }
    // More in the security room, placed in world space by the scene (a
    // weapon rack, say): drawn with the room.
    let room_extras = T { name = "subway_security_room_extras" }

    let lights = T { name = "subway_security_lights" }
    let tiled_lights = T { name = "subway_tiled_hall_lights" }
    // The tiled hallway: a light along each part, and a sign over its
    // doorway in the upper station.
    let branch_light = fluorescent_light({ name = "subway_washroom_branch_light" intensity = 1.4 distance = 8.0 })
    let branch_light_spot = T.position((branch.min_x + branch.max_x) / 2.0, ceiling, (branch.min_z + branch.max_z) / 2.0) { branch_light }
    let link_light = fluorescent_light({ name = "subway_tiled_link_light" light = false })
    let link_light_spot = T.position((branch.max_x + east_x) / 2.0, ceiling, (link.min_z + link.max_z) / 2.0).rotation(0.0, Math.pi / 2.0, 0.0) { link_light }
    let bend_light = fluorescent_light({ name = "subway_pool_hall_light" intensity = 1.4 distance = 8.0 })
    let bend_light_spot = T.position((bend.min_x + branch.min_x) / 2.0, ceiling, (bend.min_z + bend.max_z) / 2.0).rotation(0.0, Math.pi / 2.0, 0.0) { bend_light }
    tiled_lights.attach(bend_light_spot)
    tiled_lights.attach(branch_light_spot)
    tiled_lights.attach(link_light_spot)
    let branch_sign = Text { "Washroom, pool" C.rgba(0.95, 0.9, 0.7, 1.0) }
    let branch_sign_spot = T.position(upper.hall.min_x + 0.02, top + 2.6, link.max_z - 0.2).rotation(0.0, Math.pi / 2.0, 0.0).scale(0.14, 0.14, 0.14) {
        Raycastable.disabled()
        branch_sign
    }
    tiled_lights.attach(branch_sign_spot)
    for spot_of in [[(corridor_x[0] + corridor_x[1]) / 2.0, top], [wing.stair_top_x - flight / 2.0, top - 1.0], [bottom_x + 1.0, landing_y]] {
        let fixture = fluorescent_light({ name = "subway_corridor_light_" + spot_of[0] intensity = 1.8 distance = 10.0 })
        let lamp_spot = T.position(spot_of[0], ceiling, (z0 + z1) / 2.0).rotation(0.0, Math.pi / 2.0, 0.0) { fixture }
        lights.attach(lamp_spot)
    }

    let washroom_holder = T { name = "subway_washroom_holder" }
    let pool_holder = T { name = "subway_pool_holder" }
    let pool_spec = wing.pool
    let washroom_spec = wing.washroom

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
    // The wing's drawing by room (not its collision, nor the cameras and
    // doors, which stand round the stations too), to switch with
    // set_rendered: the corridor and its stairs down (with the pipes), the
    // security room, the tiled hallway, the washroom and the pool hall.
    let corridor_view = T {
        name = "subway_security_corridor_view"
        CombineMesh {
            name = "subway_security_walls"
            concrete.material
            Texture.with_uri(concrete.uri)
            TextureFiltering.linear()
            for part in parts { cube(part, WALL) }
            for part in ceilings { cube(part, CEILING) }
        }
        destroyable_boxes("subway_security_corridor_floor", [corridor_floor], WALL, concrete.material, concrete.uri, 2.0)
        destroyable_boxes("subway_security_stair_landing", [landing], STEP_COLOR, paint, null, 1.0)
        CombineMesh {
            name = "subway_security_stairs"
            paint
            for part in steps { cube(part, STEP_COLOR) }
        }
        lights
        pipes
    }
    let tiled_view = T {
        name = "subway_tiled_hall_view"
        CombineMesh {
            name = "subway_tiled_hallway"
            tiles
            Texture.with_uri(TILES)
            TextureFiltering.linear()
            for part in tiled { cube(part, TILE_COLOR) }
        }
        destroyable_boxes("subway_tiled_hall_floors", tiled_floors, TILE_COLOR, tiles, TILES, 2.0)
        CombineMesh {
            name = "subway_tiled_hall_ceilings"
            concrete.material
            Texture.with_uri(concrete.uri)
            TextureFiltering.linear()
            for part in tiled_ceilings { cube(part, CEILING) }
        }
        tiled_lights
    }
    let root = T {
        name = "subway_loop_security"
        corridor_view
        tiled_view
        room_spot
        room_extras
        washroom_holder
        pool_holder
        for part in tiled_ceilings { solid(part) }
        for part in parts { solid(part) }
        for part in tiled { solid(part) }
        for part in fine_steps { glide_solid(part) }
        for part in steps { tread_solid(part) }
        mounts
        door_spots
    }

    let state = { built = false stop_water = null washroom = null group = null address = null }
    // The pool hall's top above the mountain, drawn while the hall isn't:
    // the mountain's top is cut round it. The scene attaches it where it
    // draws from outside too (pool_cap).
    let pool_out = subway_pool_footprint(layout)
    let pool_cap = T {
        name = "subway_pool_roof_cap"
        CombineMesh {
            tiles
            Texture.with_uri(TILES)
            TextureFiltering.linear()
            cube(box_span(pool_out.x0 - 0.02, pool_out.x1 + 0.02, layout.mountain.top + 6.0, pool_out.top + 0.02,
                pool_out.z0 - 0.02, pool_out.z1 + 0.02), [0.86, 0.88, 0.90])
        }
    }
    fn build_washroom() {
        if state.washroom { return }
        let washroom_built = washroom(washroom_spec, top, ceiling, dark, tiles)
        let washroom_root = washroom_built.root
        washroom_holder.attach(washroom_root)
        state.washroom = washroom_built
        if state.group && options["socket"] {
            for part in washroom_built.synced { part.connect(options.socket, state.group, state.address) }
        }
        print("[subway-station] washroom built")
    }
    fn build_pool() {
        if state.built { return }
        state.built = true
        // Tall, its open top windows (glow splats in them) above the
        // mountain's top, showing the sky. Its water reflects a cube baked
        // once instead of a planar view of the hall per eye every frame.
        let pool = indoor_pool([0.0, 0.0, 0.0], pool_spec.width, pool_spec.length, pool_spec.basin_width, pool_spec.basin_length,
            true, true, { hall_height = pool_spec.hall_height sky_windows = true destructible_floors = true
                water = pool_cube_water({ size = 256 }) })
        state.stop_water = pool.stop_water
        // Its entrance at the hallway's end, its length running west.
        let placed = T.position(pool_spec.x, top, pool_spec.z).rotation(0.0, -Math.pi / 2.0, 0.0) { pool }
        pool_holder.attach(placed)
        print("[subway-station] pool hall built")
    }
    // The mirror runs, and the faucets read their valves, only while the
    // washroom is your room.
    fn set_mirror(on) {
        if !state.washroom { return }
        state.washroom.mirror.set_enabled(on)
        for tap in state.washroom.faucets { tap.set_active(on) }
    }

    // Rooms for the scene's room graph (room_graph.mms): each with the
    // zones that cover it (the player's feet from a little under its floor
    // to its ceiling). The washroom and pool hall are built the first time
    // they load. Links to the stations are the scene's (which also holds a
    // camera's station loaded while it's captured or looked through).
    let corridor_y = [top - 1.5, ceiling]
    let room_x = [room_spec.x - room_spec.depth / 2.0, room_door_x]
    let zones = T { name = "subway_security_room_zones" }
    fn box(name, x0, x1, y0, y1, z0_, z1_) {
        let one = room_box(name, x0, x1, y0, y1, z0_, z1_)
        zones.attach(one.spot)
        return one.zone
    }
    let pool_box = box("subway_pool_room_zone", pool_out.x0, pool_out.x1, corridor_y[0], top + 8.0, pool_out.z0, pool_out.z1)
    // Native Rooms: each holds its views (moved under it from root).
    let corridor_room = Room.region([
        box("subway_corridor_room_zone", corridor_x[0], corridor_x[1], corridor_y[0], corridor_y[1], z0, z1),
        box("subway_security_stairs_room_zone", room_x[1], corridor_x[0], -1.0, corridor_y[1], z0, z1),
    ]) {
        name = "corridor"
        corridor_view
    }
    let security_room = Room.region(
        box("subway_security_room_zone", room_x[0], room_x[1], -1.0, room_spec.height,
            room_spec.z - room_spec.width / 2.0, room_spec.z + room_spec.width / 2.0)
    ) {
        name = "security_room"
        room_spot
        room_extras
    }
    let tiled_room = Room.region([
        box("subway_tiled_link_room_zone", branch.max_x, east_x, corridor_y[0], corridor_y[1], link.min_z, link.max_z),
        box("subway_tiled_leg_room_zone", branch.min_x, branch.max_x, corridor_y[0], corridor_y[1], branch.min_z, branch.max_z),
        box("subway_tiled_bend_room_zone", bend.min_x, branch.min_x, corridor_y[0], corridor_y[1], bend.min_z, bend.max_z),
    ]) {
        name = "tiled_hall"
        tiled_view
    }
    let washroom_room = Room.region(
        box("subway_washroom_room_zone", washroom_spec.x - washroom_spec.depth / 2.0, washroom_spec.x + washroom_spec.depth / 2.0,
            corridor_y[0], corridor_y[1], washroom_spec.z - washroom_spec.width / 2.0, washroom_spec.z + washroom_spec.width / 2.0)
    ) {
        name = "washroom"
        washroom_holder
    }
    let pool_room = Room.region(pool_box) {
        name = "pool"
        pool_holder
    }
    on(washroom_room, "RoomLoaded", fn(event) { if event.loaded { build_washroom() } })
    on(pool_room, "RoomLoaded", fn(event) {
        if event.loaded { build_pool() }
        pool_cap.set_rendered(!event.loaded)
    })
    // The washroom's mirror and taps run only while it's your room; the
    // scene calls this from its graph's RoomChanged.
    fn room_changed(from, to) {
        if to == washroom_room { set_mirror(true) }
        else if from == washroom_room { set_mirror(false) }
    }
    let rooms = { corridor = corridor_room security_room = security_room tiled_hall = tiled_room washroom = washroom_room pool = pool_room }
    let links = [[corridor_room, security_room], [tiled_room, washroom_room], [tiled_room, pool_room]]
    for room in [corridor_room, security_room, tiled_room, washroom_room, pool_room] { root.attach(room) }
    root.attach(zones)
    fn unload_pool() { if state.stop_water { state.stop_water() } }
    // Before removing the wing: stop the scope and the guns.
    fn dispose() {
        watch_tick.remove()
        door_watch.remove()
        room.dispose()
        unload_pool()
        for door in doors { door.dispose() }
    }
    // Two players: the stall doors' hinges and the faucets' valves (once the
    // washroom is built).
    fn connect(group, address) {
        state.group = group
        state.address = address
        if state.washroom && options["socket"] {
            for part in state.washroom.synced { part.connect(options.socket, group, address) }
        }
    }
    fn disconnect() {
        state.group = null
        state.address = null
        if state.washroom { for part in state.washroom.synced { part.disconnect() } }
    }
    return { root = root rooms = rooms links = links room_changed = room_changed room = room cameras = cameras dispose = dispose
        connect = connect disconnect = disconnect pool_cap = pool_cap map_slot = map_slot camera_spots = camera_spots
        map_doors = map_doors attach_door_map = attach_door_map door_parts = door_parts room_extras = room_extras }
}
