// A spare magazine for the machine pistol (assets/models/bullet_ammo.glb).
// Grab it and push its top into a pistol's handle: the pistol is refilled
// to the magazine's rounds (128) and the magazine is used up. It also fits
// one per thigh slot, beside the rocket booster (avatar_equipment.mms).
import { str } from "types"

let magazine_zone_name = "bullet_magazine_zone"
let magazine_rounds = 128

// The GLB's placement in the magazine's frame (top of the magazine at +Y);
// tune these once the model is in.
let model_position = [0.0, 0.0, 0.0]
let model_rotation = [0.0, 0.0, 0.0]
let model_scale = 1.0
// Beside the rocket booster in a thigh slot (the slot's frame, metres).
let thigh_offset = [0.0, 0.07, 0.0]

export fn bullet_magazine(name: str): any {
    let state = { claimed = false }
    let pickup = Grabbable {}
    let magazine = T {
        name = name
        pickup
        // A hand-sized pickup target, whatever the model's size.
        T.scale(0.05, 0.12, 0.04) {
            Zone.cube([0.5, 0.5, 0.5]) { Raycastable.enabled() }
        }
        T.position(model_position[0], model_position[1], model_position[2])
            .rotation(model_rotation[0], model_rotation[1], model_rotation[2])
            .scale(model_scale, model_scale, model_scale) {
            GLTF.new("assets/models/bullet_ammo.glb") { name = name + "_model" }
        }
    }
    // The end that goes into the handle.
    let probe = T.position(0.0, 0.05, 0.0) {
        Zone.sphere(0.025) {
            name = magazine_zone_name
            Collidable.sensor().movement_target(magazine)
        }
    }
    magazine.attach(probe)
    magazine.rounds = magazine_rounds
    magazine.equipment_kind = "magazine"
    magazine.align_to_equipment_slot = true
    magazine.equipment_offset = thigh_offset
    magazine.claim_magazine = fn() {
        if state.claimed { return false }
        state.claimed = true
        pickup.remove_subtree()
        return true
    }
    return magazine
}

// From a magazine well's ZoneEntered: the magazine whose probe entered,
// claimed so it is used once, or null for anything else.
export fn claim_bullet_magazine(event: any): any {
    let magazine = event.movement_target
    if !magazine || !magazine.claim_magazine { return null }
    if magazine.query("[name='" + magazine_zone_name + "']") != event.other_zone { return null }
    if !magazine.claim_magazine() { return null }
    return magazine
}
