import { anime_surface, anime_surface_definition } from "../materials/anime_surface.mms"
import { emissive_surface } from "../materials/emissive_surface.mms"
import { span, draw, solid } from "../buildings/house_parts.mms"

// The Subway Station map's roads, on its terrace (subway_loop_layout): a
// main road running the length of the terrace south of the line, and a
// side road north from it across the line at a level crossing to the
// houses and buildings beyond. The crossing has planks between and beside
// the rails, a crossbuck and red lamps on a post at each side, and a gate
// arm each side that comes down while the train is near (and the lamps
// light) and goes up again once it's gone.
//
// train_position(): the train's [x, z] (subway_loop_train's position()).
// Returns { root, crossing_x }.
let MAIN_Z = 62.0
let ROAD_WIDTH = 7.0
let SIDE_WIDTH = 6.0
// The side road and its crossing, and how near the train has to be (along
// the line) for the gates to close.
let CROSSING_X = 120.0
let SIDE_NORTH_Z = 6.0
let NEAR = 70.0
let GATE_SECONDS = 1.6

fn gate(name, x, z, facing, material, lamp_material) {
    // The arm pivots about the post's top, swinging from up (pointing at
    // the sky) to down (across the road along -X turned by facing).
    let arm = T.position(0.0, 1.1, 0.0).rotation(0.0, 0.0, -Math.pi / 2.0) {
        name = name + "_arm"
        T.position(-SIDE_WIDTH / 4.0 - 0.3, 0.0, 0.0).scale(SIDE_WIDTH / 2.0 + 0.6, 0.1, 0.1) {
            R.cube() { material C.rgba(0.95, 0.95, 0.95, 1.0) }
        }
        for i in range(4) {
            T.position(-0.6 - i * 0.8, 0.0, 0.0).scale(0.3, 0.11, 0.11) { R.cube() { material C.rgba(0.85, 0.12, 0.1, 1.0) } }
        }
    }
    let lamps = []
    let lamp_parts = T { name = name + "_lamps" }
    for side in [-0.18, 0.18] {
        let lamp = T.position(side, 2.2, 0.1).scale(0.14, 0.14, 0.06) {
            R.cube() { lamp_material C.rgba(0.25, 0.05, 0.05, 1.0) }
        }
        lamp_parts.attach(lamp)
        lamps.push(lamp)
    }
    let root = T.position(x, 0.0, z).rotation(0.0, facing, 0.0) {
        name = name
        // Post, crossbuck (two crossed boards) and the lamp board.
        T.position(0.0, 1.5, 0.0).scale(0.12, 3.0, 0.12) { R.cube() { material C.rgba(0.85, 0.85, 0.85, 1.0) } }
        T.position(0.0, 2.75, 0.08).rotation(0.0, 0.0, 0.6).scale(1.2, 0.18, 0.04) { R.cube() { material C.rgba(0.97, 0.97, 0.95, 1.0) } }
        T.position(0.0, 2.75, 0.08).rotation(0.0, 0.0, -0.6).scale(1.2, 0.18, 0.04) { R.cube() { material C.rgba(0.97, 0.97, 0.95, 1.0) } }
        T.position(0.0, 2.2, 0.05).scale(0.62, 0.24, 0.04) { R.cube() { material C.rgba(0.1, 0.1, 0.11, 1.0) } }
        lamp_parts
        arm
    }
    return { root = root arm = arm lamps = lamps }
}

export fn subway_loop_roads(layout, train_position) {
    let road = Material(anime_surface_definition("far")).inputs({
        shade_color = [0.20, 0.20, 0.26] shade_strength = 0.45 shade_threshold = 0.1 lit_threshold = 1.6
        rim_color = [1.0, 1.0, 1.0] rim_strength = 0.0 rim_power = 4.0
    })
    let paint = anime_surface()
    let lamp_material = emissive_surface()
    let terrace = layout.terrace
    let y = terrace.y
    let line_z = layout.line.portal_run + layout.line.turn_radius
    let side_half = SIDE_WIDTH / 2.0
    let road_parts = [
        span(terrace.min_x + 2.0, terrace.max_x - 2.0, y, y + 0.03, MAIN_Z - ROAD_WIDTH / 2.0, MAIN_Z + ROAD_WIDTH / 2.0),
        span(CROSSING_X - side_half, CROSSING_X + side_half, y, y + 0.03, SIDE_NORTH_Z, MAIN_Z - ROAD_WIDTH / 2.0),
    ]
    // Dashes down the main road's middle and the side road's.
    let dashes = []
    let dash_count = Math.floor((terrace.max_x - terrace.min_x - 4.0) / 6.0)
    for i in range(dash_count) {
        let x = terrace.min_x + 4.0 + i * 6.0
        dashes.push(span(x, x + 3.0, y + 0.03, y + 0.04, MAIN_Z - 0.08, MAIN_Z + 0.08))
    }
    let side_count = Math.floor((MAIN_Z - ROAD_WIDTH / 2.0 - SIDE_NORTH_Z) / 6.0)
    for i in range(side_count) {
        let z = SIDE_NORTH_Z + 1.0 + i * 6.0
        // Not on the crossing itself.
        if Math.abs(z + 1.5 - line_z) > 4.0 { dashes.push(span(CROSSING_X - 0.08, CROSSING_X + 0.08, y + 0.03, y + 0.04, z, z + 3.0)) }
    }
    // The crossing's planks: level with the rail tops between and beside
    // the rails (the rails show through as lines).
    let plank_top = layout.rail_y - 0.02
    let gauge = layout.gauge
    let planks = [
        span(CROSSING_X - side_half, CROSSING_X + side_half, layout.ballast_top, plank_top, line_z - gauge / 2.0 + 0.1, line_z + gauge / 2.0 - 0.1),
        span(CROSSING_X - side_half, CROSSING_X + side_half, y, plank_top, line_z + gauge / 2.0 + 0.1, line_z + 1.9),
        span(CROSSING_X - side_half, CROSSING_X + side_half, y, plank_top, line_z - 1.9, line_z - gauge / 2.0 - 0.1),
    ]
    // A gate each side of the line, on the road's right as you drive up to
    // it, its arm reaching across.
    let south = gate("subway_crossing_gate_south", CROSSING_X + side_half + 0.5, line_z + 4.0, 0.0, paint, lamp_material)
    let north = gate("subway_crossing_gate_north", CROSSING_X - side_half - 0.5, line_z - 4.0, Math.pi, paint, lamp_material)
    let gates = [south, north]
    let state = { down = false progress = 0.0 elapsed = 0.0 mover = null blink = 0.0 lit = -2 moving = false }
    fn place_arms() {
        // Up is a quarter turn about the post (-X turned to +Y); down lies flat.
        let angle = -(1.0 - state.progress) * Math.pi / 2.0
        for g in gates { g.arm.update_transform([0.0, 1.1, 0.0], [0.0, 0.0, angle], [1.0, 1.0, 1.0]) }
    }
    fn light(on_index) {
        if on_index == state.lit { return }
        state.lit = on_index
        for g in gates {
            for i in range(len(g.lamps)) {
                let lit = on_index == i
                let tint = [0.25, 0.05, 0.05, 1.0]
                if lit { tint = [1.0, 0.12, 0.08, 1.0] }
                g.lamps[i].query("renderable").set_color(tint)
            }
        }
    }
    // Four times a second: is the train near? The arms move (and the lamps
    // blink) only while closing, closed or opening.
    state.mover = on(world, "FrameTick", fn(event) {
        let dt = event.dt_sec
        state.elapsed = state.elapsed + dt
        if state.elapsed >= 0.25 {
            state.elapsed = 0.0
            let at = train_position()
            let near = Math.abs(at[0] - CROSSING_X) < NEAR && Math.abs(at[1] - line_z) < 12.0
            state.down = near
        }
        let target = 0.0
        if state.down { target = 1.0 }
        let step = dt / GATE_SECONDS
        if state.progress < target { state.progress = Math.clamp(state.progress + step, 0.0, 1.0) }
        if state.progress > target { state.progress = Math.clamp(state.progress - step, 0.0, 1.0) }
        let moving = state.progress != target
        if moving || state.moving { place_arms() }
        state.moving = moving
        if state.down || state.progress > 0.0 {
            state.blink = state.blink + dt
            if state.blink % 1.0 < 0.5 { light(0) } else { light(1) }
        } else { light(-1) }
    })
    let root = T {
        name = "subway_roads"
        Raycastable.disabled()
        CombineMesh {
            road
            for part in road_parts { draw(part, [0.24, 0.23, 0.28]) }
            for part in planks { draw(part, [0.32, 0.28, 0.24]) }
        }
        CombineMesh {
            paint
            for part in dashes { draw(part, [0.96, 0.96, 0.92]) }
        }
        for part in planks { solid(part) }
        south.root
        north.root
    }
    return { root = root crossing_x = CROSSING_X }
}
