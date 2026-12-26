import { shield_device } from "./energy_sheild.mms"
import { splat_shield } from "./splat_shield.mms"
import { shield_recharge } from "./shield_recharge.mms"
import { npc_action_window } from "./network/npc_replication.mms"

// Shield power-ups for the local player's built-in shield (rooftop_player's
// player.shield; docs/task/shields-built-in-and-power-ups.md). Each is a
// pulsing device used with a click (the trigger, or the left mouse button):
// never grabbed, so it never goes into a hand or an equipment slot. Using
// one plays shield_recharge round the player and shows the shield meter,
// and the device is gone until it comes back RESPAWN_SECONDS later.
//   blue: the blue layer back to full.
//   yellow: red and yellow layers (100 each) over a full blue one.
// Natural recovery refills only the blue layer.
//
// options:
//   prefix: names (and the network channel)
//   positions: where each power-up is
//   local: the local rooftop player (its shield and shield_mount)
//   kinds (optional): "blue" or "yellow" per position; by default the last
//     of two or more is yellow, the rest blue
//   stands (optional): true puts each on a short stand, raised RAISED above
//     its position; otherwise the device floats at the position
//   hide_beyond (optional): metres past which a device isn't drawn
//   socket (optional): share with one peer. Using a power-up, or this
//     player's shield starting a new life (reset_local), is an event; the
//     peer then hides that power-up for the same time, applies it to its
//     copy of this player's shield and plays the effect there. If both use
//     the same one at once, both get it.
//   can_use (optional): can_use(null) false refuses a use (the player is down)
// Returns { root, connect(group, address, mount), disconnect(), reset_local(),
//   local_shield(), remote_shield() }: connect wears the peer's shield copy on
//   mount (their player's shield mount); remote_shield() is that copy while
//   connected, else null.
let RAISED = 1.05
let RESPAWN_SECONDS = 30.0
let BEATS_PER_SECOND = 2.0
let BLUE = [0.16, 0.42, 1.0]
let YELLOW = [1.0, 0.78, 0.12]
// Events on the wire; the argument is the power-up's index (0 for RESET).
let USED = 1.0
let RESET = 2.0

export fn shield_power_ups(options) {
    let prefix = options.prefix
    let positions = options.positions
    let local = options.local
    let count = len(positions)
    let kinds = options["kinds"]
    if !kinds {
        kinds = []
        for index in range(count) {
            if count >= 2 && index == count - 1 { kinds.push("yellow") } else { kinds.push("blue") }
        }
    }
    let state = { connected = false mount = null }
    // The peer's shield as seen here: parked (not blocking shots) until a
    // peer connects.
    let remote_shield = splat_shield(prefix + "_peer_shield", BEATS_PER_SECOND, { worn = true observed = true })
    let parking = T { name = prefix + "_peer_shield_parking" remote_shield }
    remote_shield.set_worn(true, false)
    let events = T {}
    let root = T { name = prefix + "_shield_power_ups" parking events }
    let items = []

    fn apply(shield, kind) {
        if !shield { return }
        if kind == "yellow" { shield.add_layers() } else { shield.recharge_full() }
    }
    fn feedback(mount, kind) {
        if mount { mount.attach(shield_recharge(kind)) }
    }
    fn show(item) {
        let color = BLUE
        if item.kind == "yellow" { color = YELLOW }
        item.device = shield_device(prefix + "_power_up_" + item.index, color, BEATS_PER_SECOND, true)
        item.holder.attach(item.device)
        item.available = true
    }
    fn take(item) {
        item.available = false
        if item.device {
            item.device.remove_subtree()
            item.device = null
        }
        item.timer.play()
    }

    let window = { events = null }
    fn send(kind, arg) {
        if window.events { window.events.push(kind, arg, [0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0]) }
    }
    fn use_item(item) {
        if !item.available { return }
        if options["can_use"] && !options.can_use(null) { return }
        if !local["shield"] { return }
        take(item)
        apply(local.shield, item.kind)
        feedback(local.shield_mount, item.kind)
        send(USED, item.index)
    }
    fn make(index) {
        let p = positions[index]
        let holder = T { name = prefix + "_power_up_holder_" + index }
        let place = T.position(p[0], p[1], p[2]) {
            name = prefix + "_power_up_" + index
            if options["stands"] == true {
                Raycastable.enabled()
                T.position(0.0, 0.45, 0.0).scale(0.22, 0.9, 0.22) {
                    R.cube() { C.rgba(0.30, 0.31, 0.35, 1.0) }
                    Zone.cube([0.5, 0.5, 0.5]) { Collidable.static() {} }
                }
            }
            if options["hide_beyond"] != null {
                LOD.hysteresis(1.0) {
                    holder
                    LOD.level(options.hide_beyond) {}
                }
            } else { holder }
        }
        if options["stands"] == true { holder.update_transform([0.0, RAISED, 0.0]) }
        let timer = Animation.paused().length(RESPAWN_SECONDS * BEATS_PER_SECOND) {
            Keyframe.at(0.0) {}
            Keyframe.at(RESPAWN_SECONDS * BEATS_PER_SECOND) { emit_data(events, "PowerUpBack:" + index) }
        }
        place.attach(timer)
        root.attach(place)
        let item = { index = index kind = kinds[index] holder = holder device = null available = false timer = timer }
        show(item)
        // The device's slab takes the click (it bubbles up to the holder).
        on(holder, "Click", fn(event) { use_item(item) })
        return item
    }
    for index in range(count) { items.push(make(index)) }
    on(events, "DataEvent", fn(event) {
        for item in items {
            if event == "PowerUpBack:" + item.index && !item.available { show(item) }
        }
    })

    fn receive(sequence, kind, index, position, rotation) {
        if !state.connected { return }
        if kind == RESET {
            remote_shield.reset()
            return
        }
        if kind != USED { return }
        let at = Math.floor(index)
        if at < 0 || at >= len(items) { return }
        let item = items[at]
        // Both used it at once: each already took it; the peer got it too.
        if item.available { take(item) }
        apply(remote_shield, item.kind)
        feedback(state.mount, item.kind)
    }
    if options["socket"] {
        window.events = npc_action_window({ socket = options.socket name = prefix + ".shield_power_ups" apply = receive })
    }

    fn connect(group, address, mount) {
        if mount {
            mount.attach(remote_shield)
            remote_shield.update_transform([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0])
            state.mount = mount
        }
        remote_shield.reset()
        remote_shield.set_worn(true, true)
        state.connected = true
        if window.events { window.events.connect(group, address) }
    }
    fn disconnect() {
        state.connected = false
        if window.events { window.events.disconnect() }
        remote_shield.set_worn(true, false)
        parking.attach(remote_shield)
        state.mount = null
    }
    // A new life for the local player: blue full, no layers; the peer's
    // copy follows.
    fn reset_local() {
        if local["shield"] { local.shield.reset() }
        send(RESET, 0.0)
    }
    return {
        root = root connect = connect disconnect = disconnect reset_local = reset_local
        local_shield = fn() { return local["shield"] }
        remote_shield = fn() {
            if state.connected { return remote_shield }
            return null
        }
    }
}
