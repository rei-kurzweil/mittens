import { subway_loop_layout } from "../towns/subway_loop_layout.mms"
import { fluorescent_light } from "../fluorescent_light.mms"
import { framed_blast_door } from "../blast_door_frame.mms"
import { pipe_bundle } from "../pipe_bundle.mms"
import { hall_concrete, hall_shell, span, HALL_CONCRETE, HALL_CEILING } from "./hall_parts.mms"

// Line 1's security corridor, laid out as the Subway Station's and Radio
// Morning's (subway_loop_layout's security, which places it): a concrete
// corridor west (-X), open on its +Z side partway along onto the boiler
// room's hall, then two flights down to a blast door and the security room.
// Pipes run along its ceiling and down into the room.
//
// In the layout's frame. options: name, layout (line_security_layout()).
// Returns { root, region ([centre, half size, yaw] and a second box, for a
// Room), entrance ([x, y, z]: the middle of its open east end, on the
// floor), room ({ at (the middle of a control_room's floor), yaw, width,
// depth, height }), door (its blast_door, open), door_root, buttons ({
// inside }: a { at, yaw } on the room's side for its button; there's none in
// the corridor), turret (where one goes just outside that door: { at, yaw,
// pitch, arm (its bracket's length back to the wall) }), walk (points on the floors, entrance to room) }.
type SecurityHallwayOptions = { name: str, layout: any }
let T_WALL = 0.3
// Line 1's corridor is much shorter than the Subway Station's: from the
// stairs' lobby it's a couple of metres to the boiler room's hall, and the
// flights to the security room start just past that.
let ENTRANCE_X = -17.0
let STAIR_TOP_X = -22.6
let STAIR_STEPS = 22
let STAIR_RUN = 0.26
let STAIR_LANDING = 1.4
let DOOR = [1.4, 2.4]
// A turret over the blast door stands this far off the wall.
let TURRET_ARM = 0.45
// Glide rises per step.
let FINE = 5

// The Subway Station's layout tightened up for Line 1, without the silo's
// vent; the security room and the silo move up behind the shorter flights.
export fn line_security_layout() -> any {
    let layout = subway_loop_layout()
    let wing = layout.security
    let end = wing.stair_top_x - 2.0 * wing.steps * wing.step_run - wing.landing
    let moved = STAIR_TOP_X - 2.0 * STAIR_STEPS * STAIR_RUN - STAIR_LANDING - end
    wing.stair_top_x = STAIR_TOP_X
    wing.steps = STAIR_STEPS
    wing.step_run = STAIR_RUN
    wing.landing = STAIR_LANDING
    wing.entrance_x = ENTRANCE_X
    wing.room.x = wing.room.x + moved
    layout.silo.x = layout.silo.x + moved
    layout.silo.vent_z = null
    return layout
}

fn drawn(part: any) -> any {
    return T.position(part.at[0], part.at[1], part.at[2]).scale(part.size[0], part.size[1], part.size[2]) {
        R.cube() { C.rgba(HALL_CONCRETE[0], HALL_CONCRETE[1], HALL_CONCRETE[2], 1.0) }
    }
}

export fn security_hallway(options: SecurityHallwayOptions) -> any {
    let name = options.name
    let layout = options.layout
    let wing = layout.security
    let place = wing.room
    let side_hall = layout.boiler.hall
    let top = layout.upper.platform_top
    let ceiling = wing.ceiling
    let z0 = wing.min_z
    let z1 = wing.max_z
    let z = (z0 + z1) / 2.0
    let east = wing.entrance_x
    let stair_x = wing.stair_top_x
    let door_x = place.x + place.depth / 2.0

    // The flights: solid to the floor, a landing between.
    let flight = wing.steps * wing.step_run
    let drop = top / (2.0 * wing.steps)
    let middle = top / 2.0
    let landing_x = [stair_x - flight - wing.landing, stair_x - flight]
    let bottom_x = landing_x[0] - flight
    let treads = []
    let glide = []
    for start in [[stair_x, top], [landing_x[0], middle]] {
        for i in range(wing.steps) {
            let x = start[0] - i * wing.step_run
            treads.push(span(x - wing.step_run, x, 0.0, start[1] - (i + 1) * drop, z0, z1))
            for k in range(FINE) {
                let f = x - k * wing.step_run / FINE
                glide.push(span(f - wing.step_run / FINE, f, 0.0, start[1] - (i + (k + 1.0) / FINE) * drop, z0, z1))
            }
        }
    }

    let concrete = hall_concrete()
    let hw = place.width / 2.0 + T_WALL
    let hd = place.depth / 2.0 + T_WALL
    let low = top - 0.5
    let shell = hall_shell(name + "_shell", [
        { surface = concrete parts = [
            { color = HALL_CONCRETE boxes = [
                // The corridor's floor and walls, the +Z one round the
                // boiler room's hall.
                span(stair_x, east, low, top, z0, z1),
                span(stair_x, side_hall.min_x, low, ceiling, z1, z1 + T_WALL),
                span(side_hall.max_x, east, low, ceiling, z1, z1 + T_WALL),
                span(side_hall.min_x, side_hall.max_x, top + 2.4, ceiling, z1, z1 + T_WALL),
                span(stair_x, east, low, ceiling, z0 - T_WALL, z0),
                // The stairwell's, its landing, and the end wall over the
                // room's.
                span(door_x, stair_x, 0.0, ceiling, z1, z1 + T_WALL),
                span(door_x, stair_x, 0.0, ceiling, z0 - T_WALL, z0),
                span(landing_x[0], landing_x[1], 0.0, middle, z0, z1),
                span(door_x, door_x + T_WALL, place.height + T_WALL, ceiling, z0, z1),
                // Under the lower hallway and the room.
                span(door_x + T_WALL, bottom_x, -T_WALL, 0.0, z0 - T_WALL, z1 + T_WALL),
                span(place.x - hd, place.x + hd, -T_WALL, 0.0, place.z - hw, place.z + hw)
            ] },
            { color = HALL_CEILING boxes = [span(door_x, east, ceiling, ceiling + T_WALL, z0 - T_WALL, z1 + T_WALL)] }
        ] }
    ])
    let framed = framed_blast_door({ name = name + "_blast_door" width = DOOR[0] height = DOOR[1] side = 1.0
        surface = concrete color = HALL_CONCRETE })
    let door_root = T.position(door_x + T_WALL / 2.0, DOOR[1] / 2.0, place.z).rotation(0.0, Math.pi / 2.0, 0.0) { framed.root }
    let pipe_z = z0 + 0.3
    let pipes = pipe_bundle([
        [east - 0.1, ceiling - 0.25, pipe_z], [door_x + 0.7, ceiling - 0.25, pipe_z],
        [door_x + 0.7, place.height - 0.4, pipe_z], [place.x - 1.5, place.height - 0.4, pipe_z]
    ], { name = name + "_pipes" })
    let root = T {
        name = name
        shell
        pipes
        CombineMesh {
            name = name + "_steps"
            concrete.material
            Texture.with_uri(concrete.uri)
            TextureFiltering.linear()
            for part in treads { drawn(part) }
        }
        // Feet stand on the steps; the capsule glides up finer rises.
        for part in treads {
            T.position(part.at[0], part.at[1], part.at[2]).scale(part.size[0], part.size[1], part.size[2]) {
                Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85).support_only() {} }
            }
        }
        for part in glide {
            T.position(part.at[0], part.at[1], part.at[2]).scale(part.size[0], part.size[1], part.size[2]) {
                Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85).movement_only() {} }
            }
        }
    }
    for x in [(stair_x + east) / 2.0, stair_x - flight / 2.0, bottom_x + 1.0] {
        let lamp = fluorescent_light({ name = name + "_light_" + x intensity = 1.8 distance = 10.0 })
        let spot = T.position(x, ceiling, z).rotation(0.0, Math.pi / 2.0, 0.0) { lamp }
        root.attach(spot)
    }
    return {
        root = root entrance = [east, top, z]
        region = [[(stair_x + east) / 2.0, (top - 1.5 + ceiling) / 2.0, z], [(east - stair_x) / 2.0, (ceiling - top + 1.5) / 2.0, (z1 - z0) / 2.0], 0.0,
            [[(door_x + stair_x) / 2.0, (ceiling - 1.0) / 2.0, z], [(stair_x - door_x) / 2.0, (ceiling + 1.0) / 2.0, (z1 - z0) / 2.0], 0.0]]
        room = { at = [place.x, 0.0, place.z] yaw = Math.pi / 2.0 width = place.width depth = place.depth height = place.height }
        door = framed.door door_root = door_root
        walk = [[stair_x + 0.4, top, z], [landing_x[1] - 0.2, middle, z], [landing_x[0] + 0.2, middle, z],
            [bottom_x - 0.3, 0.0, z], [place.x, 0.0, place.z]]
        // On the wall over the blast door, looking up the stairs.
        turret = { at = [door_x + T_WALL + TURRET_ARM, 3.2, z] yaw = -Math.pi / 2.0 pitch = 0.2 arm = TURRET_ARM }
        buttons = {
            inside = { at = [door_x - 0.03, 1.2, place.z + 1.15] yaw = -Math.pi / 2.0 }
        }
    }
}
