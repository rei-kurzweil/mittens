import { f32, str } from "types"
import { surface_box } from "../materials/ground_surfaces.mms"
import { fluorescent_light } from "../fluorescent_light.mms"
import { PIT, WELL, TUNNEL } from "./garage_pit.mms"

// From the foot of garage_pit.mms's stairs, a short tunnel away from the trench
// (+X) into a small concrete room (STORE). garage_pit.mms leaves the hole for
// it, TUNNEL, in the stairwell's wall; garage_armory.mms furnishes it.
//
// It reaches out from under the building, so its ceiling stays under the
// lawn's thin part (garage_lot.mms).
type Store = { x0: f32, x1: f32, z0: f32, z1: f32 }
export let STORE: Store = { x0 = 9.7, x1 = 12.5, z0 = -3.0, z1 = 0.0 }

let WALL = 0.2
let ROOF = 0.1
let FLOOR = [0.30, 0.30, 0.32]
let WALLS = [0.70, 0.71, 0.72]

fn span(x0: f32, x1: f32, y0: f32, y1: f32, z0: f32, z1: f32, color: any, concrete: any) -> any {
    return surface_box([(x0 + x1) / 2.0, (y0 + y1) / 2.0, (z0 + z1) / 2.0], [x1 - x0, y1 - y0, z1 - z0], color, concrete, true)
}

export fn garage_tunnel(name: str, concrete: any) -> any {
    let low = -PIT.depth
    let high = TUNNEL.top
    let start = WELL.x1 + WALL
    let s = STORE
    let middle = (TUNNEL.z0 + TUNNEL.z1) / 2.0
    return T {
        name = name
        // The tunnel, up to the room's wall.
        span(start, s.x0, low - WALL, low, TUNNEL.z0 - WALL, TUNNEL.z1 + WALL, FLOOR, concrete)
        span(start, s.x0, high, high + ROOF, TUNNEL.z0 - WALL, TUNNEL.z1 + WALL, WALLS, concrete)
        span(start, s.x0 - WALL, low, high, TUNNEL.z0 - WALL, TUNNEL.z0, WALLS, concrete)
        span(start, s.x0 - WALL, low, high, TUNNEL.z1, TUNNEL.z1 + WALL, WALLS, concrete)
        // The room, its -X wall on either side of the tunnel.
        span(s.x0, s.x1 + WALL, low - WALL, low, s.z0 - WALL, s.z1 + WALL, FLOOR, concrete)
        span(s.x0, s.x1 + WALL, high, high + ROOF, s.z0 - WALL, s.z1 + WALL, WALLS, concrete)
        span(s.x0 - WALL, s.x0, low, high, s.z0 - WALL, TUNNEL.z0, WALLS, concrete)
        span(s.x0 - WALL, s.x0, low, high, TUNNEL.z1, s.z1 + WALL, WALLS, concrete)
        span(s.x1, s.x1 + WALL, low, high, s.z0 - WALL, s.z1 + WALL, WALLS, concrete)
        span(s.x0, s.x1, low, high, s.z0 - WALL, s.z0, WALLS, concrete)
        span(s.x0, s.x1, low, high, s.z1, s.z1 + WALL, WALLS, concrete)
        T.position((start + s.x0) / 2.0, high, middle).rotation(0.0, Math.pi / 2.0, 0.0) {
            fluorescent_light({ name = name + "_light", length = 0.8, light = false })
        }
        T.position((s.x0 + s.x1) / 2.0, high, middle) {
            fluorescent_light({ name = name + "_room_light", length = 1.2, intensity = 1.5, distance = 6.0 })
        }
    }
}
