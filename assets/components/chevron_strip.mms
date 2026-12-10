// A strip of chevrons in the XY plane, +Z facing the viewer, pointing along
// +Y. Each chevron's left and right sides are flush with the strip's edges
// (vertical, along Y), so a stack of them fills a width x length rectangle;
// only the ends are uneven: the first chevron leaves a V notch at -Y and the
// last one's tip runs `depth` past +Y.
//
// Lay it on a floor with .rotation(-Math.pi / 2.0, 0.0, 0.0) (it then points
// along -Z) and turn it about Y to aim it.
//
//   chevron_strip({ length = 6.0 width = 1.2 count = 8 color = [0.1, 0.9, 0.8, 1.0] })
//
// length, width: the rectangle, in metres.
// count: chevrons along the length (one every length / count).
// depth: how far each tip runs ahead of its sides, in chevron pitches.
// fill: each chevron's thickness along Y, in pitches; 1.0 leaves no gaps.
// combine: bake the strip into one mesh (CombineMesh), for long strips.
// Every chevron of the same depth and fill shares one polygon mesh.
import { ui_unlit_material } from "./materials/ui_unlit.mms"

fn opt(options, key, fallback) {
    if options == null { return fallback }
    let value = options[key]
    if value == null { return fallback }
    return value
}

// Unit chevron outline: 1 wide, base at y = 0, rounded to whole percents so
// the mesh key names the shape exactly.
fn chevron_shape(depth, fill) {
    let d = Math.max(1, Math.floor(depth * 100.0 + 0.5))
    let t = Math.max(1, Math.floor(fill * 100.0 + 0.5))
    let dy = d / 100.0
    let ty = t / 100.0
    return { key = "chevron_strip/chevron/d" + d + "_t" + t + "/v1" points = [
        [-0.5, 0.0], [0.0, dy], [0.5, 0.0],
        [0.5, ty], [0.0, dy + ty], [-0.5, ty],
    ] }
}

export fn chevron_strip(options) {
    let length = opt(options, "length", 4.0)
    let width = opt(options, "width", 1.0)
    let count = Math.max(1, Math.floor(opt(options, "count", 6)))
    let depth = opt(options, "depth", 0.6)
    let fill = Math.clamp(opt(options, "fill", 0.5), 0.01, 1.0)
    let color = opt(options, "color", [0.12, 0.92, 0.86, 1.0])
    let pitch = length / count
    let shape = chevron_shape(depth, fill)
    if opt(options, "combine", false) {
        return T {
            name = "chevron_strip"
            Raycastable.disabled()
            Selectable.off()
            CombineMesh {
                ui_unlit_material()
                C.rgba(color[0], color[1], color[2], color[3])
                for i in range(count) {
                    T.position(0.0, -length / 2.0 + i * pitch, 0.0).scale(width, pitch, 1.0) {
                        R.polygon(shape.key, shape.points) {}
                    }
                }
            }
        }
    }
    let root = T { name = "chevron_strip" Raycastable.disabled() Selectable.off() }
    for i in range(count) {
        // Bind with let: a component written inline as an argument stays unbuilt.
        let chevron = T.position(0.0, -length / 2.0 + i * pitch, 0.0).scale(width, pitch, 1.0) {
            R.polygon(shape.key, shape.points) { ui_unlit_material() C.rgba(color[0], color[1], color[2], color[3]) }
        }
        root.attach(chevron)
    }
    return root
}
