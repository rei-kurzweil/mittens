import { f32, str, vec3 } from "types"
import { rolling_table, ROLLING_TABLE_HEIGHT, ROLLING_TABLE_SIZE } from "./garage_benches.mms"
import { attach_drops } from "../network/shared_mounts.mms"

// The rolling table as a cart: walk or drive into it and it rolls away, until the
// floor's friction stops it. What stands on it goes along, also what's let go
// over its top, and a blast sends it off. It keeps its heading.
//
// name: also the id other players know it by, under a ReplicationScope; pushing
// it while it stands still takes it over. at is on the floor, yaw in radians, and
// load a transform with what's on it, in the table's frame.

// How hard it is to get going (Pushable.mass).
let HEAVINESS = 2.0
// How far over its top something let go still lands on it.
let REACH = 0.18

// What keeps it out of walls and on the floor: two balls as wide as it is deep.
fn rollers(cart: any) -> any {
    let radius = ROLLING_TABLE_SIZE[1] / 2.0
    let x = ROLLING_TABLE_SIZE[0] / 2.0 - radius
    return T {
        name = "rolling_cart_rollers"
        for side in [-1.0, 1.0] {
            T.position(side * x, radius, 0.0) {
                Zone.sphere(radius) { Collidable.slide().movement_target(cart) {} }
            }
        }
    }
}

export fn rolling_cart(name: str, at: vec3, yaw: f32, load: any) -> any {
    let top = Zone.cube([ROLLING_TABLE_SIZE[0] / 2.0, REACH / 2.0, ROLLING_TABLE_SIZE[1] / 2.0]).receive_drops(0) {
        name = name + "_top"
    }
    attach_drops(top, null, null)
    let cart = T.position(at[0], at[1], at[2]).rotation(0.0, yaw, 0.0) {
        name = name
        Replicated.id(name) {}
        rolling_table(name + "_table")
        T.position(0.0, ROLLING_TABLE_HEIGHT + REACH / 2.0, 0.0) { top }
        load
    }
    cart.attach(rollers(cart))
    return Velocity {
        name = name + "_velocity"
        cart
        Gravity {}
        Pushable.mass(HEAVINESS) {}
        Blastable.mass(1.2).spin(0.5) {}
    }
}
