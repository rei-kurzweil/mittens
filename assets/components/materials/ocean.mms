import { f32, vec3 } from "types"

// Open ocean (assets/shaders/ocean.frag on MaterialBase.wave_grid()): big
// swells that really heave the surface (put it on a tessellated R.grid: the
// base's vertex stage moves its vertices by the same swells) and small
// ripples in the shading only; no reflection capture. The reflected view ray
// sees an analytic sky, a glow round the sun and a sharp glint, which the
// waves break into a sparkling path and a rippled horizon. Fades into the
// horizon colour with distance.
//
// ocean_material(options): sun_direction (toward the sun), sun_color,
// horizon_color and zenith_color (match the sky), water_color, big_height
// (0.45 m) and big_length (34 m) for the swells, small_height (0.05 m) and
// small_length (2.2 m) for the ripples, small_fade (60 m), glint_sharpness
// (900), glint_strength (2.2), glow_strength (0.35), fog_distance (700 m).
// Returns { material (put it on the water's renderable), set_active(on)
// (its waves move only while active: one input write a frame then),
// set_sun(direction, color) }.
export fn ocean_material(options) {
    fn pick(name, fallback) {
        if options && options[name] != null { return options[name] }
        return fallback
    }
    // wave_grid's vertex stage reads the block's first three fields: keep
    // time_seconds, big_height, big_length first.
    let definition = MaterialDefinition(MaterialBase.wave_grid()).fragment("assets/shaders/ocean.frag").inputs({
        time_seconds: f32, big_height: f32, big_length: f32, small_height: f32, small_length: f32,
        small_fade: f32, glint_sharpness: f32, glint_strength: f32, glow_strength: f32, fog_distance: f32,
        sun_direction: vec3, sun_color: vec3, horizon_color: vec3, zenith_color: vec3, water_color: vec3
    })
    let material = Material(definition).inputs({
        time_seconds = 0.0
        big_height = pick("big_height", 0.45) big_length = pick("big_length", 34.0)
        small_height = pick("small_height", 0.05) small_length = pick("small_length", 2.2)
        small_fade = pick("small_fade", 60.0)
        glint_sharpness = pick("glint_sharpness", 900.0) glint_strength = pick("glint_strength", 2.2)
        glow_strength = pick("glow_strength", 0.35) fog_distance = pick("fog_distance", 700.0)
        sun_direction = pick("sun_direction", [0.36, 0.57, 0.74])
        sun_color = pick("sun_color", [1.0, 0.985, 0.95])
        horizon_color = pick("horizon_color", [0.70, 0.82, 0.96])
        zenith_color = pick("zenith_color", [0.24, 0.42, 0.80])
        water_color = pick("water_color", [0.06, 0.20, 0.26])
    })
    let state = { time = 0.0 tick = null }
    fn set_active(on) {
        if on && !state.tick {
            state.tick = on_global("FrameTick", fn(event) {
                state.time = state.time + event.dt_sec
                material.set_input("time_seconds", state.time)
            })
        } else if !on && state.tick {
            state.tick.remove()
            state.tick = null
        }
    }
    fn set_sun(direction, color) {
        material.set_input("sun_direction", direction)
        material.set_input("sun_color", color)
    }
    return { material = material set_active = set_active set_sun = set_sun }
}
