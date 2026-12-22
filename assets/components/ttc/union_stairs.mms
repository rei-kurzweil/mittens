// Union's own copy of the Subway Station stair construction. Each visible
// tread catches feet, and five smaller rises let the movement capsule glide.
// Both flights climb +Z. The second ends at a short guarded upper landing.
let STEPS = 20
let STEP_RUN = 0.28
let STEP_RISE = 0.175
let LANDING = 1.6
let GUARD_HEIGHT = 1.0
let GUARD_WIDTH = 0.10
let STEP_COLOR = [0.62, 0.62, 0.62, 1.0]
let GUARD_COLOR = [0.49, 0.49, 0.48, 1.0]

type UnionStairsOptions = { name: str, center_x: f32, start_z: f32, width: f32, concrete: any }

fn part(x: f32, z0: f32, z1: f32, y0: f32, y1: f32, width: f32) -> any {
    return { at = [x, (y0 + y1) / 2.0, (z0 + z1) / 2.0]
        size = [width, y1 - y0, z1 - z0] }
}

fn drawn(piece: any, color: vec4) -> any {
    return T.position(piece.at[0], piece.at[1], piece.at[2]).scale(piece.size[0], piece.size[1], piece.size[2]) {
        R.cube() { C.rgba(color[0], color[1], color[2], color[3]) }
    }
}

export fn union_stairs(options: UnionStairsOptions) -> any {
    let treads = []
    let glide = []
    let landings = []
    let guards = []
    let x = options.center_x
    let width = options.width
    let run = STEPS * STEP_RUN
    let rise = STEPS * STEP_RISE
    let fine = 5
    for flight in range(2) {
        let start = options.start_z + flight * (run + LANDING)
        let base = flight * rise
        for i in range(STEPS) {
            let z = start + i * STEP_RUN
            let height = base + (i + 1.0) * STEP_RISE
            treads.push(part(x, z, z + STEP_RUN, 0.0, height, width))
            for k in range(fine) {
                let f0 = z + STEP_RUN * k / fine
                let f1 = z + STEP_RUN * (k + 1.0) / fine
                glide.push(part(x, f0, f1, 0.0, base + (i + (k + 1.0) / fine) * STEP_RISE, width))
            }
            for side in [-1.0, 1.0] {
                guards.push(part(x + side * (width + GUARD_WIDTH) / 2.0, z, z + STEP_RUN, 0.0, height + GUARD_HEIGHT, GUARD_WIDTH))
            }
        }
        let end = start + run
        let top = base + rise
        landings.push(part(x, end, end + LANDING, 0.0, top, width))
        for side in [-1.0, 1.0] {
            guards.push(part(x + side * (width + GUARD_WIDTH) / 2.0, end, end + LANDING, 0.0, top + GUARD_HEIGHT, GUARD_WIDTH))
        }
        if flight == 1 {
            guards.push(part(x, end + LANDING, end + LANDING + GUARD_WIDTH, 0.0, top + GUARD_HEIGHT, width + 2.0 * GUARD_WIDTH))
        }
    }

    let concrete = options.concrete
    return T {
        name = options.name
        CombineMesh {
            name = options.name + "_mesh"
            concrete.material
            Texture.with_uri(concrete.uri)
            TextureFiltering.linear()
            for piece in treads { drawn(piece, STEP_COLOR) }
            for piece in landings { drawn(piece, STEP_COLOR) }
            for piece in guards { drawn(piece, GUARD_COLOR) }
        }
        for piece in treads {
            T.position(piece.at[0], piece.at[1], piece.at[2]).scale(piece.size[0], piece.size[1], piece.size[2]) {
                Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85).support_only() {} }
            }
        }
        for piece in glide {
            T.position(piece.at[0], piece.at[1], piece.at[2]).scale(piece.size[0], piece.size[1], piece.size[2]) {
                Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85).movement_only() {} }
            }
        }
        for group in [landings, guards] {
            for piece in group {
                T.position(piece.at[0], piece.at[1], piece.at[2]).scale(piece.size[0], piece.size[1], piece.size[2]) {
                    Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
                }
            }
        }
    }
}
