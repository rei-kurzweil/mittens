import { f32 } from "types"
import { TRACK_LOD } from "./railroad_lod.mms"
import { keep_shared } from "../materials/glow_splat.mms"

// Electric (subway) track: no wooden sleepers. Where a sleeper would be,
// each rail stands on a thin tie plate, held by two rivets, one either side
// of the rail: two plates and four rivets per spacing. Plates and rivets
// are a dirty, slightly rusted dark grey-brown. The rails are taller than
// railroad_track's so they still reach the bed (the plates are thin), with
// their tops at base_height as before.
//
// Same frames and arguments as railroad_track / railroad_arc, with the
// plates' colour in place of the sleepers': electric_track along local +Z
// centred on the origin, electric_arc round the local origin (angle 0 at
// +X, positive toward -Z). The _lod forms cut a run into ~SEGMENT pieces,
// each drawn whole near, as rails only from TRACK_LOD.rails_only, and not
// at all from TRACK_LOD.nothing. electric_path follows a list of points
// (a station's flare, where the tracks spread apart). The rail heads' tops
// are their own batch, polished light grey (plastic.frag, a tight
// highlight from the tunnel and platform lights); `material` draws the
// rest.
export let PLATE_COLOR: vec3 = [0.27, 0.22, 0.19]
export let RAIL_COLOR: vec3 = [0.31, 0.245, 0.23]
export let RIVET_COLOR: vec3 = [0.33, 0.25, 0.20]
// From the rail tops down to the bed, as railroad_track's rails and sleepers.
let DEPTH = 0.22
let PLATE_THICK = 0.03
let PLATE_WIDTH = 0.30
let PLATE_LENGTH = 0.16
let RAIL_WIDTH = 0.14
let RIVET = 0.050
let RIVET_HEIGHT = 0.028
// Rivet centres out from the rail's middle.
let RIVET_OUT = 0.11
let SEGMENT = 40.0
let HEAD_COLOR = [0.80, 0.80, 0.82]

let polished_definition = MaterialDefinition(MaterialBase()).fragment("assets/shaders/plastic.frag").inputs({
    diffuse_scale: f32, specular_scale: f32, ambient_strength: f32,
    shininess: f32, rim_strength: f32, normal_sign: f32
})
let shared = { polished = null }
fn polished() -> any {
    if !shared.polished {
        shared.polished = keep_shared(Material(polished_definition).inputs({
            diffuse_scale = 0.85 specular_scale = 1.0 ambient_strength = 0.35
            shininess = 48.0 rim_strength = 0.2 normal_sign = 1.0
        }))
    }
    return shared.polished
}

// One spacing's plates and rivets, across the track at local z (rails at
// x = +-gauge / 2); y is the rail tops.
fn ties(gauge: f32, z: f32, plate: vec3, rivet: vec3) -> any {
    let plate_y = -DEPTH + PLATE_THICK / 2.0
    return T {
        for side in [-1.0, 1.0] {
            let x = side * gauge / 2.0
            T.position(x, plate_y, z).scale(PLATE_WIDTH, PLATE_THICK, PLATE_LENGTH) {
                R.cube() { C.rgba(plate[0], plate[1], plate[2], 1.0) }
            }
            for out in [-1.0, 1.0] {
                // R.cylinder runs from its origin up +Y; eight sides is plenty.
                T.position(x + out * RIVET_OUT, -DEPTH + PLATE_THICK, z).scale(RIVET, RIVET_HEIGHT, RIVET) {
                    R.cylinder(0.5, 1.0, 8) { C.rgba(rivet[0], rivet[1], rivet[2], 1.0) }
                }
            }
        }
    }
}

// A rail's two sides (its head is rail_head's, in the polished batch).
fn rail(x: f32, z: f32, length: f32, color: vec3) -> any {
    let height = DEPTH - PLATE_THICK
    return T.position(x, 0.0, z) {
        for side in [-1.0, 1.0] {
            T.position(side * RAIL_WIDTH / 2.0, -height / 2.0, 0.0)
                .rotation(0.0, side * Math.pi / 2.0, 0.0).scale(length, height, 1.0) {
                R.plane() { C.rgba(color[0], color[1], color[2], 1.0) }
            }
        }
    }
}

fn rail_head(x: f32, z: f32, length: f32) -> any {
    return T.position(x, 0.0, z).rotation(-Math.pi / 2.0, 0.0, 0.0).scale(RAIL_WIDTH, length, 1.0) {
        R.plane() { C.rgba(HEAD_COLOR[0], HEAD_COLOR[1], HEAD_COLOR[2], 1.0) }
    }
}

// spacing 0: rails only.
export fn electric_track(label: str, length: f32, gauge: f32, spacing: f32, base_height: f32, plate_color: vec3, rail_color: vec3, material: any) -> any {
    let count = 0
    if spacing > 0.0 { count = Math.floor(length / spacing) + 1 }
    return T.position(0.0, base_height, 0.0) {
        name = label
        CombineMesh {
            name = label + "_rails"
            if material != null { material }
            for index in range(count) {
                ties(gauge, (index - (count - 1) / 2.0) * spacing, plate_color, RIVET_COLOR)
            }
            for side in [-1.0, 1.0] { rail(side * gauge / 2.0, 0.0, length, rail_color) }
        }
        CombineMesh {
            name = label + "_heads"
            polished()
            for side in [-1.0, 1.0] { rail_head(side * gauge / 2.0, 0.0, length) }
        }
    }
}

export fn electric_arc(label: str, radius: f32, start_angle: f32, end_angle: f32, gauge: f32, spacing: f32, base_height: f32, plate_color: vec3, rail_color: vec3, material: any) -> any {
    let sweep = end_angle - start_angle
    let count = 0
    if spacing > 0.0 { count = Math.floor(Math.abs(sweep) * radius / spacing) + 1 }
    let chord_count = Math.floor(Math.abs(sweep) * radius / 1.0) + 1
    let chord_angle = sweep / chord_count
    return T.position(0.0, base_height, 0.0) {
        name = label
        CombineMesh {
            name = label + "_rails"
            if material != null { material }
            for index in range(count) {
                // Across the track, radially: the track's local X is outward.
                T.rotation(0.0, start_angle + sweep * (index + 0.5) / count, 0.0) {
                    T.position(radius, 0.0, 0.0) { ties(gauge, 0.0, plate_color, RIVET_COLOR) }
                }
            }
            for side in [-1.0, 1.0] {
                let rail_radius = radius + side * gauge / 2.0
                let length = 2.0 * rail_radius * Math.sin(Math.abs(chord_angle) / 2.0) + 0.02
                for index in range(chord_count) {
                    T.rotation(0.0, start_angle + chord_angle * (index + 0.5), 0.0) {
                        rail(rail_radius * Math.cos(chord_angle / 2.0), 0.0, length, rail_color)
                    }
                }
            }
        }
        CombineMesh {
            name = label + "_heads"
            polished()
            for side in [-1.0, 1.0] {
                let rail_radius = radius + side * gauge / 2.0
                let length = 2.0 * rail_radius * Math.sin(Math.abs(chord_angle) / 2.0) + 0.02
                for index in range(chord_count) {
                    T.rotation(0.0, start_angle + chord_angle * (index + 0.5), 0.0) {
                        rail_head(rail_radius * Math.cos(chord_angle / 2.0), 0.0, length)
                    }
                }
            }
        }
    }
}

// Track along a path: points [[x, z], ...] in the local XZ plane (close
// enough together that each step is nearly straight, a couple of metres on
// a gentle curve). Rails are a straight piece per step, ties every
// `spacing` along the path, centred on its length; a single material batch.
export fn electric_path(label: str, points: any, gauge: f32, spacing: f32, base_height: f32, plate_color: vec3, rail_color: vec3, material: any) -> any {
    // Each step's start distance, length and heading.
    let steps = []
    let total = 0.0
    for i in range(1, len(points)) {
        let dx = points[i][0] - points[i - 1][0]
        let dz = points[i][1] - points[i - 1][1]
        let step = Math.sqrt(dx * dx + dz * dz)
        steps.push({ from = points[i - 1] start = total length = step yaw = Math.atan2(dx, dz) })
        total = total + step
    }
    let count = Math.floor(total / spacing) + 1
    let offset = (total - (count - 1) * spacing) / 2.0
    return T.position(0.0, base_height, 0.0) {
        name = label
        CombineMesh {
            name = label + "_rails"
            if material != null { material }
            for k in range(len(steps)) {
                let step = steps[k]
                // The ties whose distance falls in this step (the last step
                // keeps its end).
                let first = Math.max(0, Math.ceil((step.start - offset) / spacing))
                let end = Math.ceil((step.start + step.length - offset) / spacing)
                if k == len(steps) - 1 { end = count }
                for index in range(first, Math.min(end, count)) {
                    let along = offset + index * spacing - step.start
                    T.position(step.from[0] + Math.sin(step.yaw) * along, 0.0, step.from[1] + Math.cos(step.yaw) * along).rotation(0.0, step.yaw, 0.0) {
                        ties(gauge, 0.0, plate_color, RIVET_COLOR)
                    }
                }
            }
            for step in steps {
                let mid = step.length / 2.0
                T.position(step.from[0] + Math.sin(step.yaw) * mid, 0.0, step.from[1] + Math.cos(step.yaw) * mid).rotation(0.0, step.yaw, 0.0) {
                    for side in [-1.0, 1.0] { rail(side * gauge / 2.0, 0.0, step.length + 0.02, rail_color) }
                }
            }
        }
        CombineMesh {
            name = label + "_heads"
            polished()
            for step in steps {
                let mid = step.length / 2.0
                T.position(step.from[0] + Math.sin(step.yaw) * mid, 0.0, step.from[1] + Math.cos(step.yaw) * mid).rotation(0.0, step.yaw, 0.0) {
                    for side in [-1.0, 1.0] { rail_head(side * gauge / 2.0, 0.0, step.length + 0.02) }
                }
            }
        }
    }
}

fn levels(label: str, half_length: f32, full: any, rails: any) -> any {
    let lod = T {
        name = label + "_lod"
        LOD.radius(half_length) {
            full
            LOD.level(TRACK_LOD.rails_only) { rails }
            LOD.level(TRACK_LOD.nothing) {}
        }
    }
    return lod
}

export fn electric_track_lod(label: str, length: f32, gauge: f32, spacing: f32, base_height: f32, plate_color: vec3, rail_color: vec3, material: any) -> any {
    let count = Math.max(1, Math.ceil(length / SEGMENT))
    let piece = length / count
    let root = T { name = label + "_electric_track_lod" }
    for i in range(count) {
        let name = label + "_" + i
        let full = electric_track(name, piece, gauge, spacing, base_height, plate_color, rail_color, material)
        let rails = electric_track(name + "_rails", piece, gauge, 0.0, base_height, plate_color, rail_color, material)
        let part = T.position(0.0, 0.0, -length / 2.0 + (i + 0.5) * piece) { levels(name, piece / 2.0, full, rails) }
        root.attach(part)
    }
    return root
}

export fn electric_arc_lod(label: str, radius: f32, start_angle: f32, end_angle: f32, gauge: f32, spacing: f32, base_height: f32, plate_color: vec3, rail_color: vec3, material: any) -> any {
    let sweep = end_angle - start_angle
    let count = Math.max(1, Math.ceil(Math.abs(sweep) * radius / SEGMENT))
    let step = sweep / count
    let root = T { name = label + "_electric_arc_lod" }
    for i in range(count) {
        let a0 = start_angle + i * step
        let a1 = a0 + step
        let mid_angle = (a0 + a1) / 2.0
        let mid = [radius * Math.cos(mid_angle), -radius * Math.sin(mid_angle)]
        let name = label + "_" + i
        let full = electric_arc(name, radius, a0, a1, gauge, spacing, base_height, plate_color, rail_color, material)
        let rails = electric_arc(name + "_rails", radius, a0, a1, gauge, 0.0, base_height, plate_color, rail_color, material)
        // Levels are built round the arc's centre; shift them so the piece's
        // middle is the LOD's origin.
        let shifted_full = T.position(-mid[0], 0.0, -mid[1]) { full }
        let shifted_rails = T.position(-mid[0], 0.0, -mid[1]) { rails }
        let part = T.position(mid[0], 0.0, mid[1]) { levels(name, Math.abs(step) * radius / 2.0, shifted_full, shifted_rails) }
        root.attach(part)
    }
    return root
}
