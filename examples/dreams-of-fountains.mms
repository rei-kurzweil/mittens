// dreams-of-fountains.mms
//
// A lathed three-tier fountain in a round pond, in a walled courtyard. The
// pond's water heaves (MaterialBase.wave_grid) and reflects the courtyard
// from a CubeCamera baked once, 1.5 m above the water in front of the
// fountain (not inside it, or the fountain would vanish from its own
// reflection): one texture read a pixel, no extra views per frame, in either
// eye. Box projection lines the walls and pillars up in the reflection.
//
// Nothing gives the fountain, rim, walls or pillars a material, so they use
// the default (legacy) toon shading.
import { f32, vec3, cube } from "types"
import { make_rooftop_player } from "../assets/components/characters/rooftop_player.mms"
import { player_dock } from "../assets/components/ui/player_dock.mms"

// View flags: XR-only by default. Set use_desktop = true (and use_xr = false)
// for the desktop camera instead.
let use_xr = true
let use_desktop = false

RendererSettings { window_visible(use_desktop) window_size(1280, 800) }
BGC.rgba(0.46, 0.62, 0.86, 1.0)
AL.rgb(0.34, 0.33, 0.38)

T.position(3.0, 8.0, 4.0) { DL { intensity(0.9) color(1.0, 0.95, 0.86) } }
T.position(-4.0, 5.0, -3.0) { DL { intensity(0.3) color(0.70, 0.80, 1.0) } }

// Profiles are [radius, height] (R.lathe): a surface faces right of the way
// its profile is walked, so climbing faces out and descending faces in.
let RIM = [[3.2, 0.0], [3.2, 0.35], [3.05, 0.42], [2.9, 0.38], [2.85, 0.0]]
let FOUNTAIN = [
    [0.9, 0.0], [0.85, 0.25], [0.35, 0.35], [0.3, 0.9],                // foot and column
    [1.1, 0.95], [1.15, 1.05], [1.05, 1.1], [0.3, 1.05],               // lower bowl
    [0.22, 1.6], [0.6, 1.65], [0.62, 1.72], [0.55, 1.75], [0.2, 1.72], // upper bowl
    [0.12, 2.1], [0.0, 2.2]                                            // finial
]
let WATER_Y = 0.28
let WATER_RADIUS = 2.9
let PROBE = [0.0, WATER_Y + 1.5, 1.9]
// The courtyard (walls at +-12 m, open sky above 9 m): the box the
// reflection is projected onto.
let BOX_MIN = [-12.0, -0.5, -12.0]
let BOX_MAX = [12.0, 9.0, 12.0]

// A flat profile walked in toward the centre (faces up), in rings, so the
// wave_grid vertex stage has vertices to move.
fn disc(radius, rings) {
    let profile = []
    for i in range(rings + 1) { profile.push([radius * (1.0 - i / rings), 0.0]) }
    return profile
}

fn wall(x, z, width, depth) {
    return T.position(x, 3.0, z).scale(width, 6.0, depth) {
        R.cube() { C.rgba(0.86, 0.78, 0.66, 1.0) }
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
    }
}

// The pond's rim as a ring of invisible blocks, so you walk round the water
// instead of into it.
fn rim_collider(radius, count) {
    let ring = T { name = "pond_rim_collider" }
    let width = 2.0 * Math.pi * radius / count * 1.15
    for i in range(count) {
        let angle = 2.0 * Math.pi * i / count
        ring.attach(T.position(radius * Math.sin(angle), 0.5, radius * Math.cos(angle)).rotation(0.0, angle, 0.0).scale(width, 1.0, 0.4) {
            Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
        })
    }
    return ring
}

fn pillar(x, z, color) {
    return T.position(x, 0.0, z) {
        R.lathe([[0.45, 0.0], [0.45, 0.3], [0.32, 0.4], [0.3, 4.2], [0.42, 4.4], [0.42, 4.6], [0.0, 4.6]], 24) {
            C.rgba(color[0], color[1], color[2], 1.0)
        }
    }
}

export fn fountain_pond() {
    let water = T.position(0.0, WATER_Y, 0.0) { name = "pond_water" }

    // Five faces: seen from above, the water never reflects downward.
    let probe = CubeCamera.size(256).faces("+x -x +y +z -z").near(0.05).far(60.0).exclude(water)

    // wave_grid's vertex stage reads the block's first three fields.
    let definition = MaterialDefinition(MaterialBase.wave_grid()).fragment("assets/shaders/pond-water.frag").inputs({
        time_seconds: f32, big_height: f32, big_length: f32,
        ripple_height: f32, ripple_length: f32, reflection_strength: f32,
        water_color: vec3, probe_position: vec3, box_min: vec3, box_max: vec3,
        environment: cube
    })
    let water_material = Material(definition).inputs({
        time_seconds = 0.0 big_height = 0.012 big_length = 1.3
        ripple_height = 0.003 ripple_length = 0.35 reflection_strength = 0.9
        water_color = [0.04, 0.14, 0.16]
        probe_position = PROBE box_min = BOX_MIN box_max = BOX_MAX
        environment = probe
    })
    // Bound with let before attach (an inline node isn't built until bound).
    let surface = R.lathe(disc(WATER_RADIUS, 24), 64) { water_material C.rgba(1.0, 1.0, 1.0, 1.0) }
    water.attach(surface)

    let root = T {
        name = "fountain_pond"
        R.lathe(disc(14.0, 1), 48) { C.rgba(0.52, 0.56, 0.44, 1.0) }
        T.position(0.0, -0.25, 0.0).scale(28.0, 0.5, 28.0) {
            Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
        }
        rim_collider(3.1, 24)
        T.position(0.0, 0.01, 0.0) { R.lathe(RIM, 64) { C.rgba(0.62, 0.60, 0.56, 1.0) } }
        T.position(0.0, 0.01, 0.0) { R.lathe(FOUNTAIN, 48) { C.rgba(0.80, 0.78, 0.72, 1.0) } }
        water
        T.position(PROBE[0], PROBE[1], PROBE[2]) { probe }
        wall(0.0, -12.0, 24.0, 0.4)
        wall(0.0, 12.0, 24.0, 0.4)
        wall(-12.0, 0.0, 0.4, 24.0)
        wall(12.0, 0.0, 0.4, 24.0)
        pillar(-7.0, -7.0, [0.80, 0.42, 0.36])
        pillar(7.0, -7.0, [0.36, 0.56, 0.80])
        pillar(-7.0, 7.0, [0.44, 0.72, 0.42])
        pillar(7.0, 7.0, [0.86, 0.74, 0.34])
    }

    // The waves move (one input write a frame). The cube bakes once, a
    // moment after load so every mesh has reached the GPU; bake again
    // whenever the courtyard changes.
    let state = { time = 0.0 baked = false }
    on_global("FrameTick", fn(event) {
        state.time = state.time + event.dt_sec
        water_material.set_input("time_seconds", state.time)
        if !state.baked && state.time > 0.5 {
            state.baked = true
            probe.bake()
        }
    })
    on(probe, "CaptureReady", fn(event) { print("[fountain] cube baked") })
    return { root = root probe = probe }
}

let pond = fountain_pond()
pond.root

// You: a Mitten (voice drives the mouth), spawned 8 m back from the
// fountain, facing it.
let microphone = AudioInput {}
let voice_level = Amplitude.rolling_window(0.080).highpass(120.0).highpass_resonance(0.707).from(microphone) {}
let mouth_tuning = { center_rms = 0.0475 range_rms = 0.085 amount = 1.0 }
let local = make_rooftop_player({
    prefix = "local" local_player = true avatar = "mitten" use_xr = use_xr use_desktop = use_desktop
    camera_far = 80.0 voice_level = voice_level mouth_tuning = mouth_tuning
})
let spawn = [0.0, 0.0, 8.0]
local.root.update_transform(spawn)
if use_desktop && !use_xr {
    I.speed(2.0) {
        name = "local_desktop_locomotion"
        InputTransformMode.forward_z() { fps_rotation() roll_axis_y() }
        local.root
    }
} else { local.locomotion }
if use_xr { XR.on() } else { XR.off() }
if use_desktop {
    on_global("KeyUp", fn(event) { if event.code == "KeyV" { local.toggle_camera_view() } })
}
if use_xr {
    on_global("XrButtonDown", fn(event) { if event.control == "ButtonY" { local.toggle_camera_view() } })
}

// The Panels dock by the spawn: avatar, mirror, input, humanoid (height and
// floor), graphics and network.
let panels = player_dock({
    prefix = "fountain" at = spawn yaw = 0.0 local = local use_xr = use_xr use_desktop = use_desktop
    choices = [{ id = "mitten" label = "Mitten" }, { id = "lumae" label = "Lumae" },
        { id = "miku" label = "Miku" }, { id = "succubus" label = "Succubus" }]
})
panels.root
