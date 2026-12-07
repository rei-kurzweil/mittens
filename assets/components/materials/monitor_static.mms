import { f32 } from "types"

export fn monitor_static_material() {
    let definition = MaterialDefinition(MaterialBase())
        .fragment("assets/shaders/monitor-static.frag")
        .inputs({ time_seconds: f32 })
    return Material(definition).inputs({ time_seconds = 0.0 })
}
