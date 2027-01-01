import { f32, str, vec3 } from "types"
import { room_box } from "../room_graph.mms"
import { ui_unlit_material } from "../materials/ui_unlit.mms"

// A doorway between a dark inside and a bright outside that are never drawn
// together except around the door itself, with a native RoomGraph of three rooms:
//
//   outside  -  doorway  -  inside
//
// From outside the opening is dark (black, or inside_color), from inside it's white. Within `outside_reach`
// metres in front of it (or `inside_reach` behind) you're in the doorway room:
// both sides load and the dark (or white) clears as you come nearer
// (assets/shaders/doorway-veil.frag, per eye). Once past it the side you left
// stops drawing. Things keep their state and collision while not drawn.
//
// The opening is in a wall facing -Z, its bottom at y 0. Give the graph what
// belongs to each side with inside.attach(node) and outside.attach(node);
// anything that can go through (players, a truck that drives) stays out of both.
// What isn't drawn must be out of sight: the outside needs its own walls
// round the inside, and the inside its own.
//
// options: x (its middle), width, height, z (the wall's outer face), inside_boxes
//   and outside_boxes ([[x0, x1, y0, y1, z0, z1]]: the rest of where a viewer on each
//   side can be), viewer() (the player's position), on_daylight(amount) (1
//   outside, falling to 0 as you go in: fade the sun with it, which has no
//   shadows and would light the inside), inside_color ([r, g, b], what the
//   inside looks like from outside; black).
// Returns { root, graph, inside, outside, doorway, inside_room(label, boxes) }.
//   inside_room makes another Room, for a part of the inside that only draws
//   while the viewer is in its boxes, along with the rest of the inside. Its
//   boxes mustn't overlap inside_boxes.
type BrightDoorwayOptions = {
    name: str
    x: f32, z: f32, width: f32, height: f32
    inside_boxes: any, outside_boxes: any
    viewer: any, on_daylight: any
    outside_reach?: f32    // default 3.0
    inside_reach?: f32     // default 1.8
    inside_color?: any     // default black
}

// All clear this near, and solid this far before the doorway room ends.
export let VEIL_CLEAR: f32 = 0.5
export let VEIL_MARGIN: f32 = 0.25
export let INSIDE_REACH: f32 = 1.8

let BLACK = [0.0, 0.0, 0.0]
let WHITE = [1.0, 1.0, 1.0]

export fn bright_doorway(options: BrightDoorwayOptions) -> any {
    let name = options.name
    let out = 3.0
    if options["outside_reach"] != null { out = options.outside_reach }
    let into = INSIDE_REACH
    if options["inside_reach"] != null { into = options.inside_reach }
    let dim = BLACK
    if options["inside_color"] != null { dim = options.inside_color }
    let x0 = options.x - options.width / 2.0
    let x1 = options.x + options.width / 2.0
    let z = options.z
    let middle = options.height / 2.0

    let root = T { name = name }
    fn zones(label: str, boxes: any) -> any {
        let list = []
        for i in range(len(boxes)) {
            let b = boxes[i]
            let one = room_box(name + "_" + label + "_zone_" + i, b[0], b[1], b[2], b[3], b[4], b[5])
            let spot = one.spot
            root.attach(spot)
            list.push(one.zone)
        }
        return list
    }
    let inside_zones = zones("inside", options.inside_boxes)
    let outside_zones = zones("outside", options.outside_boxes)
    let doorway_zones = zones("doorway", [
        [x0 - out, x1 + out, -1.0, options.height + out, z - out, z],
        [x0 - into, x1 + into, -1.0, options.height + into, z, z + into],
    ])

    // Far off, plain opaque quads that hide whatever is behind them, each seen
    // from its own side only. The veil takes over in the doorway room, where it is
    // just as solid at the edge, and in the same plain colours.
    let flat = ui_unlit_material()
    let dark = T.position(options.x, middle, z - 0.01).rotation(0.0, Math.pi, 0.0).scale(options.width, options.height, 1.0) {
        name = name + "_dark"
        Raycastable.disabled()
        R.plane() { flat C.rgba(dim[0], dim[1], dim[2], 1.0) }
    }
    let glare = T.position(options.x, middle, z + 0.01).scale(options.width, options.height, 1.0) {
        name = name + "_glare"
        Raycastable.disabled()
        R.plane() { flat C.rgba(1.0, 1.0, 1.0, 1.0) }
    }
    let definition = MaterialDefinition(MaterialBase()).fragment("assets/shaders/doorway-veil.frag")
        .inputs({
            center: vec3, half_width: f32
            inside_color: vec3, half_height: f32
            outside_color: vec3, clear: f32
            inside_solid: f32, outside_solid: f32
        })
    // Seen from inside it's the glare outside, and the other way round.
    let material = Material(definition).inputs({
        center = [options.x, middle, z], half_width = options.width / 2.0
        inside_color = WHITE, half_height = middle
        outside_color = dim, clear = VEIL_CLEAR
        inside_solid = into - VEIL_MARGIN, outside_solid = out - VEIL_MARGIN
    })
    let veil = T.position(options.x, middle, z).scale(options.width, options.height, 1.0) {
        name = name + "_veil"
        Raycastable.disabled()
        // The alpha puts it in the see-through pass; the shader sets its own.
        // Sorted: it covers what's see-through behind it.
        R.plane() { material C.rgba(1.0, 1.0, 1.0, 0.99) Opacity.opacity(1.0).multiple_layers() }
    }

    let inside = Room.region(inside_zones).label("Inside") { name = name + "_inside" glare }
    let outside = Room.region(outside_zones).label("Outside") { name = name + "_outside" dark }
    let doorway = Room.region(doorway_zones).label("Doorway") { name = name + "_room" veil }
    // The Room depth setting must not load one side from the other.
    let graph = RoomGraph.load_distance(1).min_load_distance(1).max_load_distance(1) { name = name + "_graph" }
    for part in [inside, outside, doorway, graph] { root.attach(part) }
    graph.link(inside, doorway)
    graph.link(doorway, outside)
    graph.set_current(inside)

    let state = { passing = false, daylight = -1.0 }
    fn set_daylight(amount: f32) {
        if Math.abs(amount - state.daylight) < 0.01 && amount > 0.0 && amount < 1.0 { return }
        if amount == state.daylight { return }
        state.daylight = amount
        options.on_daylight(amount)
    }
    fn follow() {
        let at = options.viewer()
        let depth = at[2] - z
        let solid = into - VEIL_MARGIN
        set_daylight(1.0 - Math.clamp((depth - VEIL_CLEAR) / (solid - VEIL_CLEAR), 0.0, 1.0))
    }
    fn apply(room: any) {
        state.passing = room == doorway
        dark.set_rendered(room == outside)
        // The inside's other rooms are inside too.
        let within = room != outside && room != doorway
        glare.set_rendered(within)
        veil.set_rendered(room == doorway)
        if room == outside { set_daylight(1.0) }
        if within { set_daylight(0.0) }
    }
    on(graph, "RoomChanged", fn(event) { apply(event.to) })
    on_global("FrameTick", fn(event) { if state.passing { follow() } })
    fn inside_room(label: str, boxes: any) -> any {
        let room = Room.region(zones(label, boxes)).with(inside).label(label) { name = name + "_" + label }
        root.attach(room)
        // In the graph without a link, which would draw it from inside.
        graph.hold(room, 0.0)
        graph.release(room, 0.0)
        return room
    }
    return { root = root, graph = graph, inside = inside, outside = outside, doorway = doorway, inside_room = inside_room }
}
