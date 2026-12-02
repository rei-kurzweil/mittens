import { anime_surface } from "../materials/anime_surface.mms"

// A subway car's bench: a padded seat for `seats` people in a row along
// local X, its sitters facing +Z, with a low back against the car wall at
// -Z and a steel skirt down to the floor. The origin is on the floor under
// the middle of the seat. 0.6 m per seat, 0.5 m deep, seat top 0.45 m up.
//
// options (all optional): cushion ([r, g, b]), frame ([r, g, b]), material.
// Returns { root, length, depth, seat_height }.
let SEAT_WIDTH = 0.6
let DEPTH = 0.5
let SEAT_HEIGHT = 0.45
let BACK_HEIGHT = 0.5

fn part(position, size, color, material) {
    return T.position(position[0], position[1], position[2]).scale(size[0], size[1], size[2]) {
        R.cube() { material C.rgba(color[0], color[1], color[2], 1.0) }
    }
}

export fn subway_train_bench(seats, options) {
    let cushion = [0.50, 0.56, 0.62]
    let frame = [0.62, 0.63, 0.64]
    let material = null
    if options {
        if options["cushion"] != null { cushion = options.cushion }
        if options["frame"] != null { frame = options.frame }
        if options["material"] != null { material = options.material }
    }
    if !material { material = anime_surface() }
    let length = seats * SEAT_WIDTH
    let root = T {
        name = "subway_train_bench"
        CombineMesh {
            material
            // Skirt and seat pan.
            part([0.0, (SEAT_HEIGHT - 0.1) / 2.0, -0.04], [length, SEAT_HEIGHT - 0.1, DEPTH - 0.12], frame, material)
            for seat in range(seats) {
                let x = (seat + 0.5) * SEAT_WIDTH - length / 2.0
                // A cushion per seat, a hair apart, and its back.
                part([x, SEAT_HEIGHT - 0.05, 0.0], [SEAT_WIDTH - 0.03, 0.1, DEPTH], cushion, material)
                part([x, SEAT_HEIGHT + BACK_HEIGHT / 2.0, -DEPTH / 2.0 + 0.05],
                    [SEAT_WIDTH - 0.03, BACK_HEIGHT, 0.1], cushion, material)
            }
            // End rails: armrests the height of the seat back's middle.
            for end in [-1.0, 1.0] {
                part([end * (length / 2.0 + 0.02), SEAT_HEIGHT + 0.18, 0.0], [0.04, 0.36, DEPTH], frame, material)
            }
        }
    }
    return { root = root length = length depth = DEPTH seat_height = SEAT_HEIGHT }
}
