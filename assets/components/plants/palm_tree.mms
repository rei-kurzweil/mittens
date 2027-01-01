import { f32, str, vec3 } from "types"
import { anime_surface, anime_surface_definition } from "../materials/anime_surface.mms"
import { glow_ray_material, glow_ray } from "../materials/glow_splat.mms"

// A procedural palm: a leaning trunk and long fronds arcing out and down from
// its crown, each with a soft glare along it, as if the sun were behind.
//
// Every frond is the same combined mesh, turned and scaled, so all of them are
// one instanced draw. The glare is a row of overlapping gaussian rays
// (glow_splat.mms; no texture, no blur pass), even along the frond, and all of
// it one draw too.
//
// Each frond: yaw (radians; 0 is +X, a quarter turn is -Z), length in metres
// and tilt (radians, up). glare is the glow's strength; 0 leaves it out.
type PalmFrond = { yaw: f32, length: f32, tilt: f32 }
type PalmOptions = {
    name: str
    base: vec3
    crown: vec3        // at the base's z
    fronds: any        // [PalmFrond]
    glare?: f32        // default 0.3
}

let TRUNK = [0.56, 0.45, 0.35]
let LEAF = [0.34, 0.62, 0.24]
let STEM = [0.55, 0.66, 0.30]
let GLARE = [1.0, 0.97, 0.78]
let TRUNK_PIECES = 12

// A frond one unit long: pieces of its stem, leaving at RISE and bending down
// to RISE - BEND (radians from level).
let PIECES = 10
let RISE = 0.95
let BEND = 2.4
let LEAFLETS = 2    // on each side of a piece
let RAYS = 5

// Points along it, [x, y], and how steep it is at each piece.
fn frond_arc() -> any {
    let points = [[0.0, 0.0]]
    let angles = []
    for i in range(PIECES) {
        let angle = RISE - BEND * (i + 0.5) / PIECES
        let last = points[i]
        points.push([last[0] + Math.cos(angle) / PIECES, last[1] + Math.sin(angle) / PIECES])
        angles.push(angle)
    }
    return { points = points, angles = angles }
}

// A flat blade, pointed at both ends, out to one side (1 or -1), leaning
// toward the frond's tip and hanging a little.
fn leaflet(along: f32, side: f32, length: f32) -> any {
    return T.position(along, 0.0, 0.0).rotation(0.0, side * 0.62, 0.0) {
        T.rotation(side * (Math.pi / 2.0 + 0.38), 0.0, 0.0).scale(0.046, length, 0.006) {
            R.lathe([[0.0, 0.0], [0.5, 0.3], [0.0, 1.0]], 4) { C.rgba(LEAF[0], LEAF[1], LEAF[2], 1.0) }
        }
    }
}

fn frond_mesh(name: str, leaf: any) -> any {
    let arc = frond_arc()
    let piece = 1.0 / PIECES
    return CombineMesh {
        name = name
        leaf
        for i in range(PIECES) {
            let at = arc.points[i]
            let thick = 0.014 - 0.0011 * i
            T.position(at[0], at[1], 0.0).rotation(0.0, 0.0, arc.angles[i]) {
                for k in range(LEAFLETS) {
                    // Short by the trunk, longest before the middle, short at the tip.
                    let t = (i + (k + 0.5) / LEAFLETS) / PIECES
                    let length = 0.06 + 0.24 * Math.sqrt(Math.sin(Math.pi * Math.min(t * 0.92 + 0.06, 1.0)))
                    if t > 0.1 {
                        leaflet((k + 0.5) / LEAFLETS * piece, 1.0, length)
                        leaflet((k + 0.5) / LEAFLETS * piece, -1.0, length)
                    }
                }
                T.position(piece / 2.0, 0.0, 0.0).scale(piece * 1.06, thick, thick) {
                    R.cube() { C.rgba(STEM[0], STEM[1], STEM[2], 1.0) }
                }
            }
        }
    }
}

// The rays are 2.6 times as long as they are apart, which makes their sum even.
fn frond_glare(material: any) -> any {
    let arc = frond_arc()
    let apart = PIECES / RAYS
    return T {
        material
        for i in range(RAYS) {
            let index = Math.floor((i + 0.5) * apart)
            let at = arc.points[index]
            T.position(at[0], at[1], 0.0).rotation(0.0, 0.0, arc.angles[index]) { glow_ray(2.6 / RAYS, 3.0, GLARE) }
        }
    }
}

fn trunk(name: str, base: vec3, crown: vec3) -> any {
    let bark = anime_surface()
    // Upright at the foot, bending over near the top.
    fn at(t: f32) -> any {
        return [base[0] + (crown[0] - base[0]) * t * t * t * t, base[1] + (crown[1] - base[1]) * t]
    }
    return T.position(0.0, 0.0, base[2]) {
        name = name
        CombineMesh {
            name = name + "_rings"
            bark
            for i in range(TRUNK_PIECES) {
                let low = at(i / TRUNK_PIECES)
                let high = at((i + 1) / TRUNK_PIECES)
                let dx = high[0] - low[0]
                let dy = high[1] - low[1]
                let width = 0.46 - 0.20 * i / TRUNK_PIECES
                // Each ring flares toward its top.
                T.position(low[0], low[1], 0.0).rotation(0.0, 0.0, Math.atan2(-dx, dy)).scale(width, Math.sqrt(dx * dx + dy * dy) * 1.05, width) {
                    R.lathe([[0.0, 0.0], [0.42, 0.0], [0.42, 0.0], [0.5, 1.0], [0.5, 1.0], [0.0, 1.0]], 12) {
                        C.rgba(TRUNK[0], TRUNK[1], TRUNK[2], 1.0)
                    }
                }
            }
        }
        T.position(base[0], base[1] + 1.5, 0.0) { Zone.cube([0.22, 1.5, 0.22]) { Collidable.static().friction(0.6) {} } }
    }
}

export fn palm_tree(options: PalmOptions) -> any {
    let name = options.name
    let crown = options.crown
    let glare = 0.3
    if options["glare"] != null { glare = options.glare }
    // Light comes through the leaves: they don't go far down in shade.
    let leaf = Material(anime_surface_definition("middle")).inputs({
        shade_color = [0.62, 0.78, 0.50], shade_strength = 0.55
        shade_threshold = 0.1, lit_threshold = 1.5
        rim_color = [1.0, 0.98, 0.80], rim_strength = 0.35, rim_power = 2.5
    })
    let rays = glow_ray_material(glare)
    return T {
        name = name
        Raycastable.disabled()
        trunk(name + "_trunk", options.base, crown)
        T.position(crown[0], crown[1], crown[2]) {
            for i in range(len(options.fronds)) {
                let frond = options.fronds[i]
                T.rotation(0.0, frond.yaw, 0.0) {
                    T.rotation(0.0, 0.0, frond.tilt).scale(frond.length, frond.length, frond.length) {
                        name = name + "_frond_" + i
                        frond_mesh(name + "_frond_mesh_" + i, leaf)
                        if glare > 0.0 { frond_glare(rays) }
                    }
                }
            }
        }
    }
}
