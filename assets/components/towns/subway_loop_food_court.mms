import { anime_surface_definition } from "../materials/anime_surface.mms"
import { pool_tile_material } from "../materials/pool_tiles.mms"
import { ground_surface } from "../materials/ground_surfaces.mms"
import { fluorescent_light } from "../fluorescent_light.mms"
import { ship_mall_cafeteria } from "../rooms/ship_mall_cafeteria.mms"

// The Subway Station's food court wing (subway_loop_layout's food_court):
// from the upper station a tiled hallway runs west beside the security
// corridor and turns the corner north into a stairwell built like the one
// up from the lower platform (two flights of the same steps, a landing
// between, walls a metre over the steps beside the lanes). The second flight
// comes back south onto a top landing over the hallway; from there a
// walkway runs north, over the upper station's roof, to the food court:
// the ship's cafeteria (ship_mall_cafeteria: three restaurants, the hot dog
// stand, a coffee shop, an upper deck).
//
// Zones for now (a RoomGraph later): the food court is built the first
// time you reach the top landing, walkway or food court, drawn while you're
// in any of them and not drawn once you've left them all.
//
// player: the local player (zone events on its movement root).
// Returns { root }.
let TILES = "assets/textures/pool/white-tiles-surface.png"
let WALL = [0.62, 0.62, 0.61]
let CEILING = [0.22, 0.23, 0.25]
let TILE_COLOR = [0.92, 0.92, 0.90]
let STEP_COLOR = [0.62, 0.62, 0.62]

fn box_span(x0, x1, y0, y1, z0, z1) {
    return { position = [(x0 + x1) / 2.0, (y0 + y1) / 2.0, (z0 + z1) / 2.0] size = [x1 - x0, y1 - y0, z1 - z0] }
}
fn cube(part, color) {
    return T.position(part.position[0], part.position[1], part.position[2]).scale(part.size[0], part.size[1], part.size[2]) {
        R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
    }
}
fn solid(part) {
    return T.position(part.position[0], part.position[1], part.position[2]).scale(part.size[0], part.size[1], part.size[2]) {
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
    }
}

export fn subway_loop_food_court(layout, player) {
    let tiles = pool_tile_material("middle", 0.0, 0.34)
    let concrete = ground_surface("concrete", "middle")
    let paint = Material(anime_surface_definition("middle")).inputs({
        shade_color = [0.35, 0.32, 0.30] shade_strength = 0.7 shade_threshold = 0.15 lit_threshold = 1.0
        rim_color = [1.0, 1.0, 1.0] rim_strength = 0.0 rim_power = 4.0
    })
    let upper = layout.upper
    let food = layout.food_court
    let t = 0.3
    let base = upper.floor - 1.0
    let floor_top = upper.platform_top
    let east_x = upper.hall.min_x - t
    let lane_a = food.lanes[0]
    let lane_b = food.lanes[1]
    let walk = food.walk
    let cafe = food.cafeteria
    let run = food.steps * food.step_run
    let rise = (food.top - floor_top) / (2.0 * food.steps)
    let landing_top = floor_top + food.steps * rise
    // The landing's z span, north of flight 1.
    let landing_z = [food.start_z - run - food.landing, food.start_z - run]
    let north_z = landing_z[0] - t
    let south_z = food.max_z + t

    // ---- The hallway and the stairwell's floor.
    let floors = [
        box_span(food.west_x, east_x, base, floor_top, food.min_z, food.max_z),
        box_span(lane_a[0], lane_b[1], base, floor_top, landing_z[0], food.min_z),
    ]
    let landing = box_span(lane_a[0], lane_b[1], floor_top, landing_top, landing_z[0], landing_z[1])
    // Flight 1 climbs north (-Z) from start_z in lane a; flight 2 climbs
    // south from the landing in lane b. Five fine collision rises per step.
    let flights = [
        { lane = lane_a start_z = food.start_z direction = -1.0 base = floor_top },
        { lane = lane_b start_z = landing_z[1] direction = 1.0 base = landing_top },
    ]
    let steps = []
    let fine_steps = []
    for flight in flights {
        for i in range(food.steps) {
            let z0 = flight.start_z + flight.direction * i * food.step_run
            let z1 = z0 + flight.direction * food.step_run
            let lo = z0
            let hi = z1
            if z1 < z0 {
                lo = z1
                hi = z0
            }
            steps.push(box_span(flight.lane[0], flight.lane[1], floor_top, flight.base + (i + 1) * rise, lo, hi))
            for k in range(5) {
                let f0 = flight.start_z + flight.direction * (i + k / 5.0) * food.step_run
                let f1 = f0 + flight.direction * food.step_run / 5.0
                let flo = f0
                let fhi = f1
                if f1 < f0 {
                    flo = f1
                    fhi = f0
                }
                fine_steps.push(box_span(flight.lane[0], flight.lane[1], floor_top,
                    flight.base + (i + (k + 1) / 5.0) * rise, flo, fhi))
            }
        }
    }
    // The top floor: the landing over the hallway (its slab is the
    // hallway's ceiling) and the walkway north to the food court.
    let top_floors = [
        box_span(lane_a[0], east_x, food.ceiling, food.top, food.min_z, food.max_z),
        box_span(east_x, walk[1], food.top - 0.2, food.top, food.min_z, food.max_z),
        box_span(walk[0], walk[1], food.top - 1.0, food.top, cafe.z, food.min_z),
    ]

    // ---- Walls and ceilings.
    let walls = [
        // West of lane a, the whole height.
        box_span(lane_a[0] - t, lane_a[0], base, food.top_ceiling, north_z, south_z),
        // North of the landing.
        box_span(lane_a[0] - t, walk[0], base, food.top_ceiling, north_z, landing_z[0]),
        // Between the lanes, beside both flights.
        box_span(lane_a[1], lane_b[0], base, food.top_ceiling, landing_z[1], food.min_z),
        // Between lane b and the walkway, then the walkway's west wall.
        box_span(lane_b[1], walk[0], base, food.top_ceiling, landing_z[0], food.min_z),
        box_span(walk[0] - t, walk[0], food.top - 1.0, food.top_ceiling, cafe.z, landing_z[0]),
        // The walkway's east wall.
        box_span(walk[1], walk[1] + t, food.top, food.top_ceiling, cafe.z, south_z),
        // South: beside the hallway and the top landing.
        box_span(lane_a[0] - t, east_x, base, food.top_ceiling, food.max_z, south_z),
        box_span(east_x, walk[1] + t, food.top, food.top_ceiling, food.max_z, south_z),
        // The hallway's north side east of the stairs (under the walkway).
        box_span(lane_b[1], east_x, base, food.top - 1.0, food.min_z - 0.2, food.min_z),
    ]
    let ceilings = [
        box_span(lane_a[0] - t, walk[0], food.top_ceiling, food.top_ceiling + 0.3, north_z, south_z),
        box_span(walk[0] - t, walk[1] + t, food.top_ceiling, food.top_ceiling + 0.3, cafe.z, south_z),
    ]

    // ---- Lights: a lamp in the hallway and over the landing; the rest
    // glow without a lamp.
    let lights = T { name = "subway_food_court_wing_lights" }
    let fixtures = [
        { at = [(food.west_x + east_x) / 2.0, food.ceiling, (food.min_z + food.max_z) / 2.0] lit = true yaw = Math.pi / 2.0 },
        { at = [(lane_a[0] + lane_b[1]) / 2.0, food.top_ceiling, (landing_z[0] + landing_z[1]) / 2.0] lit = true yaw = Math.pi / 2.0 },
        { at = [(lane_a[0] + lane_b[1]) / 2.0, food.top_ceiling, food.min_z - 2.4] lit = false yaw = 0.0 },
        { at = [(walk[0] + walk[1]) / 2.0, food.top_ceiling, (food.min_z + food.max_z) / 2.0] lit = false yaw = 0.0 },
        { at = [(walk[0] + walk[1]) / 2.0, food.top_ceiling, food.min_z - 6.0] lit = true yaw = 0.0 },
        { at = [(walk[0] + walk[1]) / 2.0, food.top_ceiling, cafe.z + 4.0] lit = false yaw = 0.0 },
    ]
    for i in range(len(fixtures)) {
        let spec = fixtures[i]
        let fixture = fluorescent_light({ name = "subway_food_wing_light_" + i light = spec.lit intensity = 2.0 distance = 9.0 })
        let spot = T.position(spec.at[0], spec.at[1], spec.at[2]).rotation(0.0, spec.yaw, 0.0) { fixture }
        lights.attach(spot)
    }

    // The food court: its doorway (local z = 0, x = 0) at the walkway's
    // end, the room running north (turned half round).
    let cafe_holder = T { name = "subway_food_court_holder" }
    let cafe_spot = T.position(cafe.x, food.top, cafe.z).rotation(0.0, Math.pi, 0.0) { cafe_holder }

    fn zone(name, x0, x1, y0, y1, z0, z1) {
        let one = Zone.cube([(x1 - x0) / 2.0, (y1 - y0) / 2.0, (z1 - z0) / 2.0]).enable_events() { name = name }
        let spot = T.position((x0 + x1) / 2.0, (y0 + y1) / 2.0, (z0 + z1) / 2.0) { one }
        return { zone = one spot = spot }
    }
    // Feet height: from just under the top floor to the food court's upper
    // deck (5.2 m up).
    let zones = [
        zone("subway_food_top_landing_zone", lane_a[0], walk[1], food.top - 0.6, food.top + 3.0, food.min_z, food.max_z),
        zone("subway_food_walkway_zone", walk[0], walk[1], food.top - 0.6, food.top + 3.0, cafe.z, food.min_z),
        zone("subway_food_court_zone", cafe.x - cafe.width / 2.0, cafe.x + cafe.width / 2.0, food.top - 0.6, food.top + 6.5,
            cafe.z - cafe.depth, cafe.z),
    ]
    let zone_spots = T { name = "subway_food_court_zones" }
    for one in zones { zone_spots.attach(one.spot) }

    let root = T {
        name = "subway_loop_food_court"
        CombineMesh {
            name = "subway_food_wing_walls"
            concrete.material
            Texture.with_uri(concrete.uri)
            TextureFiltering.linear()
            for part in walls { cube(part, WALL) }
            for part in ceilings { cube(part, CEILING) }
        }
        CombineMesh {
            name = "subway_food_wing_floors"
            tiles
            Texture.with_uri(TILES)
            TextureFiltering.linear()
            for part in floors { cube(part, TILE_COLOR) }
            for part in top_floors { cube(part, TILE_COLOR) }
        }
        CombineMesh {
            name = "subway_food_wing_stairs"
            paint
            for part in steps { cube(part, STEP_COLOR) }
            cube(landing, STEP_COLOR)
        }
        lights
        cafe_spot
        zone_spots
        for part in floors { solid(part) }
        for part in top_floors { solid(part) }
        for part in walls { solid(part) }
        for part in ceilings { solid(part) }
        solid(landing)
        for part in fine_steps { solid(part) }
    }

    let state = { built = false inside = {} }
    fn yours(event) { return event.movement_target == player.root }
    fn inside_any() {
        for i in range(len(zones)) { if state.inside["" + i] { return true } }
        return false
    }
    fn watch(i) {
        on(zones[i].zone, "ZoneEntered", fn(event) {
            if !yours(event) { return }
            state.inside["" + i] = true
            if !state.built {
                state.built = true
                let room = ship_mall_cafeteria()
                cafe_holder.attach(room)
                print("[subway-station] food court built")
            }
            cafe_holder.set_rendered(true)
        })
        on(zones[i].zone, "ZoneExited", fn(event) {
            if !yours(event) { return }
            state.inside["" + i] = false
            if !inside_any() { cafe_holder.set_rendered(false) }
        })
    }
    for i in range(len(zones)) { watch(i) }
    return { root = root }
}
