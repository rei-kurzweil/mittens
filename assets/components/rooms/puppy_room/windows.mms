import { gaussian_glow_material, glow_ray_material } from "../../materials/glow_splat.mms"
import { sun_rays } from "../../sun_rays.mms"
import { box_mesh, box_solid } from "./shell.mms"

// The puppy room's three windows in the far wall: white casings and sills,
// a plus of wood splitting each into four panes, and golden light.
//
// - Each pane pours a Gaussian god ray into the room: LAYERS glow
//   rectangles, the first behind the wooden plus (so the plus cuts it) and
//   each further one further in, larger, lower and fainter. 3 windows x 4
//   panes x 5 layers = 60 halos sharing one material: one instanced draw.
// - The light lands on the door wall across the room as four soft golden
//   rectangles per window, one per pane, fanned a little outward and lower
//   (Gaussian halos flat on the wall: spot cones are round, and with no
//   shadows nothing else would split them by the plus). The middle window's
//   fall in the doorway: that light leaves through the door (door.mms).
// - Shafts from each pane to its patch: RAYS gaussian rays (sun_rays.mms,
//   10 times longer than wide) from random points on the pane, spreading a
//   little as they cross the room and dimming toward the wall. 3 x 4 x RAYS
//   share one material: one more instanced draw. Off unless SHOW_RAYS.
// - Each window has one spot light along the same path, for whatever stands
//   in the beam; its reach ends just short of the door wall, so it leaves no
//   round patch there and nothing reaches the hall. And a short warm fill
//   for the floor and sill in front of it.
//
// The openings stay open (the glow washes out the view); a collider fills
// each. layout: see puppy_room.mms. Returns { root }.

let LAYERS = 5
// Each layer 0.55 times as bright as the one before it, all at 75% (from
// 0.85 at the first until 2026-12-10).
let LAYER_ALPHA = [0.64, 0.35, 0.20, 0.11, 0.06]
// How far apart the layers in the room stand along the ray (0.22 until
// 2026-12-10).
let LAYER_STEP = 0.11
let WOOD = [0.78, 0.56, 0.34]
let TRIM = [0.98, 0.95, 0.93]
let BAR = 0.06
let FRAME = 0.035
let GOLD = [1.0, 0.84, 0.52]
let PEACH = [1.0, 0.78, 0.60]
// Wall patches: a pane's patch is the pane scaled by PATCH_SPREAD about the
// wall's centre line, PATCH_DROP lower, its edge PATCH_SOFTNESS m soft.
let PATCH_SPREAD = 1.15
let PATCH_DROP = 0.35
let PATCH_SOFTNESS = 0.14
let PATCH_ALPHA = 0.42
// Shafts: per pane, rays RAY_LENGTH long, centred from RAY_NEAR m out to
// RAY_NEAR short of the wall, within RAY_SPREAD radians of the pane's aim.
// Set true to draw the shafts.
let SHOW_RAYS = false
let RAYS = 8
let RAY_LENGTH = 1.8
let RAY_NEAR = 0.9
let RAY_SPREAD = [0.05, 0.04]
let RAY_ALPHA = 0.22
let RAY_FADE = 0.45
// 0: even rays fanning cleanly by where they start; 1: scattered.
let RAY_RANDOMNESS = 1.0
// Share of rays starting on the pane's edge rather than across it.
let RAY_OUTLINE = 0.0
// Beam lights: their range ends BEAM_GAP short of the door wall.
let BEAM_INTENSITY = 8.0
let BEAM_GAP = 0.2
let BEAM_ANGLE = 0.17
let BEAM_SOFTNESS = 0.7

export fn puppy_room_windows(layout, material) {
    let glow = gaussian_glow_material(1.6)
    let r = layout.room
    let inner_z = r[2]
    let outer_z = r[2] - layout.wall
    let half = layout.window_width / 2.0
    let sill = layout.sill
    let top = layout.window_top
    let mid = (sill + top) / 2.0
    let frames = []
    let wood = []
    let solids = []
    let panes = []
    for x in layout.windows {
        // Casing on the room side, and the sill.
        frames.push([[x - half - 0.07, sill - 0.02, inner_z], [x - half, top + 0.07, inner_z + 0.02]])
        frames.push([[x + half, sill - 0.02, inner_z], [x + half + 0.07, top + 0.07, inner_z + 0.02]])
        frames.push([[x - half - 0.07, top, inner_z], [x + half + 0.07, top + 0.07, inner_z + 0.02]])
        frames.push([[x - half - 0.1, sill - 0.05, outer_z], [x + half + 0.1, sill, inner_z + 0.12]])
        // The frame inside the opening and the plus, set in the wall.
        let z0 = outer_z + 0.03
        let z1 = outer_z + 0.08
        wood.push([[x - half, sill, z0], [x - half + FRAME, top, z1]])
        wood.push([[x + half - FRAME, sill, z0], [x + half, top, z1]])
        wood.push([[x - half, top - FRAME, z0], [x + half, top, z1]])
        wood.push([[x - half, sill, z0], [x + half, sill + FRAME, z1]])
        wood.push([[x - BAR / 2.0, sill, z0], [x + BAR / 2.0, top, z1]])
        wood.push([[x - half, mid - BAR / 2.0, z0], [x + half, mid + BAR / 2.0, z1]])
        solids.push([[x - half, sill, outer_z], [x + half, top, inner_z]])
        let left = [x - half + FRAME, x - BAR / 2.0]
        let right = [x + BAR / 2.0, x + half - FRAME]
        let low = [sill + FRAME, mid - BAR / 2.0]
        let high = [mid + BAR / 2.0, top - FRAME]
        for across in [left, right] {
            for up in [low, high] {
                panes.push({ x = (across[0] + across[1]) / 2.0 y = (up[0] + up[1]) / 2.0
                    width = across[1] - across[0] height = up[1] - up[0] })
            }
        }
    }
    fn god_ray(pane) {
        let layers = []
        for k in range(LAYERS) {
            let f = k / (LAYERS - 1.0)
            // Layer 0 sits behind the plus (outer_z + 0.02), the rest in the room.
            let z = outer_z + 0.02
            if k > 0 { z = inner_z + 0.04 + LAYER_STEP * k }
            layers.push({ position = [pane.x, pane.y - 0.05 * k, z]
                size = [pane.width * (1.0 + 0.18 * k), pane.height * (1.0 + 0.14 * k), 0.05 + 0.05 * k]
                color = [GOLD[0] + (PEACH[0] - GOLD[0]) * f, GOLD[1] + (PEACH[1] - GOLD[1]) * f,
                    GOLD[2] + (PEACH[2] - GOLD[2]) * f, LAYER_ALPHA[k]] })
        }
        return T {
            for layer in layers {
                T.position(layer.position[0], layer.position[1], layer.position[2])
                    .scale(layer.size[0], layer.size[1], layer.size[2]) {
                    R.octagon() { C.rgba(layer.color[0], layer.color[1], layer.color[2], layer.color[3]) }
                }
            }
        }
    }
    // Each pane's patch on the door wall, skipping any that would hang in
    // the doorway.
    let door = layout.door
    let patches = []
    for pane in panes {
        let x = pane.x * PATCH_SPREAD
        let y = pane.y - PATCH_DROP
        let w = pane.width * PATCH_SPREAD
        let h = pane.height * PATCH_SPREAD
        let in_doorway = x + w / 2.0 > door.x0 && x - w / 2.0 < door.x1 && y - h / 2.0 < door.height
        if !in_doorway { patches.push({ x = x y = y width = w height = h }) }
    }
    // The turn about +Y (yaw), then about the turned X (pitch), that points
    // local +Z from one point to another, and the distance between them.
    fn aim(from, to) {
        let dx = to[0] - from[0]
        let dy = to[1] - from[1]
        let dz = to[2] - from[2]
        return { yaw = Math.atan2(dx, dz) pitch = Math.atan2(-dy, Math.sqrt(dx * dx + dz * dz))
            distance = Math.sqrt(dx * dx + dy * dy + dz * dz) }
    }
    // One spot light per window, from its middle toward its patches.
    fn beam_light(x, index) {
        let from = [x, mid, inner_z + 0.05]
        let a = aim(from, [x * PATCH_SPREAD, mid - PATCH_DROP, r[3]])
        // Spot lights shine along their local +Z.
        return T.position(from[0], from[1], from[2]).rotation(0.0, a.yaw, 0.0) {
            T.rotation(a.pitch, 0.0, 0.0) {
                SL.color(GOLD[0], GOLD[1], GOLD[2]).intensity(BEAM_INTENSITY).distance(a.distance - BEAM_GAP)
                    .angle(BEAM_ANGLE).penumbra(BEAM_SOFTNESS) { name = "puppy_room_window_beam_" + index }
            }
        }
    }
    // A pane's shaft, aimed at its patch (the middle window's included: its
    // shafts head out the door).
    fn shaft(pane, index) {
        let from = [pane.x, pane.y, inner_z + 0.02]
        let a = aim(from, [pane.x * PATCH_SPREAD, pane.y - PATCH_DROP, r[3]])
        return T.position(from[0], from[1], from[2]).rotation(0.0, a.yaw, 0.0) {
            T.rotation(a.pitch, 0.0, 0.0) {
                sun_rays({ width = pane.width * 0.9 height = pane.height * 0.9 count = RAYS
                    spread = RAY_SPREAD near = RAY_NEAR far = a.distance - RAY_NEAR length = RAY_LENGTH
                    aspect = 10.0 color = GOLD alpha = RAY_ALPHA fade = RAY_FADE
                    randomness = RAY_RANDOMNESS outline = RAY_OUTLINE seed = index })
            }
        }
    }
    let root = T {
        name = "puppy_room_windows"
        CombineMesh {
            name = "puppy_room_window_frames"
            material
            for piece in frames { box_mesh(piece[0], piece[1], TRIM) }
            for piece in wood { box_mesh(piece[0], piece[1], WOOD) }
        }
        T {
            name = "puppy_room_window_solids"
            for piece in solids { box_solid(piece[0], piece[1]) }
        }
        T {
            name = "puppy_room_god_rays"
            Raycastable.disabled()
            glow
            for pane in panes { god_ray(pane) }
        }
        T {
            name = "puppy_room_window_patches"
            Raycastable.disabled()
            gaussian_glow_material(1.0)
            for patch in patches {
                T.position(patch.x, patch.y, r[3] - 0.004).scale(patch.width, patch.height, PATCH_SOFTNESS) {
                    R.octagon() { C.rgba(GOLD[0], GOLD[1], GOLD[2], PATCH_ALPHA) }
                }
            }
        }
        if SHOW_RAYS {
            T {
                name = "puppy_room_sun_rays"
                Raycastable.disabled()
                glow_ray_material(1.0)
                for i in range(len(panes)) { shaft(panes[i], i) }
            }
        }
        for i in range(len(layout.windows)) { beam_light(layout.windows[i], i) }
        for x in layout.windows {
            T.position(x, 1.5, inner_z + 0.6) {
                PL.color(1.0, 0.86, 0.62).intensity(1.0).distance(2.8) { name = "puppy_room_window_fill" }
            }
        }
    }
    return { root = root }
}
