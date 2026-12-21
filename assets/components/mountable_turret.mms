// A turret on a standing disc: a post rises 1.25 m from one end of the disc
// to a mount that turns about two hinges, yaw on the post and pitch in the
// yoke. The mount carries a gun (an STA rocket launcher; with
// options.gun = "plasma" a plasma cannon (weapons/plasma_cannon.mms) at
// PLASMA_SCALE; with options.gun = "machine" a machine gun: the machine
// pistol's laser on full auto, MACHINE_SHOTS_PER_SECOND, the pistol model at
// MACHINE_SCALE), two handles and a plate under the gun.
//
// The yaw hinge is steered: a grab on the pitch hinge turns both, so:
//   - the handles hang on the pitch hinge behind the gun (spade grips):
//     one hand on either aims it, swinging to traverse and lifting or
//     pressing to elevate, with no roll and no sliding;
//   - the plate rides the pitch hinge with the gun and aims the same way;
//   - the launcher's breech opens as usual for reloading with STA rounds
//     (the plasma cannon needs no reloading but still overheats; the
//     machine gun is fed from its mount and never runs dry).
// A trigger (or Space on desktop) fires while that hand holds a handle.
//
// Frame: the disc's centre on the floor, the post at -Z, the gun firing
// along -Z over the post, the gunner standing on the +Z half facing -Z.
//
// With options.socket and options.channel each hinge's local pose is
// published while this peer holds its grip and received otherwise, and the
// launcher's impacts are shared. Chambered ammo is not synced.
import { sta_rocket_launcher } from "./sta-rocket-launcher.mms"
import { plasma_cannon, PLASMA_CANNON_AXIS } from "./weapons/plasma_cannon.mms"
import { machine_pistol } from "./machine-pistol.mms"
import { apply_machine_pistol_impact, machine_pistol_facing } from "./weapons/ship_machine_pistol.mms"
import { shared_impact } from "./network/shared_impact.mms"
import { ship_environment_material } from "./materials/ship_anime_materials.mms"
import { sta_rocket_ammo } from "./projectiles/sta_rocket_ammo.mms"
import { f32, str, vec3, vec4 } from "types"

let pose_type = { translation: vec3, rotation_quat_xyzw: vec4, scale: vec3 }

let disc_radius = 0.55
let disc_thickness = 0.05
let post_radius = 0.06
let post_height = 1.25
// The post's centre, from the disc's centre toward -Z.
let post_offset = 0.40
// The pitch axis above the top of the post.
let pitch_height = 0.18

let steel = [0.30, 0.32, 0.35]
let dark_steel = [0.17, 0.18, 0.20]
let grip_black = [0.08, 0.08, 0.09]
// The plasma cannon, larger than the hand-held rifle.
let PLASMA_SCALE = 1.6
// The machine gun: the hand-held pistol's model (0.085) scaled up, its
// barrel axis 1.048425 model units above the model's origin and its muzzle
// 3.342659 in front. Machine guns keep the original shot sound for now.
let MACHINE_SCALE = 0.085 * 1.8
let MACHINE_AXIS = 1.048425
let MACHINE_MUZZLE = 3.342659
// 10 until 2026-12-10, then 10% faster.
let MACHINE_SHOTS_PER_SECOND = 11.0
// How far ahead of the muzzle each shot's ray starts.
let MACHINE_RAY_START = 0.25
// Each hit lands this many times as hard as a pistol's: on walls, health
// and shields (the hit's damage_scale, see laser_damage_scale).
export let MACHINE_DAMAGE_SCALE: f32 = 1.5
let MACHINE_SOUND = "assets/audio/tool/machine_pistol.wav"
let MACHINE_SAMPLE_SECONDS = 0.414

// v turned by the inverse of the unit quaternion q ([x, y, z, w]).
fn unrotate(q: vec4, v: vec3) -> vec3 {
    let x = -q[0]
    let y = -q[1]
    let z = -q[2]
    let w = q[3]
    let tx = 2.0 * (y * v[2] - z * v[1])
    let ty = 2.0 * (z * v[0] - x * v[2])
    let tz = 2.0 * (x * v[1] - y * v[0])
    return [v[0] + w * tx + (y * tz - z * ty), v[1] + w * ty + (z * tx - x * tz), v[2] + w * tz + (x * ty - y * tx)]
}

fn part(position: vec3, size: vec3, color: vec3) -> any {
    return T.position(position[0], position[1], position[2]).scale(size[0], size[1], size[2]) {
        R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
    }
}

fn cylinder(position: vec3, radius: f32, height: f32, color: vec3) -> any {
    return T.position(position[0], position[1], position[2]) {
        R.cylinder(radius, height, 24) { C.rgba(color[0], color[1], color[2], 1.0) }
    }
}

// A grip on the pitch hinge, below and behind its axis. Its node is the
// grab target, so it stays unscaled.
fn handle(side: f32) -> any {
    return T.position(side * 0.2, 0.02 - pitch_height, 0.32) {
        Grabbable {}
        cylinder([0.0, -0.075, 0.0], 0.019, 0.15, grip_black)
    }
}

// Solid footing for standing on the disc: two overlapping squares make an
// octagon. Attach it to the collision context the riders use.
export fn turret_footing(label: str) -> any {
    // The side of a square whose corners reach the rim, cut to an octagon.
    let side = 2.0 * disc_radius * 0.924
    return T {
        name = label + "_footing"
        for angle in [0.0, Math.pi / 4.0] {
            T.position(0.0, disc_thickness * 0.5, 0.0).rotation(0.0, angle, 0.0).scale(side, disc_thickness, side) {
                Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
            }
        }
    }
}

// options: socket, channel (network name prefix), can_fire, on_hit,
// on_explosion, fast_rocket, gun ("rocket", the default, or "plasma"),
// plasma (the plasma cannon's firing and heat, as plasma_cannon's options:
// start_rate, max_rate, ramp_seconds, overheat_shots, heat_window,
// vent_seconds; the cannon's own by default),
// left_pointer, right_pointer, user (selectors),
// separate_footing (true: the caller attaches turret.footing itself).
// Returns { root, footing, ship_input, connect, disconnect, tune(options), npc }
// (tune: the plasma cannon's firing and heat later; nothing on a launcher).
// npc (machine gun only, else null) lets an NPC gunner work it, on the
// machine running the NPC: take(true) holds both hinges as a hand would (so
// their poses publish to the peer), aim(point) turns them toward a world
// point (false when that's past their limits), trigger(down) fires, and
// on_shot(fn(pose)) hears each shot. While taken the turret ignores
// options.can_fire and options.on_hit: the NPC's caller decides its hits.
type MountableTurretOptions = {
    socket?: any
    channel?: str   // default label
    can_fire?: any
    on_hit?: any
    on_explosion?: any
    fast_rocket?: bool
    gun?: str   // default "rocket"
    plasma?: {
        start_rate?: f32
        max_rate?: f32
        ramp_seconds?: f32
        ramp_shots?: f32
        overheat_shots?: f32
        heat_window?: f32
        vent_seconds?: f32
    }
    left_pointer?: str
    right_pointer?: str
    user?: str
    separate_footing?: bool   // default false
}

export fn mountable_turret(label: str, options: MountableTurretOptions) -> any {
    let turret_tune = { tune = null }
    let socket = options["socket"]
    let channel = label
    if options["channel"] != null { channel = options.channel }
    let plasma = options["gun"] == "plasma"
    let machine = options["gun"] == "machine"
    // Only the launcher has a breech to load.
    let rocket = !plasma && !machine
    let gunner = { active = false firing = false on_shot = null }
    let tool = null
    let gun = null
    if machine {
        let weapon_id = channel + ".machine_gun"
        let impacts = null
        if socket {
            impacts = shared_impact({ socket = socket name = weapon_id apply = apply_machine_pistol_impact oriented = true })
        }
        fn impact(hit: any) {
            hit.damage_scale = MACHINE_DAMAGE_SCALE
            let facing = machine_pistol_facing(hit)
            let amount = hit.damage * MACHINE_DAMAGE_SCALE
            if impacts { impacts.hit(hit.hit_point, amount, facing) }
            else { apply_machine_pistol_impact(hit.hit_point, amount, facing) }
            if options["on_hit"] && !gunner.active { options.on_hit(hit) }
        }
        let laser = machine_pistol({
            name = label + "_machine_gun" mode = "auto" auto_interval = 1.0 / MACHINE_SHOTS_PER_SECOND
            // The ray starts past the muzzle (as the hand-held pistol's), so
            // it never hits the gun itself: that set off an impact's sphere
            // at the muzzle with every shot.
            length = 80.0 flash_size = 0.35 beam_radius = 0.016 ray_origin_offset = MACHINE_RAY_START
            shot_sound = MACHINE_SOUND sample_seconds = MACHINE_SAMPLE_SECONDS
            socket = socket weapon_id = weapon_id on_hit = impact selector_hidden = true
            can_fire = fn(user) { return gunner.active || !options["can_fire"] || options.can_fire(user) }
            on_shot = fn(pose, mode) { if gunner.active && gunner.on_shot { gunner.on_shot(pose) } }
        })
        tool = { root = laser.root use_start = laser.use_start use_end = laser.use_end
            network = { connect = fn(group: any, address: str) {
                if laser.network { laser.network.connect(group, address) }
                if impacts { impacts.connect(group, address) }
            } disconnect = fn() {
                if laser.network { laser.network.disconnect() }
                if impacts { impacts.disconnect() }
            } } hinge = null model = null }
        let laser_root = laser.root
        // The barrel axis on the pitch axis, the beams leaving the muzzle.
        gun = T {
            name = label + "_gun"
            T.position(0.0, 0.0, -MACHINE_MUZZLE * MACHINE_SCALE) { laser_root }
            T.position(0.0, -MACHINE_AXIS * MACHINE_SCALE, 0.0).rotation(0.0, Math.pi, 0.0).scale(MACHINE_SCALE, MACHINE_SCALE, MACHINE_SCALE) {
                Raycastable.disabled()
                GLTF.new("assets/models/sakura-machine-pistol.glb") { name = label + "_machine_gun_model" ship_environment_material(null) }
            }
        }
    } else if plasma {
        // The cannon's use_start takes the user; the launcher's a context.
        let rifle_options = { socket = socket weapon_id = channel + ".plasma"
            can_fire = options["can_fire"] on_hit = options["on_hit"] }
        if options["plasma"] != null {
            for field in ["start_rate", "max_rate", "ramp_seconds", "ramp_shots", "overheat_shots", "heat_window", "vent_seconds"] {
                if options.plasma[field] != null { rifle_options[field] = options.plasma[field] }
            }
        }
        let rifle = plasma_cannon(label + "_plasma", rifle_options)
        turret_tune.tune = rifle.tune
        tool = { root = rifle.root use_start = fn(context) { rifle.use_start(context.user) } use_end = rifle.use_end
            network = { connect = rifle.connect disconnect = rifle.disconnect } hinge = null model = null }
        // Puts the cannon's barrel axis on the pitch axis.
        let rifle_root = rifle.root
        gun = T.position(0.0, -PLASMA_CANNON_AXIS * PLASMA_SCALE, 0.0).scale(PLASMA_SCALE, PLASMA_SCALE, PLASMA_SCALE) {
            name = label + "_gun"
            rifle_root
        }
    } else {
        tool = sta_rocket_launcher({
            name = label + "_launcher" socket = socket weapon_id = channel + ".launcher"
            can_fire = options["can_fire"] on_hit = options["on_hit"] on_explosion = options["on_explosion"]
            fast_rocket = options["fast_rocket"]
        })
        let launcher_root = tool.root
        let launcher_model = tool.model
        // Puts the launcher's barrel axis on the pitch axis.
        gun = T.position(0.0, -0.12039, 0.05) {
            name = label + "_gun"
            launcher_root
            launcher_model
        }
    }
    let left = handle(-1.0)
    let right = handle(1.0)
    let plate = T.position(0.0, -0.075, -0.03) {
        name = label + "_plate"
        Grabbable {}
        T.scale(0.2, 0.014, 0.34) { R.cube() { C.rgba(dark_steel[0], dark_steel[1], dark_steel[2], 1.0) } }
    }
    let pitch = TOP.hinge([1.0, 0.0, 0.0]).limits(-0.30, 0.70) {
        name = label + "_pitch"
        gun
        plate
        // Rails out to the handles, tilting with the gun.
        for side in [-1.0, 1.0] {
            part([side * 0.2, 0.02 - pitch_height, 0.185], [0.03, 0.03, 0.27], steel)
        }
        part([0.0, 0.02 - pitch_height, 0.05], [0.43, 0.03, 0.04], steel)
        left
        right
    }
    let yaw = TOP.hinge([0.0, 1.0, 0.0]).limits(-2.0, 2.0).steered() {
        name = label + "_yaw"
        part([0.0, 0.03, 0.0], [0.16, 0.06, 0.16], steel)
        for side in [-1.0, 1.0] {
            // Yoke arms up to the pitch axis.
            part([side * 0.12, 0.11, 0.0], [0.025, 0.16, 0.06], steel)
        }
        T.position(0.0, pitch_height, 0.0) { pitch }
    }
    let yaw_base = T.position(0.0, 0.05, 0.0) { yaw }
    let footing = turret_footing(label)
    let root = T {
        name = label
        cylinder([0.0, 0.0, 0.0], disc_radius, disc_thickness, dark_steel)
        cylinder([0.0, disc_thickness, -post_offset], post_radius, post_height, steel)
        T.position(0.0, disc_thickness + post_height, -post_offset) {
            name = label + "_mount"
            cylinder([0.0, 0.0, 0.0], 0.085, 0.05, dark_steel)
            yaw_base
        }
        if options["separate_footing"] != true { footing }
    }

    // Each hinge syncs from whichever peer holds one of its grips. Every
    // grip aims, so both hinges follow any of them.
    let axes = [
        { key = "yaw" hinge = yaw grips = [left, right, plate] held = 0 outgoing = null incoming = null },
        { key = "pitch" hinge = pitch grips = [left, right, plate] held = 0 outgoing = null incoming = null },
    ]
    let breech = null
    if rocket {
        breech = { key = "breech" hinge = tool.hinge grips = [] held = 0 outgoing = null incoming = null }
        axes.push(breech)
    }
    // Pointers holding each handle, for the trigger.
    let holders = { left = null right = null }

    fn update_bindings(axis: any) {
        let local = axis.held > 0
        if axis.outgoing { axis.outgoing.set_binding_enabled(local) }
        if axis.incoming { axis.incoming.set_binding_enabled(!local) }
    }
    fn watch(axis: any, target: any, on_hold: any) {
        on(target, "GrabStart", fn(event) {
            if event.target != target { return }
            axis.held = axis.held + 1
            update_bindings(axis)
            if on_hold { on_hold(event.pointer) }
        })
        on(target, "GrabEnd", fn(event) {
            if event.target != target || axis.held == 0 { return }
            axis.held = axis.held - 1
            update_bindings(axis)
            if on_hold { on_hold(null) }
        })
    }
    watch(axes[0], left, fn(pointer) { holders.left = pointer if !pointer { tool.use_end() } })
    watch(axes[0], right, fn(pointer) { holders.right = pointer if !pointer { tool.use_end() } })
    watch(axes[0], plate, null)
    for grip in [left, right, plate] { watch(axes[1], grip, null) }
    // The breech's grip is a node of the launcher's GLTF.
    let mesh = null
    if rocket { mesh = tool.model.query("[name='" + label + "_launcher']") }
    if mesh {
        on(mesh, "GLTFInitialized", fn(event) {
            let rear = event.gltf.query("[name='back_half']")
            if rear { watch(breech, rear, null) }
        })
    }

    fn hand_of(pointer: any) -> str {
        if options["left_pointer"] != null && pointer == query(options.left_pointer) { return "Left" }
        if options["right_pointer"] != null && pointer == query(options.right_pointer) { return "Right" }
        return "Desktop"
    }
    fn user_for(pointer: any) -> any {
        if options["user"] != null && hand_of(pointer) != "Desktop" { return query(options.user) }
        return pointer
    }
    // Forward weapon input here (ship_input_controller's extra tools).
    fn ship_input(kind: str, event: any) {
        for pointer in [holders.left, holders.right] {
            if pointer {
                let hand = hand_of(pointer)
                if kind == "XrButtonDown" || kind == "XrButtonUp" {
                    if event.hand == hand && (event.control == "LeftTrigger" || event.control == "RightTrigger") {
                        if kind == "XrButtonDown" { tool.use_start({ user = user_for(pointer) }) } else { tool.use_end() }
                    }
                } else if hand == "Desktop" && event.code == "Space" {
                    if kind == "KeyDown" { tool.use_start({ user = user_for(pointer) }) } else { tool.use_end() }
                }
            }
        }
    }

    // The NPC gunner (see npc above).
    fn npc_trigger(down: any) {
        if down == gunner.firing { return }
        gunner.firing = down
        if down { tool.use_start({ user = gun }) } else { tool.use_end() }
    }
    fn npc_take(active: any) {
        if gunner.active == active { return }
        if !active { npc_trigger(false) }
        gunner.active = active
        let step = 1
        if !active { step = -1 }
        for axis in [axes[0], axes[1]] {
            axis.held = Math.max(0, axis.held + step)
            update_bindings(axis)
        }
    }
    fn npc_aim(point: vec3) -> any {
        // Into the yaw hinge's unturned frame, from the pitch axis.
        let base = yaw_base.world_trs()
        let q = base.rotation_quat_xyzw
        let up = unrotate([-q[0], -q[1], -q[2], q[3]], [0.0, pitch_height, 0.0])
        let pivot = [base.translation[0] + up[0], base.translation[1] + up[1], base.translation[2] + up[2]]
        let d = unrotate(q, [point[0] - pivot[0], point[1] - pivot[1], point[2] - pivot[2]])
        // The gun fires along -Z: yaw turns it about +Y, pitch lifts it about +X.
        let yaw_angle = Math.atan2(-d[0], -d[2])
        let pitch_angle = Math.atan2(d[1], Math.sqrt(d[0] * d[0] + d[2] * d[2]))
        yaw.set_angle(Math.clamp(yaw_angle, -2.0, 2.0))
        pitch.set_angle(Math.clamp(pitch_angle, -0.30, 0.70))
        return Math.abs(yaw_angle) <= 2.0 && pitch_angle >= -0.30 && pitch_angle <= 0.70
    }
    let npc = null
    if machine {
        npc = { take = npc_take aim = npc_aim trigger = npc_trigger
            on_shot = fn(listener: any) { gunner.on_shot = listener }
            taken = fn() -> any { return gunner.active }
            // Where a standing gunner holds it: the two handle transforms
            // (each grip's cylinder hangs 0.075 below its origin) and the
            // point the gun swings round.
            grips = fn() -> any { return [left, right] }
            pivot = fn() -> any { return yaw_base.world_trs().translation } }
    }

    fn connect(group: any, address: str) {
        if !socket { return }
        tool.network.connect(group, address)
        for axis in axes {
            let name = channel + "." + axis.key
            axis.outgoing = socket.publish(name).to(address).type(pose_type).bind_transform(axis.hinge)
            axis.incoming = socket.subscribe(name).from(address).type(pose_type).bind_transform(axis.hinge)
            update_bindings(axis)
            group.attach(axis.outgoing)
            group.attach(axis.incoming)
        }
    }
    fn disconnect() {
        tool.use_end()
        if tool.network { tool.network.disconnect() }
        for axis in axes {
            axis.outgoing = null
            axis.incoming = null
        }
    }
    return { root = root footing = footing ship_input = ship_input connect = connect disconnect = disconnect
        tune = fn(changes) { if turret_tune.tune { turret_tune.tune(changes) } } npc = npc }
}

// Loose STA rounds lying side by side along Z, stacked in a pyramid (rows of
// 5, 3 and 1, filled bottom first). fast rounds are silver, the rest red.
export fn sta_ammo_pile(label: str, fast_count: f32, red_count: f32) -> any {
    let rows = [{ count = 5 y = 0.025 }, { count = 3 y = 0.072 }, { count = 1 y = 0.119 }]
    let spacing = 0.052
    let total = fast_count + red_count
    let placed = []
    let index = 0
    for row in rows {
        for slot in range(row.count) {
            if index < total {
                // Interleave the colours: red rounds go in every third place.
                let fast = index % 3 != 1 || red_count <= 0
                if fast && fast_count <= 0 { fast = false }
                if fast { fast_count = fast_count - 1 } else { red_count = red_count - 1 }
                placed.push({ x = (slot - (row.count - 1) * 0.5) * spacing y = row.y fast = fast index = index })
                index = index + 1
            }
        }
    }
    return T {
        name = label
        for round in placed {
            T.position(round.x, round.y, 0.0) {
                sta_rocket_ammo(label + "_round_" + round.index, round.fast)
            }
        }
    }
}
