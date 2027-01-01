import { f32, str, vec3 } from "types"
import { surface_box } from "../materials/ground_surfaces.mms"
import { anime_surface } from "../materials/anime_surface.mms"
import { fluorescent_light } from "../fluorescent_light.mms"
import { ship_stairs } from "../ship_stairs.mms"
import { ship_light, flash_light } from "../ship_light.mms"
import { stall_door } from "../stall_door.mms"
import { VENT } from "./garage_vent.mms"

// Under repair_garage.mms: a trench across the garage, for working on trucks
// from below, and the way down to it, a door in the +X wall and a stairwell
// behind that wall. The trench runs along X between a parked truck's front and
// rear wheels, with steel slabs laid across it, solid to walk and drive on, but
// for a few that are missing by the raised truck. Red
// lights blink under the slabs.
//
// The garage leaves the holes for it: PIT in its floor, PIT_DOOR in its wall.
type PitSize = {
    x0: f32, x1: f32, z0: f32, z1: f32, depth: f32
    lights: f32    // the red ones
}
type StairWell = { x0: f32, x1: f32, foot: f32, top: f32, end: f32, headroom: f32 }
type PitDoor = { z0: f32, z1: f32, height: f32 }
export let PIT: PitSize = { x0 = -4.1, x1 = 6.5, z0 = -2.35, z1 = -0.85, depth = 2.4, lights = 8 }
export let PIT_DOOR: PitDoor = { z0 = 3.2, z1 = 4.3, height = 2.1 }
// The opening in the stairwell's outer wall at its foot, across from the trench:
// garage_tunnel.mms goes on from there.
type TunnelMouth = { z0: f32, z1: f32, top: f32 }
export let TUNNEL: TunnelMouth = { z0 = -2.15, z1 = -1.05, top = -0.3 }

// The garage's floor slab and its walls.
let SLAB = 0.3
let WALL = 0.2
// The stairwell, outside the garage's wall: the stairs climb toward +Z, from
// the trench's end to a landing behind the door.
export let WELL: StairWell = { x0 = 6.7, x1 = 8.1, foot = -0.82, top = 3.1, end = 4.5, headroom = 2.6 }
// Where its lights are, as parts of the way up the sloped ceiling.
export let STAIR_LIGHTS: any = [0.25, 0.78]
let STEPS = 14
let STAIR_WIDTH = 1.2

let FLOOR = [0.30, 0.30, 0.32]
let WALLS = [0.46, 0.47, 0.49]
let STAIRWELL = [0.70, 0.71, 0.72]
let STEEL = [0.44, 0.46, 0.49]
let DOOR_COLOR = [0.42, 0.47, 0.52]

// Red lights hang under every third slab, each centred on its slab. One
// TubeLight lights the trench for all of them, shining as a point at each.
let SLABS = 3 * PIT.lights
// These are missing (none with a light): one gap under the truck on the stands,
// to work on it from below, and one beside it, big enough to fall down.
let MISSING = [2, 3, 5, 6]
let SLAB_GAP = 0.12
let SLAB_THICK = 0.03
let LIGHT_DROP = 0.18

fn span(x0: f32, x1: f32, y0: f32, y1: f32, z0: f32, z1: f32, color: any, concrete: any) -> any {
    return surface_box([(x0 + x1) / 2.0, (y0 + y1) / 2.0, (z0 + z1) / 2.0], [x1 - x0, y1 - y0, z1 - z0], color, concrete, true)
}

// Where red light `i` hangs.
export fn pit_light_x(i: f32) -> f32 {
    return PIT.x0 + (i + 0.5) * (PIT.x1 - PIT.x0) / PIT.lights
}
// The stairwell's sloped ceiling: how long it is and how steep (radians).
export fn stair_slope() -> any {
    let climb = WELL.top - WELL.foot
    return { length = Math.sqrt(climb * climb + PIT.depth * PIT.depth), angle = Math.atan2(PIT.depth, climb) }
}
// A point on its underside, `t` of the way up, `out` metres above it.
export fn stair_ceiling(t: f32, out: f32) -> vec3 {
    let angle = stair_slope().angle
    return [
        (WELL.x0 + WELL.x1) / 2.0,
        WELL.headroom - PIT.depth + t * PIT.depth + out * Math.cos(angle),
        WELL.foot + t * (WELL.top - WELL.foot) - out * Math.sin(angle),
    ]
}

fn is_missing(slab: f32) -> bool {
    for i in MISSING { if i == slab { return true } }
    return false
}

fn cover(name: str) -> any {
    let steel = anime_surface()
    let length = PIT.x1 - PIT.x0
    let width = PIT.z1 - PIT.z0
    let pitch = length / SLABS
    let middle_z = (PIT.z0 + PIT.z1) / 2.0
    // The slabs between gaps: [first, one past the last].
    let runs = []
    let first = 0
    for i in range(SLABS + 1) {
        if i == SLABS || is_missing(i) {
            if i > first { runs.push([first, i]) }
            first = i + 1
        }
    }
    return T.position((PIT.x0 + PIT.x1) / 2.0, 0.0, middle_z) {
        name = name
        CombineMesh {
            name = name + "_slabs"
            steel
            for i in range(SLABS) {
                if !is_missing(i) {
                    T.position((i + 0.5) * pitch - length / 2.0, -SLAB_THICK / 2.0, 0.0).scale(pitch - SLAB_GAP, SLAB_THICK, width) {
                        R.cube() { C.rgba(STEEL[0], STEEL[1], STEEL[2], 1.0) }
                    }
                }
            }
        }
        // One solid top between gaps: a foot or a wheel doesn't catch between
        // the slabs.
        for run in runs {
            T.position((run[0] + run[1]) / 2.0 * pitch - length / 2.0, -0.04, 0.0) {
                Zone.cube([(run[1] - run[0]) * pitch / 2.0, 0.04, width / 2.0]) { Collidable.static().friction(0.85) {} }
            }
        }
    }
}

fn red_lights(name: str) -> any {
    let length = PIT.x1 - PIT.x0
    let middle_z = (PIT.z0 + PIT.z1) / 2.0
    let root = T { name = name }
    let lights = []
    for i in range(PIT.lights) {
        let light = ship_light({ name = name + "_" + i, light = false })
        // Upside down, its base on the slab.
        let mount = T.position(pit_light_x(i), -SLAB_THICK, middle_z).rotation(Math.pi, 0.0, 0.0) { light }
        root.attach(mount)
        light.flash(true)
        light.power(true)
        lights.push(light)
    }
    let tube = TubeLight.color(1.0, 0.10, 0.06).intensity(0.0).distance(1.0).length(length).frequency(PIT.lights / length).phase(0.5) {
        name = name + "_tube"
    }
    // A TubeLight runs along its local Z: turned onto X.
    let tube_spot = T.position((PIT.x0 + PIT.x1) / 2.0, -SLAB_THICK - LIGHT_DROP, middle_z).rotation(0.0, Math.pi / 2.0, 0.0) { tube }
    root.attach(tube_spot)
    let blinking = flash_light(tube, [0.12, 1.2], [2.4, 2.8])
    return { root = root, power = fn(on: bool) {
        for light in lights { light.power(on) }
        blinking.power(on)
    } }
}

fn stairwell(name: str, concrete: any) -> any {
    let bottom = -PIT.depth
    let climb = WELL.top - WELL.foot
    let angle = stair_slope().angle
    let slope = stair_slope().length
    let low = WELL.headroom - PIT.depth
    let middle_x = (WELL.x0 + WELL.x1) / 2.0
    // The sloped ceiling runs a little past the flat one, above it.
    let extra = 0.1
    let sloped = stair_ceiling(0.5 + extra / (2.0 * slope), WALL / 2.0)
    return T {
        name = name
        // Walls: between it and the garage below the floor, outside, and ends.
        span(WELL.x0 - WALL, WELL.x0, bottom, -SLAB, PIT.z1, WELL.end + WALL, STAIRWELL, concrete)
        // (The outside one goes round the tunnel's mouth.)
        span(WELL.x1, WELL.x1 + WALL, bottom, WELL.headroom + WALL, TUNNEL.z1, WELL.end + WALL, STAIRWELL, concrete)
        span(WELL.x1, WELL.x1 + WALL, bottom, WELL.headroom + WALL, PIT.z0 - WALL, TUNNEL.z0, STAIRWELL, concrete)
        span(WELL.x1, WELL.x1 + WALL, TUNNEL.top, WELL.headroom + WALL, TUNNEL.z0, TUNNEL.z1, STAIRWELL, concrete)
        // The end wall, round the vent's mouth.
        span(WELL.x0, WELL.x1, bottom, VENT.y0, WELL.end, WELL.end + WALL, STAIRWELL, concrete)
        span(VENT.x1, WELL.x1, VENT.y0, VENT.y1, WELL.end, WELL.end + WALL, STAIRWELL, concrete)
        span(WELL.x0, WELL.x1, VENT.y1, WELL.headroom + WALL, WELL.end, WELL.end + WALL, STAIRWELL, concrete)
        span(WELL.x0, WELL.x1, bottom, low + WALL, PIT.z0 - WALL, PIT.z0, STAIRWELL, concrete)
        // The landing behind the door, and the ceilings.
        span(WELL.x0, WELL.x1, -WALL, 0.0, WELL.top, WELL.end, STAIRWELL, concrete)
        span(WELL.x0, WELL.x1, WELL.headroom, WELL.headroom + WALL, WELL.top, WELL.end, STAIRWELL, concrete)
        span(WELL.x0, WELL.x1, low, low + WALL, PIT.z0, WELL.foot, STAIRWELL, concrete)
        T.position(0.0, sloped[1], sloped[2]).rotation(-angle, 0.0, 0.0) {
            surface_box([middle_x, 0.0, 0.0], [WELL.x1 - WELL.x0, WALL, slope + extra], STAIRWELL, concrete, false)
        }
        T.position(middle_x, bottom, WELL.foot) { ship_stairs(STAIR_WIDTH, PIT.depth, climb, STEPS) }
        for t in STAIR_LIGHTS {
            let at = stair_ceiling(t, 0.0)
            T.position(at[0], at[1], at[2]).rotation(-angle, 0.0, 0.0) {
                fluorescent_light({ name = name + "_light_" + t, length = 1.0, intensity = 1.3, distance = 4.5 })
            }
        }
    }
}

// Returns { root, door, power(on) }: power turns the red lights on or off; the
// door (stall_door) has connect(socket, group, address) and disconnect(), for
// two players.
export fn garage_pit(name: str, concrete: any) -> any {
    let bottom = -PIT.depth
    // Hung at the far side from the stairs, and pushed open onto the landing.
    let door = stall_door({
        name = name + "_door", width = PIT_DOOR.z1 - PIT_DOOR.z0 - 0.02, height = PIT_DOOR.height - 0.03, bottom = 0.015
        color = DOOR_COLOR, material = anime_surface(), open_degrees = 90.0
    })
    let red = red_lights(name + "_red_light")
    let root = T {
        name = name
        span(PIT.x0 - WALL, WELL.x1 + WALL, bottom - WALL, bottom, PIT.z0 - WALL, PIT.z1 + WALL, FLOOR, concrete)
        span(PIT.x0 - WALL, WELL.x0, bottom, -SLAB, PIT.z0 - WALL, PIT.z0, WALLS, concrete)
        span(PIT.x0 - WALL, WELL.x0 - WALL, bottom, -SLAB, PIT.z1, PIT.z1 + WALL, WALLS, concrete)
        span(PIT.x0 - WALL, PIT.x0, bottom, -SLAB, PIT.z0, PIT.z1, WALLS, concrete)
        cover(name + "_cover")
        red.root
        stairwell(name + "_stairwell", concrete)
        T.position(PIT.x1 + WALL / 2.0, 0.0, PIT_DOOR.z1 - 0.01).rotation(0.0, Math.pi / 2.0, 0.0) { door.root }
    }
    return { root = root, door = door, power = red.power }
}
