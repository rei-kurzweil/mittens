import { f32 } from "types"
import { matcap_metal } from "./materials/matcap_metal.mms"
import { surface_fastener } from "./surface_fastener.mms"

// The origin sits against the mounting surface. The molded head is 19 mm
// across and the steel pin points down local Y.
let HEAD = [
    [0.0, 0.0], [0.0084, 0.0], [0.0095, 0.0012], [0.0095, 0.0024],
    [0.0084, 0.0035], [0.0043, 0.0043], [0.0037, 0.0065],
    [0.0052, 0.0093], [0.0052, 0.0110], [0.0045, 0.0120], [0.0, 0.0124],
]
let PIN = [[0.0, -0.011], [0.00065, -0.0088], [0.00065, 0.0005], [0.0, 0.0005]]
let PLASTIC = MaterialDefinition(MaterialBase()).fragment("assets/shaders/plastic.frag").inputs({
    diffuse_scale: f32, specular_scale: f32, ambient_strength: f32,
    shininess: f32, rim_strength: f32, normal_sign: f32
})

export fn thumbtack(options) {
    let name = "thumbtack"
    let color = [0.86, 0.17, 0.24]
    let strength = 1.0
    if options {
        if options["name"] { name = options.name }
        if options["color"] { color = options.color }
        if options["strength"] != null { strength = options.strength }
    }
    let plastic = Material(PLASTIC).inputs({ diffuse_scale = 1.0 specular_scale = 0.65
        ambient_strength = 0.20 shininess = 48.0 rim_strength = 0.15 normal_sign = 1.0 })
    let steel = matcap_metal(0.85)
    let root = T {
        name = name
        Grabbable.attachment_index(-1) {}
        R.lathe(HEAD, 16) { name = "thumbtack_head" Raycastable.enabled() plastic C.rgba(color[0], color[1], color[2], 1.0) }
        R.lathe(PIN, 12) {
            name = "thumbtack_pin"
            Raycastable.disabled()
            steel Texture.with_uri("assets/textures/pool/chrome-matcap.png") TextureFiltering.linear()
        }
    }
    root.fastener = surface_fastener(root, [0.0, 0.002, 0.0], [0.0, -0.011, 0.0], strength)
    return root
}
