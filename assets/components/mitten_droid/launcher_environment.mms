import { vec3 } from "types"
import { launcher_clouds } from "./launcher_clouds.mms"
import { lilac_night_sky } from "../backgrounds/lilac_night_sky.mms"

let SUN_DIRECTION = [-0.43, 0.20, -0.88]
let MOON_DIRECTION = [0.46, 0.49, -0.74]
let dawn_definition = MaterialDefinition(MaterialBase()).fragment("assets/shaders/launcher-dawn.frag")
    .inputs({ sun_direction: vec3 })

fn dawn_sky() {
    let material = Material(dawn_definition).inputs({ sun_direction = SUN_DIRECTION })
    return BG {
        name = "launcher_dawn_sky"
        Raycastable.disabled()
        Selectable.off()
        T.scale(150.0, 150.0, 150.0) { R.sphere() { material } }
    }
}

let themes = [
    { id = "light" label = "Light" sky = dawn_sky
        ambient = [0.40, 0.34, 0.38] key_color = [1.0, 0.88, 0.67] key_intensity = 1.35
        direction = SUN_DIRECTION clouds = [1.0, 0.99, 0.96] },
    { id = "dark" label = "Dark" sky = fn() { return lilac_night_sky({ moon_direction = MOON_DIRECTION }) }
        ambient = [0.16, 0.17, 0.32] key_color = [0.59, 0.70, 1.0] key_intensity = 0.72
        direction = MOON_DIRECTION clouds = [0.46, 0.50, 0.72] },
]

fn sky_layer(theme) {
    return T {
        name = "launcher_sky_" + theme.id
        theme.sky()
    }
}

export fn launcher_environment(initial_id) {
    let initial = themes[0]
    for theme in themes { if theme.id == initial_id { initial = theme } }
    let sky = sky_layer(initial)
    let clouds = launcher_clouds(initial.clouds)
    let ambient = AL.rgb(initial.ambient[0], initial.ambient[1], initial.ambient[2]) {
        name = "launcher_ambient_light"
    }
    let key = DL.color(initial.key_color[0], initial.key_color[1], initial.key_color[2])
        .intensity(initial.key_intensity) { name = "launcher_key_light" }
    let key_position = T.position(initial.direction[0], initial.direction[1], initial.direction[2]) { key }
    let root = T {
        name = "launcher_environment"
        ambient key_position sky
        clouds.root
    }
    let current = { id = initial.id }
    let skies = {}
    skies[initial.id] = sky

    fn apply(id) {
        if id == current.id { return false }
        for theme in themes {
            if theme.id != id { continue }
            skies[current.id].set_rendered(false)
            let next_sky = skies[id]
            if next_sky {
                next_sky.set_rendered(true)
            } else {
                next_sky = sky_layer(theme)
                root.attach(next_sky)
                skies[id] = next_sky
            }
            ambient.set_rgb(theme.ambient[0], theme.ambient[1], theme.ambient[2])
            key.set_rgb(theme.key_color[0], theme.key_color[1], theme.key_color[2])
            key.set_intensity(theme.key_intensity)
            key_position.update_transform(theme.direction)
            clouds.material.set_input("tint", theme.clouds)
            current.id = id
            return true
        }
        return false
    }

    return { root = root themes = themes current = fn() { return current.id } apply = apply }
}
