// Floor plans laid out like flexbox, worked out at build time: rooms as
// nested rows and columns of fixed sizes and flex weights with walls
// between them, giving each room's rectangle in metres and the walls'
// pieces round their doorways, for walls, floors, colliders and room-graph
// zones.
//
// A plan is a tree of:
//   room(id, size)            size: { size (metres along its parent's
//                             axis) or grow (a share of what's left, as
//                             flex_grow) }
//   row(children, size)       left to right along x (size as a room's)
//   column(children, size)    front to back along z
// Siblings stand `wall` m apart (the wall between them); a row or column
// fills its parent's other axis. Plans are laid out in a plane: x across,
// z the other way, y up.
//
// floor_plan(tree, rect, wall) lays the tree out in rect ([x0, x1, z0,
// z1]) and returns { parts ([{ id, rect }], every placed room part),
// rects(id) (that room's rects), walls ([{ axis, rect }]: every gap between
// siblings, "x" for a wall running along x, "z" along z) }. A room may
// appear in several places (an L-shaped room as two parts with one id).
//
// plan_walls(plan, openings, y0, y1) cuts the walls round openings and
// returns boxes [[x0, y0, z0], [x1, y1, z1]] from y0 to y1. openings:
//   door(a, b, at, width, height)  a doorway in the wall between rooms a
//                                  and b, centred `at` m along that wall
//                                  from its low end (null: the middle of
//                                  their shared stretch)
//   open(a, b)                     no wall at all where a and b meet
// An opening may set axis ("x" or "z") to pick which wall when a and b meet
// across more than one (an L-shaped room beside another).
// The wall between two parts of one room is left out without an opening.

export fn room(id, size) { return { kind = "room" id = id size = size } }
export fn row(children, size) { return { kind = "row" children = children size = size } }
export fn column(children, size) { return { kind = "column" children = children size = size } }
export fn door(a, b, at, width, height) { return { kind = "door" a = a b = b at = at width = width height = height } }
export fn open(a, b) { return { kind = "open" a = a b = b } }

fn fixed_of(node) {
    if node.size && node.size["size"] != null { return node.size.size }
    return null
}
fn grow_of(node) {
    if node.size && node.size["grow"] != null { return node.size.grow }
    if fixed_of(node) == null { return 1.0 }
    return 0.0
}

export fn floor_plan(tree, rect, wall) {
    let parts = []
    let walls = []
    fn place(node, r) {
        if node.kind == "room" {
            parts.push({ id = node.id rect = r })
            return
        }
        let along_x = node.kind == "row"
        let total = r[3] - r[2]
        if along_x { total = r[1] - r[0] }
        let n = len(node.children)
        let left = total - wall * (n - 1)
        let grows = 0.0
        for child in node.children {
            let f = fixed_of(child)
            if f != null { left = left - f }
            grows = grows + grow_of(child)
        }
        if left < 0.0 { left = 0.0 }
        let at = r[0]
        if !along_x { at = r[2] }
        for i in range(n) {
            let child = node.children[i]
            let length = fixed_of(child)
            if length == null {
                length = 0.0
                if grows > 0.0 { length = left * grow_of(child) / grows }
            }
            let child_rect = [at, at + length, r[2], r[3]]
            if !along_x { child_rect = [r[0], r[1], at, at + length] }
            place(child, child_rect)
            at = at + length
            if i < n - 1 {
                // The wall to the next sibling, across the whole container.
                if along_x { walls.push({ axis = "z" rect = [at, at + wall, r[2], r[3]] }) }
                else { walls.push({ axis = "x" rect = [r[0], r[1], at, at + wall] }) }
                at = at + wall
            }
        }
    }
    place(tree, rect)
    fn rects(id) {
        let out = []
        for part in parts { if part.id == id { out.push(part.rect) } }
        return out
    }
    return { parts = parts rects = rects walls = walls wall = wall }
}

// Where rooms a and b meet across a wall: { axis, from, to } (the stretch
// along the wall's axis), or null.
fn shared_stretch(plan, ra, rb) {
    let slack = plan.wall + 0.01
    // Side by side in x: a wall along z between them.
    if Math.abs(rb[0] - ra[1]) <= slack || Math.abs(ra[0] - rb[1]) <= slack {
        let from = Math.max(ra[2], rb[2])
        let to = Math.min(ra[3], rb[3])
        if to > from { return { axis = "z" from = from to = to at = (Math.min(ra[1], rb[1]) + Math.max(ra[0], rb[0])) / 2.0 } }
    }
    if Math.abs(rb[2] - ra[3]) <= slack || Math.abs(ra[2] - rb[3]) <= slack {
        let from = Math.max(ra[0], rb[0])
        let to = Math.min(ra[1], rb[1])
        if to > from { return { axis = "x" from = from to = to at = (Math.min(ra[3], rb[3]) + Math.max(ra[2], rb[2])) / 2.0 } }
    }
    return null
}

export fn plan_walls(plan, openings, y0, y1) {
    // holes[i]: the openings cut in walls[i], as [u0, u1, ya, yb] along it.
    let holes = []
    for w in plan.walls { holes.push([]) }
    fn cut(stretch, u0, u1, ya, yb) {
        for i in range(len(plan.walls)) {
            let w = plan.walls[i]
            if w.axis != stretch.axis { continue }
            let r = w.rect
            let middle = (r[2] + r[3]) / 2.0
            let lo = r[0]
            let hi = r[1]
            if w.axis == "z" {
                middle = (r[0] + r[1]) / 2.0
                lo = r[2]
                hi = r[3]
            }
            if Math.abs(middle - stretch.at) > plan.wall { continue }
            let a = Math.max(lo, u0)
            let b = Math.min(hi, u1)
            if b > a { holes[i].push([a, b, ya, yb]) }
        }
    }
    // Parts of one room are open to each other.
    let n = len(plan.parts)
    for i in range(n) {
        for k in range(i + 1, n) {
            if plan.parts[i].id != plan.parts[k].id { continue }
            let s = shared_stretch(plan, plan.parts[i].rect, plan.parts[k].rect)
            if s { cut(s, s.from, s.to, y0, y1) }
        }
    }
    // Each opening between rooms (by the first of their parts that meet).
    for o in openings {
        let done = false
        for a in plan.rects(o.a) {
            for b in plan.rects(o.b) {
                if done { continue }
                let s = shared_stretch(plan, a, b)
                if !s { continue }
                if o["axis"] != null && s.axis != o.axis { continue }
                done = true
                if o.kind == "open" {
                    cut(s, s.from, s.to, y0, y1)
                } else {
                    let center = (s.from + s.to) / 2.0
                    if o.at != null { center = s.from + o.at }
                    cut(s, center - o.width / 2.0, center + o.width / 2.0, y0, y0 + o.height)
                }
            }
        }
    }
    // Each wall as boxes round its holes, low end to high.
    let boxes = []
    fn add(w, u0, u1, ya, yb) {
        if u1 - u0 < 0.005 || yb - ya < 0.005 { return }
        let r = w.rect
        if w.axis == "x" { boxes.push([[u0, ya, r[2]], [u1, yb, r[3]]]) }
        else { boxes.push([[r[0], ya, u0], [r[1], yb, u1]]) }
    }
    for i in range(len(plan.walls)) {
        let w = plan.walls[i]
        let r = w.rect
        let lo = r[0]
        let hi = r[1]
        if w.axis == "z" {
            lo = r[2]
            hi = r[3]
        }
        // Holes in order along the wall (an insertion sort: there are few).
        let sorted = []
        for h in holes[i] {
            let next = []
            let placed = false
            for g in sorted {
                if !placed && h[0] < g[0] {
                    next.push(h)
                    placed = true
                }
                next.push(g)
            }
            if !placed { next.push(h) }
            sorted = next
        }
        let u = lo
        for h in sorted {
            if h[0] > u { add(w, u, h[0], y0, y1) }
            add(w, Math.max(u, h[0]), h[1], y0, h[2])
            add(w, Math.max(u, h[0]), h[1], h[3], y1)
            u = Math.max(u, h[1])
        }
        if u < hi { add(w, u, hi, y0, y1) }
    }
    return boxes
}
