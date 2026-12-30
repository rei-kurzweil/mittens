import { npc_mitten } from "./npc_mitten/npc_mitten.mms"
import { avatar_model_uri } from "./rooftop_player.mms"
import { truck_loop_driver } from "./truck_loop_driver.mms"

// A friendly NPC who walks to a fleet truck, takes the driver's seat (as a
// script driver) and drives it around a loop of ground points. It carries no
// weapon and fights nobody. Its avatar is tried first and, if its model
// doesn't load within PROBE_SECONDS (a missing optional model, or one that
// fails to import), the fallback is used instead.

let PROBE_SECONDS = 8.0

// Loads the model for choice out of sight under parent, then calls
// ready(true) once it imports, or ready(false) after PROBE_SECONDS. Built-in
// avatars (no model file) are ready at once.
export fn probe_avatar(choice, parent, ready) {
    let uri = avatar_model_uri(choice)
    if !uri {
        ready(true)
        return
    }
    let state = { done = false elapsed = 0.0 tick = null }
    let model = GLTF(uri) { name = "avatar_probe_" + choice }
    let staging = T.position(0.0, -10000.0, 0.0) { model }
    fn finish(ok) {
        if state.done { return }
        state.done = true
        state.tick.remove()
        staging.remove_subtree()
        ready(ok)
    }
    on(model, "GLTFInitialized", fn(event) { finish(true) })
    state.tick = on(world, "FrameTick", fn(event) {
        state.elapsed = state.elapsed + event.dt_sec
        if state.elapsed >= PROBE_SECONDS { finish(false) }
    })
    parent.attach(staging)
}

// options:
//   prefix        names (default "friendly_driver")
//   avatar        tried first (default "miku"); fallback if it won't load
//                 (default "mitten")
//   fleet, slot   a sakura_pickup_fleet and the slot index of the truck to drive
//   position, yaw where the NPC appears (on the ground near that truck)
//   ground_y      the ground's height under the truck (its door)
//   loop          [x, y, z] corners to drive around, in order
//   health_view   optional, as for npc_mitten
//   on_status(text) optional: "Loading miku…", "miku is driving" and so on
// Returns { root, spawn(), remove(), present() }.
export fn friendly_driver(options) {
    let prefix = "friendly_driver"
    if options["prefix"] != null { prefix = options.prefix }
    let avatar = "miku"
    if options["avatar"] != null { avatar = options.avatar }
    let fallback = "mitten"
    if options["fallback"] != null { fallback = options.fallback }
    let state = { target = null loading = false cancelled = false spawns = 0 }
    let root = T { name = prefix }
    let driver = truck_loop_driver(options.loop)
    fn status(text) { if options["on_status"] { options.on_status(text) } }
    // The pickup's driver's seat and door, as for the squad's driver.
    let ride = {
        truck = null chassis = null seat = [-0.33, 0.20, 0.30] door = [-1.95, 0.0, -0.25]
        ground_y = options.ground_y claim_driver = true on_seated = null
    }
    // Seated: drive the loop. Thrown out or getting out: brake.
    ride.on_seated = fn(seated) {
        if seated && ride.truck { driver.start(ride.truck) } else { driver.stop() }
    }
    options.fleet.bind_riders_at(options.slot, {
        spawn = fn(truck, chassis) {
            ride.truck = truck
            ride.chassis = chassis
        }
        retire = fn() {
            driver.stop()
            if state.target { state.target.leave_vehicle() }
            ride.truck = null
            ride.chassis = null
        }
    })
    fn build(choice) {
        state.spawns = state.spawns + 1
        let target = npc_mitten({
            prefix = prefix + "_" + state.spawns avatar = choice use_xr = true use_desktop = false
            position = options.position yaw = options.yaw strafe = 0.0 vehicle = ride
            health_view = options["health_view"]
        })
        root.attach(target.root)
        state.target = target
        status(choice + " is on the way to the truck")
    }
    fn spawn() {
        if state.target || state.loading { return }
        state.loading = true
        status("Loading " + avatar + "…")
        probe_avatar(avatar, root, fn(ok) {
            state.loading = false
            // Removed while loading.
            if state.cancelled {
                state.cancelled = false
                return
            }
            if ok { build(avatar) } else { build(fallback) }
        })
    }
    fn remove() {
        if state.loading {
            state.cancelled = true
            status("No driver")
        }
        if !state.target { return }
        driver.stop()
        state.target.remove()
        state.target = null
        status("No driver")
    }
    return { root = root spawn = spawn remove = remove
        present = fn() { return state.target != null || state.loading } }
}
