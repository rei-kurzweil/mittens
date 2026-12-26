import { SUBWAY_CAR_ROOF_TOP } from "./trains/subway_car.mms"
import { union_divider } from "./ttc/union_divider.mms"
import { platform_floor_surface, tactile_strip_surface, platform_wall_surface, platform_brick_wall_surface, platform_concrete_surface, TACTILE_DOME_PITCH, PLATFORM_TILE_WIDTH } from "./materials/subway_platform_surfaces.mms"
import { subway_platform_trim, PLATFORM_BORDER } from "./subway_platform_trim.mms"
import { union_alcove_fittings, union_alcove_landing, UNION_ALCOVE_CEILING } from "./ttc/union_alcove.mms"
import { anime_surface } from "./materials/anime_surface.mms"
import { electric_track_lod, PLATE_COLOR, RAIL_COLOR } from "./trains/electric_track.mms"
import { platform_tube_lights, platform_tube_light_length } from "./platform_tube_light.mms"

// A subway station, laid out across its width from a list of lanes
// (platforms, tracks and dividers, west to east; STATION_LAYOUTS has
// Line 1's kinds). Built as one box shell (Geometry.box_shell: one mesh
// per surface, solid to stand on).
//
//   - Platforms: big 75 cm floor tiles with soft noise, a thick yellow
//     tactile strip along each edge beside a track (raised domes, normal
//     mapped so the lights pick them out), and a warm off-white concrete
//     ceiling CEILING_STEP above the tracks'. Along each edge beside a
//     track or divider it slopes down to the tracks' ceiling at
//     CEILING_SLOPE, with a continuous tube light on that bevel, so the
//     lights face the platform and hide from the trains. A
//     platform at the side of the station has a tiled back wall; every
//     platform has tiled end walls with dark coved skirting.
//   - Tracks: the trackbed, the walls under the platform edges and the
//     lower ceiling over the tracks are dark grey concrete. A track at the side of
//     the station has a tiled wall across it (as at an island platform).
//   - Dividers: a metal rim along the bottom and top (16 cm thick and
//     tall) holding 1 x 2.5 m panels with 10 cm gaps between them (blank
//     for now: artwork later).
//
// Frame: the tracks run along local Z, centred on the origin, x = 0 half
// way between the outermost two tracks; y = 0 is the platform floor. Both
// ends are open over the tracks (from the first track or divider to the
// last) for tunnels and walled over the platforms beside them. Where that
// opening is wider than a tunnel, or its outer tracks further apart, a
// flare joins them (subway_station_flare.mms). label (optional) puts the
// station's name on each side wall (behind a platform or across a track),
// halfway along and two thirds up, in medium grey letters 14 cm high.
// wall_tiles (optional): "square" (25 cm pool tiles, the default) or
// "brick" (seven offset courses to the platform ceiling). layout (optional):
// a STATION_LAYOUTS key (default "side"). platform_width (6 m) sizes the
// platforms the layout doesn't.
// east_doorways (optional: [{ z, width, height }], by rising z): openings in
// the east platform's back wall, centred at z, for halls behind it (their
// floors start at the wall's inside face). ceiling_opening (optional:
// { half_width, z0, z1 }): a hole in the ceiling over an island platform,
// centred across it, for stairs up. union_concourse (with
// union_east_alcove): the recess's stairs open west at the top onto a
// doorway through the wall over the platform, for union_concourse.mms.
// end_doorway (optional: { width, height }): a doorway through the middle of
// an island platform's +Z end wall.
// Also returned: platform_ceiling (its height) and alcove (Union's: { wall,
// back, z0, z1, landing, door_z }, or null).
// Returns { root, length, track_x, section } (attach root; track_x is the
// outer tracks' distance from the middle; section is
// subway_station_section's).
type SubwayStationPlatformOptions = {
    name: str,
    label?: str,
    wall_tiles?: str,
    layout?: str,
    length?: f32,
    platform_width?: f32,
    ceiling_color?: vec3,
    union_east_alcove?: bool,
    union_concourse?: bool,
    east_doorways?: any,
    ceiling_opening?: any,
    end_doorway?: any
}

// The cross-section stations and tunnels share. Track centres sit
// track_x either side of the middle; the trackway (between the platform
// edges, and the tunnels' inside) is trackway_half either side; the
// trackbed's top is slab_top under the platform floor, the rail heads'
// top rail_y; the ceiling over the tracks is track_ceiling up.
let RAIL_Y = -1.08
export let SUBWAY_SECTION: any = {
    track_x = 1.9
    trackway_half = 3.5
    slab_top = -1.3
    rail_y = RAIL_Y
    track_ceiling = RAIL_Y + SUBWAY_CAR_ROOF_TOP + 1.0
    tunnel_ceiling = RAIL_Y + SUBWAY_CAR_ROOF_TOP + 0.50
    gauge = 1.495
    wall = 0.4
    slab = 0.5
}
// The platforms' ceiling stands CEILING_STEP above the tracks', with a
// CEILING_SLOPE bevel between them along a platform edge.
let CEILING_STEP = 0.85
let CEILING_SLOPE = Math.pi / 6.0
let BEVEL_RUN = CEILING_STEP / Math.tan(CEILING_SLOPE)
let BEVEL_THICK = 0.3
// The bevel's collision, in level steps across it: nothing collides with a
// tilted box.
let BEVEL_STEPS = 6
let PEDESTRIAN_CEILING = SUBWAY_SECTION.track_ceiling + CEILING_STEP
// A track's lane: the track in the middle, a platform edge or wall 1.6 m
// either side (a car is 3.1 m wide). Two tracks side by side are TRACK_GAP
// apart, as in the tunnels (track centres SUBWAY_SECTION.track_x out).
export let TRACK_LANE: f32 = 3.2
export let TRACK_GAP: f32 = 0.6
export let STATION_PLATFORM_WIDTH: f32 = 6.0
// The divider: its rims' thickness and height, the panels' size and the
// gaps between them.
let DIVIDER_THICK = 0.16
let DIVIDER_RIM = 0.16
let DIVIDER_PANEL = [1.0, 2.5]
let DIVIDER_PANEL_GAP = 0.1
let DIVIDER_PANEL_THICK = 0.06
let DIVIDER_PANEL_COLOR = [0.82, 0.81, 0.78]
// Line 1's kinds of station, west to east:
//   side: a platform each side, the two tracks between (most stations).
//   island: one platform between the two tracks (Finch, York Mills,
//     Lawrence, Eglinton).
//   spanish: an island and a side platform each side (Sheppard-Yonge:
//     board from the island, alight to the sides).
//   centre_track: side platforms with a third track between the two
//     (Davisville).
//   divided: a track, a platform, a divider, a track and a platform
//     (Union, North York Centre): each track has its own platform, the
//     divider between the first platform and the second track.
export let STATION_LAYOUTS: any = {
    side = [{ kind = "platform" }, { kind = "track" }, { kind = "track" }, { kind = "platform" }]
    island = [{ kind = "track" }, { kind = "platform" width = 8.0 }, { kind = "track" }]
    spanish = [{ kind = "platform" width = 4.0 }, { kind = "track" }, { kind = "platform" width = 8.0 },
        { kind = "track" }, { kind = "platform" width = 4.0 }]
    centre_track = [{ kind = "platform" }, { kind = "track" }, { kind = "track" }, { kind = "track" }, { kind = "platform" }]
    divided = [{ kind = "track" }, { kind = "platform" }, { kind = "divider" }, { kind = "track" }, { kind = "platform" }]
}
// The tactile strip is this many domes wide (60 cm). Its texture is laid
// by world position, so the strip's edges are snapped to the dome grid
// (a half pitch either side of the outer domes); the gap between the
// platform edge and the strip is a light concrete coping. Exact while the
// station sits on the 6 cm grid and square to the world axes (as at the
// origin); a station placed elsewhere shifts the domes within the strip.
let TACTILE_DOMES = 10
let COPING = [0.78, 0.77, 0.74, 1.0]
let TACTILE_RAISE = 0.008
// The tube lights run along the middle of each edge's bevel.
let LIGHT_INSET = BEVEL_RUN / 2.0
let LIGHT_Y = SUBWAY_SECTION.track_ceiling + CEILING_STEP / 2.0
let LIGHT_ROW_GAP = 2.0
// The station's name on its back walls: medium grey letters this high (and
// about as wide), no plate (as the real platforms' are, subtle).
let SIGN_LETTER = 0.14
let SIGN_INK = [0.42, 0.42, 0.43]

let DARK = [0.20, 0.20, 0.22, 1.0]
// The track trough reads darkest: its floor nearly black, the ceiling over
// it dark, its sides (down from the platform edges) between the two.
let TROUGH_FLOOR = [0.115, 0.075, 0.068, 1.0]
let TROUGH_SIDE = [0.13, 0.087, 0.084, 1.0]
let TRACK_CEILING = [0.12, 0.12, 0.13, 1.0]
let FLOOR = [0.80, 0.79, 0.76, 1.0]
let YELLOW = [0.98, 0.76, 0.08, 1.0]
let WALL_TILE = [0.90, 0.92, 0.93, 1.0]
// Warm off-white, so the lights and their glow stand out against it.
let CEILING = [0.96, 0.92, 0.84]
let STEEL = [0.55, 0.57, 0.60]

// A layout's lanes placed across the station: { lanes ([{ kind, x0, x1 }],
// west to east), tracks (their centres' x), left and right (the outer
// edges, inside the side walls), opening ([x0, x1]: from the first track
// or divider to the last, open at the ends for tunnels), track_x (the
// outer tracks' distance from the middle) }. layout: a STATION_LAYOUTS
// key; platform_width for platforms the layout doesn't size.
export fn subway_station_section(layout: str, platform_width: f32) -> any {
    let lanes = []
    let tracks = []
    let x = 0.0
    let previous = ""
    for entry in STATION_LAYOUTS[layout] {
        let kind = entry.kind
        if kind == "track" && previous == "track" { x = x + TRACK_GAP }
        let width = platform_width
        if kind == "track" { width = TRACK_LANE }
        if kind == "divider" { width = DIVIDER_THICK }
        if kind == "platform" && entry["width"] != null { width = entry["width"] }
        lanes.push({ kind = kind x0 = x x1 = x + width })
        if kind == "track" { tracks.push(x + width / 2.0) }
        x = x + width
        previous = kind
    }
    // Centred between the outermost tracks.
    let shift = -(tracks[0] + tracks[len(tracks) - 1]) / 2.0
    let opening = { x0 = 0.0 x1 = 0.0 found = false }
    for lane in lanes {
        lane.x0 = lane.x0 + shift
        lane.x1 = lane.x1 + shift
        if lane.kind != "platform" {
            if !opening.found { opening.x0 = lane.x0 opening.found = true }
            opening.x1 = lane.x1
        }
    }
    let centres = []
    for track in tracks { centres.push(track + shift) }
    return { lanes = lanes tracks = centres left = lanes[0].x0 right = lanes[len(lanes) - 1].x1
        opening = [opening.x0, opening.x1] track_x = centres[len(centres) - 1] }
}

// A divider between x0 and x1 along the whole station: the metal rims,
// the panels between them, and a solid the height of it.
fn divider(name: str, x0: f32, x1: f32, length: f32, metal: any, full_height: bool) -> any {
    let x = (x0 + x1) / 2.0
    if full_height { return union_divider(name, x, length, SUBWAY_SECTION.track_ceiling, metal) }
    let thick = x1 - x0
    let panel_height = DIVIDER_PANEL[1]
    let top = DIVIDER_RIM * 2.0 + panel_height
    let pitch = DIVIDER_PANEL[0] + DIVIDER_PANEL_GAP
    let count = Math.floor((length + DIVIDER_PANEL_GAP) / pitch)
    let span = count * pitch - DIVIDER_PANEL_GAP
    return T {
        name = name
        CombineMesh {
            name = name + "_mesh"
            metal
            for y in [DIVIDER_RIM / 2.0, top - DIVIDER_RIM / 2.0] {
                T.position(x, y, 0.0).scale(thick, DIVIDER_RIM, length) {
                    R.cube() { C.rgba(STEEL[0], STEEL[1], STEEL[2], 1.0) }
                }
            }
            for i in range(count) {
                let z = -span / 2.0 + DIVIDER_PANEL[0] / 2.0 + i * pitch
                T.position(x, DIVIDER_RIM + panel_height / 2.0, z).scale(DIVIDER_PANEL_THICK, panel_height, DIVIDER_PANEL[0]) {
                    R.cube() { C.rgba(DIVIDER_PANEL_COLOR[0], DIVIDER_PANEL_COLOR[1], DIVIDER_PANEL_COLOR[2], 1.0) }
                }
            }
        }
        T.position(x, top / 2.0, 0.0).scale(thick, top, length) {
            Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
        }
    }
}

export fn subway_station_platform(options: SubwayStationPlatformOptions) -> any {
    let name = options.name
    let length = 150.0
    let width = STATION_PLATFORM_WIDTH
    let ceiling = CEILING
    let layout = "side"
    if options.length != null { length = options.length }
    if options.platform_width != null { width = options.platform_width }
    if options.ceiling_color != null { ceiling = options.ceiling_color }
    if options.layout != null { layout = options.layout }
    let section = subway_station_section(layout, width)
    let lanes = section.lanes
    let last = len(lanes) - 1
    let s = SUBWAY_SECTION
    let t = s.wall
    let z0 = -length / 2.0
    let z1 = length / 2.0
    let bottom = s.slab_top - s.slab
    let roof = s.track_ceiling + 0.3
    let ceiling_top = PEDESTRIAN_CEILING + 0.3
    let pitch = TACTILE_DOME_PITCH
    let alcove = null
    let room_top = 5.0
    if options.union_east_alcove == true {
        let edge = lanes[last].x0
        let tactile_end = Math.ceil(edge / pitch) * pitch + TACTILE_DOMES * pitch
        let wall = tactile_end + 3.0 * PLATFORM_TILE_WIDTH + PLATFORM_BORDER
        lanes[last].x1 = wall
        section.right = wall
        // As deep as the platform is wide, plus two floor tiles.
        alcove = { back = wall + (wall - edge) + 2.0 * PLATFORM_TILE_WIDTH z0 = -length / 4.0 z1 = 0.0 }
        alcove.wall = wall
        alcove.landing = union_alcove_landing(alcove.back, alcove.z1)
        alcove.door_z = [alcove.z0 + t, alcove.landing.z1]
        room_top = UNION_ALCOVE_CEILING
    }

    let floor = platform_floor_surface("middle")
    let tactile = tactile_strip_surface("middle")
    let wall_tiles = platform_wall_surface("middle")
    let track_wall_tiles = wall_tiles
    if options.wall_tiles == "brick" {
        wall_tiles = platform_brick_wall_surface("middle", PEDESTRIAN_CEILING)
        track_wall_tiles = wall_tiles
        if lanes[0].kind != "platform" || lanes[last].kind != "platform" {
            track_wall_tiles = platform_brick_wall_surface("middle", s.track_ceiling)
        }
    }
    let trackway = platform_concrete_surface("middle", 3.0)
    let overhead = platform_concrete_surface("middle", 4.0)
    let rail_metal = anime_surface()
    let surfaces = {}
    surfaces["dark"] = { material = trackway.material texture = trackway.uri color = DARK }
    surfaces["trough_floor"] = { material = trackway.material texture = trackway.uri color = TROUGH_FLOOR }
    surfaces["trough_side"] = { material = trackway.material texture = trackway.uri color = TROUGH_SIDE }
    surfaces["track_ceiling"] = { material = trackway.material texture = trackway.uri color = TRACK_CEILING }
    surfaces["floor"] = { material = floor.material texture = floor.uri color = FLOOR }
    surfaces["tactile"] = { material = tactile.material texture = tactile.uri color = YELLOW }
    surfaces["coping"] = { material = trackway.material texture = trackway.uri color = COPING }
    surfaces["wall"] = { material = wall_tiles.material texture = wall_tiles.uri color = WALL_TILE }
    surfaces["track_wall"] = { material = track_wall_tiles.material texture = track_wall_tiles.uri color = WALL_TILE }
    surfaces["ceiling"] = { material = overhead.material texture = overhead.uri
        color = [ceiling[0], ceiling[1], ceiling[2], 1.0] }

    // Faces are -X, +X, -Y, +Y, -Z, +Z (west, east, down, up, south, north).
    let divider_x = 0.0
    if alcove { divider_x = (lanes[2].x0 + lanes[2].x1) / 2.0 }
    let east_half = { boxes = [] trim = [] rows = [] bevels = [] }
    let west_half = { boxes = [] trim = [] rows = [] bevels = [] }
    fn side_at(x: f32) -> any {
        if alcove && x < divider_x { return west_half }
        return east_half
    }
    fn trim_run(x: f32, z: f32, yaw: f32, span: f32) {
        side_at(x).trim.push({ x = x z = z yaw = yaw length = span })
    }
    // An outside corner's border, round from yaw through yaw + turn.
    fn trim_corner(x: f32, z: f32, yaw: f32, turn: f32) {
        side_at(x).trim.push({ x = x z = z yaw = yaw turn = turn })
    }
    fn add(min: vec3, max: vec3, faces: any) {
        side_at((min[0] + max[0]) / 2.0).boxes.push({ min = min max = max faces = faces })
    }
    fn strip(x0: f32, x1: f32, surface: str) {
        if x1 - x0 > 0.001 {
            add([x0, 0.0, z0], [x1, TACTILE_RAISE, z1], [surface, surface, surface, surface, surface, surface])
        }
    }

    // The trackways (each run of tracks and dividers between platforms):
    // the trackbed and the ceiling over it, out under a side wall.
    let opening = Math.max(-section.opening[0], section.opening[1])
    let meets_tunnel = opening <= s.trackway_half + 0.01 && section.track_x <= s.track_x + 0.01
    let runs = []
    let run = { open = false x0 = 0.0 x1 = 0.0 }
    for lane in lanes {
        if lane.kind == "platform" {
            if run.open { runs.push([run.x0, run.x1]) run.open = false }
        } else {
            if !run.open { run.x0 = lane.x0 run.open = true }
            run.x1 = lane.x1
        }
    }
    if run.open { runs.push([run.x0, run.x1]) }
    for span in runs {
        let x0 = span[0]
        let x1 = span[1]
        if x0 == section.left { x0 = x0 - t }
        if x1 == section.right { x1 = x1 + t }
        add([x0, bottom, z0], [x1, s.slab_top, z1], ["dark", "dark", "dark", "trough_floor", "dark", "dark"])
        add([x0, s.track_ceiling, z0], [x1, roof, z1], ["dark", "dark", "track_ceiling", "dark", "dark", "dark"])
        // A station as wide as the tunnel meets it with no flare between: a
        // lintel at each end from its ceiling down to the tunnel's, which is
        // lower.
        if meets_tunnel {
            let lintel = ["dark", "dark", "track_ceiling", "dark", "dark", "dark"]
            add([x0, s.tunnel_ceiling, z0], [x1, s.track_ceiling, z0 + t], lintel)
            add([x0, s.tunnel_ceiling, z1 - t], [x1, s.track_ceiling, z1], lintel)
        }
    }
    // A track at the side: the wall across it, dark below the platforms'
    // height, tiled above.
    if lanes[0].kind != "platform" {
        let x = section.left
        add([x - t, s.slab_top, z0], [x, 0.0, z1], ["dark", "trough_side", "dark", "dark", "dark", "dark"])
        add([x - t, 0.0, z0], [x, s.track_ceiling, z1], ["dark", "track_wall", "dark", "dark", "dark", "dark"])
    }
    if lanes[last].kind != "platform" {
        let x = section.right
        add([x, s.slab_top, z0], [x + t, 0.0, z1], ["trough_side", "dark", "dark", "dark", "dark", "dark"])
        add([x, 0.0, z0], [x + t, s.track_ceiling, z1], ["track_wall", "dark", "dark", "dark", "dark", "dark"])
    }
    // A divider's base, up from the trackbed to the platforms' height.
    for lane in lanes {
        if lane.kind == "divider" {
            add([lane.x0, s.slab_top, z0], [lane.x1, 0.0, z1], ["trough_side", "trough_side", "dark", "coping", "dark", "dark"])
        }
    }

    // Platforms. The strip's edges sit on dome-cell boundaries (multiples
    // of the pitch); light rows hang along each edge beside a track.
    for i in range(len(lanes)) {
        let lane = lanes[i]
        if lane.kind == "platform" {
            // What's beside each edge: a lane's kind, or "wall".
            let west = "wall"
            let east = "wall"
            if i > 0 { west = lanes[i - 1].kind }
            if i < last { east = lanes[i + 1].kind }
            let x0 = lane.x0
            let x1 = lane.x1
            let xa = x0
            let xb = x1
            if west == "wall" { xa = x0 - t }
            if east == "wall" && !alcove { xb = x1 + t }
            let west_face = "dark"
            let east_face = "dark"
            if west == "track" { west_face = "trough_side" }
            if east == "track" { east_face = "trough_side" }
            add([x0, bottom, z0], [x1, 0.0, z1], [west_face, east_face, "dark", "floor", "dark", "dark"])
            if west == "track" {
                let strip_in = Math.ceil(x0 / pitch) * pitch
                strip(x0, strip_in, "coping")
                strip(strip_in, strip_in + TACTILE_DOMES * pitch, "tactile")
                side_at(x0).rows.push(x0 + LIGHT_INSET)
            }
            if east == "track" {
                let strip_in = Math.floor(x1 / pitch) * pitch
                strip(strip_in, x1, "coping")
                strip(strip_in - TACTILE_DOMES * pitch, strip_in, "tactile")
                side_at(x1).rows.push(x1 - LIGHT_INSET)
            }
            // Side walls, including the returns into Union's east recess.
            if west == "wall" {
                add([x0 - t, 0.0, z0], [x0, PEDESTRIAN_CEILING, z1], ["dark", "wall", "dark", "dark", "dark", "dark"])
            }
            if west == "wall" || west == "divider" { trim_run(x0, 0.0, 0.0, length - 2.0 * t) }
            if east == "wall" && alcove {
                let back = alcove.back
                let a = alcove.z0
                let b = alcove.z1
                let high = UNION_ALCOVE_CEILING
                add([x1, 0.0, z0], [x1 + t, PEDESTRIAN_CEILING, a - t], ["wall", "dark", "dark", "dark", "dark", "dark"])
                add([x1, 0.0, b + t], [x1 + t, PEDESTRIAN_CEILING, z1], ["wall", "dark", "dark", "dark", "dark", "dark"])
                add([back, 0.0, a - t], [back + t, high, b + t], ["wall", "dark", "dark", "dark", "dark", "dark"])
                add([x1, 0.0, a - t], [back, high, a], ["wall", "dark", "dark", "dark", "dark", "wall"])
                add([x1, 0.0, b], [back, high, b + t], ["wall", "dark", "dark", "dark", "wall", "dark"])
                add([x1, bottom, a], [back, 0.0, b], ["dark", "dark", "dark", "floor", "dark", "dark"])
                let over = ["dark", "wall", "ceiling", "dark", "wall", "wall"]
                if options.union_concourse == true {
                    // Round the doorway to the concourse, its floor slab
                    // (0.3 m) running through under it.
                    let low = alcove.landing.y - 0.3
                    let head = alcove.landing.y + 2.4
                    add([x1, PEDESTRIAN_CEILING, a], [x1 + 0.48, low, b], over)
                    add([x1, low, a], [x1 + 0.48, head, alcove.door_z[0]], over)
                    add([x1, low, alcove.door_z[1]], [x1 + 0.48, head, b], over)
                    add([x1, head, a], [x1 + 0.48, high, b], over)
                } else {
                    add([x1, PEDESTRIAN_CEILING, a], [x1 + 0.48, high, b], ["dark", "wall", "ceiling", "dark", "dark", "dark"])
                }
                add([x1 + 0.48, high, a], [back + t, high + 0.3, b], ["dark", "dark", "ceiling", "dark", "dark", "dark"])
                trim_run(x1, (z0 + t + a) / 2.0, Math.pi, a - z0 - t)
                trim_run(x1, (b + z1 - t) / 2.0, Math.pi, z1 - t - b)
                trim_run(back, (a + b) / 2.0, Math.pi, b - a)
                trim_run((x1 + back) / 2.0, a, -Math.pi / 2.0, back - x1)
                trim_run((x1 + back) / 2.0, b, Math.pi / 2.0, back - x1)
                trim_corner(x1, a, Math.pi, Math.pi / 2.0)
                trim_corner(x1, b, Math.pi / 2.0, Math.pi / 2.0)
            } else if east == "wall" {
                let faces = ["wall", "dark", "dark", "dark", "wall", "wall"]
                if options.east_doorways {
                    // The wall on from the last doorway (or the end), and
                    // its skirting, which stops at the end walls.
                    let from = z0
                    let skirt = z0 + t
                    for doorway in options.east_doorways {
                        let a = doorway.z - doorway.width / 2.0
                        let b = doorway.z + doorway.width / 2.0
                        add([x1, 0.0, from], [x1 + t, PEDESTRIAN_CEILING, a], faces)
                        add([x1, doorway.height, a], [x1 + t, PEDESTRIAN_CEILING, b], faces)
                        trim_run(x1, (skirt + a) / 2.0, Math.pi, a - skirt)
                        from = b
                        skirt = b
                    }
                    add([x1, 0.0, from], [x1 + t, PEDESTRIAN_CEILING, z1], faces)
                    trim_run(x1, (skirt + z1 - t) / 2.0, Math.pi, z1 - t - skirt)
                } else {
                    add([x1, 0.0, z0], [x1 + t, PEDESTRIAN_CEILING, z1], ["wall", "dark", "dark", "dark", "dark", "dark"])
                    trim_run(x1, 0.0, Math.pi, length - 2.0 * t)
                }
            }
            if east == "divider" { trim_run(x1, 0.0, Math.pi, length - 2.0 * t) }
            trim_run((x0 + x1) / 2.0, z0 + t, -Math.pi / 2.0, x1 - x0)
            let end_door = options.end_doorway
            if end_door {
                let side = (x1 - x0 - end_door.width) / 2.0
                trim_run(x0 + side / 2.0, z1 - t, Math.pi / 2.0, side)
                trim_run(x1 - side / 2.0, z1 - t, Math.pi / 2.0, side)
            } else {
                trim_run((x0 + x1) / 2.0, z1 - t, Math.pi / 2.0, x1 - x0)
            }
            // The ceiling, flat between the bevels down to the tracks'
            // ceiling at each edge beside a trackway. Both stop at the end
            // walls.
            let flat0 = xa
            let flat1 = xb
            if west != "platform" && west != "wall" {
                flat0 = x0 + BEVEL_RUN
                side_at(x0).bevels.push({ edge = x0 out = -1.0 })
            }
            if east != "platform" && east != "wall" {
                flat1 = x1 - BEVEL_RUN
                side_at(x1).bevels.push({ edge = x1 out = 1.0 })
            }
            let hole = options.ceiling_opening
            if hole {
                let mid = (x0 + x1) / 2.0
                let edges = ["ceiling", "ceiling", "ceiling", "dark", "ceiling", "ceiling"]
                add([flat0, PEDESTRIAN_CEILING, z0 + t], [flat1, ceiling_top, hole.z0], edges)
                add([flat0, PEDESTRIAN_CEILING, hole.z1], [flat1, ceiling_top, z1 - t], edges)
                add([flat0, PEDESTRIAN_CEILING, hole.z0], [mid - hole.half_width, ceiling_top, hole.z1], edges)
                add([mid + hole.half_width, PEDESTRIAN_CEILING, hole.z0], [flat1, ceiling_top, hole.z1], edges)
            } else {
                add([flat0, PEDESTRIAN_CEILING, z0 + t], [flat1, ceiling_top, z1 - t], ["dark", "dark", "ceiling", "dark", "dark", "dark"])
            }
            // End walls, tiled inside, up to the platform's ceiling (a platform between
            // tracks faces the tunnel or flare beyond). They stand inside
            // the station's length: a wall reaching past its end shared a
            // tunnel wall's space and z-fought its start face.
            add([xa, 0.0, z0], [xb, ceiling_top, z0 + t], ["dark", "dark", "dark", "dark", "dark", "wall"])
            let end_faces = ["dark", "dark", "dark", "dark", "wall", "dark"]
            if end_door {
                let a = (x0 + x1 - end_door.width) / 2.0
                let b = a + end_door.width
                let round = ["wall", "wall", "wall", "dark", "wall", "dark"]
                add([xa, 0.0, z1 - t], [a, ceiling_top, z1], round)
                add([b, 0.0, z1 - t], [xb, ceiling_top, z1], round)
                add([a, end_door.height, z1 - t], [b, ceiling_top, z1], round)
            } else {
                add([xa, 0.0, z1 - t], [xb, ceiling_top, z1], end_faces)
            }
        }
    }

    let root = T { name = name }
    east_half.root = root
    if alcove {
        east_half.root = T { name = name + "_east" }
        west_half.root = T { name = name + "_west" }
    }
    if options.label != null {
        let label = options.label
        for side in [-1.0, 1.0] {
            let x = section.right - 0.005
            if side < 0.0 { x = section.left + 0.005 }
            // The text faces local +Z: turn that off the side wall.
            let sign = T.position(x, PEDESTRIAN_CEILING * 2.0 / 3.0, 0.0).rotation(0.0, -side * Math.pi / 2.0, 0.0) {
                name = name + "_name_" + side
                Raycastable.disabled()
                // Text sits with its top-left at its position.
                T.position(-len(label) * SIGN_LETTER / 2.0, SIGN_LETTER / 2.0, 0.012).scale(SIGN_LETTER, SIGN_LETTER, SIGN_LETTER) {
                    Text { label C.rgba(SIGN_INK[0], SIGN_INK[1], SIGN_INK[2], 1.0) }
                }
            }
            side_at(x).root.attach(sign)
        }
    }
    fn finish_side(side: any, suffix: str) {
        let shell = T { name = name + "_shell" + suffix }
        side.root.attach(shell)
        Geometry.box_shell(shell, { boxes = side.boxes surfaces = surfaces })
        let skirting = subway_platform_trim(name + "_skirting" + suffix, side.trim, trackway)
        side.root.attach(skirting)
        // Each bevel: a slab whose underside runs from the tracks' ceiling
        // at its platform edge up to the platform's ceiling BEVEL_RUN in
        // (`out` is the side the track is on), reaching back into the
        // corner, between the end walls.
        let slope = BEVEL_RUN / Math.cos(CEILING_SLOPE)
        let bevels = CombineMesh {
            name = name + "_ceiling_bevels" + suffix
            overhead.material
            Texture.with_uri(overhead.uri)
            TextureFiltering.linear()
            for bevel in side.bevels {
                let mid = [bevel.edge - bevel.out * BEVEL_RUN / 2.0, s.track_ceiling + CEILING_STEP / 2.0]
                let normal = [bevel.out * Math.sin(CEILING_SLOPE), Math.cos(CEILING_SLOPE)]
                T.position(mid[0] + normal[0] * BEVEL_THICK / 2.0, mid[1] + normal[1] * BEVEL_THICK / 2.0, 0.0)
                    .rotation(0.0, 0.0, -bevel.out * CEILING_SLOPE).scale(slope + 0.05, BEVEL_THICK, length - 2.0 * t) {
                    R.cube() { C.rgba(ceiling[0], ceiling[1], ceiling[2], 1.0) }
                }
            }
        }
        side.root.attach(bevels)
        // Solid from just over the slope up to the ceiling's top.
        for bevel in side.bevels {
            for i in range(BEVEL_STEPS) {
                let far = (i + 1) / BEVEL_STEPS
                let under = s.track_ceiling + CEILING_STEP * far
                let x = bevel.edge - bevel.out * BEVEL_RUN * (i + 0.5) / BEVEL_STEPS
                let step = T.position(x, (under + ceiling_top) / 2.0, 0.0).scale(BEVEL_RUN / BEVEL_STEPS, ceiling_top - under, length - 2.0 * t) {
                    Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
                }
                side.root.attach(step)
            }
        }
    }
    finish_side(east_half, "")
    if alcove { finish_side(west_half, "_west") }
    if alcove {
        let additions = union_alcove_fittings({
            name = name + "_east_alcove" wall = section.right back = alcove.back
            start_z = alcove.z0 end_z = alcove.z1 pillar_height = PEDESTRIAN_CEILING
            concrete = trackway concourse = options.union_concourse == true
        })
        east_half.root.attach(additions)
        let recess_floor = T.position((section.right + alcove.back) / 2.0, -0.25, (alcove.z0 + alcove.z1) / 2.0) {
            Zone.cube([(alcove.back - section.right) / 2.0, 0.25, (alcove.z1 - alcove.z0) / 2.0]) {
                Collidable.static().friction(0.85) {}
            }
        }
        east_half.root.attach(recess_floor)
    }
    // The shell's colliders arrive when its bake does; the platforms are
    // solid from the start so nobody standing on one falls through first.
    for lane in lanes {
        if lane.kind == "platform" {
            let floor_solid = T.position((lane.x0 + lane.x1) / 2.0, -0.25, 0.0).scale(lane.x1 - lane.x0, 0.5, length) {
                Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
            }
            side_at((lane.x0 + lane.x1) / 2.0).root.attach(floor_solid)
        }
        if lane.kind == "divider" {
            root.attach(divider(name + "_divider", lane.x0, lane.x1, length, rail_metal, options.union_east_alcove == true))
        }
    }

    // Tube lights along each platform edge beside a track, as many rows as
    // fit, every row of the station in one pair of meshes (lamps, spacers).
    let row_length = platform_tube_light_length({ name = name + "_tube_light" })
    let rows = Math.max(1, Math.floor((length - LIGHT_ROW_GAP) / (row_length + LIGHT_ROW_GAP)))
    let span = rows * row_length + (rows - 1) * LIGHT_ROW_GAP
    fn lights_for_side(side: any, suffix: str) {
        let positions = []
        for x in side.rows {
            for i in range(rows) {
                let z = -span / 2.0 + row_length / 2.0 + i * (row_length + LIGHT_ROW_GAP)
                positions.push([x, LIGHT_Y, z])
            }
        }
        let lights = platform_tube_lights(name + "_tube_lights" + suffix, positions, { name = name + "_tube_lights" + suffix })
        side.root.attach(lights.root)
    }
    lights_for_side(east_half, "")
    if alcove { lights_for_side(west_half, "_west") }

    for i in range(len(section.tracks)) {
        let track = T.position(section.tracks[i], 0.0, 0.0) {
            electric_track_lod(name + "_track_" + i, length, s.gauge, 0.7, s.rail_y, PLATE_COLOR, RAIL_COLOR, rail_metal)
        }
        side_at(section.tracks[i]).root.attach(track)
    }
    let east_extent = section.right
    if alcove { east_extent = alcove.back }
    return { root = root length = length track_x = section.track_x section = section east_extent = east_extent room_top = room_top
        east = east_half.root west = west_half["root"] divider_x = divider_x
        platform_ceiling = PEDESTRIAN_CEILING alcove = alcove }
}
