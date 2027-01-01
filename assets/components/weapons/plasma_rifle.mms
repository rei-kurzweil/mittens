// WIP: a hand-held plasma rifle that fires plasma bolts
// (projectiles/plasma_bolt.mms): fully automatic while the trigger (Space on
// desktop) is held, spinning up from START_RATE to MAX_RATE shots a second.
// The first shot of a burst goes where it's aimed; later ones scatter within
// a cone that widens to MAX_SPREAD, and releasing the trigger resets it.
// OVERHEAT_SHOTS within HEAT_WINDOW seconds overheats it: it vents
// (plasma_rifle_overheated.mms) and can't fire for VENT_SECONDS.
// It holds PLASMA_CELL_SHOTS: push a plasma cell (plasma_rifle_ammo.mms)
// into the handle to refill it. options.mounted builds it without the hand
// grip (fired by use_start/use_end): turrets and cameras use it through
// plasma_cannon.mms, which sets the cannon's heat.
// options.unlimited drops the charge count. options.npc returns an assembly
// with the machine pistol's NPC interface (fire_start, set_scripted_fire,
// rounds, ...) for mitten_weapon_slot. Until plasma_rifle.glb lands it is the machine pistol model (placed as
// ship_machine_pistol places it) with a white anime-shaded box over its top,
// a barrel at its muzzle wound with a glowing translucent coil, and a soft
// gaussian glow around the coil.
//
// Like the STA launcher's grip: the tool frame faces -Z, the grip turns it
// into the hand. With options.socket (and weapon_id, rank, mounts?) the grip
// and the bolts' impacts are shared with the peer, and so is each shot a
// player fires (user set): the peer launches a bolt from the same muzzle
// pose that only shows (its hit comes with the shared impacts). Script-fired
// shots (turrets, cameras) aren't sent: each machine runs those itself.
// Forward triggers with ship_input(kind, event) from ship_input_controller,
// as for the other weapons.
import { weapon_lod } from "./weapon_lod.mms"
import { f32, str, vec3 } from "types"
import { launch_plasma_bolt, apply_plasma_impact, show_plasma_impact } from "../projectiles/plasma_bolt.mms"
import { shared_grabbable } from "../network/shared_grabbable.mms"
import { weapon_restock } from "./weapon_restock.mms"
import { shared_impact } from "../network/shared_impact.mms"
import { ship_environment_material } from "../materials/ship_anime_materials.mms"
import { plasma_muzzle_flash } from "./plasma_muzzle_flash.mms"
import { plasma_rifle_overheated } from "./plasma_rifle_overheated.mms"
import { PLASMA_AMMO_KIND, PLASMA_CELL_SHOTS } from "./plasma_rifle_ammo.mms"
import { claim_magazine } from "./bullet_magazine.mms"
import { emissive_surface } from "../materials/emissive_surface.mms"
import { gaussian_glow_material, glow_line, keep_shared } from "../materials/glow_splat.mms"

// The defaults (each a constructor option; see plasma_tuning):
// shots a second, from START_RATE on the first shot of a burst up to
// MAX_RATE by RAMP_SHOTS shots in.
let START_RATE = 4.9
let MAX_RATE = 7.0
let RAMP_SHOTS = 6.0
// Holding the trigger from cold overheats it in about 1.8 seconds:
// OVERHEAT_SHOTS within HEAT_WINDOW seconds, then VENT_SECONDS of venting.
let OVERHEAT_SHOTS = 12
let HEAT_WINDOW = 2.0
let VENT_SECONDS = 2.0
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
// Where a cell's top enters the handle (as the machine pistol's magazine
// well), in the tool frame.
let CELL_WELL = [0.0, -0.06, 0.03]

let shared = { glow = null }
fn coil_glow_material() -> any {
    if !shared.glow { shared.glow = keep_shared(gaussian_glow_material(1.4)) }
    return shared.glow
}

fn noise(value: f32) -> f32 {
    let raw = Math.sin(value * 12.9898 + 78.233) * 43758.5453
    return raw - Math.floor(raw)
}

// Seconds between shots `shots` into a burst.
// The shot's volume: half the laser pistol's (0.6).
let SHOT_GAIN = 0.3

// The rifle's firing and heat, from options (all optional): start_rate and
// max_rate (shots a second), ramp_seconds (time from start_rate to
// max_rate) or ramp_shots (shots to get there), overheat_shots (that many
// within heat_window seconds overheats it), heat_window and vent_seconds.
type PlasmaTuningOptions = {
    start_rate?: f32   // default START_RATE
    max_rate?: f32   // default MAX_RATE
    ramp_seconds?: f32
    ramp_shots?: f32   // default RAMP_SHOTS
    overheat_shots?: f32   // default OVERHEAT_SHOTS
    heat_window?: f32   // default HEAT_WINDOW
    vent_seconds?: f32   // default VENT_SECONDS
}

fn plasma_tuning(options: PlasmaTuningOptions) -> any {
    let tuning = {
        start_rate = START_RATE max_rate = MAX_RATE ramp_shots = RAMP_SHOTS
        overheat_shots = OVERHEAT_SHOTS heat_window = HEAT_WINDOW vent_seconds = VENT_SECONDS
    }
    apply_tuning(tuning, options)
    return tuning
}
fn apply_tuning(tuning: any, options: PlasmaTuningOptions) {
    if !options { return }
    for field in ["start_rate", "max_rate", "ramp_shots", "overheat_shots", "heat_window", "vent_seconds"] {
        if options[field] != null { tuning[field] = options[field] }
    }
    // A ramp given as time: the shots fired over it at the average rate.
    if options["ramp_seconds"] != null {
        tuning.ramp_shots = options.ramp_seconds * (tuning.start_rate + tuning.max_rate) / 2.0
    }
    if tuning.ramp_shots < 1.0 { tuning.ramp_shots = 1.0 }
}

fn fire_interval(tuning: any, shots: f32) -> f32 {
    let ramp = shots / tuning.ramp_shots
    if ramp > 1.0 { ramp = 1.0 }
    let rate = tuning.start_rate + (tuning.max_rate - tuning.start_rate) * ramp
    return 1.0 / rate
}

fn quat_mul(a: any, b: any) -> any {
    return [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

// The muzzle pose turned by up to `spread` radians off its -Z axis, in a
// random direction (uniform over the cone's disc).
fn scatter(pose: any, spread: f32, seed: f32) -> any {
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
// opaque_bucket (as for the pistols), world_damage (false: hits only
// flash), mounted, unlimited, npc, shots (the charge
// it starts with; a full cell by default), and its firing and heat:
// start_rate, max_rate, ramp_seconds or ramp_shots, overheat_shots,
// heat_window, vent_seconds (see plasma_tuning). tune(options) changes those
// later (on every form of the rifle).
// Hand-held: returns { root, grip, use_start, use_end } and, with a socket,
// bind_pointer, connect and disconnect. Mounted: { root (the gun frame,
// forward -Z), use_start, use_end, connect, disconnect }.
type PlasmaRifleOptions = {
    socket?: any
    weapon_id?: str
    rank?: f32
    mounts?: any
    can_fire?: any
    on_hit?: any
    left_pointer?: str
    right_pointer?: str
    user?: str
    opaque_bucket?: str
    world_damage?: bool   // default true
    mounted?: bool   // default false
    unlimited?: bool   // default false
    npc?: bool   // default false
    shots?: f32   // default a full cell
    hide_beyond?: f32
    restock_beats_per_second?: f32
    restock_seconds?: f32
    return_when_taken?: bool
    restock_alone?: bool   // restocks without a socket too: give it its pointers (bind_pointer)
    loose?: any   // its stand moves (shared_grabbable's loose)
    start_rate?: f32
    max_rate?: f32
    ramp_seconds?: f32
    ramp_shots?: f32
    overheat_shots?: f32
    heat_window?: f32
    vent_seconds?: f32
}

export fn plasma_rifle(label: str, options: PlasmaRifleOptions) -> any {
    let can_fire = options["can_fire"]
    let tuning = plasma_tuning(options)
    fn tune(changes: PlasmaTuningOptions) { apply_tuning(tuning, changes) }
    let impacts = null
    let bolts = null
    // The peer's shot: its flash and sound on this copy (set once they're built).
    let remote = { shot = null }
    if options["socket"] {
        // Oriented: each hit carries its splash frame to the peer.
        impacts = shared_impact({ socket = options.socket name = options.weapon_id + ".plasma" apply = apply_plasma_impact
            oriented = true })
        // Shots in order, each its muzzle pose and the velocity of what the
        // gun rides: the peer's bolt only shows
        // (its flash and sound play on this copy of the rifle).
        bolts = shared_impact({ socket = options.socket name = options.weapon_id + ".bolts" oriented = true velocity = true
            apply = fn(position, amount, rotation, velocity) {
                if remote.shot { remote.shot() }
                launch_plasma_bolt({ pose = { translation = position rotation_quat_xyzw = rotation } source_velocity = velocity
                    ghost = true impact = fn(point, damage, splash) {} })
            } })
    }
    let flash = plasma_muzzle_flash({ name = label })
    let flash_root = flash.root
    // Until it has its own: the laser pistol's semi-auto shot at half its
    // volume, restarting with each bolt.
    let shot_sound = AudioClip.wav("assets/audio/tool/laser_machine_pistol_A.0.wav") {
        name = label + "_shot_sound" AudioGain(SHOT_GAIN)
    }
    let muzzle = T.position(MUZZLE[0], MUZZLE[1], MUZZLE[2]) { name = label + "_muzzle" flash_root AudioOutput { shot_sound } }
    // The peer's rifle is this one, carried by their hand (shared grab), so
    // its own muzzle is where their shot leaves.
    remote.shot = fn() {
        flash.play()
        shot_sound.play()
    }
    let vents = plasma_rifle_overheated({ name = label })
    let vents_root = vents.root
    let tool = T {
        name = label + "_tool"
        Raycastable.disabled()
        muzzle
        vents_root
    }
    let bucket = options["opaque_bucket"]
    let glow = coil_glow_material()
    let model = T {
        name = label + "_model"
        Raycastable.disabled()
        T.position(0.0, 0.0, 0.05).rotation(0.0, Math.pi, 0.0).scale(PISTOL_SCALE, PISTOL_SCALE, PISTOL_SCALE) {
            GLTF("assets/models/sakura-machine-pistol.glb") { name = label + "_pistol" ship_environment_material(bucket) }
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
    let mounted = options["mounted"] == true
    let unlimited = options["unlimited"] == true || mounted
    let shots = PLASMA_CELL_SHOTS
    if options["shots"] != null { shots = options.shots }

    // now: the rifle's clock, advanced only while the tick runs (trigger
    // held, venting, or shots still inside the heat window), so an idle
    // rifle costs nothing; time it skips is time nothing needed counting.
    // last: when the last shot left. shots: bolts in the current burst.
    // recent: times of the shots inside the heat window. ammo: charge left.
    // An NPC holder's gate and shot callback (set_scripted_fire), and the
    // mode it last asked for (only passed back to the callback).
    let script = { can_fire = null shot = null mode = "burst" }
    let state = { trigger_held = false user = null now = 0.0 last = -10.0 shots = 0 fired = 0
        recent = [] venting = false vent_until = 0.0 clock = null pointer = null hand = "" grab = null
        ammo = shots effects = true }

    let counter = { text = null shown = -1 }
    let restock = { timer = null }
    let restock_rate = options["restock_beats_per_second"]
    fn show_ammo() {
        if !counter.text || counter.shown == state.ammo { return }
        counter.text.set_text("" + state.ammo)
        counter.shown = state.ammo
    }
    fn set_ammo(amount: f32) {
        state.ammo = Math.clamp(Math.floor(amount), 0, PLASMA_CELL_SHOTS)
        show_ammo()
        if state.grab { state.grab.set_ammo(state.ammo) }
        if restock.timer && state.ammo == 0 { restock.timer.start() }
    }

    fn fire(user: any) -> any {
        if !unlimited && state.ammo <= 0 { return false }
        if can_fire && !can_fire(user) { return false }
        if user == null && script.can_fire && !script.can_fire() { return false }
        if state.grab && state.grab.state.owner != options.rank { return false }
        let pose = muzzle.world_trs()
        if state.shots > 0 {
            let ramp = state.shots / SPREAD_SHOTS
            if ramp > 1.0 { ramp = 1.0 }
            pose = scatter(pose, MIN_SPREAD + (MAX_SPREAD - MIN_SPREAD) * ramp, state.fired * 1.618 + 0.5)
        }
        state.shots = state.shots + 1
        state.fired = state.fired + 1
        if !unlimited { set_ammo(state.ammo - 1) }
        // Effects off (an NPC nobody can see): no flash, sound or bolt; the
        // shot still counts, and its hit is the NPC's own hitscan.
        if state.effects {
            flash.play()
            shot_sound.play()
            let impact = null
            if impacts { impact = fn(point, amount, rotation) { impacts.hit(point, amount, rotation) } }
            else if options["world_damage"] == false { impact = fn(point, amount, rotation) { show_plasma_impact(point, rotation) } }
            // From a moving vehicle, the bolt keeps its speed.
            let velocity = muzzle.carrier_velocity()
            launch_plasma_bolt({ pose = pose source_velocity = velocity impact = impact on_hit = options["on_hit"]
                source_tool = tool source_user = user })
            if bolts && user != null {
                bolts.send(pose.translation, 0.0, pose.rotation_quat_xyzw, velocity)
            }
        }
        if user == null && script.shot { script.shot(pose, script.mode) }
        return true
    }
    fn overheat() {
        state.venting = true
        state.vent_until = state.now + tuning.vent_seconds
        state.recent = []
        state.shots = 0
        vents.start()
    }
    fn shoot() {
        // Hold the cadence across frames, but never queue a second shot
        // after a hitch.
        let interval = fire_interval(tuning, state.shots)
        if state.now - state.last < 2.0 * interval { state.last = state.last + interval } else { state.last = state.now }
        state.clock.bypass(false)
        if !fire(state.user) { return }
        state.recent.push(state.now)
        if len(state.recent) >= tuning.overheat_shots { overheat() }
    }
    state.clock = on(world, "FrameTick", fn(event) {
        state.now = state.now + event.dt_sec
        if state.venting {
            if state.now < state.vent_until { return }
            state.venting = false
            vents.stop()
        }
        // Forget shots that have left the heat window.
        let kept = []
        for t in state.recent {
            if state.now - t < tuning.heat_window { kept.push(t) }
        }
        state.recent = kept
        if state.trigger_held {
            if state.now - state.last >= fire_interval(tuning, state.shots) { shoot() }
        } else if len(state.recent) == 0 {
            state.clock.bypass(true)
        }
    })
    state.clock.bypass(true)

    fn use_start(user: any) {
        if state.trigger_held { return }
        state.trigger_held = true
        state.user = user
        state.shots = 0
        state.clock.bypass(false)
        // Taps can't beat the spin-up's first interval; a tap too soon fires
        // when it's up (the tick checks while held).
        if !state.venting && state.now - state.last >= fire_interval(tuning, 0.0) { shoot() }
    }
    fn use_end() {
        state.trigger_held = false
        state.shots = 0
    }

    if mounted {
        let root = T {
            name = label
            tool
            model
        }
        fn connect_mounted(group: any, address: str) {
            if impacts { impacts.connect(group, address) }
            if bolts { bolts.connect(group, address) }
        }
        fn disconnect_mounted() {
            use_end()
            if impacts { impacts.disconnect() }
            if bolts { bolts.disconnect() }
        }
        return { root = root use_start = use_start use_end = use_end connect = connect_mounted disconnect = disconnect_mounted tune = tune }
    }

    // Pushing a plasma cell into the handle uses it up and refills the rifle,
    // but only while a player holds it.
    let cell_well = Zone.cube([0.03, 0.045, 0.04]).enable_events() { name = label + "_cell_well" }
    on(cell_well, "ZoneEntered", fn(event) {
        if unlimited || !state.pointer || (state.grab && state.grab.state.owner != options.rank) { return }
        let cell = claim_magazine(event, PLASMA_AMMO_KIND)
        if !cell { return }
        let rounds = cell.rounds
        cell.remove_subtree()
        set_ammo(rounds)
    })
    // The charge left, on the back of the top cover facing the holder;
    // hidden from afar like the model.
    let count_spot = T.position(-0.018, 0.12, 0.132).scale(0.018, 0.018, 0.018) { Raycastable.disabled() }
    if !unlimited {
        let count_text = Text {
            name = label + "_ammo_count"
            "" + state.ammo
            C.rgba(0.45, 0.9, 1.0, 1.0)
            emissive_surface()
            EM.on().intensity(3.0)
        }
        count_spot.attach(count_text)
    }
    let ammo_view = T { count_spot }
    let grip = T.rotation_quat(0.5, -0.5, -0.5, 0.5) {
        name = label + "_grip"
        Selectable.off()
        Grabbable.to_hand(true).hand_offset([0.0, 0.0, -0.105]).tool(true) {}
        T.scale(0.16, 0.16, 0.3) {
            Zone.cube([0.5, 0.5, 0.5]) { Raycastable.enabled() }
        }
        tool
        // Hidden beyond options.hide_beyond (weapon_lod).
        weapon_lod(options["hide_beyond"], model)
        T.position(CELL_WELL[0], CELL_WELL[1], CELL_WELL[2]) { cell_well }
        weapon_lod(options["hide_beyond"], ammo_view)
    }
    if !unlimited {
        counter.text = grip.query("[name='" + label + "_ammo_count']")
        counter.shown = state.ammo
    }
    // One weapon fits on each thigh slot (avatar_equipment.mms).
    grip.equipment_kind = "weapon"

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

    if options["npc"] == true {
        // The machine pistol's NPC interface (ship_machine_pistol's assembly),
        // so mitten_weapon_slot can hold and fire it. NPC rifles aren't shared.
        let assembly = T {
            name = label + "_assembly"
            grip
        }
        assembly.grip = grip
        let grip_rest = grip.trs()
        assembly.reset_grip = fn() { grip.trs(grip_rest) }
        assembly.player_holds = fn() { return state.pointer != null }
        assembly.take_from_player = fn() {
            if !state.pointer { return false }
            state.pointer = null
            use_end()
            assembly.attach(grip)
            grip.trs(grip_rest)
            return true
        }
        assembly.player_grab = fn(pointer) {
            state.pointer = pointer
            state.hand = "Desktop"
            if options["left_pointer"] != null && pointer == query(options.left_pointer) { state.hand = "Left" }
            if options["right_pointer"] != null && pointer == query(options.right_pointer) { state.hand = "Right" }
        }
        assembly.rounds = fn() {
            if unlimited { return PLASMA_CELL_SHOTS }
            return state.ammo
        }
        assembly.capacity = fn() { return PLASMA_CELL_SHOTS }
        assembly.ammo_kind = PLASMA_AMMO_KIND
        assembly.reload = fn(rounds) { set_ammo(rounds) }
        assembly.set_scripted_fire = fn(gate, callback) { script.can_fire = gate script.shot = callback }
        assembly.fire_start = fn() {
            use_start(null)
            return true
        }
        assembly.fire_end = fn() { use_end() }
        assembly.set_mode = fn(mode) { script.mode = mode }
        assembly.muzzle_pose = fn() { return muzzle.world_trs() }
        assembly.tune = tune
        // Off while nobody can see the NPC: shots skip their flash, sound and
        // bolt (about 30 effect callbacks and 95 components each).
        fn set_effects(on: bool) { state.effects = on }
        return { root = assembly grip = grip assembly = assembly use_start = use_start use_end = use_end tune = tune
            set_effects = set_effects }
    }
    if !options["socket"] && options["restock_alone"] != true { return { root = grip grip = grip use_start = use_start use_end = use_end tune = tune } }
    // The charge rides the grab sync, as the pistols' ammo does.
    let stock = null
    if !unlimited {
        stock = { capacity = shots on_taken = fn() {
            if restock.timer && options["return_when_taken"] { restock.timer.start() }
        } on_released = fn(due) {
            if restock.timer { restock.timer.restart(due) }
        } apply = fn(amount, returned) {
            if returned {
                use_end()
                if restock.timer { restock.timer.cancel() }
            }
            state.ammo = Math.clamp(Math.floor(amount), 0, PLASMA_CELL_SHOTS)
            show_ammo()
        } }
    }
    let grab = shared_grabbable({ socket = options.socket name = options.weapon_id + ".grip" target = grip
        rank = options.rank mounts = options["mounts"] stock = stock loose = options["loose"] })
    state.grab = grab
    if stock && restock_rate != null {
        restock.timer = weapon_restock(label, restock_rate, grab.restock, options["restock_seconds"])
        grab.root.attach(restock.timer.root)
    }
    fn connect(group: any, address: str) {
        grab.connect(group, address)
        impacts.connect(group, address)
        bolts.connect(group, address)
    }
    fn disconnect() {
        use_end()
        grab.disconnect()
        impacts.disconnect()
        bolts.disconnect()
    }
    return { root = grab.root grip = grip use_start = use_start use_end = use_end bind_pointer = grab.bind_pointer
        connect = connect disconnect = disconnect tune = tune }
}
