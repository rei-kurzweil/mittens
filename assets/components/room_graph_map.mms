import { ui_unlit_material } from "./materials/ui_unlit.mms"
import { gaussian_glow_material, glow_rect, keep_shared } from "./materials/glow_splat.mms"

// A picture of a room graph's topology (room_graph.mms): each room a pastel
// box with its name in black, each link a dark green line, on an off-white
// board. Not a floor plan: rooms are laid out in columns by how many links
// they are from the root room (left to right), each column in the order
// the rooms were reached, so a corridor's side rooms stack beside it.
//
// Any size: a wall chart or a card to hold (grabbable). The board lies in
// its local XY plane facing +Z, centred on its origin, width by height
// metres. Built once from graph.rooms() and graph.links(), so make it after
// the graph's rooms and links.
//
// options: width (1.0), height (0.6), root (the room on the left; the
// first room otherwise), title (optional, across the top), labels
// (optional: { id: text }; else the room's label, else its id), grabbable
// (false: true makes it a small held card, attachment_index -1; on a wrist
// slot it lies face up, as panels do), face_up (false: the board in the XZ
// plane facing +Y instead of facing +Z), highlight_current (false: frame your room, following
// graph.on_change), tracked (optional: fn() returning [{ point, kind }],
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
//   doors: [{ between: [id, id], label }], a button on that link, glowing
//     green while open and yellow while shut (set_blocked(index, shut)).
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
    let rooms = graph.rooms()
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
    // Links under the boxes: a strip from centre to centre.
    let line = box_h * 0.06
    for pair in graph.links() {
        let a = at[pair[0]]
        let b = at[pair[1]]
        if a && b {
            let dx = b[0] - a[0]
            let dy = b[1] - a[1]
            let length = Math.sqrt(dx * dx + dy * dy)
            parts.push(T.position((a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, 0.003).rotation(0.0, 0.0, Math.atan2(dy, dx))
                .scale(length, line, 0.002) { R.cube() { C.rgba(LINK[0], LINK[1], LINK[2], 1.0) } })
        }
    }
    for i in range(len(rooms)) {
        let room = rooms[i]
        let p = at[room.id]
        let color = PASTELS[i % len(PASTELS)]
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
                let text = door.label
                let button = T.position(p[0], p[1], 0.02) {
                    name = name + "_door_button_" + i
                    T.scale(size, size, size * 0.4) {
                        R.cube() { ui_unlit_material() C.rgba(BUTTON[0], BUTTON[1], BUTTON[2], 1.0) Raycastable.click_only() { interaction_priority(180) } }
                    }
                    T.position(size * 0.7, -text_size * 0.5, 0.0).scale(text_size, text_size, text_size) {
                        Raycastable.disabled()
                        Text { text C.rgba(TEXT[0], TEXT[1], TEXT[2], 1.0) }
                    }
                }
                let glow = T.position(p[0], p[1], 0.03) {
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
    let face = T { shapes labels for part in door_parts { part } }
    if options["face_up"] == true { face = T.rotation(-Math.pi / 2.0, 0.0, 0.0) { shapes labels for part in door_parts { part } } }
    let root = T {
        name = name
        if card { Grabbable.attachment_index(-1) {} }
        face
    }
    if card { root.align_to_equipment_slot = true }
    root.door_buttons = door_buttons
    root.set_blocked = set_blocked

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
                frame.update_transform([p[0], p[1], 0.004], [0.0, 0.0, 0.0], [box_w + line * 3.0, box_h + line * 3.0, 0.002])
                frame.set_rendered(true)
            } else { frame.set_rendered(false) }
        }
        show_current(graph.current())
        graph.on_change(show_current)
    }

    // Presence: a pool of markers placed in their rooms' boxes, along the
    // bottom of the box, one after another.
    let tracked = options["tracked"]
    if tracked {
        let markers = []
        let dot = box_h * 0.16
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
                    let id = graph.locate(item.point)
                    let marker = markers[used]
                    if id != null && at[id] {
                        let slot = 0
                        if counts[id] != null { slot = counts[id] }
                        counts[id] = slot + 1
                        if marker.room != id || marker.slot != slot {
                            let p = at[id]
                            let x = p[0] - box_w / 2.0 + dot * (1.2 + slot * 1.5)
                            marker.node.update_transform([x, p[1] - box_h * 0.28, 0.012], [0.0, 0.0, 0.0], [dot, dot, 0.002])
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
