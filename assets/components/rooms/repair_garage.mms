import { f32, str, vec3 } from "types"
import { ground_surface, surface_box } from "../materials/ground_surfaces.mms"
import { opening_glow } from "../materials/opening_glow.mms"
import { INSIDE_REACH, VEIL_CLEAR, VEIL_MARGIN } from "./bright_doorway.mms"
import { fluorescent_light } from "../fluorescent_light.mms"
import { anime_surface } from "../materials/anime_surface.mms"
import { truss, truss_span, TRUSS_WIDTH } from "../truss.mms"
import { garage_pit, PIT, PIT_DOOR } from "./garage_pit.mms"
import { garage_tunnel } from "./garage_tunnel.mms"
import { garage_control_room } from "./garage_control_room.mms"
import { garage_vent } from "./garage_vent.mms"
import { garage_cables } from "./garage_cables.mms"
import { shared_switches } from "../network/shared_switches.mms"

// A concrete garage with one wide entranceway in its -Z wall (ENTRANCE), left
// open here: bright_doorway.mms makes it plain white from inside, and garage_lot.mms is
// what's outside. Here is the white's glow, round it on the wall and spilling
// over the floor; the wall's fades with the white as you come near.
//
// A trench under the trucks, reached by a door in the +X wall, is
// garage_pit.mms, and a room past the foot of its stairs, garage_tunnel.mms. Trusses run along the top of both end walls.
//
// Behind the back (+Z) wall is the control room, garage_control_room.mms. Its
// buttons switch the front and back rows of ceiling lights and the trench's red
// lights, for both players; garage_cables.mms wires them up.
//
// Returns { root, connect(socket, group, address, rank), disconnect() }.
//
// Its floor's top is at y 0, from x -WIDTH/2 to WIDTH/2 and z BACK to FRONT.
let WIDTH = 13.0
let BACK = -7.0
let FRONT = 8.0
let HEIGHT = 4.2
let WALL = 0.2
type Entrance = { x: f32, width: f32, height: f32, z: f32 }
// z: its outer end.
export let ENTRANCE: Entrance = { x = 0.0, width = 7.4, height = 3.3, z = BACK - WALL }
let DOOR = ENTRANCE
// The ceiling lights: two rows, the front one nearer the entranceway.
let LIGHTS = { front_z = -1.5, back_z = 4.2, xs = [-3.2, 3.2], ceiling = HEIGHT }
let FLOOR = [0.60, 0.61, 0.62]
let WALLS = [0.78, 0.79, 0.80]
let CEILING = [0.62, 0.63, 0.66]
// How far the glow reaches past the entranceway, and over the floor.
let GLOW_REACH = 2.0
let SPILL = 6.0
// Half the size of the trusses outdoors (truss.mms).
let TRUSS_SCALE = 0.5

// The slab from x0 to x1 and z0 to z1, 0.3 m thick.
fn floor_piece(x0: f32, x1: f32, z0: f32, z1: f32, concrete: any) -> any {
    return surface_box([(x0 + x1) / 2.0, -0.15, (z0 + z1) / 2.0], [x1 - x0, 0.3, z1 - z0], FLOOR, concrete, true)
}
// The +X wall from z0 to z1 and y0 to y1.
fn right_wall(z0: f32, z1: f32, y0: f32, y1: f32, concrete: any) -> any {
    return surface_box([(WIDTH + WALL) / 2.0, (y0 + y1) / 2.0, (z0 + z1) / 2.0], [WALL, y1 - y0, z1 - z0], WALLS, concrete, true)
}

// A row of ceiling lights. Returns { root, power(on) }.
fn light_row(name: str, z: f32) -> any {
    let root = T { name = name + "_lights_" + z }
    let lights = []
    for x in LIGHTS.xs {
        let light = fluorescent_light({ name = name + "_light_" + x + "_" + z, length = 1.8, intensity = 1.6, distance = 8.0 })
        let mount = T.position(x, HEIGHT, z) { light }
        root.attach(mount)
        lights.push(light)
    }
    return { root = root, power = fn(on: bool) { for light in lights { light.power(on) } } }
}

export fn repair_garage(name: str) -> any {
    let concrete = ground_surface("concrete", "middle")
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
        { center = [0.0, (DOOR.height - HEIGHT) / 2.0], size = [DOOR.width, DOOR.height] }, 0.34, 0.95,
        [VEIL_CLEAR, INSIDE_REACH - VEIL_MARGIN])
    // The floor's: a thin strip of light along the threshold.
    let floor_glow = opening_glow([DOOR.width + 2.0 * GLOW_REACH, SPILL],
        { center = [0.0, SPILL / 2.0], size = [DOOR.width, 0.02] }, 0.75, 0.75, null)
    let pit = garage_pit(name + "_pit", concrete)
    let control = garage_control_room(name + "_control_room", WIDTH, HEIGHT, WALLS, concrete)
    let front_row = light_row(name, LIGHTS.front_z)
    let back_row = light_row(name, LIGHTS.back_z)
    // In the panel's order.
    let lights = [front_row, back_row, pit]
    let switches = shared_switches(name + ".lights", [true, true, true], fn(index: f32, on: bool) {
        lights[index].power(on)
        control.panel.set_lit(index, on)
    })
    // Through a function so each button keeps its own index.
    fn wire(i: f32) {
        control.panel.set_lit(i, true)
        on(control.panel.buttons[i], "Click", fn(event) { switches.toggle(i) })
    }
    for i in range(len(lights)) { wire(i) }
    let edge = WIDTH / 2.0 + WALL
    let steel = anime_surface()
    let bays = Math.floor(WIDTH / (truss_span(1) * TRUSS_SCALE))
    let truss_half = TRUSS_WIDTH * TRUSS_SCALE / 2.0 + 0.03
    let root = T {
        name = name
        // The floor, round the trench.
        floor_piece(-edge, edge, BACK - WALL, PIT.z0, concrete)
        floor_piece(-edge, edge, PIT.z1, FRONT + WALL, concrete)
        floor_piece(-edge, PIT.x0, PIT.z0, PIT.z1, concrete)
        floor_piece(PIT.x1, edge, PIT.z0, PIT.z1, concrete)
        pit.root
        garage_tunnel(name + "_tunnel", concrete)
        control.root
        garage_vent(name + "_vent")
        garage_cables(name + "_cables", LIGHTS)
        front_row.root
        back_row.root
        for z in [BACK + truss_half, FRONT - truss_half] {
            T.position(0.0, HEIGHT - truss_half, z).scale(TRUSS_SCALE, TRUSS_SCALE, TRUSS_SCALE) { truss(bays, false, steel) }
        }
        surface_box([0.0, HEIGHT + 0.1, middle], [WIDTH + 2.0 * WALL, 0.2, length + 2.0 * WALL], CEILING, concrete, true)
        surface_box([-(WIDTH + WALL) / 2.0, HEIGHT / 2.0, middle], [WALL, HEIGHT, length + 2.0 * WALL], WALLS, concrete, true)
        right_wall(BACK - WALL, PIT_DOOR.z0, 0.0, HEIGHT, concrete)
        right_wall(PIT_DOOR.z1, FRONT + WALL, 0.0, HEIGHT, concrete)
        right_wall(PIT_DOOR.z0, PIT_DOOR.z1, PIT_DOOR.height, HEIGHT, concrete)
        surface_box([-WIDTH / 2.0 + left / 2.0, HEIGHT / 2.0, back_z], [left, HEIGHT, WALL], WALLS, concrete, true)
        surface_box([WIDTH / 2.0 - right / 2.0, HEIGHT / 2.0, back_z], [right, HEIGHT, WALL], WALLS, concrete, true)
        surface_box([DOOR.x, HEIGHT - over / 2.0, back_z], [DOOR.width, over, WALL], WALLS, concrete, true)
        T.position(DOOR.x, HEIGHT / 2.0, BACK + 0.012) { wall_glow }
        T.position(DOOR.x, 0.008, BACK + SPILL / 2.0).rotation(-Math.pi / 2.0, 0.0, 0.0) { floor_glow }
        T.position(DOOR.x, 2.0, BACK + 0.8) {
            PL.color(1.0, 1.0, 1.0).intensity(2.6).distance(9.0) { name = name + "_daylight" }
        }
    }
    let doors = [pit.door, control.door]
    fn connect(socket: any, group: any, address: str, rank: f32) {
        for door in doors { door.connect(socket, group, address) }
        switches.connect(socket, group, address, rank)
    }
    fn disconnect() {
        for door in doors { door.disconnect() }
        switches.disconnect()
    }
    return { root = root, connect = connect, disconnect = disconnect }
}
