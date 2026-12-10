// Destroyable architecture: floors, slabs and pillars made of boxes, each
// with its own collision, drawn as one CombineMesh until the first cut
// unpacks them into pieces (a hit anywhere in the set unpacks the set, so
// keep each set to one floor or one row of pillars).
//
// parts: [{ position, size }] (centre and size, as a box_span makes);
// color: [r, g, b]; material: the batch's material (or null); texture: a
// texture uri (or null, untextured); chunk: metres per destruction piece,
// large enough that no box splits into more than 512 (a 46 x 1 x 11 m
// platform at 2 m is 138). Threshold defaults to 3 damage per cell.
fn destroyable_box(part, color) {
    return T.position(part.position[0], part.position[1], part.position[2]).scale(part.size[0], part.size[1], part.size[2]) {
        R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} Raycastable.enabled() }
    }
}

export fn destroyable_boxes(name, parts, color, material, texture, chunk, threshold) {
    if threshold == null { threshold = 3.0 }
    return T {
        name = name
        Destroyable.threshold(threshold).chunk_size(chunk)
        CombineMesh.keep_transforms() {
            name = name + "_batch"
            Raycastable.disabled()
            material
            if texture {
                Texture.with_uri(texture)
                TextureFiltering.linear()
            }
            for part in parts { destroyable_box(part, color) }
        }
    }
}
