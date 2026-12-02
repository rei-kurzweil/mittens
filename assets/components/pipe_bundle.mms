import { anime_surface } from "./materials/anime_surface.mms"

// A bundle of pipes side by side (4 by default) following a path of points:
// straight runs as cylinders, each corner as a bend (a partial torus), the
// pipes of a horizontal turn bending round one centre (inner ones tighter),
// those of a vertical turn bending side by side.
//
// points: [x, y, z] corners, each run along a world axis (X, Y or Z) and
// turning 90 degrees at every corner; runs at least two bend radii long.
// The pipes lie side by side across a horizontal run (on the level); a
// vertical run keeps the run before it's sideways direction, so a path must
// leave a vertical run in the heading it entered with (or its reverse) for
// the pipes to stay side by side.
// options (all optional): name, count (4), spacing (0.12 m centre to
// centre), radius (0.04 m), bend (0.35 m, the middle pipe's bend radius),
// color ([r, g, b], white), material.
// Returns its root.
let UP = [0.0, 1.0, 0.0]

fn sub(a, b) { return [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn add(a, b) { return [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
fn scale(a, s) { return [a[0] * s, a[1] * s, a[2] * s] }
fn dot(a, b) { return a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross(a, b) { return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn length(a) { return Math.sqrt(dot(a, a)) }
fn unit(a) { return scale(a, 1.0 / length(a)) }

// The rotation whose columns are the axes x, y, z (orthonormal, right
// handed), as [x, y, z, w].
fn basis_quat(x, y, z) {
    let trace = x[0] + y[1] + z[2]
    if trace > 0.0 {
        let s = Math.sqrt(trace + 1.0) * 2.0
        return [(y[2] - z[1]) / s, (z[0] - x[2]) / s, (x[1] - y[0]) / s, 0.25 * s]
    }
    if x[0] > y[1] && x[0] > z[2] {
        let s = Math.sqrt(1.0 + x[0] - y[1] - z[2]) * 2.0
        return [0.25 * s, (y[0] + x[1]) / s, (z[0] + x[2]) / s, (y[2] - z[1]) / s]
    }
    if y[1] > z[2] {
        let s = Math.sqrt(1.0 + y[1] - x[0] - z[2]) * 2.0
        return [(y[0] + x[1]) / s, 0.25 * s, (z[1] + y[2]) / s, (z[0] - x[2]) / s]
    }
    let s = Math.sqrt(1.0 + z[2] - x[0] - y[1]) * 2.0
    return [(z[0] + x[2]) / s, (z[1] + y[2]) / s, 0.25 * s, (x[1] - y[0]) / s]
}

export fn pipe_bundle(points, options) {
    let name = "pipe_bundle"
    let count = 4
    let spacing = 0.12
    let radius = 0.04
    let bend = 0.35
    let color = [0.93, 0.94, 0.95]
    let material = null
    if options {
        if options["name"] != null { name = options.name }
        if options["count"] != null { count = options.count }
        if options["spacing"] != null { spacing = options.spacing }
        if options["radius"] != null { radius = options.radius }
        if options["bend"] != null { bend = options.bend }
        if options["color"] != null { color = options.color }
        if options["material"] != null { material = options.material }
    }
    if !material { material = anime_surface() }
    let runs = len(points) - 1
    // Each run's direction and sideways direction (level, across the run).
    let directions = []
    let sides = []
    for i in range(runs) {
        let d = unit(sub(points[i + 1], points[i]))
        directions.push(d)
        sides.push(null)
    }
    for i in range(runs) {
        let d = directions[i]
        if Math.abs(d[1]) < 0.5 { sides[i] = unit(cross(UP, d)) }
    }
    // Vertical runs keep the sideways direction of the run before (or after).
    for i in range(runs) {
        if sides[i] == null && i > 0 { sides[i] = sides[i - 1] }
    }
    for k in range(runs) {
        let i = runs - 1 - k
        if sides[i] == null && i + 1 < runs { sides[i] = sides[i + 1] }
    }

    let pieces = []
    for p in range(count) {
        let offset = (p - (count - 1) / 2.0) * spacing
        // Where this pipe's straight runs start and end: the path's ends,
        // and each bend's two tangent points.
        let starts = [add(points[0], scale(sides[0], offset))]
        let ends = []
        for c in range(runs - 1) {
            let d1 = directions[c]
            let d2 = directions[c + 1]
            let l1 = sides[c]
            let corner = points[c + 1]
            // The middle pipe's bend centre, and this pipe's: concentric on
            // a level turn, side by side on a vertical one.
            let centre = add(sub(corner, scale(d1, bend)), scale(d2, bend))
            let across = dot(l1, d2)
            let r = bend - offset * across
            let pipe_centre = add(centre, scale(sub(l1, scale(d2, across)), offset))
            let t1 = sub(pipe_centre, scale(d2, r))
            let t2 = add(pipe_centre, scale(d1, r))
            ends.push(t1)
            starts.push(t2)
            // The bend: a quarter torus about pipe_centre, its local X toward
            // t1 and Z toward t2 (the arc runs from X to Z).
            let x_axis = scale(d2, -1.0)
            let z_axis = d1
            let y_axis = cross(z_axis, x_axis)
            let q = basis_quat(x_axis, y_axis, z_axis)
            let arc = T.position(pipe_centre[0], pipe_centre[1], pipe_centre[2]).rotation_quat(q[0], q[1], q[2], q[3]) {
                R.partial_torus(r, radius, 0.0, Math.pi / 2.0, 10, 8) { C.rgba(color[0], color[1], color[2], 1.0) }
            }
            pieces.push(arc)
        }
        ends.push(add(points[runs], scale(sides[runs - 1], offset)))
        for i in range(runs) {
            let a = starts[i]
            let b = ends[i]
            let run = sub(b, a)
            let run_length = length(run)
            if run_length > 0.001 {
                // R.cylinder runs up its local Y from its origin.
                let y_axis = scale(run, 1.0 / run_length)
                let x_axis = sides[i]
                let z_axis = cross(x_axis, y_axis)
                let q = basis_quat(x_axis, y_axis, z_axis)
                let pipe = T.position(a[0], a[1], a[2]).rotation_quat(q[0], q[1], q[2], q[3]).scale(2.0 * radius, run_length, 2.0 * radius) {
                    R.cylinder(0.5, 1.0, 10) { C.rgba(color[0], color[1], color[2], 1.0) }
                }
                pieces.push(pipe)
            }
        }
    }
    return T {
        name = name
        Raycastable.disabled()
        CombineMesh { material for piece in pieces { piece } }
    }
}
