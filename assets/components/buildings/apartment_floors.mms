// Apartments inside a low-rise building's storeys: interior walls, furniture
// and a room graph of their own, so an interior is drawn only while someone
// is inside the building or right beside it.
//
// The plan is laid out in simple fractions of the building's width W and
// depth D (16 x 10 m: whole and half metres):
//   - a corridor along the back, D/5 deep, holding the stair;
//   - on the ground floor a lobby W/8 wide from the front door to it;
//   - two apartments a floor either side of a party wall W/16 east of the
//     middle (so the balcony door, centred, opens into the west one), each:
//     a hallway D/8 deep along the corridor, then a main room (sofa,
//     kitchen sink) and a bedroom (bed) in the outer quarter, W/4 wide.
//
// Rooms (room_graph, load_distance 2): "outside" (a big box round the
// building, linked to nothing, so nothing loads from it), "near" (the
// building and 4 m round it, which loads every room), a corridor per floor and each apartment's hallway, main room and
// bedroom. A room's view holds its furniture and the walls it owns (the
// hallway: its apartment's walls; the corridor: the corridor's and the
// party or lobby walls). Collision stays whatever is drawn.
//
// Each floor has an alignment grid (0.25 m lines) for laying out rooms and
// furniture, off by default; show_grids(on) switches them.
//
// spec: { width, depth, storey, floors, slab, wall (outer wall thickness) }
// in the building's frame (origin: footprint centre on the ground).
// Returns { root (attach in the building's frame), show_grids(on), graph }.
import { span, draw, solid, wall_pieces } from "./house_parts.mms"
import { room_graph, room_box } from "../room_graph.mms"
import { grid_surface_material } from "../materials/grid_surface.mms"
import { furniture_surface } from "../furniture/furniture_parts.mms"
import { loveseat, three_seat_sofa, sectional } from "../furniture/sofa.mms"
import { bed } from "../furniture/bed.mms"
import { kitchen_sink } from "../furniture/kitchen_sink.mms"

let INNER_WALL = 0.10
let PLASTER = [0.92, 0.90, 0.86]
let DOOR = 0.90
let DOOR_HEIGHT = 2.10
let NEAR = 4.0
let FAR = 150.0

fn door(center, width, y0) { return { center = center width = width bottom = y0 top = y0 + DOOR_HEIGHT } }

// The sofa for the k-th apartment (a mix through the building).
fn sofa_for(name, k) {
    let kind = k % 3
    if kind == 0 { return three_seat_sofa(name) }
    if kind == 1 { return sectional(name) }
    return loveseat(name)
}

export fn apartment_floors(name, spec, player) {
    let w = spec.width
    let d = spec.depth
    let hw = w / 2.0
    let hd = d / 2.0
    let t = spec.wall
    let top = spec.floors * spec.storey
    let x_in = [-hw + t, hw - t]
    let z_back = -hd + t
    let z_front = hd - t
    let corridor_z = -hd + d / 5.0
    let hall_z = corridor_z + d / 8.0
    let party_x = w / 16.0
    let bed_x = w / 4.0
    let m = furniture_surface()
    let grid_material = grid_surface_material()
    grid_material.set_input("local_extent", [x_in[1] - x_in[0], z_front - z_back])

    let graph = room_graph({ player = player load_distance = 2 })
    let root = T { name = name + "_apartments" }
    let solids = []
    let grids = []
    let interior_ids = []

    // A room: its view (drawn parts, attached under root), zones over its
    // boxes (local [x0, x1, y0, y1, z0, z1]) and callbacks.
    fn add_room(id, boxes, parts, extra) {
        let view = T { name = name + "_" + id + "_view" }
        for part in parts { view.attach(part) }
        root.attach(view)
        let zones = []
        for i in range(len(boxes)) {
            let b = boxes[i]
            let made = room_box(name + "_" + id + "_zone_" + i, b[0], b[1], b[2], b[3], b[4], b[5])
            root.attach(made.spot)
            zones.push(made.zone)
        }
        let room_spec = { id = id views = [view] zones = zones }
        if extra {
            if extra["on_load"] { room_spec.on_load = extra.on_load }
            if extra["on_unload"] { room_spec.on_unload = extra.on_unload }
            if extra["with"] { room_spec.with = extra.with }
        }
        graph.room(room_spec)
    }
    // Wall pieces drawn as one plaster mesh (returned for a view), each
    // also a collider (kept whatever is drawn).
    fn wall_mesh(label, pieces) {
        for piece in pieces { solids.push(piece) }
        let mesh = T {
            name = name + "_" + label
            CombineMesh {
                m
                for piece in pieces { draw(piece, PLASTER) }
            }
        }
        return mesh
    }

    let k = 0
    for floor in range(spec.floors) {
        let fy = floor * spec.storey
        let y0 = fy + spec.slab
        let y1 = fy + spec.storey
        let ground = floor == 0
        let f = "f" + floor
        // The corridor: its wall with each apartment's door (and the
        // lobby's opening on the ground floor), and the lobby or party wall.
        let openings = [door(-2.0, DOOR, y0)]
        if ground { openings.push(door(0.0, 1.4, y0)) }
        openings.push(door(2.5, DOOR, y0))
        let corridor_pieces = wall_pieces("x", corridor_z, x_in[0], x_in[1], y0, y1, INNER_WALL, openings)
        let west_inner = party_x
        if ground {
            west_inner = -party_x
            for x in [-party_x, party_x] {
                for piece in wall_pieces("z", x, corridor_z, z_front, y0, y1, INNER_WALL, []) { corridor_pieces.push(piece) }
            }
        } else {
            for piece in wall_pieces("z", party_x, corridor_z, z_front, y0, y1, INNER_WALL, []) { corridor_pieces.push(piece) }
        }
        let corridor_boxes = [[x_in[0], x_in[1], fy, y1, z_back, corridor_z]]
        if ground { corridor_boxes.push([-party_x, party_x, fy, y1, corridor_z, z_front]) }
        let corridor_id = "corridor_" + f
        add_room(corridor_id, corridor_boxes, [wall_mesh(corridor_id + "_walls", corridor_pieces)], null)
        interior_ids.push(corridor_id)
        if floor > 0 { graph.link("corridor_f" + (floor - 1), corridor_id) }

        // The two apartments: s -1 west, 1 east.
        for s in [-1.0, 1.0] {
            let side = "w"
            let xa = x_in[0]
            let xb = west_inner
            let inner = west_inner
            if s > 0 {
                side = "e"
                xa = party_x
                xb = x_in[1]
                inner = party_x
            }
            let apt = f + side
            // Hallway wall (doors to the bedroom and the main room) and the
            // wall between main room and bedroom.
            let hall_openings = [door(-6.0, DOOR, y0), door(-2.5, 1.2, y0)]
            if s > 0 { hall_openings = [door(2.5, 1.2, y0), door(6.0, DOOR, y0)] }
            let pieces = wall_pieces("x", hall_z, xa, xb, y0, y1, INNER_WALL, hall_openings)
            for piece in wall_pieces("z", s * bed_x, hall_z, z_front, y0, y1, INNER_WALL, []) { pieces.push(piece) }
            let hall_id = "hall_" + apt
            add_room(hall_id, [[xa, xb, fy, y1, corridor_z, hall_z]], [wall_mesh(hall_id + "_walls", pieces)], null)

            // Main room: the sofa's back on the inner wall facing the
            // bedroom wall; the kitchen sink's back on the bedroom wall.
            let couch = sofa_for(name + "_" + apt + "_sofa", k)
            let sofa_spot = T.position(inner + s * (INNER_WALL / 2.0 + 0.45), y0, 1.5).rotation(0.0, s * Math.pi / 2.0, 0.0) { couch }
            let sink = kitchen_sink(name + "_" + apt + "_kitchen")
            let tap = sink.faucet
            let sink_spot = T.position(s * (bed_x - INNER_WALL / 2.0 - 0.30), y0, 0.5).rotation(0.0, -s * Math.pi / 2.0, 0.0) { sink }
            let main_x = [-bed_x, inner]
            if s > 0 { main_x = [inner, bed_x] }
            let main_z1 = z_front
            // Upper west main rooms open onto the balcony.
            if s < 0 && !ground { main_z1 = hd + 1.4 }
            let main_id = "main_" + apt
            add_room(main_id, [[main_x[0], main_x[1], fy, y1, hall_z, main_z1]], [sofa_spot, sink_spot], {
                on_load = fn() { tap.set_active(true) }
                on_unload = fn() { tap.set_active(false) }
            })

            // Bedroom: the bed's head on the bedroom wall.
            let sleeper = bed(name + "_" + apt + "_bed", null)
            let bed_spot = T.position(s * (bed_x + INNER_WALL / 2.0 + 1.075), y0, 1.5).rotation(0.0, s * Math.pi / 2.0, 0.0) { sleeper }
            let bed_x0 = -hw + t
            let bed_x1 = -bed_x
            if s > 0 {
                bed_x0 = bed_x
                bed_x1 = hw - t
            }
            let bed_id = "bed_" + apt
            add_room(bed_id, [[bed_x0, bed_x1, fy, y1, hall_z, z_front]], [bed_spot], null)

            graph.link(corridor_id, hall_id)
            graph.link(hall_id, main_id)
            graph.link(hall_id, bed_id)
            for id in [hall_id, main_id, bed_id] { interior_ids.push(id) }
            k = k + 1
        }

        // The floor's alignment grid, just over the slab (off by default).
        let grid = T.position((x_in[0] + x_in[1]) / 2.0, y0 + 0.005, (z_back + z_front) / 2.0)
            .rotation(-Math.pi / 2.0, 0.0, 0.0).scale(x_in[1] - x_in[0], z_front - z_back, 1.0) {
            name = name + "_grid_" + f
            Raycastable.disabled()
            R.plane() { grid_material C.rgba(0.4, 0.8, 1.0, 1.0) }
        }
        root.attach(grid)
        grid.set_rendered(false)
        grids.push(grid)
    }

    // Colliders for every interior wall, whatever is drawn.
    let walls_solid = T {
        name = name + "_interior_solids"
        for piece in solids { solid(piece) }
    }
    root.attach(walls_solid)

    // Outside and near: near loads the whole interior.
    add_room("near", [[-hw - NEAR, hw + NEAR, -1.0, top + NEAR, -hd - NEAR, hd + 1.4 + NEAR]], [], { with = interior_ids })
    add_room("outside", [[-FAR, FAR, -60.0, 120.0, -FAR, FAR]], [], null)
    graph.link("near", "corridor_f0")
    graph.start("outside")

    fn show_grids(on) {
        for grid in grids { grid.set_rendered(on) }
    }
    return { root = root show_grids = show_grids graph = graph }
}
