import { anime_surface } from "../materials/anime_surface.mms"
import { ground_surface } from "../materials/ground_surfaces.mms"
import { emissive_surface } from "../materials/emissive_surface.mms"
import { gaussian_glow_material, glow_point, keep_shared } from "../materials/glow_splat.mms"
import { room_graph, room_box } from "../room_graph.mms"
import { span, draw, gable_roof, glide_solid, tread_solid } from "./house_parts.mms"
import { puppy_surface, box_mesh, box_solid, PUPPY_COLORS } from "../rooms/puppy_room/shell.mms"
import { puppy_apartment_unit, UNIT_WIDTH, UNIT_DEPTH } from "./puppy_apartment_unit.mms"

// An apartment block of puppy apartments (puppy_apartment_unit.mms): a
// lobby on the ground floor, open from the front entrance back to the
// hallway, and on each floor above, a hallway in the puppy room's beige
// (carpet, ceiling lamps) running across the building between two units,
// one facing the front (+Z, its balcony and bedroom windows on the street)
// and one the back. A stair tower against the east side (+X) climbs past
// every floor, entered from each hallway's end. A gable roof (ridge along
// X). The origin is the middle of the footprint on the ground; yaw turns
// it about Y. Every wall, slab and step collides whatever is drawn.
//
// Rooms (room_graph, load_distance 1): outside (a big box round it), the
// lobby, the stair, a hallway per floor, and each unit's main room,
// bedroom, bathroom and balcony. Outside loads only the lobby; a hallway
// loads its units' main rooms; a main room its bedroom, bathroom and
// balcony (see puppy_apartment_unit.mms).
//
// puppy_apartment_block(name, origin, yaw, options) returns { root,
// connect(socket, group, address), disconnect(), graph };
// puppy_apartment_block_lod(name, origin, yaw, options, lod) is the same with
// levels of detail round it: in full up close, its basic shape from
// lod.shape (the mass, window bands, balconies, roof, stair tower), a box
// from lod.box, nothing from lod.hide (PUPPY_BLOCK_LOD); only the full
// level collides, at every distance.
// options: player (the local player's movement root, for the rooms),
// floors (3: the lobby and two of apartments), color, roof ([r, g, b]).
export let PUPPY_BLOCK_LOD = { shape = 35.0 box = 90.0 hide = 230.0 }
let T_OUTER = 0.24
let WALL = 0.12
let HALL = 1.52
let STOREY = 3.0
let SLAB = 0.2
let RISE = 2.6
let TOWER = { width = 2.9 z0 = -1.2 z1 = 4.6 wall = 0.2 lane = 1.2 }
let STAIR_DOOR = { z0 = -0.45 z1 = 0.45 height = 2.1 }
let ENTRANCE = { x0 = -0.8 x1 = 0.8 height = 2.4 }
let FAR = 150.0
let PLASTER = [0.93, 0.91, 0.87]
let TRIM = [0.50, 0.52, 0.56]

// The block's overall size (for placing it): width along X, depth along Z
// (balconies reach BALCONY_REACH beyond the front and back), and the stair
// tower's reach past the east side.
export let PUPPY_BLOCK_SIZE = { width = UNIT_WIDTH + 2.0 * T_OUTER depth = 2.0 * UNIT_DEPTH + 2.0 * WALL + HALL + 2.0 * T_OUTER
    balcony_reach = 1.4 tower = TOWER.width }

// A wall along axis "x" (from lo to hi in x, c0 to c1 in z) or "z" (lo to
// hi in z, c0 to c1 in x), from y0 to y1, as boxes round its holes
// ([u0, u1, ya, yb], absolute heights, in order along it).
fn wall_run(axis, lo, hi, c0, c1, y0, y1, holes) {
    let boxes = []
    fn add(u0, u1, ya, yb) {
        if u1 - u0 < 0.005 || yb - ya < 0.005 { return }
        if axis == "x" { boxes.push([[u0, ya, c0], [u1, yb, c1]]) }
        else { boxes.push([[c0, ya, u0], [c1, yb, u1]]) }
    }
    let u = lo
    for h in holes {
        if h[0] > u { add(u, h[0], y0, y1) }
        add(Math.max(u, h[0]), h[1], y0, h[2])
        add(Math.max(u, h[0]), h[1], h[3], y1)
        u = Math.max(u, h[1])
    }
    if u < hi { add(u, hi, y0, y1) }
    return boxes
}

// Holes listed in any order, sorted along the wall.
fn sorted_holes(holes) {
    let out = []
    for h in holes {
        let next = []
        let placed = false
        for g in out {
            if !placed && h[0] < g[0] {
                next.push(h)
                placed = true
            }
            next.push(g)
        }
        if !placed { next.push(h) }
        out = next
    }
    return out
}

let shared = { material = null }
fn stand_in_material() {
    if !shared.material { shared.material = keep_shared(anime_surface()) }
    return shared.material
}

export fn puppy_apartment_block(name, origin, yaw, options) {
    let floors = 3
    let color = [0.90, 0.88, 0.82]
    let roof = [0.40, 0.44, 0.52]
    let player = null
    if options {
        if options["floors"] != null { floors = options.floors }
        if options["color"] != null { color = options.color }
        if options["roof"] != null { roof = options.roof }
        player = options["player"]
    }
    let material = anime_surface()
    let walls_surface = ground_surface("concrete", "far")
    let roof_surface = ground_surface("shingles", "far")
    // The puppy hallway's weak rim, so its ends stay dim.
    let hall_material = puppy_surface(0.12)
    let lamp = emissive_surface()
    let glow = gaussian_glow_material(1.4)
    let hw = PUPPY_BLOCK_SIZE.width / 2.0
    let hd = PUPPY_BLOCK_SIZE.depth / 2.0
    let top = floors * STOREY
    let inner_x = hw - T_OUTER
    let inner_z = hd - T_OUTER
    let hall_z0 = -HALL / 2.0
    let hall_z1 = HALL / 2.0
    // Exterior skin (concrete, outer half) and interior lining (plaster,
    // inner half) of every outer wall; beige and plaster halves of the
    // hallway walls.
    let skin = []
    let lining = []
    let beige = []
    let slabs = []
    let solids = []
    let steps = []
    let fine = []
    let tower_parts = []
    let hall_views = []
    let units = []
    // In each unit's frame, x runs across from one side and z inward from
    // the outer wall: front units are turned half round.
    fn front_x(x) { return inner_x - x }
    fn back_x(x) { return -inner_x + x }

    for floor in range(floors) {
        let fy = floor * STOREY
        let y0 = fy + SLAB
        let y1 = fy + STOREY
        slabs.push(span(-hw, hw, fy, fy + SLAB, -hd, hd))
        let front_holes = []
        let back_holes = []
        let side_holes = [[STAIR_DOOR.z0, STAIR_DOOR.z1, y0, y0 + STAIR_DOOR.height]]
        if floor == 0 {
            // The entrance, and a lobby window either side of it.
            front_holes.push([ENTRANCE.x0, ENTRANCE.x1, y0, y0 + ENTRANCE.height])
            front_holes.push([-4.0, -2.4, y0 + 0.9, y0 + 2.2])
            front_holes.push([2.4, 4.0, y0 + 0.9, y0 + 2.2])
        } else {
            let k = len(units)
            let front = puppy_apartment_unit(name + "_u" + floor + "f", k)
            let back = puppy_apartment_unit(name + "_u" + floor + "b", k + 1)
            for o in front.facade { front_holes.push([front_x(o.x1), front_x(o.x0), y0 + o.y0, y0 + o.y1]) }
            for o in back.facade { back_holes.push([back_x(o.x0), back_x(o.x1), y0 + o.y0, y0 + o.y1]) }
            let front_spot = T.position(inner_x, y0, inner_z).rotation(0.0, Math.pi, 0.0) { front.root }
            let back_spot = T.position(-inner_x, y0, -inner_z) { back.root }
            units.push({ unit = front spot = front_spot floor = floor prefix = name + "_" + floor + "f_" })
            units.push({ unit = back spot = back_spot floor = floor prefix = name + "_" + floor + "b_" })
            // The hallway's two walls: beige on its side, plaster on the
            // units', each with a unit's front door.
            let fd = front.front_door
            let bd = back.front_door
            let front_door = [[front_x(fd.x1), front_x(fd.x0), y0, y0 + fd.height]]
            let back_door = [[back_x(bd.x0), back_x(bd.x1), y0, y0 + bd.height]]
            for p in wall_run("x", -inner_x, inner_x, hall_z1, hall_z1 + WALL / 2.0, y0, y1, front_door) { beige.push(p) }
            for p in wall_run("x", -inner_x, inner_x, hall_z1 + WALL / 2.0, hall_z1 + WALL, y0, y1, front_door) { lining.push(p) }
            for p in wall_run("x", -inner_x, inner_x, hall_z0 - WALL / 2.0, hall_z0, y0, y1, back_door) { beige.push(p) }
            for p in wall_run("x", -inner_x, inner_x, hall_z0 - WALL, hall_z0 - WALL / 2.0, y0, y1, back_door) { lining.push(p) }
            // Its carpet, beige ends and three ceiling lamps.
            let hall_view = T {
                name = name + "_hall_" + floor
                CombineMesh {
                    hall_material
                    box_mesh([-inner_x, y0, hall_z0], [inner_x, y0 + 0.01, hall_z1], PUPPY_COLORS.carpet)
                    box_mesh([-inner_x, y0, hall_z0], [-inner_x + 0.01, y1, hall_z1], PUPPY_COLORS.beige)
                    box_mesh([-inner_x, y1 - 0.01, hall_z0], [inner_x, y1, hall_z1], PUPPY_COLORS.ceiling)
                }
                for x in [-3.5, 0.0, 3.5] {
                    T.position(x, y1 - 0.03, 0.0) {
                        T.scale(0.30, 0.05, 0.30) { lamp R.sphere() { C.rgba(1.0, 0.93, 0.80, 1.0) } }
                        T.position(0.0, -0.06, 0.0) { Raycastable.disabled() glow glow_point(0.3, [1.0, 0.88, 0.66, 0.6]) }
                        T.position(0.0, -0.3, 0.0) { PL.color(1.0, 0.90, 0.74).intensity(2.0).distance(4.5) {} }
                    }
                }
            }
            hall_views.push({ floor = floor view = hall_view })
        }
        // Front and back walls, their skin and lining halves.
        let fh = sorted_holes(front_holes)
        let bh = sorted_holes(back_holes)
        for p in wall_run("x", -hw, hw, inner_z + T_OUTER / 2.0, hd, y0, y1, fh) { skin.push(p) }
        for p in wall_run("x", -inner_x, inner_x, inner_z, inner_z + T_OUTER / 2.0, y0, y1, fh) { lining.push(p) }
        for p in wall_run("x", -hw, hw, -hd, -inner_z - T_OUTER / 2.0, y0, y1, bh) { skin.push(p) }
        for p in wall_run("x", -inner_x, inner_x, -inner_z - T_OUTER / 2.0, -inner_z, y0, y1, bh) { lining.push(p) }
        // Side walls: the east one with the stair door.
        for p in wall_run("z", -inner_z, inner_z, inner_x + T_OUTER / 2.0, hw, y0, y1, side_holes) { skin.push(p) }
        for p in wall_run("z", -inner_z, inner_z, inner_x, inner_x + T_OUTER / 2.0, y0, y1, side_holes) { lining.push(p) }
        for p in wall_run("z", -inner_z, inner_z, -hw, -inner_x - T_OUTER / 2.0, y0, y1, []) { skin.push(p) }
        for p in wall_run("z", -inner_z, inner_z, -inner_x - T_OUTER / 2.0, -inner_x, y0, y1, []) { lining.push(p) }
        if floor == 0 {
            // The lobby's back wall, closing off the back of the ground floor.
            for p in wall_run("x", -inner_x, inner_x, hall_z0 - WALL, hall_z0, y0, y1, []) { lining.push(p) }
        }
    }
    let ceiling = span(-hw, hw, top, top + SLAB, -hd, hd)

    // The stair tower: a switchback per storey, up the west lane (x nearer
    // the building) from each floor's landing to a landing at the far end,
    // then back up the east lane to the next floor; a wall between lanes.
    let tx0 = hw
    let tx1 = hw + TOWER.width
    let lane_a = [tx0 + 0.1, tx0 + 0.1 + TOWER.lane]
    let lane_b = [tx1 - TOWER.wall - TOWER.lane, tx1 - TOWER.wall]
    let flight_z0 = 0.9
    let flight_z1 = 3.4
    let treads = 9
    let tread = (flight_z1 - flight_z0) / treads
    let half_rise = STOREY / 2.0
    for floor in range(floors) {
        let fy = floor * STOREY
        let base = fy + SLAB
        // This floor's landing (the ground's on the ground).
        tower_parts.push(span(tx0, tx1 - TOWER.wall, fy, base, TOWER.z0 + TOWER.wall, flight_z0))
        if floor < floors - 1 {
            tower_parts.push(span(tx0 + 0.1, tx1 - TOWER.wall, base + half_rise - SLAB, base + half_rise, flight_z1, TOWER.z1 - TOWER.wall))
            for i in range(treads) {
                let za = flight_z0 + i * tread
                steps.push(span(lane_a[0], lane_a[1], base, base + (i + 1) * half_rise / treads, za, za + tread))
                let zb = flight_z1 - (i + 1) * tread
                steps.push(span(lane_b[0], lane_b[1], base + half_rise, base + half_rise + (i + 1) * half_rise / treads, zb, zb + tread))
                for k in range(5) {
                    let fa = za + k * tread / 5.0
                    fine.push(span(lane_a[0], lane_a[1], base, base + (i + (k + 1) / 5.0) * half_rise / treads, fa, fa + tread / 5.0))
                    let fb = flight_z1 - (i + (k + 1) / 5.0) * tread
                    fine.push(span(lane_b[0], lane_b[1], base + half_rise, base + half_rise + (i + (k + 1) / 5.0) * half_rise / treads, fb, fb + tread / 5.0))
                }
            }
        }
    }
    let tower_walls = [
        span(tx1 - TOWER.wall, tx1, 0.0, top + SLAB, TOWER.z0, TOWER.z1),
        span(tx0, tx1, 0.0, top + SLAB, TOWER.z0, TOWER.z0 + TOWER.wall),
        span(tx0, tx1, 0.0, top + SLAB, TOWER.z1 - TOWER.wall, TOWER.z1),
        span(lane_a[1], lane_b[0], SLAB, top - STOREY + SLAB + half_rise, flight_z0, flight_z1),
        span(tx0, tx1, top, top + SLAB, TOWER.z0, TOWER.z1),
    ]
    let stair_view = T {
        name = name + "_stair_view"
        for floor in range(floors) {
            T.position(tx0 + TOWER.width / 2.0, floor * STOREY + STOREY - 0.4, (TOWER.z0 + TOWER.z1) / 2.0) {
                PL.color(1.0, 0.94, 0.86).intensity(1.6).distance(5.0) {}
            }
        }
    }

    // The lobby: mailboxes on its west wall and a warm light.
    let lobby_view = T {
        name = name + "_lobby_view"
        CombineMesh {
            material
            box_mesh([-inner_x, SLAB, hall_z1 + 0.5], [-inner_x + 0.35, SLAB + 1.6, hall_z1 + 2.5], [0.72, 0.62, 0.48])
            box_mesh([-inner_x, SLAB, hall_z0], [inner_x, SLAB + 0.01, inner_z], PUPPY_COLORS.carpet)
        }
        T.position(0.0, STOREY - 0.4, 4.0) { PL.color(1.0, 0.92, 0.80).intensity(2.2).distance(9.0) {} }
    }

    let roof_part = gable_roof(name + "_roof", PUPPY_BLOCK_SIZE.width, PUPPY_BLOCK_SIZE.depth, top + SLAB, RISE, 0.5,
        roof, roof_surface.material, roof_surface.uri)
    let shell = T {
        name = name + "_shell"
        CombineMesh {
            walls_surface.material
            Texture.with_uri(walls_surface.uri)
            TextureFiltering.linear()
            for p in skin { box_mesh(p[0], p[1], color) }
            for part in tower_walls { draw(part, color) }
        }
        CombineMesh {
            material
            for p in lining { box_mesh(p[0], p[1], PLASTER) }
            for part in slabs { draw(part, PLASTER) }
            draw(ceiling, PLASTER)
            for part in tower_parts { draw(part, TRIM) }
            for part in steps { draw(part, TRIM) }
        }
        CombineMesh {
            hall_material
            for p in beige { box_mesh(p[0], p[1], PUPPY_COLORS.beige) }
        }
        roof_part
        T {
            name = name + "_solids"
            for p in skin { box_solid(p[0], p[1]) }
            for p in lining { box_solid(p[0], p[1]) }
            for p in beige { box_solid(p[0], p[1]) }
            for part in slabs { box_solid([part.position[0] - part.size[0] / 2.0, part.position[1] - part.size[1] / 2.0, part.position[2] - part.size[2] / 2.0],
                [part.position[0] + part.size[0] / 2.0, part.position[1] + part.size[1] / 2.0, part.position[2] + part.size[2] / 2.0]) }
            for part in tower_walls { box_solid([part.position[0] - part.size[0] / 2.0, part.position[1] - part.size[1] / 2.0, part.position[2] - part.size[2] / 2.0],
                [part.position[0] + part.size[0] / 2.0, part.position[1] + part.size[1] / 2.0, part.position[2] + part.size[2] / 2.0]) }
            for part in tower_parts { box_solid([part.position[0] - part.size[0] / 2.0, part.position[1] - part.size[1] / 2.0, part.position[2] - part.size[2] / 2.0],
                [part.position[0] + part.size[0] / 2.0, part.position[1] + part.size[1] / 2.0, part.position[2] + part.size[2] / 2.0]) }
            box_solid([-hw, top, -hd], [hw, top + SLAB, hd])
            for part in fine { glide_solid(part) }
            for part in steps { tread_solid(part) }
        }
    }

    // Rooms and their zones (in the building's frame).
    let graph = room_graph({ player = player load_distance = 1 })
    let zones_root = T { name = name + "_zones" }
    fn zone(id, b) {
        let made = room_box(name + "_" + id + "_zone", b[0], b[1], b[2], b[3], b[4], b[5])
        zones_root.attach(made.spot)
        return made.zone
    }
    let views_root = T { name = name + "_views" lobby_view stair_view }
    graph.room({ id = "outside" zones = [zone("outside", [-FAR, FAR, -60.0, 120.0, -FAR, FAR])] views = [] })
    graph.room({ id = "lobby" zones = [zone("lobby", [-inner_x, inner_x, -0.3, STOREY, hall_z0, inner_z])] views = [lobby_view] })
    graph.room({ id = "stair" zones = [zone("stair", [tx0, tx1, -0.3, top, TOWER.z0, TOWER.z1])] views = [stair_view] })
    graph.link("outside", "lobby")
    graph.link("lobby", "stair")
    for h in hall_views {
        views_root.attach(h.view)
        let fy = h.floor * STOREY
        let id = "hall_" + h.floor
        graph.room({ id = id zones = [zone(id, [-inner_x, inner_x, fy, fy + STOREY, hall_z0, hall_z1])] views = [h.view] })
        graph.link("stair", id)
    }
    // Each unit's rooms, under its prefix; "hall" is its floor's hallway.
    let unit_ids = []
    fn global(u, local) {
        if local == "hall" { return "hall_" + u.floor }
        return u.prefix + local
    }
    for u in units {
        views_root.attach(u.spot)
        for r in u.unit.rooms {
            let spec = { id = global(u, r.id) zones = r.zones views = r.views }
            if r.on_load { spec.on_load = r.on_load }
            if r.on_unload { spec.on_unload = r.on_unload }
            graph.room(spec)
            unit_ids.push({ id = global(u, r.id) unit = u.unit local = r.id })
        }
        for l in u.unit.links { graph.link(global(u, l[0]), global(u, l[1])) }
        graph.link("hall_" + u.floor, global(u, "main"))
        for d in u.unit.draws {
            let ids = []
            for local in d.rooms { ids.push(global(u, local)) }
            graph.draw_with(d.node, ids)
        }
    }
    graph.on_loaded(fn(id, loaded) {
        for entry in unit_ids { if entry.id == id { entry.unit.on_loaded(entry.local, loaded) } }
    })
    // The bedroom doors' ticks, only while someone is inside.
    let ticking = { handle = null }
    ticking.handle = on_global("FrameTick", fn(event) {
        for u in units { u.unit.tick(event.dt_sec) }
    })
    ticking.handle.bypass(true)
    graph.on_change(fn(current) { ticking.handle.bypass(current == "outside") })
    graph.start("outside")
    // Backdrops start shown (nothing in a unit is loaded yet).
    for entry in unit_ids { entry.unit.on_loaded(entry.local, false) }

    let root = T.position(origin[0], origin[1], origin[2]).rotation(0.0, yaw, 0.0) {
        name = name
        shell
        views_root
        zones_root
    }
    fn connect(socket, group, address) { for u in units { u.unit.connect(socket, group, address) } }
    fn disconnect() { for u in units { u.unit.disconnect() } }
    return { root = root connect = connect disconnect = disconnect graph = graph }
}

export fn puppy_apartment_block_lod(name, origin, yaw, options, lod) {
    if !lod { lod = PUPPY_BLOCK_LOD }
    let floors = 3
    let color = [0.90, 0.88, 0.82]
    let roof = [0.40, 0.44, 0.52]
    if options {
        if options["floors"] != null { floors = options.floors }
        if options["color"] != null { color = options.color }
        if options["roof"] != null { roof = options.roof }
    }
    let m = stand_in_material()
    let hw = PUPPY_BLOCK_SIZE.width / 2.0
    let hd = PUPPY_BLOCK_SIZE.depth / 2.0
    let top = floors * STOREY + SLAB
    let dark = [0.22, 0.24, 0.28]
    let full = puppy_apartment_block(name, [0.0, 0.0, 0.0], 0.0, options)
    let full_root = full.root
    let bands = []
    let balconies = []
    for floor in range(1, floors) {
        let y0 = floor * STOREY + SLAB
        for side in [-1.0, 1.0] {
            bands.push(span(-hw + 0.8, hw - 0.8, y0 + 0.9, y0 + 2.2, side * hd - 0.01, side * hd + 0.01))
            // Each unit's balcony: in its frame x 7.3 to 10.9 from the side
            // its x starts on (front units are turned half round).
            let x0 = -hw + T_OUTER + 7.3
            let x1 = -hw + T_OUTER + 10.9
            if side > 0 {
                x0 = hw - T_OUTER - 10.9
                x1 = hw - T_OUTER - 7.3
            }
            balconies.push(span(x0, x1, y0 - SLAB, y0 + 1.0, Math.min(side * hd, side * (hd + 1.4)), Math.max(side * hd, side * (hd + 1.4))))
        }
    }
    let shape = T {
        name = name + "_shape"
        Raycastable.disabled()
        CombineMesh {
            m
            draw(span(-hw, hw, 0.0, top, -hd, hd), color)
            draw(span(hw, hw + TOWER.width, 0.0, top, TOWER.z0, TOWER.z1), color)
            draw(span(ENTRANCE.x0, ENTRANCE.x1, SLAB, SLAB + ENTRANCE.height, hd, hd + 0.02), dark)
            for part in bands { draw(part, dark) }
            for part in balconies { draw(part, TRIM) }
        }
        gable_roof(name + "_shape_roof", PUPPY_BLOCK_SIZE.width, PUPPY_BLOCK_SIZE.depth, top, RISE, 0.5, roof, m, null)
    }
    let block = T {
        name = name + "_box"
        Raycastable.disabled()
        CombineMesh {
            m
            draw(span(-hw, hw + TOWER.width, 0.0, top, -hd, hd), color)
            draw(span(-hw - 0.3, hw + 0.3, top, top + RISE * 0.6, -hd - 0.3, hd + 0.3), roof)
        }
    }
    let root = T.position(origin[0], origin[1], origin[2]).rotation(0.0, yaw, 0.0) {
        name = name + "_lod"
        LOD.radius(Math.max(hw + TOWER.width, hd + 1.4)) {
            full_root
            LOD.level(lod.shape) { shape }
            LOD.level(lod.box) { block }
            LOD.level(lod.hide) {}
        }
    }
    return { root = root connect = full.connect disconnect = full.disconnect graph = full.graph }
}
