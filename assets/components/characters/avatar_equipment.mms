import { inventory_grid } from "../ui/inventory_grid.mms"

let slot_names = ["equipment_left_thigh", "equipment_right_thigh", "equipment_back", "equipment_head",
    "equipment_left_wrist", "equipment_right_wrist"]
// Frames on the hand bones, for what a peer's player holds
// (shared_grabbable). Shared as base + 4 (left) and base + 5 (right).
let hand_names = ["held_in_left_hand", "held_in_right_hand"]
export let LEFT_HAND_MOUNT = 4
export let RIGHT_HAND_MOUNT = 5
let avatar_attachment_index = 0
// Anything goes on a wrist: it's shrunk to fit (TOP.fit) while it's there.
export let WRIST_SIZE = 0.06
// Several items on one wrist sit in a row across it, this far apart
// (centre, then right, then left, ...), each in its own fit.
let WRIST_SPACING = WRIST_SIZE + 0.012
let WRIST_ROW = [0.0, 1.0, -1.0, 2.0, -2.0]
fn rotate(q, v) {
    let ix = q[3] * v[0] + q[1] * v[2] - q[2] * v[1]
    let iy = q[3] * v[1] + q[2] * v[0] - q[0] * v[2]
    let iz = q[3] * v[2] + q[0] * v[1] - q[1] * v[0]
    let iw = -q[0] * v[0] - q[1] * v[1] - q[2] * v[2]
    return [
        ix * q[3] - iw * q[0] - iy * q[2] + iz * q[1],
        iy * q[3] - iw * q[1] - iz * q[0] + ix * q[2],
        iz * q[3] - iw * q[2] - ix * q[1] + iy * q[0],
    ]
}

// Places an item in a slot as a drop would. A slot holds one item of each
// equipment_kind ("weapon", "rocket", "magazine": a thigh takes one of
// each); items without a kind aren't limited. Items marked
// align_to_equipment_slot take the slot's rest pose, moved by their
// equipment_offset (metres, in the slot's frame) so kinds sit side by side;
// the rest keep their release pose. Returns false when that kind is taken.
// The item goes into holder (the zone, or a wrist's fit). Placing sends the
// DataEvent "EquipmentAdded:<slot>" from the item, and taking it off again
// (its next grab) "EquipmentRemoved:<slot>".
// A fitted holder (a wrist's row) takes the item into a free cell of its
// own (up to five, side by side), at its own size at the cell's origin,
// turned so its front (+Z, a panel's face) faces the slot's +Y: it lies
// face up, its top toward the fingers. The cell's fit centres and shrinks
// it; taking it off gives back its world size from before it went on.
fn place_in_slot(anchor, holder, target, slot, fitted) {
    let pose = target.world_trs()
    let kind = target.equipment_kind
    if kind {
        for item in holder.query_all("transform") {
            if item != target && item.equipment_kind == kind { return false }
        }
    }
    if target.align_to_equipment_slot {
        let rest = anchor.world_trs()
        let at = rest.translation
        if target.equipment_offset {
            let offset = rotate(rest.rotation_quat_xyzw, target.equipment_offset)
            at = [at[0] + offset[0], at[1] + offset[1], at[2] + offset[2]]
        }
        pose = { translation = at rotation_quat_xyzw = rest.rotation_quat_xyzw scale = pose.scale }
    }
    if fitted {
        if !holder.grid.place(target, pose.scale, fn() {
            target.worn_slot = null
            emit_data(target, "EquipmentRemoved:" + slot)
        }) {
            return false
        }
    } else {
        holder.attach(target)
        target.world_trs(pose)
    }
    // Worn: it rides its wearer (fall_respawn leaves it alone).
    target.worn_slot = slot
    emit_data(target, "EquipmentAdded:" + slot)
    // A shared item on a shared slot (share_equipment_slots) tells its peer,
    // which puts it on its copy of this slot at the same local pose.
    if !fitted && holder.shared_mount_id != null && target.shared_mount_changed {
        target.shared_mount_changed(holder.shared_mount_id)
    }
    if !fitted {
        let watch = { listener = null }
        watch.listener = on(target, "GrabStart", fn(event) {
            if event.target != target { return }
            // Already taken off (a shared item clears it as it's grabbed).
            if target.worn_slot != slot {
                watch.listener.remove()
                return
            }
            target.worn_slot = null
            emit_data(target, "EquipmentRemoved:" + slot)
            watch.listener.remove()
        })
    }
    return true
}

// Equipment slots as shared mounts (network/shared_mounts.mms): this model's
// slot i registers as base + i, now if it's loaded and whenever its slots
// are built (on load). Each peer shares its own player's slots and its copy
// of the other player's under the same ids, so a shared item worn in a
// slot (shared_grabbable) rides the same slot on the peer's copy of that
// avatar at the same local pose: the angle it was put on at, or the slot's
// rest pose for items that align to it. Wrist slots (fitted rows) aren't
// shared. The hand frames register too, as base + LEFT_HAND_MOUNT and
// base + RIGHT_HAND_MOUNT.
export fn share_equipment_slots(model, mounts, base) {
    let share = { mounts = mounts base = base }
    model.equipment_share = share
    // The body slots (thighs, back, head), not the wrists.
    for i in range(4) {
        let zone = model.query("[name='" + slot_names[i] + "']")
        if zone { register_slot(zone, share, i) }
    }
    for i in range(2) {
        let frame = model.query("[name='" + hand_names[i] + "']")
        if frame { mounts.register(base + LEFT_HAND_MOUNT + i, frame) }
    }
}
// Under the hand bone, at the bone's own pose. What hangs there can still be
// clicked on a body that isn't clickable.
fn add_hand_frame(model, hand, i) {
    let frame = T { name = hand_names[i] Raycastable.enabled() }
    hand.attach(frame)
    frame.hand_frame = true
    let share = model.equipment_share
    if share { share.mounts.register(share.base + LEFT_HAND_MOUNT + i, frame) }
}
fn register_slot(zone, share, i) {
    let id = share.base + i
    zone.shared_mount_id = id
    share.mounts.register(id, zone)
}

// Each placement is [bone name, local center, local radius, round pitch] in
// the GLB's own units and radians; they follow any scale baked on import.
export fn install_avatar_equipment(model, placements) {
    on(model, "GLTFInitialized", fn(event) {
        for i in range(len(placements)) {
            let placement = placements[i]
            let bone = event.gltf.query("[name='" + placement[0] + "']")
            if bone {
                let k = event.gltf.import_scale()
                let center = [placement[1][0] * k, placement[1][1] * k, placement[1][2] * k]
                let zone = Zone.sphere(placement[2] * k).receive_drops(avatar_attachment_index) {
                    name = slot_names[i]
                }
                let anchor = T.position(center[0], center[1], center[2]).rotation(placement[3], 0, 0) {
                    name = slot_names[i] + "_anchor"
                    // Worn items stay clickable on a body that isn't (a
                    // desktop wearer's, so its mouse ray passes through it).
                    Raycastable.enabled()
                    zone
                }
                bone.attach(anchor)
                zone.equipment_slot = slot_names[i]
                if model.equipment_share { register_slot(zone, model.equipment_share, i) }
                on(zone, "ZoneDropped", fn(drop) { place_in_slot(anchor, zone, drop.target, slot_names[i], false) })
            }
        }
    })
}

export fn install_vroid_equipment(model) {
    install_avatar_equipment(model, [
        ["J_Bip_L_UpperLeg", [0.14, 0.17, 0.0], 0.18, Math.pi / 2.0],
        ["J_Bip_R_UpperLeg", [-0.14, 0.17, 0.0], 0.18, Math.pi / 2.0],
        ["J_Bip_C_UpperChest", [0.0, 0.05, -0.30], 0.23, -1.29],
        ["J_Bip_C_Head", [0.0, 0.24, 0.0], 0.19, -Math.pi / 2.0]
    ])
    install_wrist_slots(model, [
        ["left", "J_Bip_L_Hand", "J_Bip_L_Middle1", "J_Bip_L_Index1", "J_Bip_L_Little1"],
        ["right", "J_Bip_R_Hand", "J_Bip_R_Middle1", "J_Bip_R_Index1", "J_Bip_R_Little1"],
    ])
}

fn normalize(v) {
    let length = Math.sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2])
    if length < 0.000001 { return null }
    return [v[0] / length, v[1] / length, v[2] / length]
}
fn cross(a, b) {
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
// A rotation (xyzw) whose axes are x, y and z (orthonormal, right-handed).
fn basis_quat(x, y, z) {
    let trace = x[0] + y[1] + z[2]
    if trace > 0.0 {
        let s = Math.sqrt(trace + 1.0) * 2.0
        return [(y[2] - z[1]) / s, (z[0] - x[2]) / s, (x[1] - y[0]) / s, 0.25 * s]
    }
    if x[0] > y[1] && x[0] > z[2] {
        let s = Math.sqrt(1.0 + x[0] - y[1] - z[2]) * 2.0
        return [0.25 * s, (y[0] + x[1]) / s, (z[0] + x[2]) / s, (y[2] - z[1]) / s]
    }
    if y[1] > z[2] {
        let s = Math.sqrt(1.0 + y[1] - x[0] - z[2]) * 2.0
        return [(y[0] + x[1]) / s, 0.25 * s, (z[1] + y[2]) / s, (z[0] - x[2]) / s]
    }
    let s = Math.sqrt(1.0 + z[2] - x[0] - y[1]) * 2.0
    return [(z[0] + x[2]) / s, (z[1] + y[2]) / s, 0.25 * s, (x[1] - y[0]) / s]
}

// Wrist slots under each wrist, on the palm side: hands is
// [[side, hand, middle, index, little], ...] with side "left" or "right" and
// bone names (the hand and its middle, index and little finger roots, which
// are the hand's children). The slot is placed in the hand's frame from the
// rest skeleton: its +Y is the palm's normal, so with the palm turned up it
// faces up, and +Z runs back toward the elbow. It sits 3 cm toward the elbow
// and 3.5 cm out from the palm side. It takes anything that can be held and
// shrinks it to fit a WRIST_SIZE cube resting on it (TOP.fit: the item
// itself isn't changed, so it's its own size again once picked up).
export fn install_wrist_slots(model, hands) {
    on(model, "GLTFInitialized", fn(event) {
        for spec in hands {
            let left = spec[0] == "left"
            let hand = event.gltf.query("[name='" + spec[1] + "']")
            if hand {
                if left { add_hand_frame(model, hand, 0) } else { add_hand_frame(model, hand, 1) }
            }
            let middle = event.gltf.query("[name='" + spec[2] + "']")
            let index = event.gltf.query("[name='" + spec[3] + "']")
            let little = event.gltf.query("[name='" + spec[4] + "']")
            if hand && middle && index && little {
                let m = middle.trs().translation
                let i = index.trs().translation
                let l = little.trs().translation
                let forward = normalize(m)
                let across = normalize([i[0] - l[0], i[1] - l[1], i[2] - l[2]])
                if forward && across {
                    // Fingers x (little -> index) is the palm's normal on a left
                    // hand and its back on a right one.
                    let palm = normalize(cross(forward, across))
                    if !left { palm = [-palm[0], -palm[1], -palm[2]] }
                    let back = [-forward[0], -forward[1], -forward[2]]
                    let side = normalize(cross(palm, back))
                    let up = cross(back, side)
                    let name = "equipment_" + spec[0] + "_wrist"
                    let zone = Zone.sphere(0.06).receive_drops(avatar_attachment_index) { name = name }
                    let grid = inventory_grid(name + "_items", WRIST_SIZE, WRIST_ROW, WRIST_SPACING)
                    let items = grid.root
                    items.grid = grid
                    let anchor = T { name = name + "_anchor" Raycastable.enabled() zone items }
                    hand.attach(anchor)
                    anchor.trs({
                        translation = [back[0] * 0.03 + up[0] * 0.035, back[1] * 0.03 + up[1] * 0.035, back[2] * 0.03 + up[2] * 0.035]
                        rotation_quat_xyzw = basis_quat(side, up, back)
                        scale = [1.0, 1.0, 1.0]
                    })
                    on(zone, "ZoneDropped", fn(drop) { place_in_slot(anchor, items, drop.target, name, true) })
                }
            }
        }
    })
}

// Puts item in a named slot (for example "equipment_left_thigh") without a
// drop, as an NPC equipping itself does. False before the model has loaded
// or when the slot is taken.
export fn mount_equipment(root, slot, item) {
    let anchor = root.query("[name='" + slot + "_anchor']")
    if !anchor { return false }
    let zone = anchor.query("[name='" + slot + "']")
    if !zone { return false }
    // Wrists hold their items in a fit beside the zone.
    let holder = anchor.query("[name='" + slot + "_items']")
    if !holder { return place_in_slot(anchor, zone, item, slot, false) }
    return place_in_slot(anchor, holder, item, slot, true)
}

export fn detach_avatar_equipment(root) {
    for name in hand_names {
        for item in root.query_all("[name='" + name + "'] > transform") {
            let pose = item.world_trs()
            item.detach()
            item.world_trs(pose)
        }
    }
    for name in slot_names {
        let items = root.query_all("[name='" + name + "'] > transform")
        for item in items {
            let pose = item.world_trs()
            item.detach()
            item.worn_slot = null
            item.world_trs(pose)
        }
        // Wrist items get their own size back as they come off.
        let holder = root.query("[name='" + name + "_items']")
        if holder && holder.grid {
            for item in holder.grid.items() {
                let pose = item.world_trs()
                item.detach()
                item.worn_slot = null
                if item.leave_inventory { item.leave_inventory(pose) } else { item.world_trs(pose) }
            }
        }
    }
}
