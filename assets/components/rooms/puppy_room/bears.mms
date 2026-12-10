import { puppy_surface } from "./shell.mms"

// Teddy bears (assets/models/teddy_bear.glb) sitting on the floor against the
// door wall, in the window light: a pair under the right window's patches,
// turned a little toward each other, and a big one on its own under the left
// window's. Rigid for now; plush becomes soft later
// (docs/task/soft-furnishing-assets.md).
//
// The model sits facing +Z, its feet out in front, 7.69 units from its seat
// (y -5.6) to its ear tips, with no materials, so each bear is tinted once it
// loads. They share one material: the room's anime ramp with a strong rim
// (BEAR_RIM, against the room's 0.35) to outline them against the wall.
//
// layout: see puppy_room.mms. Returns { root }.

let MODEL_HEIGHT = 7.69
let MODEL_SEAT = 5.6
// How far behind the seat's centre the bear reaches once leaning: its head,
// with LEAN, in model units.
let MODEL_BACK = 1.95
let LEAN = 0.12
let BEAR_RIM = 1.0

// x along the door wall, height (m), turn from facing straight into the
// room, colour.
let BEARS = [
    { x = 1.85 height = 0.5 turn = 0.25 color = [0.97, 0.95, 0.92] },
    { x = 2.4 height = 0.42 turn = -0.3 color = [0.42, 0.27, 0.17] },
    { x = -2.15 height = 1.0 turn = 0.1 color = [0.72, 0.53, 0.36] },
]

fn bear(spec, wall_z, material, index) {
    let s = spec.height / MODEL_HEIGHT
    let model = GLTF.new("assets/models/teddy_bear.glb") { name = "puppy_room_bear_" + index material }
    on(model, "GLTFInitialized", fn(event) {
        event.gltf.set_color([spec.color[0], spec.color[1], spec.color[2], 1.0])
    })
    // Facing into the room (-z); leaning back about its seat, toward the wall.
    return T.position(spec.x, 0.0, wall_z - 0.005 - MODEL_BACK * s).rotation(0.0, Math.pi + spec.turn, 0.0) {
        T.rotation(-LEAN, 0.0, 0.0) {
            T.position(0.0, MODEL_SEAT * s, 0.0).scale(s, s, s) { model }
        }
    }
}

export fn puppy_room_bears(layout) {
    let material = puppy_surface(BEAR_RIM)
    let root = T {
        name = "puppy_room_bears"
        for i in range(len(BEARS)) { bear(BEARS[i], layout.room[3], material, i) }
    }
    return { root = root }
}
