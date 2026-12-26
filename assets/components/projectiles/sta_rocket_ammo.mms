import { loose_rocket_exhaust } from "./rocket_exhaust.mms"
import { rocket_blast, sta_rocket_damage } from "./rocket_explosion.mms"

let ammo_zone_name = "sta_rocket_ammo_zone"

// Any round explodes when shot, on a shelf or carried: a machine pistol's
// single shot does 3.0 (2.0 in bursts, machine-pistol.mms), so the fourth
// sets one off, where a rocket in flight takes one hit (rocket.mms). A bit
// more than one rocket's blast (sta_rocket_damage), so a single near miss
// doesn't empty a cabinet; a second does. Shot rounds call on_consumed, so
// a shelf's restocks.
let round_health = 10.0
// Rounds that go together (a cabinet's) go off one after another, this far
// apart: each blast is a sound, a flash and a cut of the world around it.
let CHAIN_SECONDS = 0.09
let detonation = { listeners = [] waiting = [] wait = 0.0 tick = null }

// Scenes add their blast rules (player splash, NPCs): callback(point, fast).
export fn on_sta_round_detonated(callback) {
    detonation.listeners.push(callback)
}

fn set_off(detonate: any) {
    if detonation.wait > 0.0 {
        detonation.waiting.push(detonate)
        return
    }
    detonation.wait = CHAIN_SECONDS
    if !detonation.tick {
        detonation.tick = on(world, "FrameTick", fn(event) {
            detonation.wait = detonation.wait - event.dt_sec
            if detonation.wait > 0.0 { return }
            if len(detonation.waiting) == 0 {
                detonation.tick.bypass(true)
                return
            }
            let next = detonation.waiting[0]
            let rest = []
            for i in range(len(detonation.waiting)) { if i > 0 { rest.push(detonation.waiting[i]) } }
            detonation.waiting = rest
            detonation.wait = CHAIN_SECONDS
            next()
        })
    }
    detonation.tick.bypass(false)
    detonate()
}

fn sta_rocket_model(fast) {
    let mesh = GLTF("assets/models/STA_rocket_bullet.glb") {}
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
        // Waiting its turn, it may have been loaded or taken away.
        if state.claimed || !round.is_alive() { return }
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
    let integrity = Integrity.max(round_health).reach(0.05).threshold("detonate", 0.0) { name = name + "_integrity" }
    round.attach(integrity)
    state.integrity = integrity
    on(integrity, "DataEvent", fn(event) { if event == "detonate" { set_off(detonate) } })
    round.align_to_equipment_slot = true
    round.equipment_kind = "rocket"
    round.activate = fn(mode) {
        if state.claimed { return }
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
