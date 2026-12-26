// Union's own copy of the Subway Station stair construction. Each visible
// tread catches feet, and five smaller rises let the movement capsule glide.
// Both flights climb along `direction` (+1 toward +Z, -1 toward -Z) from
// the first tread at start_z. The second ends at a short guarded upper
// landing, its -X side open with open_top (Union's concourse, over the
// platforms), or its far end with open_end (Bloor-Yonge's stairs up from
// Line 2).
//
// Each side is one smooth piece (no stepped top): a flat outline inside and
// out that follows the slope and the landings, with a sloped cap along it.
// From RAMP_FROM metres away the steps are drawn as a ramp (LOD).
let STEPS = 20
let STEP_RUN = 0.28
let STEP_RISE = 0.175
let LANDING = 1.6
let GUARD_HEIGHT = 1.0
let GUARD_WIDTH = 0.10
// The cap along a side's top: how thick, and how far it sticks out over
// each face.
let CAP = 0.04
let CAP_LIP = 0.005
// Measured from the outside of the stairs, not their middle.
let RAMP_FROM = 15.0
let RAMP_THICK = 0.2
let STEP_COLOR = [0.62, 0.62, 0.62, 1.0]
let GUARD_COLOR = [0.49, 0.49, 0.48, 1.0]

type UnionStairsOptions = { name: str, center_x: f32, start_z: f32, direction: f32, width: f32, concrete: any, open_top?: bool, open_end?: bool }

fn drawn(piece: any, color: vec4) -> any {
    return T.position(piece.at[0], piece.at[1], piece.at[2]).scale(piece.size[0], piece.size[1], piece.size[2]) {
        R.cube() { C.rgba(color[0], color[1], color[2], color[3]) }
    }
}

// A side's top, [along the stairs, height] from the foot: GUARD_HEIGHT over
// the steps' front edges, level along the landings. An open side stops where
// the upper landing starts.
fn side_top(open: bool) -> any {
    let run = STEPS * STEP_RUN
    let rise = STEPS * STEP_RISE
    let second = run + LANDING
    let end = 2.0 * second
    if open { end = second + run }
    return [[0.0, STEP_RISE + GUARD_HEIGHT], [run - STEP_RUN, rise + GUARD_HEIGHT],
        [second - STEP_RUN, rise + GUARD_HEIGHT], [second + run - STEP_RUN, 2.0 * rise + GUARD_HEIGHT],
        [end, 2.0 * rise + GUARD_HEIGHT]]
}

// A slab from a to b ([along, height] points on its top's middle line, or
// its top with `under`), climbing along `direction` from start_z.
fn sloped(x: f32, start_z: f32, direction: f32, a: any, b: any, width: f32, thick: f32, under: bool, color: vec4) -> any {
    let du = b[0] - a[0]
    let dy = b[1] - a[1]
    let length = Math.sqrt(du * du + dy * dy)
    let drop = 0.0
    if under { drop = thick / 2.0 }
    let u = (a[0] + b[0]) / 2.0 + drop * dy / length
    let y = (a[1] + b[1]) / 2.0 - drop * du / length
    // A turn about X by -angle lifts the slab's +Z end.
    return T.position(x, y, start_z + direction * u).rotation(-direction * Math.atan2(dy, du), 0.0, 0.0).scale(width, thick, length) {
        R.cube() { C.rgba(color[0], color[1], color[2], color[3]) }
    }
}

// One side (side: -1 or +1 across X): its two faces, cap and end posts.
fn side_wall(options: UnionStairsOptions, side: f32, open: bool) -> any {
    let top = side_top(open)
    let end = top[len(top) - 1]
    let inner = options.center_x + side * options.width / 2.0
    let middle = inner + side * GUARD_WIDTH / 2.0
    let wall = T {}
    for face in [[inner, -side], [inner + side * GUARD_WIDTH, side]] {
        // A polygon faces its local +Z; turned to face +X its own x runs
        // along -Z, turned to face -X along +Z.
        let along = -face[1] * options.direction
        let key = "ttc/union_stairs/side/v1"
        if open { key = key + "/open" }
        if along < 0.0 { key = key + "/back" }
        let outline = [[0.0, 0.0], [along * end[0], 0.0]]
        for i in range(len(top)) {
            let point = top[len(top) - 1 - i]
            outline.push([along * point[0], point[1]])
        }
        let drawn_face = T.position(face[0], 0.0, options.start_z).rotation(0.0, face[1] * Math.pi / 2.0, 0.0) {
            R.polygon(key, outline) { C.rgba(GUARD_COLOR[0], GUARD_COLOR[1], GUARD_COLOR[2], GUARD_COLOR[3]) }
        }
        wall.attach(drawn_face)
    }
    for i in range(len(top) - 1) {
        let cap = sloped(middle, options.start_z, options.direction, top[i], top[i + 1], GUARD_WIDTH + 2.0 * CAP_LIP, CAP, false, GUARD_COLOR)
        wall.attach(cap)
    }
    for post in [[CAP / 2.0, top[0][1]], [end[0] - CAP / 2.0, end[1]]] {
        let closed = drawn({ at = [middle, post[1] / 2.0, options.start_z + options.direction * post[0]] size = [GUARD_WIDTH, post[1], CAP] }, GUARD_COLOR)
        wall.attach(closed)
    }
    return wall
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
    // Collision only, but for the end wall: side_wall draws the sides.
    let guards = []
    let end_walls = []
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
            end_walls.push(part(x, end + LANDING, end + LANDING + GUARD_WIDTH, 0.0, top + GUARD_HEIGHT, width + 2.0 * GUARD_WIDTH))
        }
    }

    let concrete = options.concrete
    let sides = [side_wall(options, -1.0, options.open_top == true), side_wall(options, 1.0, false)]
    let ramps = []
    for flight in range(2) {
        let start = flight * (run + LANDING)
        ramps.push(sloped(x, options.start_z, options.direction, [start, flight * rise], [start + run, (flight + 1.0) * rise],
            width, RAMP_THICK, true, STEP_COLOR))
    }
    // The steps' middle, and a sphere round them.
    let half_length = run + LANDING / 2.0
    let middle_z = options.start_z + options.direction * half_length
    return T {
        name = options.name
        CombineMesh {
            name = options.name + "_mesh"
            concrete.material
            Texture.with_uri(concrete.uri)
            TextureFiltering.linear()
            for piece in landings { drawn(piece, STEP_COLOR) }
            for piece in end_walls { drawn(piece, GUARD_COLOR) }
            for side in sides { side }
        }
        T.position(x, rise, middle_z) {
            name = options.name + "_steps_lod"
            LOD.radius(Math.sqrt(half_length * half_length + rise * rise)) {
                T.position(-x, -rise, -middle_z) {
                    CombineMesh {
                        name = options.name + "_steps"
                        concrete.material
                        Texture.with_uri(concrete.uri)
                        TextureFiltering.linear()
                        for piece in treads { drawn(piece, STEP_COLOR) }
                    }
                }
                LOD.level(RAMP_FROM) {
                    T.position(-x, -rise, -middle_z) {
                        CombineMesh {
                            name = options.name + "_ramp"
                            concrete.material
                            Texture.with_uri(concrete.uri)
                            TextureFiltering.linear()
                            for ramp in ramps { ramp }
                        }
                    }
                }
            }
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
        for group in [landings, guards, end_walls] {
            for piece in group {
                T.position(piece.at[0], piece.at[1], piece.at[2]).scale(piece.size[0], piece.size[1], piece.size[2]) {
                    Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
                }
            }
        }
    }
}
