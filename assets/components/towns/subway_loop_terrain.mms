import { anime_surface_definition } from "../materials/anime_surface.mms"
import { vertex_lambert_rim } from "../materials/pickup_cut_lambert.mms"
import { cartoon_grass, cartoon_grass_dome } from "../materials/cartoon_grass.mms"
import { ground_surface } from "../materials/ground_surfaces.mms"
import { railroad_arc_lod, railroad_track_lod } from "../trains/railroad_lod.mms"
import { subway_line_segments, subway_pool_footprint } from "./subway_loop_layout.mms"
import { pool_tile_material } from "../materials/pool_tiles.mms"
import { pool_building } from "../buildings/pool_building.mms"
import { small_house } from "../buildings/small_house.mms"
import { low_rise_building } from "../buildings/low_rise_building.mms"
import { sakura_tree } from "../plants/sakura_tree.mms"
import { fluorescent_light } from "../fluorescent_light.mms"
import { destroyable_boxes } from "../destroyable_boxes.mms"
import { far_stand_in } from "../far_stand_in.mms"

// The Subway Station map's ground, mountain, tunnel and track
// (subway_loop_layout has the plan), in three groups:
//   root (always there): the grass plain with a hill, the long terrace with
//     its dirt banks, the mountain's dirt cliffs and slanted grassy top, the
//     plateaus beside it, the floor under the mountain, the portals, and a
//     short platform at each end of the line;
//   entrances: { west, east }: each the tunnel, track and a lamp from
//     halfway round its curve out to the portal, in root, for the scene's
//     room graph to draw as a room each (views);
//   build_interior(): the rest of the tunnel and track under the mountain
//     and its lamps (the scene adds the stations and the security wing);
//   build_exterior(player): the long runs of track, the blossom trees and three
//     pool buildings along the east run.
// (The parked pickups are the scene's, always loaded: building one bakes
// its ambient occlusion, too slow for the way out of the tunnel.)
// The scene builds and removes the two groups as the player goes in and out
// of the mountain.
//
// Returns { root, shell (the plain, terrace, cliffs, plateaus, hill and end
// platforms as drawn), top (the mountain's grassy top as drawn), dark (the
// stations' dark surface), build_interior(), build_exterior(player) } (each build
// returns a new root to attach). Switch shell and top with set_rendered
// while the outside can't be seen (their collision stays).

// A light, soft pastel green (bright, not too saturated) that stays green
// under the sun and in shade.
let GRASS = {
    albedo = [0.66, 0.88, 0.60] shade_color = [0.50, 0.58, 0.56] lit_threshold = 1.2
    fade_near = 10.0 fade_far = 18.0
}
let GRASS_TEXTURE = "assets/textures/grass/cartoon-grass-tufts.png"
// Ring pieces are chords about this long along the track.
let CHORD = 2.0

// The stations' surface: dark grey, shading hard to near black away from
// the lights.
export fn subway_dark_surface() -> any {
    return Material(anime_surface_definition("middle")).inputs({
        shade_color = [0.10, 0.10, 0.13]
        shade_strength = 0.92
        shade_threshold = 0.15
        lit_threshold = 0.9
        rim_color = [0.70, 0.75, 0.85]
        rim_strength = 0.05
        rim_power = 4.0
    })
}

// The loop tunnel's walls and ceiling: per-vertex lambert (flat on each
// face; the tunnel is built of 2 m pieces, so lights still pool), dark away
// from the lights, with a cool rim light so the curve reads in the dark.
fn subway_tunnel_surface() -> any {
    return vertex_lambert_rim("middle", {
        minimum_light = 0.05
        rim_strength = 0.22
        rim_power = 3.0
        rim_color = [0.55, 0.62, 0.78]
    })
}

fn cube(position: vec3, size: vec3, color: vec3) -> any {
    return T.position(position[0], position[1], position[2]).scale(size[0], size[1], size[2]) {
        R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
    }
}
fn solid(position: vec3, size: vec3) -> any {
    return T.position(position[0], position[1], position[2]).scale(size[0], size[1], size[2]) {
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
    }
}
// A box spanning [x0, x1] x [y0, y1] x [z0, z1].
fn span(x0: f32, x1: f32, y0: f32, y1: f32, z0: f32, z1: f32) -> any {
    return { position = [(x0 + x1) / 2.0, (y0 + y1) / 2.0, (z0 + z1) / 2.0] size = [x1 - x0, y1 - y0, z1 - z0] }
}

// A chord of a ring at yaw angle: radial width, from y0 to y1, chord long.
fn ring_piece(angle: f32, radius: f32, width: f32, y0: f32, y1: f32, chord: f32, color: vec3) -> any {
    return T.rotation(0.0, angle, 0.0) {
        T.position(radius, (y0 + y1) / 2.0, 0.0).scale(width, y1 - y0, chord) {
            R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
        }
    }
}
fn ring_solid(angle: f32, radius: f32, width: f32, y0: f32, y1: f32, chord: f32) -> any {
    return T.rotation(0.0, angle, 0.0) {
        T.position(radius, (y0 + y1) / 2.0, 0.0).scale(width, y1 - y0, chord) {
            Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
        }
    }
}

// The angles (centres) of CHORD-long pieces round [start, end] at radius.
fn ring_angles(radius: f32, start: f32, end: f32) -> any {
    let count = Math.floor((end - start) * radius / CHORD) + 1
    let step = (end - start) / count
    let angles = []
    for i in range(count) { angles.push(start + (i + 0.5) * step) }
    return { angles = angles step = step }
}
fn chord_length(radius: f32, step: f32) -> f32 { return 2.0 * radius * Math.sin(step / 2.0) + 0.06 }

// Bliss's hill: a sphere mesh scaled to a low dome sunk to 60% of its
// height, colliding as one large sphere fitted to it. [x, z, base radius, height].
let DOME_SINK = 0.6
fn hill(position_xz: vec2, ground_y: f32, base_radius: f32, height: f32) -> any {
    let top = height * 1.024
    let rim = base_radius * 1.012
    let sphere_radius = (rim * rim + top * top) / (2.0 * top)
    let dome_height = height / (1.0 - DOME_SINK)
    let dome_radius = base_radius / Math.sqrt(1.0 - DOME_SINK * DOME_SINK)
    let center = [position_xz[0], ground_y - DOME_SINK * dome_height, position_xz[1]]
    let dome_grass = cartoon_grass_dome("far", center, [dome_radius, dome_height, dome_radius], GRASS)
    return T {
        name = "subway_hill"
        T.position(center[0], center[1], center[2]).scale(dome_radius * 2.0, dome_height * 2.0, dome_radius * 2.0) {
            R.sphere() {
                dome_grass C.rgba(1.0, 1.0, 1.0, 1.0)
                Texture.with_uri(GRASS_TEXTURE)
                TextureFiltering.linear()
            }
        }
        T.position(position_xz[0], ground_y + top - sphere_radius, position_xz[1]) {
            Zone.sphere(sphere_radius) { Collidable.static().friction(0.8) {} }
        }
    }
}

// Turn children (a list of components) about the X axis through (y, z) by
// slant radians, so what lies north (-Z) of that line rises.
fn slanted(y: f32, z: f32, slant: f32, children: any) -> any {
    return T.position(0.0, y, z).rotation(slant, 0.0, 0.0) {
        T.position(0.0, -y, -z) { for child in children { child } }
    }
}

// Plateaus beside the mountain: like it, dirt sides and a grassy top that
// rises away from its front edge. [x, z, width, depth, top y at the front,
// slant (radians), yaw (radians)]. Out of reach, so they don't collide.
let PLATEAUS = [
    [-165.0, -95.0, 80.0, 70.0, 11.0, 0.13, 0.3],
    [160.0, -70.0, 90.0, 80.0, 21.0, 0.08, -0.25],
]
fn plateau(spec: any, plain_y: f32, grass: any, dirt: any) -> any {
    let width = spec[2]
    let depth = spec[3]
    let top = spec[4]
    let deep = plain_y - 16.0
    let front = depth / 2.0
    return T.position(spec[0], 0.0, spec[1]).rotation(0.0, spec[6], 0.0) {
        name = "subway_plateau"
        Raycastable.disabled()
        T.position(0.0, top, front).rotation(spec[5], 0.0, 0.0) {
            T.position(0.0, -top, -front) {
                T.position(0.0, (deep + top - 0.05) / 2.0, 0.0).scale(width, top - 0.05 - deep, depth) {
                    R.cube() {
                        dirt.material C.rgba(1.0, 1.0, 1.0, 1.0)
                        Texture.with_uri(dirt.uri)
                        TextureFiltering.linear()
                    }
                }
                T.position(0.0, top - 0.025, 0.0).scale(width, 0.05, depth) {
                    R.cube() {
                        grass C.rgba(1.0, 1.0, 1.0, 1.0)
                        Texture.with_uri(GRASS_TEXTURE)
                        TextureFiltering.linear()
                    }
                }
            }
        }
    }
}

// Homes north of the line (their fronts, +Z, facing it): low-rise
// apartment buildings between the pool buildings, small houses at the west
// end and either side of the crossing road. [x, z, kind].
let HOMES = [
    [195.0, 24.0, "low_rise"], [265.0, 24.0, "low_rise"],
    [-130.0, 25.0, "house"], [-162.0, 25.0, "house"], [100.0, 22.0, "house"], [140.0, 20.0, "house"],
]
// Outside (the exterior group). Trees: [x, z, ""] on the terrace (or the
// mountain's top where z < 0), or [x, z, "plain"] on the plain below.
let TREES = [
    [0.0, 12.0, ""], [15.0, 22.0, ""], [-14.0, 8.0, ""], [0.0, 68.5, ""], [-40.0, 68.5, ""],
    [75.0, 68.5, ""], [150.0, 68.5, ""], [200.0, 68.5, ""], [-140.0, 68.5, ""], [-190.0, 8.0, ""],
    [-20.0, -18.0, ""], [30.0, -64.0, ""], [120.0, 95.0, "plain"], [-90.0, 95.0, "plain"],
]
// Pool buildings along the long east run, north of it, their street sides
// (+Z) facing the track.
// Far stand-ins (far_stand_in): from these distances on, buildings and
// trees outside draw as a few boxes. Boxes are relative to each thing's
// origin (buildings: footprint centre at ground level).
let BUILDING_FAR = 90.0
let TREE_FAR = 60.0
fn wall_box(width: f32, height: f32, depth: f32, color: vec3) -> any {
    return { position = [0.0, height / 2.0, 0.0] size = [width, height, depth] color = color }
}
fn roof_box(width: f32, depth: f32, base: f32, thickness: f32, color: vec3) -> any {
    return { position = [0.0, base + thickness / 2.0, 0.0] size = [width, thickness, depth] color = color }
}
// In the tree's own (unscaled) units: a trunk and a blossom block.
let TREE_BOXES = [
    { position = [0.0, 0.6, 0.0] size = [0.24, 1.2, 0.24] color = [0.42, 0.30, 0.24] },
    { position = [0.0, 2.0, 0.0] size = [2.6, 1.6, 2.6] color = [0.98, 0.78, 0.86] },
]
let POOL_BUILDINGS = [
    { name = "subway_pool_building_0" x = 160.0 z = 26.0 floors = 2 color = [0.88, 0.65, 0.73] },
    { name = "subway_pool_building_1" x = 230.0 z = 26.0 floors = 3 color = [0.94, 0.96, 0.97] },
    { name = "subway_pool_building_2" x = 300.0 z = 26.0 floors = 2 color = [0.64, 0.78, 0.86] },
]
export fn subway_loop_terrain(layout: any) -> any {
    let grass = cartoon_grass("far", GRASS)
    let dirt = ground_surface("dirt", "far")
    let gravel = ground_surface("gravel", "middle")
    let dark = subway_dark_surface()
    let metal = Material(anime_surface_definition("middle")).inputs({
        shade_color = [0.30, 0.32, 0.38] shade_strength = 0.6 shade_threshold = 0.1 lit_threshold = 1.4
        rim_color = [0.9, 0.92, 1.0] rim_strength = 0.2 rim_power = 3.0
    })
    let white = [1.0, 1.0, 1.0]
    let wall_color = [0.30, 0.31, 0.33]
    let floor_color = [0.22, 0.22, 0.24]
    // Ceilings darker than walls and floors.
    let ceiling_color = [0.14, 0.15, 0.17]
    let gravel_color = [0.78, 0.77, 0.75]
    let terrace = layout.terrace
    let mountain = layout.mountain
    let tunnel = layout.tunnel
    let hall = layout.hall
    let plain_y = layout.plain_y
    let top = mountain.top
    let half = layout.straight_half
    let r = layout.curve_radius
    let track_z = layout.straight_z
    let w = tunnel.half_width
    let t = 0.3

    // Grass: the plain and the terrace's top (the mountain's top is slanted,
    // below).
    // The plain stops at the mountain's back: the sea lies beyond
    // (subway_back_line).
    let grass_parts = [
        span(-500.0, 500.0, plain_y - 1.0, plain_y, mountain.min_z, 500.0),
        span(terrace.min_x, terrace.max_x, terrace.y - 0.05, terrace.y, 0.0, terrace.max_z),
    ]
    // Dirt: the terrace's banks and the mountain's south cliff, open below
    // the tunnel's height where each half circle passes out.
    let face = mountain.face
    let below = plain_y + 0.01
    let portal_x0 = half + r - w
    let portal_x1 = half + r + w
    let dirt_parts = [
        span(terrace.min_x, terrace.max_x, below, terrace.y - 0.05, 0.0, terrace.max_z),
        span(mountain.min_x, -portal_x1, below, top - 0.05, -face, 0.0),
        span(-portal_x0, portal_x0, below, top - 0.05, -face, 0.0),
        span(portal_x1, mountain.max_x, below, top - 0.05, -face, 0.0),
        span(-portal_x1, -portal_x0, tunnel.height, top - 0.05, -face, 0.0),
        span(portal_x0, portal_x1, tunnel.height, top - 0.05, -face, 0.0),
        span(-portal_x1, -portal_x0, below, terrace.y, -face, 0.0),
        span(portal_x0, portal_x1, below, terrace.y, -face, 0.0),
    ]
    // The cliff is solid (all of it but the terrace's banks).
    let cliff_solids = []
    for i in range(len(dirt_parts) - 1) { cliff_solids.push(dirt_parts[i + 1]) }
    // The mountain's top rises northward from the cliff's top edge
    // (mountain.slant radians), its side and back faces tilting with it and
    // reaching down past the plain.
    let deep = plain_y - 14.0
    // The back wall has a hole where the upper line goes through it (out to
    // subway_back_line's portal): a metre round its tunnel, from 1 m under
    // its floor to 1 m over its ceiling. The wall is turned with the top, so
    // the hole's heights are found in the wall's own (unturned) frame.
    let upper = layout.upper
    let wall_z = mountain.min_z + face / 2.0
    fn unturned_y(world_y: f32) -> f32 {
        return top + ((world_y - top) + wall_z * Math.sin(mountain.slant)) / Math.cos(mountain.slant)
    }
    let gap = { x0 = upper.tunnel_min_x - 0.6 x1 = upper.tunnel_max_x + 0.6
        y0 = unturned_y(upper.floor - 1.0) y1 = unturned_y(upper.ceiling + 1.0) }
    let slanted_dirt = [
        span(mountain.min_x, mountain.min_x + face, deep, top - 0.05, mountain.min_z, 0.0),
        span(mountain.max_x - face, mountain.max_x, deep, top - 0.05, mountain.min_z, 0.0),
        span(mountain.min_x, gap.x0, deep, top - 0.05, mountain.min_z, mountain.min_z + face),
        span(gap.x1, mountain.max_x, deep, top - 0.05, mountain.min_z, mountain.min_z + face),
        span(gap.x0, gap.x1, deep, gap.y0, mountain.min_z, mountain.min_z + face),
        span(gap.x0, gap.x1, gap.y1, top - 0.05, mountain.min_z, mountain.min_z + face),
    ]
    let slanted_dirt_cubes = []
    for part in slanted_dirt {
        let piece = cube(part.position, part.size, white)
        slanted_dirt_cubes.push(piece)
    }
    // The grass is cut round the pool hall, whose top pokes out (its
    // footprint in the slanted frame: z on the slope is z / cos(slant)).
    let pool_out = subway_pool_footprint(layout)
    let slope = Math.cos(mountain.slant)
    let hole = { x0 = pool_out.x0 x1 = pool_out.x1 z0 = pool_out.z0 / slope z1 = pool_out.z1 / slope }
    let slanted_grass = [
        span(mountain.min_x, mountain.max_x, top - 0.05, top, mountain.min_z, hole.z0),
        span(mountain.min_x, mountain.max_x, top - 0.05, top, hole.z1, 0.0),
        span(mountain.min_x, hole.x0, top - 0.05, top, hole.z0, hole.z1),
        span(hole.x1, mountain.max_x, top - 0.05, top, hole.z0, hole.z1),
    ]
    let slanted_grass_cubes = []
    for part in slanted_grass {
        let piece = cube(part.position, part.size, white)
        slanted_grass_cubes.push(piece)
    }

    // The line's pieces, by group. Under the mountain each quarter circle is
    // split at its middle: the half by the portal stays with the entrance;
    // the inner half, the station straight and the tunnel's lamps there go
    // with the interior. Beyond the portals the runs out and the turns stay;
    // the two long runs go with the exterior.
    let segments = subway_line_segments(layout)
    let quarter = Math.pi / 4.0
    let west_quarter = segments[3]
    let east_quarter = segments[5]
    // Inside each portal: the half curve. Outside it: the run out and the
    // turn, which go with the exterior (seen only from outside).
    let west_entrance_track = [{ kind = "arc" center = west_quarter.center radius = r from = Math.pi to = 3.0 * quarter }]
    let east_entrance_track = [{ kind = "arc" center = east_quarter.center radius = r from = quarter to = 0.0 }]
    let portal_track = [segments[1], segments[2], segments[6], segments[7]]
    let interior_track = [segments[4],
        { kind = "arc" center = west_quarter.center radius = r from = 3.0 * quarter to = Math.pi / 2.0 },
        { kind = "arc" center = east_quarter.center radius = r from = Math.pi / 2.0 to = quarter }]
    let exterior_track = [segments[0], segments[8]]
    // Tunnel quarter rings: [centre x, from angle, to angle].
    let west_entrance_rings = [[-half, 3.0 * quarter, Math.pi]]
    let east_entrance_rings = [[half, 0.0, quarter]]
    let interior_rings = [[-half, Math.pi / 2.0, 3.0 * quarter], [half, quarter, Math.pi / 2.0]]
    // The station straight's tunnel beyond the hall (the hall has its own walls).
    let straight_parts = []
    for side in [-1.0, 1.0] {
        let x0 = hall.max_x
        let x1 = half
        if side < 0.0 {
            x0 = -half
            x1 = hall.min_x
        }
        straight_parts.push(span(x0, x1, 0.0, tunnel.height, track_z - w - t, track_z - w))
        straight_parts.push(span(x0, x1, 0.0, tunnel.height, track_z + w, track_z + w + t))
        straight_parts.push(span(x0, x1, tunnel.height, tunnel.slab_top, track_z - w - t, track_z + w + t))
    }
    let tunnel_surface = subway_tunnel_surface()
    let sleepers = [0.27, 0.25, 0.23]
    let steel = [0.55, 0.57, 0.60]

    // The tunnel's walls and ceiling for quarter rings (and straight parts),
    // drawn and solid.
    fn tunnel_group(name: str, rings: any, parts: any) -> any {
        let pieces = []
        let solids = []
        for ring in rings {
            let around = ring_angles(r + w, ring[1], ring[2])
            let inner_chord = chord_length(r - w, around.step)
            let outer_chord = chord_length(r + w + t, around.step)
            let drawn = T.position(ring[0], 0.0, 0.0) {
                for angle in around.angles {
                    ring_piece(angle, r - w - t / 2.0, t, 0.0, tunnel.height, inner_chord, wall_color)
                    ring_piece(angle, r + w + t / 2.0, t, 0.0, tunnel.height, outer_chord, wall_color)
                    ring_piece(angle, r, 2.0 * (w + t), tunnel.height, tunnel.slab_top, outer_chord, ceiling_color)
                }
            }
            pieces.push(drawn)
            let walls = T.position(ring[0], 0.0, 0.0) {
                for angle in around.angles {
                    ring_solid(angle, r - w - t / 2.0, t, 0.0, tunnel.height, inner_chord)
                    ring_solid(angle, r + w + t / 2.0, t, 0.0, tunnel.height, outer_chord)
                }
            }
            solids.push(walls)
        }
        for part in parts {
            // Pieces above the tunnel's height are its ceiling.
            let part_color = wall_color
            if part.position[1] > tunnel.height { part_color = ceiling_color }
            let drawn_part = cube(part.position, part.size, part_color)
            pieces.push(drawn_part)
            let solid_part = solid(part.position, part.size)
            solids.push(solid_part)
        }
        return T {
            name = name
            CombineMesh { tunnel_surface for piece in pieces { piece } }
            for piece in solids { piece }
        }
    }

    // Gravel and rails for line pieces (straights and arcs).
    fn track_group(name: str, pieces: any) -> any {
        let gravel_parts = []
        let rail_parts = []
        for i in range(len(pieces)) {
            let piece = pieces[i]
            if piece.kind == "straight" {
                let dx = piece.to[0] - piece.from[0]
                let dz = piece.to[1] - piece.from[1]
                let length = Math.sqrt(dx * dx + dz * dz)
                let yaw = Math.atan2(dx, dz)
                let mid = [(piece.from[0] + piece.to[0]) / 2.0, (piece.from[1] + piece.to[1]) / 2.0]
                let bed = T.position(mid[0], 0.0, mid[1]).rotation(0.0, yaw, 0.0) {
                    cube([0.0, layout.ballast_top / 2.0, 0.0], [3.2, layout.ballast_top, length + 0.2], gravel_color)
                }
                gravel_parts.push(bed)
                let rails = T.position(mid[0], 0.0, mid[1]).rotation(0.0, yaw, 0.0) {
                    railroad_track_lod(name + "_" + i, length, layout.gauge, 0.7, layout.rail_y, sleepers, steel, metal)
                }
                rail_parts.push(rails)
            } else {
                let a0 = piece.from
                let a1 = piece.to
                if a1 < a0 {
                    a0 = piece.to
                    a1 = piece.from
                }
                let around = ring_angles(piece.radius, a0, a1)
                let chord = chord_length(piece.radius + 1.6, around.step)
                let bed = T.position(piece.center[0], 0.0, piece.center[1]) {
                    for angle in around.angles { ring_piece(angle, piece.radius, 3.2, 0.0, layout.ballast_top, chord, gravel_color) }
                }
                gravel_parts.push(bed)
                let rails = T.position(piece.center[0], 0.0, piece.center[1]) {
                    railroad_arc_lod(name + "_" + i, piece.radius, a0, a1, layout.gauge, 0.7, layout.rail_y, sleepers, steel, metal)
                }
                rail_parts.push(rails)
            }
        }
        return T {
            name = name
            CombineMesh {
                gravel.material
                Texture.with_uri(gravel.uri)
                TextureFiltering.linear()
                for part in gravel_parts { part }
            }
            for part in rail_parts { part }
        }
    }

    // Lights in the tunnel: a fixture along the ceiling's middle and a dim
    // lamp under it, at [centre x, angle].
    fn lamp_group(name: str, spots: any) -> any {
        let lamps = T { name = name }
        for i in range(len(spots)) {
            let spot_of = spots[i]
            let fixture = fluorescent_light({ name = name + "_" + i intensity = 1.4 distance = 16.0 })
            let spot = T.position(spot_of[0], 0.0, 0.0) {
                T.rotation(0.0, spot_of[1], 0.0) { T.position(r, tunnel.height, 0.0) { fixture } }
            }
            lamps.attach(spot)
        }
        return lamps
    }

    // Concrete frames round the two portals.
    let portal_color = [0.62, 0.62, 0.60]
    let portals = CombineMesh {
        name = "subway_portals"
        dark
        for side in [-1.0, 1.0] {
            let center = side * (half + r)
            cube([center, tunnel.height + 0.35, 0.2], [2.0 * w + 1.6, 0.7, 0.4], portal_color)
            for edge in [-1.0, 1.0] {
                cube([center + edge * (w + 0.4), tunnel.height / 2.0, 0.2], [0.8, tunnel.height, 0.4], portal_color)
            }
        }
    }
    // A short side platform at each end of the line, at the cars' floor
    // height, on the north side (toward the buildings): tiles, a caution line
    // along its edge, two short flights down to the terrace, and a buffer
    // stop where the track ends. Always there (NPCs walk them while you're
    // under the mountain).
    let tiles = pool_tile_material("middle", 0.0)
    let platform_top = layout.rail_y + layout.car_floor
    let end_length = 34.0
    let end_width = 4.0
    let edge = 1.6
    let step_count = 9
    let step_run = 0.3
    fn end_platform(name: str, end_point: vec2, toward: vec2, side: f32) -> any {
        // toward: the unit direction from the end back along the track;
        // side: 1 puts the platform on the track's local +X, -1 on -X.
        let yaw = Math.atan2(-toward[0], -toward[1])
        // A local X range on the platform's side, lowest first.
        fn across(a: f32, b: f32) -> vec2 {
            if side > 0.0 { return [a, b] }
            return [-b, -a]
        }
        let center = [end_point[0] + toward[0] * end_length / 2.0, end_point[1] + toward[1] * end_length / 2.0]
        let deck_x = across(edge, edge + end_width)
        let line_x = across(edge + 0.1, edge + 0.4)
        let deck = span(deck_x[0], deck_x[1], 0.0, platform_top, -end_length / 2.0, end_length / 2.0)
        let line = span(line_x[0], line_x[1], platform_top, platform_top + 0.006, -end_length / 2.0, end_length / 2.0)
        // Local frame: the track along Z (+Z toward the line's end), the
        // platform on local +X; flights down along +X at a third and two
        // thirds of its length.
        let steps = []
        let fine = []
        for z in [-end_length / 6.0, end_length / 6.0] {
            for i in range(step_count) {
                let x0 = edge + end_width + i * step_run
                let height = platform_top - (i + 1) * platform_top / (step_count + 1)
                let step_x = across(x0, x0 + step_run)
                steps.push(span(step_x[0], step_x[1], 0.0, height, z - 1.2, z + 1.2))
                for k in range(5) {
                    let f0 = x0 + k * step_run / 5.0
                    let fine_x = across(f0, f0 + step_run / 5.0)
                    fine.push(span(fine_x[0], fine_x[1], 0.0, platform_top - (i + k / 5.0 + 0.2) * platform_top / (step_count + 1),
                        z - 1.2, z + 1.2))
                }
            }
        }
        // Just past the end of the track (the train stops with its last
        // car's end at it).
        let bumper = span(-1.0, 1.0, layout.ballast_top, layout.ballast_top + 1.0, end_length / 2.0, end_length / 2.0 + 0.6)
        return T.position(center[0], terrace.y, center[1]).rotation(0.0, yaw, 0.0) {
            name = name
            destroyable_boxes(name + "_deck", [deck], [0.92, 0.92, 0.90], tiles, "assets/textures/pool/white-tiles-surface.png", 2.0)
            CombineMesh {
                metal
                cube(line.position, line.size, [1.0, 0.80, 0.08])
                cube(bumper.position, bumper.size, [1.0, 0.80, 0.08])
                for part in steps { cube(part.position, part.size, [0.62, 0.62, 0.62]) }
            }
            for part in fine { solid(part.position, part.size) }
        }
    }
    let west_end = segments[0].from
    let east_end = segments[8].to
    let end_platforms = T {
        name = "subway_end_platforms"
        // Both on the north side: local +X is north at the east end, south
        // at the west (the frames face opposite ways).
        end_platform("subway_west_end_platform", west_end, [1.0, 0.0], -1.0)
        end_platform("subway_east_end_platform", east_end, [-1.0, 0.0], 1.0)
    }

    // Each entrance (its half curve's tunnel, track and lamp) is drawn as a
    // room of the scene's graph.
    let west_entrance = T {
        name = "subway_west_entrance"
        tunnel_group("subway_west_entrance_tunnel", west_entrance_rings, [])
        track_group("subway_west_entrance_track", west_entrance_track)
        lamp_group("subway_west_entrance_lights", [[-half, 7.0 * Math.pi / 8.0]])
    }
    let east_entrance = T {
        name = "subway_east_entrance"
        tunnel_group("subway_east_entrance_tunnel", east_entrance_rings, [])
        track_group("subway_east_entrance_track", east_entrance_track)
        lamp_group("subway_east_entrance_lights", [[half, Math.pi / 8.0]])
    }

    // Everything under the mountain past the entrances.
    fn build_interior() -> any {
        let tunnels = tunnel_group("subway_inner_tunnels", interior_rings, straight_parts)
        let rails = track_group("subway_inner_track", interior_track)
        let lamps = lamp_group("subway_inner_lights", [[half, 3.0 * Math.pi / 8.0], [-half, 5.0 * Math.pi / 8.0]])
        return T { name = "subway_interior_terrain" tunnels rails lamps }
    }

    // Outside, beyond the entrances: the long runs, trees and pool
    // buildings (the pickups are the scene's).
    // player: the local player's movement root (the low-rises' apartments
    // load round it).
    fn build_exterior(player: any) -> any {
        let rails = track_group("subway_outer_track", exterior_track)
        let portal_rails = track_group("subway_portal_track", portal_track)
        let trees = T { name = "subway_trees" }
        let tree_index = 0
        for tree in TREES {
            let y = terrace.y
            if tree[1] < 0.0 { y = top - tree[1] * Math.tan(mountain.slant) }
            if tree[2] == "plain" { y = plain_y }
            let full = sakura_tree(3, 1.15, 0.24)
            let lod = far_stand_in("subway_tree_" + tree_index, full, [0.0, 0.0, 0.0], TREE_BOXES, TREE_FAR, 6.0)
            let one = T.position(tree[0], y, tree[1]).scale(2.2, 2.2, 2.2) { lod }
            trees.attach(one)
            tree_index = tree_index + 1
        }
        let tiles = pool_tile_material("middle", 0.0)
        let buildings = T { name = "subway_pool_buildings" }
        for building in POOL_BUILDINGS {
            let origin = [building.x, terrace.y, building.z]
            let full = pool_building(building.name, origin, building.floors, 1.0, false,
                tiles, building.color, true, true, null)
            // 14 x 12 m, 3.2 m storeys, low parapets in the trim colour.
            let height = building.floors * 3.2
            let boxes = [wall_box(14.0, height, 12.0, [0.94, 0.96, 0.97]), roof_box(14.2, 12.2, height, 0.6, building.color)]
            buildings.attach(far_stand_in(building.name, full, origin, boxes, BUILDING_FAR, 10.0))
        }
        let homes = T { name = "subway_homes" }
        for i in range(len(HOMES)) {
            let home = HOMES[i]
            let at = [home[0], terrace.y, home[1]]
            let name = "subway_house_" + i
            let built = null
            let boxes = null
            if home[2] == "low_rise" {
                name = "subway_low_rise_" + i
                built = low_rise_building(name, at, 0.0, { apartments_for = player })
                // 16 x 10 m, three 3 m storeys, a roof above.
                boxes = [wall_box(16.0, 9.0, 10.0, [0.90, 0.88, 0.82]), roof_box(16.4, 10.4, 9.0, 1.2, [0.40, 0.44, 0.52])]
            } else {
                built = small_house(name, at, 0.0, null)
                // 8 x 7 m, walls to 2.95 m, a roof above.
                boxes = [wall_box(8.0, 2.95, 7.0, [0.96, 0.93, 0.86]), roof_box(8.4, 7.4, 2.95, 1.0, [0.62, 0.30, 0.26])]
            }
            homes.attach(far_stand_in(name, built, at, boxes, BUILDING_FAR, 9.0))
        }
        return T { name = "subway_exterior_terrain" rails portal_rails trees buildings homes }
    }

    // The outside's ground, drawn only while the scene says the outside is
    // (shell, top); their collision stays either way.
    let shell = T {
        name = "subway_terrain_shell"
        CombineMesh {
            name = "subway_grass"
            grass
            Texture.with_uri(GRASS_TEXTURE)
            TextureFiltering.linear()
            for part in grass_parts { cube(part.position, part.size, white) }
        }
        CombineMesh {
            name = "subway_dirt"
            dirt.material
            Texture.with_uri(dirt.uri)
            TextureFiltering.linear()
            for part in dirt_parts { cube(part.position, part.size, white) }
            slanted(top, 0.0, mountain.slant, slanted_dirt_cubes)
        }
        for plateau_spec in PLATEAUS { plateau(plateau_spec, plain_y, grass, dirt) }
        hill([40.0, 170.0], plain_y, 80.0, 18.0)
        end_platforms
    }
    // In a T: set_rendered is a transform's.
    let mountain_top = T {
        name = "subway_mountain_top_view"
        CombineMesh {
            name = "subway_mountain_top"
            grass
            Texture.with_uri(GRASS_TEXTURE)
            TextureFiltering.linear()
            slanted(top, 0.0, mountain.slant, slanted_grass_cubes)
        }
    }
    let root = T {
        name = "subway_loop_terrain"
        Raycastable.disabled()
        shell
        mountain_top
        for part in cliff_solids { solid(part.position, part.size) }
        // The floor under the mountain (the tunnels' and the halls').
        CombineMesh {
            name = "subway_tunnel_floor"
            dark
            cube([0.0, (below + terrace.y) / 2.0, mountain.min_z / 2.0],
                [mountain.max_x - mountain.min_x - 2.0 * face, terrace.y - below, -mountain.min_z - 2.0 * face], floor_color)
        }
        for part in grass_parts { solid(part.position, part.size) }
        solid([0.0, (below + terrace.y) / 2.0, mountain.min_z / 2.0], [mountain.max_x - mountain.min_x, terrace.y - below, -mountain.min_z])
        portals
        west_entrance
        east_entrance
    }
    return { root = root shell = shell top = mountain_top dark = dark build_interior = build_interior build_exterior = build_exterior
        entrances = { west = west_entrance east = east_entrance } }
}
