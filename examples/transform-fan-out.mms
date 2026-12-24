// What a transform write sets off: the writers, what runs at once, what runs
// on every node below, what reads the result later in the frame, and the
// hotspots. docs/task/transform-fan-out-map.md has the map in prose.
// Run: cargo run --release -- load examples/transform-fan-out.mms
// Desktop: WASD + right-drag to fly; click a node for its detail, cost and
// source. The control panel (left) picks how nodes are laid out in space:
//   flow:     a row per group, read top to bottom;
//   depth:    each group on its own plane, further back as it gets further
//             from the write;
//   stack:    abstraction layers stacked up the Y axis (scripts and scene at
//             the bottom, systems, the transform core, indexes and data on
//             top, proposals above);
//   timeline: along X by where in the frame it happens
//             (system_world_update.rs line), a lane per group.
// Edges are tubes with rounded corners (a quarter arc at each turn), routed
// along the axes; their colour is their source's group.

import { info_panel, info_panel_body } from "../assets/components/ui/info_panel.mms"
import { transform_fan_out_notes } from "../assets/components/diagrams/transform_fan_out_notes.mms"

RendererSettings { window_size(1920, 1200) }
BGC.rgba(0.020, 0.018, 0.032, 1.0)
RenderGraph.off()

let SKY = [0.62, 0.84, 1.0, 1.0]
let LAVENDER = [0.80, 0.70, 1.0, 1.0]
let MINT = [0.62, 0.95, 0.80, 1.0]
let PEACH = [1.0, 0.78, 0.66, 1.0]
let GOLD = [1.0, 0.82, 0.48, 1.0]
let WHITE = [0.95, 0.94, 1.0, 1.0]
let MUTED = [0.72, 0.70, 0.82, 1.0]
let DARK = [0.040, 0.034, 0.062, 1.0]
let BLACK = [0.03, 0.025, 0.04, 1.0]

// Groups: what a node is in the story; layers: how abstract it is.
let GROUPS = [
    { label = "01 WRITES" tint = SKY },
    { label = "02 AT ONCE" tint = LAVENDER },
    { label = "03 PER NODE" tint = MINT },
    { label = "04 READ LATER" tint = PEACH },
    { label = "05 HOTSPOTS" tint = GOLD }
]
let LAYERS = ["SCRIPTS + SCENE", "SYSTEMS", "TRANSFORM CORE", "INDEXES + DATA", "PROPOSALS"]

// Each node: its note, group, layer and frame position (the update line it
// happens at, roughly; scripts after the tick at 770).
let NODES = [
    { id = "writers_intents" group = 0 layer = 1 frame = 60 },
    { id = "transitions" group = 0 layer = 1 frame = 231 },
    { id = "writers_systems" group = 0 layer = 1 frame = 285 },
    { id = "writers_scripts" group = 0 layer = 0 frame = 770 },
    { id = "transform_changed" group = 1 layer = 2 frame = 300 },
    { id = "propagate" group = 1 layer = 2 frame = 300 },
    { id = "lights_dependents" group = 1 layer = 2 frame = 300 },
    { id = "skin_bvh" group = 1 layer = 3 frame = 300 },
    { id = "deferral" group = 2 layer = 2 frame = 290 },
    { id = "compact_tree" group = 2 layer = 3 frame = 300 },
    { id = "matrix_world" group = 2 layer = 3 frame = 300 },
    { id = "contact_feed" group = 2 layer = 3 frame = 300 },
    { id = "visual_model" group = 2 layer = 3 frame = 300 },
    { id = "camera_push" group = 2 layer = 2 frame = 300 },
    { id = "operators" group = 2 layer = 2 frame = 300 },
    { id = "no_signal" group = 2 layer = 0 frame = 770 },
    { id = "contacts_pull" group = 3 layer = 1 frame = 266 },
    { id = "carry_pull" group = 3 layer = 1 frame = 294 },
    { id = "bvh_flush" group = 3 layer = 3 frame = 406 },
    { id = "skin_palettes" group = 3 layer = 1 frame = 665 },
    { id = "view_follow" group = 3 layer = 0 frame = 682 },
    { id = "lod_rooms" group = 3 layer = 1 frame = 715 },
    { id = "zone_observation" group = 3 layer = 1 frame = 727 },
    { id = "effects_pull" group = 3 layer = 1 frame = 753 },
    { id = "hot_velocity_twice" group = 4 layer = 4 frame = 285 },
    { id = "hot_contact_feed" group = 4 layer = 4 frame = 300 },
    { id = "hot_instance_buffer" group = 4 layer = 4 frame = 300 },
    { id = "hot_tick_noop" group = 4 layer = 4 frame = 300 },
    { id = "hot_bvh_twice" group = 4 layer = 4 frame = 406 },
    { id = "hot_view_follow" group = 4 layer = 4 frame = 682 },
    { id = "hot_rescan" group = 4 layer = 4 frame = 727 },
    { id = "hot_scripts_late" group = 4 layer = 4 frame = 770 }
]

// From -> to. Writes feed transform_changed; it fans out; per-node work and
// marks feed the readers; readers that write loop back; hotspots point at
// what they'd change.
let EDGES = [
    ["writers_scripts", "writers_intents"],
    ["writers_intents", "transitions"],
    ["writers_intents", "transform_changed"],
    ["transitions", "transform_changed"],
    ["writers_systems", "transform_changed"],
    ["transform_changed", "propagate"],
    ["transform_changed", "lights_dependents"],
    ["transform_changed", "skin_bvh"],
    ["deferral", "propagate"],
    ["compact_tree", "propagate"],
    ["propagate", "matrix_world"],
    ["propagate", "visual_model"],
    ["propagate", "camera_push"],
    ["propagate", "operators"],
    ["matrix_world", "contact_feed"],
    ["contact_feed", "contacts_pull"],
    ["skin_bvh", "bvh_flush"],
    ["skin_bvh", "skin_palettes"],
    ["matrix_world", "carry_pull"],
    ["matrix_world", "zone_observation"],
    ["matrix_world", "lod_rooms"],
    ["matrix_world", "effects_pull"],
    ["contacts_pull", "writers_systems"],
    ["carry_pull", "writers_systems"],
    ["view_follow", "writers_intents"],
    ["hot_contact_feed", "contact_feed"],
    ["hot_instance_buffer", "visual_model"],
    ["hot_view_follow", "view_follow"],
    ["hot_rescan", "zone_observation"],
    ["hot_scripts_late", "writers_scripts"],
    ["hot_velocity_twice", "writers_systems"],
    ["hot_bvh_twice", "bvh_flush"],
    ["hot_tick_noop", "transform_changed"]
]

// Card size and spacing, metres.
let CARD = [3.4, 1.3, 0.10]
let COLUMN = 4.2
let ROW = 2.1
let PLANE_GAP = 5.0
let LAYER_GAP = 3.2
let FRAME_SCALE = 0.04
let WIRE = 0.035
let CORNER = 0.35
let TEXT = 0.16

let notes = transform_fan_out_notes()
let state = { layout = "flow" graph = null mount = null selected = "transform_changed" detail_mount = null }

// ---- Layout rules: a position for every node, by the chosen layout. ----

fn group_nodes(group: f32) -> any {
    let out = []
    for node in NODES {
        if node.group == group { out.push(node) }
    }
    return out
}

fn layer_nodes(layer: f32) -> any {
    let out = []
    for node in NODES {
        if node.layer == layer { out.push(node) }
    }
    return out
}

// Nodes in frame order (a selection sort; a few dozen nodes).
fn by_frame(nodes: any) -> any {
    let rest = []
    for node in nodes { rest.push(node) }
    let out = []
    while len(rest) > 0 {
        let best = 0
        for i in range(len(rest)) {
            if rest[i].frame < rest[best].frame { best = i }
        }
        out.push(rest[best])
        let next = []
        for i in range(len(rest)) {
            if i != best { next.push(rest[i]) }
        }
        rest = next
    }
    return out
}

// Rows of four within a group, the group's rows one after another.
fn flow_positions() -> any {
    let at = {}
    let row = 0.0
    for g in range(len(GROUPS)) {
        let nodes = group_nodes(g)
        for i in range(len(nodes)) {
            at[nodes[i].id] = [(i % 4) * COLUMN, -(row + Math.floor(i / 4)) * ROW, 0.0]
        }
        row = row + Math.ceil(len(nodes) / 4) + 0.6
    }
    return at
}

// Each group on its own plane, further back with each group.
fn depth_positions() -> any {
    let at = {}
    for g in range(len(GROUPS)) {
        let nodes = group_nodes(g)
        for i in range(len(nodes)) {
            at[nodes[i].id] = [(i % 4) * COLUMN, -Math.floor(i / 4) * ROW, -g * PLANE_GAP]
        }
    }
    return at
}

// Abstraction layers up the Y axis, in a row each (two when crowded,
// the second a little behind).
fn stack_positions() -> any {
    let at = {}
    for l in range(len(LAYERS)) {
        let nodes = layer_nodes(l)
        for i in range(len(nodes)) {
            let back = Math.floor(i / 8)
            at[nodes[i].id] = [(i % 8) * COLUMN, l * LAYER_GAP + back * 0.6, -back * 2.4]
        }
    }
    return at
}

// Along X by frame position, a lane per group; nodes at the same moment
// queue up to the right instead of overlapping.
fn timeline_positions() -> any {
    let at = {}
    for g in range(len(GROUPS)) {
        let x = -1000.0
        for node in by_frame(group_nodes(g)) {
            x = Math.max(node.frame * FRAME_SCALE, x + COLUMN)
            at[node.id] = [x, -g * ROW * 1.4, 0.0]
        }
    }
    return at
}

fn positions(layout: str) -> any {
    if layout == "depth" { return depth_positions() }
    if layout == "stack" { return stack_positions() }
    if layout == "timeline" { return timeline_positions() }
    return flow_positions()
}

// Where a group's or layer's label goes, by layout.
fn labels(layout: str) -> any {
    let out = []
    if layout == "stack" {
        for l in range(len(LAYERS)) {
            out.push({ text = LAYERS[l] at = [-COLUMN * 0.9, l * LAYER_GAP, 0.0] tint = MUTED })
        }
        return out
    }
    let row = 0.0
    for g in range(len(GROUPS)) {
        let at = [-COLUMN * 0.9, -g * ROW * 1.4, 0.0]
        if layout == "flow" {
            at = [-COLUMN * 0.9, -row * ROW, 0.0]
            row = row + Math.ceil(len(group_nodes(g)) / 4) + 0.6
        }
        if layout == "depth" { at = [-COLUMN * 0.9, 0.0, -g * PLANE_GAP] }
        out.push({ text = GROUPS[g].label at = at tint = GROUPS[g].tint })
    }
    return out
}

// ---- Rounded tube edges. ----

fn sub(a: vec3, b: vec3) -> vec3 {
    return [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add_scaled(a: vec3, d: vec3, s: f32) -> vec3 {
    return [a[0] + d[0] * s, a[1] + d[1] * s, a[2] + d[2] * s]
}

fn span(d: vec3) -> f32 {
    return Math.abs(d[0]) + Math.abs(d[1]) + Math.abs(d[2])
}

// The unit axis direction of an axis-aligned step.
fn axis_of(d: vec3) -> vec3 {
    let n = span(d)
    return [d[0] / n, d[1] / n, d[2] / n]
}

fn axis_index(d: vec3) -> f32 {
    if Math.abs(d[0]) > 0.5 { return 0 }
    if Math.abs(d[1]) > 0.5 { return 1 }
    return 2
}

// The rotation that turns +Y (a cylinder's axis) onto axis direction d.
fn rotation_to(d: vec3) -> vec3 {
    if d[0] > 0.5 { return [0.0, 0.0, -Math.pi / 2.0] }
    if d[0] < -0.5 { return [0.0, 0.0, Math.pi / 2.0] }
    if d[2] > 0.5 { return [Math.pi / 2.0, 0.0, 0.0] }
    if d[2] < -0.5 { return [-Math.pi / 2.0, 0.0, 0.0] }
    if d[1] < -0.5 { return [Math.pi, 0.0, 0.0] }
    return [0.0, 0.0, 0.0]
}

fn segment(start_at: vec3, d: vec3, run: f32, tint: vec4) -> any {
    let r = rotation_to(d)
    return T.position(start_at[0], start_at[1], start_at[2]).rotation(r[0], r[1], r[2]) {
        R.cylinder(WIRE, run, 8) { C.rgba(tint[0], tint[1], tint[2], tint[3]) }
    }
}

// A quarter arc turning from direction a to direction b around a corner at
// p, radius r. helix_tube draws an arc in its XZ plane about +Y, angle 0 on
// +X and pi/2 on +Z; the arc's plane is turned onto the corner's (XY or YZ),
// and its start and finish angles are those of -b and a in that plane.
fn corner(p: vec3, a: vec3, b: vec3, r: f32, tint: vec4) -> any {
    let center = add_scaled(add_scaled(p, a, -r), b, r)
    let ia = axis_index(a)
    let ib = axis_index(b)
    // Plane coordinates (u, v) and the rotation into that plane.
    let u = 0
    let v = 2
    let turn = [0.0, 0.0, 0.0]
    if (ia == 0 && ib == 1) || (ia == 1 && ib == 0) {
        v = 1
        turn = [-Math.pi / 2.0, 0.0, 0.0]
    }
    if (ia == 1 && ib == 2) || (ia == 2 && ib == 1) {
        u = 1
        turn = [0.0, 0.0, Math.pi / 2.0]
    }
    let start = Math.atan2(-b[v], -b[u])
    let finish = Math.atan2(a[v], a[u])
    let sweep = finish - start
    if sweep > Math.pi { sweep = sweep - 2.0 * Math.pi }
    if sweep < -Math.pi { sweep = sweep + 2.0 * Math.pi }
    return T.position(center[0], center[1], center[2]).rotation(turn[0], turn[1], turn[2]) {
        R.helix_tube(r, WIRE, 0.0, start, sweep, 8, 8) { C.rgba(tint[0], tint[1], tint[2], tint[3]) }
    }
}

// Drop repeated points and points in the middle of a straight run.
fn simplify(points: any) -> any {
    let kept = []
    for p in points {
        if len(kept) == 0 || span(sub(p, kept[len(kept) - 1])) > 0.001 { kept.push(p) }
    }
    let out = []
    for i in range(len(kept)) {
        if i == 0 || i == len(kept) - 1 {
            out.push(kept[i])
        } else {
            let a = axis_of(sub(kept[i], kept[i - 1]))
            let b = axis_of(sub(kept[i + 1], kept[i]))
            if span(sub(a, b)) > 0.001 { out.push(kept[i]) }
        }
    }
    return out
}

// An axis-aligned polyline as a tube, each corner rounded (radius CORNER,
// less where a run is short).
fn rounded_wire(points: any, tint: vec4) -> any {
    let p = simplify(points)
    let n = len(p)
    let radius = []
    for i in range(n) {
        let r = 0.0
        if i > 0 && i < n - 1 {
            let before = span(sub(p[i], p[i - 1]))
            let after = span(sub(p[i + 1], p[i]))
            r = Math.min(CORNER, Math.min(before, after) / 2.0)
        }
        radius.push(r)
    }
    return T {
        for i in range(n - 1) {
            let d = axis_of(sub(p[i + 1], p[i]))
            let run = span(sub(p[i + 1], p[i])) - radius[i] - radius[i + 1]
            if run > 0.001 { segment(add_scaled(p[i], d, radius[i]), d, run, tint) }
        }
        for i in range(n) {
            if i > 0 && i < n - 1 && radius[i] > 0.001 {
                corner(p[i], axis_of(sub(p[i], p[i - 1])), axis_of(sub(p[i + 1], p[i])), radius[i], tint)
            }
        }
    }
}

// From the side of one card facing the other, out along X, across in Y,
// then Z, into the other card's facing side.
fn edge_points(a: vec3, b: vec3) -> any {
    let side = 1.0
    if b[0] < a[0] { side = -1.0 }
    let start = [a[0] + side * CARD[0] / 2.0, a[1], a[2]]
    let finish = [b[0] - side * CARD[0] / 2.0, b[1], b[2]]
    if Math.abs(b[0] - a[0]) < CARD[0] {
        // Stacked: leave from the bottom or top instead.
        let down = -1.0
        if b[1] > a[1] { down = 1.0 }
        start = [a[0], a[1] + down * CARD[1] / 2.0, a[2]]
        finish = [b[0], b[1] - down * CARD[1] / 2.0, b[2]]
        let mid = (start[1] + finish[1]) / 2.0
        return [start, [start[0], mid, start[2]], [finish[0], mid, start[2]], [finish[0], mid, finish[2]], finish]
    }
    let mid = (start[0] + finish[0]) / 2.0
    return [start, [mid, start[1], start[2]], [mid, finish[1], start[2]], [mid, finish[1], finish[2]], finish]
}

// ---- Detail panel. ----

fn paragraph(value: str, size: f32, tint: vec4) -> any {
    return T {
        Style { display("block") width(100%) font_size(size) word_wrap("break-word") color(tint) }
        Text { value C.rgba(tint[0], tint[1], tint[2], tint[3]) }
    }
}

fn detail_section(heading: str, value: str) -> any {
    return T {
        Style { display("flex") flex_direction("column") width(100%) row_gap(0.25) margin_top(0.6) }
        paragraph(heading, 0.76, LAVENDER)
        paragraph(value, 0.96, WHITE)
    }
}

fn detail_content() -> any {
    let note = notes[state.selected]
    return T {
        name = "fan_out_detail_content"
        Style { display("flex") flex_direction("column") width(100%) row_gap(0.35) padding(0.4) }
        paragraph(note.title, 1.30, WHITE)
        paragraph(note.status, 0.84, PEACH)
        paragraph(note.summary, 0.96, MUTED)
        detail_section("WHAT HAPPENS", note.detail)
        detail_section("COST", note.cost)
        detail_section("SOURCE", note.source)
    }
}

fn show_detail(id: str) {
    state.selected = id
    let body = state.detail_mount.query("#accordion_body")
    if body {
        body.remove_subtree()
        state.detail_mount.attach(info_panel_body({
            content = detail_content()
            body_background_color = DARK
            body_text_color = WHITE
        }))
    }
}

// ---- Cards and the graph. ----

fn tint_of(node: any) -> vec4 {
    return GROUPS[node.group].tint
}

fn label(text: str, at: vec3, size: f32, tint: vec4) -> any {
    return T.position(at[0], at[1], at[2]).scale(size, size, size) {
        Text { text C.rgba(tint[0], tint[1], tint[2], tint[3]) }
    }
}

fn card(node: any, at: vec3) -> any {
    let note = notes[node.id]
    let tint = tint_of(node)
    let fill = DARK
    let ink = WHITE
    if note["planned"] {
        fill = GOLD
        ink = BLACK
    }
    let left = -CARD[0] / 2.0 + 0.15
    let item = T.position(at[0], at[1], at[2]) {
        name = "fan_out_card_" + node.id
        Raycastable.enabled() { interaction_priority(25.0) }
        T.scale(CARD[0], CARD[1], CARD[2]) {
            R.cube() { C.rgba(tint[0], tint[1], tint[2], 1.0) }
        }
        T.position(0.0, 0.0, CARD[2] / 2.0 + 0.002).scale(CARD[0] - 0.08, CARD[1] - 0.08, 0.004) {
            R.cube() { C.rgba(fill[0], fill[1], fill[2], 1.0) }
        }
        label(note.status, [left, CARD[1] / 2.0 - 0.22, CARD[2] / 2.0 + 0.01], TEXT * 0.7, tint)
        label(note.title, [left, 0.05, CARD[2] / 2.0 + 0.01], TEXT, ink)
    }
    on(item, "Click", fn(event) { show_detail(node.id) })
    return item
}

fn find_node(id: str) -> any {
    for node in NODES {
        if node.id == id { return node }
    }
    return null
}

fn build_graph(layout: str) -> any {
    let at = positions(layout)
    // Bound before returning: it's attached with attach(), which needs a
    // live component, not a component expression.
    let graph = T {
        name = "fan_out_graph"
        for node in NODES { card(node, at[node.id]) }
        for edge in EDGES {
            rounded_wire(edge_points(at[edge[0]], at[edge[1]]), tint_of(find_node(edge[0])))
        }
        for item in labels(layout) { label(item.text, item.at, TEXT * 1.3, item.tint) }
    }
    return graph
}

fn show_layout(layout: str) {
    state.layout = layout
    if state.graph { state.graph.remove_subtree() }
    state.graph = build_graph(layout)
    state.mount.attach(state.graph)
}

// ---- Control panel: one button per layout. ----

fn layout_button(layout: str, caption: str, y: f32) -> any {
    let item = T.position(0.0, y, 0.0) {
        name = "fan_out_layout_" + layout
        Raycastable.enabled() { interaction_priority(30.0) }
        T.scale(2.6, 0.55, 0.08) { R.cube() { C.rgba(0.13, 0.10, 0.20, 1.0) } }
        label(caption, [-1.15, 0.12, 0.05], TEXT, WHITE)
    }
    on(item, "Click", fn(event) { show_layout(layout) })
    return item
}

let controls = T.position(-9.0, 1.0, 0.0) {
    name = "fan_out_controls"
    label("LAYOUT", [-1.15, 0.75, 0.0], TEXT * 1.3, MUTED)
    layout_button("flow", "flow: rows by group", 0.0)
    layout_button("depth", "depth: a plane per group", -0.7)
    layout_button("stack", "stack: layers up Y", -1.4)
    layout_button("timeline", "timeline: by frame", -2.1)
}
controls

let mount = T.position(-4.0, 3.0, 0.0) { name = "fan_out_mount" }
mount
state.mount = mount
show_layout("flow")

let details_panel = info_panel({
    root_name = "fan_out_details"
    width_gu = 42.0
    unit_scale = 0.095
    title = "Transform fan-out"
    toggle_icon_glow_intensity = 0.0
    toggle_background_color = [0.13, 0.10, 0.20, 1.0]
    toggle_icon_color = WHITE
    body_background_color = DARK
    body_text_color = WHITE
    content_factory = fn() { return detail_content() }
})
T.position(14.0, 3.0, 0.5) { details_panel }
state.detail_mount = details_panel.query("#accordion_body_mount")

// Desktop only: no headset or model assets needed.
Input.speed(4.0) {
    InputTransformMode.forward_z() { fps_rotation() roll_axis_y() }
    T.position(4.0, -2.0, 22.0) { C3D { Pointer {} } }
}
