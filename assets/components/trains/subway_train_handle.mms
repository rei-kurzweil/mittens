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

// Frame at platform height in car space. Batch the rail, poles and handle
// fittings together, with a separate batch for the red overmould. All of it
// is Climbable: an XR grip on a pole or handle holds the hand there, so a
// rider can pull themself along (or hang on while the car moves). The
// batches keep their parts (keep_transforms): a merged part is a raycast
// target, and so grippable, only then.
export fn subway_train_handles(name: str, car_width: f32, car_length: f32, ceiling: f32, door_z: f32, door_width: f32) -> any {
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
    let rail_y = ceiling - 0.10
    let rail_length = car_length - 0.6
    let handle_span = car_length - 1.2
    let count = Math.floor(handle_span / 0.5)
    return T {
        name = name
        Climbable {}
        CombineMesh.keep_transforms() {
            name = name + "_chrome"
            metal.material
            Texture.with_uri(metal.uri)
            T.position(0.0, rail_y, -rail_length / 2.0).rotation(Math.pi / 2.0, 0.0, 0.0) {
                R.cylinder(0.0175, rail_length, 16) {}
            }
            for side in [-1.0, 1.0] {
                for door in [-door_z, door_z] {
                    for corner in [-1.0, 1.0] {
                        T.position(side * (car_width / 2.0 - 0.35), 0.0, door + corner * (door_width / 2.0 + 0.05)) {
                            R.cylinder(0.0175, ceiling, 16) {}
                        }
                    }
                }
            }
            for i in range(count) {
                let z = (i + 0.5) * handle_span / count - handle_span / 2.0
                T.position(0.0, rail_y, z) {
                    R.cylinder(0.014, 0.10, 12) {}
                }
                T.position(0.0, rail_y, z).rotation(0.0, 0.0, handle_turn(i)) {
                    T.position(-HANDLE_HALF_WIDTH, 0.0, 0.0).rotation(0.0, 0.0, -Math.pi / 2.0) {
                        R.cylinder(0.014, 2.0 * HANDLE_HALF_WIDTH, 12) {}
                    }
                    for side in [-1.0, 1.0] {
                        T.position(side * HANDLE_HALF_WIDTH, -BARE_METAL, 0.0) {
                            R.cylinder(0.014, BARE_METAL, 12) {}
                        }
                    }
                }
            }
        }
        CombineMesh.keep_transforms() {
            name = name + "_red_grips"
            shared.grip
            for i in range(count) {
                let z = (i + 0.5) * handle_span / count - handle_span / 2.0
                T.position(0.0, rail_y, z).rotation(0.0, 0.0, handle_turn(i)) {
                    T.position(0.0, -HANDLE_BEND, 0.0) {
                        for side in [-1.0, 1.0] {
                            T.position(side * HANDLE_HALF_WIDTH, 0.0, 0.0) {
                                R.cylinder(GRIP_RADIUS, HANDLE_BEND - BARE_METAL, 12) { C.rgba(GRIP_RED[0], GRIP_RED[1], GRIP_RED[2], 1.0) }
                            }
                        }
                        T.rotation(Math.pi / 2.0, 0.0, 0.0) {
                            R.helix_tube(HANDLE_HALF_WIDTH, GRIP_RADIUS, 0.0, 0.0, Math.pi, 12, 12) {
                                C.rgba(GRIP_RED[0], GRIP_RED[1], GRIP_RED[2], 1.0)
                            }
                        }
                    }
                }
            }
        }
    }
}
