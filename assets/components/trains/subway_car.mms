import { train_glass_material } from "../materials/train_glass_material.mms"
import { emissive_surface } from "../materials/emissive_surface.mms"
import { seat_bank_parts, simple_seat_bank } from "../ttc/seat.mms"
import { subway_seat_pair } from "./subway_seat_places.mms"
import { car_floor } from "../ttc/car_floor.mms"
import { brushed_metal, chrome, velvet, VELVET_RED } from "../ttc/ttc_materials.mms"
import { ttc_door } from "../ttc/door.mms"
import { subway_train_handles } from "./subway_train_handle.mms"
import { rocket_car_lights } from "../ttc/rocket_car_lights.mms"
import { sliding_panel } from "./sliding_panel.mms"

// A plain subway car you can walk around inside while it moves. Local +Z
// runs along the car; the origin is on the rail tops under its middle.
//
// 15 m long and 3 m wide, the floor 1.08 m above the rails (level with the
// stations' platforms) and 2.32 m of headroom under the ceiling. On each side two open doorways (1.4 m wide,
// 2.1 m tall) stand either side of the middle; each doorway has a bank of
// two TTC seats (ttc/seat.mms) on either side of it along the wall and two
// windows on either side
// above, and a chrome pole at each inner corner. Red grips hang from one
// centre rail, and two lit strips run along the ceiling with one
// point light in the middle. The ends have a window each.
//
// Riding: stepping into the car (feet above its floor) puts you on its
// carry deck, which moves you with it and holds you inside its walls (a
// CollisionContext: floor, walls, end walls and benches); walking out of a
// doorway and away leaves it.
//
// The walls and roof take carving damage and heavily cut chunks disappear.
// Window panes break away. Their colliders stay in the carry deck.
//
// Level of detail: from FAR_BOXES metres the car draws as a few boxes (body,
// window band, running gear) and from GONE nothing; its light goes with the
// detail. Before that the poles and handles draw with fewer sides
// (SIMPLE_HANDLES), then they and the seats turn into boxes
// (BOX_FITTINGS).
// Only drawing switches: the deck, walls and zones keep colliding.
// The shell is brushed metal (ttc_materials.mms) and the floor the TTC
// car floor (ttc/car_floor.mms: grippy grey with a velvet line).
// options (all optional): name, body, trim ([r, g, b]; the body is
// beige-white, the trim grey), light (false leaves out the car's light or
// lights), rocket_lights (true: the Toronto Rocket's two ceiling banks,
// ttc/rocket_car_lights.mms, instead of the strips and point light).
// front_opens (true: the closed +Z end's window slides down into the wall
// below it, dragged by hand, and right of it (+X) so does the panel of a gun
// port, sliding_panel.mms).
// Returns { root, length, width, floor_top, roof_top, set_doors, contacts
// (its bogie centres along local Z, where it meets a track), deck (the carry
// deck's CollisionContext, for solid fittings), hold (the zone that takes
// things let go inside), front (with front_opens:
// { window, port } (sliding_panel's results), port_x (the port's middle) and
// on_open(callback(index, open, done)): 0 the window, 1 the port; else null) }.
let LENGTH = 15.0
let WIDTH = 3.0
let WALL = 0.08
let FLOOR_TOP = 1.08
let CEILING = 3.40
export let SUBWAY_CAR_ROOF_TOP: f32 = 3.55
let SKIRT = 0.35
let DOOR_Z = 3.75
let DOOR_WIDTH = 1.4
let DOOR_TOP = 3.05
let WINDOW_BOTTOM = 1.75
let WINDOW_TOP = 2.8
let WINDOW_WIDTH = 1.0
// Boarding (see the carry deck) starts BOARD_BELOW under the floor's top
// (a little slack for a rider's root sitting under their feet) and BOARD_OUT
// past the car's sides: across the 10 cm gap to a platform's edge and 5 cm
// over it, so a rider stepping in is carried before their foot is over the
// gap, never after falling into it.
let BOARD_BELOW = 0.2
let BOARD_OUT = 0.15
// How far past the car a ray can start and still reach its poles and
// handles (the car's RaycastContext).
let REACH = 0.8
// How far above the roof a rider boards it, and how high they can jump off
// it and still ride.
let ROOF_BOARD = 1.0
let ROOF_STAY = 2.2
// The front's gun port: between the window and the side wall, under the
// lamps. The window drops its own height, the port too: both hide in the
// wall, thicker than they are.
let PORT_X = [0.54, 1.22]
let PORT_Y = [2.10, 3.00]
let PORT_THICK = 0.03
let PANEL_GRIP_OUT = -0.065
// Window centres along one side (the same on both). Each open door leaf
// slides a doorway half (0.7 m) into the wall beside it; the windows
// either side of a doorway stop 5 cm short of that pocket, so a leaf never
// shows through (or cuts) a pane.
let WINDOWS = [-6.8, -5.7, -1.8, -0.65, 0.65, 1.8, 5.7, 6.8]
// The bogies' centres along the car, either side of the middle: where it
// meets its track (returned as `contacts`, for a PathConstraint).
let BOGIE_CENTRE = 5.0
let FAR_BOXES = 38.0
let GONE = 100.0
// Both measured to this car's middle: from a car and a half away the poles
// and handles draw with fewer sides, and from two as a few boxes each, like
// the seat banks.
let SIMPLE_HANDLES = LENGTH * 1.5
let BOX_FITTINGS = LENGTH * 2.0
// The ceiling's two top edges are bevelled, CEILING_BEVEL across and
// CEILING_BEVEL_RISE up (a 1:2 slope), from the walls' tops to the ceiling.
let CEILING_BEVEL = 0.40
let CEILING_BEVEL_RISE = 0.20
// Outside, the roof's two long edges slope down to its sides: ROOF_BEVEL_DROP
// down over ROOF_BEVEL across (1:1.75), ending at ROOF_EDGE, where the walls
// stop. The slope clears the ceiling bevels' slabs.
let ROOF_HALF = WIDTH / 2.0 + 0.03
let ROOF_BEVEL_DROP = 0.25
let ROOF_BEVEL = ROOF_BEVEL_DROP * 1.75
let ROOF_BEVEL_THICK = 0.14
let ROOF_EDGE = SUBWAY_CAR_ROOF_TOP - ROOF_BEVEL_DROP
// How far out an end wall can reach at full ceiling height and stay under
// the slope (its corners above ROOF_EDGE are the slope's slab).
let END_WALL_SHOULDER = 1.34
// Seat banks stand this far in from the side walls (their backs' tops clear
// the windows).
let SEAT_INSET = 0.10
// An open gangway end (Toronto Rocket cars walk through end to end): an
// opening GANGWAY_WIDTH wide up to GANGWAY_TOP in the end wall, and a half
// bellows and floor plate reaching GANGWAY_REACH past the end, so two cars'
// halves overlap across their gap (0.6 m on Line 1). Riding, the carry hands
// a rider over in the gap: the stay box reaches 0.3 m past an end, and a
// gangway end's board box GANGWAY_BOARD past it, so the next car takes a
// rider where the last one let go.
let GANGWAY_WIDTH = 1.4
// 2.17 m over the floor: a 15 cm lintel under the ceiling.
let GANGWAY_TOP = CEILING - 0.15
let GANGWAY_REACH = 0.36
let GANGWAY_BOARD = 0.4
let BELLOWS_COLOR = [0.13, 0.13, 0.14]
let PLATE_COLOR = [0.30, 0.31, 0.33]

fn part(position: vec3, size: vec3, color: vec3, material: any) -> any {
    return T.position(position[0], position[1], position[2]).scale(size[0], size[1], size[2]) {
        R.cube() { material C.rgba(color[0], color[1], color[2], 1.0) }
    }
}
// One of the ceiling's bevels (side 1 the +X wall's): a slab whose inner face
// is the plane from the ceiling CEILING_BEVEL in from the wall down to the
// wall CEILING_BEVEL_RISE under the ceiling, reaching back into the corner.
fn ceiling_bevel(side: f32, color: vec3, material: any) -> any {
    let inner = WIDTH / 2.0 - WALL
    let span = Math.sqrt(CEILING_BEVEL * CEILING_BEVEL + CEILING_BEVEL_RISE * CEILING_BEVEL_RISE)
    let thick = 0.06
    // Into the corner along the plane's normal.
    let out = [side * CEILING_BEVEL_RISE / span, CEILING_BEVEL / span]
    let mid = [side * (inner - CEILING_BEVEL / 2.0), CEILING - CEILING_BEVEL_RISE / 2.0]
    return T.position(mid[0] + out[0] * thick / 2.0, mid[1] + out[1] * thick / 2.0, 0.0)
        .rotation(0.0, 0.0, -side * Math.atan2(CEILING_BEVEL_RISE, CEILING_BEVEL))
        .scale(span + 0.02, thick, LENGTH - 2.0 * WALL) {
        R.cube() { material C.rgba(color[0], color[1], color[2], 1.0) }
    }
}

// Keep the renderable and collider under one fixture so the same impact
// retires both. Opaque pieces remain in the shell batch after damage.
fn breakable(position: vec3, size: vec3, color: vec3, material: any) -> any {
    return T.position(position[0], position[1], position[2]).scale(size[0], size[1], size[2]) {
        Destroyable.threshold(6.0).chunk_size(0.65).remove_below(0.25)
        R.cube() { material C.rgba(color[0], color[1], color[2], 1.0) }
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} Raycastable.enabled() }
    }
}

// One section of the roof's sloped edges (side 1 the +X one), centred at z: a
// slab whose top is the plane from the flat roof's edge down to ROOF_EDGE.
// solid: breakable like the flat roof; otherwise only drawn.
fn roof_bevel(side: f32, z: f32, length: f32, color: vec3, material: any, solid: bool) -> any {
    let span = Math.sqrt(ROOF_BEVEL * ROOF_BEVEL + ROOF_BEVEL_DROP * ROOF_BEVEL_DROP)
    // Into the car along the plane's normal.
    let inward = [-side * ROOF_BEVEL_DROP / span, -ROOF_BEVEL / span]
    let x = side * (ROOF_HALF - ROOF_BEVEL / 2.0) + inward[0] * ROOF_BEVEL_THICK / 2.0
    let y = SUBWAY_CAR_ROOF_TOP - ROOF_BEVEL_DROP / 2.0 + inward[1] * ROOF_BEVEL_THICK / 2.0
    let tilt = -side * Math.atan2(ROOF_BEVEL_DROP, ROOF_BEVEL)
    if solid {
        return T.position(x, y, z).rotation(0.0, 0.0, tilt).scale(span, ROOF_BEVEL_THICK, length) {
            Destroyable.threshold(6.0).chunk_size(0.65).remove_below(0.25)
            R.cube() { material C.rgba(color[0], color[1], color[2], 1.0) }
            Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} Raycastable.enabled() }
        }
    }
    return T.position(x, y, z).rotation(0.0, 0.0, tilt).scale(span, ROOF_BEVEL_THICK, length) {
        R.cube() { material C.rgba(color[0], color[1], color[2], 1.0) }
    }
}

fn window_pane(position: vec3, size: vec3, material: any) -> any {
    return T.position(position[0], position[1], position[2]).scale(size[0], size[1], size[2]) {
        Destroyable.breakaway().threshold(3.0)
        R.cube() {
            material
            Opacity.opacity(0.21)
        }
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} Raycastable.enabled() }
    }
}

fn deck_box(position: vec3, size: vec3) -> any {
    return T.position(position[0], position[1], position[2]).scale(size[0], size[1], size[2]) {
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
    }
}

// The solid stretches of one side wall along Z, between the doorways.
fn wall_spans() -> any {
    let half = LENGTH / 2.0
    let door = DOOR_WIDTH / 2.0
    return [[-half, -DOOR_Z - door], [-DOOR_Z + door, DOOR_Z - door], [DOOR_Z + door, half]]
}

// The wall between windows (and between a window and a doorway or end) at
// window height, as [start, end] along Z.
fn window_pillars() -> any {
    let pillars = []
    for span in wall_spans() {
        let edge = span[0]
        for center in WINDOWS {
            if center > span[0] && center < span[1] {
                let start = center - WINDOW_WIDTH / 2.0
                if start > edge + 0.001 { pillars.push([edge, start]) }
                edge = center + WINDOW_WIDTH / 2.0
            }
        }
        if span[1] > edge + 0.001 { pillars.push([edge, span[1]]) }
    }
    return pillars
}

// One gangway end's half bellows and plate, drawn and solid (put in the deck
// context): end -1 the -Z end, 1 the +Z. The +Z end's half is a little
// larger and its plate a little lower, so two cars' halves overlap cleanly.
fn gangway_half(end: f32, half: f32, color: vec3, material: any) -> any {
    let grow = 0.0
    if end > 0.0 { grow = 0.03 }
    let z = end * (half + GANGWAY_REACH / 2.0)
    let inner = GANGWAY_WIDTH / 2.0 + 0.04 + grow
    let top = GANGWAY_TOP + 0.06 + grow
    let pieces = []
    for side in [-1.0, 1.0] {
        pieces.push([[side * (inner + 0.03), (FLOOR_TOP + top) / 2.0, z], [0.06, top - FLOOR_TOP, GANGWAY_REACH], BELLOWS_COLOR])
    }
    pieces.push([[0.0, top + 0.03, z], [2.0 * inner + 0.12, 0.06, GANGWAY_REACH], BELLOWS_COLOR])
    pieces.push([[0.0, FLOOR_TOP - 0.015 - grow / 10.0, z], [GANGWAY_WIDTH, 0.03, GANGWAY_REACH], PLATE_COLOR])
    return CombineMesh.keep_transforms() {
        Raycastable.disabled()
        material
        for piece in pieces {
            let p = piece[0]
            let size = piece[1]
            let c = piece[2]
            T.position(p[0], p[1], p[2]).scale(size[0], size[1], size[2]) {
                R.cube() { material C.rgba(c[0], c[1], c[2], 1.0) }
                Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
            }
        }
    }
}

type SubwayCarOptions = { name?: str, body?: vec3, trim?: vec3, light?: bool, doors?: bool, rocket_lights?: bool, gangway_minus?: bool, gangway_plus?: bool, front_opens?: bool }

export fn subway_car(options: SubwayCarOptions) -> any {
    let name = "subway_car"
    // A named car is known by that name to the other player's machine too, so
    // whoever rides it is shown in place on it. The name must be unique.
    let shared_id = ""
    let body = [0.90, 0.88, 0.82]
    let trim = [0.55, 0.57, 0.60]
    let with_light = true
    let with_doors = false
    let rocket = false
    // Which ends are open gangways (-Z, +Z); closed ends keep the wall and
    // its window.
    let gangway = { minus = false plus = false }
    if options {
        if options["name"] != null {
            name = options.name
            shared_id = options.name
        }
        if options["body"] != null { body = options.body }
        if options["trim"] != null { trim = options.trim }
        if options["light"] == false { with_light = false }
        if options["doors"] == true { with_doors = true }
        if options["rocket_lights"] == true { rocket = true }
        if options["gangway_minus"] == true { gangway.minus = true }
        if options["gangway_plus"] == true { gangway.plus = true }
    }
    let front_opens = options && options["front_opens"] == true && !gangway.plus
    fn open_end(end: f32) -> bool {
        if end < 0.0 { return gangway.minus }
        return gangway.plus
    }
    let brushed = brushed_metal()
    let material = brushed.material
    let glow = emissive_surface()
    let half = LENGTH / 2.0
    let side_x = WIDTH / 2.0 - WALL / 2.0
    let end_z = half - WALL / 2.0
    let spans = wall_spans()
    let pillars = window_pillars()

    let shell = CombineMesh.keep_transforms() {
        name = name + "_shell"
        Raycastable.disabled()
        material
        Texture.with_uri(brushed.uri)
        TextureFiltering.linear()
        // Running gear and roof (the floor's surface is car_floor's).
        part([0.0, 0.5, 0.0], [WIDTH - 0.5, 0.6, LENGTH - 1.4], [0.22, 0.23, 0.25], material)
        for z in [-5.3, 5.3] {
            part([0.0, 0.22, z], [WIDTH - 0.8, 0.44, 2.6], [0.17, 0.18, 0.20], material)
        }
        let roof_length = (LENGTH + 0.04) / 6.0
        for i in range(6) {
            breakable([0.0, (CEILING + SUBWAY_CAR_ROOF_TOP) / 2.0, (i - 2.5) * roof_length],
                [2.0 * (ROOF_HALF - ROOF_BEVEL), SUBWAY_CAR_ROOF_TOP - CEILING, roof_length], trim, material)
            for side in [-1.0, 1.0] {
                roof_bevel(side, (i - 2.5) * roof_length, roof_length, trim, material, true)
            }
        }
        for side in [-1.0, 1.0] { ceiling_bevel(side, trim, material) }
        for side in [-1.0, 1.0] {
            let x = side * side_x
            for span in spans {
                let count = Math.ceil((span[1] - span[0]) / 2.0)
                let length = (span[1] - span[0]) / count
                for i in range(count) {
                    let mid = span[0] + (i + 0.5) * length
                    let stripe_bottom = WINDOW_BOTTOM - 0.18
                    let stripe_top = WINDOW_BOTTOM - 0.06
                    breakable([x, (SKIRT + stripe_bottom) / 2.0, mid], [WALL, stripe_bottom - SKIRT, length], body, material)
                    breakable([x, (stripe_bottom + stripe_top) / 2.0, mid], [WALL, stripe_top - stripe_bottom, length], trim, material)
                    breakable([x, (stripe_top + WINDOW_BOTTOM) / 2.0, mid], [WALL, WINDOW_BOTTOM - stripe_top, length], body, material)
                    breakable([x, (WINDOW_TOP + ROOF_EDGE) / 2.0, mid], [WALL, ROOF_EDGE - WINDOW_TOP, length], body, material)
                }
            }
            // Pillars between the windows.
            for pillar in pillars {
                breakable([x, (WINDOW_BOTTOM + WINDOW_TOP) / 2.0, (pillar[0] + pillar[1]) / 2.0],
                    [WALL, WINDOW_TOP - WINDOW_BOTTOM, pillar[1] - pillar[0]], body, material)
            }
            // Each doorway: the skirt under its sill and the lintel over it.
            for door_z in [-DOOR_Z, DOOR_Z] {
                breakable([x, (SKIRT + FLOOR_TOP) / 2.0, door_z], [WALL, FLOOR_TOP - SKIRT, DOOR_WIDTH], trim, material)
                breakable([x, (DOOR_TOP + ROOF_EDGE) / 2.0, door_z], [WALL, ROOF_EDGE - DOOR_TOP, DOOR_WIDTH], body, material)
            }
        }
        // End walls, each round a central window, or (a gangway end) round
        // the gangway's opening.
        for end in [-1.0, 1.0] {
            let z = end * end_z
            if open_end(end) {
                for s in [-1.0, 1.0] {
                    breakable([s * (WIDTH / 2.0 + GANGWAY_WIDTH / 2.0) / 2.0, (SKIRT + ROOF_EDGE) / 2.0, z],
                        [WIDTH / 2.0 - GANGWAY_WIDTH / 2.0, ROOF_EDGE - SKIRT, WALL], body, material)
                    breakable([s * (END_WALL_SHOULDER + GANGWAY_WIDTH / 2.0) / 2.0, (ROOF_EDGE + CEILING) / 2.0, z],
                        [END_WALL_SHOULDER - GANGWAY_WIDTH / 2.0, CEILING - ROOF_EDGE, WALL], body, material)
                }
                breakable([0.0, (SKIRT + FLOOR_TOP) / 2.0, z], [GANGWAY_WIDTH, FLOOR_TOP - SKIRT, WALL], trim, material)
                breakable([0.0, (GANGWAY_TOP + CEILING) / 2.0, z], [GANGWAY_WIDTH, CEILING - GANGWAY_TOP, WALL], body, material)
            }
            if !open_end(end) {
                for s in [-1.0, 1.0] {
                    if front_opens && end > 0.0 && s > 0.0 {
                        // Round the gun port: a strip either side of it, and
                        // the wall under and over it.
                        for strip in [[WINDOW_WIDTH / 2.0, PORT_X[0]], [PORT_X[1], WIDTH / 2.0]] {
                            breakable([(strip[0] + strip[1]) / 2.0, (SKIRT + ROOF_EDGE) / 2.0, z],
                                [strip[1] - strip[0], ROOF_EDGE - SKIRT, WALL], body, material)
                        }
                        for level in [[SKIRT, PORT_Y[0]], [PORT_Y[1], ROOF_EDGE]] {
                            breakable([(PORT_X[0] + PORT_X[1]) / 2.0, (level[0] + level[1]) / 2.0, z],
                                [PORT_X[1] - PORT_X[0], level[1] - level[0], WALL], body, material)
                        }
                    } else {
                        breakable([s * (WIDTH / 2.0 + WINDOW_WIDTH / 2.0) / 2.0, (SKIRT + ROOF_EDGE) / 2.0, z],
                            [WIDTH / 2.0 - WINDOW_WIDTH / 2.0, ROOF_EDGE - SKIRT, WALL], body, material)
                    }
                    breakable([s * (END_WALL_SHOULDER + WINDOW_WIDTH / 2.0) / 2.0, (ROOF_EDGE + CEILING) / 2.0, z],
                        [END_WALL_SHOULDER - WINDOW_WIDTH / 2.0, CEILING - ROOF_EDGE, WALL], body, material)
                }
                breakable([0.0, (SKIRT + WINDOW_BOTTOM) / 2.0, z], [WINDOW_WIDTH, WINDOW_BOTTOM - SKIRT, WALL], body, material)
                breakable([0.0, (WINDOW_TOP + CEILING) / 2.0, z], [WINDOW_WIDTH, CEILING - WINDOW_TOP, WALL], body, material)
            }
        }
    }

    // Warm toon glass with view-dependent reflections in the windows.
    let glass_material = train_glass_material()
    let glass = T {
        name = name + "_glass"
        for side in [-1.0, 1.0] {
            for center in WINDOWS {
                window_pane([side * side_x, (WINDOW_BOTTOM + WINDOW_TOP) / 2.0, center],
                    [0.01, WINDOW_TOP - WINDOW_BOTTOM, WINDOW_WIDTH], glass_material)
            }
        }
        for end in [-1.0, 1.0] {
            if !open_end(end) && !(front_opens && end > 0.0) {
                window_pane([0.0, (WINDOW_BOTTOM + WINDOW_TOP) / 2.0, end * end_z],
                    [WINDOW_WIDTH, WINDOW_TOP - WINDOW_BOTTOM, 0.01], glass_material)
            }
        }
    }

    // Seat banks: one either side of each doorway, along each wall, facing in.
    let bench_spots = []
    for door_z in [-DOOR_Z, DOOR_Z] {
        for away in [-1.0, 1.0] {
            bench_spots.push(door_z + away * (DOOR_WIDTH / 2.0 + 0.1 + 0.6))
        }
    }
    let fittings = T { name = name + "_fittings" }
    let floor_surface = car_floor({ name = name + "_floor" length = LENGTH - 2.0 * WALL width = WIDTH - 2.0 * WALL })
    let floor_spot = T.position(0.0, FLOOR_TOP, 0.0) { floor_surface.root }
    fittings.attach(floor_spot)
    let deck_parts = []
    let near_velvet = []
    let near_chrome = []
    let near_frame = []
    let far_velvet = []
    let seat_places = []
    let far_chrome = []
    for side in [-1.0, 1.0] {
        for z in bench_spots {
            let bench = seat_bank_parts(2, VELVET_RED)
            // The bank's sitters face local +Z: turn that toward the aisle.
            let seat_x = side * (WIDTH / 2.0 - WALL - SEAT_INSET - bench.depth / 2.0)
            let turn = -side * Math.pi / 2.0
            let velvet_near = T.position(seat_x, FLOOR_TOP, z).rotation(0.0, turn, 0.0) { bench.velvet }
            let chrome_near = T.position(seat_x, FLOOR_TOP, z).rotation(0.0, turn, 0.0) { bench.chrome }
            let frame_near = T.position(seat_x, FLOOR_TOP, z).rotation(0.0, turn, 0.0) { bench.frame }
            let pair = subway_seat_pair(name + "_seat_" + len(seat_places))
            let places = T.position(seat_x, FLOOR_TOP, z).rotation(0.0, turn, 0.0) { pair }
            seat_places.push(places)
            near_velvet.push(velvet_near)
            near_chrome.push(chrome_near)
            near_frame.push(frame_near)
            let simple = simple_seat_bank(2)
            let velvet_place = T.position(seat_x, FLOOR_TOP, z).rotation(0.0, turn, 0.0) { simple.velvet }
            let chrome_place = T.position(seat_x, FLOOR_TOP, z).rotation(0.0, turn, 0.0) { simple.chrome }
            far_velvet.push(velvet_place)
            far_chrome.push(chrome_place)
            deck_parts.push(deck_box([side * (WIDTH / 2.0 - WALL - SEAT_INSET - bench.depth / 2.0), FLOOR_TOP + bench.seat_height / 2.0, z],
                [bench.depth, bench.seat_height, bench.width]))
        }
    }
    // All the car's banks are one mesh of each surface; from afar one red
    // mesh and one silver one, of plain boxes.
    let silver = chrome()
    let seats = T {
        name = name + "_seats"
        CombineMesh {
            name = name + "_seats_velvet"
            velvet()
            for bank in near_velvet { bank }
        }
        CombineMesh {
            name = name + "_seats_chrome"
            silver.material
            Texture.with_uri(silver.uri)
            TextureFiltering.linear()
            for bank in near_chrome { bank }
        }
        CombineMesh {
            name = name + "_seats_frame"
            // The car's shared anime material, untextured here.
            brushed_metal().material
            for bank in near_frame { bank }
        }
    }
    let far_seats = T {
        name = name + "_far_seats"
        Raycastable.disabled()
        CombineMesh {
            name = name + "_far_seats_velvet"
            velvet()
            for bank in far_velvet { bank }
        }
        CombineMesh {
            name = name + "_far_seats_chrome"
            silver.material
            Texture.with_uri(silver.uri)
            TextureFiltering.linear()
            for bank in far_chrome { bank }
        }
    }
    let seat_lod = T {
        LOD {
            seats
            LOD.level(BOX_FITTINGS) { far_seats }
        }
    }
    fittings.attach(seat_lod)
    let handles = subway_train_handles(name + "_handles", WIDTH, LENGTH, CEILING - FLOOR_TOP, DOOR_Z, DOOR_WIDTH, SIMPLE_HANDLES, BOX_FITTINGS)
    // The poles and handles are reached for, not shot at from afar: they're
    // ray targets only in the car's RaycastContext, searched by rays that
    // start within REACH of the car (from the platform through a doorway,
    // or inside), so the moving car never refits them in the world's
    // raycast index.
    let reach_low = FLOOR_TOP - 1.0
    let reach_high = CEILING + 0.5
    let reach_frame = T.position(0.0, (reach_low + reach_high) / 2.0, 0.0) { name = name + "_reach_frame" }
    let reach = Zone.cube([WIDTH / 2.0 + REACH, (reach_high - reach_low) / 2.0, LENGTH / 2.0 + REACH]).at(reach_frame) {
        name = name + "_reach_zone"
    }
    let handle_spot = T.position(0.0, FLOOR_TOP, 0.0) {
        RaycastContext.reach_zone(reach) { handles }
    }
    fittings.attach(handle_spot)
    // Every seat can be sat on (subway_seat_places.mms).
    let seat_spots = T {
        name = name + "_seat_places"
        RaycastContext.reach_zone(reach) {
            for places in seat_places { places }
        }
    }
    fittings.attach(seat_spots)
    // Two lit strips along the ceiling, and the car's light; or (rocket
    // lights) the Toronto Rocket's two fluorescent banks, a tube light each.
    let lights = T {
        name = name + "_lights"
        Raycastable.disabled()
    }
    if rocket {
        let banks = T.position(0.0, CEILING, 0.0) {
            rocket_car_lights({ name = name + "_banks" length = LENGTH - 1.0 light = with_light })
        }
        lights.attach(banks)
    } else {
        for side in [-1.0, 1.0] {
            let strip = T.position(side * 0.25, CEILING - 0.015, 0.0).scale(0.14, 0.03, LENGTH - 1.0) {
                R.cube() { glow C.rgba(1.0, 0.98, 0.92, 1.0) }
            }
            lights.attach(strip)
        }
    }
    if with_light && !rocket {
        let lamp = T.position(0.0, CEILING - 0.4, 0.0) {
            PL.color(1.0, 0.97, 0.90).intensity(1.8).distance(9.0) { name = name + "_light" }
        }
        lights.attach(lamp)
    }

    // The carry deck. The car's floor and walls exist only in its
    // CollisionContext, which a rider stands on once carried, so boarding has
    // to start before their feet can drop: the board box reaches from a
    // little under the floor's top (BOARD_BELOW) to the ceiling, and BOARD_OUT past
    // the sides over the platform's edge (a rider standing on the platform
    // stays outside it). A rider who boards sunk into the floor anyway is
    // lifted onto it. Leaving the stay box (the car plus a little past its
    // doorways and under its floor) puts you off.
    // step_barrier: while the train moves, what's in here follows once a frame,
    // not on every physics step.
    // structure: what never leaves the car or moves in it is a ray target in
    // the car's own coordinates, so the moving car refits none of it in the
    // world's raycast index. Rays from anywhere search it (no reach zone).
    // Cabinets, guns and the front's sliding panels go in the deck directly,
    // outside it: a part taken out of a RaycastContext stays in its index.
    let structure = RaycastContext {
        name = name + "_structure"
        deck_box([0.0, FLOOR_TOP - 0.1, 0.0], [WIDTH, 0.2, LENGTH])
        shell
        glass
        for piece in deck_parts { piece }
    }
    let deck = CollisionContext.step_barrier(true) {
        name = name + "_deck_context"
        structure
    }
    for end in [-1.0, 1.0] {
        if open_end(end) { structure.attach(gangway_half(end, half, trim, material)) }
    }
    // The front's window and gun port, in the deck like the panes: solid to
    // riders and to shots, shut or open.
    let front = null
    if front_opens {
        let opened = { callback = null }
        fn moved(index: f32) -> any {
            return fn(open: f32, done: bool) { if opened.callback { opened.callback(index, open, done) } }
        }
        let pane_height = WINDOW_TOP - WINDOW_BOTTOM
        let pane = window_pane([0.0, 0.0, 0.0], [WINDOW_WIDTH, pane_height, 0.01], glass_material)
        let window = sliding_panel({ name = name + "_front_window" at = [0.0, (WINDOW_BOTTOM + WINDOW_TOP) / 2.0, end_z]
            drop = pane_height contents = pane grip = [0.0, pane_height / 2.0 - 0.05, PANEL_GRIP_OUT] grip_width = 0.4 on_open = moved(0) })
        let port_height = PORT_Y[1] - PORT_Y[0]
        let plate = T.scale(PORT_X[1] - PORT_X[0], port_height, PORT_THICK) {
            R.cube() { material C.rgba(trim[0], trim[1], trim[2], 1.0) }
            Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} Raycastable.enabled() }
        }
        // Its grip off to the side, clear of a gun's muzzle in the middle.
        let port_x = (PORT_X[0] + PORT_X[1]) / 2.0
        let port = sliding_panel({ name = name + "_gun_port" at = [port_x, (PORT_Y[0] + PORT_Y[1]) / 2.0, end_z]
            drop = port_height contents = plate grip = [-0.24, port_height / 2.0 - 0.06, PANEL_GRIP_OUT] grip_width = 0.14 on_open = moved(1) })
        deck.attach(window.root)
        deck.attach(port.root)
        front = { window = window port = port port_x = port_x on_open = fn(callback: any) { opened.callback = callback } }
    }
    // A gangway end's board box reaches into the gap (see GANGWAY_BOARD).
    let board_minus = half - WALL
    let board_plus = half - WALL
    if gangway.minus { board_minus = half + GANGWAY_BOARD }
    if gangway.plus { board_plus = half + GANGWAY_BOARD }
    let deck_low = FLOOR_TOP - BOARD_BELOW
    let board_frame = T.position(0.0, (deck_low + CEILING) / 2.0, (board_plus - board_minus) / 2.0) { name = name + "_board_frame" }
    let board = Zone.cube([WIDTH / 2.0 + BOARD_OUT, (CEILING - deck_low) / 2.0, (board_plus + board_minus) / 2.0]).at(board_frame) {
        name = name + "_board_zone"
    }
    let stay_frame = T.position(0.0, (deck_low + CEILING) / 2.0, 0.0) { name = name + "_stay_frame" }
    let stay = Zone.cube([WIDTH / 2.0 + 0.45, (CEILING - deck_low) / 2.0 + 0.4, half + 0.3]).at(stay_frame) {
        name = name + "_stay_zone"
    }
    // An enclosed car carries its air: riders' hair moves only with their own
    // motion, not the car's. (The roof's carry below keeps the wind.)
    let carry = Mountable.carry().entry_zone(stay).auto_mount_zone(board).context(deck).air(1.0).shared(shared_id) {
        name = name + "_carry"
    }
    // Loose things set down inside the car ride with it: a grab let go over
    // the car's inside drops into this zone, which takes the thing as its
    // child where it was let go (its world pose kept): the dock, editor
    // panels, a gun. Picked up again and let go outside, it's left in the
    // world (a grab releases a drop zone's child to the world). A drop
    // nearer another drop zone (the dock's slot) goes there instead.
    let hold = Zone.cube([WIDTH / 2.0 - WALL, (CEILING - FLOOR_TOP) / 2.0, half]).receive_drops(0) {
        name = name + "_hold_zone"
    }
    let hold_frame = T.position(0.0, (FLOOR_TOP + CEILING) / 2.0, 0.0) {
        name = name + "_hold_frame"
        hold
    }
    on(hold, "ZoneDropped", fn(drop) {
        let pose = drop.target.world_trs()
        hold.attach(drop.target)
        drop.target.world_trs(pose)
    })
    // The roof carries too, on the same deck (the roof slabs are in the
    // shell). Its board box starts just under the sloped edges' low side and
    // reaches ROOF_BOARD above the roof's top, over the roof's footprint, so a rider dropping
    // onto it boards before their feet reach the slab (falling 20 m/s is
    // about 0.2 m a step); its stay box lets them jump on the roof and still
    // ride, and walk a little past its edges and ends before they're off.
    let roof_low = ROOF_EDGE - 0.1
    let roof_high = SUBWAY_CAR_ROOF_TOP + ROOF_BOARD - 0.1
    let roof_board_frame = T.position(0.0, (roof_low + roof_high) / 2.0, 0.0) { name = name + "_roof_board_frame" }
    let roof_board = Zone.cube([ROOF_HALF, (roof_high - roof_low) / 2.0, half - WALL]).at(roof_board_frame) {
        name = name + "_roof_board_zone"
    }
    let roof_stay_low = ROOF_EDGE - 0.2
    let roof_stay_frame = T.position(0.0, (roof_stay_low + SUBWAY_CAR_ROOF_TOP + ROOF_STAY) / 2.0, 0.0) {
        name = name + "_roof_stay_frame"
    }
    let roof_stay_half = [WIDTH / 2.0 + 0.45, (SUBWAY_CAR_ROOF_TOP + ROOF_STAY - roof_stay_low) / 2.0, half + 0.3]
    let roof_stay = Zone.cube(roof_stay_half).at(roof_stay_frame) { name = name + "_roof_stay_zone" }
    let roof_carry = Mountable.carry().entry_zone(roof_stay).auto_mount_zone(roof_board).context(deck) {
        name = name + "_roof_carry"
    }

    // Seen from afar: the body, its window band and the running gear. The
    // band is dark like the glass over the dim inside (with the pillars
    // between), so the far car reads no lighter than the near one.
    let far_body = [body[0] * 0.62, body[1] * 0.65, body[2] * 0.70]
    let far = T {
        name = name + "_far"
        Raycastable.disabled()
        CombineMesh {
            material
            part([0.0, (SKIRT + ROOF_EDGE) / 2.0, 0.0], [WIDTH, ROOF_EDGE - SKIRT, LENGTH], far_body, material)
            part([0.0, (ROOF_EDGE + SUBWAY_CAR_ROOF_TOP) / 2.0, 0.0],
                [2.0 * (ROOF_HALF - ROOF_BEVEL), ROOF_BEVEL_DROP, LENGTH], far_body, material)
            for side in [-1.0, 1.0] { roof_bevel(side, 0.0, LENGTH, far_body, material, false) }
            part([0.0, (WINDOW_BOTTOM + WINDOW_TOP) / 2.0, 0.0], [WIDTH + 0.02, WINDOW_TOP - WINDOW_BOTTOM, LENGTH - 0.6],
                [0.17, 0.17, 0.18], material)
            part([0.0, 0.5, 0.0], [WIDTH - 0.5, 0.6, LENGTH - 1.4], [0.22, 0.23, 0.25], material)
        }
    }
    let detail = T {
        name = name + "_lod"
        LOD.radius(half) {
            fittings
            lights
            deck
            LOD.level(FAR_BOXES) { far }
            LOD.level(GONE) {}
        }
    }

    let root = T {
        name = name
        detail
        reach_frame
        reach
        hold_frame
        board_frame
        board
        stay_frame
        stay
        carry
        roof_board_frame
        roof_board
        roof_stay_frame
        roof_stay
        roof_carry
    }
    // Sliding doors in the doorways (doors = true; TTC door.mms), centred
    // in each side wall's thickness: open, a leaf slides inside the wall
    // (thinner than it), so no face meets the wall's. set_doors(side, t): side 1
    // the +X wall's doors, -1 the -X wall's; t 0 closed to 1 open.
    let door_sides = { plus = [] minus = [] }
    if with_doors {
        for side in [-1.0, 1.0] {
            for door_z in [-DOOR_Z, DOOR_Z] {
                let door = ttc_door({ name = name + "_door_" + side + "_" + door_z width = DOOR_WIDTH height = DOOR_TOP - FLOOR_TOP })
                // The door's X (its sliding axis) along the car's Z.
                let spot = T.position(side * side_x, FLOOR_TOP, door_z).rotation(0.0, -Math.pi / 2.0, 0.0) { door.root }
                fittings.attach(spot)
                // Both contact spaces use the same moving leaf frame. Riders
                // query the carry deck and people boarding query the world.
                for leaf in [[door.left, -1.0], [door.right, 1.0]] {
                    let width = door.width / 2.0
                    let frame = T.position(leaf[1] * width / 2.0, door.height / 2.0, 0.0) {}
                    leaf[0].attach(frame)
                    let half_size = [width / 2.0, door.height / 2.0, 0.02]
                    let world_contact = Zone.cube(half_size).at(frame) { Collidable.static() {} }
                    let rider_contact = Zone.cube(half_size).at(frame) { Collidable.static() {} }
                    root.attach(world_contact)
                    deck.attach(rider_contact)
                }
                if side > 0.0 { door_sides.plus.push(door) } else { door_sides.minus.push(door) }
            }
        }
    }
    fn set_doors(side: f32, t: f32) {
        let doors = door_sides.minus
        if side > 0.0 { doors = door_sides.plus }
        for door in doors { door.set_open(t) }
    }
    return { root = root length = LENGTH width = WIDTH floor_top = FLOOR_TOP roof_top = SUBWAY_CAR_ROOF_TOP set_doors = set_doors
        contacts = [-BOGIE_CENTRE, BOGIE_CENTRE] deck = deck hold = hold front = front }
}
