import { ceramic_box, destroyable_ceramic_box } from "./pool_building.mms"

// The roof openings, bridge deck and navigation all use this layout.
export fn sakura_rooftop_layout(player_x, npc_base, ground_y) {
    return {
        player_x = player_x npc_x = npc_base[0] npc_z = npc_base[2] y = npc_base[1]
        player_bridge_x = player_x + 3.0 npc_bridge_x = npc_base[0] + 2.5
        cross_z = (npc_base[2] + 4.0) / 2.0 width = 2.8
        ramp_x = npc_base[0] - 5.0 ramp_top_z = npc_base[2] - 5.9
        ramp_bottom_z = npc_base[2] - 16.0 ground_y = ground_y
    }
}

export fn sakura_rooftop_link(layout, tiles) {
    let pale = [0.93, 0.93, 0.95]
    let y = layout.y
    let half = layout.width / 2.0
    let player_edge = -6.0
    let npc_edge = layout.npc_z + 6.0
    let cross_near = layout.cross_z + half
    let cross_far = layout.cross_z - half
    let west = layout.player_bridge_x - 4.5
    let east = layout.npc_bridge_x + half
    let wall_end = layout.npc_bridge_x - half - 0.22
    let rise = y - layout.ground_y
    let run = layout.ramp_top_z - layout.ramp_bottom_z
    return T {
        name = "sakura_twilight_rooftop_link"
        T { name = "sakura_twilight_bridge"
            ceramic_box([layout.player_bridge_x, y - 0.11, (player_edge + cross_near) / 2.0],
                [layout.width, 0.22, player_edge - cross_near], pale, tiles)
            ceramic_box([(west + east) / 2.0, y - 0.11, layout.cross_z],
                [east - west, 0.22, layout.width], pale, tiles)
            ceramic_box([layout.npc_bridge_x, y - 0.11, (npc_edge + cross_far) / 2.0],
                [layout.width, 0.22, cross_far - npc_edge], pale, tiles)
            T { name = "sakura_twilight_bridge_cover"
                destroyable_ceramic_box([(west + wall_end) / 2.0, y + 1.35, cross_far + 0.26],
                    [wall_end - west, 2.7, 0.50], [0.90, 0.80, 0.83], tiles)
            }
        }
        T.position(layout.ramp_x, (y + layout.ground_y) / 2.0, (layout.ramp_top_z + layout.ramp_bottom_z) / 2.0)
            .rotation(-Math.atan2(rise, run), 0.0, 0.0) {
            name = "sakura_twilight_npc_ramp"
            ceramic_box([0.0, -0.11, 0.0], [layout.width, 0.22, Math.sqrt(rise * rise + run * run)], pale, tiles)
        }
    }
}

export fn sakura_rooftop_paths(layout) {
    let x = layout.npc_x
    let y = layout.y
    let z = layout.npc_z
    let player = layout.player_x
    let a = layout.player_bridge_x
    let b = layout.npc_bridge_x
    let turn = layout.cross_z
    let ramp = layout.ramp_x
    let min_x = player - 6.45
    let max_x = x + 6.45
    let clearance = layout.width / 2.0 - 0.35
    let crest = [ramp, y, layout.ramp_top_z]
    let foot = [ramp, layout.ground_y, layout.ramp_bottom_z]
    let player_roof = [a, y, -4.55]
    let npc_front = [b, y, z + 4.85]
    let npc_back = [x - 5.8, y, z - 4.75]
    let east_roof = [x + 5.65, y, z - 4.3]
    let graph = PathGraph({
        nodes = [player_roof, [a, y, -6.0], [a, y, turn], [b, y, turn], [b, y, z + 6.0],
            npc_front, npc_back, east_roof, [x + 5.75, y, z + 4.85], crest, foot]
        bounds = [min_x, max_x, foot[2], 5.45]
        // Outside the bridge and ramp footprint. Keep the corners, entrances
        // and crest as nodes so a route stays on the authored walking surface.
        obstacles = [
            [min_x, ramp - clearance, foot[2] - 0.01, z - 6.0],
            [ramp + clearance, max_x, foot[2] - 0.01, z - 6.0],
            [min_x, x - 6.45, z - 6.0, z + 6.0],
            [min_x, b - clearance, z + 6.0, turn - 0.65],
            [b + clearance, max_x, z + 6.0, -6.0],
            [min_x, a - clearance, turn - clearance, -6.0],
            [a + clearance, b + clearance, turn + clearance, -6.0],
            [player + 6.45, max_x, -6.0, 5.45],
            // Roof fixtures and the main roof's stair opening.
            [x + 2.75, x + 4.25, z - 3.25, z - 1.75],
            [x - 3.6, x - 0.2, z + 3.0, z + 4.55],
            [x - 3.95, x - 0.75, z + 0.25, z + 2.05],
            [player - 6.0, player - 3.15, 0.95, 5.45]
        ]
    }) { name = "sakura_twilight_mitten_paths" }
    // The roofs and bridge are level; only the ramp slopes, to the ground.
    fn height_at(at_x: f32, at_z: f32) -> f32 {
        if at_z >= layout.ramp_top_z || Math.abs(at_x - ramp) > layout.width / 2.0 { return y }
        let up = Math.clamp((at_z - layout.ramp_bottom_z) / (layout.ramp_top_z - layout.ramp_bottom_z), 0.0, 1.0)
        return layout.ground_y + (y - layout.ground_y) * up
    }
    fn plan(here, goal) {
        let route = graph.route(here, goal)
        if !route { return null }
        let waypoints = route.points
        return { count = len(waypoints) point = fn(i) { return waypoints[i] } follow_height = true
            height_at = height_at }
    }
    return { root = graph
        bridge = { plan = plan points = [npc_front, player_roof, npc_front, east_roof, npc_back] }
        ramp = { plan = plan points = [npc_back, crest, foot, crest, npc_front] }
    }
}
