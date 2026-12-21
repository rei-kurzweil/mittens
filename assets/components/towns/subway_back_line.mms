import { ground_surface, surface_box } from "../materials/ground_surfaces.mms"
import { anime_surface } from "../materials/anime_surface.mms"
import { cartoon_grass } from "../materials/cartoon_grass.mms"
import { railroad_track } from "../trains/railroad_track.mms"
import { ocean_material } from "../materials/ocean.mms"
import { destroyable_boxes } from "../destroyable_boxes.mms"

// The Subway Station's upper line out the back (layout.back_line;
// docs/task/subway-back-line-solarpunk-town.md): the end of its tunnel
// through the mountain's back wall to a concrete portal; a steel trestle
// across a cove between two rock headlands, the sea under it and beyond;
// the track on to a town on a headland at the line's height, its platform
// east of the track and a buffer stop at the end. Behind the mountain the
// plain's edge drops to the sea as a rock cliff. All of it is outside (the
// scene's exterior group): from inside the station only the tunnel shows.
//
// The tunnel's dark from inside: a dark film just inside the portal (film,
// faded by the scene as you come near) hides the unlit tunnel from outside.
//
// sky (optional): { sun_direction, sun_color, horizon_color, zenith_color }
// for the ocean's reflection (match the scene's sky).
// Returns { root, film (its sheet: set_color to fade), portal ([x, y, z],
// the opening's middle), sea (ocean_material's: set_active(on) while the
// outside is drawn, set_sun) }.
let STEEL = [0.36, 0.62, 0.60]
let STEEL_DARK = [0.24, 0.42, 0.42]
let PORTAL = [0.62, 0.62, 0.60]
let ROCK = [0.62, 0.56, 0.50]
// Trestle bays: one every BAY metres.
let BAY = 6.0

fn span(x0: f32, x1: f32, y0: f32, y1: f32, z0: f32, z1: f32) -> any {
    return { position = [(x0 + x1) / 2.0, (y0 + y1) / 2.0, (z0 + z1) / 2.0] size = [x1 - x0, y1 - y0, z1 - z0] }
}

export fn subway_back_line(layout: any, dark: any, sky: any) -> any {
    let upper = layout.upper
    let back = layout.back_line
    let mountain = layout.mountain
    let sea_y = back.sea_y
    let floor = upper.floor
    let x = upper.x
    let t = 0.3
    let concrete = ground_surface("concrete", "middle")
    let rock = ground_surface("rock", "far")
    let steel = anime_surface()
    let grass = cartoon_grass("far", {
        albedo = [0.66, 0.88, 0.60] shade_color = [0.50, 0.58, 0.56] lit_threshold = 1.2 fade_near = 10.0 fade_far = 18.0
    })

    fn concrete_part(part: any, collide: bool) -> any { return surface_box(part.position, part.size, PORTAL, concrete, collide) }
    fn rock_part(part: any) -> any { return surface_box(part.position, part.size, ROCK, rock, true) }
    fn steel_box(position: vec3, size: vec3, color: vec3) -> any {
        return T.position(position[0], position[1], position[2]).scale(size[0], size[1], size[2]) {
            R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
        }
    }
    // A steel member from a to b ([x, y, z]), square in section.
    fn member(a: vec3, b: vec3, thickness: f32) -> any {
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]]
        let length = Math.sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2])
        let pitch = Math.atan2(d[1], Math.sqrt(d[0] * d[0] + d[2] * d[2]))
        let yaw = Math.atan2(d[0], d[2])
        // Turned about Y (yaw), then within that about X (pitch): +Z onto d.
        return T.position((a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (a[2] + b[2]) / 2.0).rotation(0.0, yaw, 0.0) {
            T.rotation(-pitch, 0.0, 0.0).scale(thickness, thickness, length) {
                R.cube() { C.rgba(STEEL[0], STEEL[1], STEEL[2], 1.0) }
            }
        }
    }
    fn grass_top(x0: f32, x1: f32, y: f32, z0: f32, z1: f32) -> any {
        return T.position((x0 + x1) / 2.0, y - 0.025, (z0 + z1) / 2.0).scale(x1 - x0, 0.05, z1 - z0) {
            R.cube() { grass C.rgba(1.0, 1.0, 1.0, 1.0) Texture.with_uri("assets/textures/grass/cartoon-grass-tufts.png") TextureFiltering.linear() }
            Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.9) {} }
        }
    }

    // ---- The tunnel's last stretch and the portal: walls, roof and floor
    // from the station's tunnel end out past the back wall.
    let z0 = back.mouth_z
    let z1 = upper.min_z
    let mouth = [
        span(upper.tunnel_min_x - t, upper.tunnel_min_x, floor, upper.ceiling, z0, z1),
        span(upper.tunnel_max_x, upper.tunnel_max_x + t, floor, upper.ceiling, z0, z1),
        span(upper.tunnel_min_x - t, upper.tunnel_max_x + t, upper.ceiling, upper.ceiling + 1.0, z0, z1),
        span(upper.tunnel_min_x - t, upper.tunnel_max_x + t, floor - 1.0, floor, z0, z1),
    ]
    // The frame: posts either side and a lintel, proud of the mouth.
    let frame = [
        span(upper.tunnel_min_x - 1.1, upper.tunnel_min_x - t, floor - 1.0, upper.ceiling + 1.6, z0 - 0.4, z0 + 0.6),
        span(upper.tunnel_max_x + t, upper.tunnel_max_x + 1.1, floor - 1.0, upper.ceiling + 1.6, z0 - 0.4, z0 + 0.6),
        span(upper.tunnel_min_x - 1.1, upper.tunnel_max_x + 1.1, upper.ceiling + 1.0, upper.ceiling + 1.6, z0 - 0.4, z0 + 0.6),
    ]
    // The dark film: just inside the tunnel's end, a transparent black sheet.
    let film = T.position(x, (floor + upper.ceiling) / 2.0, z1 - 1.0)
        .scale(upper.tunnel_max_x - upper.tunnel_min_x, upper.ceiling - floor, 0.02) {
        name = "subway_back_portal_film"
        Raycastable.disabled()
        R.cube() { C.rgba(0.0, 0.0, 0.0, 0.8) }
    }

    // ---- The coast: the plain's edge behind the mountain drops to the sea
    // as a rock cliff (either side of the mountain); the two headlands either
    // side of the cove; the town's headland at the line's height.
    let plain_y = layout.plain_y
    let below = sea_y - 3.0
    let wc = back.west_cliff
    let ec = back.east_cliff
    let town = back.town
    let rocks = [
        span(-500.0, mountain.min_x, below, plain_y, mountain.min_z - 2.0, mountain.min_z),
        span(mountain.max_x, 500.0, below, plain_y, mountain.min_z - 2.0, mountain.min_z),
        span(wc.min_x, wc.max_x, below, wc.top - 0.05, wc.min_z, mountain.min_z),
        span(ec.min_x, ec.max_x, below, ec.top - 0.05, ec.min_z, mountain.min_z),
        span(town.min_x, town.max_x, below, floor - 0.05, town.min_z, town.max_z),
    ]
    let tops = [
        grass_top(wc.min_x, wc.max_x, wc.top, wc.min_z, mountain.min_z),
        grass_top(ec.min_x, ec.max_x, ec.top, ec.min_z, mountain.min_z),
        grass_top(town.min_x, town.max_x, floor, town.min_z, town.max_z),
    ]

    // ---- The trestle across the cove: a bent every BAY metres (two legs
    // from the sea bed, X braces between them and to the next bent), deck
    // girders under the rails, a walkway and railings.
    let trestle_start = z0 - 0.6
    let trestle_end = town.max_z
    let bays = Math.floor((trestle_start - trestle_end) / BAY)
    // The deck's top is the tunnel's floor: the sleepers sit on it.
    let deck_y = floor
    let legs = [x - 2.2, x + 2.2]
    let trestle_parts = []
    // The legs stand upright: destroyable boxes with their own collision.
    let leg_parts = []
    for i in range(bays + 1) {
        let z = trestle_start - i * BAY
        for leg_x in legs {
            leg_parts.push(span(leg_x - 0.16, leg_x + 0.16, below, deck_y, z - 0.16, z + 0.16))
        }
        // Braces across the bent, two tiers.
        let mid = (below + deck_y) / 2.0
        trestle_parts.push(member([legs[0], below + 1.0, z], [legs[1], mid, z], 0.16))
        trestle_parts.push(member([legs[1], below + 1.0, z], [legs[0], mid, z], 0.16))
        trestle_parts.push(member([legs[0], mid, z], [legs[1], deck_y - 0.4, z], 0.16))
        trestle_parts.push(member([legs[1], mid, z], [legs[0], deck_y - 0.4, z], 0.16))
        // Braces along the line to the next bent.
        if i < bays {
            for leg_x in legs {
                trestle_parts.push(member([leg_x, deck_y - 0.4, z], [leg_x, mid, z - BAY], 0.14))
                trestle_parts.push(member([leg_x, mid, z], [leg_x, deck_y - 0.4, z - BAY], 0.14))
            }
        }
    }
    let deck_length = trestle_start - trestle_end
    let deck_mid = (trestle_start + trestle_end) / 2.0
    let deck = [
        span(legs[0] - 0.3, legs[1] + 0.3, deck_y - 0.2, deck_y, trestle_end, trestle_start),
    ]
    for leg_x in legs {
        trestle_parts.push(steel_box([leg_x, deck_y - 0.55, deck_mid], [0.4, 0.7, deck_length], STEEL_DARK))
        // Railings: posts every metre and a rail on top.
        let rail_x = leg_x + (leg_x - x) * 0.12
        trestle_parts.push(steel_box([rail_x, floor + 1.0, deck_mid], [0.06, 0.06, deck_length], STEEL))
        let posts = Math.floor(deck_length)
        for p in range(posts + 1) {
            trestle_parts.push(steel_box([rail_x, floor + 0.5, trestle_start - p], [0.05, 1.0, 0.05], STEEL))
        }
    }
    let railings = []
    for leg_x in legs {
        let rail_x = leg_x + (leg_x - x) * 0.12
        railings.push(span(rail_x - 0.05, rail_x + 0.05, floor, floor + 1.1, trestle_end, trestle_start))
    }

    // ---- The track: from the station's tunnel end to the buffer stop, and
    // the town's platform beside it.
    let track_length = upper.min_z - back.end_z
    let track = T.position(x, 0.0, (upper.min_z + back.end_z) / 2.0) {
        railroad_track("subway_back_track", track_length, layout.gauge, 0.7, upper.rail_y,
            [0.27, 0.25, 0.23], [0.55, 0.57, 0.60], dark)
    }
    let pf = back.platform
    let platform = span(pf.min_x, pf.max_x, floor, upper.platform_top, pf.min_z, pf.max_z)
    let bumper = span(x - 1.0, x + 1.0, floor + 0.3, floor + 1.3, back.end_z - 0.6, back.end_z)

    // ---- The sea: a tessellated grid round the coast where the swells
    // heave it (2.5 m cells over 400 m), and a coarse one out to the horizon
    // just under it (deeper than the swells' troughs, so they never cross);
    // both shaded by the ocean (waves, glint, horizon).
    let ocean = ocean_material(sky)
    let sea = T {
        name = "subway_sea"
        Raycastable.disabled()
        T.position(x + 8.0, sea_y, mountain.min_z - 200.0).scale(400.0, 1.0, 400.0) {
            R.grid(160, 160) { ocean.material C.rgba(1.0, 1.0, 1.0, 1.0) }
        }
        T.position(0.0, sea_y - 0.6, mountain.min_z - 700.0).scale(2400.0, 1.0, 1400.0) {
            R.grid(8, 8) { ocean.material C.rgba(1.0, 1.0, 1.0, 1.0) }
        }
    }

    let root = T {
        name = "subway_back_line"
        for part in mouth { concrete_part(part, true) }
        for part in frame { concrete_part(part, true) }
        film
        for part in rocks { rock_part(part) }
        for top in tops { top }
        CombineMesh {
            name = "subway_back_trestle"
            steel
            for part in trestle_parts { part }
        }
        destroyable_boxes("subway_back_trestle_legs", leg_parts, STEEL, steel, null, 1.0)
        destroyable_boxes("subway_back_trestle_deck", deck, PORTAL, concrete.material, concrete.uri, 2.0)
        for part in railings {
            T.position(part.position[0], part.position[1], part.position[2]).scale(part.size[0], part.size[1], part.size[2]) {
                Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.6) {} }
            }
        }
        track
        destroyable_boxes("subway_back_platform", [platform], PORTAL, concrete.material, concrete.uri, 2.0)
        concrete_part(bumper, true)
        sea
    }
    return { root = root film = film portal = [x, (floor + upper.ceiling) / 2.0, z0] sea = ocean }
}
