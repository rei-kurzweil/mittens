import { anime_surface_definition } from "../materials/anime_surface.mms"
import { pool_tile_material } from "../materials/pool_tiles.mms"
import { pool_building, pool_building_with_stairs } from "../buildings/pool_building.mms"
import { sakura_rooftop_layout, sakura_rooftop_link } from "../buildings/sakura_rooftop_link.mms"
import { lamp } from "../lamp.mms"
import { sakura_twilight_street } from "../buildings/sakura_twilight_street.mms"
import { sakura_twilight_lighting } from "../buildings/sakura_twilight_lighting.mms"
import { sakura_tree } from "../plants/sakura_tree.mms"

// Minimal Town's buildings (examples/minimal-town.mms): Sakura Twilight cut
// down to the main building and two in the row, with no gohei, washroom or
// pool hall. The main roof's ramp is steeper and meets the road sooner. The
// Mitten base stands further out, beside a cross road that meets the main
// road from the north; the walkway (with its wall) still runs over the main
// road between the roofs. Also the twilight lighting and its pedestal.
//
// grab_rank: the session's grab rank (the lighting's shared controls).
// Returns { root, lighting, layout, hardware, box, colors }: layout holds the
// positions the arena and the players place things by; box(position, size,
// color) is a solid, collidable block in the hardware material.
export fn minimal_town_buildings(grab_rank: any) -> any {
    // The roof furniture and ramp follow the height of the main building.
    let storey_height = 3.2
    let roof_height = storey_height
    let roof_x = -18.0
    let tiles = pool_tile_material("middle", 1.0)
    let anime = anime_surface_definition("middle")
    let hardware = Material(anime).inputs({
        shade_color = [0.42, 0.43, 0.52]
        shade_strength = 0.6
        shade_threshold = 0.1
        lit_threshold = 1.6
        rim_color = [1.0, 0.84, 0.92]
        rim_strength = 0.22
        rim_power = 4.0
    })
    let root = T { name = "minimal_town_buildings" }
    let lighting = sakura_twilight_lighting(grab_rank, hardware, true, true)
    root.attach(lighting.world)
    // On the south side of the main roof, facing back toward the spawn.
    let lighting_pedestal = lighting.pedestal
    let pedestal = T.position(roof_x + 1.3, roof_height, 3.4).rotation(0.0, Math.pi, 0.0) { lighting_pedestal }
    root.attach(pedestal)
    // Ground and road: large, mostly covered surfaces drawn last.
    let far_anime = anime_surface_definition("far")
    fn flat_material(shade_color: any) -> any {
        return Material(far_anime).inputs({
            shade_color = shade_color
            shade_strength = 0.45
            shade_threshold = 0.1
            lit_threshold = 1.6
            rim_color = [1.0, 1.0, 1.0]
            rim_strength = 0.0
            rim_power = 4.0
        })
    }
    let ground_material = flat_material([0.24, 0.32, 0.27])
    let road_material = flat_material([0.20, 0.20, 0.26])
    let colors = {
        white = [0.94, 0.96, 0.97]
        pink = [0.88, 0.65, 0.73]
        blue = [0.64, 0.78, 0.86]
    }

    fn box(position: any, size: any, color: any) -> any {
        return T.position(position[0], position[1], position[2]).scale(size[0], size[1], size[2]) {
            R.cube() { hardware C.rgba(color[0], color[1], color[2], 1.0) }
            Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
        }
    }

    // A larger blossom tree, offset from the stairwell side of each roof.
    fn roof_tree(origin: any, height: any) -> any {
        return T.position(origin[0] + 3.5, origin[1] + height, origin[2] - 2.5).scale(2.2, 2.2, 2.2) {
            sakura_tree(3, 1.15, 0.24)
        }
    }

    let ramp_entry_z = -0.4
    // Each street side (+Z) faces the road from the same 14 x 12 m footprint.
    let row_z = -26.0
    // The Mitten base, further out than the row: 22 m north of the main roof, its
    // east side against the cross road.
    let mitten_base = [-2.0, storey_height, -34.0]
    let cross_road = { x = mitten_base[0] + 7.0 + 1.5 + 4.5 width = 9.0 }
    // West of the walkway, so the gunner stands clear of the deck above.
    let pickup_parking = [mitten_base[0] - 4.0, mitten_base[2] + 11.0]
    let rooftop = sakura_rooftop_layout(roof_x, mitten_base, -0.23)
    let player_roof_exit = { side = 1.0 center = ramp_entry_z width = 5.0
        north = { center = rooftop.player_bridge_x - roof_x width = rooftop.width } }
    let npc_roof_exit = {
        south = { center = rooftop.npc_bridge_x - mitten_base[0] width = rooftop.width }
        north = { center = rooftop.ramp_x - mitten_base[0] width = rooftop.width }
    }
    fn roof_lighting(label: any, x: any, y: any, z: any, corner_x: any) -> any {
        return T {
            lamp(label + "_lamp", [x + corner_x, y, z - 4.9], 0.0, hardware)
            T.position(x, y + 2.25, z) {
                PL.color(1.0, 0.89, 0.82).intensity(1.35).distance(20.0) { name = label + "_roof_fill" }
            }
        }
    }
    root.attach(pool_building_with_stairs("sakura_twilight_main", [roof_x, 0.0, 0.0], [storey_height], 1.0, tiles,
        colors.pink, player_roof_exit))
    root.attach(roof_tree([roof_x, 0.0, 0.0], roof_height))
    root.attach(roof_lighting("sakura_twilight_main", roof_x, roof_height, 0.0, -5.7))
    root.attach(sakura_rooftop_link(rooftop, tiles))
    // A 20 m ramp (Sakura's is 40): steeper, and onto the road sooner.
    let main_ramp_run = 20.0
    root.attach(sakura_twilight_street(roof_x, roof_height, ramp_entry_z, ground_material, road_material, hardware,
        true, null, main_ramp_run, [cross_road]))

    let row = [
        { name = "sakura_twilight_row_0" x = -26.0 z = row_z color = colors.white },
        { name = "sakura_twilight_row_1" x = mitten_base[0] z = mitten_base[2] color = colors.blue },
    ]
    for building in row {
        let origin = [building.x, 0.0, building.z]
        let exits = null
        if building.x == mitten_base[0] { exits = npc_roof_exit }
        root.attach(pool_building(building.name, origin, 1, 1.0, false, tiles, building.color, true, true, exits))
        root.attach(roof_tree(origin, storey_height))
        root.attach(roof_lighting(building.name, building.x, storey_height, building.z, 5.7))
    }

    let layout = {
        storey_height = storey_height roof_height = roof_height roof_x = roof_x
        ramp_entry_z = ramp_entry_z row_z = row_z row = row
        mitten_base = mitten_base cross_road = cross_road pickup_parking = pickup_parking rooftop = rooftop
    }
    return { root = root lighting = lighting layout = layout hardware = hardware box = box colors = colors }
}
