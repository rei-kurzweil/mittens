import { f32, str, vec3 } from "types"
import { ground_surface, surface_box } from "../materials/ground_surfaces.mms"
import { emissive_surface } from "../materials/emissive_surface.mms"
import { opening_glow } from "../materials/opening_glow.mms"
import { fluorescent_light } from "../fluorescent_light.mms"

// A closed concrete garage with one wide entranceway in its -Z wall. It's so
// much brighter outside that the entranceway is plain white, with a glow
// round it on the wall and spilling over the floor. Nobody can walk out.
//
// Its floor's top is at y 0, from x -WIDTH/2 to WIDTH/2 and z BACK to FRONT.
let WIDTH = 13.0
let BACK = -7.0
let FRONT = 8.0
let HEIGHT = 4.2
let WALL = 0.2
let DOOR = { x = 0.0, width = 7.4, height = 3.3 }
let FLOOR = [0.60, 0.61, 0.62]
let WALLS = [0.78, 0.79, 0.80]
let CEILING = [0.62, 0.63, 0.66]
// How far the glow reaches past the entranceway, and over the floor.
let GLOW_REACH = 2.0
let SPILL = 6.0

export fn repair_garage(name: str) -> any {
    let concrete = ground_surface("concrete", "middle")
    let white = emissive_surface()
    let length = FRONT - BACK
    let middle = (FRONT + BACK) / 2.0
    let back_z = BACK - WALL / 2.0
    let door_low = DOOR.x - DOOR.width / 2.0
    let door_high = DOOR.x + DOOR.width / 2.0
    let left = door_low + WIDTH / 2.0
    let right = WIDTH / 2.0 - door_high
    let over = HEIGHT - DOOR.height
    // The wall's glow: the quad runs from the floor to the ceiling, the
    // entranceway standing at its foot.
    let wall_glow = opening_glow([DOOR.width + 2.0 * GLOW_REACH, HEIGHT],
        { center = [0.0, (DOOR.height - HEIGHT) / 2.0], size = [DOOR.width, DOOR.height] }, 0.34, 0.95)
    // The floor's: a thin strip of light along the threshold.
    let floor_glow = opening_glow([DOOR.width + 2.0 * GLOW_REACH, SPILL],
        { center = [0.0, SPILL / 2.0], size = [DOOR.width, 0.02] }, 0.75, 0.75)
    return T {
        name = name
        surface_box([0.0, -0.15, middle], [WIDTH + 2.0 * WALL, 0.3, length + 2.0 * WALL], FLOOR, concrete, true)
        surface_box([0.0, HEIGHT + 0.1, middle], [WIDTH + 2.0 * WALL, 0.2, length + 2.0 * WALL], CEILING, concrete, true)
        for side in [-1.0, 1.0] {
            surface_box([side * (WIDTH + WALL) / 2.0, HEIGHT / 2.0, middle], [WALL, HEIGHT, length + 2.0 * WALL], WALLS, concrete, true)
        }
        surface_box([0.0, HEIGHT / 2.0, FRONT + WALL / 2.0], [WIDTH, HEIGHT, WALL], WALLS, concrete, true)
        surface_box([-WIDTH / 2.0 + left / 2.0, HEIGHT / 2.0, back_z], [left, HEIGHT, WALL], WALLS, concrete, true)
        surface_box([WIDTH / 2.0 - right / 2.0, HEIGHT / 2.0, back_z], [right, HEIGHT, WALL], WALLS, concrete, true)
        surface_box([DOOR.x, HEIGHT - over / 2.0, back_z], [DOOR.width, over, WALL], WALLS, concrete, true)
        // Outside, and what keeps everyone in.
        T.position(DOOR.x, DOOR.height / 2.0, BACK - WALL + 0.02) {
            name = name + "_entranceway"
            Raycastable.disabled()
            T.scale(DOOR.width, DOOR.height, 1.0) { R.plane() { white C.rgba(1.0, 1.0, 1.0, 1.0) } }
            Zone.cube([DOOR.width / 2.0, DOOR.height / 2.0, 0.1]) { Collidable.static() {} }
        }
        T.position(DOOR.x, HEIGHT / 2.0, BACK + 0.012) { wall_glow }
        T.position(DOOR.x, 0.008, BACK + SPILL / 2.0).rotation(-Math.pi / 2.0, 0.0, 0.0) { floor_glow }
        T.position(DOOR.x, 2.0, BACK + 0.8) {
            PL.color(1.0, 1.0, 1.0).intensity(2.6).distance(9.0) { name = name + "_daylight" }
        }
        for z in [-1.5, 4.2] {
            for x in [-3.2, 3.2] {
                T.position(x, HEIGHT, z) {
                    fluorescent_light({ name = name + "_light_" + x + "_" + z, length = 1.8, intensity = 1.6, distance = 8.0 })
                }
            }
        }
    }
}
