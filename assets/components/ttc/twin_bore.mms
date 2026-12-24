import { SUBWAY_SECTION } from "../subway_station_platform.mms"
import { flare_x, flare_slope } from "../subway_station_flare.mms"
import { platform_concrete_surface } from "../materials/subway_platform_surfaces.mms"
import { anime_surface } from "../materials/anime_surface.mms"
import { electric_path, electric_track_lod, PLATE_COLOR, RAIL_COLOR } from "../trains/electric_track.mms"
import { tunnel_tubes, tunnel_lamp_string, TUBE_SPACING } from "./tunnel_light.mms"

let RADIUS = 2.72
let CENTRE_X = 2.82
let CURVE = 20.0
// Keep a full car half-length of tangent track before each circular portal.
let ADAPTER = CURVE + 9.0
let WALL = 0.22
let SIDES = 48
let LINING = [0.20, 0.18, 0.18]
// Where the bores' tubes sit on the lining: this far round from the top,
// on the outer side.
let BORE_TUBE_ANGLE = 0.9
let BED = [0.115, 0.075, 0.068]

type TwinBoreOptions = { name: str, length: f32 }

// The same S curve drives train poses and the authored rail mesh.
export fn bore_track(z: f32, length: f32) -> vec2 {
    let from_end = Math.min(z, length - z)
    if from_end >= CURVE { return [CENTRE_X, 0.0] }
    let x = SUBWAY_SECTION.track_x
    let slope = flare_slope(x, CENTRE_X, from_end, CURVE)
    if z > length / 2.0 { slope = -slope }
    return [flare_x(x, CENTRE_X, from_end, CURVE), slope]
}

fn face(points: any, key: str, color: vec3) -> any {
    return R.polygon(key, points) { C.rgba(color[0], color[1], color[2], 1.0) }
}

// Radial wedges connect circle samples to the square's perimeter at equal
// angles. Include the corner angles in the sample set so no wedge cuts a
// corner. The common bottom slab covers the part below rail level.
fn portal() -> any {
    let square_x = CENTRE_X
    let square_y = RADIUS
    let corner = Math.atan2(square_y, square_x)
    let angles = [0.0, corner, Math.pi / 2.0, Math.pi - corner, Math.pi,
        Math.pi + corner, 3.0 * Math.pi / 2.0, 2.0 * Math.pi - corner, 2.0 * Math.pi]
    let outer = []
    let inner = []
    for sector in range(8) {
        for i in range(6) {
            let a = angles[sector] + (angles[sector + 1] - angles[sector]) * i / 6.0
            let dx = Math.cos(a)
            let dy = Math.sin(a)
            let r = Math.min(square_x / Math.max(Math.abs(dx), 0.0001), square_y / Math.max(Math.abs(dy), 0.0001))
            outer.push([r * dx, r * dy])
            inner.push([(RADIUS - 0.006) * dx, (RADIUS - 0.006) * dy])
        }
    }
    return T {
        for i in range(len(inner)) {
            let j = (i + 1) % len(inner)
            face([inner[i], outer[i], outer[j], inner[j]], "ttc_bore_portal_" + i, LINING)
        }
    }
}

fn block(x: f32, y: f32, z: f32, w: f32, h: f32, d: f32, color: vec3) -> any {
    return T.position(x, y, z).scale(w, h, d) { R.cube() { C.rgba(color[0], color[1], color[2], 1.0) } }
}

fn solid(x: f32, y: f32, z: f32, w: f32, h: f32, d: f32) -> any {
    return T.position(x, y, z) {
        Zone.cube([w / 2.0, h / 2.0, d / 2.0]) { Collidable.static().friction(0.85) {} }
    }
}

export fn twin_bore(options: TwinBoreOptions) -> any {
    let length = options.length
    let span = length - 2.0 * ADAPTER
    let s = SUBWAY_SECTION
    let top = s.tunnel_ceiling
    let cy = top - RADIUS
    let floor = s.slab_top
    let width = 2.0 * CENTRE_X
    let concrete = platform_concrete_surface("middle", 3.0)
    let rail = anime_surface()
    let adapters = []
    for end in [0.0, 1.0] {
        let start = end * (length - ADAPTER)
        for side in [-1.0, 1.0] {
            for i in range(14) {
                let a = start + i * ADAPTER / 14.0
                let b = start + (i + 1) * ADAPTER / 14.0
                let xa = s.trackway_half + (width - s.trackway_half) * (bore_track(a, length)[0] - s.track_x) / (CENTRE_X - s.track_x)
                let xb = s.trackway_half + (width - s.trackway_half) * (bore_track(b, length)[0] - s.track_x) / (CENTRE_X - s.track_x)
                let dx = side * (xb - xa)
                adapters.push({ x = side * ((xa + xb) / 2.0 + WALL / 2.0) z = (a + b) / 2.0
                    yaw = Math.atan2(dx, b - a) length = Math.sqrt(dx * dx + (b - a) * (b - a)) + 0.04 })
            }
        }
    }
    let root = T {
        name = options.name
        CombineMesh {
            name = options.name + "_lining"
            concrete.material
            Texture.with_uri(concrete.uri)
            TextureFiltering.linear()
            block(0.0, floor - 0.20, length / 2.0, 2.0 * width, 0.4, length, BED)
            for side in [-1.0, 1.0] {
                T.position(side * CENTRE_X, cy, ADAPTER).rotation(Math.pi / 2.0, 0.0, 0.0) {
                    R.helix_tube(0.0, RADIUS, span, 0.0, 0.0, 1, SIDES, true) {
                        C.rgba(LINING[0], LINING[1], LINING[2], 1.0)
                    }
                }
                T.position(side * CENTRE_X, cy, ADAPTER).rotation(0.0, Math.pi, 0.0) { portal() }
                T.position(side * CENTRE_X, cy, length - ADAPTER) { portal() }
            }
            for end in [0.0, 1.0] {
                let start = end * (length - ADAPTER)
                block(0.0, top + 0.15, start + ADAPTER / 2.0, 2.0 * width, 0.3, ADAPTER, LINING)
            }
            for panel in adapters {
                T.position(panel.x, (top + floor) / 2.0, panel.z).rotation(0.0, panel.yaw, 0.0) {
                    block(0.0, 0.0, 0.0, WALL, top - floor, panel.length, LINING)
                }
            }
        }
        solid(0.0, floor - 0.20, length / 2.0, 2.0 * width, 0.4, length)
        for side in [-1.0, 1.0] {
            for i in range(SIDES) {
                let a = Math.pi * 2.0 * (i + 0.5) / SIDES
                let radius = RADIUS * Math.cos(Math.pi / SIDES) + WALL / 2.0
                let chord = 2.0 * (RADIUS + WALL) * Math.sin(Math.pi / SIDES)
                if cy + RADIUS * Math.sin(a) > floor - WALL {
                    T.position(side * CENTRE_X + radius * Math.cos(a), cy + radius * Math.sin(a), length / 2.0)
                        .rotation(0.0, 0.0, a) {
                        solid(0.0, 0.0, 0.0, WALL, chord, span)
                    }
                }
            }
            // Horizontal bands fill the part of each portal outside the
            // opening. Use the widest circle section in each band to
            // keep the collider clear of the train's swept envelope.
            for i in range(16) {
                let y0 = floor + (top - floor) * i / 16.0
                let y1 = floor + (top - floor) * (i + 1) / 16.0
                let near_y = Math.clamp(cy, y0, y1) - cy
                let opening = Math.sqrt(RADIUS * RADIUS - near_y * near_y)
                for end in [-1.0, 1.0] {
                    for z in [ADAPTER, length - ADAPTER] {
                        solid(side * CENTRE_X + end * (CENTRE_X + opening) / 2.0, (y0 + y1) / 2.0,
                            z, CENTRE_X - opening, y1 - y0, 0.16)
                    }
                }
            }
        }
        for end in [0.0, 1.0] {
            let start = end * (length - ADAPTER)
            solid(0.0, top + 0.15, start + ADAPTER / 2.0, 2.0 * width, 0.3, ADAPTER)
        }
        for panel in adapters {
            T.position(panel.x, (top + floor) / 2.0, panel.z).rotation(0.0, panel.yaw, 0.0) {
                solid(0.0, 0.0, 0.0, WALL, top - floor, panel.length)
            }
        }
    }
    // Lit like the line tunnels (ttc/tunnel_light.mms): in each adapter a
    // tube every TUBE_SPACING along each wall's top, following the S, and a
    // lamp string down the middle; in each bore a row of tubes on its outer
    // upper lining (BORE_TUBE_ANGLE from the top, just in from the surface)
    // and a lamp string along its crown.
    let spots = []
    let adapter_tubes = Math.max(1, Math.round(ADAPTER / TUBE_SPACING))
    for end in [0.0, 1.0] {
        let start = end * (length - ADAPTER)
        for side in [-1.0, 1.0] {
            for i in range(adapter_tubes) {
                let z = start + (i + 0.5) * ADAPTER / adapter_tubes
                let track = bore_track(z, length)
                let x = s.trackway_half + (width - s.trackway_half) * (track[0] - s.track_x) / (CENTRE_X - s.track_x)
                let slope = (width - s.trackway_half) * track[1] / (CENTRE_X - s.track_x)
                spots.push({ position = [side * (x - 0.23), top - 0.48, z] yaw = Math.atan2(side * slope, 1.0) })
            }
        }
        let lamps = T.position(0.0, top - 0.35, start + ADAPTER / 2.0) {
            tunnel_lamp_string(options.name + "_adapter_lamps_" + end, ADAPTER, adapter_tubes)
        }
        root.attach(lamps)
    }
    let bore_tubes = Math.max(1, Math.round(span / TUBE_SPACING))
    let inset = RADIUS - 0.12
    for side in [-1.0, 1.0] {
        for i in range(bore_tubes) {
            let z = ADAPTER + (i + 0.5) * span / bore_tubes
            spots.push({ position = [side * (CENTRE_X + inset * Math.sin(BORE_TUBE_ANGLE)),
                cy + inset * Math.cos(BORE_TUBE_ANGLE), z] yaw = 0.0 })
        }
        let crown = T.position(side * CENTRE_X, cy + RADIUS - 0.35, length / 2.0) {
            tunnel_lamp_string(options.name + "_bore_lamps_" + side, span, bore_tubes)
        }
        root.attach(crown)
    }
    root.attach(tunnel_tubes(options.name + "_lights", spots))
    for side in [-1.0, 1.0] {
        for end in [0.0, 1.0] {
            let start = end * (length - ADAPTER)
            let points = []
            for i in range(15) {
                let z = start + ADAPTER * i / 14.0
                points.push([side * bore_track(z, length)[0], z])
            }
            let adapter = electric_path(options.name + "_adapter_" + side + "_" + end, points,
                s.gauge, 0.7, s.rail_y, PLATE_COLOR, RAIL_COLOR, rail)
            root.attach(adapter)
        }
        let rails = T.position(side * CENTRE_X, 0.0, length / 2.0) {
            electric_track_lod(options.name + "_track_" + side, span, s.gauge, 0.7, s.rail_y, PLATE_COLOR, RAIL_COLOR, rail)
        }
        root.attach(rails)
    }
    return { root = root region = [[0.0, (floor + top) / 2.0, length / 2.0],
        [width + WALL, (top - floor) / 2.0 + 0.5, length / 2.0]] }
}
