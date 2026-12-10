import { anime_surface_definition } from "./materials/anime_surface.mms"
import { ground_surface } from "./materials/ground_surfaces.mms"
import { gaussian_glow_material } from "./materials/glow_splat.mms"
import { railroad_track_lod } from "./trains/railroad_lod.mms"
import { subway_loop_train } from "./trains/subway_loop_train.mms"
import { subway_loop_layout } from "./towns/subway_loop_layout.mms"
import { truss_geometry, truss_span } from "./truss.mms"
import { radio_tower_beacon } from "./radio_tower_skyline.mms"

// Radio Tower's elevated train line: the Subway Station's track (its gravel
// bed, rails, sleepers and materials) and its two-car train, on a straight
// trestle in the open. The bed rests on a chain of truss girders, each
// GIRDER metres long. Every SUPPORT metres a vertical truss stands beside
// the line, on alternate sides, with a short truss arm out to the girders;
// each carries a red beacon near its top, flashing one after another.
//
// The rails switch their own detail (railroad_lod: rails only from 40 m, a
// strip from 120 m), the cars theirs (subway_car: boxes from 30 m, nothing
// from 100 m); the steel and the bed are drawn whole, one batch each. The
// bed is solid; the trusses aren't.
//
// options: at ([x, y, z]: the west end, at the bottom of the bed; the line
// runs east along +X by default), length (m, 200), socket and host (the
// train's, for two players). yaw can turn the line, and run_train = false
// builds only the trestle. A station supplies a stop and an inside interval
// [start, end] along the line. Its station_track can be hidden independently.
// clear ([start, end] along the line) leaves out the support towers there
// (beside an outdoor platform).
// Returns { root, train, station_track }. Attach and tick train.root if present.
let SUPPORT = 50.0
let GIRDER = 25.0
let GIRDER_HALF = 0.65
let BED_WIDTH = 3.2
// Vertical trusses: their axis this far from the track's, from TOWER_BELOW
// under the bed to TOWER_ABOVE over it.
let TOWER_OFFSET = 5.0
let TOWER_BELOW = 12.0
let TOWER_ABOVE = 10.0
let STEEL = [0.26, 0.30, 0.40]

// truss_geometry along local X, stretched to exactly `length`.
fn truss_run(length) {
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
            CombineMesh {
                name = name + "_steel"
                metal
                C.rgba(STEEL[0], STEEL[1], STEEL[2], 1.0)
                // The girders, end to end under the bed (truss X turned onto +Z).
                for part in outside {
                    let girders = Math.max(1, Math.round((part[1] - part[0]) / GIRDER))
                    let girder_length = (part[1] - part[0]) / girders
                    for i in range(girders) {
                        T.position(0.0, girder_y, part[0] + (i + 0.5) * girder_length).rotation(0.0, Math.pi / 2.0, 0.0) {
                            truss_run(girder_length)
                        }
                    }
                }
                for tower in towers {
                    let x = tower.side * TOWER_OFFSET
                    // Upright: truss X turned onto +Y.
                    T.position(x, (TOWER_ABOVE - TOWER_BELOW) / 2.0, tower.s).rotation(0.0, 0.0, Math.pi / 2.0) {
                        truss_run(TOWER_ABOVE + TOWER_BELOW)
                    }
                    // The arm across, from the upright's face to the girder's.
                    T.position(tower.side * TOWER_OFFSET / 2.0, girder_y, tower.s) {
                        truss_run(TOWER_OFFSET - 2.0 * GIRDER_HALF)
                    }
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
    return { root = root train = train station_track = station_track }
}
