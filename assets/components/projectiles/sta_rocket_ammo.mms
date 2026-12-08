import { loose_rocket_exhaust } from "./rocket_exhaust.mms"
import { rocket_blast, sta_rocket_damage } from "./rocket_explosion.mms"
import { shared_events } from "../network/shared_events.mms"

let ammo_zone_name = "sta_rocket_ammo_zone"

// Handled rounds explode when shot: a machine pistol's single shot does 3.0
// (2.0 in bursts, laser-machine-pistol.mms), so three single shots set one off. A round is inert until it is first grabbed, worn in
// an equipment slot or burned as a booster, and live from then on, even
// after it is put back down. Stored ammo (cabinets, the truck's pile) never
// goes up, but any Damage counts on a live round, blasts included.
let round_health = 9.0
let detonation = { listeners = [] }
// Arming syncs by round name: every peer builds the same rounds under the
// same names (cabinet and pile labels must be unique in the scene).
let arming = { share = null armed = [] }

// Scenes add their blast rules (player splash, NPCs): callback(point, fast).
export fn on_sta_round_detonated(callback) {
    detonation.listeners.push(callback)
}

// Shares arming with the peer; connect and disconnect it with the scene's
// peer lifecycle. On connect, every round armed so far is sent again.
export fn share_sta_round_arming(socket) {
    let events = shared_events({ socket = socket name = "sta.rounds.armed" apply = fn(name) {
        let round = query("[name='" + name + "']")
        if round && round.arm { round.arm(true) }
    } })
    arming.share = events
    fn connect(group, address) {
        events.connect(group, address)
        for name in arming.armed { events.send(name) }
    }
    return { connect = connect disconnect = events.disconnect }
}

fn sta_rocket_model(fast) {
    let mesh = GLTF.new("assets/models/STA_rocket_bullet.glb") {}
    let state = { fast = fast renderables = [] }
    fn tint() {
        let color = [0.90, 0.32, 0.32, 1.0]
        // The untextured GLB uses a white base color for its silver finish.
        if state.fast { color = [1.0, 1.0, 1.0, 1.0] }
        for part in state.renderables { part.set_color(color) }
    }
    on(mesh, "GLTFInitialized", fn(event) {
        state.renderables = event.gltf.query_all("renderable")
        tint()
    })
    let model = T {
        name = "sta_rocket_model"
        T.position(0.191356, -1.507589, -0.111893) {
            mesh
        }
    }
    model.set_fast = fn(value) {
        state.fast = value
        tint()
    }
    return model
}

export fn sta_rocket_body(name, fast) {
    let round = T { name = name sta_rocket_model(fast) }
    round.fast = fast == true
    return round
}

export fn sta_rocket_ammo(name, fast) {
    let state = { claimed = false exhaust = null integrity = null }
    // Small: a round also fits a wrist slot (avatar_equipment.mms).
    let pickup = Grabbable.attachment_index(-1) {}
    let pickup_target = Raycastable.enabled()
    let round = T {
        name = name
        pickup
        pickup_target
        sta_rocket_model(fast)
    }
    round.fast = fast == true
    let probe = T.position(0.0, 0.0, -0.11) {
        Zone.sphere(0.035) {
            name = ammo_zone_name
            Collidable.sensor().movement_target(round)
        }
    }
    round.attach(probe)
    fn detonate() {
        if state.claimed { return }
        state.claimed = true
        if round["on_consumed"] { round.on_consumed() }
        // Read everything before the round is gone.
        let pose = round.world_trs()
        let fast = round.fast
        round.deactivate()
        round.remove_subtree()
        rocket_blast(pose.translation, sta_rocket_damage(fast), pose.rotation_quat_xyzw)
        for listener in detonation.listeners { listener(pose.translation, fast) }
    }
    // One-way: once live, a round stays live. from_peer: armed by the peer's
    // message, so it isn't sent back.
    fn arm(from_peer) {
        if state.claimed || state.integrity { return }
        arming.armed.push(name)
        if from_peer != true && arming.share { arming.share.send(name) }
        let integrity = Integrity.max(round_health).reach(0.05).threshold("detonate", 0.0) { name = name + "_integrity" }
        round.attach(integrity)
        state.integrity = integrity
        on(integrity, "DataEvent", fn(event) { if event == "detonate" { detonate() } })
    }
    on(round, "GrabStart", fn(event) { if event.target == round { arm() } })
    round.arm = arm
    round.align_to_equipment_slot = true
    round.equipment_kind = "rocket"
    round.activate = fn(mode) {
        if state.claimed { return }
        arm()
        if !state.exhaust { state.exhaust = loose_rocket_exhaust(round) }
        state.exhaust.activate(mode)
    }
    round.deactivate = fn() {
        if state.exhaust { state.exhaust.deactivate() }
    }
    round.claim_sta_round = fn() {
        if state.claimed { return false }
        round.deactivate()
        state.claimed = true
        if round["on_consumed"] { round.on_consumed() }
        pickup.remove_subtree()
        pickup_target.remove_subtree()
        probe.remove_subtree()
        if state.integrity { state.integrity.remove_subtree() state.integrity = null }
        return true
    }
    return round
}

export fn claim_sta_rocket_ammo(event) {
    let round = event.movement_target
    if round.query("[name='" + ammo_zone_name + "']") != event.other_zone { return null }
    if !round.claim_sta_round() { return null }
    return round
}
