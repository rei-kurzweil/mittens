import { f32, vec3 } from "types"

// A night sky (assets/shaders/lilac-night-sky.frag): a deep navy zenith, the
// horizon blue on the moon's side and lilac opposite it under a soft lilac
// haze, and a kawaii crescent moon in a pale halo. Unlit and analytic. Pair
// it with kawaii_stars_glow.mms for the stars, and light the scene to match:
// a blue key from the moon and a lilac fill from the other side.

let SKY = {
    zenith_color = [0.010, 0.016, 0.060], zenith_point = 0.75,
    upper_color = [0.030, 0.050, 0.150], upper_point = 0.22,
    moon_side_color = [0.10, 0.18, 0.42], side_power = 2.0,
    far_side_color = [0.30, 0.16, 0.42], haze_strength = 0.55,
    haze_color = [0.46, 0.30, 0.62], below_point = -0.5,
    below_color = [0.03, 0.03, 0.10], moon_radius = 0.06,
    moon_direction = [-0.85, 0.42, 0.30], moon_rotation = 0.6,
    moon_color = [1.0, 0.97, 0.82], moon_strength = 1.3,
    glow_color = [0.55, 0.66, 1.0], glow_strength = 0.6
}

// Same order as the shader's uniform block.
let FIELDS = ["zenith_color", "zenith_point", "upper_color", "upper_point",
    "moon_side_color", "side_power", "far_side_color", "haze_strength",
    "haze_color", "below_point", "below_color", "moon_radius",
    "moon_direction", "moon_rotation", "moon_color", "moon_strength",
    "glow_color", "glow_strength"]

let definition = MaterialDefinition(MaterialBase())
    .fragment("assets/shaders/lilac-night-sky.frag")
    .inputs({
        zenith_color: vec3, zenith_point: f32,
        upper_color: vec3, upper_point: f32,
        moon_side_color: vec3, side_power: f32,
        far_side_color: vec3, haze_strength: f32,
        haze_color: vec3, below_point: f32,
        below_color: vec3, moon_radius: f32,
        moon_direction: vec3, moon_rotation: f32,
        moon_color: vec3, moon_strength: f32,
        glow_color: vec3, glow_strength: f32
    })

// Colours are linear. config (optional): overrides for any SKY field;
// moon_direction need not be normalised. Directions are world space,
// gradient stops are view-direction Y, and moon_radius is in radians.
type LilacNightSkyConfig = {
    zenith_color?: vec3, zenith_point?: f32
    upper_color?: vec3, upper_point?: f32
    moon_side_color?: vec3, side_power?: f32
    far_side_color?: vec3, haze_strength?: f32
    haze_color?: vec3, below_point?: f32
    below_color?: vec3, moon_radius?: f32
    moon_direction?: vec3, moon_rotation?: f32
    moon_color?: vec3, moon_strength?: f32
    glow_color?: vec3, glow_strength?: f32
}

export fn lilac_night_sky_material(config: LilacNightSkyConfig) -> any {
    let inputs = {}
    for field in FIELDS {
        inputs[field] = SKY[field]
        if config && config[field] != null { inputs[field] = config[field] }
    }
    return Material(definition).inputs(inputs)
}

// The sky as a background sphere: it turns with your view but never comes
// closer. Returns the node; config as for lilac_night_sky_material.
export fn lilac_night_sky(config: LilacNightSkyConfig) -> any {
    let material = lilac_night_sky_material(config)
    return BG {
        name = "lilac_night_sky"
        Raycastable.disabled()
        Selectable.off()
        // Radius 80 m stays inside a 100 m far plane.
        T.scale(160.0, 160.0, 160.0) {
            R.sphere() { name = "lilac_night_sky_surface" material }
        }
    }
}
