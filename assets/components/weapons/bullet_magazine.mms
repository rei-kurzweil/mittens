// A spare magazine for the machine pistol (assets/models/bullet_ammo.glb).
// Grab it and push its top into a pistol's handle: the pistol is refilled
// to the magazine's rounds (128) and the magazine is used up. It also fits
// one per thigh slot, beside the rocket booster (avatar_equipment.mms).
// ammo_magazine(name, kind, rounds) builds the same pickup for another
// weapon (plasma_rifle_ammo.mms); a well only accepts its own kind.
import { f32, str } from "types"

let magazine_zone_name = "bullet_magazine_zone"
export let AMMO_PICKUP_MARKER: str = "ammo_pickup"
let magazine_rounds = 128

// The GLB's placement in the magazine's frame (top of the magazine at +Y).
// The model is about 0.91 units tall (Y -0.53 to 0.38) with its cap at +Y,
// so at the machine pistol's model scale (0.085) it is 7.8 cm tall and
// 2.9 cm across; the offset centres it on the origin.
let model_scale = 0.085
let model_position = [0.0, 0.075 * 0.085, 0.0]
let model_rotation = [0.0, 0.0, 0.0]
// Beside the rocket booster in a thigh slot (the slot's frame, metres).
let thigh_offset = [0.0, 0.07, 0.0]

export fn bullet_magazine(name: str) -> any {
    return ammo_magazine(name, "bullet", magazine_rounds)
}

export fn ammo_magazine(name: str, kind: str, rounds: f32) -> any {
    let state = { claimed = false }
    let pickup = Grabbable {}
    let magazine = T {
        name = name
        pickup
        // A pickup target a little larger than the model, easy to grab.
        T.scale(0.05, 0.10, 0.05) {
            Zone.cube([0.5, 0.5, 0.5]) { Raycastable.enabled() }
        }
        T.position(model_position[0], model_position[1], model_position[2])
            .rotation(model_rotation[0], model_rotation[1], model_rotation[2])
            .scale(model_scale, model_scale, model_scale) {
            GLTF.new("assets/models/bullet_ammo.glb") { name = name + "_model" }
        }
    }
    // The end that goes into the handle (the cap, 3.9 cm up).
    let probe = T.position(0.0, 0.035, 0.0) {
        Zone.sphere(0.025) {
            name = magazine_zone_name
            Collidable.sensor().movement_target(magazine)
        }
    }
    magazine.attach(probe)
    magazine.rounds = rounds
    magazine.ammo_kind = kind
    magazine.equipment_kind = "magazine"
    magazine.align_to_equipment_slot = true
    magazine.equipment_offset = thigh_offset
    magazine.claim_magazine = fn() {
        if state.claimed { return false }
        state.claimed = true
        pickup.remove_subtree()
        if magazine["on_consumed"] { magazine.on_consumed() }
        return true
    }
    magazine.claimed = fn() { return state.claimed }
    // NPCs find loose ammo by this marker (mitten_ammo_supply.mms).
    let marker = T { name = AMMO_PICKUP_MARKER }
    marker.pickup = magazine
    magazine.attach(marker)
    return magazine
}

// From a magazine well's ZoneEntered: the magazine of `kind` whose probe
// entered, claimed so it is used once, or null for anything else.
export fn claim_magazine(event: any, kind: str) -> any {
    let magazine = event.movement_target
    if !magazine || !magazine.claim_magazine || magazine.ammo_kind != kind { return null }
    if magazine.query("[name='" + magazine_zone_name + "']") != event.other_zone { return null }
    if !magazine.claim_magazine() { return null }
    return magazine
}

export fn claim_bullet_magazine(event: any) -> any {
    return claim_magazine(event, "bullet")
}
