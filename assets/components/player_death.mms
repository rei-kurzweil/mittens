fn noise(value: f32) -> f32 {
    let raw = Math.sin(value * 12.9898 + 78.233) * 43758.5453
    return raw - Math.floor(raw)
}

// The whole burst lasts SECONDS: SMALL quick pops through the first second,
// then a big blast at 1.0 s and a bigger one at 1.3 s, each over by the end.
let SECONDS = 2.0
let SMALL = 11
let SMALL_SPAN = 0.95
let SMALL_LIFE = 0.32
let BIG = [{ at = 1.0 radius = 1.5 life = 0.75 }, { at = 1.3 radius = 2.1 life = 0.7 }]

// One fireball of `radius` (metres) living `life` seconds: it swells (ease
// out) while its glow dies away (ease in), and turns from pale yellow to
// orange part way. Two Transitions do the easing, so it needs only three
// keyframes.
fn fireball(position: vec3, beats_per_second: f32, radius: f32, life: f32) {
    let beats = life * beats_per_second
    let emission = Emissive.on().intensity(22.0) {
        Transition { duration_beats(beats) ease_in_quad() replace_same_target() }
    }
    let sphere = T.scale(radius * 0.15, radius * 0.15, radius * 0.15) {
        Transition { duration_beats(beats) ease_out_cubic() replace_same_target() }
        R.sphere() {
            Material(MaterialDefinition.toon())
            C.rgba(1.0, 0.93, 0.66, 1.0)
            emission
        }
    }
    let root = T.position(position[0], position[1], position[2]) {
        name = "death_fireball"
        Raycastable.disabled()
        sphere
    }
    let clip = Animation.paused().length(beats) {
        Keyframe.at(0.0) {
            sphere.update_transform([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [radius, radius, radius])
            emission.set_intensity(0.0)
        }
        Keyframe.at(beats * 0.35) { sphere.set_color([1.0, 0.62, 0.10, 1.0]) }
        Keyframe.at(beats) { root.remove_subtree() }
    }
    root
    root.attach(clip)
    clip.play()
}

// Stay where the player went down, even if they move to the avatar picker.
export fn player_death(position: vec3, beats_per_second: f32) {
    let events = T {}
    let state = { next = 0 }
    let seed = position[0] * 19.0 + position[1] * 43.0 + position[2] * 31.0
    let duration = SECONDS * beats_per_second
    let schedule = Animation.paused().length(duration) {
        for index in range(SMALL) {
            Keyframe.at(index * SMALL_SPAN / SMALL * beats_per_second) { emit_data(events, "Small") }
        }
        Keyframe.at(BIG[0].at * beats_per_second) { emit_data(events, "Big") }
        Keyframe.at(BIG[1].at * beats_per_second) { emit_data(events, "Big") }
        Keyframe.at(duration) { emit_data(events, "Finish") }
    }
    let sequence = T { name = "arena_player_death" events schedule }
    let big = { next = 0 }
    on(events, "DataEvent", fn(event) {
        if event == "Small" {
            let step = seed + state.next * 3.0
            state.next = state.next + 1
            let angle = 2.0 * Math.pi * noise(step)
            let reach = 0.25 + 0.75 * Math.sqrt(noise(step + 1.0))
            let height = (noise(step + 2.0) - 0.5) * 1.5
            fireball([
                position[0] + Math.cos(angle) * reach,
                position[1] + height,
                position[2] + Math.sin(angle) * reach
            ], beats_per_second, 0.3 + 0.35 * noise(step + 1.5), SMALL_LIFE)
        }
        if event == "Big" {
            let spec = BIG[big.next]
            big.next = big.next + 1
            let step = seed + 100.0 + big.next * 3.0
            fireball([
                position[0] + (noise(step) - 0.5) * 0.6,
                position[1] + (noise(step + 1.0) - 0.3) * 0.5,
                position[2] + (noise(step + 2.0) - 0.5) * 0.6
            ], beats_per_second, spec.radius, spec.life)
        }
        if event == "Finish" { sequence.remove_subtree() }
    })
    sequence
    schedule.play()
}
