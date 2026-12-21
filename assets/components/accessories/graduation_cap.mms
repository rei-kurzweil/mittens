import { anime_surface } from "../materials/anime_surface.mms"

// A graduation cap (mortarboard) to wear on the head's equipment slot: a
// black skullcap with a gold band round its foot, a square board on top, a
// gold button in the middle and a gold cord from it to the board's edge,
// hanging down to a tassel (a cone). The cord is a skinned tube on a chain
// of four joints (automatic weights), static for now; secondary motion can
// go on the chain later.
//
// Built upright (+Y up, its front +Z, the origin at the skullcap's foot).
// Worn, it takes the head slot's rest pose (align_to_equipment_slot), whose
// frame is the head bone's turned a quarter about X (its +Z is the head's
// up, its -Y the face's direction), so the cap's fit turns it upright on
// the head while worn and back again when it's taken off. WORN_DROP sinks
// it onto the head (the slot sits about at its crown).
let SKULL_RADIUS = 0.098
let SKULL_HEIGHT = 0.075
let BAND_HEIGHT = 0.016
let BOARD = 0.27
let BOARD_THICKNESS = 0.012
let CORD_RADIUS = 0.0035
let CORD_DROP = 0.12
let TASSEL_LENGTH = 0.06
let WORN_DROP = 0.07
let WORN_TILT = 0.12

export fn graduation_cap(name: str) -> any {
    if name == null { name = "graduation_cap" }
    let material = anime_surface()
    let black = [0.05, 0.05, 0.06]
    let gold = [0.95, 0.74, 0.20]
    let board_y = SKULL_HEIGHT + BOARD_THICKNESS / 2.0
    let top = SKULL_HEIGHT + BOARD_THICKNESS
    let button_height = 0.008
    let cord_y = top + button_height
    let edge = BOARD / 2.0

    // The cord: three short pieces along the board to its edge, three down
    // from it, and the tassel, all weighted to the joint chain below.
    let along = edge / 3.0
    let down = CORD_DROP / 3.0
    let cord = T {
        name = name + "_cord"
        for i in range(3) {
            T.position(i * along, cord_y, 0.0).rotation(0.0, 0.0, -Math.pi / 2.0) {
                R.cylinder(CORD_RADIUS, along, 8) { material C.rgba(gold[0], gold[1], gold[2], 1.0) Raycastable.disabled() }
            }
            T.position(edge, cord_y - (i + 1) * down, 0.0) {
                R.cylinder(CORD_RADIUS, down, 8) { material C.rgba(gold[0], gold[1], gold[2], 1.0) Raycastable.disabled() }
            }
        }
        // Tip up at the cord's end, flaring down.
        T.position(edge, cord_y - CORD_DROP - TASSEL_LENGTH / 2.0, 0.0).rotation(-Math.pi / 2.0, 0.0, 0.0)
            .scale(0.028, 0.028, TASSEL_LENGTH) {
            R.cone() { material C.rgba(gold[0], gold[1], gold[2], 1.0) Raycastable.disabled() }
        }
    }
    let root_joint = T.position(0.0, cord_y, 0.0) { name = name + "_cord_joint_0" Joint {} }
    let edge_joint = T.position(edge, 0.0, 0.0) { name = name + "_cord_joint_1" Joint {} }
    let middle_joint = T.position(0.0, -CORD_DROP / 2.0, 0.0) { name = name + "_cord_joint_2" Joint {} }
    let end_joint = T.position(0.0, -CORD_DROP / 2.0, 0.0) { name = name + "_cord_joint_3" Joint {} }
    root_joint.attach(edge_joint)
    edge_joint.attach(middle_joint)
    middle_joint.attach(end_joint)
    let armature = Armature.joints(root_joint).give_automatic_weights() {
        name = name + "_cord_armature"
        cord
    }

    let fit = T {
        name = name + "_fit"
        // The skullcap, its gold band and the board (the grab surface).
        R.cylinder(SKULL_RADIUS, SKULL_HEIGHT, 24) { material C.rgba(black[0], black[1], black[2], 1.0) Raycastable.disabled() }
        R.cylinder(SKULL_RADIUS + 0.003, BAND_HEIGHT, 24) { material C.rgba(gold[0], gold[1], gold[2], 1.0) Raycastable.disabled() }
        T.position(0.0, board_y, 0.0).scale(BOARD, BOARD_THICKNESS, BOARD) {
            R.cube() { material C.rgba(black[0], black[1], black[2], 1.0) Raycastable.enabled() }
        }
        T.position(0.0, top, 0.0) {
            R.cylinder(0.012, button_height, 12) { material C.rgba(gold[0], gold[1], gold[2], 1.0) Raycastable.disabled() }
        }
        root_joint
        armature
    }
    let cap = T {
        name = name
        fit
        Grabbable {}
    }
    cap.equipment_kind = "hat"
    cap.align_to_equipment_slot = true
    fn set_worn(worn: bool) {
        if worn {
            // Upright on the head: the slot's +Z is up, its -Y forward.
            fit.update_transform([0.0, 0.0, -WORN_DROP], [Math.pi / 2.0 - WORN_TILT, 0.0, 0.0], [1.0, 1.0, 1.0])
        } else {
            fit.update_transform([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0])
        }
    }
    on(cap, "DataEvent", fn(event) {
        if event == "EquipmentAdded:equipment_head" { set_worn(true) }
        if event == "EquipmentRemoved:equipment_head" { set_worn(false) }
    })
    return cap
}
