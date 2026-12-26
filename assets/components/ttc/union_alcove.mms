import { PLATFORM_BORDER_COLOR } from "../subway_platform_trim.mms"
import { union_stairs, union_stairs_landing } from "./union_stairs.mms"

export let UNION_ALCOVE_CEILING: f32 = 9.6
let PILLAR_RADIUS = 0.225
let BASE_RADIUS = 0.235
let GROUT = 0.02
let STAIR_WIDTH = 1.7
// The stairs' first tread starts this far in from the recess's +Z end and
// they climb toward -Z, the way you face at spawn.
let STAIR_FOOT = 6.0
let STAIR_IN = 0.95

type UnionAlcoveFittings = { name: str, wall: f32, back: f32, start_z: f32, end_z: f32, pillar_height: f32, concrete: any, concourse?: bool }

// The stairs' upper landing: { x0 (its -X edge), y, z0, z1 }.
export fn union_alcove_landing(back: f32, end_z: f32) -> any {
    let top = union_stairs_landing(end_z - STAIR_FOOT, -1.0)
    return { x0 = back - STAIR_IN - STAIR_WIDTH / 2.0 y = top.y z0 = top.far z1 = top.near }
}

export fn union_alcove_fittings(options: UnionAlcoveFittings) -> any {
    let span = options.end_z - options.start_z
    let x = options.wall + BASE_RADIUS
    let h = options.pillar_height
    let concrete = options.concrete
    let stairs = union_stairs({
        name = options.name + "_stairs"
        center_x = options.back - STAIR_IN
        start_z = options.end_z - STAIR_FOOT
        direction = -1.0
        width = STAIR_WIDTH
        concrete = concrete
        open_top = options.concourse == true
    })
    return T {
        name = options.name
        stairs
        CombineMesh {
            name = options.name + "_pillars"
            concrete.material
            Texture.with_uri(concrete.uri)
            for fraction in [0.23, 0.77] {
                T.position(x, 0.0, options.start_z + span * fraction) {
                    R.cylinder(BASE_RADIUS, 0.10, 24) {
                        C.rgba(PLATFORM_BORDER_COLOR[0], PLATFORM_BORDER_COLOR[1], PLATFORM_BORDER_COLOR[2], 1.0)
                    }
                    T.position(0.0, 0.10, 0.0) {
                        R.cylinder(PILLAR_RADIUS, h / 2.0 - 0.10 - GROUT / 2.0, 24) { C.rgba(0.28, 0.28, 0.29, 1.0) }
                    }
                    T.position(0.0, h / 2.0 - GROUT / 2.0, 0.0) {
                        R.cylinder(PILLAR_RADIUS - 0.003, GROUT, 24) { C.rgba(0.62, 0.62, 0.61, 1.0) }
                    }
                    T.position(0.0, h / 2.0 + GROUT / 2.0, 0.0) {
                        R.cylinder(PILLAR_RADIUS, h / 2.0 - GROUT / 2.0, 24) { C.rgba(0.28, 0.28, 0.29, 1.0) }
                    }
                }
            }
        }
        for fraction in [0.23, 0.77] {
            T.position(x, h / 2.0, options.start_z + span * fraction) {
                Zone.capsule_y(PILLAR_RADIUS, h / 2.0 - PILLAR_RADIUS) { Collidable.static() {} }
            }
        }
        // One in front of the stairs' foot, one high over the second flight.
        T.position(options.back - 0.7, 5.6, options.end_z - STAIR_FOOT + 2.5) {
            PL.color(1.0, 0.94, 0.86).intensity(2.8).distance(13.0) {}
        }
        T.position(options.back - 0.7, UNION_ALCOVE_CEILING - 0.25, options.end_z - STAIR_FOOT - 10.0) {
            PL.color(1.0, 0.94, 0.86).intensity(2.8).distance(13.0) {}
        }
    }
}
