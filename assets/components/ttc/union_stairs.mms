// Union's own copy of the Subway Station stair construction. Each visible
// tread catches feet, and five smaller rises let the movement capsule glide.
// Both flights climb along `direction` (+1 toward +Z, -1 toward -Z) from
// the first tread at start_z. The second ends at a short guarded upper
// landing, its -X side open with open_top (Union's concourse, over the
// platforms), or its far end with open_end (Bloor-Yonge's stairs up from
// Line 2).
let STEPS = 20
let STEP_RUN = 0.28
let STEP_RISE = 0.175
let LANDING = 1.6
let GUARD_HEIGHT = 1.0
let GUARD_WIDTH = 0.10
let STEP_COLOR = [0.62, 0.62, 0.62, 1.0]
let GUARD_COLOR = [0.49, 0.49, 0.48, 1.0]

type UnionStairsOptions = { name: str, center_x: f32, start_z: f32, direction: f32, width: f32, concrete: any, open_top?: bool, open_end?: bool }

fn drawn(piece: any, color: vec4) -> any {
    return T.position(piece.at[0], piece.at[1], piece.at[2]).scale(piece.size[0], piece.size[1], piece.size[2]) {
        R.cube() { C.rgba(color[0], color[1], color[2], color[3]) }
    }
}

// The upper landing: its height and its near and far ends along Z.
export fn union_stairs_landing(start_z: f32, direction: f32) -> any {
    let near = start_z + direction * (2.0 * STEPS * STEP_RUN + LANDING)
    return { y = 2.0 * STEPS * STEP_RISE near = near far = near + direction * LANDING }
}

// A walker's way down them: [metres out from the first tread along
// `direction`, height] from the upper landing to just off the foot.
export fn union_stairs_walk() -> any {
    let run = STEPS * STEP_RUN
    let rise = STEPS * STEP_RISE
    return [[2.0 * run + LANDING + 0.6, 2.0 * rise], [run + LANDING - 0.2, rise], [run + 0.2, rise], [-0.3, 0.0]]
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
    // u runs up the stairs from the first tread.
    fn part(x: f32, u0: f32, u1: f32, y0: f32, y1: f32, width: f32) -> any {
        let z0 = options.start_z + options.direction * u0
        let z1 = options.start_z + options.direction * u1
        return { at = [x, (y0 + y1) / 2.0, (z0 + z1) / 2.0]
            size = [width, y1 - y0, Math.abs(z1 - z0)] }
    }
    for flight in range(2) {
        let start = flight * (run + LANDING)
        let base = flight * rise
        for i in range(STEPS) {
            let u = start + i * STEP_RUN
            let height = base + (i + 1.0) * STEP_RISE
            treads.push(part(x, u, u + STEP_RUN, 0.0, height, width))
            for k in range(fine) {
                let f0 = u + STEP_RUN * k / fine
                let f1 = u + STEP_RUN * (k + 1.0) / fine
                glide.push(part(x, f0, f1, 0.0, base + (i + (k + 1.0) / fine) * STEP_RISE, width))
            }
            for side in [-1.0, 1.0] {
                guards.push(part(x + side * (width + GUARD_WIDTH) / 2.0, u, u + STEP_RUN, 0.0, height + GUARD_HEIGHT, GUARD_WIDTH))
            }
        }
        let end = start + run
        let top = base + rise
        landings.push(part(x, end, end + LANDING, 0.0, top, width))
        for side in [-1.0, 1.0] {
            if flight == 1 && side < 0.0 && options.open_top == true { continue }
            guards.push(part(x + side * (width + GUARD_WIDTH) / 2.0, end, end + LANDING, 0.0, top + GUARD_HEIGHT, GUARD_WIDTH))
        }
        if flight == 1 && options.open_end != true {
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
