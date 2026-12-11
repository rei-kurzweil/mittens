import { anime_surface } from "./materials/anime_surface.mms"
import { low_rise_building_lod } from "./buildings/low_rise_building.mms"

// Radio Morning's side street: across the main road from the outdoor
// halt's parking lot, running south off the road at the start of its turn
// into the lot, with two low-rise apartment buildings on its west side,
// their fronts (entrance and balconies) facing the street. The street and
// the buildings' plot sit at the road's height there; the plot's west and
// south edges drop away like the road's.
//
// The buildings have levels of detail (low_rise_building_lod): full
// up close, with their storeys furnished on their own room graph (drawn only
// while the player is in or beside one), then their basic shape, a box,
// and nothing. Street and plot are drawn until HIDE m off; their collision
// stays at every distance.
//
// options: junction ([x, y, z]: where the street's centre line meets the
// main road's), road_half (half the main road's width), player (the local
// player's movement root, for the apartments' rooms).
// Returns { root }.
let LENGTH = 46.0
let WIDTH = 6.6
let HIDE = 220.0
// Between the street's west edge and a building's front wall (its balconies
// reach 1.4 m of it).
let SETBACK = 3.0
let BUILDING_DEPTH = 10.0
let BUILDING_WIDTH = 16.0
let BACK_YARD = 4.0
let PAINT = [0.28, 0.30, 0.33]
let PAVING = [0.74, 0.74, 0.71]

export fn radio_morning_side_street(options) {
    let material = anime_surface()
    let j = options.junction
    let x = j[0]
    let y = j[1]
    let north = j[2]
    let south = north - LENGTH
    let west = x - WIDTH / 2.0
    let front = west - SETBACK
    let center_x = front - BUILDING_DEPTH / 2.0
    let plot_x0 = front - BUILDING_DEPTH - BACK_YARD
    let plot_north = north - options.road_half
    fn slab(name, x0, x1, z0, z1, color) {
        return T.position((x0 + x1) / 2.0, y - 0.18, (z0 + z1) / 2.0).scale(x1 - x0, 0.36, z1 - z0) {
            name = name
            R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
            Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.25) {} }
        }
    }
    let middle = [(plot_x0 + x + WIDTH / 2.0) / 2.0, y, (north + south) / 2.0]
    let ground = T.position(middle[0], middle[1], middle[2]) {
        name = "radio_morning_side_street_lod"
        LOD.radius(LENGTH / 2.0 + 8.0) {
            T.position(-middle[0], -middle[1], -middle[2]) {
                CombineMesh.keep_transforms() {
                    name = "radio_morning_side_street_deck"
                    material
                    slab("radio_morning_side_street", west, x + WIDTH / 2.0, south, plot_north, PAINT)
                    slab("radio_morning_side_street_plot", plot_x0, west, south, plot_north, PAVING)
                }
                // A dashed centre line down the street.
                CombineMesh {
                    name = "radio_morning_side_street_markings"
                    material
                    Raycastable.disabled()
                    for i in range(Math.floor((plot_north - south) / 3.0)) {
                        T.position(x, y + 0.008, plot_north - 1.5 - i * 3.0).scale(0.10, 0.006, 1.5) {
                            R.cube() { C.rgba(0.92, 0.76, 0.27, 1.0) }
                        }
                    }
                }
            }
            LOD.level(HIDE) {}
        }
    }
    // Their fronts (+Z in their own frame) turned to face the street (+X).
    let first_z = plot_north - SETBACK - BUILDING_WIDTH / 2.0
    let second_z = first_z - BUILDING_WIDTH - 4.0
    let one = low_rise_building_lod("radio_morning_low_rise_0", [center_x, y, first_z], Math.pi / 2.0,
        { apartments_for = options.player }, null)
    let two = low_rise_building_lod("radio_morning_low_rise_1", [center_x, y, second_z], Math.pi / 2.0,
        { apartments_for = options.player color = [0.86, 0.80, 0.74] roof = [0.52, 0.36, 0.32] floors = 2 }, null)
    let root = T {
        name = "radio_morning_side_street"
        ground
        one
        two
    }
    return { root = root }
}
