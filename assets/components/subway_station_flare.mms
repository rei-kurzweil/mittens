import { platform_concrete_surface } from "./materials/subway_platform_surfaces.mms"
import { emissive_surface } from "./materials/emissive_surface.mms"
import { anime_surface } from "./materials/anime_surface.mms"
import { keep_shared } from "./materials/glow_splat.mms"
import { electric_path, PLATE_COLOR, RAIL_COLOR } from "./trains/electric_track.mms"
import { SUBWAY_SECTION } from "./subway_station_platform.mms"
import { tunnel_tubes, tunnel_lamp_string, TUBE_SPACING } from "./ttc/tunnel_light.mms"

// A station's flare: the adapter between the double-track tunnel and a
// station wider than it (an island platform between the tracks, or a
// divider and platform, as at Union). Over `length` the box widens from
// the tunnel's inside (SUBWAY_SECTION.trackway_half either side) to the
// station's opening (opening_half), and the two tracks spread from the
// tunnel's (SUBWAY_SECTION.track_x out) to the station's outer tracks
// (track_x): both on the same smooth S (a half cosine), straight where
// they meet the tunnel and the station so trains run in and out of both
// without a kink. Side-platform stations need none: their tracks and
// trackway are the tunnel's.
//
// Dark concrete like subway_line_tunnel's (no ceiling bevels), solid to
// walk on and against, lit like the line tunnels: a fluorescent tube every
// TUBE_SPACING along each wall's top (on the S, turned along it, under the
// pitched ceiling), and one lamp string along the ceiling's middle
// (ttc/tunnel_light.mms).
//
// floor_opening (optional: { half_width, length }): a hole through the
// middle of its floor, that long from the station's end, for stairs down.
//
// Frame: from the origin (the tunnel's end) along local +Z to the
// station's end at `length`; y = 0 is platform height. Returns { root,
// length, region } (region as subway_line_tunnel's: [centre, half size]
// of a box filling its inside, for a Room's region zone).
type SubwayStationFlareOptions = { name: str, length: f32, opening_half: f32, track_x: f32, floor_opening?: any }

export let FLARE_LENGTH: f32 = 60.0
// Wall pieces and track steps this long (about).
let WALL_STEP = 3.0
let TRACK_STEP = 2.0
// The pitched ceiling's collision, in level pieces about this long: nothing
// collides with a pitched box.
let ROOF_STEP = 6.0
let DARK = [0.20, 0.20, 0.22]
let FLOOR = [0.115, 0.075, 0.068]
let CEILING = [0.12, 0.12, 0.13]

// x along the S from `from` (z = 0) to `to` (z = length), and its slope
// (dx/dz): for the walls, the tracks, and a train following them.
export fn flare_x(from: f32, to: f32, z: f32, length: f32) -> f32 {
    return from + (to - from) * (1.0 - Math.cos(Math.pi * z / length)) / 2.0
}

export fn flare_slope(from: f32, to: f32, z: f32, length: f32) -> f32 {
    return (to - from) * Math.pi / (2.0 * length) * Math.sin(Math.pi * z / length)
}

let shared = { lamp = null rail = null concrete = null }
fn materials() -> any {
    if !shared.lamp {
        shared.lamp = keep_shared(emissive_surface())
        shared.rail = keep_shared(anime_surface())
        shared.concrete = platform_concrete_surface("middle", 3.0)
        keep_shared(shared.concrete.material)
    }
    return shared
}

fn tinted(min: vec3, max: vec3, color: vec3) -> any {
    return T.position((min[0] + max[0]) / 2.0, (min[1] + max[1]) / 2.0, (min[2] + max[2]) / 2.0)
        .scale(max[0] - min[0], max[1] - min[1], max[2] - min[2]) {
        R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
    }
}

// A box at `centre`, turned `yaw` about Y, `size` big: drawn (in `color`)
// or solid (color null).
fn turned(centre: vec3, yaw: f32, size: vec3, color: any) -> any {
    if color == null {
        return T.position(centre[0], centre[1], centre[2]).rotation(0.0, yaw, 0.0).scale(size[0], size[1], size[2]) {
            Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
        }
    }
    return T.position(centre[0], centre[1], centre[2]).rotation(0.0, yaw, 0.0).scale(size[0], size[1], size[2]) {
        R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
    }
}

export fn subway_station_flare(options: SubwayStationFlareOptions) -> any {
    let s = SUBWAY_SECTION
    let name = options.name
    let length = options.length
    let w0 = s.trackway_half
    let w1 = options.opening_half
    let t = s.wall
    let floor = s.slab_top
    let bottom = floor - s.slab
    let top = s.track_ceiling
    let roof = top + 0.3
    let outer = Math.max(w0, w1) + t
    let m = materials()

    let drawn = []
    let solids = []
    // Trackbed and ceiling as wide as the wide end (outside the walls
    // they're hidden).
    let beds = [[-outer, outer, 0.0, length]]
    let hole = options.floor_opening
    if hole {
        let z = length - hole.length
        beds = [[-outer, outer, 0.0, z], [-outer, -hole.half_width, z, length], [hole.half_width, outer, z, length]]
    }
    for bed in beds {
        drawn.push(tinted([bed[0], bottom, bed[2]], [bed[1], floor, bed[3]], FLOOR))
        solids.push(turned([(bed[0] + bed[1]) / 2.0, (bottom + floor) / 2.0, (bed[2] + bed[3]) / 2.0], 0.0,
            [bed[1] - bed[0], floor - bottom, bed[3] - bed[2]], null))
    }
    let tunnel_top = s.tunnel_ceiling
    let rise = top - tunnel_top
    let pitch_angle = -Math.atan2(rise, length)
    let roof_length = Math.sqrt(length * length + rise * rise)
    let roof_piece = T.position(0.0, (top + tunnel_top) / 2.0 + 0.15, length / 2.0)
        .rotation(pitch_angle, 0.0, 0.0).scale(2.0 * outer, 0.30, roof_length) {
        R.cube() { C.rgba(CEILING[0], CEILING[1], CEILING[2], 1.0) }
    }
    drawn.push(roof_piece)
    // Each piece's underside at the drawn ceiling's highest over it (at most
    // rise * ROOF_STEP / length above the rest).
    let roof_steps = Math.max(1, Math.ceil(length / ROOF_STEP))
    let roof_top = Math.max(top, tunnel_top) + 0.3
    for i in range(roof_steps) {
        let za = length * i / roof_steps
        let zb = length * (i + 1) / roof_steps
        let under = tunnel_top + Math.max(rise * za, rise * zb) / length
        solids.push(turned([0.0, (under + roof_top) / 2.0, (za + zb) / 2.0], 0.0, [2.0 * outer, roof_top - under, zb - za], null))
    }
    // Each wall in straight pieces along the S, its inside face on the S
    // (pieces overlap a little at their joints).
    let pieces = Math.max(2, Math.ceil(length / WALL_STEP))
    for side in [-1.0, 1.0] {
        for i in range(pieces) {
            let za = length * i / pieces
            let zb = length * (i + 1) / pieces
            let xa = flare_x(w0, w1, za, length)
            let xb = flare_x(w0, w1, zb, length)
            let dx = xb - xa
            let dz = zb - za
            let run = Math.sqrt(dx * dx + dz * dz)
            // Out from the inside face by half the wall, along its normal.
            let centre = [side * ((xa + xb) / 2.0 + dz / run * t / 2.0), (floor + top) / 2.0, (za + zb) / 2.0 - dx / run * t / 2.0]
            let yaw = Math.atan2(side * dx, dz)
            let size = [t, top - floor, run + 0.06]
            drawn.push(turned(centre, yaw, size, DARK))
            solids.push(turned(centre, yaw, size, null))
        }
    }

    let root = T {
        name = name
        CombineMesh {
            m.concrete.material
            Texture.with_uri(m.concrete.uri)
            TextureFiltering.linear()
            for piece in drawn { piece }
        }
        for piece in solids { piece }
    }
    // Tubes along each wall's top, in from its face as in the line tunnels,
    // following the S and the ceiling's rise.
    let tubes = Math.max(1, Math.round(length / TUBE_SPACING))
    let spots = []
    for side in [-1.0, 1.0] {
        for i in range(tubes) {
            let z = (i + 0.5) * length / tubes
            let x = flare_x(w0, w1, z, length) - 0.23
            let ceiling = tunnel_top + rise * z / length
            let yaw = Math.atan2(side * flare_slope(w0, w1, z, length), 1.0)
            spots.push({ position = [side * x, ceiling - 0.48, z] yaw = yaw })
        }
    }
    root.attach(tunnel_tubes(name + "_lights", spots))
    let lamps = T.position(0.0, (top + tunnel_top) / 2.0 - 0.35, length / 2.0).rotation(pitch_angle, 0.0, 0.0) {
        tunnel_lamp_string(name + "_lamps", roof_length, tubes)
    }
    root.attach(lamps)
    // The two tracks along their S.
    let track_steps = Math.max(2, Math.ceil(length / TRACK_STEP))
    for side in [-1.0, 1.0] {
        let points = []
        for i in range(track_steps + 1) {
            let z = length * i / track_steps
            points.push([side * flare_x(s.track_x, options.track_x, z, length), z])
        }
        root.attach(electric_path(name + "_track_" + side, points, s.gauge, 0.7, s.rail_y, PLATE_COLOR, RAIL_COLOR, m.rail))
    }
    let region = [[0.0, (floor + top) / 2.0, length / 2.0], [outer, (top - floor) / 2.0 + 1.0, length / 2.0]]
    return { root = root length = length region = region }
}
