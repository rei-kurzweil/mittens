import { anime_surface } from "../materials/anime_surface.mms"
import { ground_surface } from "../materials/ground_surfaces.mms"
import { span, draw, solid, wall_pieces, gable_roof } from "./house_parts.mms"

// A one-storey house: walls with a doorway in the front (+Z) and pairs of
// windows round it, a floor and ceiling, and a gable roof (its ridge along
// X). Built simple, as the pool buildings are: boxes, solid where they
// should be. The origin is the middle of its footprint on the ground; yaw
// turns it about Y.
//
// options (all optional): width (8), depth (7), height (2.8, floor to
// ceiling), color, trim (window frames and floor), roof ([r, g, b]),
// rise (1.8, ridge height), material.
export fn small_house(name, origin, yaw, options) {
    let width = 8.0
    let depth = 7.0
    let height = 2.8
    let color = [0.96, 0.93, 0.86]
    let trim = [0.55, 0.50, 0.46]
    let roof = [0.62, 0.30, 0.26]
    let rise = 1.8
    let material = null
    if options {
        if options["width"] != null { width = options.width }
        if options["depth"] != null { depth = options.depth }
        if options["height"] != null { height = options.height }
        if options["color"] != null { color = options.color }
        if options["trim"] != null { trim = options.trim }
        if options["roof"] != null { roof = options.roof }
        if options["rise"] != null { rise = options.rise }
        if options["material"] != null { material = options.material }
    }
    if !material { material = anime_surface() }
    // Textured by world position: the walls, and shingles on the roof.
    let walls_surface = ground_surface("siding", "far")
    let roof_surface = ground_surface("shingles", "far")
    let t = 0.22
    let floor_y = 0.15
    let top = floor_y + height
    let hw = width / 2.0
    let hd = depth / 2.0
    // Windows from 0.9 m to 2.1 m above the floor, in pairs.
    fn window(center) { return { center = center width = 0.8 bottom = floor_y + 0.9 top = floor_y + 2.1 } }
    let front = [window(-hw + 1.2), window(-hw + 2.2),
        { center = 0.0 width = 1.0 bottom = floor_y top = floor_y + 2.1 }, window(hw - 2.2), window(hw - 1.2)]
    let back = [window(-1.6), window(-0.6), window(0.6), window(1.6)]
    let sides = [window(-0.5), window(0.5)]
    let walls = []
    for piece in wall_pieces("x", hd - t / 2.0, -hw, hw, floor_y, top, t, front) { walls.push(piece) }
    for piece in wall_pieces("x", -hd + t / 2.0, -hw, hw, floor_y, top, t, back) { walls.push(piece) }
    for x in [-hw + t / 2.0, hw - t / 2.0] {
        for piece in wall_pieces("z", x, -hd + t, hd - t, floor_y, top, t, sides) { walls.push(piece) }
    }
    let floor = span(-hw, hw, 0.0, floor_y, -hd, hd)
    let ceiling = span(-hw, hw, top, top + 0.12, -hd, hd)
    let step = span(-0.7, 0.7, 0.0, floor_y / 2.0, hd, hd + 0.5)
    let roof_part = gable_roof(name + "_roof", width, depth, top + 0.12, rise, 0.4, roof, roof_surface.material, roof_surface.uri)
    return T.position(origin[0], origin[1], origin[2]).rotation(0.0, yaw, 0.0) {
        name = name
        CombineMesh {
            walls_surface.material
            Texture.with_uri(walls_surface.uri)
            TextureFiltering.linear()
            for part in walls { draw(part, color) }
        }
        CombineMesh {
            material
            draw(floor, trim)
            draw(ceiling, color)
            draw(step, trim)
        }
        roof_part
        for part in walls { solid(part) }
        solid(floor)
        solid(ceiling)
    }
}
