import { f32 } from "types"
import { gaussian_glow_material } from "../../materials/glow_splat.mms"

// The puppy room's door and the light it lets into the hall.
//
// The door hangs from a TOP.hinge at its left jamb (seen from the hall) and
// swings into the room; a grip swings it. It starts a little open.
//
// The light through the gap is analytic: an annular sector of glow on the
// hall floor (splat-annular-sector.frag) fanning out from SOURCE, a point
// inside the room, between the door's free edge and the far jamb, plus a
// soft Gaussian patch where that fan meets the hall's far wall. Opening or
// shutting the door changes the gap, so both are reshaped from the hinge's
// angle: while someone here holds the door (GrabStart to GrabEnd, sampled
// each frame only then), and when the other player's angle arrives. Shut,
// both are hidden.
//
// Multiplayer: "puppy_room.door" carries the angle (f32) at up to 20 Hz
// while held here, then REPEATS more times after letting go; on joining,
// each side sends its angle REPEATS times. A received angle is applied
// unless this side is holding the door.
//
// layout: see puppy_room.mms. label (optional, "puppy_room"): the start of
// its names and of its channel ("<label>.door"), so several can coexist.
// Returns { root, tick(dt) (call every frame;
// returns at once unless the door is held or has angles to send),
// connect(socket, group, address), disconnect() }.

let OPEN_LIMIT = 100.0 * Math.pi / 180.0
let START_ANGLE = 0.3
let THICKNESS = 0.04
let PANEL = [0.99, 0.93, 0.95]
let KNOB = [0.95, 0.80, 0.45]
// Where the light seems to come from, inside the room behind the door.
let SOURCE_DEPTH = 1.6
// The fan's outer radius: past the hall's far wall, which hides the rest.
let OUTER = 3.6
let SHUT_GAP = 0.03
let SEND_INTERVAL = 0.05
let REPEATS = 5
let CHANNEL = ".door"

let sector_definition = MaterialDefinition(MaterialBase.splat())
    .fragment("assets/shaders/splat-annular-sector.frag")
    .inputs({ inner_ratio: f32, half_sweep: f32 })

export fn puppy_room_door(layout, material, label) {
    if label == null { label = "puppy_room" }
    let door = layout.door
    let width = door.x1 - door.x0
    let panel_width = width - 0.02
    let front_z = layout.room[3]
    let hinge_z = front_z + layout.wall / 2.0
    let doorway_z = front_z + layout.wall
    let far_wall_z = layout.hall.z1
    let source = [(door.x0 + door.x1) / 2.0, front_z - SOURCE_DEPTH]
    let state = { holder = null last = -1.0 clock = 0.0 repeats = 0 outgoing = null incoming = null }

    // About +Y: the free (+X) edge swings toward -Z, into the room.
    let hinge = TOP.hinge([0.0, 1.0, 0.0]).limits(0.0, OPEN_LIMIT) { name = label + "_door_hinge" }
    let panel = T.position(0.01 + panel_width / 2.0, door.height / 2.0, 0.0) {
        name = label + "_door_panel"
        Grabbable {}
        T.scale(panel_width, door.height - 0.01, THICKNESS) {
            R.cube() { material C.rgba(PANEL[0], PANEL[1], PANEL[2], 1.0) }
            Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.6) {} }
        }
        // Two raised panels on each face, and a knob on each side.
        for side in [-1.0, 1.0] {
            for y in [-0.45, 0.42] {
                T.position(0.0, y, side * (THICKNESS / 2.0 + 0.004)).scale(panel_width - 0.22, 0.72, 0.008) {
                    R.cube() { material C.rgba(0.97, 0.86, 0.90, 1.0) }
                }
            }
            T.position(panel_width / 2.0 - 0.08, 1.0 - door.height / 2.0, side * (THICKNESS / 2.0 + 0.03)).scale(0.06, 0.06, 0.06) {
                R.sphere() { material C.rgba(KNOB[0], KNOB[1], KNOB[2], 1.0) }
            }
        }
    }
    hinge.attach(panel)

    let spill_material = Material(sector_definition).inputs({ inner_ratio = 0.5 half_sweep = 0.1 })
    // Laid flat: local Y turned to -Z, the halo's face up.
    let spill = T.position(source[0], 0.006, source[1]) {
        name = label + "_door_spill"
        Raycastable.disabled()
        spill_material
        T.rotation(-Math.pi / 2.0, 0.0, 0.0).scale(2.0 * OUTER, 2.0 * OUTER, 0.10) {
            R.octagon() { C.rgba(1.0, 0.80, 0.50, 0.55) }
        }
        T.rotation(-Math.pi / 2.0, 0.0, 0.0).scale(2.0 * OUTER, 2.0 * OUTER, 0.45) {
            R.octagon() { C.rgba(1.0, 0.78, 0.55, 0.22) }
        }
    }
    let wall_patch = T.position(0.0, 1.0, far_wall_z - 0.004).scale(0.3, 2.0, 0.25) {
        R.octagon() { C.rgba(1.0, 0.80, 0.52, 0.30) }
    }
    let wall_light = T {
        name = label + "_door_wall_light"
        Raycastable.disabled()
        gaussian_glow_material(1.0)
        wall_patch
    }
    let root = T {
        name = label + "_door"
        T.position(door.x0, 0.0, hinge_z) { hinge }
        spill
        wall_light
    }

    // Reshape the light for the hinge's angle now.
    fn refresh(angle) {
        let edge_x = door.x0 + panel_width * Math.cos(angle)
        let edge_z = hinge_z - panel_width * Math.sin(angle)
        // Where the ray from the source past the free edge crosses the doorway.
        let t = (doorway_z - source[1]) / (edge_z - source[1])
        let near_x = Math.max(door.x0, source[0] + t * (edge_x - source[0]))
        let open = door.x1 - near_x > SHUT_GAP
        spill.set_rendered(open)
        wall_light.set_rendered(open)
        if !open { return }
        let reach = doorway_z - source[1]
        let a = [near_x - source[0], reach]
        let b = [door.x1 - source[0], reach]
        let a_length = Math.sqrt(a[0] * a[0] + a[1] * a[1])
        let b_length = Math.sqrt(b[0] * b[0] + b[1] * b[1])
        let middle = [a[0] / a_length + b[0] / b_length, a[1] / a_length + b[1] / b_length]
        let half_sweep = Math.atan2(Math.abs(a[0] * b[1] - a[1] * b[0]), a[0] * b[0] + a[1] * b[1]) / 2.0
        // The inner arc starts past the doorway at both edges.
        let inner = Math.max(a_length, b_length)
        spill_material.set_input("half_sweep", half_sweep)
        spill_material.set_input("inner_ratio", inner / OUTER)
        // Turning about +Y by yaw takes local +X to (cos, 0, -sin).
        spill.update_transform([source[0], 0.006, source[1]], [0.0, Math.atan2(-middle[1], middle[0]), 0.0])
        // Where the fan's edges meet the far wall.
        let across = far_wall_z - source[1]
        let x0 = source[0] + a[0] / a[1] * across
        let x1 = source[0] + b[0] / b[1] * across
        wall_patch.update_transform([(x0 + x1) / 2.0, 1.0, far_wall_z - 0.004], [0.0, 0.0, 0.0],
            [Math.max(0.02, Math.abs(x1 - x0)), 2.0, 0.25])
    }
    fn angle() { return hinge.axis_angle().angle }

    on(panel, "GrabStart", fn(event) {
        if event.target != panel { return }
        state.holder = event.pointer
    })
    on(panel, "GrabEnd", fn(event) {
        if event.target != panel || event.pointer != state.holder { return }
        state.holder = null
        state.repeats = REPEATS
    })

    fn tick(dt) {
        if !state.holder && state.repeats <= 0 { return }
        let now = angle()
        if Math.abs(now - state.last) > 0.002 {
            state.last = now
            refresh(now)
        }
        state.clock = state.clock + dt
        if state.clock < SEND_INTERVAL { return }
        state.clock = 0.0
        if state.outgoing && state.outgoing.ready() {
            state.outgoing.write(now)
            if !state.holder { state.repeats = state.repeats - 1 }
        } else if !state.outgoing {
            state.repeats = 0
        }
    }
    fn connect(socket, group, address) {
        let outgoing = socket.publish(label + CHANNEL).to(address).type(f32)
        let incoming = socket.subscribe(label + CHANNEL).from(address).type(f32)
        group.attach(outgoing)
        group.attach(incoming)
        state.outgoing = outgoing
        state.incoming = incoming
        state.repeats = REPEATS
        on(incoming, "UdpSample", fn(sample) {
            if state.incoming != incoming || state.holder { return }
            let value = sample.value
            if !(value >= 0.0 && value <= OPEN_LIMIT) { return }
            hinge.set_angle(value)
            state.last = value
            refresh(value)
        })
    }
    fn disconnect() {
        state.outgoing = null
        state.incoming = null
        state.repeats = 0
    }

    hinge.set_angle(START_ANGLE)
    state.last = START_ANGLE
    refresh(START_ANGLE)
    return { root = root tick = tick connect = connect disconnect = disconnect }
}
