import { anime_surface_definition } from "./materials/anime_surface.mms"
import { ground_surface } from "./materials/ground_surfaces.mms"
import { gaussian_glow_material } from "./materials/glow_splat.mms"
import { ui_unlit_material } from "./materials/ui_unlit.mms"
import { railroad_track_lod, railroad_segment_count, TRACK_LOD } from "./trains/railroad_lod.mms"
import { subway_loop_train } from "./trains/subway_loop_train.mms"
import { subway_loop_layout } from "./towns/subway_loop_layout.mms"
import { truss_geometry, truss_box, truss_span, TRUSS_BOX_COLOR } from "./truss.mms"
import { radio_tower_beacon } from "./radio_tower_skyline.mms"
import { chevron_strip } from "./chevron_strip.mms"

// Radio Tower's elevated train line: the Subway Station's track (its gravel
// bed, rails, sleepers and materials) and its two-car train, on a straight
// trestle in the open. The bed rests on a chain of truss girders, each
// GIRDER metres long. Every SUPPORT metres a vertical truss stands beside
// the line, on alternate sides, with a short truss arm out to the girders;
// each carries a red beacon near its top, flashing one after another.
//
// The rails switch their own detail (railroad_lod: rails only from 40 m, a
// strip from 120 m), the cars theirs (subway_car: boxes from 30 m, nothing
// from 100 m). The steel switches too, in shorter pieces (each girder
// STEEL_PIECE m, each tower): whole trusses near, a light grey solid box
// each from STEEL_LOD.box (from afar a truss reads as mostly solid); the
// girders are gone from STEEL_LOD.nothing, the towers (with their beacons)
// stay boxes. The bed is drawn whole, one
// batch. The bed is solid; the trusses aren't.
//
// options: at ([x, y, z]: the west end, at the bottom of the bed; the line
// runs east along +X by default), length (m, 200), socket and host (the
// train's, for two players). yaw can turn the line, and run_train = false
// builds only the trestle. A station supplies a stop and an inside interval
// [start, end] along the line. Its station_track can be hidden independently.
// clear ([start, end] along the line) leaves out the support towers there
// (beside an outdoor platform).
// recharge = true makes the open line a leg-rocket recharge zone. Chevrons
// along both edges switch to white strips when the sleepers disappear.
// in_recharge(point) is true over the track (RECHARGE_HALF_WIDTH either side
// of it, from the bed to RECHARGE_HEIGHT above).
// Returns { root, train, station_track, in_recharge(point) }. Attach and tick
// train.root if present.
let SUPPORT = 50.0
let GIRDER = 25.0
// Girders are drawn in pieces this long, each switching its own detail.
let STEEL_PIECE = 12.5
let STEEL_LOD = { box = 48.0 nothing = 240.0 }
let GIRDER_HALF = 0.65
let BED_WIDTH = 3.2
// Vertical trusses: their axis this far from the track's, from TOWER_BELOW
// under the bed to TOWER_ABOVE over it.
let TOWER_OFFSET = 5.0
let TOWER_BELOW = 12.0
let TOWER_ABOVE = 10.0
let STEEL = [0.26, 0.30, 0.40]
let RECHARGE_HALF_WIDTH = 4.0
let RECHARGE_HEIGHT = 14.0
let RECHARGE_COLOR = [0.12, 0.92, 0.86, 1.0]
// Each strip's width, inset from the bed's edge, and chevron spacing (m).
let RECHARGE_STRIP = 0.30
let RECHARGE_PITCH = 1.6

// truss_geometry along local X, stretched to exactly `length`; boxed, one
// solid box the truss's size (truss_box).
fn truss_run(length, boxed) {
    if boxed { return truss_box(length) }
    let bays = Math.max(1, Math.round(length / truss_span(1)))
    return T.scale(length / truss_span(bays), 1.0, 1.0) { truss_geometry(bays) }
}

export fn radio_tower_line(options) {
    let at = options.at
    let name = options["name"]
    if name == null { name = "radio_tower_line" }
    let yaw = options["yaw"]
    if yaw == null { yaw = Math.pi / 2.0 }
    let length = options["length"]
    if length == null { length = 200.0 }
    let inside = options["inside"]
    let outside = [[0.0, length]]
    if inside { outside = [[0.0, inside[0]], [inside[1], length]] }
    let layout = subway_loop_layout()
    let gravel = ground_surface("gravel", "middle")
    let metal = Material(anime_surface_definition("middle")).inputs({
        shade_color = [0.30, 0.32, 0.38] shade_strength = 0.6 shade_threshold = 0.1 lit_threshold = 1.4
        rim_color = [0.9, 0.92, 1.0] rim_strength = 0.2 rim_power = 3.0
    })
    let glow = gaussian_glow_material(3.2)
    // One piece of steel round its middle (radius: half its length), as a
    // batch per level: build(boxed) makes the trusses or their boxes.
    fn steel_batch(bars, color) {
        return CombineMesh {
            metal
            C.rgba(color[0], color[1], color[2], 1.0)
            bars
        }
    }
    // landmark: kept as its box at any distance (a support tower carries a
    // beacon, which would otherwise float).
    fn steel_lod(radius, build, landmark) {
        if landmark {
            return LOD.radius(radius) {
                steel_batch(build(false), STEEL)
                LOD.level(STEEL_LOD.box) { steel_batch(build(true), TRUSS_BOX_COLOR) }
            }
        }
        return LOD.radius(radius) {
            steel_batch(build(false), STEEL)
            LOD.level(STEEL_LOD.box) { steel_batch(build(true), TRUSS_BOX_COLOR) }
            LOD.level(STEEL_LOD.nothing) {}
        }
    }
    let girder_y = -GIRDER_HALF
    let supports = Math.max(1, Math.floor(length / SUPPORT))
    let towers = []
    for k in range(supports) {
        let s = (k + 0.5) * SUPPORT
        if inside && s >= inside[0] && s <= inside[1] { continue }
        let clear = options["clear"]
        if clear && s >= clear[0] && s <= clear[1] { continue }
        // Alternate sides, starting on the north (-Z).
        let side = 1.0
        if k % 2 == 1 { side = -1.0 }
        // Beacons flash in turn along the line (beats 0 to 6, see
        // radio_tower_beacon).
        let phase = k * 1.5
        phase = phase - 6.0 * Math.floor(phase / 6.0)
        towers.push({ index = k s = s side = side phase = phase })
    }
    fn bed(part) {
        return T.position(0.0, layout.ballast_top / 2.0, (part[0] + part[1]) / 2.0)
            .scale(BED_WIDTH, layout.ballast_top, part[1] - part[0]) {
            R.cube() { C.rgba(0.78, 0.77, 0.75, 1.0) }
        }
    }
    fn rails(part, label) {
        return T.position(0.0, 0.0, (part[0] + part[1]) / 2.0) {
            railroad_track_lod(label, part[1] - part[0], layout.gauge, 0.7, layout.rail_y,
                [0.27, 0.25, 0.23], [0.55, 0.57, 0.60], metal)
        }
    }
    fn recharge_strips(part, label) {
        let length = part[1] - part[0]
        let count = railroad_segment_count(length)
        let piece = length / count
        let chevrons = Math.max(1, Math.round(piece / RECHARGE_PITCH))
        let edge = BED_WIDTH / 2.0 - RECHARGE_STRIP / 2.0 - 0.04
        return T {
            for i in range(count) {
                let z = part[0] + (i + 0.5) * piece
                T.position(0.0, 0.0, z) {
                    name = label + "_" + i
                    Selectable.off()
                    LOD.radius(piece / 2.0) {
                        T {
                            name = label + "_" + i + "_near"
                            for side in [-1.0, 1.0] {
                                T.position(side * edge, layout.ballast_top + 0.012, 0.0)
                                    .rotation(-Math.pi / 2.0, 0.0, 0.0) {
                                    chevron_strip({ length = piece width = RECHARGE_STRIP count = chevrons
                                        depth = 0.45 fill = 0.45 color = RECHARGE_COLOR combine = true })
                                }
                            }
                        }
                        LOD.level(TRACK_LOD.rails_only) {
                            T {
                                name = label + "_" + i + "_white"
                                for side in [-1.0, 1.0] {
                                    T.position(side * edge, layout.ballast_top + 0.012, 0.0)
                                        .rotation(-Math.pi / 2.0, 0.0, 0.0).scale(RECHARGE_STRIP, piece, 1.0) {
                                        R.plane() { ui_unlit_material() C.rgba(1.0, 1.0, 1.0, 1.0) }
                                    }
                                }
                            }
                        }
                        LOD.level(TRACK_LOD.nothing) {}
                    }
                }
            }
        }
    }
    let station_track = null
    if inside {
        station_track = T {
            name = name + "_inside"
            Raycastable.disabled()
            CombineMesh {
                gravel.material
                Texture.with_uri(gravel.uri)
                TextureFiltering.linear()
                bed(inside)
            }
            rails(inside, name + "_inside_track")
        }
    }

    // Built in the line's frame: +Z along the track from the west end, +X
    // across it (north in the world, turned by the root's yaw).
    let root = T.position(at[0], at[1], at[2]).rotation(0.0, yaw, 0.0) {
        name = name
        glow
        if station_track { station_track }
        T.position(0.0, layout.ballast_top / 2.0, length / 2.0).scale(BED_WIDTH, layout.ballast_top, length) {
            name = name + "_bed_solid"
            Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
        }
        T {
            name = name + "_drawn"
            Raycastable.disabled()
            CombineMesh {
                name = name + "_bed"
                gravel.material
                Texture.with_uri(gravel.uri)
                TextureFiltering.linear()
                for part in outside { bed(part) }
            }
            for i in range(len(outside)) { rails(outside[i], name + "_track_" + i) }
            // The girders, end to end under the bed (truss X turned onto +Z).
            for part in outside {
                let pieces = Math.max(1, Math.round((part[1] - part[0]) / STEEL_PIECE))
                let piece_length = (part[1] - part[0]) / pieces
                for i in range(pieces) {
                    T.position(0.0, girder_y, part[0] + (i + 0.5) * piece_length) {
                        steel_lod(piece_length / 2.0, fn(boxed) {
                            return T.rotation(0.0, Math.pi / 2.0, 0.0) { truss_run(piece_length, boxed) }
                        }, false)
                    }
                }
            }
            for tower in towers {
                let x = tower.side * TOWER_OFFSET
                // Round the upright's middle: the upright (truss X turned
                // onto +Y), and the arm across from its face to the girder's.
                let middle = (TOWER_ABOVE - TOWER_BELOW) / 2.0
                T.position(x, middle, tower.s) {
                    steel_lod((TOWER_ABOVE + TOWER_BELOW) / 2.0, fn(boxed) {
                        return T {
                            T.rotation(0.0, 0.0, Math.pi / 2.0) { truss_run(TOWER_ABOVE + TOWER_BELOW, boxed) }
                            T.position(-tower.side * TOWER_OFFSET / 2.0, girder_y - middle, 0.0) {
                                truss_run(TOWER_OFFSET - 2.0 * GIRDER_HALF, boxed)
                            }
                        }
                    }, true)
                }
            }
            if options["recharge"] == true {
                for i in range(len(outside)) {
                    recharge_strips(outside[i], name + "_recharge_" + i)
                }
            }
            let beacon_prefix = "line_"
            if name != "radio_tower_line" { beacon_prefix = name + "_" }
            for tower in towers {
                // On the upright's face toward the track.
                radio_tower_beacon(beacon_prefix + tower.index, [tower.side * (TOWER_OFFSET - 0.85), TOWER_ABOVE - 1.7, tower.s], glow,
                    tower.phase)
            }
        }
    }

    // The train runs in world space along the line.
    let train = null
    if options["run_train"] != false {
        let dx = Math.sin(yaw)
        let dz = Math.cos(yaw)
        train = subway_loop_train({
            name = "radio_tower_train" layout = layout socket = options["socket"] host = options["host"]
            line = {
                length = length station = options["station"] rail_y = at[1] + layout.rail_y
                point = fn(s) {
                    let d = Math.clamp(s, 0.0, length)
                    return [at[0] + dx * d, at[2] + dz * d, yaw]
                }
            }
        })
    }
    // The point in the line's frame (+Z along the track, +X across).
    let cos_yaw = Math.cos(yaw)
    let sin_yaw = Math.sin(yaw)
    fn in_recharge(point) {
        if options["recharge"] != true { return false }
        let dx = point[0] - at[0]
        let dz = point[2] - at[2]
        let across = dx * cos_yaw - dz * sin_yaw
        if Math.abs(across) > RECHARGE_HALF_WIDTH { return false }
        let up = point[1] - at[1]
        if up < -1.0 || up > RECHARGE_HEIGHT { return false }
        let along = dx * sin_yaw + dz * cos_yaw
        for part in outside {
            if along >= part[0] && along <= part[1] { return true }
        }
        return false
    }
    return { root = root train = train station_track = station_track in_recharge = in_recharge }
}
