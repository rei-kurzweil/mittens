import { anime_surface_definition } from "../materials/anime_surface.mms"
import { cartoon_grass, cartoon_grass_dome } from "../materials/cartoon_grass.mms"
import { ground_surface } from "../materials/ground_surfaces.mms"
import { railroad_arc } from "../trains/railroad_track.mms"
import { sakura_tree } from "../plants/sakura_tree.mms"
import { fluorescent_light } from "../fluorescent_light.mms"

// The Subway Station map's ground, mountain, tunnel and track
// (subway_loop_layout has the plan): the grass plain with a hill to the
// west, the terrace with its dirt banks, the mountain's dirt cliffs and
// grassy top, the lower tunnel (concrete-dark walls and ceiling round the
// north half of the loop, open through the station hall), the portals, both
// circular tracks on gravel ballast, the tunnel's lights, and blossom trees.
// The stations (hall, platforms, stairs, the upper line) are
// subway_loop_stations.
//
// Returns { root, dark }: dark(color) is the stations' dark anime surface.

// Pastel green that stays green under the sun (as Bliss).
let GRASS = {
    albedo = [0.40, 0.89, 0.29] shade_color = [0.32, 0.42, 0.40] lit_threshold = 1.2
    fade_near = 10.0 fade_far = 18.0
}
let GRASS_TEXTURE = "assets/textures/grass/cartoon-grass-tufts.png"
// Ring pieces are chords about this long along the track.
let CHORD = 2.0

// The tunnels' and stations' surface: dark grey, shading hard to near black
// away from the lights.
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
    let terrace = layout.terrace
    let mountain = layout.mountain
    let tunnel = layout.tunnel
    let hall = layout.hall
    let plain_y = layout.plain_y
    let top = mountain.top

    // Grass: the plain, the terrace's top and the mountain's top.
    let grass_parts = [
        span(-500.0, 500.0, plain_y - 1.0, plain_y, -500.0, 500.0),
        span(terrace.min_x, terrace.max_x, terrace.y - 0.05, terrace.y, 0.0, terrace.max_z),
        span(mountain.min_x, mountain.max_x, top - 0.05, top, mountain.min_z, 0.0),
    ]
    // Dirt: the terrace's banks and the mountain's cliffs, the south cliff
    // open below the tunnel height where the loop passes through it.
    let face = mountain.face
    let below = plain_y + 0.01
    let dirt_parts = [
        span(terrace.min_x, terrace.max_x, below, terrace.y - 0.05, 0.0, terrace.max_z),
        span(mountain.min_x, mountain.min_x + face, below, top - 0.05, mountain.min_z, 0.0),
        span(mountain.max_x - face, mountain.max_x, below, top - 0.05, mountain.min_z, 0.0),
        span(mountain.min_x, mountain.max_x, below, top - 0.05, mountain.min_z, mountain.min_z + face),
        span(mountain.min_x, -tunnel.outer, below, top - 0.05, -face, 0.0),
        span(-tunnel.inner, tunnel.inner, below, top - 0.05, -face, 0.0),
        span(tunnel.outer, mountain.max_x, below, top - 0.05, -face, 0.0),
    ]
    for side in [-1.0, 1.0] {
        let x0 = side * tunnel.inner
        let x1 = side * tunnel.outer
        if side < 0.0 {
            x0 = -tunnel.outer
            x1 = -tunnel.inner
        }
        dirt_parts.push(span(x0, x1, tunnel.height, top - 0.05, -face, 0.0))
        dirt_parts.push(span(x0, x1, below, terrace.y, -face, 0.0))
    }

    // The lower tunnel round the north half, except through the station
    // hall (the hall has its own walls and ceiling; pieces overlap it by a
    // metre so no gap shows).
    let wall_angles = ring_angles(tunnel.outer, 0.0, Math.pi)
    let step = wall_angles.step
    // A piece is left out where its wall (or, for the ceiling, its outer
    // edge) stands inside the hall.
    fn outside_hall(angle, radius) { return Math.abs(Math.cos(angle) * radius) > hall.max_x - 1.0 }
    let inner_angles = []
    let outer_angles = []
    for angle in wall_angles.angles {
        if outside_hall(angle, tunnel.inner) { inner_angles.push(angle) }
        if outside_hall(angle, tunnel.outer) { outer_angles.push(angle) }
    }
    let mid = (tunnel.inner + tunnel.outer) / 2.0
    let tunnel_width = tunnel.outer - tunnel.inner
    let inner_chord = chord_length(tunnel.inner, step)
    let outer_chord = chord_length(tunnel.outer, step)
    let ceiling_chord = chord_length(tunnel.outer + 0.3, step)
    let tunnel_render = CombineMesh {
        name = "subway_tunnel"
        dark
        for angle in inner_angles {
            ring_piece(angle, tunnel.inner - 0.15, 0.3, 0.0, tunnel.height, inner_chord, wall_color)
        }
        for angle in outer_angles {
            ring_piece(angle, tunnel.outer + 0.15, 0.3, 0.0, tunnel.height, outer_chord, wall_color)
            ring_piece(angle, mid, tunnel_width + 0.6, tunnel.height, tunnel.slab_top, ceiling_chord, wall_color)
        }
    }
    let tunnel_solids = T {
        name = "subway_tunnel_walls"
        for angle in inner_angles { ring_solid(angle, tunnel.inner - 0.15, 0.3, 0.0, tunnel.height, inner_chord) }
        for angle in outer_angles { ring_solid(angle, tunnel.outer + 0.15, 0.3, 0.0, tunnel.height, outer_chord) }
    }

    // Each track on a gravel bed all the way round.
    let ballast = CombineMesh {
        name = "subway_ballast"
        gravel.material
        Texture.with_uri(gravel.uri)
        TextureFiltering.linear()
        for radius in [layout.inner_radius, layout.outer_radius] {
            let around = ring_angles(radius, 0.0, 2.0 * Math.pi)
            for angle in around.angles {
                ring_piece(angle, radius, 3.2, 0.0, layout.ballast_top, chord_length(radius + 1.6, around.step), [0.78, 0.77, 0.75])
            }
        }
    }
    let rails = T {
        name = "subway_rails"
        railroad_arc("subway_inner_track", layout.inner_radius, 0.0, 2.0 * Math.pi, layout.gauge, 0.7,
            layout.rail_y, [0.27, 0.25, 0.23], [0.55, 0.57, 0.60], metal)
        railroad_arc("subway_outer_track", layout.outer_radius, 0.0, 2.0 * Math.pi, layout.gauge, 0.7,
            layout.rail_y, [0.27, 0.25, 0.23], [0.55, 0.57, 0.60], metal)
    }

    // Concrete frames round the two portals.
    let portal_color = [0.62, 0.62, 0.60]
    let portals = CombineMesh {
        name = "subway_portals"
        dark
        for side in [-1.0, 1.0] {
            let center = side * mid
            cube([center, tunnel.height + 0.35, 0.2], [tunnel_width + 1.6, 0.7, 0.4], portal_color)
            for edge in [-1.0, 1.0] {
                cube([center + edge * (tunnel_width / 2.0 + 0.4), tunnel.height / 2.0, 0.2], [0.8, tunnel.height, 0.4], portal_color)
            }
        }
    }

    // Lights along the tunnel: a fixture across the ceiling's middle and a
    // dim lamp under it.
    let lamps = T { name = "subway_tunnel_lights" }
    let lamp_angles = [0.22, 0.62, Math.pi - 0.62, Math.pi - 0.22]
    for i in range(len(lamp_angles)) {
        let angle = lamp_angles[i]
        let fixture = fluorescent_light({ name = "subway_tunnel_light_" + i intensity = 1.4 distance = 16.0 })
        let spot = T.rotation(0.0, angle, 0.0) { T.position(mid, tunnel.height, 0.0) { fixture } }
        lamps.attach(spot)
    }

    let trees = T { name = "subway_trees" }
    for tree in [[30.0, 0.0, 12.0, 2.2], [62.0, 0.0, 18.0, 2.0], [-26.0, 0.0, 14.0, 2.3], [-64.0, 0.0, 10.0, 2.0],
        [4.0, 0.0, 28.0, 2.4], [-12.0, 0.0, 60.0, 2.1], [40.0, 0.0, 58.0, 2.2],
        [-20.0, top, -18.0, 2.4], [30.0, top, -64.0, 2.2], [95.0, plain_y, 40.0, 2.6], [-90.0, plain_y, 75.0, 2.4]] {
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
        }
        // The floor under the mountain (the tunnels' and the hall's).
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
