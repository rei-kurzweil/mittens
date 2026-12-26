import { f32, vec3 } from "types"
import { emissive_surface } from "../materials/emissive_surface.mms"
import { glow_burst } from "../materials/glow_burst.mms"
import { explosion_sound } from "../explosion_sound.mms"

let burst_duration = 0.5
let outer_delay = 0.4
let outer_opacity = 2.0 / 3.0
let inner_material = MaterialDefinition.toon()

fn burst_size(progress) {
    let remaining = 1.0 - progress
    return 1.5 - (1.5 - 0.04) * remaining * remaining
}

fn outer_burst() {
    return T.scale(0.16, 0.16, 0.08) {
        name = "rocket_explosion_outer"
        R.sphere() {
            emissive_surface()
            C.rgba(1.0, 1.0, 1.0, outer_opacity)
            Emissive.on().intensity(1.0)
        }
    }
}

// Explosions come from a small pool built once and mounted in the scene:
// each blast takes the next instance in turn (the oldest when all are busy),
// moves it to the blast, restarts its timer and replays its spark clip,
// instead of building and removing a new tree per rocket. An idle
// instance's frame handler is bypassed, so it costs nothing between blasts.
let POOL_SIZE = 4
let pool = { instances = [] next = 0 }

fn explosion_instance(index) {
    let inner = T.scale(0.0, 0.0, 0.0) {
        name = "rocket_explosion_inner"
        R.sphere() {
            Material(inner_material)
            C.rgba(1.0, 0.65, 0.12, 0.75)
            Emissive.on().intensity(5.0)
        }
    }
    let outer = outer_burst()
    // Sparks: 16 gaussian rays flying out in random directions.
    let sparks = glow_burst({
        name = "rocket_explosion_sparks_" + index color = [1.0, 0.72, 0.32] intensity = 2.5
        count = 16 start = 0.3 end = 3.0 length = 0.35 radius = 0.05 stretch = 2.5 seconds = 0.45
        seed = index * 7.0
    })
    let sparks_root = sparks.root
    let root = T {
        name = "rocket_explosion"
        Raycastable.disabled()
        inner
        outer
        sparks_root
    }
    root
    let state = { elapsed = 0.0 tick = null }
    fn hide() {
        inner.update_transform([0, 0, 0], [0, 0, 0], [0, 0, 0])
        outer.update_transform([0, 0, 0], [0, 0, 0], [0, 0, 0])
    }
    hide()
    // The effect lasts in seconds even in scenes with a different animation tempo.
    state.tick = on(world, "FrameTick", fn(event) {
        state.elapsed = state.elapsed + event.dt_sec
        if state.elapsed >= outer_delay + burst_duration {
            hide()
            state.tick.bypass(true)
            return
        }
        if state.elapsed < burst_duration {
            let size = burst_size(state.elapsed / burst_duration)
            inner.update_transform([0, 0, 0], [0, 0, 0], [size, size, size])
        } else {
            inner.update_transform([0, 0, 0], [0, 0, 0], [0, 0, 0])
        }
        if state.elapsed < outer_delay { return }
        let progress = (state.elapsed - outer_delay) / burst_duration
        let size = burst_size(progress)
        let blue = 1.0 - Math.clamp(2.0 * progress, 0.0, 1.0)
        let brightness = 1.0 - Math.clamp(2.0 * progress - 1.0, 0.0, 1.0)
        outer.update_transform([0, 0, 0], [0, 0, 0], [4.0 * size, 4.0 * size, 2.0 * size])
        outer.set_color([brightness, brightness, blue, outer_opacity * (1.0 - progress)])
    })
    state.tick.bypass(true)
    fn play(position, rotation, scale) {
        root.world_trs({ translation = position rotation_quat_xyzw = rotation scale = [scale, scale, scale] })
        state.elapsed = 0.0
        let size = burst_size(0.0)
        inner.update_transform([0, 0, 0], [0, 0, 0], [size, size, size])
        outer.update_transform([0, 0, 0], [0, 0, 0], [0, 0, 0])
        sparks.play()
        state.tick.bypass(false)
    }
    return { play = play }
}

export fn rocket_explosion(position, rotation) {
    scaled_rocket_explosion(position, rotation, 1.0)
}

export fn scaled_rocket_explosion(position, rotation, scale) {
    if !rotation { rotation = [0.0, 0.0, 0.0, 1.0] }
    let index = pool.next
    pool.next = (pool.next + 1) % POOL_SIZE
    // The pool grows on first use, in order, up to POOL_SIZE.
    if index >= len(pool.instances) { pool.instances.push(explosion_instance(index)) }
    pool.instances[index].play(position, rotation, scale)
    explosion_sound(position)
}

// An STA round's damage: by flight, or when a loose or worn round is shot.
// Both variants hit alike for now; fast rounds differ only in acceleration.
export fn sta_rocket_damage(fast) {
    return 9.6
}

let CUT_REACH = 3.0

// Rockets in flight (rocket.mms's root.flight), which a blast within its cut
// sets off too.
// source: whose blast is going off, while one from a launcher is: its own
// other rockets fly on, so a burst's first hit doesn't end the rest.
let flights = { list = [] known = false source = null }
export fn track_flight(flight: any) { flights.list.push(flight) }
export fn blast_from(source: any, blast: any) {
    let known = flights.known
    let previous = flights.source
    flights.known = true
    flights.source = source
    blast()
    flights.known = known
    flights.source = previous
}
fn set_off_flights(point: vec3) {
    if len(flights.list) == 0 { return }
    let flying = []
    let caught = []
    for flight in flights.list {
        if !flight.flying() { continue }
        flying.push(flight)
        if !flight.armed() || (flights.known && flight.source == flights.source) { continue }
        let at = flight.flight_point()
        let dx = at[0] - point[0]
        let dy = at[1] - point[1]
        let dz = at[2] - point[2]
        if dx * dx + dy * dy + dz * dz <= CUT_REACH * CUT_REACH { caught.push(flight) }
    }
    flights.list = flying
    for flight in caught { flight.shoot_down() }
}

// The cut reaches 3 m; the blast pushes debris and Blastable bodies out
// to 12 m (the outer blast ring), at up to 9 m/s and 8 rad/s.
export fn rocket_blast(point: vec3, amount: f32, rotation: any) {
    Damage.at(point[0], point[1], point[2], CUT_REACH, amount).blast(12.0, 9.0, 8.0)
    rocket_explosion(point, rotation)
    set_off_flights(point)
}
