// A cable laid along a path: straight tubes (R.cylinder) between the
// points, each corner rounded by a quarter of a torus (R.partial_torus).
// Corners must be right angles (paths along the axes, or any two
// perpendicular legs); `bend` must be at most half of each leg beside a
// corner.
//
// cable_parts(points, radius, bend) returns the pieces as data, so a caller
// can put several cables in one CombineMesh:
//
//     CombineMesh {
//         material
//         for part in cable_parts(points, 0.004, 0.02) { cable_piece(part, color) }
//     }
let SIDES = 6
let BEND_SEGMENTS = 5

fn sub(a, b) { return [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn add_scaled(a, d, s) { return [a[0] + d[0] * s, a[1] + d[1] * s, a[2] + d[2] * s] }
fn cross(a, b) { return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn length_of(d) { return Math.sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]) }

// The shortest turn from +Y to unit u (a cylinder's axis).
fn turn_from_up(u) {
    if u[1] < -0.9999 { return [1.0, 0.0, 0.0, 0.0] }
    let w = 1.0 + u[1]
    let n = Math.sqrt(u[2] * u[2] + u[0] * u[0] + w * w)
    return [u[2] / n, 0.0, -u[0] / n, w / n]
}

// The rotation whose columns are x, y, z (orthonormal, right-handed), as a
// quaternion [x, y, z, w].
fn basis_quat(x, y, z) {
    let trace = x[0] + y[1] + z[2]
    if trace > 0.0 {
        let s = 0.5 / Math.sqrt(trace + 1.0)
        return [(y[2] - z[1]) * s, (z[0] - x[2]) * s, (x[1] - y[0]) * s, 0.25 / s]
    }
    if x[0] > y[1] && x[0] > z[2] {
        let s = 2.0 * Math.sqrt(1.0 + x[0] - y[1] - z[2])
        return [0.25 * s, (y[0] + x[1]) / s, (z[0] + x[2]) / s, (y[2] - z[1]) / s]
    }
    if y[1] > z[2] {
        let s = 2.0 * Math.sqrt(1.0 + y[1] - x[0] - z[2])
        return [(y[0] + x[1]) / s, 0.25 * s, (z[1] + y[2]) / s, (z[0] - x[2]) / s]
    }
    let s = 2.0 * Math.sqrt(1.0 + z[2] - x[0] - y[1])
    return [(z[0] + x[2]) / s, (z[1] + y[2]) / s, 0.25 * s, (x[1] - y[0]) / s]
}

export fn cable_parts(points, radius, bend) {
    let parts = []
    let count = len(points)
    for i in range(count - 1) {
        let d = sub(points[i + 1], points[i])
        let length = length_of(d)
        let u = [d[0] / length, d[1] / length, d[2] / length]
        let start = 0.0
        let end = length
        if i > 0 { start = bend }
        if i < count - 2 { end = length - bend }
        if end - start > 0.0001 {
            parts.push({ kind = "tube" position = add_scaled(points[i], u, start) quat = turn_from_up(u) length = end - start radius = radius })
        }
        // The corner at the segment's end: from P1 (bend before it) to P2
        // (bend after it) round the centre C = corner - a bend + b bend. In
        // the torus's own frame the arc runs from +X (toward P2) to +Z
        // (toward P1), so X = a, Z = -b, Y = a x b.
        if i < count - 2 {
            let e = sub(points[i + 2], points[i + 1])
            let el = length_of(e)
            let b = [e[0] / el, e[1] / el, e[2] / el]
            let center = add_scaled(add_scaled(points[i + 1], u, -bend), b, bend)
            let quat = basis_quat(u, cross(u, b), [-b[0], -b[1], -b[2]])
            parts.push({ kind = "bend" position = center quat = quat length = bend radius = radius })
        }
    }
    return parts
}

// One piece from cable_parts, in color.
export fn cable_piece(part, color) {
    let p = part.position
    let q = part.quat
    if part.kind == "bend" {
        return T.position(p[0], p[1], p[2]).rotation_quat(q[0], q[1], q[2], q[3]) {
            R.partial_torus(part.length, part.radius, 0.0, Math.pi / 2.0, BEND_SEGMENTS, SIDES) { C.rgba(color[0], color[1], color[2], 1.0) }
        }
    }
    return T.position(p[0], p[1], p[2]).rotation_quat(q[0], q[1], q[2], q[3]) {
        R.cylinder(part.radius, part.length, SIDES) { C.rgba(color[0], color[1], color[2], 1.0) }
    }
}
