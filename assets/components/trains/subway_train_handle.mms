import { f32 } from "types"
import { chrome } from "../ttc/ttc_materials.mms"
import { keep_shared } from "../materials/glow_splat.mms"

// Near bucket, with the rest of the train (ttc_materials.mms).
let plastic_definition = MaterialDefinition(MaterialBase()).opaque_bucket("near").fragment("assets/shaders/plastic.frag").inputs({
    diffuse_scale: f32
    specular_scale: f32
    ambient_strength: f32
    shininess: f32
    rim_strength: f32
    normal_sign: f32
})
let shared = { grip = null }

let HANDLE_HALF_WIDTH = 0.105
let HANDLE_BEND = 0.19
let BARE_METAL = 0.085
let GRIP_RADIUS = 0.019
let GRIP_RED = [0.76, 0.035, 0.045, 1.0]
// Each handle points from the rail straight at a wall, the next at the
// other wall.
fn handle_turn(i: f32) -> f32 {
    if i % 2 == 0 { return -Math.pi / 2.0 }
    return Math.pi / 2.0
}

// How round the tubes are: the sides of the rail and poles, the sides of the
// handles' tubes, and the pieces each grip's bend is made of.
type TubeDetail = { pole_sides: f32, handle_sides: f32, bend_pieces: f32 }
let NEAR_DETAIL = { pole_sides = 16 handle_sides = 12 bend_pieces = 12 }
let FAR_DETAIL = { pole_sides = 6 handle_sides = 4 bend_pieces = 4 }

// From further still, everything is boxes: the rail and poles one long one
// each, and a handle a triangle of three, a silver bar on the rail and two
// red ones from its ends, meeting this far out, where the grip's bend is.
let BOX_HANDLE_REACH = 0.30
let BOX_GRIP_THICK = 0.034
let BOX_POLE_THICK = 0.031

fn handle_count(car_length: f32) -> f32 { return Math.floor((car_length - 1.2) / 0.5) }
fn handle_z(i: f32, car_length: f32) -> f32 {
    let span = car_length - 1.2
    return (i + 0.5) * span / handle_count(car_length) - span / 2.0
}

// The rail, the poles by the doors and the handles' bare metal.
fn metal_parts(car_width: f32, car_length: f32, ceiling: f32, door_z: f32, door_width: f32, detail: TubeDetail) -> any {
    let rail_y = ceiling - 0.10
    let rail_length = car_length - 0.6
    return T {
        T.position(0.0, rail_y, -rail_length / 2.0).rotation(Math.pi / 2.0, 0.0, 0.0) {
            R.cylinder(0.0175, rail_length, detail.pole_sides) {}
        }
        for side in [-1.0, 1.0] {
            for door in [-door_z, door_z] {
                for corner in [-1.0, 1.0] {
                    T.position(side * (car_width / 2.0 - 0.35), 0.0, door + corner * (door_width / 2.0 + 0.05)) {
                        R.cylinder(0.0175, ceiling, detail.pole_sides) {}
                    }
                }
            }
        }
        for i in range(handle_count(car_length)) {
            let z = handle_z(i, car_length)
            T.position(0.0, rail_y, z) {
                R.cylinder(0.014, 0.10, detail.handle_sides) {}
            }
            T.position(0.0, rail_y, z).rotation(0.0, 0.0, handle_turn(i)) {
                T.position(-HANDLE_HALF_WIDTH, 0.0, 0.0).rotation(0.0, 0.0, -Math.pi / 2.0) {
                    R.cylinder(0.014, 2.0 * HANDLE_HALF_WIDTH, detail.handle_sides) {}
                }
                for side in [-1.0, 1.0] {
                    T.position(side * HANDLE_HALF_WIDTH, -BARE_METAL, 0.0) {
                        R.cylinder(0.014, BARE_METAL, detail.handle_sides) {}
                    }
                }
            }
        }
    }
}

// The handles' red overmould: two straight tubes joined by a bend.
fn grip_parts(car_length: f32, ceiling: f32, detail: TubeDetail) -> any {
    let rail_y = ceiling - 0.10
    return T {
        for i in range(handle_count(car_length)) {
            T.position(0.0, rail_y, handle_z(i, car_length)).rotation(0.0, 0.0, handle_turn(i)) {
                T.position(0.0, -HANDLE_BEND, 0.0) {
                    for side in [-1.0, 1.0] {
                        T.position(side * HANDLE_HALF_WIDTH, 0.0, 0.0) {
                            R.cylinder(GRIP_RADIUS, HANDLE_BEND - BARE_METAL, detail.handle_sides) {
                                C.rgba(GRIP_RED[0], GRIP_RED[1], GRIP_RED[2], 1.0)
                            }
                        }
                    }
                    T.rotation(Math.pi / 2.0, 0.0, 0.0) {
                        R.helix_tube(HANDLE_HALF_WIDTH, GRIP_RADIUS, 0.0, 0.0, Math.pi, detail.bend_pieces, detail.handle_sides) {
                            C.rgba(GRIP_RED[0], GRIP_RED[1], GRIP_RED[2], 1.0)
                        }
                    }
                }
            }
        }
    }
}

// The boxes: the silver ones (rail, poles, handle bars), and the red ones.
fn box_metal_parts(car_width: f32, car_length: f32, ceiling: f32, door_z: f32, door_width: f32) -> any {
    return T {
        T.position(0.0, ceiling - 0.10, 0.0).scale(BOX_POLE_THICK, BOX_POLE_THICK, car_length - 0.6) { R.cube() {} }
        for side in [-1.0, 1.0] {
            for door in [-door_z, door_z] {
                for corner in [-1.0, 1.0] {
                    T.position(side * (car_width / 2.0 - 0.35), ceiling / 2.0, door + corner * (door_width / 2.0 + 0.05))
                        .scale(BOX_POLE_THICK, ceiling, BOX_POLE_THICK) { R.cube() {} }
                }
            }
        }
        for i in range(handle_count(car_length)) {
            T.position(0.0, ceiling - 0.10, handle_z(i, car_length)).rotation(0.0, 0.0, handle_turn(i))
                .scale(2.0 * HANDLE_HALF_WIDTH, 0.028, 0.028) { R.cube() {} }
        }
    }
}
fn box_grip_parts(car_length: f32, ceiling: f32) -> any {
    let lean = Math.atan2(HANDLE_HALF_WIDTH, BOX_HANDLE_REACH)
    let length = Math.sqrt(HANDLE_HALF_WIDTH * HANDLE_HALF_WIDTH + BOX_HANDLE_REACH * BOX_HANDLE_REACH)
    return T {
        for i in range(handle_count(car_length)) {
            T.position(0.0, ceiling - 0.10, handle_z(i, car_length)).rotation(0.0, 0.0, handle_turn(i)) {
                for side in [-1.0, 1.0] {
                    T.position(side * HANDLE_HALF_WIDTH / 2.0, -BOX_HANDLE_REACH / 2.0, 0.0).rotation(0.0, 0.0, -side * lean)
                        .scale(BOX_GRIP_THICK, length, BOX_GRIP_THICK) {
                        R.cube() { C.rgba(GRIP_RED[0], GRIP_RED[1], GRIP_RED[2], 1.0) }
                    }
                }
            }
        }
    }
}

// Frame at platform height in car space. Batch the rail, poles and handle
// fittings together, with a separate batch for the red overmould. All of it
// is Climbable: an XR grip on a pole or handle holds the hand there, so a
// rider can pull themself along (or hang on while the car moves). The
// batches keep their parts (keep_transforms): a merged part is a raycast
// target, and so grippable, only then.
// From simple_from metres (to the car's middle) the same shapes are drawn
// with fewer sides (FAR_DETAIL, about a fifth of the triangles), and from
// boxes_from metres as boxes (about a fifteenth); those are only drawn,
// never gripped, so they don't keep their parts.
export fn subway_train_handles(name: str, car_width: f32, car_length: f32, ceiling: f32, door_z: f32, door_width: f32, simple_from: f32, boxes_from: f32) -> any {
    let metal = chrome()
    if !shared.grip {
        shared.grip = keep_shared(Material(plastic_definition).inputs({
            diffuse_scale = 1.0
            specular_scale = 0.8
            ambient_strength = 0.16
            shininess = 64.0
            rim_strength = 0.25
            normal_sign = 1.0
        }))
    }
    let near_metal = metal_parts(car_width, car_length, ceiling, door_z, door_width, NEAR_DETAIL)
    let near_grips = grip_parts(car_length, ceiling, NEAR_DETAIL)
    let far_metal = metal_parts(car_width, car_length, ceiling, door_z, door_width, FAR_DETAIL)
    let far_grips = grip_parts(car_length, ceiling, FAR_DETAIL)
    let box_metal = box_metal_parts(car_width, car_length, ceiling, door_z, door_width)
    let box_grips = box_grip_parts(car_length, ceiling)
    let near = T {
        Climbable {}
        CombineMesh.keep_transforms() {
            name = name + "_chrome"
            metal.material
            Texture.with_uri(metal.uri)
            near_metal
        }
        CombineMesh.keep_transforms() {
            name = name + "_red_grips"
            shared.grip
            near_grips
        }
    }
    let far = T {
        Raycastable.disabled()
        CombineMesh {
            name = name + "_far_chrome"
            metal.material
            Texture.with_uri(metal.uri)
            far_metal
        }
        CombineMesh {
            name = name + "_far_red_grips"
            shared.grip
            far_grips
        }
    }
    let boxes = T {
        Raycastable.disabled()
        CombineMesh {
            name = name + "_box_chrome"
            metal.material
            Texture.with_uri(metal.uri)
            box_metal
        }
        CombineMesh {
            name = name + "_box_red_grips"
            shared.grip
            box_grips
        }
    }
    return T {
        name = name
        LOD {
            near
            LOD.level(simple_from) { far }
            LOD.level(boxes_from) { boxes }
        }
    }
}
