import { weapon_smoke } from "./weapon_smoke.mms"
import { weapon_lod } from "./weapon_lod.mms"
import { sta_rocket_launcher } from "../sta-rocket-launcher.mms"
import { shared_grabbable } from "../network/shared_grabbable.mms"
import { weapon_restock } from "./weapon_restock.mms"
import { vec3, vec4 } from "types"

let pose_type = { translation: vec3, rotation_quat_xyzw: vec4, scale: vec3 }

type SharedStaLauncherOptions = {
    weapon_id: str
    socket?: any
    rank?: f32
    mounts?: any
    can_fire?: any
    on_hit?: any
    on_explosion?: any
    fast_rocket?: bool
    left_pointer?: str
    right_pointer?: str
    user?: str
    hide_beyond?: f32
    restock_beats_per_second?: f32
    restock_seconds?: f32
    return_when_taken?: bool
    restock_alone?: bool   // restocks without a socket too: give it its pointers (bind_pointer)
    loose?: any   // its stand moves (shared_grabbable's loose)
}

// How long the barrel smokes after a shot (weapon_smoke).
let LAUNCH_SMOKE_SECONDS = 2.0

// The grip and impacts share the scene's peer lifecycle. Only the holder
// decides a rocket's hit; the peer flies a copy of it (shared_rockets).
export fn shared_sta_launcher(label: str, options: SharedStaLauncherOptions) -> any {
    let barrel_smoke = { trail = null }
    let restock_rate = options["restock_beats_per_second"]
    // The one-chamber stock value also carries the round variant.
    let default_ammo = 1
    if options["fast_rocket"] { default_ammo = 2 }
    let restock = { timer = null grab = null }
    fn on_ammo(amount: f32) {
        if !restock.timer { return }
        restock.grab.set_ammo(amount)
        if amount == 0 { restock.timer.start() }
    }
    let held = { pointer = null hand = "" }
    // A round touching the breech goes in only while the launcher is held.
    fn takes_rounds() -> bool { return held.pointer != null }
    fn can_reload() -> bool { return !restock.timer || restock.grab.state.owner == options.rank }
    let tool = sta_rocket_launcher({
        name = label socket = options["socket"] weapon_id = options.weapon_id
        can_fire = options["can_fire"] on_hit = options["on_hit"] on_explosion = options["on_explosion"]
        on_ammo = on_ammo can_reload = can_reload takes_rounds = takes_rounds fast_rocket = options["fast_rocket"]
        // The barrel smokes a moment after each shot.
        on_launch = fn(launch) { if barrel_smoke.trail { barrel_smoke.trail.puff(LAUNCH_SMOKE_SECONDS) } }
    })
    barrel_smoke.trail = weapon_smoke(label, tool.muzzle)
    let grip = T.rotation_quat(0.5, -0.5, -0.5, 0.5) {
        name = label + "_grip"
        Selectable.off()
        Grabbable.to_hand(true).hand_offset([0.0, 0.0, -0.105]).tool(true) {}
        // Give the narrow handle a hand-sized pickup target from either side.
        T.scale(0.16, 0.16, 0.14) {
            Zone.cube([0.5, 0.5, 0.5]) { Raycastable.enabled() }
        }
        tool.root
        // Hidden beyond options.hide_beyond (weapon_lod).
        weapon_lod(options["hide_beyond"], tool.model)
    }
    // One weapon fits on each thigh slot (avatar_equipment.mms).
    grip.equipment_kind = "weapon"
    let breech = { pointer = null target = null outgoing = null incoming = null }
    fn update_hinge_bindings() {
        let local = breech.pointer != null
        if breech.outgoing { breech.outgoing.set_binding_enabled(local) }
        if breech.incoming { breech.incoming.set_binding_enabled(!local) }
    }
    fn apply_ammo(amount: f32, returned: bool) {
        if returned {
            restock.timer.cancel()
            held.pointer = null
            breech.pointer = null
            breech.target = null
            update_hinge_bindings()
        }
        tool.apply_ammo(amount, returned)
    }
    let grab = null
    if options["socket"] || options["restock_alone"] == true {
        let stock = null
        if restock_rate != null { stock = { capacity = default_ammo apply = apply_ammo on_taken = fn() {
            if restock.timer && options["return_when_taken"] { restock.timer.start() }
        } on_released = fn(due) {
            if restock.timer { restock.timer.restart(due) }
        } } }
        grab = shared_grabbable({ socket = options.socket name = options.weapon_id + ".grip" target = grip rank = options.rank mounts = options["mounts"] stock = stock loose = options["loose"] })
        if stock {
            restock.grab = grab
            restock.timer = weapon_restock(label, restock_rate, grab.restock, options["restock_seconds"])
            grab.root.attach(restock.timer.root)
        }
    }
    on(grip, "GrabStart", fn(event) {
        if event.target != grip { return }
        held.pointer = event.pointer
        held.hand = "Desktop"
        if event.pointer == query(options.left_pointer) { held.hand = "Left" }
        if event.pointer == query(options.right_pointer) { held.hand = "Right" }
    })
    on(grip, "GrabEnd", fn(event) {
        if event.target == grip && held.pointer == event.pointer { held.pointer = null tool.use_end() }
    })
    grip.ship_input = fn(kind, event) {
        if !held.pointer || (grab && grab.state.owner != options.rank) { return }
        if kind == "XrButtonDown" || kind == "XrButtonUp" {
            if event.hand != held.hand || (event.control != "LeftTrigger" && event.control != "RightTrigger") { return }
            if kind == "XrButtonDown" { tool.use_start({ user = query(options.user) }) } else { tool.use_end() }
        } else if held.hand == "Desktop" && event.code == "Space" {
            if kind == "KeyDown" { tool.use_start({ user = held.pointer }) } else { tool.use_end() }
        }
    }
    // Scripted top-up (benchmarks and tests): chamber a round if it is empty.
    // It skips the restock timer and does not change the shared stock.
    fn load() { if !tool.has_ammo() { tool.apply_ammo(default_ammo, false) } }
    if !grab { return { root = grip grip = grip load = load } }
    fn bind_pointer(pointer: any) {
        grab.bind_pointer(pointer)
        on(pointer, "PointerGrabbed", fn(event) {
            if event.target != tool.hinge.query("[name='back_half']") { return }
            breech.pointer = event.pointer
            breech.target = event.target
            update_hinge_bindings()
        })
        on(pointer, "PointerReleased", fn(event) {
            if event.pointer != breech.pointer || event.target != breech.target { return }
            breech.pointer = null
            breech.target = null
            update_hinge_bindings()
        })
    }
    fn connect(group: any, address: str) {
        grab.connect(group, address)
        tool.network.connect(group, address)
        let channel_name = options.weapon_id + ".hinge"
        breech.outgoing = options.socket.publish(channel_name).to(address).type(pose_type).bind_transform(tool.hinge)
        breech.incoming = options.socket.subscribe(channel_name).from(address).type(pose_type).bind_transform(tool.hinge)
        update_hinge_bindings()
        group.attach(breech.outgoing)
        group.attach(breech.incoming)
    }
    fn disconnect() {
        tool.use_end()
        grab.disconnect()
        tool.network.disconnect()
        breech.outgoing = null
        breech.incoming = null
        if restock.timer && !tool.has_ammo() { restock.timer.start() }
    }
    return { root = grab.root grip = grip bind_pointer = bind_pointer connect = connect disconnect = disconnect
        load = load }
}
