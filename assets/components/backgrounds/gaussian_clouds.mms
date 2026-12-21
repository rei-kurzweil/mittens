import { f32 } from "types"

// One alpha-blended billboard material per group of banks. Instance colors
// carry a baked base tint, with optional live shading from the scene lights.
let definition = MaterialDefinition(MaterialBase.billboard()).fragment("assets/shaders/cloud-splat.frag")
    .inputs({ falloff: f32, directional_gain: f32, point_gain: f32 })

fn sample(seed: f32) -> f32 {
    let value = Math.sin(seed * 12.9898 + 78.233) * 43758.5453
    return value - Math.floor(value)
}

fn cluster(material: any, bank: vec4, count: f32, seed: f32, sun: vec3, sky_rgb: any, sun_rgb: any, opacity: f32, splat_size: f32, horizontal_scale: f32) -> any {
    let width = bank[3]
    return T.position(bank[0], bank[1], bank[2]) {
        for index in range(count) {
            let key = seed + index * 19.37
            let x = (sample(key + 1.0) - 0.5) * 2.0
            let y = sample(key + 2.0) * 2.0 - 0.8
            let z = (sample(key + 3.0) - 0.5) * 2.0
            // Taper both ends and pile larger puffs into the sunlit crown.
            let arch = Math.sqrt(1.0 - x * x)
            let diameter = width * (0.20 + sample(key + 4.0) * 0.12) * splat_size
            let light = Math.clamp(0.47 + (x * sun[0] + y * sun[1] + z * sun[2]) * 0.48, 0.0, 1.0)
            T.position(x * width * 0.41 * horizontal_scale, y * width * 0.14 * arch,
                z * width * 0.16 * arch * horizontal_scale)
                .scale(diameter * horizontal_scale, diameter * 0.88, 1.0) {
                R.octagon() { material C.rgba(sky_rgb[0] + sun_rgb[0] * light,
                    sky_rgb[1] + sun_rgb[1] * light, sky_rgb[2] + sun_rgb[2] * light, 1.0)
                    Opacity.opacity(opacity) }
            }
        }
    }
}

// banks: [x, y, z, width] rows. light_direction points toward a
// distant light in world space. light_color and ambient_color tint the
// direct light and sky fill. directional_gain and point_gain enable live
// lights. splat_size scales the puffs within each bank; opacity and falloff
// control their density and softness. horizontal_scale spreads the bank in
// world X/Z and widens the billboards without increasing the cloud height.
type GaussianCloudsOptions = {
    light_direction?: vec3   // default [-0.5, 0.8, 0.35]
    tint?: vec3              // default [1.0, 1.0, 1.0]
    splats_per_bank?: f32    // default 44.0
    opacity?: f32            // default 0.63
    ambient?: f32            // default 0.61
    light_color?: vec3       // default [1.0, 1.0, 1.0]
    ambient_color?: vec3     // default [1.0, 1.0, 1.0]
    seed?: f32               // default 12.0
    falloff?: f32            // default 3.4
    splat_size?: f32         // default 1.0
    horizontal_scale?: f32   // default 1.0
    directional_gain?: f32   // default 0.0
    point_gain?: f32         // default 0.0
}

export fn gaussian_clouds(banks: any, options: GaussianCloudsOptions) -> any {
    if options == null { options = {} }
    let sun = options["light_direction"]
    if sun == null { sun = [-0.5, 0.8, 0.35] }
    let norm = Math.sqrt(sun[0] * sun[0] + sun[1] * sun[1] + sun[2] * sun[2])
    if norm > 0.0001 { sun = [sun[0] / norm, sun[1] / norm, sun[2] / norm] }
    let tint = options["tint"]
    if tint == null { tint = [1.0, 1.0, 1.0] }
    let count = options["splats_per_bank"]
    if count == null { count = 44.0 }
    count = Math.floor(Math.clamp(count, 1.0, 128.0))
    let opacity = options["opacity"]
    if opacity == null { opacity = 0.63 }
    let ambient = options["ambient"]
    if ambient == null { ambient = 0.61 }
    ambient = Math.clamp(ambient, 0.0, 1.0)
    let light_color = options["light_color"]
    if light_color == null { light_color = [1.0, 1.0, 1.0] }
    let ambient_color = options["ambient_color"]
    if ambient_color == null { ambient_color = [1.0, 1.0, 1.0] }
    let sky_rgb = []
    let sun_rgb = []
    for i in range(3) {
        sky_rgb.push(tint[i] * ambient_color[i] * ambient)
        sun_rgb.push(tint[i] * light_color[i] * (1.0 - ambient))
    }
    let seed = options["seed"]
    if seed == null { seed = 12.0 }
    let falloff = options["falloff"]
    if falloff == null { falloff = 3.4 }
    let splat_size = options["splat_size"]
    if splat_size == null { splat_size = 1.0 }
    let horizontal_scale = options["horizontal_scale"]
    if horizontal_scale == null { horizontal_scale = 1.0 }
    let directional_gain = options["directional_gain"]
    if directional_gain == null { directional_gain = 0.0 }
    let point_gain = options["point_gain"]
    if point_gain == null { point_gain = 0.0 }
    let material = Material(definition).inputs({ falloff = falloff directional_gain = directional_gain point_gain = point_gain })
    return T {
        name = "gaussian_cloud_banks"
        Raycastable.disabled()
        material
        for index in range(len(banks)) {
            cluster(material, banks[index], count, seed + index * 163.1, sun, sky_rgb, sun_rgb,
                Math.clamp(opacity, 0.0, 0.999), splat_size, horizontal_scale)
        }
    }
}
