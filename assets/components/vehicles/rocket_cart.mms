import { anime_surface, anime_surface_definition } from "../materials/anime_surface.mms"
import { rotate } from "../characters/npc_mitten/util.mms"
import { sta_rocket_ammo } from "../projectiles/sta_rocket_ammo.mms"

let WHEEL_RADIUS = 0.19
let WHEEL_WIDTH = 0.075
let HANDLE = [0.0, 0.91, 0.82]
let GROUND_SAMPLE_INTERVAL = 0.12

fn panel(at, size, color) {
    return T.position(at[0], at[1], at[2]).scale(size[0], size[1], size[2]) {
        R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
    }
}

// A two-wheel ammunition cart facing +Z. It can be dragged by the handle
// or pulled by a character using follow(). The box is above the axle.
export fn rocket_cart(name, count) {
    let paint = [0.29, 0.34, 0.36]
    let aluminium = Material(anime_surface_definition("middle")).inputs({
        rim_color = [0.84, 0.90, 1.0] rim_strength = 0.95 rim_power = 2.4
    })
    let handle = T.position(HANDLE[0], HANDLE[1], HANDLE[2]) {
        name = name + "_handle"
        T.scale(0.49, 0.064, 0.084) {
            R.cube() { anime_surface() C.rgba(0.49, 0.50, 0.52, 1.0) }
        }
        Zone.cube([0.25, 0.075, 0.075]) { Raycastable.drag_only() }
    }
    let wheels = []
    for side in [-1.0, 1.0] {
        let wheel = T.position(side * 0.34, WHEEL_RADIUS, 0.0) {
            name = name + "_wheel_" + side
            T.position(-WHEEL_WIDTH / 2.0, 0.0, 0.0).rotation(0.0, 0.0, -Math.pi / 2.0) {
                R.cylinder(WHEEL_RADIUS, WHEEL_WIDTH, 24) {
                    anime_surface()
                    Texture.from_png("assets/textures/vehicles/tire-tread.png") {}
                    C.rgba(0.64, 0.65, 0.68, 1.0)
                }
            }
            // Off-centre hub detail makes the direction and speed visible.
            T.position(side * (WHEEL_WIDTH / 2.0 + 0.004), 0.075, 0.0).scale(0.012, 0.035, 0.047) {
                R.cube() { C.rgba(0.59, 0.61, 0.65, 1.0) }
            }
        }
        wheels.push(wheel)
    }
    let stock = T { name = name + "_stock" }
    let root = T {
        name = name
        Grabbable {}
        CombineMesh {
            anime_surface()
            panel([0.0, 0.21, -0.12], [0.60, 0.06, 0.74], paint)
            for side in [-1.0, 1.0] {
                panel([side * 0.28, 0.38, -0.12], [0.04, 0.29, 0.74], paint)
                panel([0.0, 0.38, -0.12 + side * 0.35], [0.56, 0.29, 0.04], paint)
            }
        }
        CombineMesh {
            aluminium
            for side in [-1.0, 1.0] {
                T.position(side * 0.21, 0.26, 0.17).rotation(Math.pi / 4.0, 0.0, 0.0) {
                    R.cylinder(0.017, 0.92, 12) { C.rgba(0.23, 0.24, 0.26, 1.0) }
                }
            }
        }
        handle
        stock
        for wheel in wheels { wheel }
    }
    for i in range(count) {
        let round = sta_rocket_ammo(name + "_round_" + i, false)
        let at = T.position((i % 3 - 1) * 0.15, 0.30 + 0.075 * Math.floor(i / 3.0), -0.09)
            .rotation(0.0, Math.pi / 2.0, 0.0) { round }
        round.cart_slot = at
        stock.attach(at)
    }

    let roll = { angle = 0.0 prev = null support_y = null sample_in = 0.0 }
    let held = { grabbed = false }
    fn sample(at, dt, ignore) {
        roll.sample_in = roll.sample_in - dt
        if roll.sample_in > 0.0 { return }
        roll.sample_in = GROUND_SAMPLE_INTERVAL
        let hit = Physics.raycast([at[0], at[1] + 0.45, at[2]], [0.0, -1.0, 0.0], 1.3, ignore)
        roll.support_y = null
        if hit { roll.support_y = hit.point[1] }
    }
    fn spin(at, facing) {
        let old = roll.prev
        roll.prev = at
        if !old || roll.support_y == null || Math.abs(at[1] - roll.support_y) > 0.12 { return }
        let travel = (at[0] - old[0]) * facing[0] + (at[2] - old[2]) * facing[2]
        if Math.abs(travel) < 0.0001 || Math.abs(travel) > 0.8 { return }
        roll.angle = (roll.angle + travel / WHEEL_RADIUS) % (2.0 * Math.pi)
        let s = Math.sin(roll.angle / 2.0)
        let c = Math.cos(roll.angle / 2.0)
        for wheel in wheels { wheel.set_rotation_quat([s, 0.0, 0.0, c], "local") }
    }
    let drag = on(world, "FrameTick", fn(event) {
        if !root.is_alive() { held.listener.remove() return }
        let pose = root.world_trs()
        sample(pose.translation, event.dt_sec, root)
        spin(pose.translation, rotate(pose.rotation_quat_xyzw, [0.0, 0.0, 1.0]))
    })
    held.listener = drag
    drag.bypass(true)
    on(root, "GrabStart", fn(event) {
        if event.target != root { return }
        held.grabbed = true
        roll.prev = null
        roll.sample_in = 0.0
        drag.bypass(false)
    })
    on(root, "GrabEnd", fn(event) {
        if event.target != root { return }
        held.grabbed = false
        roll.prev = null
        drag.bypass(true)
    })
    fn follow(hand, dt, owner) {
        if held.grabbed { return false }
        let pose = root.world_trs()
        let at = pose.translation
        // Use measured motion since the previous update, so a held or
        // stationary cart does not spin from a pull target alone.
        spin(at, rotate(pose.rotation_quat_xyzw, [0.0, 0.0, 1.0]))
        let x = hand[0] - at[0]
        let z = hand[2] - at[2]
        let distance = Math.sqrt(x*x + z*z)
        if distance <= HANDLE[2] + 0.015 { return true }
        let forward = [x / distance, 0.0, z / distance]
        let length = Math.min(distance - HANDLE[2], 2.5 * dt)
        let next = [at[0] + forward[0] * length, at[1], at[2] + forward[2] * length]
        sample(next, dt, owner)
        if roll.support_y != null { next[1] = roll.support_y }
        else { next[1] = hand[1] - HANDLE[1] }
        let yaw = Math.atan2(forward[0], forward[2]) / 2.0
        root.world_trs({ translation = next rotation_quat_xyzw = [0.0, Math.sin(yaw), 0.0, Math.cos(yaw)]
            scale = [1.0, 1.0, 1.0] })
        return true
    }
    fn next_round() {
        for round in stock.query_all("transform") {
            if round["claim_sta_round"] && round.query("#sta_rocket_ammo_zone") { return round }
        }
        return null
    }
    return { root = root handle = handle follow = follow next_round = next_round grabbed = fn() { return held.grabbed }
        dispose = fn() { drag.remove() } }
}
