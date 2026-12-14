import { ui_unlit_material } from "./materials/ui_unlit.mms"
import { gaussian_glow_material, glow_rect, keep_shared } from "./materials/glow_splat.mms"

// A picture of a native RoomGraph's topology: each room a pastel
// box with its name in black, each link a dark green line, on an off-white
// board. Not a floor plan: rooms are laid out in columns by how many links
// they are from the root room (left to right), each column in the order
// the rooms were reached, so a corridor's side rooms stack beside it.
//
// Any size: a wall chart or a card to hold (grabbable). The board lies in
// its local XY plane facing +Z, centred on its origin, width by height
// metres. Built once from graph.rooms() and graph.links(), so make it after
// the graph's links. Rooms are named by their names (Room { name = ... });
// ids below are those names.
//
// options: width (1.0), height (0.6), root (the room on the left; the
// first room otherwise), title (optional, across the top), labels
// (optional: { id: text }; else the room's label, else its id), colors
// (optional: { id: [r, g, b] }; else a pastel by order), grabbable
// (false: true makes it a small held card, attachment_index -1; on a wrist
// slot it lies face up, as panels do), face_up (false: the board in the XZ
// plane facing +Y instead of facing +Z), highlight_current (false: frame your room, following
// its RoomChanged), tracked (optional: fn() returning [{ point, kind }],
// kind "player", "remote" or "npc": markers in the rooms they're in,
// placed by graph.locate ten times a second while the map is active),
// name.
// A drawn schematic, rather than the automatic columns (all optional; spots
// are [u, v], fractions of the board from its top left):
//   positions: { id: [u, v] } where each room's box goes;
//   box: [w, h], the boxes' size as fractions of the board;
//   areas: [{ rect: [u0, v0, u1, v1], color, label }] drawn under all
//     (a mountain's outline, say), label at its top left;
//   lines: [{ points: [[u, v], ...], color, stops: [{ at: [u, v], label }] }]
//     (rail lines, under the links), each stop a dot with its name below;
//   doors: [{ between: [id, id], label, at }], a button on that link (or,
//     with a plan and at ([x, z], world), where the door is), glowing
//     green while open and yellow while shut (set_blocked(index, shut)).
// A floor plan (plan: { rect: [u0, v0, u1, v1], margin (metres, 2) }):
// the rooms drawn to scale inside that part of the board from the boxes
// of their room_box zones (graph.rooms()), seen from above with world +X
// to the right and -Z up; each room's plate stands out from the board by
// its floor's height (a relief, at the plan's scale, or plan.relief board
// metres per metre), so higher floors are nearer; no links (the
// rooms touch), each labelled in its largest box. A room is lit (its
// pastel) while loaded and dark while not, and the plan's corner counts
// the loaded rooms. Each room is its own node, named name + "_room_" + id
// (root.rooms[id]: { node, fills }); shapes: { id: [[x, z], ...] }
// replaces a room's boxes with that outline (R.polygon). Every box and
// outline has a border BORDER_M wide (world metres), its pastel darkened,
// which dims with the room. plan_lines:
// [{ points: [[x, z], ...], color }] are drawn in the plan (track through
// it, say), kept inside it.
// Returns its root T with set_active(on) (presence markers update only
// while active; off by default), door_buttons (by index: on(button,
// "Click", ...)) and set_blocked(index, shut) on it.
let BOARD = [0.95, 0.94, 0.90]
let LINK = [0.16, 0.42, 0.28]
let TEXT = [0.06, 0.07, 0.08]
let FRAME = [0.10, 0.30, 0.20]
let PASTELS = [
    [0.78, 0.88, 0.98], [0.98, 0.84, 0.78], [0.80, 0.94, 0.82], [0.96, 0.90, 0.70],
    [0.88, 0.82, 0.96], [0.98, 0.80, 0.88], [0.76, 0.92, 0.92], [0.92, 0.92, 0.80],
]
let MARKER_COLORS = { player = [0.15, 0.35, 0.90] remote = [0.55, 0.20, 0.75] npc = [0.85, 0.15, 0.15] }
let STOP = [0.12, 0.13, 0.15]
// A plan's room borders: the room's own pastel darkened (BORDER_SHADE),
// BORDER_M metres wide in the world (about 7% of a 2.4 m hallway).
let BORDER_SHADE = 0.5
let BORDER_M = 0.18
let BUTTON = [0.30, 0.32, 0.36]
let OPEN_GLOW = [0.25, 1.0, 0.4, 0.9]
let SHUT_GLOW = [1.0, 0.82, 0.15, 0.95]
let glow_shared = { material = null }
fn door_glow_material() {
    if !glow_shared.material { glow_shared.material = keep_shared(gaussian_glow_material(1.8)) }
    return glow_shared.material
}
let MARKERS = 8
let PRESENCE_INTERVAL = 0.1

fn flat_box(x, y, z, w, h, color) {
    return T.position(x, y, z).scale(w, h, 0.002) {
        R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
    }
}

// MMS's Math has no min or max.
fn lesser(a, b) {
    if a < b { return a }
    return b
}
fn greater(a, b) {
    if a > b { return a }
    return b
}

// Text centred on (x, y), its characters `size` square.
fn caption(text, x, y, z, size) {
    let n = len(text)
    return T.position(x - n * size / 2.0, y + size / 2.0, z).scale(size, size, size) {
        Text { text C.rgba(TEXT[0], TEXT[1], TEXT[2], 1.0) }
    }
}


export fn room_graph_map(graph, options) {
    let width = 1.0
    let height = 0.6
    let name = "room_graph_map"
    if options["width"] != null { width = options.width }
    if options["height"] != null { height = options.height }
    if options["name"] != null { name = options.name }
    // The graph's rooms as { id (the room's name), label, links (names),
    // loaded, boxes, room }.
    let records = graph.rooms()
    fn name_of(room) {
        if room == null { return null }
        for record in records { if record.room == room { return record.name } }
        return null
    }
    let rooms = []
    for record in records {
        let names = []
        for other in record.links { names.push(name_of(other)) }
        rooms.push({ id = record.name label = record.label links = names loaded = record.loaded boxes = record.boxes room = record.room })
    }
    let state = { active = false tick = null wait = 0.0 }
    if len(rooms) == 0 { return T { name = name } }

    // Columns by links from the root, breadth first.
    let order = {}
    for i in range(len(rooms)) { order[rooms[i].id] = i }
    let root_id = rooms[0].id
    if options["root"] != null && order[options.root] != null { root_id = options.root }
    let column = {}
    let columns = [[root_id]]
    column[root_id] = 0
    for step in range(len(rooms)) {
        if step < len(columns) {
            let next = []
            for id in columns[step] {
                for other in rooms[order[id]].links {
                    if column[other] == null {
                        column[other] = step + 1
                        next.push(other)
                    }
                }
            }
            if len(next) > 0 { columns.push(next) }
        }
    }
    // Rooms not reached from the root get a column of their own at the end.
    let stray = []
    for room in rooms { if column[room.id] == null { stray.push(room.id) } }
    if len(stray) > 0 { columns.push(stray) }

    // Cells: the board less a margin (and the title's band) split evenly.
    let margin = height * 0.06
    let title = options["title"]
    let title_band = 0.0
    if title { title_band = height * 0.12 }
    let rows = 1
    for ids in columns { if len(ids) > rows { rows = len(ids) } }
    let cell_w = (width - 2.0 * margin) / len(columns)
    let cell_h = (height - 2.0 * margin - title_band) / rows
    let box_w = cell_w * 0.72
    let box_h = cell_h * 0.62
    let top = height / 2.0 - margin - title_band
    let left = -width / 2.0 + margin
    let at = {}
    for c in range(len(columns)) {
        let ids = columns[c]
        // Each column centred vertically.
        let offset = (rows - len(ids)) * cell_h / 2.0
        for r in range(len(ids)) {
            at[ids[r]] = [left + (c + 0.5) * cell_w, top - offset - (r + 0.5) * cell_h]
        }
    }

    // Hand-placed spots override the columns.
    fn board(spot) { return [-width / 2.0 + spot[0] * width, height / 2.0 - spot[1] * height] }
    let positions = options["positions"]
    if positions {
        for room in rooms {
            let spot = positions[room.id]
            if spot != null { at[room.id] = board(spot) }
        }
    }
    if options["box"] != null {
        box_w = options.box[0] * width
        box_h = options.box[1] * height
    }
    fn strip(a, b, thickness, z, color) {
        let dx = b[0] - a[0]
        let dy = b[1] - a[1]
        let length = Math.sqrt(dx * dx + dy * dy)
        return T.position((a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, z).rotation(0.0, 0.0, Math.atan2(dy, dx))
            .scale(length + thickness, thickness, 0.002) { R.cube() { C.rgba(color[0], color[1], color[2], 1.0) } }
    }

    // Board, areas, lines, links and boxes, gathered first, then combined in
    // one draw.
    let parts = [flat_box(0.0, 0.0, 0.0, width, height, BOARD)]
    let labels = T { name = name + "_labels" }
    let text_size = height * 0.03
    if options["areas"] {
        for area in options.areas {
            let a = board([area.rect[0], area.rect[1]])
            let b = board([area.rect[2], area.rect[3]])
            parts.push(flat_box((a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, 0.001, b[0] - a[0], a[1] - b[1], area.color))
            if area["label"] { labels.attach(caption(area.label, a[0] + len(area.label) * text_size * 0.5 + text_size, a[1] - text_size * 1.2, 0.01, text_size)) }
        }
    }
    let stop_parts = []
    if options["lines"] {
        let thickness = height * 0.014
        for one in options.lines {
            let color = one.color
            for i in range(len(one.points) - 1) {
                parts.push(strip(board(one.points[i]), board(one.points[i + 1]), thickness, 0.002, color))
            }
            if one["stops"] {
                for stop in one.stops {
                    let p = board(stop.at)
                    let dot = thickness * 2.2
                    parts.push(flat_box(p[0], p[1], 0.0045, dot, dot, STOP))
                    labels.attach(caption(stop.label, p[0], p[1] - dot - text_size * 0.4, 0.01, text_size))
                }
            }
        }
    }
    // The floor plan: world [x, z] to board [x, y], to scale.
    let plan = options["plan"]
    let plan_map = { scale = 1.0 cx = 0.0 cy = 0.0 wx = 0.0 wz = 0.0 x0 = 0.0 x1 = 0.0 z0 = 0.0 z1 = 0.0 }
    fn plan_at(x, z) {
        let cx = greater(plan_map.x0, lesser(plan_map.x1, x))
        let cz = greater(plan_map.z0, lesser(plan_map.z1, z))
        return [plan_map.cx + (cx - plan_map.wx) * plan_map.scale, plan_map.cy - (cz - plan_map.wz) * plan_map.scale]
    }
    // Each room's spot and size on the board (its largest box, in a plan).
    let sizes = {}
    let room_nodes = {}
    let room_fills = {}
    let room_borders = {}
    // Each room's depth off the board (a plan stands higher floors out).
    let room_depth = {}
    let room_colors = {}
    let outlines = options["shapes"]
    // Not hit by rays: the door buttons stand in front of them.
    let plan_rooms = T { name = name + "_plan_rooms" Raycastable.disabled() }
    let plan_text = { count = null }
    if plan {
        let margin_m = 2.0
        if plan["margin"] != null { margin_m = plan.margin }
        let x0 = 1000000000.0
        let x1 = -1000000000.0
        let z0 = 1000000000.0
        let z1 = -1000000000.0
        for room in rooms {
            for b in room.boxes {
                x0 = lesser(x0, b[0])
                x1 = greater(x1, b[1])
                z0 = lesser(z0, b[4])
                z1 = greater(z1, b[5])
            }
        }
        if outlines {
            for room in rooms {
                let outline = outlines[room.id]
                if outline {
                    for point in outline {
                        x0 = lesser(x0, point[0])
                        x1 = greater(x1, point[0])
                        z0 = lesser(z0, point[1])
                        z1 = greater(z1, point[1])
                    }
                }
            }
        }
        x0 = x0 - margin_m
        x1 = x1 + margin_m
        z0 = z0 - margin_m
        z1 = z1 + margin_m
        let r0 = board([plan.rect[0], plan.rect[1]])
        let r1 = board([plan.rect[2], plan.rect[3]])
        plan_map.scale = lesser((r1[0] - r0[0]) / (x1 - x0), (r0[1] - r1[1]) / (z1 - z0))
        plan_map.cx = (r0[0] + r1[0]) / 2.0
        plan_map.cy = (r0[1] + r1[1]) / 2.0
        plan_map.wx = (x0 + x1) / 2.0
        plan_map.wz = (z0 + z1) / 2.0
        plan_map.x0 = x0
        plan_map.x1 = x1
        plan_map.z0 = z0
        plan_map.z1 = z1
        // The plan's ground: the board a shade darker, the plan's extent.
        let g0 = plan_at(x0, z0)
        let g1 = plan_at(x1, z1)
        parts.push(flat_box((g0[0] + g1[0]) / 2.0, (g0[1] + g1[1]) / 2.0, 0.001, g1[0] - g0[0], g0[1] - g1[1], [0.84, 0.83, 0.80]))
        if options["plan_lines"] {
            let thickness = height * 0.012
            for one in options.plan_lines {
                for i in range(len(one.points) - 1) {
                    let a = one.points[i]
                    let b = one.points[i + 1]
                    parts.push(strip(plan_at(a[0], a[1]), plan_at(b[0], b[1]), thickness, 0.002, one.color))
                }
            }
        }
        // Higher floors drawn over lower ones: rank the rooms by their
        // lowest box's floor.
        let floors = []
        let lowest = 1000000000.0
        for room in rooms {
            let low = 1000000000.0
            for b in room.boxes { low = lesser(low, b[2]) }
            floors.push(low)
            lowest = lesser(lowest, low)
        }
        // Relief: a floor stands out from the board by its height, at the
        // plan's scale unless plan.relief gives board metres per metre.
        let relief = plan_map.scale
        if plan["relief"] != null { relief = plan.relief }
        for i in range(len(rooms)) {
            let room = rooms[i]
            let rank = 0
            for j in range(len(rooms)) {
                if floors[j] < floors[i] || (floors[j] == floors[i] && j < i) { rank = rank + 1 }
            }
            let z = 0.005 + (floors[i] - lowest) * relief + rank * 0.0004
            room_depth[room.id] = z
            let color = PASTELS[i % len(PASTELS)]
            if options["colors"] != null && options.colors[room.id] != null { color = options.colors[room.id] }
            room_colors[room.id] = color
            let fills = []
            let borders = []
            let edge_color = [color[0] * BORDER_SHADE, color[1] * BORDER_SHADE, color[2] * BORDER_SHADE]
            let node = T { name = name + "_room_" + room.id }
            // Largest box: where the label and markers go.
            let best = null
            let best_area = -1.0
            let outline = null
            if outlines { outline = outlines[room.id] }
            if outline {
                let points = []
                let lo = [1000000000.0, 1000000000.0]
                let hi = [-1000000000.0, -1000000000.0]
                for point in outline {
                    let p = plan_at(point[0], point[1])
                    points.push(p)
                    lo = [lesser(lo[0], p[0]), lesser(lo[1], p[1])]
                    hi = [greater(hi[0], p[0]), greater(hi[1], p[1])]
                }
                let fill = R.polygon(name + "/" + room.id, points) { ui_unlit_material() C.rgba(color[0], color[1], color[2], 1.0) }
                let spot = T.position(0.0, 0.0, z) { fill }
                node.attach(spot)
                // The border along each edge, over the fill.
                let border = BORDER_M * plan_map.scale
                for k in range(len(points)) {
                    let edge = strip(points[k], points[(k + 1) % len(points)], border, z + 0.0002, edge_color)
                    node.attach(edge)
                    for part in edge.query_all("renderable") { borders.push(part) }
                }
                fills.push(fill)
                best = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, hi[0] - lo[0], hi[1] - lo[1]]
            } else {
                for b in room.boxes {
                    let p0 = plan_at(b[0], b[4])
                    let p1 = plan_at(b[1], b[5])
                    let w = p1[0] - p0[0]
                    let h = p0[1] - p1[1]
                    // A dark box the room's size with its fill inset by the
                    // border.
                    let border = lesser(BORDER_M * plan_map.scale, lesser(w, h) * 0.25)
                    let edge_fill = R.cube() { ui_unlit_material() C.rgba(edge_color[0], edge_color[1], edge_color[2], 1.0) }
                    let edge = T.position((p0[0] + p1[0]) / 2.0, (p0[1] + p1[1]) / 2.0, z).scale(w, h, 0.002) { edge_fill }
                    node.attach(edge)
                    borders.push(edge_fill)
                    let fill = R.cube() { ui_unlit_material() C.rgba(color[0], color[1], color[2], 1.0) }
                    let spot = T.position((p0[0] + p1[0]) / 2.0, (p0[1] + p1[1]) / 2.0, z + 0.0002)
                        .scale(w - 2.0 * border, h - 2.0 * border, 0.002) { fill }
                    node.attach(spot)
                    fills.push(fill)
                    if w * h > best_area {
                        best_area = w * h
                        best = [(p0[0] + p1[0]) / 2.0, (p0[1] + p1[1]) / 2.0, w, h]
                    }
                }
            }
            if best {
                at[room.id] = [best[0], best[1]]
                sizes[room.id] = [best[2], best[3]]
                let text = null
                if options["labels"] != null { text = options.labels[room.id] }
                if !text { text = room.label }
                if !text { text = room.id }
                let size = best[2] * 0.9 / len(text)
                if size > best[3] * 0.4 { size = best[3] * 0.4 }
                if size < height * 0.014 { size = height * 0.014 }
                node.attach(caption(text, best[0], best[1], z + 0.002, size))
            }
            plan_rooms.attach(node)
            room_nodes[room.id] = node
            room_fills[room.id] = fills
            room_borders[room.id] = borders
        }
        // The loaded rooms' count, at the plan's top left.
        let count_size = height * 0.03
        let count_text = Text { name = name + "_loaded_count" "Loaded: 0 / " + len(rooms) C.rgba(TEXT[0], TEXT[1], TEXT[2], 1.0) }
        plan_text.count = count_text
        let corner = board([plan.rect[0], plan.rect[1]])
        let count_spot = T.position(corner[0] + count_size, corner[1] - count_size * 0.5, 0.01).scale(count_size, count_size, count_size) {
            Raycastable.disabled()
            count_text
        }
        plan_rooms.attach(count_spot)
    }
    fn room_w(id) {
        if sizes[id] { return sizes[id][0] }
        return box_w
    }
    fn room_h(id) {
        if sizes[id] { return sizes[id][1] }
        return box_h
    }

    // Links under the boxes: a strip from centre to centre (not in a plan).
    let line = box_h * 0.06
    if plan { line = height * 0.006 }
    for pair in graph.links() {
        let a = at[name_of(pair[0])]
        let b = at[name_of(pair[1])]
        if a && b && !plan {
            let dx = b[0] - a[0]
            let dy = b[1] - a[1]
            let length = Math.sqrt(dx * dx + dy * dy)
            parts.push(T.position((a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, 0.003).rotation(0.0, 0.0, Math.atan2(dy, dx))
                .scale(length, line, 0.002) { R.cube() { C.rgba(LINK[0], LINK[1], LINK[2], 1.0) } })
        }
    }
    // The schematic's boxes (a plan draws its own rooms).
    let schematic_rooms = rooms
    if plan { schematic_rooms = [] }
    for i in range(len(schematic_rooms)) {
        let room = rooms[i]
        let p = at[room.id]
        let color = PASTELS[i % len(PASTELS)]
        if options["colors"] != null && options.colors[room.id] != null { color = options.colors[room.id] }
        parts.push(flat_box(p[0], p[1], 0.006, box_w, box_h, color))
        let text = null
        if options["labels"] != null { text = options.labels[room.id] }
        if !text { text = room.label }
        if !text { text = room.id }
        // As large as fits the box's width, at most a third of its height.
        let size = box_w * 0.88 / len(text)
        if size > box_h * 0.32 { size = box_h * 0.32 }
        labels.attach(caption(text, p[0], p[1] + box_h * 0.12, 0.01, size))
    }
    if title {
        let size = title_band * 0.6
        if size * len(title) > width * 0.9 { size = width * 0.9 / len(title) }
        labels.attach(caption(title, 0.0, height / 2.0 - margin - title_band / 2.0, 0.01, size))
    }
    let shapes = CombineMesh {
        name = name + "_shapes"
        ui_unlit_material()
        for part in parts { part }
    }
    // Door buttons on their links, each with its glow (one glow material:
    // one instanced draw) and its name.
    let door_buttons = []
    let door_glows = []
    let door_parts = []
    if options["doors"] {
        let size = height * 0.05
        for i in range(len(options.doors)) {
            let door = options.doors[i]
            let a = at[door.between[0]]
            let b = at[door.between[1]]
            if a && b {
                let p = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]
                let depth = 0.02
                if plan {
                    if door["at"] != null { p = plan_at(door.at[0], door.at[1]) }
                    for id in door.between { if room_depth[id] != null { depth = greater(depth, room_depth[id] + 0.015) } }
                }
                let text = door.label
                let button = T.position(p[0], p[1], depth) {
                    name = name + "_door_button_" + i
                    T.scale(size, size, size * 0.4) {
                        R.cube() { ui_unlit_material() C.rgba(BUTTON[0], BUTTON[1], BUTTON[2], 1.0) Raycastable.click_only() { interaction_priority(180) } }
                    }
                    T.position(size * 0.7, -text_size * 0.5, 0.0).scale(text_size, text_size, text_size) {
                        Raycastable.disabled()
                        Text { text C.rgba(TEXT[0], TEXT[1], TEXT[2], 1.0) }
                    }
                }
                let glow = T.position(p[0], p[1], depth + 0.01) {
                    Raycastable.disabled()
                    door_glow_material()
                    glow_rect(size, size, size * 0.45, OPEN_GLOW)
                }
                door_buttons.push(button)
                door_glows.push(glow.query_all("renderable"))
                door_parts.push(button)
                door_parts.push(glow)
            } else {
                door_buttons.push(null)
                door_glows.push([])
            }
        }
    }
    fn set_blocked(index, shut) {
        if index >= len(door_glows) { return }
        let tint = OPEN_GLOW
        if shut { tint = SHUT_GLOW }
        for part in door_glows[index] { part.set_color(tint) }
    }
    // Everything drawn hangs from the face: turned to face +Y for a card.
    let card = options["grabbable"] == true
    let face = T { shapes plan_rooms labels for part in door_parts { part } }
    if options["face_up"] == true { face = T.rotation(-Math.pi / 2.0, 0.0, 0.0) { shapes plan_rooms labels for part in door_parts { part } } }
    let root = T {
        name = name
        if card { Grabbable.attachment_index(-1) {} }
        face
    }
    if card { root.align_to_equipment_slot = true }
    root.door_buttons = door_buttons
    root.set_blocked = set_blocked

    // A plan's rooms lit while loaded, dark while not, and the count.
    if plan {
        let rooms_out = {}
        for room in rooms { rooms_out[room.id] = { node = room_nodes[room.id] fills = room_fills[room.id] borders = room_borders[room.id] } }
        root.rooms = rooms_out
        let loaded = {}
        fn light(id, on) {
            let color = room_colors[id]
            let fills = room_fills[id]
            if !color || !fills { return }
            let k = 0.38
            if on { k = 1.0 }
            for fill in fills { fill.set_color([color[0] * k, color[1] * k, color[2] * k, 1.0]) }
            let e = k * BORDER_SHADE
            for border in room_borders[id] { border.set_color([color[0] * e, color[1] * e, color[2] * e, 1.0]) }
        }
        fn count() {
            let n = 0
            for room in rooms { if loaded[room.id] == true { n = n + 1 } }
            plan_text.count.set_text("Loaded: " + n + " / " + len(rooms))
        }
        for room in rooms {
            loaded[room.id] = room.loaded == true
            light(room.id, room.loaded == true)
        }
        count()
        fn watch_loaded(id, room) {
            on(room, "RoomLoaded", fn(event) {
                loaded[id] = event.loaded
                light(id, event.loaded)
                count()
            })
        }
        for room in rooms { watch_loaded(room.id, room.room) }
    }

    // Your room framed, moved when it changes.
    if options["highlight_current"] == true {
        let frame = T.position(0.0, 0.0, 0.004).scale(box_w + line * 3.0, box_h + line * 3.0, 0.002) {
            R.cube() { ui_unlit_material() C.rgba(FRAME[0], FRAME[1], FRAME[2], 1.0) }
        }
        face.attach(frame)
        fn show_current(id) {
            let p = null
            if id != null { p = at[id] }
            if p {
                let depth = 0.004
                if room_depth[id] != null { depth = room_depth[id] - 0.001 }
                frame.update_transform([p[0], p[1], depth], [0.0, 0.0, 0.0], [room_w(id) + line * 3.0, room_h(id) + line * 3.0, 0.002])
                frame.set_rendered(true)
            } else { frame.set_rendered(false) }
        }
        show_current(name_of(graph.current()))
        on(graph, "RoomChanged", fn(event) { show_current(name_of(event.to)) })
    }

    // Presence: a pool of markers placed in their rooms' boxes, along the
    // bottom of the box, one after another.
    let tracked = options["tracked"]
    if tracked {
        let markers = []
        let dot = box_h * 0.16
        if plan { dot = height * 0.022 }
        for m in range(MARKERS) {
            let tint = R.cube() { ui_unlit_material() C.rgba(0.0, 0.0, 0.0, 1.0) }
            let marker = T.position(0.0, 0.0, 0.012).scale(dot, dot, 0.002) { tint }
            marker.set_rendered(false)
            face.attach(marker)
            markers.push({ node = marker tint = tint room = null kind = null slot = -1 })
        }
        fn place() {
            let counts = {}
            let used = 0
            for item in tracked() {
                if used < MARKERS {
                    let id = name_of(graph.locate(item.point))
                    let marker = markers[used]
                    if id != null && at[id] {
                        let slot = 0
                        if counts[id] != null { slot = counts[id] }
                        counts[id] = slot + 1
                        if marker.room != id || marker.slot != slot {
                            let p = at[id]
                            let x = p[0] - room_w(id) / 2.0 + dot * (1.2 + slot * 1.5)
                            let depth = 0.012
                            if room_depth[id] != null { depth = room_depth[id] + 0.003 }
                            marker.node.update_transform([x, p[1] - room_h(id) * 0.28, depth], [0.0, 0.0, 0.0], [dot, dot, 0.002])
                        }
                        if marker.kind != item.kind {
                            let color = MARKER_COLORS[item.kind]
                            if !color { color = MARKER_COLORS.npc }
                            marker.tint.set_color([color[0], color[1], color[2], 1.0])
                        }
                        if marker.room == null { marker.node.set_rendered(true) }
                        marker.room = id
                        marker.slot = slot
                        marker.kind = item.kind
                        used = used + 1
                    }
                }
            }
            // Markers left over hide.
            for m in range(MARKERS) {
                if m >= used && markers[m].room != null {
                    markers[m].node.set_rendered(false)
                    markers[m].room = null
                    markers[m].slot = -1
                }
            }
        }
        fn poll(event) {
            state.wait = state.wait - event.dt_sec
            if state.wait > 0.0 { return }
            state.wait = PRESENCE_INTERVAL
            Profile.begin("map.presence")
            place()
            Profile.end("map.presence")
        }
        root.set_active = fn(enabled) {
            if enabled && !state.tick {
                place()
                state.tick = on(world, "FrameTick", poll)
            } else if !enabled && state.tick {
                state.tick.remove()
                state.tick = null
            }
        }
    } else {
        root.set_active = fn(enabled) {}
    }
    return root
}
