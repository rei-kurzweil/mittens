import { matcap_metal } from "./materials/matcap_metal.mms"

// A chrome gooseneck faucet in the pool rails' metal (matcap_metal and the
// chrome matcap). Its origin is on the counter at the riser's foot; the
// spout arcs toward +Z and ends reach metres out, pointing down.
//
// options (optional): reach (0.12, from the riser to the spout's end),
// height (0.20, the riser's top above the counter), name.
let CHROME = "assets/textures/pool/chrome-matcap.png"

export fn faucet(options) {
    let reach = 0.12
    let height = 0.20
    let name = "faucet"
    if options && options["reach"] != null { reach = options.reach }
    if options && options["height"] != null { height = options.height }
    if options && options["name"] != null { name = options.name }
    let pipe = 0.013
    let arc = reach / 2.0
    return CombineMesh {
        name = name
        matcap_metal()
        Texture.with_uri(CHROME)
        TextureFiltering.linear()
        // A round escutcheon on the counter, the riser, and a lever on its side.
        R.cylinder(0.03, 0.012, 24) {}
        T.position(0.0, 0.012, 0.0) { R.cylinder(pipe, height - 0.012, 16) {} }
        T.position(0.0, 0.11, 0.0).scale(0.032, 0.032, 0.032) { R.sphere() {} }
        T.position(pipe, 0.12, 0.0).rotation_euler(0.0, 0.0, -Math.pi / 2.0) { R.cylinder(0.006, 0.06, 12) {} }
        // The gooseneck: a half ring over from the riser's top to the spout.
        T.position(0.0, height, arc).rotation_euler(0.0, 0.0, Math.pi / 2.0) {
            R.helix_tube(arc, pipe, 0.0, -Math.pi / 2.0, Math.pi, 24, 16) {}
        }
        // The nozzle, down from the arc's end.
        T.position(0.0, height - 0.03, reach) { R.cylinder(pipe * 1.15, 0.03, 16) {} }
    }
}
