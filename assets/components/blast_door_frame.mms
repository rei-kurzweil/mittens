import { blast_door } from "./blast_door.mms"

// A blast door hung in a doorway of a 0.3 m wall, with the frame that
// thickens the wall round it (jamb, lintel and the pocket it slides into) on
// both faces, so the wall is 0.3 + 2 * FRAME thick there and buries the slab
// open or shut. The slab is LAP wider than its opening each side, so no face
// or end of it ever lies in a wall's surface.
//
// Frame: the middle of the opening, X along it, Y up, Z through the wall.
// options: name, width, height, side (1 slides along +X, -1 along -X),
// surface ({ material, uri }) and color (the frame's).
// Returns { root, door (the blast_door, open) }.
type FramedBlastDoorOptions = { name: str, width: f32, height: f32, side: f32, surface: any, color: vec3 }
let THICKNESS = 0.5
let LAP = 0.05
let FRAME = 0.2
let HALF_WALL = 0.15

export fn framed_blast_door(options: FramedBlastDoorOptions) -> any {
    let width = options.width
    let height = options.height
    let side = options.side
    let color = options.color
    let surface = options.surface
    let door = blast_door({ name = options.name size = [width + 2.0 * LAP, height, THICKNESS]
        slide = [side * (width + 3.0 * LAP), 0.0, 0.0] })
    let pocket = width / 2.0 + width + 4.0 * LAP + 0.1
    let top = height / 2.0 + 0.2
    let parts = []
    for face in [-1.0, 1.0] {
        let z = face * (HALF_WALL + FRAME / 2.0)
        // The jamb, the lintel and the pocket's cover.
        parts.push({ at = [-side * (width / 2.0 + 0.1), 0.1, z] size = [0.2, height + 0.2, FRAME] })
        parts.push({ at = [0.0, (height / 2.0 + top) / 2.0, z] size = [width, 0.2, FRAME] })
        parts.push({ at = [side * (width / 2.0 + pocket) / 2.0, 0.1, z] size = [pocket - width / 2.0, height + 0.2, FRAME] })
    }
    let root = T {
        name = options.name + "_framed"
        door.root
        CombineMesh {
            surface.material
            Texture.with_uri(surface.uri)
            TextureFiltering.linear()
            for part in parts {
                T.position(part.at[0], part.at[1], part.at[2]).scale(part.size[0], part.size[1], part.size[2]) {
                    R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
                }
            }
        }
        for part in parts {
            T.position(part.at[0], part.at[1], part.at[2]).scale(part.size[0], part.size[1], part.size[2]) {
                Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
            }
        }
    }
    return { root = root door = door }
}
