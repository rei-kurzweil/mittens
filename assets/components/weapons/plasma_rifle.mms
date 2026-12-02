// WIP: a hand-held plasma rifle that fires plasma bolts
// (projectiles/plasma_bolt.mms): one per trigger pull (Space on desktop), at
// most one per COOLDOWN_SECONDS. Unlimited charge for now. Until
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
import { emissive_surface } from "../materials/emissive_surface.mms"
import { gaussian_glow_material, glow_line, keep_shared } from "../materials/glow_splat.mms"

let COOLDOWN_SECONDS = 0.22
let BEATS_PER_SECOND = 2.0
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

let shared = { glow = null }
fn coil_glow_material(): any {
    if !shared.glow { shared.glow = keep_shared(gaussian_glow_material(1.4)) }
    return shared.glow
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
    let muzzle = T.position(MUZZLE[0], MUZZLE[1], MUZZLE[2]) { name = label + "_muzzle" }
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
        // White anime-shaded box over the whole top: narrow, tall, long.
        T.position(0.0, 0.13, -0.10).scale(0.05, 0.07, 0.36) {
            name = label + "_top_cover"
            R.cube() { Material(MaterialDefinition.anime()) C.rgba(0.95, 0.95, 0.97, 1.0) }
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

    let state = { ready = true trigger_held = false pointer = null hand = "" grab = null }
    let events = T {}
    let cooldown = Animation.paused().length(COOLDOWN_SECONDS * BEATS_PER_SECOND) {
        name = label + "_cooldown"
        Keyframe.at(0.0) {}
        Keyframe.at(COOLDOWN_SECONDS * BEATS_PER_SECOND) { state.ready = true }
    }
    tool.attach(events)
    tool.attach(cooldown)

    fn fire(user: any) {
        if !state.ready || (can_fire && !can_fire(user)) { return }
        if state.grab && state.grab.state.owner != options.rank { return }
        state.ready = false
        cooldown.play()
        let impact = null
        if impacts { impact = fn(point, amount) { impacts.hit(point, amount) } }
        launch_plasma_bolt({ pose = muzzle.world_trs() impact = impact on_hit = options["on_hit"]
            source_tool = tool source_user = user })
    }
    fn use_start(user: any) {
        if state.trigger_held { return }
        state.trigger_held = true
        fire(user)
    }
    fn use_end() { state.trigger_held = false }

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
