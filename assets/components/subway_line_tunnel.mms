import { platform_concrete_surface } from "./materials/subway_platform_surfaces.mms"
import { tunnel_tubes, tunnel_lamp_string, TUBE_SPACING } from "./ttc/tunnel_light.mms"
import { anime_surface } from "./materials/anime_surface.mms"
import { keep_shared } from "./materials/glow_splat.mms"
import { electric_track_lod, PLATE_COLOR, RAIL_COLOR } from "./trains/electric_track.mms"
import { SUBWAY_SECTION } from "./subway_station_platform.mms"

// A straight, platform-less piece of double-track subway tunnel: Line 1's
// tunnels between stations (examples/ttc_line_1.mms). A second take on the
// subway tunnel, kept apart from subway_tunnel.mms (its box tunnel and
// bend) and the subway loop's to compare later.
//
// The station's cross-section (SUBWAY_SECTION): a flat trackbed, straight
// walls, and the ceiling's two top corners bevelled at 45 degrees, BEVEL
// metres each way. Bare fluorescent tubes under both bevels about every
// TUBE_SPACING metres and one lamp string along the ceiling
// (ttc/tunnel_light.mms), a raised ledge along the foot of each wall
// (clear of the cars' running gear and bogies), the two tracks, and
// safety alcoves in the walls to step into out of a train's way (one per
// ALCOVE_SPACING metres, alternating sides). Dark grey concrete, solid to
// walk on and against.
//
// Frame: the tunnel runs from the origin along local +Z for `length`;
// y = 0 is platform height (the trackbed is SUBWAY_SECTION.slab_top below).
// end_wall closes its far end. Returns { root, length, region } where
// region is [centre, half size] of a box filling its inside, in its frame
// (for a Room's region zone).
type SubwayLineTunnelOptions = {
    name: str,
    length: f32,
    end_wall?: bool,
    alcove_side?: f32
}

export let BEVEL: f32 = 0.6
let ALCOVE_SPACING = 25.0
let ALCOVE_WIDTH = 1.2
let ALCOVE_DEPTH = 0.9
let ALCOVE_HEIGHT = 2.1
let DARK = [0.20, 0.20, 0.22]
// The trackbed and ceiling match the stations' trough: floor nearly black,
// ceiling dark.
let FLOOR = [0.115, 0.075, 0.068]
let CEILING = [0.12, 0.12, 0.13]
let ROOT2 = 1.41421356
// The ledges along the walls' feet: their top is above the rail heads and
// below a car's underframe (rail + 0.2), their inner edge clear of its
// bogies (1.1 m out from a track's middle).
export let LEDGE_WIDTH: f32 = 0.35
export let LEDGE_HEIGHT: f32 = 0.3

let shared = { rail = null concrete = null }
fn materials() -> any {
    if !shared.rail {
        shared.rail = keep_shared(anime_surface())
        shared.concrete = platform_concrete_surface("middle", 3.0)
        keep_shared(shared.concrete.material)
    }
    return shared
}

// A box by its min and max corner, the walls' colour unless given one.
fn slab(min: vec3, max: vec3) -> any {
    return tinted(min, max, DARK)
}

fn tinted(min: vec3, max: vec3, color: vec3) -> any {
    return T.position((min[0] + max[0]) / 2.0, (min[1] + max[1]) / 2.0, (min[2] + max[2]) / 2.0)
        .scale(max[0] - min[0], max[1] - min[1], max[2] - min[2]) {
        R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
    }
}

fn solid(min: vec3, max: vec3) -> any {
    return T.position((min[0] + max[0]) / 2.0, (min[1] + max[1]) / 2.0, (min[2] + max[2]) / 2.0)
        .scale(max[0] - min[0], max[1] - min[1], max[2] - min[2]) {
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
    }
}

// One top corner's bevel: a slab whose inner face is the 45-degree plane
// from (side * (w - BEVEL), top) to (side * w, top - BEVEL), reaching back
// into the corner.
fn bevel(side: f32, w: f32, top: f32, z0: f32, z1: f32) -> any {
    let thick = 0.35
    let mid = [side * (w - BEVEL / 2.0), top - BEVEL / 2.0]
    // Outward (into the corner) along the plane's normal.
    let out = [side / ROOT2, 1.0 / ROOT2]
    return T.position(mid[0] + out[0] * thick / 2.0, mid[1] + out[1] * thick / 2.0, (z0 + z1) / 2.0)
        .rotation(0.0, 0.0, -side * Math.pi / 4.0)
        .scale(BEVEL * ROOT2 + 0.05, thick, z1 - z0) {
        R.cube() { C.rgba(CEILING[0], CEILING[1], CEILING[2], 1.0) }
    }
}

export fn subway_line_tunnel(options: SubwayLineTunnelOptions) -> any {
    let s = SUBWAY_SECTION
    let w = s.trackway_half
    let t = s.wall
    let length = options.length
    let floor = s.slab_top
    let bottom = floor - s.slab
    let top = s.tunnel_ceiling
    let roof = top + 0.3
    let side0 = 1.0
    if options.alcove_side != null { side0 = options.alcove_side }
    let m = materials()

    // Alcoves: [side, z0, z1], alternating sides, centred in their stretch.
    let alcoves = []
    let count = Math.floor(length / ALCOVE_SPACING)
    for i in range(count) {
        let side = side0
        if i % 2 == 1 { side = -side0 }
        let mid = (i + 0.5) * length / count
        alcoves.push([side, mid - ALCOVE_WIDTH / 2.0, mid + ALCOVE_WIDTH / 2.0])
    }

    let drawn = []
    let solids = []
    fn both(min: vec3, max: vec3) {
        drawn.push(slab(min, max))
        solids.push(solid(min, max))
    }
    // Trackbed, ceiling and bevels.
    drawn.push(tinted([-w - t, bottom, 0.0], [w + t, floor, length], FLOOR))
    solids.push(solid([-w - t, bottom, 0.0], [w + t, floor, length]))
    drawn.push(tinted([-w - t, top, 0.0], [w + t, roof, length], CEILING))
    solids.push(solid([-w - t, top, 0.0], [w + t, roof, length]))
    for side in [-1.0, 1.0] {
        drawn.push(bevel(side, w + 0.12, top, 0.0, length))
    }
    // The ledges, full length (an alcove's floor is at their height).
    for side in [-1.0, 1.0] {
        let inner = side * (w - LEDGE_WIDTH)
        both([Math.min(inner, side * w), floor, 0.0], [Math.max(inner, side * w), floor + LEDGE_HEIGHT, length])
    }
    // Each wall, broken at its alcoves; an alcove is a recess with a back,
    // two sides, a lintel above the opening and its own floor and ceiling.
    for side in [-1.0, 1.0] {
        let x0 = w
        let x1 = w + t
        if side < 0.0 {
            x0 = -w - t
            x1 = -w
        }
        let z = 0.0
        for alcove in alcoves {
            if alcove[0] == side {
                both([x0, floor, z], [x1, top, alcove[1]])
                drawn.push(slab([x0, floor + ALCOVE_HEIGHT, alcove[1]], [x1, top, alcove[2]]))
                let deep0 = w
                let deep1 = w + ALCOVE_DEPTH
                if side < 0.0 {
                    deep0 = -w - ALCOVE_DEPTH
                    deep1 = -w
                }
                let back0 = side * (w + ALCOVE_DEPTH)
                let back1 = back0 + side * t
                both([Math.min(back0, back1), floor, alcove[1] - t], [Math.max(back0, back1), floor + ALCOVE_HEIGHT + 0.2, alcove[2] + t])
                both([deep0, floor, alcove[1] - t], [deep1, floor + ALCOVE_HEIGHT + 0.2, alcove[1]])
                both([deep0, floor, alcove[2]], [deep1, floor + ALCOVE_HEIGHT + 0.2, alcove[2] + t])
                both([deep0, bottom, alcove[1]], [deep1, floor + LEDGE_HEIGHT, alcove[2]])
                drawn.push(slab([deep0, floor + ALCOVE_HEIGHT, alcove[1]], [deep1, floor + ALCOVE_HEIGHT + 0.2, alcove[2]]))
                z = alcove[2]
            }
        }
        both([x0, floor, z], [x1, top, length])
    }
    if options.end_wall == true {
        both([-w, floor, length - t], [w, top, length])
    }

    let root = T {
        name = options.name
        CombineMesh {
            m.concrete.material
            Texture.with_uri(m.concrete.uri)
            TextureFiltering.linear()
            for piece in drawn { piece }
        }
        for piece in solids { piece }
    }
    let tubes = Math.max(1, Math.round(length / TUBE_SPACING))
    let lamps = T.position(0.0, top - 0.35, length / 2.0) {
        tunnel_lamp_string(options.name + "_lamps", length, tubes)
    }
    root.attach(lamps)
    let spots = []
    for side in [-1.0, 1.0] {
        for i in range(tubes) {
            spots.push({ position = [side * (w - 0.23), top - 0.48, (i + 0.5) * length / tubes] yaw = 0.0 })
        }
    }
    root.attach(tunnel_tubes(options.name + "_lights", spots))
    for side in [-1.0, 1.0] {
        let track = T.position(side * s.track_x, 0.0, length / 2.0) {
            electric_track_lod(options.name + "_track_" + side, length, s.gauge, 0.7, s.rail_y, PLATE_COLOR, RAIL_COLOR, m.rail)
        }
        root.attach(track)
    }
    let region = [[0.0, (floor + top) / 2.0, length / 2.0], [w + t + ALCOVE_DEPTH, (top - floor) / 2.0 + 1.0, length / 2.0]]
    return { root = root length = length region = region }
}
