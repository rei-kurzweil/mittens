import { f32, str, vec3 } from "types"
import { ground_surface, surface_box } from "../materials/ground_surfaces.mms"
import { anime_surface } from "../materials/anime_surface.mms"
import { matcap_metal } from "../materials/matcap_metal.mms"
import { cartoon_glass, CARTOON_GLASS_MATCAP } from "../materials/cartoon_glass.mms"
import { fluorescent_light, cluster_light } from "../fluorescent_light.mms"
import { stall_door } from "../stall_door.mms"
import { VENT } from "./garage_vent.mms"
import { crt_monitor } from "../crt_monitor.mms"
import { rolling_stool } from "../control_room/rolling_stool.mms"
import { push_button_panel } from "../control_room/push_button_panel.mms"

// The control room behind repair_garage.mms's back (+Z) wall, and that wall:
// two big windows onto the garage over a base board, and, to their left seen
// from the garage, a door with glass above and below a white band. Desks stand
// along the windows; the one by the door has the light buttons. It's painted
// almost white. Its door swings into the garage.
//
// Positions are the garage's. CONTROL is where things are, for the cables
// (garage_cables.mms).
type ControlRoom = {
    x0: f32, x1: f32, z0: f32, z1: f32, height: f32
    panel: vec3        // the button panel, on its desk
    panel_back: f32    // and the Z of its back
}
export let CONTROL: ControlRoom = {
    x0 = -4.2, x1 = 6.5, z0 = 8.2, z1 = 12.2, height = 3.3
    panel = [3.35, 0.74, 8.72], panel_back = 8.63
}

let WALL = 0.2
// Each window's glass is 16:11.
let WINDOW = { xs = [-1.5, 2.3], width = 3.5, height = 2.40625, bottom = 0.55 }
let FRAME = 0.05
let BOARD = { height = 0.5, thick = 0.02 }
let DOOR = { x0 = 4.75, x1 = 5.70, height = 2.1 }

// Painted: faint concrete, almost white.
let PAINT = [0.96, 0.96, 0.95]
let PAINT_FLOOR = [0.88, 0.88, 0.87]
let TRIM = [0.90, 0.91, 0.92]
let METAL = [0.60, 0.62, 0.65]
let PLASTIC = [0.97, 0.97, 0.96]
// Panes face the garage and can't be seen from inside. The alpha puts them in
// the see-through pass (cartoon_glass.mms).
let GLASS = [0.82, 0.92, 0.98, 0.99]
let CHROME = "assets/textures/pool/chrome-matcap.png"

let DESK = { xs = [-2.5, -0.67, 1.17, 3.0], width = 1.6, depth = 0.8, back = 8.26 }
let DESK_TOP = [0.84, 0.80, 0.72]
let DESK_LEG = [0.36, 0.38, 0.41]

fn box(position: vec3, size: vec3, color: any, surface: any) -> any {
    return T.position(position[0], position[1], position[2]).scale(size[0], size[1], size[2]) {
        R.cube() { surface C.rgba(color[0], color[1], color[2], 1.0) }
    }
}
fn span(x0: f32, x1: f32, y0: f32, y1: f32, z0: f32, z1: f32, color: any, surface: any) -> any {
    return surface_box([(x0 + x1) / 2.0, (y0 + y1) / 2.0, (z0 + z1) / 2.0], [x1 - x0, y1 - y0, z1 - z0], color, surface, true)
}

// The wall between them, `width` wide and `height` high on the garage's side:
// half its thickness in the garage's concrete, half painted.
fn front_wall(name: str, width: f32, height: f32, wall_color: any, concrete: any, paint: any) -> any {
    let root = T { name = name }
    let half = WINDOW.width / 2.0 + FRAME
    let low = WINDOW.bottom - FRAME
    let high = WINDOW.bottom + WINDOW.height + FRAME
    let middle = CONTROL.z0 - WALL / 2.0
    let first = WINDOW.xs[0]
    let second = WINDOW.xs[1]
    // [x0, x1, y0, y1]: beside, under and over the openings.
    let pieces = [
        [-width / 2.0, first - half, 0.0, height],
        [first + half, second - half, low, high],
        [first - half, second + half, 0.0, low],
        [first - half, second + half, high, height],
        [second + half, DOOR.x0, 0.0, height],
        [DOOR.x0, DOOR.x1, DOOR.height, height],
        [DOOR.x1, width / 2.0, 0.0, height],
    ]
    for p in pieces {
        let outer = span(p[0], p[1], p[2], p[3], CONTROL.z0 - WALL, middle, wall_color, concrete)
        let inner = span(p[0], p[1], p[2], p[3], middle, CONTROL.z0, PAINT, paint)
        root.attach(outer)
        root.attach(inner)
    }
    // The base board under the windows, on both sides.
    let trim = anime_surface()
    for z in [CONTROL.z0 - WALL - BOARD.thick / 2.0, CONTROL.z0 + BOARD.thick / 2.0] {
        let board = box([(first + second) / 2.0, BOARD.height / 2.0, z],
            [second - first + 2.0 * half, BOARD.height, BOARD.thick], TRIM, trim)
        root.attach(board)
    }
    return root
}

fn window(name: str, x: f32, glass: any, trim: any) -> any {
    let y = WINDOW.bottom + WINDOW.height / 2.0
    let depth = WALL + 0.03
    return T.position(x, y, CONTROL.z0 - WALL / 2.0) {
        name = name
        for side in [-1.0, 1.0] {
            box([side * (WINDOW.width + FRAME) / 2.0, 0.0, 0.0], [FRAME, WINDOW.height + 2.0 * FRAME, depth], METAL, trim)
            box([0.0, side * (WINDOW.height + FRAME) / 2.0, 0.0], [WINDOW.width, FRAME, depth], METAL, trim)
        }
        T.rotation(0.0, Math.pi, 0.0).scale(WINDOW.width, WINDOW.height, 1.0) {
            R.plane() { glass Texture.with_uri(CARTOON_GLASS_MATCAP) C.rgba(GLASS[0], GLASS[1], GLASS[2], GLASS[3]) }
        }
        Zone.cube([WINDOW.width / 2.0, WINDOW.height / 2.0, 0.05]) { Collidable.static() {} }
    }
}

// What the door's leaf is made of, in the leaf's own frame (its middle at the
// origin, +X its free edge): white plastic round two panes, and a metal knob
// on each side.
fn door_leaf(width: f32, height: f32, glass: any, trim: any) -> any {
    let stile = 0.10
    let thick = 0.04
    let pane = width - 2.0 * stile
    // Up from its bottom: rail, glass, the band, the larger glass, rail.
    let at = [0.0, 0.10, 0.60, 0.98, height - 0.10, height]
    let chrome = matcap_metal()
    let leaf = T {
        for side in [-1.0, 1.0] { box([side * (width - stile) / 2.0, 0.0, 0.0], [stile, height, thick], PLASTIC, trim) }
        for i in [0, 2, 4] {
            box([0.0, (at[i] + at[i + 1] - height) / 2.0, 0.0], [pane, at[i + 1] - at[i], thick], PLASTIC, trim)
        }
        for i in [1, 3] {
            T.position(0.0, (at[i] + at[i + 1] - height) / 2.0, 0.0).scale(pane, at[i + 1] - at[i], 1.0) {
                R.plane() { glass Texture.with_uri(CARTOON_GLASS_MATCAP) C.rgba(GLASS[0], GLASS[1], GLASS[2], GLASS[3]) }
            }
        }
        // R.cylinder runs up +Y: turned to stick out of each face.
        for side in [-1.0, 1.0] {
            T.position(width / 2.0 - stile / 2.0, 0.95 - height / 2.0, side * thick / 2.0) {
                T.rotation(side * Math.pi / 2.0, 0.0, 0.0) {
                    R.cylinder(0.030, 0.008, 20) { chrome Texture.with_uri(CHROME) TextureFiltering.linear() }
                    R.cylinder(0.011, 0.045, 14) { chrome Texture.with_uri(CHROME) TextureFiltering.linear() }
                }
                T.position(0.0, 0.0, side * 0.055).scale(0.056, 0.056, 0.045) {
                    R.sphere() { chrome Texture.with_uri(CHROME) TextureFiltering.linear() }
                }
            }
        }
    }
    return leaf
}

fn desk(name: str, x: f32, monitor_x: f32, trim: any) -> any {
    let top = CONTROL.panel[1]
    let keyboard = [0.44, 0.022, 0.15]
    let z = DESK.back + DESK.depth / 2.0
    return T.position(x, 0.0, z) {
        name = name
        box([0.0, top - 0.02, 0.0], [DESK.width, 0.04, DESK.depth], DESK_TOP, trim)
        for side in [-1.0, 1.0] {
            box([side * (DESK.width / 2.0 - 0.04), (top - 0.04) / 2.0, 0.0], [0.04, top - 0.04, DESK.depth - 0.08], DESK_LEG, trim)
        }
        T.position(0.0, top / 2.0, 0.0) { Zone.cube([DESK.width / 2.0, top / 2.0, DESK.depth / 2.0]) { Collidable.static() {} } }
        T.position(monitor_x, top, -0.04) { crt_monitor() }
        box([monitor_x, top + keyboard[1] / 2.0, 0.28], keyboard, [0.80, 0.79, 0.72], trim)
        T.position(monitor_x, 0.0, 0.78).rotation(0.0, Math.pi, 0.0) { rolling_stool({ name = name + "_stool" }) }
    }
}

// width, height and wall_color are the garage's back wall's; concrete its
// surface. Returns { root, door (stall_door), panel (push_button_panel: front
// lights, back lights, trench) }.
export fn garage_control_room(name: str, width: f32, height: f32, wall_color: any, concrete: any) -> any {
    let paint = ground_surface("road", "middle")
    let trim = anime_surface()
    let glass = cartoon_glass(0.22, 1.0)
    let c = CONTROL
    let middle_z = (c.z0 + c.z1) / 2.0
    let door_width = DOOR.x1 - DOOR.x0 - 0.02
    let door_height = DOOR.height - 0.03
    let door = stall_door({
        name = name + "_door", width = door_width, height = door_height, bottom = 0.015, open_degrees = 95.0
        leaf = door_leaf(door_width, door_height, glass, trim)
    })
    let warm_off = [0.34, 0.31, 0.20]
    let warm_lit = [1.0, 0.94, 0.66]
    let panel = push_button_panel(name + "_switches", [
        { label = ["FRONT", "LIGHTS"], off = warm_off, lit = warm_lit },
        { label = ["BACK", "LIGHTS"], off = warm_off, lit = warm_lit },
        { label = ["TRENCH"], off = [0.36, 0.05, 0.05], lit = [1.0, 0.14, 0.10] },
    ])
    let light_xs = [-2.0, 2.6]
    let light = cluster_light(name + "_light", [(light_xs[0] + light_xs[1]) / 2.0, c.height, middle_z], 1.6, 8.0)
    let root = T {
        name = name
        front_wall(name + "_front_wall", width, height, wall_color, concrete, paint)
        for i in range(len(WINDOW.xs)) { window(name + "_window_" + i, WINDOW.xs[i], glass, trim) }
        // Hinged at the left seen from the garage, so its knob is at the right.
        T.position(DOOR.x1 - 0.01, 0.0, c.z0 - WALL / 2.0).rotation(0.0, Math.pi, 0.0) { door.root }

        span(c.x0 - WALL, c.x1 + WALL, -0.3, 0.0, c.z0, c.z1 + WALL, PAINT_FLOOR, paint)
        span(c.x0 - WALL, c.x1 + WALL, c.height, c.height + WALL, c.z0, c.z1 + WALL, PAINT, paint)
        span(c.x0 - WALL, c.x0, 0.0, c.height, c.z0, c.z1 + WALL, PAINT, paint)
        // The +X wall, round the vent's mouth.
        span(c.x1, c.x1 + WALL, 0.0, c.height, c.z0, VENT.mouth_z, PAINT, paint)
        span(c.x1, c.x1 + WALL, 0.0, c.height, VENT.z1, c.z1 + WALL, PAINT, paint)
        span(c.x1, c.x1 + WALL, 0.0, VENT.y0, VENT.mouth_z, VENT.z1, PAINT, paint)
        span(c.x1, c.x1 + WALL, VENT.y1, c.height, VENT.mouth_z, VENT.z1, PAINT, paint)
        span(c.x0, c.x1, 0.0, c.height, c.z1, c.z1 + WALL, PAINT, paint)

        for i in range(len(DESK.xs)) {
            // The last desk's monitor makes room for the buttons.
            let monitor_x = 0.0
            if i == len(DESK.xs) - 1 { monitor_x = -0.35 }
            desk(name + "_desk_" + i, DESK.xs[i], monitor_x, trim)
        }
        T.position(c.panel[0], c.panel[1], c.panel[2]) { panel.root }
        for x in light_xs {
            T.position(x, c.height, middle_z).rotation(0.0, Math.pi / 2.0, 0.0) {
                fluorescent_light({ name = name + "_light_" + x, length = 1.5, light = false })
            }
        }
        light
    }
    return { root = root, door = door, panel = panel }
}
