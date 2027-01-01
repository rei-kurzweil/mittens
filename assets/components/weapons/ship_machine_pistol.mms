import { ship_environment_material } from "../materials/ship_anime_materials.mms"
import { machine_pistol } from "../machine-pistol.mms"
import { mini_explosion } from "../mini-explosion.mms"
import { emissive_surface } from "../materials/emissive_surface.mms"
import { shared_grabbable } from "../network/shared_grabbable.mms"
import { shared_impact } from "../network/shared_impact.mms"
import { weapon_restock } from "./weapon_restock.mms"
import { claim_bullet_magazine } from "./bullet_magazine.mms"
import { plasma_rifle_overheated } from "./plasma_rifle_overheated.mms"
import { weapon_smoke } from "./weapon_smoke.mms"
import { weapon_lod } from "./weapon_lod.mms"
import { gaussian_glow_material, glow_line, keep_shared } from "../materials/glow_splat.mms"
import { PLASMA_SHIELD } from "../projectiles/plasma_bolt.mms"
import { hand_actuator } from "../haptics.mms"

// Each shot kicks the controller of the hand holding the gun.
let KICK = { seconds = 0.03 strength = 0.8 }

// Where a magazine's top enters the handle, in the grip's frame (the hand at
// the origin, +Y up, the barrel along -Z). Tune with the magazine model.
let magazine_well_position = [0.0, -0.06, 0.03]

fn play_impact(point: vec3) {
    let effect = mini_explosion(point, 2.0)
    effect.root
    effect.animation.play()
}

// World damage: a dish DAMAGE_RADIUS across and DENT_DEPTH (a third of
// that, the flattest a cut gets) deep, lying on the surface, with a
// pinhole in its middle that goes further in. A glancing shot cuts a
// smaller dish of the same shape and does less damage, down to
// GLANCING_SHARE of a square-on hit's when it skims along the surface.
// `facing` is shared_impact's oriented slot: the surface normal and how
// square-on the shot was, [nx, ny, nz, square]; without it the cut is round.
let DAMAGE_RADIUS = 0.18
let DENT_DEPTH = 0.06
let PIN_RADIUS = 0.04
// How far into the surface the pinhole's centre is: it reaches
// PIN_DEPTH + PIN_RADIUS deep.
let PIN_DEPTH = 0.06
// The pinhole's share of the damage (the dish takes the rest).
let PIN_SHARE = 0.25
// A hit counts at least this much toward cutting a wall (Destroyable,
// threshold 3.0), however little it hurts: two full-auto hits on one spot
// cut its dish, unless they skim. What has Integrity (a truck, a turret)
// still takes the hit's own amount.
let CARVE_MIN = 2.4
let GLANCING_SHARE = 0.5
let RAGDOLL_PUSH_PER_DAMAGE = 0.55

export fn apply_machine_pistol_impact(point: vec3, amount: f32, facing: vec4) {
    let carve = Math.max(amount, CARVE_MIN)
    let n = null
    let square = 1.0
    if facing {
        let length = Math.sqrt(facing[0] * facing[0] + facing[1] * facing[1] + facing[2] * facing[2])
        if length > 0.000001 {
            n = [facing[0] / length, facing[1] / length, facing[2] / length]
            square = Math.clamp(facing[3], 0.0, 1.0)
        }
    }
    if n {
        let scale = GLANCING_SHARE + (1.0 - GLANCING_SHARE) * square
        let pin = PIN_DEPTH * scale
        let push = -Math.min(amount * RAGDOLL_PUSH_PER_DAMAGE * scale, 3.0)
        Damage.at(point[0], point[1], point[2], DAMAGE_RADIUS * scale, amount * scale * (1.0 - PIN_SHARE)).dent(n[0], n[1], n[2], DENT_DEPTH * scale)
            .ragdoll_push(n[0] * push, n[1] * push, n[2] * push).carve(carve * scale * (1.0 - PIN_SHARE))
        // The normal faces out of the surface, so the pinhole goes against it.
        Damage.at(point[0] - n[0] * pin, point[1] - n[1] * pin, point[2] - n[2] * pin, PIN_RADIUS * scale, amount * scale * PIN_SHARE).carve(carve * scale * PIN_SHARE)
    } else {
        Damage.at(point[0], point[1], point[2], DAMAGE_RADIUS, amount).carve(carve)
    }
    play_impact(point)
}

// A hit's surface normal and how square-on it was (the cosine between the
// shot and the normal), for shared_impact's oriented slot. Zero when the hit
// has no normal, which cuts round.
export fn machine_pistol_facing(hit: any) -> vec4 {
    let n = hit.normal
    let d = hit.direction
    if !n || !d { return [0.0, 0.0, 0.0, 0.0] }
    let dl = Math.sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2])
    let nl = Math.sqrt(n[0] * n[0] + n[1] * n[1] + n[2] * n[2])
    if dl < 0.000001 || nl < 0.000001 { return [0.0, 0.0, 0.0, 0.0] }
    let square = Math.abs(d[0] * n[0] + d[1] * n[1] + d[2] * n[2]) / (dl * nl)
    return [n[0] / nl, n[1] / nl, n[2] / nl, square]
}

// Laser hits' health and shield damage against their base values: 30% more
// on health, 30% less on shields (tuned 2026-12-16). LASER_HEALTH alone is
// a player's hit on another player.
export let LASER_HEALTH: f32 = 1.3
let LASER_SHIELD = 0.7

// A machine pistol's hits on health count this much (1.2 points a hit,
// times LASER_HEALTH): an NPC's body hits (npc_mitten/health.mms and its
// replicated puppet), and an NPC's shots that land on a player
// (target_combat's points).
export let MACHINE_PISTOL_HEALTH: f32 = 1.2 * LASER_HEALTH

// How much harder than a pistol's this laser hit lands: its damage_scale
// (the turret's machine gun sets 1.5), else 1.
export fn laser_damage_scale(hit: any) -> f32 {
    if hit["damage_scale"] != null { return hit.damage_scale }
    return 1.0
}

// Shield damage from one hit (any machine pistol's or the turret's laser):
// a steep hit, within STEEP_SHIELD_ANGLE of square-on to the shield's
// surface, takes as much as a plasma bolt (PLASMA_SHIELD); a shallower one,
// or a hit with no normal, half that. Both times laser_damage_scale and
// LASER_SHIELD.
let STEEP_SHIELD_ANGLE = Math.pi / 4.0
export fn machine_pistol_shield_damage(hit: any) -> f32 {
    let square = machine_pistol_facing(hit)[3]
    let amount = PLASMA_SHIELD * 0.5
    if square >= Math.cos(STEEP_SHIELD_ANGLE) { amount = PLASMA_SHIELD }
    return amount * laser_damage_scale(hit) * LASER_SHIELD
}

// The full-auto version (options.full_auto): fires AUTO_SHOTS_PER_SECOND
// while the trigger is held (its selector offers Auto instead of Burst),
// holds FULL_AUTO_ROUNDS by default, and wears a perforated heat sink round
// the front of the barrel and a light-grey ammo box on its right side.
let AUTO_SHOTS_PER_SECOND = 12.0
let FULL_AUTO_ROUNDS = 192

// Heat (full auto): each shot adds HEAT_PER_SHOT of the way to overheating;
// it cools COOL_PER_SECOND, stepped COOL_STEPS times a second by a looping
// clip that runs only while the sink is warm (no frame tick). At full heat
// it overheats: no firing for VENT_SECONDS while the sink vents grey and
// white smoke (plasma_rifle_overheated's puffs), cooling VENT_COOLING times
// faster. Holding the trigger from cold overheats it in about 5 s
// (60 shots).
let HEAT_PER_SHOT = 1.0 / 37.5
// A smoke trail from the barrel's end (weapon_smoke): for VENT_SECONDS
// after an overheat, and TRAIL_SECONDS after each shot from the
// TRAIL_AFTER_SHOTS-th of one trigger press on.
let TRAIL_AFTER_SHOTS = 5
let TRAIL_SECONDS = 0.8
let COOL_PER_SECOND = 0.12
let COOL_STEPS = 4.0
let VENT_SECONDS = 2.5
let VENT_COOLING = 2.5
// The sink glows hot orange, brighter with heat: emission HOT_EMISSION *
// heat^1.5 (black cold, orange about halfway, blooming at full heat),
// eased between cooling steps and shots by a Transition. Past HALO_FROM heat
// a subtle yellow-orange gaussian halo swells round it.
let HOT_ORANGE = [1.0, 0.36, 0.05]
let HOT_EMISSION = 3.0
let HALO_FROM = 0.4
let HALO_COLOR = [1.0, 0.62, 0.18, 0.3]
let SMOKE_COLORS = [[0.55, 0.56, 0.58], [1.0, 1.0, 1.0]]
// The sink's frame: its back end at SINK_Z, SINK_LENGTH long toward -Z,
// SINK_RADIUS round, its axis SINK_Y up.
let SINK_Y = 0.089
let SINK_Z = -0.23
let SINK_RADIUS = 0.022
let SINK_LENGTH = 4.5 * 0.022
let SINK_TIP_Z = SINK_Z - SINK_LENGTH
// Smoke vents round the sink's upper half, each pointing out from its axis.
let SINK_VENTS = [
    { position = [Math.cos(1.0) * SINK_RADIUS, SINK_Y + Math.sin(1.0) * SINK_RADIUS, SINK_Z - 0.025] angle = 1.0 phase = 0.0 },
    { position = [Math.cos(2.14) * SINK_RADIUS, SINK_Y + Math.sin(2.14) * SINK_RADIUS, SINK_Z - 0.025] angle = 2.14 phase = 0.5 },
    { position = [Math.cos(2.14) * SINK_RADIUS, SINK_Y + Math.sin(2.14) * SINK_RADIUS, SINK_Z - 0.075] angle = 2.14 phase = 0.62 },
    { position = [Math.cos(1.0) * SINK_RADIUS, SINK_Y + Math.sin(1.0) * SINK_RADIUS, SINK_Z - 0.075] angle = 1.0 phase = 0.12 },
]

let shared_heat = { sink = null halo = null }
fn sink_material() -> any {
    if !shared_heat.sink { shared_heat.sink = keep_shared(emissive_surface()) }
    return shared_heat.sink
}
fn halo_material() -> any {
    if !shared_heat.halo { shared_heat.halo = keep_shared(gaussian_glow_material(1.0)) }
    return shared_heat.halo
}

// The heat sink: one shared perforated tube (cut once by the solid kernel),
// built at unit size and scaled into the grip's frame round the barrel's
// front, pointing along -Z. Unshaded hot orange times emission (black when
// cold).
fn heat_sink(emission: any) -> any {
    return T.position(0.0, SINK_Y, SINK_Z).rotation(-Math.pi / 2.0, 0.0, 0.0).scale(SINK_RADIUS, SINK_RADIUS, SINK_RADIUS) {
        R.perforated_tube(1.0, 0.18, 4.5, 4, 8, 0.2) { sink_material() C.rgba(HOT_ORANGE[0], HOT_ORANGE[1], HOT_ORANGE[2], 1.0) emission }
    }
}
// Four times the first box's volume, its width half its height and length,
// its inner face where the first one's was.
fn ammo_box(material: any) -> any {
    return T.position(0.044, 0.035, -0.07).scale(0.047, 0.094, 0.094) {
        R.cube() { material C.rgba(0.80, 0.81, 0.82, 1.0) }
    }
}

// Reuses the existing weapon's muzzle, selector, sounds and firing cadence.
// Unique labels keep rack instances' controls independent.
// For a shared pistol pass { socket, weapon_id, rank, mounts? }, bind the local pointers
// and connect/disconnect the assembly with the scene's peer lifecycle.
// Optional can_fire(user) and on_hit(hit) supply the scene's gameplay rules.
type ShipMachinePistolOptions = {
    socket?: any
    weapon_id?: str
    rank?: f32
    mounts?: any
    shared_impacts?: any
    can_fire?: any
    on_hit?: any
    left_pointer?: str
    right_pointer?: str
    user?: str
    opaque_bucket?: str
    full_auto?: bool
    ammunition?: f32
    world_damage?: bool   // default true
    hide_beyond?: f32
    restock_beats_per_second?: f32
    restock_seconds?: f32
    return_when_taken?: bool
    restock_alone?: bool   // restocks without a socket too: give it its pointers (bind_pointer)
    loose?: any   // its stand moves (shared_grabbable's loose)
}

export fn ship_machine_pistol(label: str, options: ShipMachinePistolOptions) -> any {
    let scale = 0.085
    let hand_offset = 0.05
    let muzzle_y = 1.048425 * scale
    let muzzle_z = hand_offset - 3.342659 * scale - 0.015
    // options.opaque_bucket draws a hand-held pistol before the scenery.
    let bucket = null
    if options { bucket = options["opaque_bucket"] }
    let material = ship_environment_material(bucket)
    let sharing = { grab = null socket = null id = label }
    let impacts = null
    let fire_gate = null
    let on_hit = null
    let script = { shot = null can_fire = null }
    let full_auto = options && options["full_auto"] == true
    let ammunition = 128
    if full_auto { ammunition = FULL_AUTO_ROUNDS }
    let left_pointer = "#ship_left_hand_pointer"
    let right_pointer = "#ship_right_hand_pointer"
    let user = "#ship_avatar_control"
    if options {
        sharing.socket = options["socket"]
        impacts = options["shared_impacts"]
        fire_gate = options["can_fire"]
        on_hit = options["on_hit"]
        if options["ammunition"] != null {
            ammunition = Math.clamp(Math.floor(options.ammunition), 0, 256)
        }
        if options["weapon_id"] { sharing.id = options.weapon_id }
        if options["left_pointer"] { left_pointer = options.left_pointer }
        if options["right_pointer"] { right_pointer = options.right_pointer }
        if options["user"] { user = options.user }
    }
    fn locally_owned() -> bool { return !sharing.grab || sharing.grab.state.owner == options.rank }
    // Heat: see HEAT_PER_SHOT (full auto only).
    let heat = { value = 0.0 venting = false vent_left = 0.0 cooling = false }
    fn can_fire(user: any) -> bool {
        return locally_owned() && !heat.venting && (!fire_gate || fire_gate(user)) &&
            (user != null || !script.can_fire || script.can_fire())
    }
    let own_impacts = sharing.socket && !impacts
    if own_impacts {
        impacts = shared_impact({ socket = sharing.socket name = sharing.id apply = apply_machine_pistol_impact oriented = true })
    }
    fn impact(hit: any) {
        let facing = machine_pistol_facing(hit)
        if impacts { impacts.hit(hit.hit_point, hit.damage, facing) }
        else if options && options["world_damage"] == false { play_impact(hit.hit_point) }
        else { apply_machine_pistol_impact(hit.hit_point, hit.damage, facing) }
        if on_hit { on_hit(hit) }
    }
    let tool = machine_pistol({
        name = label + "_laser" length = 60.0 flash_size = 0.22 beam_radius = 0.012
        ray_origin_offset = 0.18 on_hit = impact ammunition = ammunition
        on_shot = fn(pose, mode) { if script.shot { script.shot(pose, mode) } }
        socket = sharing.socket weapon_id = sharing.id can_fire = can_fire
        auto_selector = full_auto auto_interval = 1.0 / AUTO_SHOTS_PER_SECOND
        // Shown only while a player holds it (player_grab, GrabEnd).
        selector_hidden = true
    })
    if full_auto {
        tool.set_mode("auto")
        tool.flash.root.set_translation([0.0, SINK_Y - muzzle_y, SINK_TIP_Z - muzzle_z], "local")
    }
    let cool_step = 1.0 / COOL_STEPS
    let heat_emission = Emissive.on().intensity(0.0) {
        Transition { duration_beats(cool_step * 2.0) linear() replace_same_target() }
    }
    // Hidden while the sink is below HALO_FROM heat (not drawn at all).
    let heat_halo = T.position(0.0, SINK_Y, SINK_Z - SINK_LENGTH / 2.0) {
        Transition { duration_beats(cool_step * 2.0) linear() replace_same_target() }
        T.rotation(0.0, Math.pi / 2.0, 0.0) { glow_line(SINK_LENGTH, SINK_RADIUS * 2.5, HALO_COLOR) }
    }
    let smoke = plasma_rifle_overheated({ name = label + "_heat_sink" vents = SINK_VENTS colors = SMOKE_COLORS })
    let trail_anchor = T.position(0.0, SINK_Y, SINK_TIP_Z) { name = label + "_trail_anchor" }
    let trail = weapon_smoke(label, trail_anchor)
    fn show_heat() {
        heat_emission.set_intensity(HOT_EMISSION * heat.value * Math.sqrt(heat.value))
        let halo = Math.clamp((heat.value - HALO_FROM) / (1.0 - HALO_FROM), 0.0, 1.0)
        heat_halo.set_rendered(halo > 0.0)
        if halo > 0.0 { heat_halo.update_transform([0.0, SINK_Y, SINK_Z - SINK_LENGTH / 2.0], [0.0, 0.0, 0.0], [halo, halo, halo]) }
    }
    // Every cool_step seconds while warm (the clip is made below).
    let cooling = { clip = null }
    fn cool() {
        let rate = COOL_PER_SECOND
        if heat.venting {
            rate = rate * VENT_COOLING
            heat.vent_left = heat.vent_left - cool_step
            if heat.vent_left <= 0.0 {
                heat.venting = false
                smoke.stop()
            }
        }
        heat.value = Math.max(heat.value - rate * cool_step, 0.0)
        show_heat()
        if heat.value <= 0.0 && !heat.venting {
            heat.cooling = false
            cooling.clip.pause()
        }
    }
    let cooling_clip = Animation.paused().length(cool_step * 2.0) {
        name = label + "_heat_cooling"
        Keyframe.at(0.0) { cool() }
    }
    cooling.clip = cooling_clip
    fn add_heat() {
        heat.value = Math.min(heat.value + HEAT_PER_SHOT, 1.0)
        if heat.value >= 1.0 && !heat.venting {
            heat.venting = true
            heat.vent_left = VENT_SECONDS
            tool.use_end()
            smoke.start()
            trail.puff(VENT_SECONDS)
        }
        show_heat()
        if !heat.cooling {
            heat.cooling = true
            cooling_clip.loop_anim()
        }
    }
    let ammo_count = Text {
        name = label + "_ammo_count"
        "" + ammunition
        C.rgba(1.0,0.35,0.65,1.0)
        emissive_surface()
        EM.on().intensity(3.0)
    }
    let ammo_display = { pending = false shown = ammunition }
    let restock = { timer = null }
    fn show_ammo(amount: f32) {
        if amount == ammo_display.shown { return }
        ammo_count.set_text("" + amount)
        ammo_display.shown = amount
    }
    // Start once per dirty interval, without restarting on subsequent shots.
    // This trailing throttle updates during continuous fire and after release.
    let ammo_refresh = Animation.paused().length(2.0) {
        name = label + "_ammo_refresh"
        // Animation time is relative to its earliest keyframe.
        Keyframe.at(0.0) {}
        Keyframe.at(2.0) { emit_data(tool.completion,"AmmoRefreshDue") }
    }
    let held = { active = false hand = "" pointer = null actuator = null }
    on(tool.completion,"DataEvent",fn(event) {
        if event == "ShotFired" && held.active && held.actuator { held.actuator.vibrate(KICK) }
        if event == "AmmoRefreshDue" {
            show_ammo(tool.device_state.ammunition)
            ammo_display.pending = false
        }
        if event == "ShotFired" && full_auto {
            add_heat()
            if tool.device_state.auto_shots >= TRAIL_AFTER_SHOTS { trail.puff(TRAIL_SECONDS) }
        }
        if event == "ShotFired" && restock.timer {
            let amount = tool.device_state.ammunition
            sharing.grab.set_ammo(amount)
            if amount == 0 { restock.timer.start() }
        }
        if event == "ShotFired" && !ammo_display.pending {
            ammo_display.pending = true
            ammo_refresh.play()
        }
    })
    // A magazine refills to 128 even when the pistol was given fewer (and
    // the full-auto one's box holds its 192).
    let capacity = ammunition
    if capacity < 128 { capacity = 128 }
    fn apply_ammo(amount: f32, returned: bool) {
        amount = Math.clamp(Math.floor(amount), 0, capacity)
        if returned {
            held.active = false
            held.pointer = null
            tool.use_end()
            ammo_refresh.pause()
            ammo_display.pending = false
            restock.timer.cancel()
        }
        tool.device_state.ammunition = amount
        show_ammo(amount)
    }
    fn reload(rounds: f32) {
        let amount = Math.clamp(Math.floor(rounds), 0, capacity)
        tool.device_state.ammunition = amount
        show_ammo(amount)
        if restock.timer {
            restock.timer.cancel()
            sharing.grab.set_ammo(amount)
        }
    }
    // Pushing a magazine into the handle uses it up and refills the pistol,
    // but only while a player holds it (as the selector shows only then): one
    // on a shelf or worn leaves ammo that touches it alone.
    let magazine_well = Zone.cube([0.03, 0.045, 0.04]).enable_events() { name = label + "_magazine_well" }
    on(magazine_well, "ZoneEntered", fn(event) {
        if !held.active || !locally_owned() { return }
        let magazine = claim_bullet_magazine(event)
        if !magazine { return }
        let rounds = magazine.rounds
        magazine.remove_subtree()
        reload(rounds)
    })
    // What draws (hidden beyond options.hide_beyond, weapon_lod).
    let hide_beyond = null
    if options { hide_beyond = options["hide_beyond"] }
    let visuals = T {
        name = label + "_visuals"
        // Above the scope, facing back toward the person holding the weapon.
        T.position(-0.018,0.185,0.060).scale(0.018,0.018,0.018) {
            Raycastable.disabled()
            ammo_count
        }
        T.position(0.028, 0.085, 0.0402).rotation(0.0, Math.pi / 2.0, 0.0) { tool.mode_selector }
        T.position(0.0, 0.0, hand_offset).rotation(0.0, Math.pi, 0.0).scale(scale, scale, scale) {
            GLTF("assets/models/sakura-machine-pistol.glb") { name = label material }
        }
        if full_auto {
            heat_sink(heat_emission)
            ammo_box(material)
            T {
                Raycastable.disabled()
                halo_material()
                heat_halo
            }
        }
    }
    let grip = T.rotation_quat(0.5, -0.5, -0.5, 0.5) {
        name = label + "_grip"
        Selectable.off()
        Grabbable.to_hand(true).hand_offset([0.0, 0.0, -0.105]).tool(true) {}
        ammo_refresh
        T.position(magazine_well_position[0], magazine_well_position[1], magazine_well_position[2]) { magazine_well }
        T.position(0.0, muzzle_y, muzzle_z) { tool.root }
        weapon_lod(hide_beyond, visuals)
        if full_auto {
            smoke.root
            trail_anchor
            cooling_clip
        }
    }
    fn player_grab(pointer: any) {
        held.active = true
        held.pointer = pointer
        held.hand = "Desktop"
        if held.actuator { held.actuator.remove_subtree() }
        held.actuator = null
        if pointer == query(left_pointer) {
            held.hand = "Left"
            held.actuator = hand_actuator("left")
        }
        if pointer == query(right_pointer) {
            held.hand = "Right"
            held.actuator = hand_actuator("right")
        }
        if held.actuator { grip.attach(held.actuator) }
        show_ammo(tool.device_state.ammunition)
        tool.show_selector(true)
    }
    on(grip, "GrabStart", fn(event) {
        if event.target == grip { player_grab(event.pointer) }
    })
    on(grip, "GrabEnd", fn(event) {
        if event.target == grip && event.pointer == held.pointer {
            held.active = false
            held.pointer = null
            tool.use_end()
            tool.show_selector(false)
        }
    })
    // Input is forwarded by the ship controller, never globally subscribed here.
    grip.ship_input=fn(kind,event) {
        if !held.active || !locally_owned() {return}
        if kind=="XrButtonDown" || kind=="XrButtonUp" {
            if event.hand==held.hand && (event.control=="LeftTrigger" || event.control=="RightTrigger") {
                if kind=="XrButtonDown" {tool.use_start({user=query(user)})}
                else {tool.use_end()}
            }
        }
        if held.hand=="Desktop" && (kind=="KeyDown" || kind=="KeyUp") && event.code=="Space" {
            if kind=="KeyDown" {tool.use_start({user=held.pointer})}
            else {tool.use_end()}
        }
    }
    if full_auto { heat_halo.set_rendered(false) }
    // One weapon fits on each thigh slot (avatar_equipment.mms).
    grip.equipment_kind = "weapon"
    let grip_mount = grip
    if sharing.socket || (options && options["restock_alone"] == true) {
        let stock = null
        let restock_rate = options["restock_beats_per_second"]
        if restock_rate != null { stock = { capacity = ammunition apply = apply_ammo on_taken = fn() {
            if restock.timer && options["return_when_taken"] { restock.timer.start() }
        } on_released = fn(due) {
            if restock.timer { restock.timer.restart(due) }
        } } }
        let grab = shared_grabbable({ socket = sharing.socket name = sharing.id + ".grip" target = grip rank = options.rank mounts = options["mounts"] stock = stock loose = options["loose"] })
        sharing.grab = grab
        grip_mount = grab.root
        if stock { restock.timer = weapon_restock(label, restock_rate, grab.restock, options["restock_seconds"]) }
    }
    let assembly = T {
        name = label + "_assembly"
        grip_mount
        if restock.timer { restock.timer.root }
        for projectile in tool.projectiles { projectile }
    }
    assembly.grip = grip
    let grip_rest = grip.trs()
    assembly.reset_grip = fn() { grip.trs(grip_rest) }
    assembly.player_holds = fn() { return held.active }
    // An NPC takes the weapon out of the player's hand. Moving the grip off
    // the pointer ends the hold, but the grab system then sends no GrabEnd, so
    // the hold is cleared here. Shared (networked) grips aren't supported yet.
    assembly.take_from_player = fn() {
        if !held.active || sharing.grab { return false }
        held.active = false
        held.pointer = null
        tool.use_end()
        tool.show_selector(false)
        assembly.attach(grip)
        grip.trs(grip_rest)
        return true
    }
    assembly.player_grab = player_grab
    assembly.rounds = fn() { return tool.device_state.ammunition }
    // An NPC holder reloads from a magazine it collected (rounds) and checks
    // how full the pistol is against capacity.
    assembly.capacity = fn() { return capacity }
    assembly.ammo_kind = "bullet"
    assembly.reload = reload
    assembly.set_scripted_fire = fn(gate, callback) { script.can_fire = gate script.shot = callback }
    // Scripted trigger for a non-player holder (an NPC). Semi mode fires on
    // a keyframe shortly after the press, so release a moment later.
    assembly.fire_start = fn() { return tool.use_start({ user = null }) }
    assembly.fire_end = fn() { tool.use_end() }
    assembly.set_mode = fn(mode) { tool.set_mode(mode) }
    // Its selector offers Auto in place of Burst.
    assembly.full_auto = full_auto
    assembly.health_scale = MACHINE_PISTOL_HEALTH
    assembly.muzzle_pose = fn() { return tool.root.world_trs() }
    if sharing.grab {
        // What stands on the shelf: with a moving one, attach it there and
        // the assembly (its beams) to the scene.
        assembly.stand = sharing.grab.root
        assembly.bind_pointer = sharing.grab.bind_pointer
    }
    if sharing.socket {
        assembly.connect = fn(group, address) {
            sharing.grab.connect(group, address)
            tool.network.connect(group, address)
            if own_impacts { impacts.connect(group, address) }
        }
        assembly.disconnect = fn() {
            tool.use_end()
            sharing.grab.disconnect()
            tool.network.disconnect()
            if own_impacts { impacts.disconnect() }
            if restock.timer && tool.device_state.ammunition == 0 { restock.timer.start() }
        }
    }
    return assembly
}
