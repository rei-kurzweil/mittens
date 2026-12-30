import { sakura_rooftop_paths } from "../buildings/sakura_rooftop_link.mms"
import { mitten_antagonist } from "../characters/target_combat.mms"
import { taken_weapons } from "../characters/taken_weapons.mms"
import { npc_target_switch, shared_npc } from "../network/npc_replication.mms"
import { npc_mitten } from "../characters/npc_mitten/npc_mitten.mms"
import { PLASMA_HEALTH, PLASMA_SHIELD } from "../projectiles/plasma_bolt.mms"

let MAX_MITTENS = 4
let WEAPONS = ["pistol", "plasma"]
// Plasma bolt hits (plasma_hit) reach this far.
let PLASMA_RADIUS = 0.8

// options.route: ground points ([x, y, z], looping) the driver takes the truck
// around; without it the truck stays parked, only turning to face a player.
// forward_input(kind, event) passes triggers to guns taken off downed Mittens.
export fn sakura_mitten_squad(options) {
    let base = options.base
    let parking = options.parking
    let host = options.host
    let paths = null
    if host { paths = sakura_rooftop_paths(options.layout) }
    let state = { slots = [] connected = false slow = 0.0 count = 0 readout = null }
    let gunner = {
        chassis = null damage = null seat = [0.0, 0.60, 1.70] door = [0.0, 0.0, 3.35]
        ground_y = options.ground_y board_enabled = false
    }
    let driver = {
        truck = null chassis = null seat = [-0.33, 0.20, 0.30] door = [-1.95, 0.0, -0.25]
        ground_y = options.ground_y claim_driver = true route = options["route"]
        turn_bounds = { min_x = parking[0] - 21.0 max_x = parking[0] + 17.0 min_z = parking[1] - 3.0 max_z = 3.0 }
        on_seated = fn(seated) { gunner.board_enabled = seated }
        // A Mitten on foot can't catch a moving truck.
        wait_for_rider = fn() -> bool {
            let rider = state.slots[2].current
            return rider != null && rider.alive() && !rider.seated()
        }
    }

    let root = T { name = "sakura_twilight_mitten_squad" }
    // Guns players took off downed Mittens.
    let taken = taken_weapons(root)
    fn pistol_hit(hit: any) {
        for slot in state.slots {
            if slot.current { slot.current.pistol_hit(hit) }
            if !host { slot.link.pistol_hit(hit) }
        }
    }
    // A plasma bolt's hit: a Mitten whose body is within PLASMA_RADIUS
    // takes PLASMA_HEALTH (a pistol hit is 1), or PLASMA_SHIELD off a
    // charged shield. The client reports its hits on puppets to the host.
    fn plasma_hit(point: any) {
        for slot in state.slots {
            if slot.current {
                let c = slot.current.center()
                let d = [point[0] - c[0], point[1] - c[1], point[2] - c[2]]
                if d[0] * d[0] + d[1] * d[1] + d[2] * d[2] < PLASMA_RADIUS * PLASMA_RADIUS {
                    slot.current.take_damage(PLASMA_HEALTH, PLASMA_SHIELD)
                }
            }
            if !host { slot.link.area_hit(point, PLASMA_RADIUS, PLASMA_HEALTH, PLASMA_SHIELD) }
        }
    }
    // Everyone out of a truck that no longer drives.
    fn leave_dead_truck() {
        if !driver.truck || driver.truck.damage.drivable() { return }
        for index in [2, 1] {
            let target = state.slots[index].current
            if target && target.seated() { target.leave_vehicle() }
        }
    }

    fn occupied(slot) {
        if host { return slot.current != null }
        if slot.pending != null { return slot.pending }
        return slot.present
    }
    fn update_count() {
        let count = 0
        for slot in state.slots { if occupied(slot) { count = count + 1 } }
        state.count = count
        if state.readout { state.readout.set_text("Add Mitten " + count + "/" + MAX_MITTENS) }
    }
    fn spawn_one(slot) {
        if slot.current { return }
        slot.spawns = slot.spawns + 1
        let target_options = {
            prefix = slot.name avatar = "mitten" use_xr = true use_desktop = false
            position = slot.position yaw = Math.pi strafe = 0.0
            combat = mitten_antagonist player_alive = slot.aim.alive
            health_view = options.health_view player = slot.aim.root on_damage = options.on_damage
            on_player_hit = slot.aim.hit world_damage = false
            weapon_name = slot.name + "_pistol_" + slot.spawns
            // Every other Mitten carries a plasma rifle.
            weapon = WEAPONS[slot.index % 2]
            on_weapon_taken = taken.keep
            on_taken_weapon_hit = fn(hit, kind) {
                if kind == "plasma" { plasma_hit(hit.hit_point) } else { pistol_hit(hit) }
            }
            // Downed ones fall as ragdolls, which players can pick up.
            ragdoll = fn() { return true }
            on_shot = fn(pose, mode) { slot.link.shot(pose, mode) }
            on_lie_down = fn(kind) { slot.link.down(kind) }
            on_respawn = fn() { slot.link.respawned() }
        }
        if slot.ride {
            target_options.vehicle = slot.ride
            target_options.yaw = 0.0
        } else {
            target_options.patrol = paths.bridge
            if slot.index == 3 { target_options.patrol = paths.ramp }
        }
        let target = npc_mitten(target_options)
        target.root
        slot.current = target
        slot.aim.start()
        let pose = target.root.world_trs()
        slot.link.spawned_at(pose.translation, pose.rotation_quat_xyzw)
        update_count()
    }
    fn remove_one(slot) {
        if !slot.current { return }
        slot.current.remove()
        slot.current = null
        slot.link.removed()
        update_count()
    }
    fn make_slot(index, position, ride) {
        let name = "sakura_twilight_mitten"
        if index > 0 { name = name + "_" + (index + 1) }
        let slot = { index = index name = name position = position ride = ride current = null
            spawns = 0 aim = null link = null present = false pending = null }
        if host {
            slot.aim = npc_target_switch(name + "_aim", options.players, fn() {
                if slot.current { return slot.current.center() }
                return null
            })
        }
        slot.link = shared_npc({
            socket = options.socket name = "mitten." + index host = host pump = false
            prefix = name avatar = "mitten" position = position
            health_view = options.health_view on_damage = options.on_damage
            current = fn() { return slot.current }
            // Preserve the role thresholds even if the requests arrive out of order.
            spawn = fn() { for i in range(slot.index + 1) { spawn_one(state.slots[i]) } }
            remove = fn() {
                for i in range(MAX_MITTENS - slot.index) { remove_one(state.slots[MAX_MITTENS - i - 1]) }
            }
            on_present = fn(present) {
                slot.present = present
                if slot.pending == present { slot.pending = null }
                update_count()
            }
        })
        return slot
    }
    state.slots.push(make_slot(0, [base[0] + 2.5, base[1], base[2] + 2.0], null))
    state.slots.push(make_slot(1, [parking[0], options.ground_y, parking[1] - 2.5], driver))
    state.slots.push(make_slot(2, [parking[0] - 4.0, options.ground_y, parking[1]], gunner))
    state.slots.push(make_slot(3, [base[0] - 4.5, base[1], base[2] - 2.5], null))
    if paths { root.attach(paths.root) }
    for slot in state.slots {
        if slot.aim { root.attach(slot.aim.root) }
        root.attach(slot.link.root)
    }
    if host {
        options.pickups.bind_riders({
            spawn = fn(truck, chassis) {
                driver.truck = truck
                driver.chassis = chassis
                gunner.chassis = chassis
                gunner.damage = truck.damage
            }
            retire = fn() {
                for index in [2, 1] {
                    let target = state.slots[index].current
                    if target { target.leave_vehicle() }
                }
                driver.chassis = null
                gunner.chassis = null
            }
        })
    }
    fn press(wanted) {
        if !host && !state.connected { return }
        for i in range(MAX_MITTENS) {
            let slot = state.slots[i]
            if !wanted { slot = state.slots[MAX_MITTENS - i - 1] }
            if occupied(slot) == wanted { continue }
            if host {
                if wanted { spawn_one(slot) } else { remove_one(slot) }
            } else {
                slot.pending = wanted
                slot.link.request(wanted)
                update_count()
            }
            return
        }
    }
    fn disconnect() {
        state.connected = false
        for slot in state.slots {
            slot.pending = null
            slot.link.disconnect()
        }
        update_count()
    }
    return {
        root = root press = press
        bind_readout = fn(text) { state.readout = text update_count() }
        pistol_hit = pistol_hit plasma_hit = plasma_hit forward_input = taken.forward_input
        rocket_splash = fn(point) {
            for slot in state.slots { if slot.current { slot.current.rocket_splash(point) } }
        }
        connect = fn(group, address) {
            disconnect()
            for slot in state.slots { slot.link.connect(group, address) }
            state.connected = true
            state.slow = 0.0
        }
        disconnect = disconnect
        tick = fn(dt) {
            if !state.connected && state.count == 0 { return }
            if host { leave_dead_truck() }
            let slow = false
            if state.connected {
                state.slow = state.slow + dt
                slow = state.slow >= 1.0
                if slow { state.slow = 0.0 }
            }
            for slot in state.slots {
                if slot.current { slot.aim.pulse(dt) }
                if state.connected { slot.link.pulse(dt, slow) }
            }
        }
    }
}
