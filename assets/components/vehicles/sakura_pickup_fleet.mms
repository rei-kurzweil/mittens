import { f32 } from "types"
import { pickup_truck } from "./pickup_truck.mms"

// options.bed_cargo(vehicle_id) builds each truck's cargo on every spawn and
// returns { root, footing, connect(group, address), disconnect() }; footing
// and connect are optional. options.slots ([{ x, y, z, yaw }], up to four)
// parks a truck at each instead of the default one or two; yaw turns it
// about Y (0: facing -Z; the default slots use -pi/2, facing +X). The first
// is the one the riders (bind_riders) use; bind_riders_at(index, hooks) binds
// riders to another slot's truck. A slot's optional color paints its truck
// (default gold), and its optional bed_cargo builds that truck's cargo
// instead of options.bed_cargo.
//
// options.on_demand: the slots start empty; add() fills the first empty one
// and remove() empties the last filled one (both synced to the peer), so the
// fleet holds 0 to len(slots) trucks. respawn() still replaces the ones out.
//
// options.respawn_wrecks: seconds after a truck's engine explodes until a new
// one takes its place (default: wrecks stay). Either peer may count it down;
// the first replaces the truck on both.
export fn sakura_pickup_fleet(socket, rank, mounts, ground_y, single_pickup, parking, options) {
    let state = { group = null address = null outgoing = null repeats = 0 sync_elapsed = 0.0 }
    // Each slot's respawn generation, in slot order.
    let kind = { g0: f32, g1: f32, g2: f32, g3: f32 }
    let lower = ground_y - 50.0
    let upper = ground_y + 100.0
    fn parking_slot(id, name, x, z, color) {
        return placed_slot(id, name, [x, ground_y, z], -Math.pi / 2.0, color)
    }
    // want: whether the slot holds a truck once its stage settles.
    fn placed_slot(id, name, position, yaw, color) {
        let frame = T.position(position[0], position[1], position[2]).rotation(0, yaw, 0) { name = name }
        return { id = id color = color frame = frame truck = null motion = null channels = null generation = 0 stage = null cargo = null
            want = true rider_hooks = null bed_cargo = null wreck_left = null }
    }
    let respawn_wrecks = null
    if options && options["respawn_wrecks"] != null { respawn_wrecks = options.respawn_wrecks }
    let on_demand = options && options["on_demand"] == true
    if parking == null { parking = [-5.0, 4.5] }
    let paint = [1.0, 0.86, 0.34]
    let slots = []
    if options && options["slots"] != null {
        for i in range(len(options.slots)) {
            let spot = options.slots[i]
            let name = "sakura_twilight_pickup"
            if i > 0 { name = name + "_" + (i + 1) }
            let color = paint
            if spot["color"] != null { color = spot.color }
            let slot = placed_slot(i + 1, name, [spot.x, spot.y, spot.z], spot.yaw, color)
            slot.bed_cargo = spot["bed_cargo"]
            slots.push(slot)
        }
    } else {
        slots.push(parking_slot(1, "sakura_twilight_pickup", parking[0], parking[1], paint))
        if !single_pickup { slots.push(parking_slot(2, "sakura_twilight_ground_pickup", 5.0, -6.0, paint)) }
    }

    fn connect_truck(slot) {
        if !state.group || slot.stage || !slot.motion { return }
        let channels = T {}
        state.group.attach(channels)
        slot.channels = channels
        slot.motion.connect(channels, state.address)
        if slot.cargo && slot.cargo["connect"] { slot.cargo.connect(channels, state.address) }
    }
    fn spawn(slot) {
        let name = "arena.pickup." + slot.id
        if slot.generation > 0 { name = name + ".life." + slot.generation }
        let cargo_root = null
        let footing = null
        slot.cargo = null
        let bed_cargo = slot.bed_cargo
        if !bed_cargo && options && options["bed_cargo"] { bed_cargo = options.bed_cargo }
        if bed_cargo {
            slot.cargo = bed_cargo(name)
            cargo_root = slot.cargo.root
            footing = slot.cargo["footing"]
        }
        slot.motion = pickup_truck(slot.color, cargo_root, true, {
            socket = socket vehicle_id = name rank = rank mounts = mounts bed_mount = slot.id
            bed_footing = footing
        })
        slot.frame.attach(slot.motion)
        slot.truck = slot.motion.query("#pickup_truck")
        // check_bounds replaces a fallen truck; fall_respawn leaves it alone.
        slot.truck.own_respawn = true
        slot.drawn = null
        slot.stage = null
        slot.wreck_left = null
        if respawn_wrecks != null { slot.truck.set_on_wrecked(fn() { slot.wreck_left = respawn_wrecks }) }
        connect_truck(slot)
        if slot.rider_hooks { slot.rider_hooks.spawn(slot.truck, slot.motion.query("#pickup_chassis_frame")) }
    }
    if on_demand {
        for slot in slots { slot.want = false }
    } else {
        for slot in slots { spawn(slot) }
    }

    // Synced as one number per slot: the generation, negative while the slot
    // is (to be) empty.
    fn queue_respawn(slot, generation, want) {
        if generation <= slot.generation { return }
        slot.generation = generation
        slot.want = want
        if !slot.stage { slot.stage = "retire" }
    }
    fn respawn() {
        for slot in slots {
            if !slot.stage && slot.want { queue_respawn(slot, slot.generation + 1, true) }
        }
        state.repeats = 4
    }
    // Replace one truck (a wreck): the next generation, shared with the peer
    // like respawn().
    fn respawn_one(index) {
        let slot = slots[index]
        if slot.stage || !slot.want { return }
        queue_respawn(slot, slot.generation + 1, true)
        state.repeats = 4
    }
    fn count() -> any {
        let n = 0
        for slot in slots { if slot.want { n = n + 1 } }
        return n
    }
    fn add() {
        for slot in slots {
            if !slot.want {
                queue_respawn(slot, slot.generation + 1, true)
                state.repeats = 4
                return
            }
        }
    }
    fn remove() {
        let last = null
        for slot in slots { if slot.want { last = slot } }
        if !last { return }
        queue_respawn(last, last.generation + 1, false)
        state.repeats = 4
    }
    fn count_down_wreck(index: any, dt: any) {
        let slot = slots[index]
        if slot.wreck_left == null || slot.stage { return }
        slot.wreck_left = slot.wreck_left - dt
        if slot.wreck_left > 0.0 { return }
        slot.wreck_left = null
        respawn_one(index)
    }
    fn check_bounds(slot) {
        if slot.stage || !slot.motion || !slot.motion.owns_motion() { return }
        let y = slot.truck.world_trs().translation[1]
        if y <= lower || y >= upper {
            print("[pickup] slot " + slot.id + " out of bounds at y " + y + ": replacing it")
            queue_respawn(slot, slot.generation + 1, true)
            state.repeats = 4
        }
    }
    fn catch_truck(event) {
        for slot in slots {
            if event.movement_target == slot.truck { check_bounds(slot) }
        }
    }
    let low_box = Zone.cube([220, 100, 120]).enable_events() { name = "sakura_pickup_lower_bound" }
    let high_box = Zone.cube([220, 100, 120]).enable_events() { name = "sakura_pickup_upper_bound" }
    on(low_box, "ZoneEntered", catch_truck)
    on(high_box, "ZoneEntered", catch_truck)

    fn reset_step(slot) {
        if !slot.motion {
            // An empty slot: fill it, or stay empty.
            slot.stage = null
            if slot.want { spawn(slot) }
            return
        }
        if slot.stage == "retire" {
            if slot.rider_hooks { slot.rider_hooks.retire() }
            slot.motion.dispose_replication()
            if slot.cargo && slot.cargo["disconnect"] { slot.cargo.disconnect() }
            if slot.channels { slot.channels.remove_subtree() slot.channels = null }
            slot.truck.set_powered(false)
            slot.motion.reset()
            slot.truck.trs({ translation = [0, 0, 0] rotation_quat_xyzw = [0, 0, 0, 1] scale = [1, 1, 1] })
            slot.stage = "dismount"
        } else if slot.stage == "dismount" {
            // Keep the old anchors available for native rider cleanup at ground level.
            for seat in slot.motion.query_all("#pickup_truck > mountable") {
                if seat["release_rider"] { seat.release_rider() }
                seat.remove_subtree()
            }
            for zone in ["#pickup_bed_cargo_zone", "#pickup_cab_cargo_zone"] {
                for item in slot.truck.query_all(zone + " > transform") {
                    let pose = item.world_trs()
                    item.detach()
                    item.world_trs(pose)
                    if item.shared_mount_changed { item.shared_mount_changed(0) }
                }
            }
            slot.stage = "replace"
        } else if slot.stage == "replace" && !slot.truck.query("#local_root") {
            slot.motion.remove_subtree()
            if slot.want {
                spawn(slot)
            } else {
                slot.motion = null
                slot.truck = null
                slot.cargo = null
                slot.stage = null
            }
        }
    }
    fn tick(dt) {
        for i in range(len(slots)) { count_down_wreck(i, dt) }
        for slot in slots {
            // Also catches a fast mover that skips the box or goes beyond its footprint.
            check_bounds(slot)
            if slot.stage { reset_step(slot) }
        }
        if !state.outgoing || !state.outgoing.ready() { return }
        state.sync_elapsed = state.sync_elapsed + dt
        // Periodically repair a missed burst after any truck has respawned.
        let generations = []
        let active = false
        for i in range(4) {
            let generation = 0
            if i < len(slots) {
                generation = slots[i].generation
                if !slots[i].want { generation = -generation }
            }
            if generation != 0 { active = true }
            generations.push(generation)
        }
        if state.repeats > 0 || (active && state.sync_elapsed >= 2.0) {
            state.outgoing.write({ g0 = generations[0] g1 = generations[1] g2 = generations[2] g3 = generations[3] })
            state.sync_elapsed = 0.0
            if state.repeats > 0 { state.repeats = state.repeats - 1 }
        }
    }
    fn disconnect() {
        for slot in slots {
            if slot.cargo && slot.cargo["disconnect"] { slot.cargo.disconnect() }
            if slot.channels && slot.motion {
                slot.motion.disconnect()
                slot.channels.remove_subtree()
                slot.channels = null
            }
        }
        state.outgoing = null
        state.group = null
        state.address = null
    }
    fn connect(group, address) {
        state.group = group
        state.address = address
        let incoming = socket.subscribe("arena.pickup.respawn").from(address).type(kind)
        state.outgoing = socket.publish("arena.pickup.respawn").to(address).type(kind)
        group.attach(incoming)
        group.attach(state.outgoing)
        for slot in slots { connect_truck(slot) }
        state.repeats = 4
        state.sync_elapsed = 0.0
        on(incoming, "UdpSample", fn(sample) {
            if state.group != group { return }
            let value = sample.value
            let generations = [value.g0, value.g1, value.g2, value.g3]
            for i in range(len(slots)) {
                if i < 4 { queue_respawn(slots[i], Math.abs(generations[i]), generations[i] > 0) }
            }
        })
    }
    let fleet = T {
        name = "sakura_pickup_fleet"
        // The trucks' motion is shared by their Replicated (pickup_truck.mms).
        ReplicationScope {
            name = "sakura_pickup_fleet_shared"
            for slot in slots { slot.frame }
        }
        T.position(44, lower - 100.0, -13) { low_box }
        T.position(44, upper + 100.0, -13) { high_box }
    }
    // hooks: { spawn(truck, chassis) as each truck life starts, retire() as it ends }.
    fn bind_riders_at(index, hooks) {
        let slot = slots[index]
        slot.rider_hooks = hooks
        if slot.motion && !slot.stage { hooks.spawn(slot.truck, slot.motion.query("#pickup_chassis_frame")) }
    }
    fn bind_riders(hooks) { bind_riders_at(0, hooks) }
    // Which slot's truck a node is (a zone event's movement_target), or -1.
    fn truck_index(node) {
        for i in range(len(slots)) { if slots[i].truck && slots[i].truck == node { return i } }
        return -1
    }
    // One slot's truck while it's out and not being replaced, whoever drives
    // it: { truck, chassis }, or null.
    fn truck_at(index) {
        let slot = slots[index]
        if slot.stage || !slot.motion || !slot.truck || !slot.truck.is_alive() { return null }
        return { truck = slot.truck chassis = slot.motion.query("#pickup_chassis_frame") cargo = slot.cargo }
    }
    // Where that truck is (world TRS), or null: for asking every frame.
    fn truck_pose(index) {
        let slot = slots[index]
        if slot.stage || !slot.truck || !slot.truck.is_alive() { return null }
        return slot.truck.world_trs()
    }
    fn available_trucks() {
        let trucks = []
        for slot in slots {
            let truck = slot.truck
            if !slot.stage && slot.motion && truck && slot.motion.owns_motion() && truck.is_alive()
                && !truck.script_driver_active() && !truck.drive_status().mounted {
                trucks.push({ truck = truck chassis = slot.motion.query("#pickup_chassis_frame") })
            }
        }
        return trucks
    }
    fn update_visibility(visible_at) {
        for slot in slots {
            if !slot.truck { continue }
            let drawn = visible_at(slot.truck.world_trs().translation)
            if slot["drawn"] != drawn {
                slot.drawn = drawn
                slot.frame.set_rendered(drawn)
            }
        }
    }
    return { root = fleet tick = tick connect = connect disconnect = disconnect respawn = respawn bind_riders = bind_riders
        truck_index = truck_index respawn_one = respawn_one available_trucks = available_trucks truck_at = truck_at truck_pose = truck_pose slot_count = len(slots)
        update_visibility = update_visibility
        bind_riders_at = bind_riders_at
        add = add remove = remove count = count }
}
