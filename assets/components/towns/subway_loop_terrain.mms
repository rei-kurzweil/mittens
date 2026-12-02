import { anime_surface_definition } from "../materials/anime_surface.mms"
import { vertex_lambert_rim } from "../materials/pickup_cut_lambert.mms"
import { cartoon_grass, cartoon_grass_dome } from "../materials/cartoon_grass.mms"
import { ground_surface } from "../materials/ground_surfaces.mms"
import { railroad_arc, railroad_track } from "../trains/railroad_track.mms"
import { sakura_tree } from "../plants/sakura_tree.mms"
import { fluorescent_light } from "../fluorescent_light.mms"

// The Subway Station map's ground, mountain, tunnel and track
// (subway_loop_layout has the plan): the grass plain with a hill to the
// west, the terrace with its dirt banks, the mountain's dirt cliffs and
// grassy top, the loop's single-track tunnel (dark walls and ceiling round
// the north half, open through the station hall), its two portals, the
// loop's track on gravel ballast, the tunnel's lights, and blossom trees.
// The stations (hall, platforms, stairs, the upper line) are
// subway_loop_stations.
//
// Returns { root, dark }: dark(color) is the stations' dark anime surface.

// A light pastel green that stays green under the sun and in shade.
let GRASS = {
    albedo = [0.56, 0.93, 0.46] shade_color = [0.44, 0.55, 0.52] lit_threshold = 1.2
    fade_near = 10.0 fade_far = 18.0
}
let GRASS_TEXTURE = "assets/textures/grass/cartoon-grass-tufts.png"
// Ring pieces are chords about this long along the track.
let CHORD = 2.0

// The stations' surface: dark grey, shading hard to near black away from
// the lights.
export fn subway_dark_surface() {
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
fn subway_tunnel_surface() {
    return vertex_lambert_rim("middle", {
        minimum_light = 0.05
        rim_strength = 0.22
        rim_power = 3.0
        rim_color = [0.55, 0.62, 0.78]
    })
}

fn cube(position, size, color) {
    return T.position(position[0], position[1], position[2]).scale(size[0], size[1], size[2]) {
        R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
    }
}
fn solid(position, size) {
    return T.position(position[0], position[1], position[2]).scale(size[0], size[1], size[2]) {
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
    }
}
// A box spanning [x0, x1] x [y0, y1] x [z0, z1].
fn span(x0, x1, y0, y1, z0, z1) {
    return { position = [(x0 + x1) / 2.0, (y0 + y1) / 2.0, (z0 + z1) / 2.0] size = [x1 - x0, y1 - y0, z1 - z0] }
}

// A chord of a ring at yaw angle: radial width, from y0 to y1, chord long.
fn ring_piece(angle, radius, width, y0, y1, chord, color) {
    return T.rotation(0.0, angle, 0.0) {
        T.position(radius, (y0 + y1) / 2.0, 0.0).scale(width, y1 - y0, chord) {
            R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
        }
    }
}
fn ring_solid(angle, radius, width, y0, y1, chord) {
    return T.rotation(0.0, angle, 0.0) {
        T.position(radius, (y0 + y1) / 2.0, 0.0).scale(width, y1 - y0, chord) {
            Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
        }
    }
}

// The angles (centres) of CHORD-long pieces round [start, end] at radius.
fn ring_angles(radius, start, end) {
    let count = Math.floor((end - start) * radius / CHORD) + 1
    let step = (end - start) / count
    let angles = []
    for i in range(count) { angles.push(start + (i + 0.5) * step) }
    return { angles = angles step = step }
}
fn chord_length(radius, step) { return 2.0 * radius * Math.sin(step / 2.0) + 0.06 }

// Bliss's hill: a sphere mesh scaled to a low dome sunk to 60% of its
// height, colliding as one large sphere fitted to it. [x, z, base radius, height].
let DOME_SINK = 0.6
fn hill(position_xz, ground_y, base_radius, height) {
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
fn slanted(y, z, slant, children) {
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
fn plateau(spec, plain_y, grass, dirt) {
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

export fn subway_loop_terrain(layout) {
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
    let grass_parts = [
        span(-500.0, 500.0, plain_y - 1.0, plain_y, -500.0, 500.0),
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
    let slanted_dirt = [
        span(mountain.min_x, mountain.min_x + face, deep, top - 0.05, mountain.min_z, 0.0),
        span(mountain.max_x - face, mountain.max_x, deep, top - 0.05, mountain.min_z, 0.0),
        span(mountain.min_x, mountain.max_x, deep, top - 0.05, mountain.min_z, mountain.min_z + face),
    ]
    let slanted_dirt_cubes = []
    for part in slanted_dirt {
        let piece = cube(part.position, part.size, white)
        slanted_dirt_cubes.push(piece)
    }
    let slanted_grass = span(mountain.min_x, mountain.max_x, top - 0.05, top, mountain.min_z, 0.0)
    let slanted_grass_cube = cube(slanted_grass.position, slanted_grass.size, white)

    // The tunnel: the north straight's ends beyond the hall, and a quarter
    // circle on each side out to the cliff (the hall has its own walls).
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
    // Quarter circles: yaw angles 0 to pi/2 about (+half, 0) and pi/2 to pi
    // about (-half, 0).
    let east = ring_angles(r + w, 0.0, Math.pi / 2.0)
    let west = ring_angles(r + w, Math.pi / 2.0, Math.pi)
    let step = east.step
    let inner_chord = chord_length(r - w, step)
    let outer_chord = chord_length(r + w + t, step)
    let quarters = [{ x = half angles = east.angles }, { x = -half angles = west.angles }]
    let tunnel_surface = subway_tunnel_surface()
    let tunnel_render = CombineMesh {
        name = "subway_tunnel"
        tunnel_surface
        for part in straight_parts { cube(part.position, part.size, wall_color) }
        for quarter in quarters {
            T.position(quarter.x, 0.0, 0.0) {
                for angle in quarter.angles {
                    ring_piece(angle, r - w - t / 2.0, t, 0.0, tunnel.height, inner_chord, wall_color)
                    ring_piece(angle, r + w + t / 2.0, t, 0.0, tunnel.height, outer_chord, wall_color)
                    ring_piece(angle, r, 2.0 * (w + t), tunnel.height, tunnel.slab_top, outer_chord, wall_color)
                }
            }
        }
    }
    let tunnel_solids = T {
        name = "subway_tunnel_walls"
        for part in straight_parts { solid(part.position, part.size) }
        for quarter in quarters {
            T.position(quarter.x, 0.0, 0.0) {
                for angle in quarter.angles {
                    ring_solid(angle, r - w - t / 2.0, t, 0.0, tunnel.height, inner_chord)
                    ring_solid(angle, r + w + t / 2.0, t, 0.0, tunnel.height, outer_chord)
                }
            }
        }
    }

    // The track on a gravel bed: two straights along X, two half circles.
    let curve = ring_angles(r, -Math.pi / 2.0, Math.pi / 2.0)
    let ballast_chord = chord_length(r + 1.6, curve.step)
    let ballast = CombineMesh {
        name = "subway_ballast"
        gravel.material
        Texture.with_uri(gravel.uri)
        TextureFiltering.linear()
        for z in [-r, r] {
            cube([0.0, layout.ballast_top / 2.0, z], [2.0 * half + 0.4, layout.ballast_top, 3.2], gravel_color)
        }
        T.position(half, 0.0, 0.0) {
            for angle in curve.angles { ring_piece(angle, r, 3.2, 0.0, layout.ballast_top, ballast_chord, gravel_color) }
        }
        T.position(-half, 0.0, 0.0).rotation(0.0, Math.pi, 0.0) {
            for angle in curve.angles { ring_piece(angle, r, 3.2, 0.0, layout.ballast_top, ballast_chord, gravel_color) }
        }
    }
    let sleepers = [0.27, 0.25, 0.23]
    let steel = [0.55, 0.57, 0.60]
    let rails = T {
        name = "subway_rails"
        T.position(0.0, 0.0, -r).rotation(0.0, Math.pi / 2.0, 0.0) {
            railroad_track("subway_north_track", 2.0 * half, layout.gauge, 0.7, layout.rail_y, sleepers, steel, metal)
        }
        T.position(0.0, 0.0, r).rotation(0.0, Math.pi / 2.0, 0.0) {
            railroad_track("subway_south_track", 2.0 * half, layout.gauge, 0.7, layout.rail_y, sleepers, steel, metal)
        }
        T.position(half, 0.0, 0.0) {
            railroad_arc("subway_east_curve", r, -Math.pi / 2.0, Math.pi / 2.0, layout.gauge, 0.7, layout.rail_y, sleepers, steel, metal)
        }
        T.position(-half, 0.0, 0.0) {
            railroad_arc("subway_west_curve", r, Math.pi / 2.0, 1.5 * Math.pi, layout.gauge, 0.7, layout.rail_y, sleepers, steel, metal)
        }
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

    // Lights along each quarter circle: a fixture along the ceiling's middle
    // and a dim lamp under it.
    let lamps = T { name = "subway_tunnel_lights" }
    let lamp_spots = [[half, Math.pi / 6.0], [half, Math.pi / 3.0], [-half, 2.0 * Math.pi / 3.0], [-half, 5.0 * Math.pi / 6.0]]
    for i in range(len(lamp_spots)) {
        let spot_of = lamp_spots[i]
        let fixture = fluorescent_light({ name = "subway_tunnel_light_" + i intensity = 1.4 distance = 16.0 })
        let spot = T.position(spot_of[0], 0.0, 0.0) {
            T.rotation(0.0, spot_of[1], 0.0) { T.position(r, tunnel.height, 0.0) { fixture } }
        }
        lamps.attach(spot)
    }

    let trees = T { name = "subway_trees" }
    for tree in [[0.0, 0.0, 12.0, 2.2], [15.0, 0.0, 10.0, 2.0], [-14.0, 0.0, 8.0, 2.3],
        [0.0, 0.0, 50.0, 2.4], [40.0, 0.0, 50.0, 2.2], [-45.0, 0.0, 48.0, 2.1],
        [-20.0, top + 18.0 * Math.tan(mountain.slant), -18.0, 2.4], [30.0, top + 64.0 * Math.tan(mountain.slant), -64.0, 2.2], [95.0, plain_y, 40.0, 2.6], [-90.0, plain_y, 75.0, 2.4]] {
        let one = T.position(tree[0], tree[1], tree[2]).scale(tree[3], tree[3], tree[3]) { sakura_tree(3, 1.15, 0.24) }
        trees.attach(one)
    }

    let root = T {
        name = "subway_loop_terrain"
        Raycastable.disabled()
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
        CombineMesh {
            name = "subway_mountain_top"
            grass
            Texture.with_uri(GRASS_TEXTURE)
            TextureFiltering.linear()
            slanted(top, 0.0, mountain.slant, [slanted_grass_cube])
        }
        for part in cliff_solids { solid(part.position, part.size) }
        for plateau_spec in PLATEAUS { plateau(plateau_spec, plain_y, grass, dirt) }
        // The floor under the mountain (the tunnels' and the halls').
        CombineMesh {
            name = "subway_tunnel_floor"
            dark
            cube([0.0, (below + terrace.y) / 2.0, mountain.min_z / 2.0],
                [mountain.max_x - mountain.min_x - 2.0 * face, terrace.y - below, -mountain.min_z - 2.0 * face], floor_color)
        }
        for part in grass_parts { solid(part.position, part.size) }
        solid([0.0, (below + terrace.y) / 2.0, mountain.min_z / 2.0], [mountain.max_x - mountain.min_x, terrace.y - below, -mountain.min_z])
        tunnel_render
        tunnel_solids
        ballast
        rails
        portals
        lamps
        trees
        hill([-150.0, 40.0], plain_y, 80.0, 18.0)
    }
    return { root = root dark = dark }
}
