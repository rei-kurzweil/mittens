import { ground_surface } from "../materials/ground_surfaces.mms"
import { pool_tile_material } from "../materials/pool_tiles.mms"

// Boxes for Line 1's halls and rooms off the platforms (washroom_hall.mms,
// union_concourse.mms): spans, a shell drawn as one mesh per surface and
// solid from the start, and signs.
let TILES = "assets/textures/pool/white-tiles-surface.png"
export let HALL_WALL: vec3 = [0.92, 0.92, 0.90]
export let HALL_CONCRETE: vec3 = [0.62, 0.62, 0.61]
export let HALL_CEILING: vec3 = [0.22, 0.23, 0.25]

// { material, uri }, laid by world position.
export fn hall_tiles() -> any { return { material = pool_tile_material("middle", 0.0, 0.34) uri = TILES } }
export fn hall_concrete() -> any { return ground_surface("concrete", "middle") }

// A box from its extents.
export fn span(x0: f32, x1: f32, y0: f32, y1: f32, z0: f32, z1: f32) -> any {
    return { at = [(x0 + x1) / 2.0, (y0 + y1) / 2.0, (z0 + z1) / 2.0] size = [x1 - x0, y1 - y0, z1 - z0] }
}

// groups: [{ surface, parts: [{ color, boxes ([span]) }] }], a mesh each.
export fn hall_shell(name: str, groups: any) -> any {
    let root = T { name = name }
    for i in range(len(groups)) {
        let group = groups[i]
        let mesh = CombineMesh {
            name = name + "_mesh_" + i
            group.surface.material
            Texture.with_uri(group.surface.uri)
            TextureFiltering.linear()
            for part in group.parts {
                for box in part.boxes {
                    T.position(box.at[0], box.at[1], box.at[2]).scale(box.size[0], box.size[1], box.size[2]) {
                        R.cube() { C.rgba(part.color[0], part.color[1], part.color[2], 1.0) }
                    }
                }
            }
        }
        root.attach(mesh)
        for part in group.parts {
            for box in part.boxes {
                let solid = T.position(box.at[0], box.at[1], box.at[2]).scale(box.size[0], box.size[1], box.size[2]) {
                    Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
                }
                root.attach(solid)
            }
        }
    }
    return root
}

// A line of text centred on `at`, facing local +Z turned by yaw.
export fn hall_sign(label: str, at: vec3, yaw: f32, letter: f32) -> any {
    return T.position(at[0], at[1], at[2]).rotation(0.0, yaw, 0.0) {
        Raycastable.disabled()
        T.position(-len(label) * letter / 2.0, letter / 2.0, 0.0).scale(letter, letter, letter) {
            Text { label C.rgba(0.95, 0.90, 0.70, 1.0) }
        }
    }
}
