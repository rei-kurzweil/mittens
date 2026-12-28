import { hall_tiles, hall_concrete, hall_shell, hall_sign, span, HALL_WALL, HALL_CONCRETE, HALL_CEILING } from "./hall_parts.mms"
import { fluorescent_light, cluster_light } from "../fluorescent_light.mms"
import { emissive_surface } from "../materials/emissive_surface.mms"

// Union's second floor. The real station's two platforms are side by side,
// under one concourse; so is this one: a hall over both platforms, reached
// from the east platform's stairs (union_alcove.mms) by a bridge from their
// upper landing, with a line of fare gates across it.
//
// In Union's frame. options: name, alcove (subway_station_platform's:
// wall, z0, landing, door_z).
// Returns { root, region ([centre, half size, yaw], for a Room), supply_at }.
type UnionConcourseOptions = { name: str, alcove: any }
let WALL = 0.3
let SLAB = 0.3
let WEST = -6.0
let SOUTH = -24.0
let NORTH = -12.0
let HEIGHT = 3.0
let DOORWAY = 2.4
// The fare gates: aisles 0.9 m clear between cabinets.
let GATE_X = 0.0
let AISLES = 5
let GATE_WIDTH = 0.3
let GATE_LENGTH = 1.6
let GATE_PITCH = 1.2
let GATE_COLOR = [0.42, 0.44, 0.48]
let FLOOR_COLOR = [0.70, 0.70, 0.68]

export fn union_concourse(options: UnionConcourseOptions) -> any {
    let name = options.name
    let alcove = options.alcove
    let landing = alcove.landing
    let y = landing.y
    let top = y + HEIGHT
    let east = alcove.wall
    let gate0 = alcove.door_z[0]
    let gate1 = alcove.door_z[1]
    let mid_z = (SOUTH + NORTH) / 2.0
    let tiles = hall_tiles()
    let concrete = hall_concrete()

    let concourse_shell = hall_shell(name + "_shell", [
        { surface = tiles parts = [
            { color = HALL_WALL boxes = [
                span(WEST - WALL, WEST, y, top, SOUTH - WALL, NORTH + WALL),
                span(WEST, east, y, top, SOUTH - WALL, SOUTH),
                span(WEST, east, y, top, NORTH, NORTH + WALL),
                // Round the way in from the stairs.
                span(east - WALL, east, y, top, SOUTH, gate0),
                span(east - WALL, east, y, top, gate1, NORTH),
                span(east - WALL, east, y + DOORWAY, top, gate0, gate1)
            ] },
            { color = FLOOR_COLOR boxes = [
                span(WEST - WALL, east, y - SLAB, y, SOUTH - WALL, NORTH + WALL),
                // The bridge from the stairs' landing.
                span(east, landing.x0, y - SLAB, y, alcove.z0, landing.z1)
            ] }
        ] },
        { surface = concrete parts = [
            { color = HALL_CEILING boxes = [span(WEST - WALL, east, top, top + SLAB, SOUTH - WALL, NORTH + WALL)] },
            // The bridge's rails over the recess, either side of the landing.
            { color = HALL_CONCRETE boxes = [
                span(east + 0.48, landing.x0, y, y + 1.0, landing.z1 - 0.1, landing.z1),
                span(landing.x0 - 0.1, landing.x0, y, y + 1.0, alcove.z0, landing.z0)
            ] }
        ] }
    ])
    // The fare line across the hall: cabinets with open aisles between, a
    // rail on to each wall; the stairs are on its paid (+X) side. Drawn
    // open: nothing to tap yet.
    let cabinets = []
    let rails = []
    let line_z0 = mid_z - (AISLES * GATE_PITCH + GATE_WIDTH) / 2.0
    for i in range(AISLES + 1) {
        let z = line_z0 + i * GATE_PITCH
        cabinets.push(span(GATE_X - GATE_LENGTH / 2.0, GATE_X + GATE_LENGTH / 2.0, y, y + 1.0, z, z + GATE_WIDTH))
    }
    rails.push(span(GATE_X - 0.04, GATE_X + 0.04, y, y + 1.0, SOUTH, line_z0))
    rails.push(span(GATE_X - 0.04, GATE_X + 0.04, y, y + 1.0, line_z0 + AISLES * GATE_PITCH + GATE_WIDTH, NORTH))
    let gates = hall_shell(name + "_gates", [
        { surface = concrete parts = [{ color = GATE_COLOR boxes = cabinets }, { color = HALL_CONCRETE boxes = rails }] }
    ])
    let reader_glow = emissive_surface()
    let readers = CombineMesh {
        name = name + "_gate_readers"
        reader_glow
        for i in range(AISLES) {
            for side in [-1.0, 1.0] {
                T.position(GATE_X + side * (GATE_LENGTH / 2.0 - 0.2), y + 1.005, line_z0 + i * GATE_PITCH + GATE_WIDTH / 2.0).scale(0.16, 0.01, 0.12) {
                    R.cube() { C.rgba(0.30, 0.95, 0.45, 1.0) }
                }
            }
        }
    }
    let concourse = T {
        name = name
        gates
        readers
        concourse_shell
        hall_sign("To trains", [east - WALL - 0.02, y + DOORWAY + 0.3, (gate0 + gate1) / 2.0], -Math.pi / 2.0, 0.16)
    }
    for x in [-3.0, 1.5, 6.0] {
        let fixture = fluorescent_light({ name = name + "_fixture_" + x light = false })
        let spot = T.position(x, top, mid_z) { fixture }
        concourse.attach(spot)
    }
    for x in [-2.0, 5.0] { concourse.attach(cluster_light(name + "_light_" + x, [x, top, mid_z], 2.4, 12.0)) }
    return { root = concourse region = [[(WEST + east) / 2.0, y + HEIGHT / 2.0, mid_z],
        [(east - WEST) / 2.0, HEIGHT / 2.0 + 0.2, (NORTH - SOUTH) / 2.0], 0.0]
        supply_at = [WEST + 0.6, y, mid_z] }
}
