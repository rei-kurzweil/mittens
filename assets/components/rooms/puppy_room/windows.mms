import { gaussian_glow_material } from "../../materials/glow_splat.mms"
import { box_mesh, box_solid } from "./shell.mms"

// The puppy room's three windows in the far wall: white casings and sills,
// a plus of wood splitting each into four panes, and golden light.
//
// - Each pane pours a Gaussian god ray into the room: LAYERS glow
//   rectangles, the first behind the wooden plus (so the plus cuts it) and
//   each further one further in, larger, lower and fainter. 3 windows x 4
//   panes x 5 layers = 60 halos sharing one material: one instanced draw.
// - Each pane also has a narrow spot light aimed across the room at the
//   door wall, which leaves a soft golden patch there (12 in all), and each
//   window a short warm fill for the floor and sill in front of it.
//
// The openings stay open (the glow washes out the view); a collider fills
// each. layout: see puppy_room.mms. Returns { root }.

let LAYERS = 5
// Each layer 0.55 times as bright as the one before it.
let LAYER_ALPHA = [0.85, 0.47, 0.26, 0.14, 0.08]
let WOOD = [0.78, 0.56, 0.34]
let TRIM = [0.98, 0.95, 0.93]
let BAR = 0.06
let FRAME = 0.035
let GOLD = [1.0, 0.84, 0.52]
let PEACH = [1.0, 0.78, 0.60]
// Patch lights: their range ends just past the door wall, short of the
// hall's far wall, so nothing lights the hall through the wall.
let PATCH_INTENSITY = 26.0
let PATCH_REACH = 6.6
let PATCH_ANGLE = 0.085
let PATCH_SOFTNESS = 0.6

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
            if k > 0 { z = inner_z + 0.04 + 0.22 * k }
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
    // A spot light from the pane, aimed at the door wall a little lower and
    // spread outward, so the 12 patches fan out like the rays.
    fn patch_light(pane, index) {
        let from = [pane.x, pane.y, inner_z + 0.05]
        let to = [pane.x * 1.15, pane.y - 0.35, r[3]]
        let dx = to[0] - from[0]
        let dy = to[1] - from[1]
        let dz = to[2] - from[2]
        let yaw = Math.atan2(dx, dz)
        let pitch = Math.atan2(-dy, Math.sqrt(dx * dx + dz * dz))
        // Spot lights shine along their local +Z.
        return T.position(from[0], from[1], from[2]).rotation(0.0, yaw, 0.0) {
            T.rotation(pitch, 0.0, 0.0) {
                SL.color(GOLD[0], GOLD[1], GOLD[2]).intensity(PATCH_INTENSITY).distance(PATCH_REACH)
                    .angle(PATCH_ANGLE).penumbra(PATCH_SOFTNESS) { name = "puppy_room_window_patch_" + index }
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
        for i in range(len(panes)) { patch_light(panes[i], i) }
        for x in layout.windows {
            T.position(x, 1.5, inner_z + 0.6) {
                PL.color(1.0, 0.86, 0.62).intensity(1.0).distance(2.8) { name = "puppy_room_window_fill" }
            }
        }
    }
    return { root = root }
}
