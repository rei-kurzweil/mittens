import { ship_box } from "./ship_parts.mms"
import { faucet } from "./faucet.mms"

// A vanity counter with undermount basins: the countertop has real oval
// holes and each basin's inside starts exactly at its hole's edge, so
// nothing overlaps, pokes through or draws twice. Around each basin the
// top is four concave quarter polygons whose arc points are the basin
// rim's own vertices (same angles, same radii). Below the top: a front
// fascia, a cabinet front and a toe kick. A chrome faucet behind each basin.
//
// The origin is on the floor at the counter's middle; it runs along X, its
// back (the wall) at -Z, its front at +Z.
// options: length (2.6), depth (0.6), height (0.85), basins (2),
// radius ([0.24, 0.18], the hole's half widths in X and Z), basin_depth
// (0.15), color (the top's [r, g, b]), name.
// Collision is the caller's (a box over the whole counter does).
// Returns its root T with faucets (faucet.mms roots, one per basin) on it:
// connect, disconnect and set_active each for networking and polling.
let SEGMENTS = 32
let PORCELAIN = [0.88, 0.90, 0.83]
let CABINET = [0.30, 0.33, 0.36]

// The basin's inside, from the hole's edge (radius rx, at height 0) down a
// small rounded lip and a quarter ellipse to the bottom: [radius, height].
fn basin_profile(rx, depth) {
    let lip = 0.015
    let points = []
    for step in range(4) {
        let t = step * Math.pi / 6.0
        points.push([rx - lip * Math.sin(t), -lip + lip * Math.cos(t)])
    }
    let steps = 8
    for step in range(steps) {
        let u = (step + 1) * Math.pi / 2.0 / steps
        points.push([(rx - lip) * Math.cos(u), -lip - (depth - lip) * Math.sin(u)])
    }
    return points
}

// One quarter of the top round a hole at the origin: quadrant k (0: +X +Z,
// 1: -X +Z, 2: -X -Z, 3: +X -Z) out to the cell's edges ex, ez (distances
// on that quadrant's side). Points are the polygon's [x, -z], for a
// polygon turned flat (rotation -pi/2 about X takes its y to -z).
fn quarter_top(k, rx, rz, ex, ez) {
    let axis = [[ex, 0.0], [0.0, ez], [-ex, 0.0], [0.0, -ez]]
    let corner = [[ex, ez], [-ex, ez], [-ex, -ez], [ex, -ez]]
    let start = axis[k]
    let finish = axis[(k + 1) % 4]
    let points = [[start[0], -start[1]], [corner[k][0], -corner[k][1]], [finish[0], -finish[1]]]
    let quarter = SEGMENTS / 4
    for step in range(quarter + 1) {
        let j = (k + 1) * quarter - step
        let a = j * 2.0 * Math.pi / SEGMENTS
        points.push([rx * Math.cos(a), -rz * Math.sin(a)])
    }
    return points
}

export fn sink_counter(options) {
    let length = 2.6
    let depth = 0.6
    let height = 0.85
    let count = 2
    let radius = [0.24, 0.18]
    let basin_depth = 0.15
    let color = [0.80, 0.80, 0.78]
    let name = "sink_counter"
    if options["length"] != null { length = options.length }
    if options["depth"] != null { depth = options.depth }
    if options["height"] != null { height = options.height }
    if options["basins"] != null { count = options.basins }
    if options["radius"] != null { radius = options.radius }
    if options["basin_depth"] != null { basin_depth = options.basin_depth }
    if options["color"] != null { color = options.color }
    if options["name"] != null { name = options.name }
    let rx = radius[0]
    let rz = radius[1]
    let slab = 0.04
    // Basins sit a little forward of the middle; faucets between them and the wall.
    let basin_z = 0.03
    let faucet_z = -depth / 2.0 + 0.07
    let profile = basin_profile(rx, basin_depth)
    let cell = length / count
    let top = T { name = name + "_top" }
    let faucets = T { name = name + "_faucets" }
    let taps = []
    for i in range(count) {
        let x = -length / 2.0 + cell * (i + 0.5)
        // Each cell's edges from its hole's middle, by quadrant.
        let ex = cell / 2.0
        let ez_front = depth / 2.0 - basin_z
        let ez_back = depth / 2.0 + basin_z
        let spot = T.position(x, height, basin_z) {
            for k in range(4) {
                let ez = ez_front
                if k >= 2 { ez = ez_back }
                let key = "sink_counter_top_" + rx + "_" + rz + "_" + ex + "_" + ez + "_" + k + "_" + SEGMENTS
                T.rotation(-Math.pi / 2.0, 0.0, 0.0) {
                    R.polygon(key, quarter_top(k, rx, rz, ex, ez)) { C.rgba(color[0], color[1], color[2], 1.0) }
                }
            }
            T.scale(1.0, 1.0, rz / rx) {
                R.lathe(profile, SEGMENTS) { C.rgba(PORCELAIN[0], PORCELAIN[1], PORCELAIN[2], 1.0) }
                T.position(0.0, -basin_depth + 0.003, 0.0).rotation(-Math.pi / 2.0, 0.0, 0.0).scale(0.06, 0.06, 1.0) {
                    R.circle_2d() { C.rgba(0.18, 0.20, 0.21, 1.0) }
                }
            }
        }
        top.attach(spot)
        let tap = faucet({ name = name + "_faucet_" + i reach = basin_z - faucet_z - 0.02 water_to = -basin_depth + 0.004 })
        taps.push(tap)
        let tap_spot = T.position(x, height, faucet_z) { tap }
        faucets.attach(tap_spot)
    }
    let root = T {
        name = name
        CombineMesh {
            name = name + "_surfaces"
            Material(MaterialDefinition.anime())
            top
            // The slab's front and end edges (their tops a millimetre under
            // the top's, so the two never fight), then the cabinet below.
            ship_box([0.0, height - slab / 2.0 - 0.0005, depth / 2.0 - 0.01], [length, slab - 0.001, 0.02], color)
            for side in [-1.0, 1.0] {
                ship_box([side * (length / 2.0 - 0.01), height - slab / 2.0 - 0.0005, 0.0], [0.02, slab - 0.001, depth], color)
                ship_box([side * (length / 2.0 - 0.01), (height - slab) / 2.0, -0.02], [0.02, height - slab, depth - 0.04], CABINET)
            }
            ship_box([0.0, (height - slab + 0.09) / 2.0, depth / 2.0 - 0.04], [length - 0.04, height - slab - 0.09, 0.02], CABINET)
            ship_box([0.0, 0.045, depth / 2.0 - 0.09], [length - 0.04, 0.09, 0.02], [0.12, 0.13, 0.14])
        }
        faucets
    }
    root.faucets = taps
    return root
}
