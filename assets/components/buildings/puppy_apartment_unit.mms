import { room_box } from "../room_graph.mms"
import { room, row, column, door, floor_plan, plan_walls } from "./floor_plan.mms"
import { sliding_door } from "./sliding_door.mms"
import { stall_door } from "../stall_door.mms"
import { puppy_room_layout } from "../rooms/puppy_room/puppy_room.mms"
import { puppy_surface, box_mesh, box_solid, wall_boxes, plank_boxes, PUPPY_COLORS } from "../rooms/puppy_room/shell.mms"
import { puppy_room_windows } from "../rooms/puppy_room/windows.mms"
import { puppy_room_door } from "../rooms/puppy_room/door.mms"
import { puppy_room_bed } from "../rooms/puppy_room/bed.mms"
import { puppy_room_bears } from "../rooms/puppy_room/bears.mms"
import { furniture_surface, piece, piece_solid } from "../furniture/furniture_parts.mms"
import { loveseat, three_seat_sofa, sectional } from "../furniture/sofa.mms"
import { kitchen_sink } from "../furniture/kitchen_sink.mms"

// One apartment for puppy_apartment_block: a main room (kitchen and living
// room) entered from the building's hallway, with the puppy bedroom
// (rooms/puppy_room: its golden windows in the street wall, the door left
// a little open, the princess bed and the teddy bears) and a bathroom off
// it, and a sliding glass door from the main room to a balcony.
//
// Built in the unit's frame: x across it from 0 to UNIT_WIDTH, z from the
// outer wall's inner face (0) back to the hallway wall's (UNIT_DEPTH), y up
// from the floor. The block owns the outer, side and hallway walls (with
// the openings listed here); the unit draws everything inside them, its
// doors, the balcony and its rooms' zones. The plan (floor_plan.mms):
//
//     z 0 (street) ┌────────────┬──────────────┐
//                  │ bed 6×5.5  │ main         │  balcony beyond the
//                  ├──door──────┘              │  sliding door
//                  │ bath │ main (kitchen)     │
//     z 8.8        └──────┴───────front door───┘  hallway beyond
//
// Rooms (for the block's room graph): main, bed, bath, balcony; main
// links the other three (so the bedroom loads from the main room, not from
// the bathroom or balcony). The bedroom's furnishings (windows' light, bed,
// bears, door) are built the first time it loads. While a room isn't
// loaded, a dim backdrop behind its glass stands in for it from outside.
//
// puppy_apartment_unit(name, index) returns { root, rooms ([{ id, zones,
// views, on_load, on_unload }]), links ([[a, b]]), draws ([{ node, rooms }]
// for graph.draw_with), on_loaded(id, loaded), facade (openings in the outer
// wall: [{ x0, x1, y0, y1 }]), front_door ({ x0, x1, height }), tick(dt)
// (every frame: the bedroom door), connect(socket, group, address),
// disconnect() }. name: unique (names and channels); index: which unit
// (varies the sofa).
export let UNIT_WIDTH = 12.0
export let UNIT_DEPTH = 8.8
let WALL = 0.12
let HEIGHT = 2.8
let PLASTER = [0.93, 0.91, 0.87]
let TILE = [0.90, 0.93, 0.94]
let OAK = [0.74, 0.60, 0.44]
let DOOR_HEIGHT = 2.05
let FRONT_DOOR = { x0 = 9.75 x1 = 10.65 }
let SLIDER = { x0 = 7.6 x1 = 10.6 height = 2.2 }
let BALCONY = { x0 = 7.3 x1 = 10.9 depth = 1.4 rail = 1.0 }
// The block's outer wall is this thick (the balcony starts outside it).
let OUTER = 0.24

fn sofa_for(name, k) {
    let kind = k % 3
    if kind == 0 { return three_seat_sofa(name) }
    if kind == 1 { return sectional(name) }
    return loveseat(name)
}

export fn puppy_apartment_unit(name, index) {
    let puppy = puppy_room_layout()
    let m = furniture_surface()
    let pink_material = puppy_surface(0.35)
    let colors = PUPPY_COLORS
    // The plan: the bedroom exactly the puppy room's size.
    let tree = column([
        row([room("bed", { size = 6.0 }), room("main", { grow = 1.0 })], { size = 5.5 }),
        row([room("bath", { size = 2.4 }), room("main", { grow = 1.0 })], { grow = 1.0 }),
    ], null)
    let plan = floor_plan(tree, [0.0, UNIT_WIDTH, 0.0, UNIT_DEPTH], WALL)
    let bed_rect = plan.rects("bed")[0]
    let bath_rect = plan.rects("bath")[0]
    let main_rects = plan.rects("main")
    // The bedroom door is the puppy room's (centred in its door wall, the
    // wall to the kitchen end); the bathroom's opens on the main room.
    let bed_door = door("bed", "main", 3.0 - 2.52, puppy.door.x1 - puppy.door.x0, puppy.door.height)
    bed_door.axis = "x"
    let bath_door = door("bath", "main", 0.6, 0.8, DOOR_HEIGHT)
    let walls = plan_walls(plan, [bed_door, bath_door], 0.0, HEIGHT)

    // The puppy frame: windows face -z with their wall's inner face at
    // z = -5.5, the door wall at z = 0, the room from x -3 to 3.
    let puppy_x = (bed_rect[0] + bed_rect[1]) / 2.0
    let puppy_z = bed_rect[3]
    fn to_unit_x(x) { return x + puppy_x }
    let windows = []
    for x in puppy.windows {
        windows.push({ x0 = to_unit_x(x) - puppy.window_width / 2.0 x1 = to_unit_x(x) + puppy.window_width / 2.0
            y0 = puppy.sill y1 = puppy.window_top })
    }
    let facade = []
    for w in windows { facade.push(w) }
    facade.push({ x0 = SLIDER.x0 x1 = SLIDER.x1 y0 = 0.0 y1 = SLIDER.height })

    // Pink linings on the bedroom's faces (the walls behind are plaster).
    let lining = 0.006
    let window_holes = []
    for w in windows { window_holes.push([w.x0, w.x1, w.y0, w.y1]) }
    let pink = []
    for piece_box in wall_boxes(bed_rect[0], bed_rect[1], 0.0, HEIGHT, 0.0, lining, window_holes) { pink.push(piece_box) }
    for piece_box in wall_boxes(bed_rect[0], bed_rect[1], 0.0, HEIGHT, bed_rect[3] - lining, bed_rect[3],
        [[to_unit_x(puppy.door.x0), to_unit_x(puppy.door.x1), 0.0, puppy.door.height]]) { pink.push(piece_box) }
    pink.push([[bed_rect[0], 0.0, 0.0], [bed_rect[0] + lining, HEIGHT, bed_rect[3]]])
    pink.push([[bed_rect[1] - lining, 0.0, 0.0], [bed_rect[1], HEIGHT, bed_rect[3]]])
    let planks = plank_boxes(bed_rect[0], bed_rect[1], bed_rect[2], bed_rect[3])
    let bed_view = T {
        name = name + "_bed_view"
        CombineMesh {
            pink_material
            for p in pink { box_mesh(p[0], p[1], colors.pink) }
            box_mesh([bed_rect[0], 0.0, bed_rect[2]], [bed_rect[1], 0.004, bed_rect[3]], colors.seam)
            for p in planks {
                box_mesh([p.a[0], p.a[1] + colors.plank_thickness + 0.004, p.a[2]], [p.b[0], p.b[1] + colors.plank_thickness + 0.004, p.b[2]], p.color)
            }
            box_mesh([bed_rect[0], HEIGHT - 0.01, bed_rect[2]], [bed_rect[1], HEIGHT, bed_rect[3]], colors.ceiling)
        }
        T.position(puppy_x, HEIGHT - 0.35, bed_rect[3] / 2.0) {
            PL.color(1.0, 0.92, 0.88).intensity(1.8).distance(5.0) { name = name + "_bed_fill" }
        }
    }
    // The puppy room's own pieces, in its frame, built on first load.
    let puppy_frame = T.position(puppy_x, 0.016, puppy_z) { name = name + "_puppy_frame" }
    bed_view.attach(puppy_frame)
    let door_slot = T.position(puppy_x, 0.0, puppy_z) { name = name + "_bed_door_slot" }
    let bedroom = { built = false door = null outgoing = null }
    fn build_bedroom() {
        if bedroom.built { return }
        bedroom.built = true
        // The windows sit in the block's outer wall (OUTER thick).
        let window_layout = { room = puppy.room wall = OUTER windows = puppy.windows window_width = puppy.window_width
            sill = puppy.sill window_top = puppy.window_top door = puppy.door }
        let lights = puppy_room_windows(window_layout, pink_material)
        let princess = puppy_room_bed(puppy.room[0], -2.9, pink_material)
        let bears = puppy_room_bears(puppy)
        puppy_frame.attach(lights.root)
        puppy_frame.attach(princess.root)
        puppy_frame.attach(bears.root)
        // Its light fan reaches the main room's back wall.
        let door_layout = { room = puppy.room wall = WALL door = puppy.door hall = { z1 = UNIT_DEPTH - puppy_z } }
        let leaf = puppy_room_door(door_layout, pink_material, name + "_bed")
        door_slot.attach(leaf.root)
        bedroom.door = leaf
        if bedroom.outgoing { leaf.connect(bedroom.outgoing.socket, bedroom.outgoing.group, bedroom.outgoing.address) }
    }

    // The bathroom: white tiles on its walls, a shower, the toilet and a
    // vanity with a mirror.
    let b = bath_rect
    let bath_tiles = [
        [[b[0], 0.0, b[2]], [b[1], 0.004, b[3]]],
        [[b[0], 0.0, b[2]], [b[1], 1.4, b[2] + lining]],
        [[b[0], 0.0, b[3] - lining], [b[1], 1.4, b[3]]],
        [[b[0], 0.0, b[2]], [b[0] + lining, 1.4, b[3]]],
    ]
    let bath_view = T {
        name = name + "_bath_view"
        CombineMesh {
            m
            for t in bath_tiles { box_mesh(t[0], t[1], TILE) }
            // Shower tray and its glass-less screen posts, at the back.
            piece([b[0] + 0.5, 0.05, b[3] - 0.5], [0.9, 0.1, 0.9], [0.96, 0.97, 0.98], m)
            piece([b[0] + 0.97, 1.0, b[3] - 0.5], [0.04, 2.0, 0.9], [0.80, 0.82, 0.85], m)
            // Toilet against the outer wall side.
            piece([b[0] + 0.3, 0.2, b[2] + 1.2], [0.4, 0.4, 0.6], [0.97, 0.97, 0.97], m)
            piece([b[0] + 0.1, 0.55, b[2] + 1.2], [0.18, 0.5, 0.4], [0.97, 0.97, 0.97], m)
            // Vanity and mirror at the front.
            piece([b[0] + 1.2, 0.42, b[2] + 0.28], [0.8, 0.84, 0.5], [0.62, 0.46, 0.34], m)
            piece([b[0] + 1.2, 0.86, b[2] + 0.28], [0.84, 0.04, 0.54], [0.95, 0.95, 0.95], m)
            piece([b[0] + 1.2, 1.6, b[2] + 0.02], [0.7, 0.8, 0.02], [0.78, 0.86, 0.92], m)
        }
        piece_solid([b[0] + 0.3, 0.3, b[2] + 1.2], [0.5, 0.6, 0.6])
        piece_solid([b[0] + 1.2, 0.44, b[2] + 0.28], [0.84, 0.88, 0.54])
        T.position((b[0] + b[1]) / 2.0, HEIGHT - 0.3, (b[2] + b[3]) / 2.0) {
            PL.color(0.96, 0.98, 1.0).intensity(1.4).distance(3.2) { name = name + "_bath_light" }
        }
    }

    // The main room: oak floor, plaster partitions (their faces here), the
    // kitchen counter on the hallway wall and a sofa on the side wall.
    let couch = sofa_for(name + "_sofa", index)
    let sink = kitchen_sink(name + "_kitchen")
    let tap = sink.faucet
    let main_floor = []
    for r in main_rects { main_floor.push([[r[0], 0.0, r[2]], [r[1], 0.004, r[3]]]) }
    let main_view = T {
        name = name + "_main_view"
        CombineMesh {
            m
            for f in main_floor { box_mesh(f[0], f[1], OAK) }
            for w in walls { box_mesh(w[0], w[1], PLASTER) }
        }
        T.position(UNIT_WIDTH - 0.55, 0.0, 2.8).rotation(0.0, -Math.pi / 2.0, 0.0) { couch }
        T.position(5.2, 0.0, UNIT_DEPTH - 0.30).rotation(0.0, Math.pi, 0.0) { sink }
        T.position(9.0, HEIGHT - 0.3, 4.0) { PL.color(1.0, 0.95, 0.88).intensity(2.0).distance(7.0) { name = name + "_main_light" } }
    }

    // Doors: the bathroom's (into the bathroom) and the front door (into
    // the unit), hinged leaves that swing when grabbed.
    let bath_leaf = stall_door({ name = name + "_bath_door" width = 0.78 height = 2.0 bottom = 0.0 color = [0.96, 0.95, 0.93] })
    let bath_door_spot = T.position(b[1] + WALL / 2.0, 0.0, b[2] + 0.6 - 0.4).rotation(0.0, -Math.pi / 2.0, 0.0) { bath_leaf.root }
    let front_leaf = stall_door({ name = name + "_front_door" width = FRONT_DOOR.x1 - FRONT_DOOR.x0 - 0.02 height = DOOR_HEIGHT
        bottom = 0.0 color = [0.55, 0.40, 0.30] })
    let front_door_spot = T.position(FRONT_DOOR.x1, 0.0, UNIT_DEPTH + WALL / 2.0).rotation(0.0, Math.pi, 0.0) { front_leaf.root }
    // The balcony door, in the outer wall (its outside is -z here).
    let slider = sliding_door({ name = name + "_balcony_door" width = SLIDER.x1 - SLIDER.x0 height = SLIDER.height })
    let slider_spot = T.position((SLIDER.x0 + SLIDER.x1) / 2.0, 0.0, -OUTER / 2.0).rotation(0.0, Math.pi, 0.0) { slider.root }
    // The balcony: a slab off the outer wall with a rail round it.
    let bz0 = -OUTER - BALCONY.depth
    let bz1 = -OUTER
    let balcony_parts = [
        [[BALCONY.x0, -0.2, bz0], [BALCONY.x1, 0.0, bz1]],
        [[BALCONY.x0, 0.0, bz0], [BALCONY.x1, BALCONY.rail, bz0 + 0.06]],
        [[BALCONY.x0, 0.0, bz0], [BALCONY.x0 + 0.06, BALCONY.rail, bz1]],
        [[BALCONY.x1 - 0.06, 0.0, bz0], [BALCONY.x1, BALCONY.rail, bz1]],
    ]
    let balcony = T {
        name = name + "_balcony"
        CombineMesh {
            m
            for p in balcony_parts { box_mesh(p[0], p[1], [0.50, 0.52, 0.56]) }
        }
        for p in balcony_parts { box_solid(p[0], p[1]) }
    }
    // Backdrops behind the glass while the room behind isn't loaded: a warm
    // curtain in each bedroom window, a dim one behind the balcony door.
    let bed_backdrop = T {
        name = name + "_bed_backdrop"
        Raycastable.disabled()
        for w in windows { box_mesh([w.x0, w.y0, 0.05], [w.x1, w.y1, 0.06], [0.95, 0.74, 0.62]) }
    }
    let main_backdrop = T {
        name = name + "_main_backdrop"
        Raycastable.disabled()
        box_mesh([SLIDER.x0, 0.0, 0.3], [SLIDER.x1, SLIDER.height, 0.31], [0.30, 0.30, 0.34])
    }
    // Every partition collides, whatever is drawn; the bedroom's window
    // glass too (the puppy windows add their own once built).
    let solids = T {
        name = name + "_solids"
        for w in walls { box_solid(w[0], w[1]) }
        for w in windows { box_solid([w.x0, w.y0, -OUTER], [w.x1, w.y1, 0.0]) }
    }

    // Zones: each room's rects, from the floor to the ceiling; the
    // balcony's outside.
    fn zones_for(id, rects) {
        let out = []
        for i in range(len(rects)) {
            let r = rects[i]
            out.push(room_box(name + "_" + id + "_zone_" + i, r[0], r[1], -0.3, HEIGHT, r[2], r[3]))
        }
        return out
    }
    let main_zones = zones_for("main", main_rects)
    let bed_zones = zones_for("bed", [bed_rect])
    let bath_zones = zones_for("bath", [bath_rect])
    let balcony_zones = zones_for("balcony", [[BALCONY.x0, BALCONY.x1, bz0, bz1]])
    let zone_root = T { name = name + "_zones" }
    for list in [main_zones, bed_zones, bath_zones, balcony_zones] { for z in list { zone_root.attach(z.spot) } }
    fn zone_list(list) {
        let out = []
        for z in list { out.push(z.zone) }
        return out
    }

    let root = T {
        name = name
        main_view
        bed_view
        bath_view
        door_slot
        bath_door_spot
        front_door_spot
        slider_spot
        balcony
        bed_backdrop
        main_backdrop
        solids
        zone_root
    }
    let rooms = [
        { id = "main" zones = zone_list(main_zones) views = [main_view]
            on_load = fn() { tap.set_active(true) } on_unload = fn() { tap.set_active(false) } },
        { id = "bed" zones = zone_list(bed_zones) views = [bed_view] on_load = build_bedroom on_unload = null },
        { id = "bath" zones = zone_list(bath_zones) views = [bath_view] on_load = null on_unload = null },
        { id = "balcony" zones = zone_list(balcony_zones) views = [] on_load = null on_unload = null },
    ]
    fn on_loaded(id, loaded) {
        if id == "bed" { bed_backdrop.set_rendered(!loaded) }
        if id == "main" { main_backdrop.set_rendered(!loaded) }
    }
    fn tick(dt) { if bedroom.door { bedroom.door.tick(dt) } }
    fn connect(socket, group, address) {
        bedroom.outgoing = { socket = socket group = group address = address }
        if bedroom.door { bedroom.door.connect(socket, group, address) }
        slider.connect(socket, group, address)
        bath_leaf.connect(socket, group, address)
        front_leaf.connect(socket, group, address)
    }
    fn disconnect() {
        bedroom.outgoing = null
        if bedroom.door { bedroom.door.disconnect() }
        slider.disconnect()
        bath_leaf.disconnect()
        front_leaf.disconnect()
    }
    return {
        root = root rooms = rooms
        links = [["main", "bed"], ["main", "bath"], ["main", "balcony"]]
        draws = [{ node = door_slot rooms = ["main", "bed"] }, { node = bath_door_spot rooms = ["main", "bath"] },
            { node = front_door_spot rooms = ["main", "hall"] }]
        on_loaded = on_loaded facade = facade front_door = { x0 = FRONT_DOOR.x0 x1 = FRONT_DOOR.x1 height = DOOR_HEIGHT }
        tick = tick connect = connect disconnect = disconnect
    }
}
