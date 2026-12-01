import { loose_rocket_exhaust } from "./rocket_exhaust.mms"

let ammo_zone_name = "sta_rocket_ammo_zone"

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
    let state = { claimed = false exhaust = null }
    let pickup = Grabbable {}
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
    round.align_to_equipment_slot = true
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
        pickup.remove_subtree()
        pickup_target.remove_subtree()
        probe.remove_subtree()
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
