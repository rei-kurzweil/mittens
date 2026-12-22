import { platform_floor_surface, tactile_strip_surface, platform_wall_surface, platform_brick_wall_surface, platform_concrete_surface, TACTILE_DOME_PITCH } from "./materials/subway_platform_surfaces.mms"
import { anime_surface } from "./materials/anime_surface.mms"
import { electric_track_lod, PLATE_COLOR } from "./trains/electric_track.mms"
import { platform_tube_lights, platform_tube_light_length } from "./platform_tube_light.mms"

// A subway station: two side platforms with the two tracks between them,
// like most of the TTC's Line 1 downtown. Built as one box shell
// (Geometry.box_shell: one mesh per surface, solid to stand on).
//
//   - Pedestrian side: big 75 cm floor tiles with soft noise, a thick
//     yellow tactile strip along the edge (raised domes, normal mapped so
//     the lights pick them out), white tiled back and end walls, and a warm
//     off-white concrete ceiling with a continuous tube light along each
//     platform near its edge.
//   - Train side: the trackbed, the walls under the platform edges, the
//     higher ceiling over the tracks and the bulkheads down to the
//     pedestrian ceiling are dark grey concrete.
//
// Frame: the tracks run along local Z, centred on the origin; y = 0 is the
// platform floor. Both ends are open over the tracks for tunnels
// (subway_tunnel.mms, which uses SUBWAY_SECTION) and walled over the
// platforms. label (optional) puts the station's name on each back wall,
// halfway along and two thirds up, in medium grey letters 14 cm high.
// wall_tiles (optional): "square" (25 cm pool tiles, the default) or
// "brick" (30 x 15 cm tiles, every other row offset). Returns { root, length, track_x } (attach root).
type SubwayStationPlatformOptions = {
    name: str,
    label?: str,
    wall_tiles?: str,
    length?: f32,
    platform_width?: f32,
    ceiling_color?: vec3
}

// The cross-section stations and tunnels share. Track centres sit
// track_x either side of the middle; the trackway (between the platform
// edges, and the tunnels' inside) is trackway_half either side; the
// trackbed's top is slab_top under the platform floor, the rail heads'
// top rail_y; the ceiling over the tracks is track_ceiling up.
export let SUBWAY_SECTION: any = {
    track_x = 1.9
    trackway_half = 3.5
    slab_top = -1.3
    rail_y = -1.08
    track_ceiling = 4.4
    gauge = 1.495
    wall = 0.4
    slab = 0.5
}
let PEDESTRIAN_CEILING = 3.4
// The tactile strip is this many domes wide (60 cm). Its texture is laid
// by world position, so the strip's edges are snapped to the dome grid
// (a half pitch either side of the outer domes); the gap between the
// platform edge and the strip is a light concrete coping. Exact while the
// station sits on the 6 cm grid and square to the world axes (as at the
// origin); a station placed elsewhere shifts the domes within the strip.
let TACTILE_DOMES = 10
let COPING = [0.78, 0.77, 0.74, 1.0]
let TACTILE_RAISE = 0.008
// The tube lights hang this far in from the platform edge.
let LIGHT_INSET = 0.8
let LIGHT_ROW_GAP = 2.0
// The station's name on its back walls: medium grey letters this high (and
// about as wide), no plate (as the real platforms' are, subtle).
let SIGN_LETTER = 0.14
let SIGN_INK = [0.42, 0.42, 0.43]

let DARK = [0.20, 0.20, 0.22, 1.0]
// The track trough reads darkest: its floor nearly black, the ceiling over
// it dark, its sides (down from the platform edges) between the two.
let TROUGH_FLOOR = [0.07, 0.07, 0.08, 1.0]
let TROUGH_SIDE = [0.10, 0.10, 0.11, 1.0]
let TRACK_CEILING = [0.12, 0.12, 0.13, 1.0]
let FLOOR = [0.80, 0.79, 0.76, 1.0]
let YELLOW = [0.98, 0.76, 0.08, 1.0]
let WALL_TILE = [0.90, 0.92, 0.93, 1.0]
// Warm off-white, so the lights and their glow stand out against it.
let CEILING = [0.96, 0.92, 0.84]
let STEEL = [0.55, 0.57, 0.60]

export fn subway_station_platform(options: SubwayStationPlatformOptions) -> any {
    let name = options.name
    let length = 150.0
    let width = 6.0
    let ceiling = CEILING
    if options.length != null { length = options.length }
    if options.platform_width != null { width = options.platform_width }
    if options.ceiling_color != null { ceiling = options.ceiling_color }
    let s = SUBWAY_SECTION
    let w = s.trackway_half
    let t = s.wall
    let back = w + width
    let z0 = -length / 2.0
    let z1 = length / 2.0
    let bottom = s.slab_top - s.slab
    let roof = s.track_ceiling + 0.3

    let floor = platform_floor_surface("middle")
    let tactile = tactile_strip_surface("middle")
    let wall_tiles = platform_wall_surface("middle")
    if options.wall_tiles == "brick" { wall_tiles = platform_brick_wall_surface("middle") }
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
    surfaces["ceiling"] = { material = overhead.material texture = overhead.uri
        color = [ceiling[0], ceiling[1], ceiling[2], 1.0] }

    // Faces are -X, +X, -Y, +Y, -Z, +Z. On a platform's side (side 1: +X,
    // side -1: -X) "inner" faces the tracks and "outer" faces away.
    let boxes = []
    fn sided(side: f32, x0: f32, x1: f32, y0: f32, y1: f32, za: f32, zb: f32, inner: str, outer: str, down: str, up: str, south: str, north: str) {
        let lo = x0 * side
        let hi = x1 * side
        let faces = [inner, outer, down, up, south, north]
        if side < 0.0 {
            lo = -x1
            hi = -x0
            faces = [outer, inner, down, up, south, north]
        }
        boxes.push({ min = [lo, y0, za] max = [hi, y1, zb] faces = faces })
    }
    // The strip's edges on dome-cell boundaries (multiples of the pitch).
    let strip_in = Math.ceil(w / TACTILE_DOME_PITCH) * TACTILE_DOME_PITCH
    let strip_out = strip_in + TACTILE_DOMES * TACTILE_DOME_PITCH
    // The trackbed and the ceiling over the tracks.
    boxes.push({ min = [-w, bottom, z0] max = [w, s.slab_top, z1]
        faces = ["dark", "dark", "dark", "trough_floor", "dark", "dark"] })
    boxes.push({ min = [-w, s.track_ceiling, z0] max = [w, roof, z1]
        faces = ["dark", "dark", "track_ceiling", "dark", "dark", "dark"] })
    for side in [-1.0, 1.0] {
        sided(side, w, back, bottom, 0.0, z0, z1, "trough_side", "dark", "dark", "floor", "dark", "dark")
        if strip_in - w > 0.001 {
            sided(side, w, strip_in, 0.0, TACTILE_RAISE, z0, z1, "coping", "coping", "coping", "coping", "coping", "coping")
        }
        sided(side, strip_in, strip_out, 0.0, TACTILE_RAISE, z0, z1, "tactile", "tactile", "tactile", "tactile", "tactile", "tactile")
        sided(side, back, back + t, 0.0, PEDESTRIAN_CEILING, z0, z1, "wall", "dark", "dark", "dark", "dark", "dark")
        sided(side, w, back + t, PEDESTRIAN_CEILING, PEDESTRIAN_CEILING + 0.3, z0, z1, "dark", "dark", "ceiling", "dark", "dark", "dark")
        // The bulkhead from the pedestrian ceiling up to the tracks' ceiling.
        sided(side, w, w + 0.3, PEDESTRIAN_CEILING + 0.3, roof, z0, z1, "track_ceiling", "dark", "dark", "dark", "dark", "dark")
        // End walls over the platform, tiled on their inside. They stand
        // inside the station's length: a tunnel starts at the station's end,
        // so a wall reaching past it shared the tunnel wall's space and its
        // tiles z-fought the tunnel's dark start face.
        sided(side, w, back + t, 0.0, PEDESTRIAN_CEILING, z0, z0 + t, "dark", "dark", "dark", "dark", "dark", "wall")
        sided(side, w, back + t, 0.0, PEDESTRIAN_CEILING, z1 - t, z1, "dark", "dark", "dark", "dark", "wall", "dark")
    }

    let root = T { name = name }
    if options.label != null {
        let label = options.label
        for side in [-1.0, 1.0] {
            // The text faces local +Z: turn that off the back wall.
            let sign = T.position(side * (back - 0.005), PEDESTRIAN_CEILING * 2.0 / 3.0, 0.0).rotation(0.0, -side * Math.pi / 2.0, 0.0) {
                name = name + "_name_" + side
                Raycastable.disabled()
                // Text sits with its top-left at its position.
                T.position(-len(label) * SIGN_LETTER / 2.0, SIGN_LETTER / 2.0, 0.012).scale(SIGN_LETTER, SIGN_LETTER, SIGN_LETTER) {
                    Text { label C.rgba(SIGN_INK[0], SIGN_INK[1], SIGN_INK[2], 1.0) }
                }
            }
            root.attach(sign)
        }
    }
    let shell = T { name = name + "_shell" }
    root.attach(shell)
    Geometry.box_shell(shell, { boxes = boxes surfaces = surfaces })
    // The shell's colliders arrive when its bake does; the platforms are
    // solid from the start so nobody standing on one falls through first.
    for side in [-1.0, 1.0] {
        let floor_solid = T.position(side * (w + back) / 2.0, -0.25, 0.0).scale(width, 0.5, length) {
            Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
        }
        root.attach(floor_solid)
    }

    // Tube lights near each platform edge, as many rows as fit.
    let row_length = platform_tube_light_length({ name = name + "_tube_light" })
    let rows = Math.max(1, Math.floor((length - LIGHT_ROW_GAP) / (row_length + LIGHT_ROW_GAP)))
    let span = rows * row_length + (rows - 1) * LIGHT_ROW_GAP
    // Every row of the station in one pair of meshes (lamps, spacers).
    let row_positions = []
    for side in [-1.0, 1.0] {
        for i in range(rows) {
            let z = -span / 2.0 + row_length / 2.0 + i * (row_length + LIGHT_ROW_GAP)
            row_positions.push([side * (w + LIGHT_INSET), PEDESTRIAN_CEILING, z])
        }
    }
    let lights = platform_tube_lights(name + "_tube_lights", row_positions, { name = name + "_tube_lights" })
    root.attach(lights.root)

    for side in [-1.0, 1.0] {
        let track = T.position(side * s.track_x, 0.0, 0.0) {
            electric_track_lod(name + "_track_" + side, length, s.gauge, 0.7, s.rail_y, PLATE_COLOR, STEEL, rail_metal)
        }
        root.attach(track)
    }
    return { root = root length = length track_x = s.track_x }
}
