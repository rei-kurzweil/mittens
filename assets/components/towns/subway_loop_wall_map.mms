import { ui_unlit_material } from "../materials/ui_unlit.mms"
import { gaussian_glow_material, glow_rect, keep_shared } from "../materials/glow_splat.mms"
import { subway_line_segments } from "./subway_loop_layout.mms"

// A wall map of the Subway Station map, drawn from its layout: flat coloured
// boxes with labels, north up. Two panels side by side:
//   left, the whole line end to end: the terrace, the mountain, the line,
//     the end platforms, the pool buildings and the plateaus;
//   right, the inside of the mountain enlarged: the lower station and its
//     platform, the stairwell, the upper station and its line, the tunnels,
//     the security wing, the tiled hallway, the washroom and the pool hall,
//     and "You are here" at the security room.
// The map lies in its local XY plane facing +Z, centred on its origin, about
// 6.9 m wide and 1.8 m tall (a 7 m wall).
//
// doors: [{ x, z, label }] (world spots): each gets a button on the inset
// at its place, pressed by pointing and clicking, glowing green while that
// door is open and yellow while it's shut (set_blocked(index, shut)).
// Returns { root, buttons (their roots, by index: on(button, "Click", ...)),
// set_blocked(index, shut) }.
let OVERVIEW = { center = [-1.65, 0.0] width = 3.6 min_x = -240.0 max_x = 380.0 min_z = -100.0 max_z = 80.0 }
let INSET = { center = [1.8, 0.0] width = 3.0 min_x = -95.0 max_x = 95.0 min_z = -95.0 max_z = 5.0 }
let LINE = [0.95, 0.80, 0.20]
let LABEL = [0.10, 0.11, 0.13]
let LABEL_SIZE = 0.05
let OPEN_GLOW = [0.25, 1.0, 0.4, 0.9]
let SHUT_GLOW = [1.0, 0.82, 0.15, 0.95]
let shared = { glow = null }
fn glow_material() {
    if !shared.glow { shared.glow = keep_shared(gaussian_glow_material(1.8)) }
    return shared.glow
}

fn panel_scale(panel) { return panel.width / (panel.max_x - panel.min_x) }
// A world point (x, z) on a panel: north (-Z) up.
fn on_panel(panel, x, z) {
    let s = panel_scale(panel)
    return [panel.center[0] + (x - (panel.min_x + panel.max_x) / 2.0) * s,
        panel.center[1] - (z - (panel.min_z + panel.max_z) / 2.0) * s]
}
// A flat rectangle for world box [x0, x1] x [z0, z1], `layer` slightly in
// front of the ones below it.
fn area(panel, x0, x1, z0, z1, color, layer) {
    let s = panel_scale(panel)
    let c = on_panel(panel, (x0 + x1) / 2.0, (z0 + z1) / 2.0)
    return T.position(c[0], c[1], 0.004 * layer).scale((x1 - x0) * s, (z1 - z0) * s, 0.002) {
        R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
    }
}
// A strip from world (x, z) a to b, width w (world metres) or at least
// min_width on the panel.
fn strip(panel, a, b, w, min_width, color, layer) {
    let s = panel_scale(panel)
    let pa = on_panel(panel, a[0], a[1])
    let pb = on_panel(panel, b[0], b[1])
    let dx = pb[0] - pa[0]
    let dy = pb[1] - pa[1]
    let length = Math.sqrt(dx * dx + dy * dy)
    let width = w * s
    if width < min_width { width = min_width }
    return T.position((pa[0] + pb[0]) / 2.0, (pa[1] + pb[1]) / 2.0, 0.004 * layer).rotation(0.0, 0.0, Math.atan2(dy, dx))
        .scale(length + width, width, 0.002) {
        R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
    }
}
fn label(panel, x, z, text, size) {
    let at = on_panel(panel, x, z)
    let caption = Text { text C.rgba(LABEL[0], LABEL[1], LABEL[2], 1.0) }
    return T.position(at[0], at[1], 0.03).scale(size, size, size) { caption }
}
// The line on a panel: straights as strips, arcs as chords.
fn line_strips(panel, layout, width, min_width) {
    let strips = []
    for segment in subway_line_segments(layout) {
        if segment.kind == "straight" {
            let one = strip(panel, segment.from, segment.to, width, min_width, LINE, 4)
            strips.push(one)
        } else {
            let steps = 8
            for i in range(steps) {
                let a0 = segment.from + (segment.to - segment.from) * i / steps
                let a1 = segment.from + (segment.to - segment.from) * (i + 1) / steps
                let p0 = [segment.center[0] + segment.radius * Math.cos(a0), segment.center[1] - segment.radius * Math.sin(a0)]
                let p1 = [segment.center[0] + segment.radius * Math.cos(a1), segment.center[1] - segment.radius * Math.sin(a1)]
                let one = strip(panel, p0, p1, width, min_width, LINE, 4)
                strips.push(one)
            }
        }
    }
    return strips
}

export fn subway_wall_map(layout, doors) {
    let flat = ui_unlit_material()
    let m = layout.mountain
    let terrace = layout.terrace
    let hall = layout.hall
    let platform = layout.platform
    let well = layout.stairwell
    let upper = layout.upper
    let wing = layout.security
    let boiler = layout.boiler
    let tunnel = layout.tunnel
    let room = wing.room
    let o = OVERVIEW
    let n = INSET
    let segments = subway_line_segments(layout)
    let east_end = segments[8].to
    let west_end = segments[0].from

    let pieces = [
        // The overview's ground: the plain, the terrace, the mountain and
        // the plateaus beside it.
        area(o, o.min_x, o.max_x, o.min_z, o.max_z, [0.55, 0.78, 0.50], 0),
        area(o, terrace.min_x, terrace.max_x, 0.0, terrace.max_z, [0.70, 0.88, 0.60], 1),
        area(o, m.min_x, m.max_x, m.min_z, 0.0, [0.62, 0.50, 0.40], 1),
        area(o, -205.0, -125.0, -130.0, -60.0, [0.70, 0.60, 0.48], 1),
        area(o, 115.0, 205.0, -110.0, -30.0, [0.70, 0.60, 0.48], 1),
        // Pool buildings along the east run, the end platforms.
        area(o, 153.0, 167.0, 20.0, 32.0, [0.88, 0.65, 0.73], 2),
        area(o, 223.0, 237.0, 20.0, 32.0, [0.94, 0.96, 0.97], 2),
        area(o, 293.0, 307.0, 20.0, 32.0, [0.64, 0.78, 0.86], 2),
        area(o, east_end[0] - 34.0, east_end[0], east_end[1] - 5.6, east_end[1] - 1.6, [0.92, 0.92, 0.90], 5),
        area(o, west_end[0], west_end[0] + 34.0, west_end[1] - 5.6, west_end[1] - 1.6, [0.92, 0.92, 0.90], 5),

        // The inset: the mountain's inside.
        area(n, n.min_x, n.max_x, n.min_z, n.max_z, [0.62, 0.50, 0.40], 0),
        area(n, hall.min_x, hall.max_x, hall.min_z, hall.max_z, [0.45, 0.55, 0.72], 1),
        area(n, platform.min_x, platform.max_x, platform.min_z, platform.edge_z, [0.90, 0.90, 0.86], 2),
        area(n, well.min_x, well.max_x, well.min_z, well.max_z, [0.70, 0.70, 0.74], 2),
        area(n, upper.hall.min_x, upper.hall.max_x, upper.hall.min_z, upper.hall.max_z, [0.62, 0.52, 0.80], 3),
        area(n, upper.tunnel_min_x, upper.tunnel_max_x, upper.min_z, upper.max_z, [0.40, 0.40, 0.46], 2),
        strip(n, [upper.x, upper.min_z], [upper.x, upper.max_z], 1.0, 0.01, LINE, 4),
        area(n, wing.stair_top_x - 17.5, upper.hall.min_x, wing.min_z, wing.max_z, [0.70, 0.70, 0.74], 3),
        area(n, wing.washroom_hall.min_x, wing.washroom_hall.max_x, wing.washroom_hall.min_z, wing.washroom_hall.max_z, [0.80, 0.92, 0.95], 3),
        area(n, wing.washroom_hall.max_x, upper.hall.min_x, wing.link.min_z, wing.link.max_z, [0.80, 0.92, 0.95], 3),
        area(n, boiler.hall.min_x, boiler.hall.max_x, wing.max_z, boiler.hall.max_z, [0.70, 0.70, 0.74], 3),
        area(n, boiler.room.max_x, boiler.hall.min_x, boiler.hall.min_z, boiler.hall.max_z, [0.70, 0.70, 0.74], 3),
        area(n, boiler.room.min_x, boiler.room.max_x, boiler.room.min_z, boiler.room.max_z, [0.36, 0.34, 0.34], 4),
        area(n, wing.pool_hall.min_x, wing.washroom_hall.min_x, wing.pool_hall.min_z, wing.pool_hall.max_z, [0.80, 0.92, 0.95], 3),
        area(n, wing.washroom.x - wing.washroom.depth / 2.0, wing.washroom.x + wing.washroom.depth / 2.0,
            wing.washroom.z - wing.washroom.width / 2.0, wing.washroom.z + wing.washroom.width / 2.0, [0.95, 0.75, 0.85], 4),
        area(n, wing.pool.x - wing.pool.length, wing.pool.x, wing.pool.z - wing.pool.width / 2.0, wing.pool.z + wing.pool.width / 2.0,
            [0.45, 0.80, 0.92], 4),
        area(n, room.x - room.depth / 2.0, room.x + room.depth / 2.0, room.z - room.width / 2.0, room.z + room.width / 2.0,
            [0.95, 0.55, 0.40], 4),
    ]
    let overview_line = line_strips(o, layout, 3.0, 0.012)
    let inset_line = line_strips(n, layout, 2.0 * tunnel.half_width, 0.02)
    let labels = [
        label(o, -60.0, -60.0, "Mountain", LABEL_SIZE),
        label(o, -60.0, 60.0, "Terrace", LABEL_SIZE),
        label(o, 200.0, 12.0, "Pool buildings", LABEL_SIZE),
        label(o, east_end[0] - 40.0, east_end[1] + 14.0, "East end", LABEL_SIZE),
        label(o, west_end[0], west_end[1] + 14.0, "West end", LABEL_SIZE),
        label(o, -205.0, -70.0, "Plateau", LABEL_SIZE * 0.8),
        label(o, 115.0, -40.0, "Plateau", LABEL_SIZE * 0.8),
        label(n, hall.min_x + 1.0, hall.max_z - 3.0, "Lower station", LABEL_SIZE * 0.9),
        label(n, upper.hall.min_x + 0.5, upper.hall.min_z + 3.0, "Upper station", LABEL_SIZE * 0.9),
        label(n, upper.tunnel_max_x + 1.0, upper.min_z + 6.0, "Upper line", LABEL_SIZE * 0.8),
        label(n, room.x - room.depth / 2.0, room.z - room.width / 2.0 - 2.0, "Security", LABEL_SIZE * 0.9),
        label(n, wing.washroom.x - 4.0, wing.washroom.z + 1.0, "Washroom", LABEL_SIZE * 0.8),
        label(n, wing.pool.x - wing.pool.length, wing.pool.z - 7.0, "Pool", LABEL_SIZE * 0.9),
        label(n, boiler.room.min_x + 1.0, boiler.room.max_z - 2.0, "Boiler room", LABEL_SIZE * 0.8),
        label(n, -60.0, -8.0, "West portal", LABEL_SIZE * 0.8),
        label(n, 45.0, -8.0, "East portal", LABEL_SIZE * 0.8),
        label(n, room.x - 2.0, room.z + 6.0, "You are here", LABEL_SIZE * 0.8),
    ]
    // Door buttons on the inset, each with its glow and label.
    let buttons = []
    let glows = []
    let button_parts = []
    for i in range(len(doors)) {
        let door = doors[i]
        let at = on_panel(n, door.x, door.z)
        let caption = Text { door.label C.rgba(LABEL[0], LABEL[1], LABEL[2], 1.0) }
        let button = T.position(at[0], at[1], 0.04) {
            name = "subway_door_button_" + i
            T.scale(0.09, 0.09, 0.04) {
                R.cube() { C.rgba(0.30, 0.32, 0.36, 1.0) Raycastable.click_only() { interaction_priority(180) } }
            }
            T.position(0.06, -0.015, 0.0).scale(0.035, 0.035, 0.035) { Raycastable.disabled() caption }
        }
        let glow = T.position(at[0], at[1], 0.065) {
            Raycastable.disabled()
            glow_material()
            glow_rect(0.09, 0.09, 0.04, OPEN_GLOW)
        }
        buttons.push(button)
        button_parts.push(button)
        button_parts.push(glow)
        glows.push(glow.query_all("renderable"))
    }
    fn set_blocked(index, shut) {
        let tint = OPEN_GLOW
        if shut { tint = SHUT_GLOW }
        for part in glows[index] { part.set_color(tint) }
    }
    let root = T {
        name = "subway_wall_map"
        Raycastable.disabled()
        // A pale board behind both panels.
        T.position(0.0, 0.0, -0.01).scale(6.9, 1.8, 0.01) { R.cube() { flat C.rgba(0.88, 0.89, 0.86, 1.0) } }
        CombineMesh {
            flat
            for piece in pieces { piece }
            for piece in overview_line { piece }
            for piece in inset_line { piece }
        }
        for caption in labels { caption }
        for part in button_parts { part }
    }
    return { root = root buttons = buttons set_blocked = set_blocked }
}
