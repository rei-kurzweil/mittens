import { truss, truss_span, truss_box, TRUSS_BOX_COLOR } from "./truss.mms"
import { gaussian_glow_material, glow_point } from "./materials/glow_splat.mms"

// Platform masts turn to boxes from here (as the skyline towers do).
let MAST_BOX_DISTANCE = 60.0

// simple (Radio Morning Simple): only the centre and the east block's
// passage, no towers; the one truss joins them.
export fn radio_tower_layout(morning: bool, simple: bool) -> any {
    let ring = [
        { x = 22.0 z = 0.0 size = 10.0 top = 4.0 depth = 8.0 hollow = true },
        { x = 11.0 z = -19.0 size = 9.0 top = 2.4 depth = 8.0 },
        { x = -11.0 z = -19.0 size = 9.0 top = 3.0 depth = 8.0 },
        { x = -22.0 z = 0.0 size = 10.0 top = 3.8 depth = 8.0 },
        { x = -11.0 z = 19.0 size = 9.0 top = 2.8 depth = 8.0 },
        { x = 11.0 z = 19.0 size = 9.0 top = 2.0 depth = 8.0 },
    ]
    let towers = [
        { x = -14.0 z = -7.0 size = 5.0 top = 5.2 depth = 13.2 approach = 2 },
        { x = -13.5 z = 7.5 size = 4.5 top = 5.0 depth = 13.0 approach = 4 },
        { x = -12.5 z = 0.0 size = 3.5 top = 4.8 depth = 12.8 approach = 3 },
    ]
    let layout = { ring = ring towers = towers passage_floor = 0.9 center_size = [16.0, 8.0, 1.6] }
    if morning {
        layout.center_size = [20.0, 12.0, 1.15]
        layout.cabinets_near = true
        ring[0] = { x = 18.0 z = 0.0 size = 10.0 top = 3.6 depth = 4.6 hollow = true }
        ring[1] = { x = 12.0 z = -14.0 size = 11.0 top = 1.0 depth = 1.85 }
        ring[3] = { x = -17.0 z = 0.0 size = 11.0 top = 2.0 depth = 2.4 }
        ring[5] = { x = 14.0 z = 20.0 size = 11.0 top = 1.25 depth = 1.9 }
    }
    if simple {
        let landing = ring[0]
        layout.ring = [landing]
        layout.towers = []
        layout.walkways = [{ a = [layout.center_size[0] / 2.0, 0.0, 0.0]
            b = [landing.x - landing.size / 2.0, layout.passage_floor, landing.z] }]
        return layout
    }
    layout.walkways = radio_tower_walkways(layout, morning)
    return layout
}

// Where the line from a square platform's centre toward (x, z) leaves it.
fn edge_toward(platform: any, x: f32, z: f32) -> vec2 {
    let dx = x - platform.x
    let dz = z - platform.z
    let length = Math.sqrt(dx * dx + dz * dz)
    let ux = dx / length
    let uz = dz / length
    let reach = platform.size / 2.0 / Math.max(Math.abs(ux), Math.abs(uz))
    return [platform.x + ux * reach, platform.z + uz * reach]
}

// Deck to deck: from a's top edge facing b to b's top edge facing a.
fn deck_span(a: any, b: any) -> any {
    let from = edge_toward(a, b.x, b.z)
    let to = edge_toward(b, a.x, a.z)
    return { a = [from[0], a.top, from[1]] b = [to[0], b.top, to[1]] }
}

// The walkable trusses ({ a, b }: the deck surface at each end): the
// centre's +x end to the east block's passage, the centre's -z side onto
// the roofs, ring neighbours, and each tower to its ring block. In Morning
// the pickup road runs west between the west block and the north-west
// block, so the trusses that would cross it low (west block to north-west
// block, north tower to north-west block) are left out. The truss
// builder (dreams_of_fountains_world.mms) reads these.
fn radio_tower_walkways(layout: any, morning: bool) -> any {
    let ring = layout.ring
    let center = layout.center_size
    let landing = ring[0]
    let roofs = edge_toward(ring[1], 5.5, -center[1] / 2.0)
    let spans = [
        { a = [center[0] / 2.0, 0.0, 0.0] b = [landing.x - landing.size / 2.0, layout.passage_floor, landing.z] },
        { a = [5.5, 0.0, -center[1] / 2.0] b = [roofs[0], ring[1].top, roofs[1]] },
    ]
    for i in range(len(ring)) {
        let next = ring[(i + 1) % len(ring)]
        if morning && i == 2 {
            // Its straight line runs through the south-west tower: start at
            // the block's north-west corner and land west of the tower.
            spans.push({ a = [ring[2].x - 4.0, ring[2].top, ring[2].z + ring[2].size / 2.0]
                b = [next.x - 3.0, next.top, next.z - next.size / 2.0] })
        } else if !(morning && i == 3) {
            spans.push(deck_span(ring[i], next))
        }
    }
    for tower in layout.towers {
        if !(morning && tower.approach == 4) { spans.push(deck_span(tower, ring[tower.approach])) }
    }
    return spans
}

// The shell and collision are always available, including the open west
// and east portals. LOD only manages the interior lining and fittings.
export fn radio_tower_passage(platform: any, floor: f32, tile: any, concrete: any, steel: any, viewer: any) -> any {
    let half = platform.size / 2.0
    let opening = 1.75
    let roof = platform.top - 0.38
    let bottom = platform.top - platform.depth
    let wall_height = roof - floor
    let wall_y = floor + wall_height / 2.0

    fn box(position: vec3, size: vec3, material: any, color: vec3) -> any {
        return T.position(position[0], position[1], position[2]).scale(size[0], size[1], size[2]) {
            R.cube() { material C.rgba(color[0], color[1], color[2], 1.0) }
            Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
        }
    }
    let gray = [0.72, 0.75, 0.78]
    let white = [0.91, 0.94, 0.96]
    let base = [0.49, 0.52, 0.57]
    let inner = LOD.hysteresis(0.5) {
        name = "radio_tower_passage_lod"
        LOD.level(16.0) {}
    }
    let shell = T.position(platform.x, 0.0, platform.z) {
        name = "radio_tower_passage"
        box([0.0, (floor + bottom) / 2.0, 0.0], [platform.size, floor - bottom, platform.size], concrete, base)
        box([0.0, (roof + platform.top) / 2.0, 0.0], [platform.size, platform.top - roof, platform.size], tile, white)
        // Leave the central strip open, all the way through the block.
        for side in [-1.0, 1.0] {
            box([0.0, wall_y, side * (half + opening) / 2.0],
                [platform.size, wall_height, half - opening], concrete, gray)
        }
        box([half + 1.2, floor - 0.24, 0.0], [2.4, 0.48, 2.0 * opening], tile, white)
        for side in [-1.0, 1.0] {
            box([half + 1.24, floor + 0.43, side * (opening - 0.04)],
                [2.48, 0.86, 0.08], steel, gray)
        }
        box([half + 2.38, floor + 0.43, 0.0], [0.08, 0.86, 2.0 * opening], steel, gray)
        T.position(0.0, wall_y, 0.0) { inner }
    }

    let loading = { handle = null }
    loading.handle = on(world, "FrameTick", fn(event) {
        let eye = viewer()
        if !eye { return }
        let dx = eye[0] - platform.x
        let dy = eye[1] - wall_y
        let dz = eye[2] - platform.z
        if dx * dx + dy * dy + dz * dz > 16.0 * 16.0 { return }
        let detail = T.position(0.0, -wall_y, 0.0) {
            name = "radio_tower_passage_interior"
            CombineMesh {
                name = "radio_tower_passage_floor_tiles"
                tile
                T.position(0.0, floor + 0.012, 0.0).rotation(-Math.pi / 2.0, 0.0, 0.0)
                    .scale(platform.size, 2.0 * opening, 1.0) { R.plane() { C.rgba(0.84, 0.85, 0.80, 1.0) } }
            }
            CombineMesh {
                name = "radio_tower_passage_trim"
                steel
                for side in [-1.0, 1.0] {
                    T.position(0.0, floor + 0.18, side * (opening - 0.02))
                        .scale(platform.size - 0.08, 0.09, 0.035) { R.cube() { C.rgba(0.94, 0.67, 0.21, 1.0) } }
                }
                for x in [-3.2, 0.0, 3.2] {
                    T.position(x, roof - 0.08, 0.0).scale(0.9, 0.10, 0.36) {
                        R.cube() { C.rgba(0.92, 0.96, 1.0, 1.0) EM.on().intensity(0.75) }
                    }
                }
            }
        }
        inner.attach(detail)
        loading.handle.remove()
    })
    let red = gaussian_glow_material(0.9)
    let mast_bays = 5
    let mast_height = truss_span(mast_bays)
    let mast = T.position(platform.x + 1.25, platform.top, platform.z + 2.8) {
        name = "radio_tower_mast"
        // A light grey box from MAST_BOX_DISTANCE; the glow stays.
        T.position(0.0, mast_height / 2.0, 0.0).rotation(0.0, 0.0, Math.pi / 2.0) {
            LOD.radius(mast_height / 2.0) {
                truss(mast_bays, false, steel)
                LOD.level(MAST_BOX_DISTANCE) {
                    CombineMesh { steel C.rgba(TRUSS_BOX_COLOR[0], TRUSS_BOX_COLOR[1], TRUSS_BOX_COLOR[2], 1.0) truss_box(mast_height) }
                }
            }
        }
        T.position(0.0, mast_height, 0.0) { red glow_point(0.22, [1.0, 0.14, 0.04, 0.9]) }
    }
    return T { shell mast }
}
