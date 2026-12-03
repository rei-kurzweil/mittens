import { vec3, vec4 } from "types"
import { matcap_metal } from "./materials/matcap_metal.mms"

// A chrome gooseneck faucet in the pool rails' metal (matcap_metal and the
// chrome matcap) with a lever valve. Its origin is on the counter at the
// riser's foot; the spout arcs toward +Z and ends `reach` metres out,
// pointing down.
//
// The lever sticks out +X on a hinge about Z: grab it and lift it up to 60
// degrees; past ON_ANGLE the water runs, a thin stream from the nozzle down
// to water_to with a ripple where it lands. The lever's angle is the only
// state: with a socket, its hinge pose is published while this peer holds it
// and received otherwise (as the stall doors' hinges are), and each peer
// reads the water from the angle. The angle is read ten times a second
// while the faucet is active (set_active; on by default).
//
// options (optional): reach (0.12, from the riser to the spout's end),
// height (0.20, the riser's top above the counter), water_to (the stream's
// end, metres above the counter: below it for a basin set into one; -0.1),
// name.
// Returns its root T with connect(socket, group, address), disconnect(),
// set_active(on) and running() on it.
let CHROME = "assets/textures/pool/chrome-matcap.png"
let OPEN_DEGREES = 60.0
let ON_ANGLE = 15.0 * Math.pi / 180.0
let pose_type = { translation: vec3, rotation_quat_xyzw: vec4, scale: vec3 }

fn chrome_part(part) {
    return CombineMesh {
        matcap_metal()
        Texture.with_uri(CHROME)
        TextureFiltering.linear()
        part
    }
}

export fn faucet(options) {
    let reach = 0.12
    let height = 0.20
    let water_to = -0.1
    let name = "faucet"
    if options && options["reach"] != null { reach = options.reach }
    if options && options["height"] != null { height = options.height }
    if options && options["water_to"] != null { water_to = options.water_to }
    if options && options["name"] != null { name = options.name }
    let pipe = 0.013
    let arc = reach / 2.0
    let nozzle_y = height - 0.03
    let state = { holder = null outgoing = null incoming = null running = false tick = null wait = 0.0 }

    let chrome = matcap_metal()
    let body = chrome_part(T {
        // A round escutcheon on the counter, the riser and a collar.
        R.cylinder(0.03, 0.012, 24) {}
        T.position(0.0, 0.012, 0.0) { R.cylinder(pipe, height - 0.012, 16) {} }
        T.position(0.0, 0.11, 0.0).scale(0.032, 0.032, 0.032) { R.sphere() {} }
        // The gooseneck: a half ring over from the riser's top to the spout.
        T.position(0.0, height, arc).rotation_euler(0.0, 0.0, Math.pi / 2.0) {
            R.helix_tube(arc, pipe, 0.0, -Math.pi / 2.0, Math.pi, 24, 16) {}
        }
        // The nozzle, down from the arc's end.
        T.position(0.0, nozzle_y, reach) { R.cylinder(pipe * 1.15, 0.03, 16) {} }
    })

    // The lever: a short arm out +X from the collar with a knob, on a hinge
    // about Z that lifts its end (0 shut, OPEN_DEGREES full on).
    let hinge = TOP.hinge([0.0, 0.0, 1.0]).limits(0.0, OPEN_DEGREES * Math.pi / 180.0) { name = name + "_lever_hinge" }
    let lever = T {
        name = name + "_lever"
        Grabbable {}
        // It moves, so its two parts are drawn as they are, not combined.
        T.rotation_euler(0.0, 0.0, -Math.pi / 2.0) {
            R.cylinder(0.006, 0.065, 12) { chrome Texture.with_uri(CHROME) TextureFiltering.linear() }
        }
        T.position(0.068, 0.0, 0.0).scale(0.022, 0.022, 0.022) {
            R.sphere() { chrome Texture.with_uri(CHROME) TextureFiltering.linear() }
        }
    }
    hinge.attach(lever)
    let lever_spot = T.position(0.012, 0.11, 0.0) { hinge }

    // The water, drawn only while it runs.
    let fall = nozzle_y - water_to
    let water = T.position(0.0, water_to, reach) {
        name = name + "_water"
        R.cylinder(0.0045, fall, 10) { C.rgba(0.78, 0.88, 0.95, 0.55) }
        T.position(0.0, 0.002, 0.0).rotation(-Math.pi / 2.0, 0.0, 0.0).scale(0.05, 0.05, 1.0) {
            R.circle_2d() { C.rgba(0.85, 0.92, 0.97, 0.45) }
        }
    }
    water.set_rendered(false)

    let root = T {
        name = name
        body
        lever_spot
        water
    }

    fn read_valve() {
        let on = hinge.axis_angle().angle > ON_ANGLE
        if on == state.running { return }
        state.running = on
        water.set_rendered(on)
    }
    fn poll(event) {
        state.wait = state.wait - event.dt_sec
        if state.wait > 0.0 { return }
        state.wait = 0.1
        read_valve()
    }
    fn set_active(enabled) {
        if enabled && !state.tick {
            read_valve()
            state.tick = on(world, "FrameTick", poll)
        } else if !enabled && state.tick {
            state.tick.remove()
            state.tick = null
        }
    }
    fn update_bindings() {
        let local = state.holder != null
        if state.outgoing { state.outgoing.set_binding_enabled(local) }
        if state.incoming { state.incoming.set_binding_enabled(!local) }
    }
    on(lever, "GrabStart", fn(event) {
        if event.target != lever { return }
        state.holder = event.pointer
        update_bindings()
    })
    on(lever, "GrabEnd", fn(event) {
        if event.target != lever || event.pointer != state.holder { return }
        state.holder = null
        update_bindings()
        read_valve()
    })
    fn connect(socket, group, address) {
        let channel = name + ".lever"
        state.outgoing = socket.publish(channel).to(address).type(pose_type).bind_transform(hinge)
        state.incoming = socket.subscribe(channel).from(address).type(pose_type).bind_transform(hinge)
        update_bindings()
        group.attach(state.outgoing)
        group.attach(state.incoming)
    }
    fn disconnect() {
        state.outgoing = null
        state.incoming = null
    }
    root.connect = connect
    root.disconnect = disconnect
    root.set_active = set_active
    root.running = fn() { return state.running }
    set_active(true)
    return root
}
