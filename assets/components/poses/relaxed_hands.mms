// A relaxed hand for bodies whose hands aren't tracked (a desktop player, a
// peer, an NPC): without OpenXR the fingers otherwise keep the model's bind
// pose, straight and pressed together. Each finger curls a little more than
// the one before it (index least, little most), fanning slightly apart, and
// the hand turns about the forearm so the palm faces the body.
//
// VRoid (J_Bip) rigs, the same joint convention as controller_hand_curls and
// pistol_grip: fingers extend along local +Y, flex toward local -Z. Bones a
// rig lacks (Miku's) are skipped. Apply once the GLTF has spawned:
//   on(model, "GLTFInitialized", fn(event) { relaxed_hands(event.gltf) })
// A tracked hand or a controller's curls replace the finger rotations.

let PHALANX_ANGLES = [1.05, 1.25, 0.75]
// Curl (fraction of a full fist) and spread (radians about the finger's
// local Z, away from the middle finger) per finger.
let FINGERS = [
    { name = "Index" curl = 0.16 spread = 0.10 },
    { name = "Middle" curl = 0.22 spread = 0.0 },
    { name = "Ring" curl = 0.30 spread = -0.08 },
    { name = "Little" curl = 0.40 spread = -0.16 },
]
// Turn of each hand about the forearm's length that brings the palm from
// facing forward to facing the body, mirrored for the right side.
// rest_relative_rotation turns a bone in its parent's frame, so this turns
// the hand bone about the forearm's local +Y (turning the forearm itself
// would swing it about the upper arm). A first guess, not yet checked on a
// model: flip the sign if palms turn outward, and change the size if they
// turn too little or too far.
let FOREARM_TWIST = 1.2

fn relax_finger(model, prefix, finger, mirror) {
    let segments = ["1", "2", "3"]
    for i in range(3) {
        let bone = model.query("[name='" + prefix + finger.name + segments[i] + "']")
        if bone {
            let spread = 0.0
            if i == 0 { spread = finger.spread * mirror }
            bone.rest_relative_rotation([-PHALANX_ANGLES[i] * finger.curl, 0.0, spread])
        }
    }
}

export fn relaxed_hand(model, side) {
    let prefix = "J_Bip_R_"
    let mirror = -1.0
    if side == "Left" {
        prefix = "J_Bip_L_"
        mirror = 1.0
    }
    for finger in FINGERS { relax_finger(model, prefix, finger, mirror) }
    let hand = model.query("[name='" + prefix + "Hand']")
    if hand { hand.rest_relative_rotation([0.0, FOREARM_TWIST * mirror, 0.0]) }
}

export fn relaxed_hands(model) {
    relaxed_hand(model, "Left")
    relaxed_hand(model, "Right")
}
