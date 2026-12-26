import { vec4 } from "types"
import { weapon_restock, hold_until_taken } from "../weapons/weapon_restock.mms"

// One packet covers Radio Tower's two sets of 18 shelf slots.
let STOCK_FIELDS = 9
let schema = {
    slots_0: vec4, slots_1: vec4, slots_2: vec4,
    slots_3: vec4, slots_4: vec4, slots_5: vec4,
    slots_6: vec4, slots_7: vec4, slots_8: vec4
}

// Even revisions are stocked; odd revisions await restock. Clients retry
// a consume request until the host's snapshot advances that slot. Shelf
// visibility is entirely local to the cabinet's LOD.
export fn shared_ammo_stock(socket: any, host: bool, seconds: f32, beats_per_second: f32) -> any {
    let slots = []
    let state = { requests = null snapshots = null dt = 0.0, connected = false }

    fn remove_pickup(slot: any) {
        let item = slot.item
        slot.item = null
        if !item || !item.is_alive() { return }
        if item.leave_inventory { item.leave_inventory(false) }
        if item.deactivate { item.deactivate() }
        item.remove_subtree()
    }
    fn ensure_pickup(slot: any) {
        if (!host && !slot.synced) || slot.item || slot.pending || slot.version % 2.0 != 0.0 { return }
        let generation = Math.floor(slot.version / 2.0)
        let label = slot.name
        if generation > 0 { label = label + "_restock_" + generation }
        let item = slot.make(label)
        slot.item = item
        item.on_consumed = fn() {
            if item != slot.item { return }
            // A claimed round may have become a projectile. Leave it alone.
            slot.item = null
            if host {
                slot.version = slot.version + 1
                slot.timer.start()
            } else {
                slot.pending = true
            }
            state.dt = 1.0
        }
        if slot.loose { hold_until_taken(item, slot.holder, slot.anchor, slot.loose) }
        else { slot.anchor.attach(item) }
    }
    fn add(name: str, make: any) -> any { return add_slot(name, make, seconds, null) }
    // A slot with its own restock time, and (loose, a T at the scene's
    // origin) on a shelf that moves: see weapon_restock's hold_until_taken.
    fn add_slot(name: str, make: any, restock_seconds: f32, loose: any) -> any {
        let anchor = T { name = name + "_stock" }
        let slot = { name = name make = make anchor = anchor item = null version = 0.0
            pending = false synced = false timer = null loose = loose holder = null }
        if loose { slot.holder = T { name = name + "_holder" } }
        slots.push(slot)
        if host {
            slot.timer = weapon_restock(name, beats_per_second, fn() {
                slot.version = slot.version + 1
                ensure_pickup(slot)
                state.dt = 1.0
            }, restock_seconds)
            anchor.attach(slot.timer.root)
        }
        ensure_pickup(slot)
        return anchor
    }
    // For NPCs on the host: whether a slot's item still sits on its shelf
    // (not carried off by a player), and taking it, which empties the slot
    // and starts its restock as consuming it would.
    fn find(name: str) -> any {
        for slot in slots { if slot.name == name { return slot } }
        return null
    }
    fn shelved(name: str) -> bool {
        let slot = find(name)
        if !slot || !slot.item || !slot.item.is_alive() { return false }
        let p = slot.item.world_trs().translation
        let q = slot.anchor.world_trs().translation
        let d = [p[0] - q[0], p[1] - q[1], p[2] - q[2]]
        return d[0] * d[0] + d[1] * d[1] + d[2] * d[2] < 0.0025
    }
    fn take(name: str) -> any {
        if !host || !shelved(name) { return null }
        let slot = find(name)
        let item = slot.item
        slot.item = null
        slot.version = slot.version + 1
        slot.timer.start()
        state.dt = 1.0
        return item
    }
    fn field(index: f32) -> str { return "slots_" + Math.floor(index / 4.0) }
    fn packet(requests: bool) -> any {
        let value = {}
        let has_request = false
        for group in range(STOCK_FIELDS) {
            let versions = [-1.0, -1.0, -1.0, -1.0]
            for offset in range(4) {
                let index = group * 4 + offset
                if index >= len(slots) { continue }
                let slot = slots[index]
                if requests && !slot.pending { continue }
                has_request = true
                versions[offset] = slot.version
            }
            value[field(group * 4)] = versions
        }
        if requests && !has_request { return null }
        return value
    }
    fn accept_request(value: any) {
        for i in range(len(slots)) {
            let version = value[field(i)][i % 4]
            let slot = slots[i]
            if slot.version != version || slot.version % 2.0 != 0.0 { continue }
            remove_pickup(slot)
            slot.version = slot.version + 1
            slot.timer.start()
            state.dt = 1.0
        }
    }
    fn accept_snapshot(value: any) {
        for i in range(len(slots)) {
            let slot = slots[i]
            let version = value[field(i)][i % 4]
            if version < 0.0 || Math.floor(version) != version { continue }
            if slot.synced && version <= slot.version { continue }
            slot.synced = true
            if version == slot.version && (slot.item || slot.pending || version % 2.0 != 0.0) { continue }
            remove_pickup(slot)
            slot.version = version
            slot.pending = false
            ensure_pickup(slot)
        }
    }
    fn connect(group: any, address: any) {
        // UDP channel writes retain one pending value. Put every group in a
        // single record so a heartbeat restores the entire stock on join.
        if host {
            state.snapshots = socket.publish("radio.ammo.stock").to(address).type(schema)
            let requests = socket.subscribe("radio.ammo.consume").from(address).type(schema)
            group.attach(state.snapshots)
            group.attach(requests)
            on(requests, "UdpSample", fn(event) { accept_request(event.value) })
        } else {
            if state.connected {
                for slot in slots { slot.synced = false slot.pending = false }
            }
            state.requests = socket.publish("radio.ammo.consume").to(address).type(schema)
            let snapshots = socket.subscribe("radio.ammo.stock").from(address).type(schema)
            group.attach(state.requests)
            group.attach(snapshots)
            on(snapshots, "UdpSample", fn(event) { accept_snapshot(event.value) })
        }
        state.connected = true
        state.dt = 1.0
    }
    fn disconnect() {
        state.requests = null
        state.snapshots = null
        state.dt = 0.0
    }
    fn tick(dt: f32) {
        state.dt = state.dt + dt
        if host {
            if state.dt < 1.0 || !state.snapshots || !state.snapshots.ready() { return }
            state.dt = 0.0
            state.snapshots.write(packet(false))
        } else {
            if state.dt < 0.2 || !state.requests || !state.requests.ready() { return }
            state.dt = 0.0
            let request = packet(true)
            if request { state.requests.write(request) }
        }
    }
    return { add = add add_slot = add_slot connect = connect disconnect = disconnect tick = tick shelved = shelved take = take }
}
