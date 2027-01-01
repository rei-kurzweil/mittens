import { f32, str, vec2, vec3 } from "types"
import { anime_surface } from "./materials/anime_surface.mms"
import { ui_unlit_material as unlit_surface } from "./materials/ui_unlit.mms"
import { gaussian_glow_material, glow_point, keep_shared } from "./materials/glow_splat.mms"

// A warning light shaped like an LED: a short cylinder with a round top, on a
// dark collar. Dark red when off, light red with a soft glow when on. It stands
// on its base along local +Y: turn it to put it on a wall or a ceiling.
//
//   let light = ship_light({ name = "pit_light" })
//   light.power(true)     // on or off (it starts off)
//   light.flash(true)     // blink instead of staying lit, while it's on
//
// It is the transform itself, with those methods on it.
//
// Every flashing light blinks together, off one animation that runs only while
// something flashes. It lights its surroundings with a point light of its own.
// For a row of them leave that out (light = false) and give flash_light() one
// TubeLight with a `frequency` instead, a lamp at each: one light for the
// shaders, blinking in time with them.
type ShipLightOptions = {
    name: str
    radius?: f32       // default 0.04 m
    light?: bool       // default true: its own point light
    intensity?: f32    // that light's, fully lit (default 1.6)
    distance?: f32     // and its reach then (default 2.5 m)
}

let OFF: vec3 = [0.20, 0.012, 0.010]
let LIT: vec3 = [1.0, 0.42, 0.36]
let GLOW: vec3 = [1.0, 0.10, 0.06]
let GLOW_ALPHA = 0.8
// The glow's reach, in radii.
let GLOW_REACH = 6.0
let COLLAR: vec3 = [0.10, 0.10, 0.11]
// How far a point light still reaches at its dimmest, of its full distance.
let DIM_REACH = 0.4

// One blink: seconds in, and how lit. Scenes run their clock at 120 BPM.
let BEATS_PER_SECOND = 2.0
let BLINK_SECONDS = 1.5
let BLINK = [[0.0, 0.0], [0.06, 0.35], [0.12, 0.75], [0.18, 1.0], [0.55, 0.8], [0.63, 0.55], [0.71, 0.32], [0.79, 0.15], [0.87, 0.05], [0.95, 0.0]]

let shared = { bulb = null, glow = null, collar = null }
fn materials() -> any {
    if !shared.bulb {
        shared.bulb = keep_shared(unlit_surface())
        shared.glow = keep_shared(gaussian_glow_material(1.0))
        shared.collar = keep_shared(anime_surface())
    }
    return shared
}

// What is flashing: [{ root, show(level) }].
let flasher = { members = [], clip = null, running = false }
fn show_all(level: f32) {
    let gone = false
    for member in flasher.members {
        if member.root.is_alive() { member.show(level) } else { gone = true }
    }
    if gone { keep_members(null) }
}
// Forget `leaving` and whatever no longer exists.
fn keep_members(leaving: any) {
    let kept = []
    for member in flasher.members {
        if member != leaving && member.root.is_alive() { kept.push(member) }
    }
    flasher.members = kept
    if len(kept) == 0 && flasher.running {
        flasher.running = false
        flasher.clip.pause()
    }
}
// Through a function so each keyframe keeps its own level.
fn blink_key(step: f32) -> any {
    return Keyframe.at(BLINK[step][0] * BEATS_PER_SECOND) { show_all(BLINK[step][1]) }
}
fn start_flashing(member: any) {
    for other in flasher.members { if other == member { return } }
    flasher.members.push(member)
    if !flasher.clip {
        let clip = Animation.paused().length(BLINK_SECONDS * BEATS_PER_SECOND) {
            name = "ship_light_blink"
            for step in range(len(BLINK)) { blink_key(step) }
        }
        let holder = T { name = "ship_light_flasher" clip }
        holder
        flasher.clip = clip
    }
    if !flasher.running {
        flasher.running = true
        flasher.clip.loop_anim()
    }
}

// Blink a TubeLight or PointLight along with the ship lights, for as long as
// it exists or until power(false). dim and lit are [intensity, distance].
// Returns { power(on) }.
export fn flash_light(light: any, dim: vec2, lit: vec2) -> any {
    let member = { root = light, show = fn(level: f32) {
        light.set_intensity(dim[0] + (lit[0] - dim[0]) * level)
        light.set_distance(dim[1] + (lit[1] - dim[1]) * level)
    } }
    start_flashing(member)
    return { power = fn(on: bool) {
        if on {
            start_flashing(member)
            return
        }
        keep_members(member)
        light.set_intensity(0.0)
    } }
}

export fn ship_light(options: ShipLightOptions) -> any {
    let radius = 0.04
    let intensity = 1.6
    let distance = 2.5
    if options["radius"] != null { radius = options.radius }
    if options["intensity"] != null { intensity = options.intensity }
    if options["distance"] != null { distance = options.distance }
    let m = materials()
    let collar = radius * 0.4
    let body = radius * 1.5
    let top = collar + body
    let bulb = T {
        m.bulb
        T.position(0.0, collar, 0.0) { R.cylinder(radius, body, 20) { C.rgba(OFF[0], OFF[1], OFF[2], 1.0) } }
        // Its lower half is inside the cylinder.
        T.position(0.0, top, 0.0).scale(radius * 2.0, radius * 2.0, radius * 2.0) {
            R.sphere() { C.rgba(OFF[0], OFF[1], OFF[2], 1.0) }
        }
    }
    let halo = T.position(0.0, top + radius, 0.0) {
        m.glow
        glow_point(radius * GLOW_REACH, [GLOW[0], GLOW[1], GLOW[2], 0.0])
    }
    let root = T {
        name = options.name
        Raycastable.disabled()
        R.cylinder(radius * 1.25, collar, 20) { m.collar C.rgba(COLLAR[0], COLLAR[1], COLLAR[2], 1.0) }
        bulb
        halo
    }
    let lamp = null
    if options["light"] != false {
        lamp = PL.color(GLOW[0], GLOW[1], GLOW[2]).intensity(0.0).distance(distance) { name = options.name + "_point" }
        let lamp_spot = T.position(0.0, top + radius * 2.0, 0.0) { lamp }
        root.attach(lamp_spot)
    }
    let surfaces = bulb.query_all("renderable")
    let glow = halo.query("renderable")
    let state = { on = false, flashing = false }

    // level: 0 dark to 1 fully lit.
    fn show(level: f32) {
        let color = [0.0, 0.0, 0.0, 1.0]
        for i in range(3) { color[i] = OFF[i] + (LIT[i] - OFF[i]) * level }
        for surface in surfaces { surface.set_color(color) }
        glow.set_color([GLOW[0], GLOW[1], GLOW[2], GLOW_ALPHA * level])
        if lamp {
            lamp.set_intensity(intensity * level)
            lamp.set_distance(distance * (DIM_REACH + (1.0 - DIM_REACH) * level))
        }
    }
    let member = { root = root, show = show }
    fn refresh() {
        if state.on && state.flashing {
            start_flashing(member)
            return
        }
        keep_members(member)
        if state.on { show(1.0) } else { show(0.0) }
    }
    root.power = fn(on: bool) {
        if on == state.on { return }
        state.on = on
        refresh()
    }
    root.flash = fn(on: bool) {
        if on == state.flashing { return }
        state.flashing = on
        refresh()
    }
    return root
}
