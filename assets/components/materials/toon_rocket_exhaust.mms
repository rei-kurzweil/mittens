import { f32, vec3 } from "types"

// Apply to a translucent capsule with UV y=0 at the rocket's nozzle.
// Each rocket needs its own instance because launch_origin/flight_direction
// are per shot; the compiled definition is shared through module caching.
let definition = MaterialDefinition(MaterialBase())
    .fragment("assets/shaders/toon-rocket-exhaust.frag")
    .inputs({
        launch_origin: vec3
        flight_direction: vec3
        light_color: vec3
        shadow_color: vec3
        wave_frequency: f32
        wave_amplitude: f32
        trail_length: f32
        trail_radius: f32
        tail_width_scale: f32
        flame_length: f32
        drift: f32
    })

export fn toon_rocket_exhaust(launch_origin, flight_direction, trail_length, trail_radius, tail_width_scale, flame_length, drift) {
    if tail_width_scale == null { tail_width_scale = 1.0 }
    if flame_length == null { flame_length = 0.0 }
    // 1: the rocket leaves its launch line (fired from a moving vehicle).
    if drift == null { drift = 0.0 }
    return Material(definition).inputs({
        launch_origin = launch_origin
        flight_direction = flight_direction
        light_color = [0.72, 0.73, 0.74]
        shadow_color = [0.49, 0.50, 0.52]
        wave_frequency = 7.0
        wave_amplitude = 0.08
        trail_length = trail_length
        trail_radius = trail_radius
        tail_width_scale = tail_width_scale
        flame_length = flame_length
        drift = drift
    })
}
