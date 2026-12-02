// WIP: a hand-held plasma rifle that fires plasma bolts
// (projectiles/plasma_bolt.mms): fully automatic, SHOTS_PER_SECOND while the
// trigger (Space on desktop) is held. The first shot of a burst goes where
// it's aimed; later ones scatter within a cone that widens to MAX_SPREAD,
// and releasing the trigger resets it. Unlimited charge for now. Until
// plasma_rifle.glb lands it is the machine pistol model (placed as
// ship_machine_pistol places it) with a white anime-shaded box over its top,
// a barrel at its muzzle wound with a glowing translucent coil, and a soft
// gaussian glow around the coil.
//
// Like the STA launcher's grip: the tool frame faces -Z, the grip turns it
// into the hand. With options.socket (and weapon_id, rank, mounts?) the grip
// and the bolts' impacts are shared with the peer; the peer sees the hits,
// not the bolt's flight. Forward triggers with ship_input(kind, event) from
// ship_input_controller, as for the other weapons.
import { f32, str, vec3 } from "types"
import { launch_plasma_bolt, apply_plasma_impact } from "../projectiles/plasma_bolt.mms"
import { shared_grabbable } from "../network/shared_grabbable.mms"
import { shared_impact } from "../network/shared_impact.mms"
import { ship_environment_material } from "../materials/ship_anime_materials.mms"
import { plasma_muzzle_flash } from "./plasma_muzzle_flash.mms"
import { emissive_surface } from "../materials/emissive_surface.mms"
import { gaussian_glow_material, glow_line, keep_shared } from "../materials/glow_splat.mms"

let SHOTS_PER_SECOND = 7.0
let FIRE_INTERVAL = 1.0 / SHOTS_PER_SECOND
// Half-angle of the scatter cone (radians): from the second shot of a burst,
// widening over SPREAD_SHOTS shots.
let MIN_SPREAD = 0.018
let MAX_SPREAD = 0.045
let SPREAD_SHOTS = 4.0
// The tool frame is the grip's (forward -Z, up +Y). The machine pistol
// model sits as in ship_machine_pistol: its muzzle is at PISTOL_MUZZLE.
let PISTOL_SCALE = 0.085
let PISTOL_MUZZLE = [0.0, 1.048425 * 0.085, 0.05 - 3.342659 * 0.085 - 0.015]
let BARREL_LENGTH = 0.12
let BARREL_RADIUS = 0.016
let COIL_RADIUS = 0.03
let COIL_TUBE = 0.006
let COIL_TURNS = 5.0
// Bolts leave from the end of the barrel.
let MUZZLE = [PISTOL_MUZZLE[0], PISTOL_MUZZLE[1], PISTOL_MUZZLE[2] - BARREL_LENGTH - 0.01]
let COIL_COLOR = [0.4, 0.95, 1.0]
let SIGHT_COLOR = [0.16, 0.17, 0.2]

let shared = { glow = null }
fn coil_glow_material(): any {
    if !shared.glow { shared.glow = keep_shared(gaussian_glow_material(1.4)) }
    return shared.glow
}

fn noise(value: f32): f32 {
    let raw = Math.sin(value * 12.9898 + 78.233) * 43758.5453
    return raw - Math.floor(raw)
}

fn quat_mul(a: any, b: any): any {
    return [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

// The muzzle pose turned by up to `spread` radians off its -Z axis, in a
// random direction (uniform over the cone's disc).
fn scatter(pose: any, spread: f32, seed: f32): any {
    let heading = noise(seed) * 2.0 * Math.pi
    let angle = Math.sqrt(noise(seed + 7.31)) * spread
    // Tilt about an axis across the barrel (in the muzzle's XY plane).
    let half = angle * 0.5
    let s = Math.sin(half)
    let tilt = [Math.cos(heading) * s, Math.sin(heading) * s, 0.0, Math.cos(half)]
    return { translation = pose.translation rotation_quat_xyzw = quat_mul(pose.rotation_quat_xyzw, tilt) }
}

// options: socket, weapon_id, rank, mounts, can_fire(user), on_hit(hit),
// left_pointer, right_pointer, user (selectors, as for the launchers),
// opaque_bucket (as for the pistols).
// Returns { root, grip } and, with a socket, bind_pointer, connect and
// disconnect.
export fn plasma_rifle(label: str, options: any): any {
    let can_fire = options["can_fire"]
    let impacts = null
    if options["socket"] {
        impacts = shared_impact({ socket = options.socket name = options.weapon_id + ".plasma" apply = apply_plasma_impact })
    }
    let flash = plasma_muzzle_flash({ name = label })
    let flash_root = flash.root
    let muzzle = T.position(MUZZLE[0], MUZZLE[1], MUZZLE[2]) { name = label + "_muzzle" flash_root }
    let tool = T {
        name = label + "_tool"
        Raycastable.disabled()
        muzzle
    }
    let bucket = options["opaque_bucket"]
    let glow = coil_glow_material()
    let model = T {
        name = label + "_model"
        Raycastable.disabled()
        T.position(0.0, 0.0, 0.05).rotation(0.0, Math.pi, 0.0).scale(PISTOL_SCALE, PISTOL_SCALE, PISTOL_SCALE) {
            GLTF.new("assets/models/sakura-machine-pistol.glb") { name = label + "_pistol" ship_environment_material(bucket) }
        }
        // White anime-shaded box over the top: narrow, tall, long. Its front
        // stops just short of the coil.
        T.position(0.0, 0.13, -0.05).scale(0.05, 0.07, 0.36) {
            name = label + "_top_cover"
            R.cube() { Material(MaterialDefinition.anime()) C.rgba(0.95, 0.95, 0.97, 1.0) }
        }
        // Iron sights on the cover's top (y 0.165), dark against the white:
        // a front post at its front end, and mid-cover a rear sight of a
        // base block with two ears. The post's top is level with the ears'
        // tops and sits centred in the gap between them.
        T.position(0.0, 0.177, -0.215).scale(0.008, 0.024, 0.01) {
            name = label + "_front_sight"
            R.cube() { Material(MaterialDefinition.anime()) C.rgba(SIGHT_COLOR[0], SIGHT_COLOR[1], SIGHT_COLOR[2], 1.0) }
        }
        T.position(0.0, 0.169, -0.05).scale(0.04, 0.008, 0.015) {
            name = label + "_rear_sight_base"
            R.cube() { Material(MaterialDefinition.anime()) C.rgba(SIGHT_COLOR[0], SIGHT_COLOR[1], SIGHT_COLOR[2], 1.0) }
        }
        T.position(-0.012, 0.181, -0.05).scale(0.008, 0.016, 0.015) {
            name = label + "_rear_sight_left"
            R.cube() { Material(MaterialDefinition.anime()) C.rgba(SIGHT_COLOR[0], SIGHT_COLOR[1], SIGHT_COLOR[2], 1.0) }
        }
        T.position(0.012, 0.181, -0.05).scale(0.008, 0.016, 0.015) {
            name = label + "_rear_sight_right"
            R.cube() { Material(MaterialDefinition.anime()) C.rgba(SIGHT_COLOR[0], SIGHT_COLOR[1], SIGHT_COLOR[2], 1.0) }
        }
        // From the muzzle forward. Cylinders and helices rise along +Y from
        // their base; turning -90 degrees about X lays them along -Z.
        T.position(PISTOL_MUZZLE[0], PISTOL_MUZZLE[1], PISTOL_MUZZLE[2]).rotation(-Math.pi / 2.0, 0.0, 0.0) {
            name = label + "_barrel"
            R.cylinder(BARREL_RADIUS, BARREL_LENGTH, 16) { Material(MaterialDefinition.anime()) C.rgba(0.85, 0.87, 0.9, 1.0) }
            R.helix_tube(COIL_RADIUS, COIL_TUBE, BARREL_LENGTH, 0.0, COIL_TURNS * 2.0 * Math.pi, 120, 8) {
                name = label + "_coil"
                emissive_surface()
                C.rgba(COIL_COLOR[0], COIL_COLOR[1], COIL_COLOR[2], 0.6)
                EM.on().intensity(2.5)
            }
        }
        // A soft glow round the coil, 2-3 times its size, longer along the
        // barrel (a gaussian segment turned to face the viewer).
        T.position(PISTOL_MUZZLE[0], PISTOL_MUZZLE[1], PISTOL_MUZZLE[2] - BARREL_LENGTH * 0.5)
            .rotation(0.0, Math.pi / 2.0, 0.0) {
            name = label + "_coil_glow"
            glow
            glow_line(BARREL_LENGTH, COIL_RADIUS * 3.0, [COIL_COLOR[0], COIL_COLOR[1], COIL_COLOR[2], 0.8])
        }
    }
    let grip = T.rotation_quat(0.5, -0.5, -0.5, 0.5) {
        name = label + "_grip"
        Selectable.off()
        Grabbable.to_hand(true).hand_offset([0.0, 0.0, -0.105]) {}
        T.scale(0.16, 0.16, 0.3) {
            Zone.cube([0.5, 0.5, 0.5]) { Raycastable.enabled() }
        }
        tool
        model
    }
    // One weapon fits on each thigh slot (avatar_equipment.mms).
    grip.equipment_kind = "weapon"

    // since: seconds since the last shot, counted only while the clock runs
    // (trigger held, or cooling down after release); cooled once it reaches
    // FIRE_INTERVAL. shots: bolts in the current burst.
    let state = { trigger_held = false user = null since = 0.0 cooled = true shots = 0 fired = 0
        clock = null pointer = null hand = "" grab = null }

    fn fire(user: any) {
        if can_fire && !can_fire(user) { return }
        if state.grab && state.grab.state.owner != options.rank { return }
        let pose = muzzle.world_trs()
        if state.shots > 0 {
            let ramp = state.shots / SPREAD_SHOTS
            if ramp > 1.0 { ramp = 1.0 }
            pose = scatter(pose, MIN_SPREAD + (MAX_SPREAD - MIN_SPREAD) * ramp, state.fired * 1.618 + 0.5)
        }
        flash.play()
        state.shots = state.shots + 1
        state.fired = state.fired + 1
        let impact = null
        if impacts { impact = fn(point, amount) { impacts.hit(point, amount) } }
        launch_plasma_bolt({ pose = pose impact = impact on_hit = options["on_hit"]
            source_tool = tool source_user = user })
    }
    fn shoot() {
        state.since = 0.0
        state.cooled = false
        state.clock.bypass(false)
        fire(state.user)
    }
    // Runs only while held or cooling down, so an idle rifle costs nothing.
    state.clock = on(world, "FrameTick", fn(event) {
        state.since = state.since + event.dt_sec
        if state.since < FIRE_INTERVAL { return }
        if state.trigger_held {
            // Carry the remainder so the rate holds at 7/s across frames,
            // but never queue more than one shot after a hitch.
            let carry = state.since - FIRE_INTERVAL
            if carry > FIRE_INTERVAL { carry = 0.0 }
            shoot()
            state.since = carry
        } else {
            state.cooled = true
            state.clock.bypass(true)
        }
    })
    state.clock.bypass(true)

    fn use_start(user: any) {
        if state.trigger_held { return }
        state.trigger_held = true
        state.user = user
        state.shots = 0
        // A tap during the cooldown fires when it ends (the clock is running).
        if state.cooled { shoot() }
    }
    fn use_end() {
        state.trigger_held = false
        state.shots = 0
    }

    on(grip, "GrabStart", fn(event) {
        if event.target != grip { return }
        state.pointer = event.pointer
        state.hand = "Desktop"
        if options["left_pointer"] != null && event.pointer == query(options.left_pointer) { state.hand = "Left" }
        if options["right_pointer"] != null && event.pointer == query(options.right_pointer) { state.hand = "Right" }
    })
    on(grip, "GrabEnd", fn(event) {
        if event.target == grip && state.pointer == event.pointer {
            state.pointer = null
            use_end()
        }
    })
    grip.ship_input = fn(kind, event) {
        if !state.pointer { return }
        if kind == "XrButtonDown" || kind == "XrButtonUp" {
            if event.hand != state.hand || (event.control != "LeftTrigger" && event.control != "RightTrigger") { return }
            let user = state.pointer
            if options["user"] != null { user = query(options.user) }
            if kind == "XrButtonDown" { use_start(user) } else { use_end() }
        } else if state.hand == "Desktop" && event.code == "Space" {
            if kind == "KeyDown" { use_start(state.pointer) } else { use_end() }
        }
    }

    if !options["socket"] { return { root = grip grip = grip } }
    let grab = shared_grabbable({ socket = options.socket name = options.weapon_id + ".grip" target = grip
        rank = options.rank mounts = options["mounts"] })
    state.grab = grab
    fn connect(group: any, address: str) {
        grab.connect(group, address)
        impacts.connect(group, address)
    }
    fn disconnect() {
        use_end()
        grab.disconnect()
        impacts.disconnect()
    }
    return { root = grab.root grip = grip bind_pointer = grab.bind_pointer connect = connect disconnect = disconnect }
}
