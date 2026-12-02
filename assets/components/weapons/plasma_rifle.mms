// A hand-held plasma rifle (assets/models/plasma_rifle.glb) that fires
// plasma bolts (projectiles/plasma_bolt.mms): one per trigger pull (Space on
// desktop), at most one per COOLDOWN_SECONDS. Unlimited charge for now.
//
// Like the STA launcher's grip: the tool frame faces -Z, the grip turns it
// into the hand. With options.socket (and weapon_id, rank, mounts?) the grip
// and the bolts' impacts are shared with the peer; the peer sees the hits,
// not the bolt's flight. Forward triggers with ship_input(kind, event) from
// ship_input_controller, as for the other weapons.
import { f32, str, vec3 } from "types"
import { launch_plasma_bolt, apply_plasma_impact } from "../projectiles/plasma_bolt.mms"
import { shared_grabbable } from "../network/shared_grabbable.mms"
import { shared_impact } from "../network/shared_impact.mms"

let COOLDOWN_SECONDS = 0.22
let BEATS_PER_SECOND = 2.0
// The GLB in the tool frame (forward is -Z), and the muzzle: guesses until
// the model is in; tune these to the model.
let MODEL_POSITION = [0.0, 0.0, 0.0]
let MODEL_ROTATION = [0.0, 0.0, 0.0]
let MODEL_SCALE = 1.0
let MUZZLE = [0.0, 0.11, -0.55]

// options: socket, weapon_id, rank, mounts, can_fire(user), on_hit(hit),
// left_pointer, right_pointer, user (selectors, as for the launchers).
// Returns { root, grip } and, with a socket, bind_pointer, connect and
// disconnect.
export fn plasma_rifle(label: str, options: any): any {
    let can_fire = options["can_fire"]
    let impacts = null
    if options["socket"] {
        impacts = shared_impact({ socket = options.socket name = options.weapon_id + ".plasma" apply = apply_plasma_impact })
    }
    let muzzle = T.position(MUZZLE[0], MUZZLE[1], MUZZLE[2]) { name = label + "_muzzle" }
    let tool = T {
        name = label + "_tool"
        Raycastable.disabled()
        muzzle
    }
    let model = T.position(MODEL_POSITION[0], MODEL_POSITION[1], MODEL_POSITION[2])
        .rotation(MODEL_ROTATION[0], MODEL_ROTATION[1], MODEL_ROTATION[2])
        .scale(MODEL_SCALE, MODEL_SCALE, MODEL_SCALE) {
        GLTF.new("assets/models/plasma_rifle.glb") { name = label + "_model" }
    }
    let grip = T.rotation_quat(0.5, -0.5, -0.5, 0.5) {
        name = label + "_grip"
        Selectable.off()
        Grabbable.to_hand(true).hand_offset([0.0, 0.0, -0.105]) {}
        T.scale(0.16, 0.16, 0.3) {
            Zone.cube([0.5, 0.5, 0.5]) { Raycastable.enabled() }
        }
        tool
        model
    }
    // One weapon fits on each thigh slot (avatar_equipment.mms).
    grip.equipment_kind = "weapon"

    let state = { ready = true trigger_held = false pointer = null hand = "" grab = null }
    let events = T {}
    let cooldown = Animation.paused().length(COOLDOWN_SECONDS * BEATS_PER_SECOND) {
        name = label + "_cooldown"
        Keyframe.at(0.0) {}
        Keyframe.at(COOLDOWN_SECONDS * BEATS_PER_SECOND) { state.ready = true }
    }
    tool.attach(events)
    tool.attach(cooldown)

    fn fire(user: any) {
        if !state.ready || (can_fire && !can_fire(user)) { return }
        if state.grab && state.grab.state.owner != options.rank { return }
        state.ready = false
        cooldown.play()
        let impact = null
        if impacts { impact = fn(point, amount) { impacts.hit(point, amount) } }
        launch_plasma_bolt({ pose = muzzle.world_trs() impact = impact on_hit = options["on_hit"]
            source_tool = tool source_user = user })
    }
    fn use_start(user: any) {
        if state.trigger_held { return }
        state.trigger_held = true
        fire(user)
    }
    fn use_end() { state.trigger_held = false }

    on(grip, "GrabStart", fn(event) {
        if event.target != grip { return }
        state.pointer = event.pointer
        state.hand = "Desktop"
        if options["left_pointer"] != null && event.pointer == query(options.left_pointer) { state.hand = "Left" }
        if options["right_pointer"] != null && event.pointer == query(options.right_pointer) { state.hand = "Right" }
    })
    on(grip, "GrabEnd", fn(event) {
        if event.target == grip && state.pointer == event.pointer {
            state.pointer = null
            use_end()
        }
    })
    grip.ship_input = fn(kind, event) {
        if !state.pointer { return }
        if kind == "XrButtonDown" || kind == "XrButtonUp" {
            if event.hand != state.hand || (event.control != "LeftTrigger" && event.control != "RightTrigger") { return }
            let user = state.pointer
            if options["user"] != null { user = query(options.user) }
            if kind == "XrButtonDown" { use_start(user) } else { use_end() }
        } else if state.hand == "Desktop" && event.code == "Space" {
            if kind == "KeyDown" { use_start(state.pointer) } else { use_end() }
        }
    }

    if !options["socket"] { return { root = grip grip = grip } }
    let grab = shared_grabbable({ socket = options.socket name = options.weapon_id + ".grip" target = grip
        rank = options.rank mounts = options["mounts"] })
    state.grab = grab
    fn connect(group: any, address: str) {
        grab.connect(group, address)
        impacts.connect(group, address)
    }
    fn disconnect() {
        use_end()
        grab.disconnect()
        impacts.disconnect()
    }
    return { root = grab.root grip = grip bind_pointer = grab.bind_pointer connect = connect disconnect = disconnect }
}
