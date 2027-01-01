import { f32, str, vec3, vec4 } from "types"

// A washroom stall door on a hinge, like the pickup's cab doors
// (pickup_doors.mms): the panel hangs from a TOP.hinge at its left edge and
// has a Grabbable, so a grip swings it open, outward (-Z of the stall's
// front, which faces +Z) up to open_degrees. Its collider swings with it.
// With a socket, the hinge's local pose is published while this peer holds
// the door and received otherwise.
//
// options: name, width (0.7), height (1.65), bottom (0.3, above the floor),
// color ([r, g, b]), material (optional), open_degrees (100), leaf (optional:
// drawn instead of the plain panel, its middle at its origin).
// The root's origin is the hinge, on the floor; the door runs +X from it.
// Returns { root, connect(socket, group, address), disconnect() }.
let pose_type = { translation: vec3, rotation_quat_xyzw: vec4, scale: vec3 }

type StallDoorOptions = {
    name: str
    width?: f32
    height?: f32
    bottom?: f32
    color?: any
    material?: any
    open_degrees?: f32
    leaf?: any
}

export fn stall_door(options: StallDoorOptions) -> any {
    let name = options.name
    let width = 0.7
    let height = 1.65
    let bottom = 0.3
    let color = [0.70, 0.72, 0.76]
    let open_degrees = 100.0
    if options["width"] != null { width = options.width }
    if options["height"] != null { height = options.height }
    if options["bottom"] != null { bottom = options.bottom }
    if options["color"] != null { color = options.color }
    if options["open_degrees"] != null { open_degrees = options.open_degrees }
    let material = options["material"]
    let leaf = options["leaf"]
    if leaf == null {
        leaf = T.scale(width, height, 0.03) {
            R.cube() {
                if material { material }
                C.rgba(color[0], color[1], color[2], 1.0)
            }
        }
    }
    let state = { holder = null outgoing = null incoming = null }
    // About -Y: the panel's free (+X) edge swings toward +Z, out of the stall.
    let hinge = TOP.hinge([0.0, -1.0, 0.0]).limits(0.0, open_degrees * Math.pi / 180.0) { name = name + "_hinge" }
    let panel = T.position(width / 2.0, bottom + height / 2.0, 0.0) {
        name = name + "_panel"
        Grabbable {}
        leaf
        T.scale(width, height, 0.03) {
            Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.6) {} }
        }
    }
    hinge.attach(panel)
    let root = T { name = name hinge }
    fn update_bindings() {
        let local = state.holder != null
        if state.outgoing { state.outgoing.set_binding_enabled(local) }
        if state.incoming { state.incoming.set_binding_enabled(!local) }
    }
    on(panel, "GrabStart", fn(event) {
        if event.target != panel { return }
        state.holder = event.pointer
        update_bindings()
    })
    on(panel, "GrabEnd", fn(event) {
        if event.target != panel || event.pointer != state.holder { return }
        state.holder = null
        update_bindings()
    })
    fn connect(socket: any, group: any, address: str) {
        let channel = name + ".hinge"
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
    return { root = root connect = connect disconnect = disconnect }
}
