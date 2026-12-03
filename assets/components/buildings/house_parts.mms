// Shared parts for small_house and low_rise_building: walls with openings
// and gable roofs, built of boxes (and polygons for the gable ends).

// A box [x0, x1] x [y0, y1] x [z0, z1].
export fn span(x0, x1, y0, y1, z0, z1) {
    return { position = [(x0 + x1) / 2.0, (y0 + y1) / 2.0, (z0 + z1) / 2.0] size = [x1 - x0, y1 - y0, z1 - z0] }
}

export fn draw(part, color) {
    return T.position(part.position[0], part.position[1], part.position[2]).scale(part.size[0], part.size[1], part.size[2]) {
        R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
    }
}

export fn solid(part) {
    return T.position(part.position[0], part.position[1], part.position[2]).scale(part.size[0], part.size[1], part.size[2]) {
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
    }
}
// A stair's two collisions: fine rises the capsule glides up, which feet
// ignore, and the drawn steps, which only feet stand on.
export fn glide_solid(part) {
    return T.position(part.position[0], part.position[1], part.position[2]).scale(part.size[0], part.size[1], part.size[2]) {
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().movement_only().friction(0.85) {} }
    }
}
export fn tread_solid(part) {
    return T.position(part.position[0], part.position[1], part.position[2]).scale(part.size[0], part.size[1], part.size[2]) {
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().support_only() {} }
    }
}

// A wall's pieces round its openings. The wall runs along X at z = at
// (axis "x") or along Z at x = at (axis "z"), from `from` to `to`, from y0
// up to y1, `thickness` thick. openings: [{ center, width, bottom, top }]
// along the wall, in order along it and not overlapping. Returns spans: full-height columns
// between openings, and pieces under and over each opening.
export fn wall_pieces(axis, at, from, to, y0, y1, thickness, openings) {
    let pieces = []
    fn piece(u0, u1, v0, v1) {
        if u1 - u0 < 0.001 || v1 - v0 < 0.001 { return }
        if axis == "x" { pieces.push(span(u0, u1, v0, v1, at - thickness / 2.0, at + thickness / 2.0)) }
        else { pieces.push(span(at - thickness / 2.0, at + thickness / 2.0, v0, v1, u0, u1)) }
    }
    let edge = from
    for opening in openings {
        let u0 = opening.center - opening.width / 2.0
        let u1 = opening.center + opening.width / 2.0
        piece(edge, u0, y0, y1)
        piece(u0, u1, y0, opening.bottom)
        piece(u0, u1, opening.top, y1)
        edge = u1
    }
    piece(edge, to, y0, y1)
    return pieces
}

// A gable roof over a width (X) by depth (Z) box whose top is at base_y,
// its ridge along X: two sloped slabs rising `rise` to the ridge, reaching
// `overhang` past the walls, and a triangle closing each end. Origin at the
// box's middle on the ground (as the building's).
// texture: optional uri drawn on the roof (with a world-placed material such
// as ground_surface("shingles")).
export fn gable_roof(name, width, depth, base_y, rise, overhang, color, material, texture) {
    let slope = Math.atan2(rise, depth / 2.0)
    let thickness = 0.16
    // Each slab runs from the ridge (z = 0, base_y + rise) down to its eave,
    // carried on past the wall by the overhang.
    let eave_z = depth / 2.0 + overhang
    let eave_y = base_y - overhang * Math.tan(slope)
    let run = eave_z
    let drop = base_y + rise - eave_y
    let length = Math.sqrt(run * run + drop * drop)
    let key = "house/gable/" + depth + "/" + rise
    let gable = [[-depth / 2.0, 0.0], [depth / 2.0, 0.0], [0.0, rise]]
    return T {
        name = name
        CombineMesh {
            material
            if texture != null {
                Texture.with_uri(texture)
                TextureFiltering.linear()
            }
            // Turned about X so the slab's +Z runs down its slope.
            for side in [-1.0, 1.0] {
                T.position(0.0, (base_y + rise + eave_y) / 2.0 + thickness / 2.0, side * eave_z / 2.0)
                    .rotation(side * slope, 0.0, 0.0).scale(width + 2.0 * overhang, thickness, length) {
                    R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
                }
            }
        }
        // The gable ends (a polygon faces its local +Z), facing out and in.
        for end in [-1.0, 1.0] {
            for facing in [-1.0, 1.0] {
                T.position(end * width / 2.0, base_y, 0.0).rotation(0.0, facing * Math.pi / 2.0, 0.0) {
                    R.polygon(key, gable) { material C.rgba(color[0] * 0.92, color[1] * 0.92, color[2] * 0.92, 1.0) }
                }
            }
        }
    }
}
