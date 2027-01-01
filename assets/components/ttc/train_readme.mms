import { f32, str, vec3 } from "types"
import { anime_surface } from "../materials/anime_surface.mms"
import { readme_book } from "../props/readme_book.mms"
import { shared_grabbable } from "../network/shared_grabbable.mms"

// The green README.md (props/readme_book.mms) on a narrow stand in the
// train's middle car, between the ammo cabinet and the seats: put it on a
// seat and sit on it.
//
// It's shared the way the train's guns are, not by a ReplicationScope: where
// it's let go in a car, both machines hang it in their own copy of that car
// (line_armories registers the cars with mounts), so it never trails behind
// the moving train.
//
// options: car (subway_car's result), loose (a T at the scene's origin,
// where the book goes once taken), socket, rank, mounts (shared_mounts).
// Returns { bind_pointer(pointer), connect(group, address), disconnect() }.
type TrainReadmeOptions = { car: any, loose: any, socket: any, rank: f32, mounts: any }

let NAME: str = "ttc_readme_book"
// In the car's frame: the gap between the ammo cabinet (to z 1.56) and the
// seats (from z 1.88), its back to the +X wall.
let STAND_AT: vec3 = [1.14, 0.0, 1.72]
let STAND_SIZE: vec3 = [0.50, 0.86, 0.28]
// The book lies toward the aisle.
let BOOK_OUT = 0.07
let STAND_COLOR = [0.34, 0.46, 0.48]

export fn train_readme(options: TrainReadmeOptions) -> any {
    let car = options.car
    let material = anime_surface()
    let book = readme_book(NAME)
    let shared = shared_grabbable({ socket = options.socket name = NAME + ".grip" target = book.root rank = options.rank
        mounts = options.mounts loose = options.loose })
    let stand = T.position(STAND_AT[0], car.floor_top, STAND_AT[2]) {
        name = NAME + "_stand_frame"
        T.position(0.0, STAND_SIZE[1] / 2.0, 0.0).scale(STAND_SIZE[0], STAND_SIZE[1], STAND_SIZE[2]) {
            R.cube() { material C.rgba(STAND_COLOR[0], STAND_COLOR[1], STAND_COLOR[2], 1.0) }
            Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) Raycastable.enabled() }
        }
        // Its title reads from the aisle.
        T.position(-BOOK_OUT, STAND_SIZE[1], 0.0).rotation(0.0, -Math.pi / 2.0, 0.0) { shared.root }
    }
    // In the car's deck, so riders bump into it.
    car.deck.attach(stand)
    return { bind_pointer = shared.bind_pointer connect = shared.connect disconnect = shared.disconnect }
}
