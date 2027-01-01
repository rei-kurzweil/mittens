import { f32, str, vec3 } from "types"
import { anime_surface } from "../materials/anime_surface.mms"

// A sheet metal duct outside repair_garage.mms's +X wall, from the control room
// to the stairwell, for the cables to the stair lights and the trench
// (garage_cables.mms). Each mouth is louvred, with a gap along the top where
// the cables pass.
//
// VENT is the inside of it: one mouth is at z0, through the stairwell's end
// wall; the other goes -X through the control room's wall, from mouth_z to z1.
// The two rooms leave the holes.
type Vent = { x0: f32, x1: f32, y0: f32, y1: f32, z0: f32, z1: f32, mouth_z: f32 }
export let VENT: Vent = { x0 = 6.7, x1 = 7.3, y0 = 2.15, y1 = 2.6, z0 = 4.7, z1 = 10.2, mouth_z = 9.6 }

let WALL = 0.2
let SKIN = 0.02
let FRAME = 0.035
// Left open along the top of a mouth.
let GAP = 0.08
let LOUVRES = 6
let METAL = [0.50, 0.52, 0.55]
let GRILLE = [0.74, 0.76, 0.78]

fn sheet(x0: f32, x1: f32, y0: f32, y1: f32, z0: f32, z1: f32) -> any {
    return T.position((x0 + x1) / 2.0, (y0 + y1) / 2.0, (z0 + z1) / 2.0).scale(x1 - x0, y1 - y0, z1 - z0) {
        R.cube() { C.rgba(METAL[0], METAL[1], METAL[2], 1.0) }
    }
}
fn bar(position: vec3, size: vec3) -> any {
    return T.position(position[0], position[1], position[2]).scale(size[0], size[1], size[2]) {
        R.cube() { C.rgba(GRILLE[0], GRILLE[1], GRILLE[2], 1.0) }
    }
}

// Over a mouth `width` wide, in the local XY plane, facing +Z: the origin is at
// the middle of the mouth's bottom edge, on the wall's face.
fn grille(name: str, width: f32) -> any {
    let height = VENT.y1 - VENT.y0
    let louvred = height - GAP
    return T {
        name = name
        CombineMesh {
            anime_surface()
            for side in [-1.0, 1.0] { bar([side * (width + FRAME) / 2.0, height / 2.0, 0.0], [FRAME, height, 0.03]) }
            bar([0.0, -FRAME / 2.0, 0.0], [width + 2.0 * FRAME, FRAME, 0.03])
            bar([0.0, louvred, 0.0], [width, 0.02, 0.02])
            for i in range(LOUVRES) {
                T.position(0.0, (i + 0.5) * louvred / LOUVRES, -0.015).rotation(0.6, 0.0, 0.0).scale(width, 0.006, 0.06) {
                    R.cube() { C.rgba(GRILLE[0], GRILLE[1], GRILLE[2], 1.0) }
                }
            }
        }
        // Nobody fits through.
        T.position(0.0, height / 2.0, -0.05) { Zone.cube([width / 2.0, height / 2.0, 0.05]) { Collidable.static() {} } }
    }
}

export fn garage_vent(name: str) -> any {
    let v = VENT
    return T {
        name = name
        CombineMesh {
            name = name + "_duct"
            anime_surface()
            // Top and bottom, on through each wall; then the sides and the end.
            for y in [v.y0 - SKIN, v.y1] {
                sheet(v.x0, v.x1, y, y + SKIN, v.z0 - WALL, v.z1)
                sheet(v.x0 - WALL, v.x0, y, y + SKIN, v.mouth_z, v.z1)
            }
            sheet(v.x1, v.x1 + SKIN, v.y0, v.y1, v.z0 - WALL, v.z1)
            sheet(v.x0, v.x0 + 0.005, v.y0, v.y1, v.z0 - WALL, v.mouth_z)
            sheet(v.x0 - WALL, v.x1, v.y0, v.y1, v.z1, v.z1 + SKIN)
        }
        // In the stairwell, facing down the stairs, and in the control room.
        T.position((v.x0 + v.x1) / 2.0, v.y0, v.z0 - WALL - 0.005).rotation(0.0, Math.pi, 0.0) {
            grille(name + "_stair_grille", v.x1 - v.x0)
        }
        T.position(v.x0 - WALL - 0.005, v.y0, (v.mouth_z + v.z1) / 2.0).rotation(0.0, -Math.pi / 2.0, 0.0) {
            grille(name + "_room_grille", v.z1 - v.mouth_z)
        }
    }
}
