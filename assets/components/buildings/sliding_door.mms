import { f32 } from "types"
import { cartoon_glass, CARTOON_GLASS_MATCAP } from "../materials/cartoon_glass.mms"

// A sliding glass door for a balcony: a frame round the opening, a fixed
// glass panel on one half (the outer track) and a sliding one on the other
// (the inner track) that runs over it to open. A handle on the sliding
// panel's free edge is Grabbable: while held, the panel follows it along
// the track (the handle itself moves freely with the hand; on letting go it
// snaps back onto the panel). Panels collide where they stand.
//
// Built in the door's frame: x along the opening (its middle at 0), y up
// from the floor, z across the wall (+z outside). The sliding panel covers
// -x when shut and opens toward +x.
//
// Multiplayer: "<name>.slide" carries the panel's offset (f32, metres) at up
// to 20 Hz while held here, then REPEATS more times after letting go, and
// REPEATS times on joining. A received offset is applied unless this side
// is holding the handle.
//
// options: name, width (3.0, the opening), height (2.2), frame ([r, g, b]),
// open (0.0, the starting offset, 0 to 1 of its travel).
// Returns { root, connect(socket, group, address), disconnect(), offset() }.
let FRAME = 0.06
let DEPTH = 0.1
let TRACK = 0.03
let GLASS = 0.012
let SEND_INTERVAL = 0.05
let REPEATS = 5

fn box(a, b, color) {
    return T.position((a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (a[2] + b[2]) / 2.0)
        .scale(b[0] - a[0], b[1] - a[1], b[2] - a[2]) {
        R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
    }
}
fn solid(a, b) {
    return T.position((a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (a[2] + b[2]) / 2.0)
        .scale(b[0] - a[0], b[1] - a[1], b[2] - a[2]) {
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.6) {} }
    }
}
// v turned by the inverse of the unit quaternion q (xyzw).
fn unrotate(q, v) {
    let x = -q[0]
    let y = -q[1]
    let z = -q[2]
    let w = q[3]
    let ix = w * v[0] + y * v[2] - z * v[1]
    let iy = w * v[1] + z * v[0] - x * v[2]
    let iz = w * v[2] + x * v[1] - y * v[0]
    let iw = -x * v[0] - y * v[1] - z * v[2]
    return [ix * w - iw * x - iy * z + iz * y, iy * w - iw * y - iz * x + ix * z, iz * w - iw * z - ix * y + iy * x]
}

export fn sliding_door(options) {
    let name = options.name
    let width = 3.0
    let height = 2.2
    let frame_color = [0.86, 0.87, 0.88]
    if options["width"] != null { width = options.width }
    if options["height"] != null { height = options.height }
    if options["frame"] != null { frame_color = options.frame }
    let half = width / 2.0
    let panel_width = half + FRAME
    let travel = half - FRAME * 2.0
    let glass = cartoon_glass(0.35, 1.0)
    let state = { offset = 0.0 holder = null grip = 0.0 clock = 0.0 repeats = 0 outgoing = null incoming = null tick = null }
    if options["open"] != null { state.offset = Math.clamp(options.open, 0.0, 1.0) * travel }

    fn pane(x0, x1, z) {
        return T {
            box([x0, 0.0, z - TRACK / 2.0], [x1, FRAME, z + TRACK / 2.0], frame_color)
            box([x0, height - FRAME, z - TRACK / 2.0], [x1, height, z + TRACK / 2.0], frame_color)
            box([x0, FRAME, z - TRACK / 2.0], [x0 + FRAME, height - FRAME, z + TRACK / 2.0], frame_color)
            box([x1 - FRAME, FRAME, z - TRACK / 2.0], [x1, height - FRAME, z + TRACK / 2.0], frame_color)
            T.position((x0 + x1) / 2.0, height / 2.0, z).scale(x1 - x0 - FRAME * 2.0, height - FRAME * 2.0, GLASS) {
                R.cube() { glass Texture.with_uri(CARTOON_GLASS_MATCAP) C.rgba(0.82, 0.92, 0.98, 1.0) }
            }
            solid([x0, 0.0, z - TRACK / 2.0], [x1, height, z + TRACK / 2.0])
        }
    }
    // The fixed panel on +x, outside; the sliding one on -x, inside.
    let fixed = pane(half - panel_width, half, TRACK)
    let slider = T {
        name = name + "_panel"
        pane(-half, -half + panel_width, -TRACK)
    }
    let handle_at = [-half + FRAME * 2.5, height * 0.48, -TRACK - 0.05]
    let handle = T.position(handle_at[0], handle_at[1], handle_at[2]) {
        name = name + "_handle"
        Grabbable {}
        T.scale(0.035, 0.42, 0.035) { R.cube() { C.rgba(0.30, 0.32, 0.35, 1.0) } }
    }
    let root = T {
        name = name
        // The outer frame round the opening.
        box([-half - FRAME, 0.0, -DEPTH / 2.0], [-half, height + FRAME, DEPTH / 2.0], frame_color)
        box([half, 0.0, -DEPTH / 2.0], [half + FRAME, height + FRAME, DEPTH / 2.0], frame_color)
        box([-half, height, -DEPTH / 2.0], [half, height + FRAME, DEPTH / 2.0], frame_color)
        box([-half, -0.01, -DEPTH / 2.0], [half, 0.01, DEPTH / 2.0], frame_color)
        fixed
        slider
        handle
    }

    fn place(offset) {
        state.offset = Math.clamp(offset, 0.0, travel)
        slider.update_transform([state.offset, 0.0, 0.0])
    }
    fn send(dt) {
        state.clock = state.clock + dt
        if state.clock < SEND_INTERVAL { return }
        state.clock = 0.0
        if state.outgoing && state.outgoing.ready() {
            state.outgoing.write(state.offset)
            if !state.holder { state.repeats = state.repeats - 1 }
        } else if !state.outgoing {
            state.repeats = 0
        }
    }
    // Where the handle is along the track, in the door's frame.
    fn handle_x() {
        let pose = root.world_trs()
        let p = handle.world_trs().translation
        let local = unrotate(pose.rotation_quat_xyzw, [p[0] - pose.translation[0], p[1] - pose.translation[1], p[2] - pose.translation[2]])
        return local[0]
    }
    fn tick(event) {
        if state.holder { place(handle_x() - state.grip) }
        send(event.dt_sec)
        if !state.holder && state.repeats <= 0 {
            state.tick.remove()
            state.tick = null
        }
    }
    fn run() { if !state.tick { state.tick = on_global("FrameTick", tick) } }
    on(handle, "GrabStart", fn(event) {
        if event.target != handle { return }
        state.holder = event.pointer
        state.grip = handle_x() - state.offset
        run()
    })
    on(handle, "GrabEnd", fn(event) {
        if event.target != handle || event.pointer != state.holder { return }
        state.holder = null
        state.repeats = REPEATS
        // Back onto the panel, wherever the hand left it.
        root.attach(handle)
        handle.update_transform([handle_at[0] + state.offset, handle_at[1], handle_at[2]], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0])
        run()
    })
    fn connect(socket, group, address) {
        let channel = name + ".slide"
        let outgoing = socket.publish(channel).to(address).type(f32)
        let incoming = socket.subscribe(channel).from(address).type(f32)
        group.attach(outgoing)
        group.attach(incoming)
        state.outgoing = outgoing
        state.incoming = incoming
        state.repeats = REPEATS
        on(incoming, "UdpSample", fn(sample) {
            if state.incoming != incoming || state.holder { return }
            let value = sample.value
            if !(value >= 0.0 && value <= travel) { return }
            place(value)
            handle.update_transform([handle_at[0] + value, handle_at[1], handle_at[2]], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0])
        })
        run()
    }
    fn disconnect() {
        state.outgoing = null
        state.incoming = null
        state.repeats = 0
    }
    place(state.offset)
    handle.update_transform([handle_at[0] + state.offset, handle_at[1], handle_at[2]], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0])
    return { root = root connect = connect disconnect = disconnect offset = fn() { return state.offset } }
}
