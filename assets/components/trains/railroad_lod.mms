// Railroad with levels of detail (LOD): track cut into segments of about
// SEGMENT metres, each drawn
//   - in full (sleepers and rails) near the viewer,
//   - as rails only from TRACK_LOD.rails_only metres,
//   - as a flat grey strip the sleepers' width from TRACK_LOD.strip,
//   - not at all from TRACK_LOD.nothing.
// Distances are measured to a sphere round each segment's middle, as long as
// the segment, so a long run simplifies piece by piece away from you. The
// ballast under the track is the caller's and isn't switched.
//
// Same arguments and frames as railroad_track and railroad_arc
// (railroad_track.mms); each returns its root T.
import { railroad_track, railroad_arc, RAIL_HEIGHT, SLEEPER_WIDTH_PAST_GAUGE } from "./railroad_track.mms"

let SEGMENT = 40.0
export let TRACK_LOD = { rails_only = 40.0 strip = 120.0 nothing = 300.0 }
let STRIP_COLOR = [0.36, 0.36, 0.38]
let STRIP_THICK = 0.02
// Strip chords on arcs are at most this long.
let STRIP_CHORD = 4.0

export fn railroad_segment_count(length) {
    return Math.max(1, Math.ceil(length / SEGMENT))
}

fn strip_y(base_height) { return base_height - RAIL_HEIGHT - STRIP_THICK / 2.0 }

// One segment's levels round its middle; full, rails and strip are already
// placed relative to that middle.
fn segment(label, half_length, full, rails, strip) {
    let lod = T {
        name = label + "_lod"
        LOD.radius(half_length) {
            full
            LOD.level(TRACK_LOD.rails_only) { rails }
            LOD.level(TRACK_LOD.strip) { strip }
            LOD.level(TRACK_LOD.nothing) {}
        }
    }
    return lod
}

// A straight run along local +Z centred on the origin.
export fn railroad_track_lod(label, length, gauge, sleeper_spacing, base_height, sleeper_color, rail_color, material) {
    let count = railroad_segment_count(length)
    let piece = length / count
    let root = T { name = label + "_track_lod" }
    for i in range(count) {
        let z = -length / 2.0 + (i + 0.5) * piece
        let name = label + "_" + i
        let full = railroad_track(name, piece, gauge, sleeper_spacing, base_height, sleeper_color, rail_color, material)
        let rails = railroad_track(name + "_rails", piece, gauge, 0.0, base_height, sleeper_color, rail_color, material)
        let strip = T.position(0.0, strip_y(base_height), 0.0).scale(gauge + SLEEPER_WIDTH_PAST_GAUGE, STRIP_THICK, piece) {
            name = name + "_strip"
            R.cube() {
                if material != null { material }
                C.rgba(STRIP_COLOR[0], STRIP_COLOR[1], STRIP_COLOR[2], 1.0)
            }
        }
        let part = T.position(0.0, 0.0, z) { segment(name, piece / 2.0, full, rails, strip) }
        root.attach(part)
    }
    return root
}

// An arc round the local origin (angle 0 at +X, positive toward -Z).
export fn railroad_arc_lod(label, radius, start_angle, end_angle, gauge, sleeper_spacing, base_height, sleeper_color, rail_color, material) {
    let sweep = end_angle - start_angle
    let arc_length = Math.abs(sweep) * radius
    let count = Math.ceil(arc_length / SEGMENT)
    if count < 1 { count = 1 }
    let step = sweep / count
    let root = T { name = label + "_arc_lod" }
    for i in range(count) {
        let a0 = start_angle + i * step
        let a1 = a0 + step
        let mid_angle = (a0 + a1) / 2.0
        let mid = [radius * Math.cos(mid_angle), -radius * Math.sin(mid_angle)]
        let name = label + "_" + i
        let full = railroad_arc(name, radius, a0, a1, gauge, sleeper_spacing, base_height, sleeper_color, rail_color, material)
        let rails = railroad_arc(name + "_rails", radius, a0, a1, gauge, 0.0, base_height, sleeper_color, rail_color, material)
        let chords = Math.ceil(Math.abs(step) * radius / STRIP_CHORD)
        if chords < 1 { chords = 1 }
        let chord_angle = step / chords
        let chord = 2.0 * radius * Math.sin(Math.abs(chord_angle) / 2.0) + 0.02
        let strip = T.position(0.0, strip_y(base_height), 0.0) {
            name = name + "_strip"
            CombineMesh {
                if material != null { material }
                for k in range(chords) {
                    T.rotation(0.0, a0 + chord_angle * (k + 0.5), 0.0) {
                        T.position(radius * Math.cos(chord_angle / 2.0), 0.0, 0.0).scale(gauge + SLEEPER_WIDTH_PAST_GAUGE, STRIP_THICK, chord) {
                            R.cube() { C.rgba(STRIP_COLOR[0], STRIP_COLOR[1], STRIP_COLOR[2], 1.0) }
                        }
                    }
                }
            }
        }
        // Levels are built round the arc's centre; shift them so the
        // segment's middle is the LOD's origin.
        let full_at = T.position(-mid[0], 0.0, -mid[1]) { full }
        let rails_at = T.position(-mid[0], 0.0, -mid[1]) { rails }
        let strip_at = T.position(-mid[0], 0.0, -mid[1]) { strip }
        let part = T.position(mid[0], 0.0, mid[1]) { segment(name, arc_length / count / 2.0, full_at, rails_at, strip_at) }
        root.attach(part)
    }
    return root
}
