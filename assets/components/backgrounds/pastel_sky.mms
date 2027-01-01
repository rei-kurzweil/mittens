import { f32, vec3 } from "types"

// The bright blue day sky of Equestria and the Subway Station
// (assets/shaders/pastel-sky.frag): a pale sun with a soft glow, haze along
// the horizon and a faint iridescence. `sun` points toward the sun; `ground`
// is the colour below the horizon. Its sphere needs a camera that sees 160 m.
export fn pastel_sky(name: str, sun: vec3, ground: vec3) -> any {
    let definition = MaterialDefinition(MaterialBase()).fragment("assets/shaders/pastel-sky.frag")
        .inputs({
            zenith_color: vec3, zenith_power: f32, horizon_color: vec3, haze_width: f32,
            ground_color: vec3, sun_radius: f32, sun_direction: vec3, sun_strength: f32,
            glow_color: vec3, glow_strength: f32, sun_color: vec3, glow_width: f32,
            time_seconds: f32, tint_strength: f32, sheen_strength: f32, tint_reach: f32
        })
    let sky = Material(definition).inputs({
        zenith_color = [0.30, 0.54, 0.89], zenith_power = 1.3,
        horizon_color = [0.79, 0.88, 0.98], haze_width = 0.08,
        ground_color = ground, sun_radius = 0.041,
        sun_direction = sun, sun_strength = 1.25,
        glow_color = [1.0, 0.96, 0.86], glow_strength = 0.55,
        sun_color = [1.0, 0.99, 0.96], glow_width = 1.0,
        time_seconds = 0.0, tint_strength = 0.05, sheen_strength = 0.08, tint_reach = 0.6
    })
    return T {
        name = name
        Raycastable.disabled()
        Selectable.off()
        BG { T.scale(160.0, 160.0, 160.0) { R.sphere() { sky } } }
    }
}
