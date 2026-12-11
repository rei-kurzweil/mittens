import { make_rooftop_player } from "./characters/rooftop_player.mms"
import { splat_shield } from "./splat_shield.mms"
import { player_death } from "./player_death.mms"
import { ship_machine_pistol, laser_damage_scale, machine_pistol_shield_damage } from "./weapons/ship_machine_pistol.mms"
import { plasma_rifle } from "./weapons/plasma_rifle.mms"
import { PLASMA_HEALTH, PLASMA_SHIELD } from "./projectiles/plasma_bolt.mms"
import { burn_rocket_fuel, rocket_fuel_bar } from "./characters/rocket_fuel.mms"
import { after_seconds, practice_combat } from "./characters/target_combat.mms"
import { mitten_weapon_slot } from "./characters/mitten_equipment.mms"
import { mitten_driver } from "./characters/mitten_driver.mms"
import { mitten_right_wrist_basis, pistol_grip } from "./poses/bisket/pistol_grip.mms"
import { seated_lower_body_pose } from "./poses/mitten/floor-seated.pose.mms"
import { lie_down, get_up } from "./characters/downed.mms"
import { secondary_motion_visibility } from "./characters/secondary_motion_visibility.mms"
import { mitten_leg_rockets, install_silver_leg_rockets, mount_silver_leg_rockets } from "./characters/mitten_leg_rockets.mms"
import { ammo_available, ammo_in_reach, nearest_ammo, take_ammo } from "./characters/mitten_ammo_supply.mms"

// Local, single-player versions of the arena's combat rules
// (shared_player_health.mms): pistol hits take 1 of 10 points. Rocket
// splash within 2 m takes 4.9 points (49%) and 50 shield, so two close hits
// leave a sliver; out to 6 m it takes 25 shield only.
// Damage cues: 1 health, 2 shield, 3 both.
let FULL = 10.0
let INNER_BLAST = { radius = 4.0 shield = 60.0 health = 5.88 }
let OUTER_BLAST = { radius = 12.0 shield = 30.0 health = 0.0 }
// A pistol point's worth of shield, as on Mitten's own shield.
let SHIELD_PER_POINT = 10.0
// Players are down for 30 s and NPCs for a minute (the death burst,
// player_death at 2 beats per second, lasts the first six), lying on the
// ground (downed.mms). practice_health's respawn_seconds option overrides it.
let RESPAWN_SECONDS = 30.0
let NPC_RESPAWN_SECONDS = 60.0
let AIM_TURN_SECONDS = 0.6
let SHOT_HALF_WIDTH = 0.35
// A solid this close in front of the player's chest is the player's own
// body or hitbox, not cover.
let COVER_MARGIN = 0.6
// The NPC's right hand, in head-target space: it pivots on the shoulder,
// a little short of full reach so the elbow bends down, and yaws a quarter
// turn so the palm faces left around the pistol grip.
let SHOULDER = [0.18, -0.24, -0.05]
let HAND_REACH = 0.40
let HAND_DROP = 0.05
let HAND_YAW = Math.pi / 2.0
// The physics NPC's wander: kick strength (m/s per sqrt second), leak back
// toward a stop (per second) and a speed cap (m/s). Typical speed is about
// WANDER_KICK / sqrt(2 * WANDER_LEAK), here ~0.8 m/s.
let WANDER_KICK = 1.0
let WANDER_LEAK = 0.8
let WANDER_MAX_SPEED = 1.5
// How long a patrolling NPC hunts where it last saw its target.
let HUNT_SECONDS = 12.0
// Distance from the driver's door at which the NPC can get back in.
let BOARD_DISTANCE = 1.4
// How close an unarmed NPC gets to the player before taking their weapon.
let TAKE_REACH = 0.9
// Metres per second (15% under the original 2.28).
let RUN_SPEED = 1.94
// With a rocket on each leg: running speed factor, and the flight taken
// when attacked (climb, hover, descend; then a cooldown).
let ROCKET_SPEED_SCALE = 1.6
let FLIGHT_HEIGHT = 3.0
let FLIGHT_CLIMB_SPEED = 3.5
let FLIGHT_DESCENT_SPEED = 1.8
let FLIGHT_HOVER_SECONDS = 3.0
let FLIGHT_COOLDOWN_SECONDS = 6.0
// Seconds between looks for a cabinet when leg slots are empty.
let RESUPPLY_RETRY_SECONDS = 2.0
// Combat aiming (antagonist): an underdamped spring on yaw and pitch, so a
// quick turn overshoots or stops short before it settles, toward a target
// offset by a small error re-rolled every AIM_ERROR_SECONDS. Shots fire on
// their own schedule, so aim still in motion misses.
let AIM_FREQUENCY = 14.0
// Below 1 overshoots: about 25% at 0.4, first peak in about a quarter second.
let AIM_DAMPING = 0.4
let AIM_ERROR_YAW = 0.05
let AIM_ERROR_PITCH = 0.03
let AIM_ERROR_SECONDS = 0.5
// options.arrival: the NPC drops from a ledge to its position under this.
let ARRIVAL_GRAVITY = 9.8
// options.ground: a ray straight down from this far ahead of each step and
// this high, reaching this deep, must find floor; a miss is a hole.
let GROUND_PROBE_AHEAD = 0.45
let GROUND_PROBE_HEIGHT = 0.6
let GROUND_PROBE_DEPTH = 1.2
// With no way round a hole, stand and plan again after this long.
let REPLAN_RETRY_SECONDS = 1.0

// Rotate v by the unit quaternion q (xyzw).
fn rotate(q, v) {
    let ix = q[3] * v[0] + q[1] * v[2] - q[2] * v[1]
    let iy = q[3] * v[1] + q[2] * v[0] - q[0] * v[2]
    let iz = q[3] * v[2] + q[0] * v[1] - q[1] * v[0]
    let iw = -q[0] * v[0] - q[1] * v[1] - q[2] * v[2]
    return [
        ix * q[3] - iw * q[0] - iy * q[2] + iz * q[1],
        iy * q[3] - iw * q[1] - iz * q[0] + ix * q[2],
        iz * q[3] - iw * q[2] - ix * q[1] + iy * q[0],
    ]
}

fn noise(value) {
    let raw = Math.sin(value * 12.9898 + 78.233) * 43758.5453
    return raw - Math.floor(raw)
}

// bar: a health_bar. center: the transform splash distance is measured from.
// on_damage(cue), on_death(), on_respawn() and respawn_seconds are optional.
// hit(points) is a shot that lands and blast(point) a rocket explosion; with
// a charged energy shield worn (wear_shields(source), source() returning the
// worn shield or null) shots drain the shield instead of health, and a blast
// takes its shield share from the shield while its health share always gets
// through. damage(amount, cue) is health damage itself.
export fn practice_health(bar, center, options) {
    let state = { points = FULL shields = null }
    fn callback(name) { if options { return options[name] } return null }
    fn cue(value) {
        let on_damage = callback("on_damage")
        if on_damage { on_damage(value) }
    }
    fn worn_shield() {
        if !state.shields { return null }
        let shield = state.shields()
        if shield && shield.integrity() > 0.0 { return shield }
        return null
    }
    let events = T {}
    let respawn_seconds = RESPAWN_SECONDS
    if options && options["respawn_seconds"] != null { respawn_seconds = options.respawn_seconds }
    let revive = after_seconds(events, respawn_seconds, "Revive")
    let timers = T { events revive }
    timers
    fn alive() { return state.points > 0.0 }
    fn damage(amount, cue) {
        if !alive() || amount <= 0.0 { return }
        state.points = Math.clamp(state.points - amount, 0.0, FULL)
        // Fractional damage can leave a rounding sliver; treat it as zero.
        if state.points < 0.001 { state.points = 0.0 }
        bar.set_health(state.points / FULL)
        let on_damage = callback("on_damage")
        if on_damage { on_damage(cue) }
        if state.points == 0.0 {
            revive.play()
            player_death(center.world_trs().translation, 2.0)
            let on_death = callback("on_death")
            if on_death { on_death() }
        }
    }
    // The rocket blast ring (its shield and health damage) reaching center
    // from an explosion at point, or null beyond the outer ring.
    fn blast_at(point) {
        let c = center.world_trs().translation
        let x = point[0] - c[0]
        let y = point[1] - c[1]
        let z = point[2] - c[2]
        let d2 = x * x + y * y + z * z
        if d2 <= INNER_BLAST.radius * INNER_BLAST.radius { return INNER_BLAST }
        if d2 <= OUTER_BLAST.radius * OUTER_BLAST.radius { return OUTER_BLAST }
        return null
    }
    fn hit(points) {
        if !alive() || points <= 0.0 { return }
        let shield = worn_shield()
        if shield {
            shield.take_damage(points * SHIELD_PER_POINT)
            cue(2.0)
            return
        }
        damage(points, 1.0)
    }
    fn blast(point) {
        let ring = blast_at(point)
        if !ring || !alive() { return }
        let shield = worn_shield()
        if shield && ring.shield > 0.0 {
            shield.take_damage(ring.shield)
            if ring.health <= 0.0 { cue(2.0) }
        }
        if ring.health > 0.0 { damage(ring.health, 1.0) }
    }
    on(events, "DataEvent", fn(event) {
        if event != "Revive" { return }
        state.points = FULL
        bar.set_health(1.0)
        let on_respawn = callback("on_respawn")
        if on_respawn { on_respawn() }
    })
    return { root = timers alive = alive damage = damage blast_at = blast_at hit = hit blast = blast
        fraction = fn() { return state.points / FULL }
        wear_shields = fn(source) { state.shields = source } }
}

// A rooftop player that wanders (or, without physics, strafes left and
// right), wears an energy shield and takes pistol and rocket damage. It drops the shield when it goes down and
// comes back with a fresh one.
// Required: prefix, avatar, use_xr, use_desktop, position, yaw (the head's
// starting yaw; 0 faces -Z).
// Optional:
//   physics      walk under gravity with a sliding capsule (default false).
//                Alone, it wanders in a brown-noise pattern and may wander off
//                the edge. With an armory, patrol or vehicle it walks its routes
//                under gravity instead, colliding like the player, so it can
//                fall into holes (fall damage is not modelled yet).
//   strafe       without physics: metres either side of position (default 2.5)
//   speed        without physics: radians per second of the sweep (default 1.2)
//   player       a transform to aim at: the NPC turns to face it and fires
//                a machine pistol held in its right hand, alternating 30 s
//                of single shots every 5 s with 30 s of 1.5 s auto bursts
//   weapon       "pistol" (the default), "auto_pistol" (the full-auto machine
//                pistol: mitten_antagonist fires it in strings) or "plasma": a plasma rifle instead,
//                firing bolts (it spins up and overheats as a player's does).
//                Either runs out: under half full, an NPC on foot walks to
//                the nearest magazine or plasma cell left in the scene
//                (mitten_ammo_supply.mms) and reloads; it respawns full.
//   combat      optional controller factory such as mitten_antagonist
//   player_alive() optional gate for the antagonist
//   armory      an optional mitten_armory. Players can take the NPC's weapon,
//               and the NPC follows the shortest available route to a loaded gun.
//               With none to collect it rides its vehicle until one turns up, or
//               without a vehicle walks up to the player and takes theirs.
//   retreat(here, player) optional route to cover after a shield or body hit.
//   rocket_supply an optional mitten_rocket_supply. With empty thigh slots the NPC
//               leaves its patrol (not cover, rearming or a fight with someone
//               in view) for the nearest cabinet with rounds. A round on each leg runs faster and flies
//               up when attacked.
//   starter_leg_rockets equips silver rounds when the rig is ready.
//   on_player_hit(points)  called for each shot that lands on the player
//   on_down()    called each time the NPC goes down
//   on_lie_down(kind) called once the downed body lies "back" or "side"
//   on_respawn() called each time the NPC gets back up, back where it
//                first stood (or at its vehicle's door, to board again)
//   on_shot(pose, mode) called for each shot the NPC fires (muzzle pose,
//                "semi"/"burst"/"auto"), e.g. to replay it on a peer
//   health_view (the bar faces it), on_damage(cue)
//   seated       sit (Mitten's floor-seated pose, no leg IK) instead of
//                standing, e.g. in a vehicle seat; position is then the root
//                in the seat's parent space
//   vehicle      { chassis, seat, door, ground_y } with seated: the caller attaches
//                root to chassis at seat (chassis space). Going down ejects
//                the NPC beside the door (chassis space; on the ground);
//                after respawning it walks back to the door, which may be
//                moving, and gets back in, aiming and firing throughout.
//                ground_y (default 0) is her root's height off the truck.
//                truck is the optional drive input target. turn_bounds marks
//                the limits of the driving area for repositioning.
//                Without seated the NPC walks to the door first. claim_driver
//                reserves a networked truck; board_enabled can gate boarding.
//                set_vehicle_chassis(chassis) moves her to another vehicle
// The NPC's root may ride a moving, turned parent (a truck's chassis): it
// aims in world space and turns relative to that parent.
export fn practice_target(options) {
    let physics = options["physics"] == true
    // physics alone wanders under gravity; with routes (an armory, a patrol or
    // a vehicle) the NPC walks them under gravity instead: a gravity walker.
    let wanders = physics && !options["armory"] && !options["patrol"] && !options["vehicle"]
    let gravity_walker = physics && !wanders
    let armory = options["armory"]
    let gait = null
    // A running gait: up to 1.0 m of foot travel per step (stride times
    // step_scale, the most WalkingIK allows) so the feet keep up at
    // RUN_SPEED and with leg rockets at 1.6 times that.
    if armory || options["patrol"] || options["vehicle"] {
        gait = { stride = 0.5 step_scale = 2.0 step_height = 0.09 step_duration = 0.2 }
    }
    let npc = make_rooftop_player({
        prefix = options.prefix local_player = false avatar = options.avatar
        use_xr = options.use_xr use_desktop = options.use_desktop opaque_bucket = "near"
        show_health = true health_view = options["health_view"] shield_mount = true
        // The untracked left arm rests in the relaxed pose.
        physics = physics relaxed_pose = true seated_pose = options["seated"] == true walking_ik = gait
    })
    let strafe = 2.5
    if options["strafe"] != null { strafe = options.strafe }
    let speed = 1.2
    if options["speed"] != null { speed = options.speed }
    // How fast it walks a route (patrol, armory, climbs), before rockets.
    let travel_speed = RUN_SPEED
    if options["travel_speed"] != null { travel_speed = options.travel_speed }
    let on_damage = options["on_damage"]
    let player = options["player"]
    let vehicle = options["vehicle"]
    let driver = null
    if vehicle && vehicle["truck"] && player && !vehicle["manual_drive"] { driver = mitten_driver(vehicle, player) }
    let activity = { tick = null moving_to_destination = false attacking_target = false flying = false arriving = false }
    fn any_activity() {
        return activity.moving_to_destination || activity.attacking_target || activity.flying || activity.arriving
    }
    fn set_activity(name, active) {
        if activity[name] == active { return }
        // Walking ends: a gravity walker stops rather than coasting.
        if name == "moving_to_destination" && !active && gravity_walker { steer(0.0, 0.0) }
        let was_active = any_activity()
        activity[name] = active
        let is_active = any_activity()
        if was_active != is_active { activity.tick.bypass(!is_active) }
    }
    // chase: unarmed with nothing to collect and no vehicle, so going for the
    // player's weapon (route then leads to the player).
    let rearm = { phase = null waypoint = 0 route = null pickup = null chase = false }
    // A walk to a cabinet for leg rockets (see rocket_supply).
    let resupply = { route = null waypoint = 0 cabinet = null retry = 0.0 }
    let retreat = options["retreat"]
    let patrol_options = options["patrol"]
    let patrol = { route = null waypoint = 0 corner = 0 engaged = false retry = 0.0
        last_seen = null hunting = false hunt_left = 0.0 }
    let cover = { route = null waypoint = 0 hold = false cooldown = false }
    // A walk to loose ammo: wanted once the weapon is under half full.
    let ammo = { wanted = false route = null waypoint = 0 pickup = null retry = 0.0 }
    let events = T {}
    let retry = null
    if armory { retry = after_seconds(events, 0.5, "FindWeapon") }
    let cover_hold = null
    let cover_cooldown = null
    if retreat {
        cover_hold = after_seconds(events, 2.5, "CoverHoldDone")
        cover_cooldown = after_seconds(events, 8.0, "CoverReady")
    }
    let bearing = null
    if driver { bearing = after_seconds(events, 0.2, "CheckBearing") }
    // yaw is the head's heading relative to the NPC's parent; aim_yaw is the
    // world heading of the last aim, for the shot check; frame is the NPC's
    // root frame once built, whose parent may turn.
    let state = { shield = null time = 0.0 yaw = options.yaw aim_yaw = options.yaw pitch = 0.0 steps = 0
        walk_x = 0.0 walk_z = 0.0 frame = null seated = false waiting_for_seat = false speed_scale = 1.0 stepped = false
        yaw_rate = 0.0 pitch_rate = 0.0 error_yaw = 0.0 error_pitch = 0.0 error_time = 0.0 error_rolls = 0 }
    // Arrival (options.arrival): waiting on the ledge, then falling; null once landed.
    let arrival = { phase = null time = 0.0 from = null fall_seconds = 0.0 }
    fn drop_shield() {
        if state.shield { state.shield.remove_subtree() }
        state.shield = null
    }
    fn wear_shield() {
        drop_shield()
        let shield = splat_shield(options.prefix + "_shield", 2.0, { worn = true observed = true })
        npc.shield_mount.attach(shield)
        shield.set_worn(true, true)
        state.shield = shield
    }
    let hooks = { death = null respawn = null set_chassis = null remove_ground = null eject = null approach = null
        refresh_motion = null resume_motion = null attacked = null evade = null resupply = null fly = null home = null
        wants_rockets = null }
    // Each fall alternates lying on the back and curling on the side. The
    // body lies down a moment after going down, once a vehicle has let go.
    let fall = { count = 0 kind = null }
    let lie_timer = after_seconds(events, 0.1, "LieDown")
    let respawn_seconds = NPC_RESPAWN_SECONDS
    if options["respawn_seconds"] != null { respawn_seconds = options.respawn_seconds }
    let health = practice_health(npc.health, npc.shield_mount, {
        on_damage = on_damage respawn_seconds = respawn_seconds
        on_death = fn() {
            drop_shield()
            if hooks.death { hooks.death() }
            if physics {
                let linear = npc.velocity.linear()
                npc.velocity.translate([-linear[0], 0.0, -linear[2]])
            }
            hooks.refresh_motion()
            lie_timer.play()
            if options["on_down"] { options.on_down() }
        }
        on_respawn = fn() {
            lie_timer.pause()
            get_up(npc)
            if hooks.home { hooks.home() }
            fall.kind = null
            patrol.route = null
            patrol.engaged = false
            patrol.retry = 0.0
            wear_shield()
            if hooks.respawn { hooks.respawn() }
            hooks.resume_motion()
            if options["on_respawn"] { options.on_respawn() }
        }
    })
    wear_shield()

    fn seek_cover() {
        // Every hit lands here: a chance to fly up first.
        if hooks.evade { hooks.evade() }
        if !retreat || !player || !health.alive() || rearm.phase || cover.route || cover.cooldown { return }
        let shield = 0.0
        if state.shield { shield = state.shield.integrity() }
        if health.fraction() >= 0.5 && shield >= 50.0 { return }
        let route = retreat(npc.root.world_trs().translation, player.world_trs().translation)
        if !route || route.length < 0.3 { return }
        cover.route = route
        cover.waypoint = 0
        cover.cooldown = true
        cover_cooldown.play()
        hooks.refresh_motion()
    }

    fn pistol_hit(hit) {
        if !health.alive() { return }
        let shield = hit.renderable.energy_shield
        if shield && shield == state.shield {
            shield.take_damage(machine_pistol_shield_damage(hit))
            if on_damage { on_damage(2.0) }
            seek_cover()
            if hooks.attacked { hooks.attacked() }
            return
        }
        if hit.renderable.player_hit_zone == npc.hit_zone {
            health.damage(laser_damage_scale(hit), 1.0)
            seek_cover()
            if hooks.attacked { hooks.attacked() }
        }
    }
    // A plasma bolt that struck this NPC's hit zone (its hit's other_zone,
    // or a zone tagged with it): the shield takes it while up, else health
    // (PLASMA_SHIELD, PLASMA_HEALTH).
    fn plasma_hit(hit) {
        if !health.alive() { return }
        let zone = hit["other_zone"]
        if !zone || (zone != npc.hit_zone && zone["player_hit_zone"] != npc.hit_zone) { return }
        let shield = state.shield
        if shield && shield.integrity() > 0.0 {
            shield.take_damage(PLASMA_SHIELD)
            if on_damage { on_damage(2.0) }
        } else {
            health.damage(PLASMA_HEALTH, 1.0)
        }
        seek_cover()
        if hooks.attacked { hooks.attacked() }
    }
    fn rocket_splash(point) {
        let blast = health.blast_at(point)
        if !health.alive() || !blast { return }
        let shield = state.shield
        let shield_hit = shield && shield.integrity() > 0.0
        if shield { shield.take_damage(blast.shield) }
        if blast.health > 0.0 {
            let cue = 1.0
            if shield_hit { cue = 3.0 }
            health.damage(blast.health, cue)
        } else if shield_hit && on_damage {
            on_damage(2.0)
        }
        if blast.health > 0.0 || shield_hit {
            seek_cover()
            if hooks.attacked { hooks.attacked() }
        }
    }
    // Damage decided on another machine, such as a peer's shots at a replica
    // of this NPC: shield takes shield_amount while charged (once it has
    // broken here, a point per SHIELD_PER_POINT reaches health instead), and
    // health takes points.
    fn take_damage(points, shield_amount) {
        if !health.alive() { return }
        let shield = state.shield
        if shield_amount > 0.0 {
            if shield && shield.integrity() > 0.0 {
                shield.take_damage(shield_amount)
                if on_damage { on_damage(2.0) }
            } else {
                points = points + shield_amount / SHIELD_PER_POINT
            }
        }
        if points > 0.0 { health.damage(points, 1.0) }
        seek_cover()
        if hooks.attacked { hooks.attacked() }
    }

    // Turning: the head target carries the whole rig (body, both arms and
    // the pistol). One update_transform per aim; the Transition tweens it.
    let turn = Transition { duration_beats(AIM_TURN_SECONDS * 2.0) ease_in_out_sine() replace_same_target() }
    if !options["combat"] { npc.head.attach(turn) }
    fn face(yaw) {
        // Take the short way round from the current heading.
        if yaw - state.yaw > Math.pi { yaw = yaw - 2.0 * Math.pi }
        if state.yaw - yaw > Math.pi { yaw = yaw + 2.0 * Math.pi }
        state.yaw = yaw
        npc.head.update_transform(npc.head.trs().translation, [0.0, yaw, 0.0], [1.0, 1.0, 1.0])
    }
    face(options.yaw)
    // Up/down aim: the right hand swings on the shoulder by `pitch` (positive
    // is up) and tilts with it, tweened like the turn.
    let raise = Transition { duration_beats(AIM_TURN_SECONDS * 2.0) ease_in_out_sine() replace_same_target() }
    if !options["combat"] { npc.right.attach(raise) }
    let wrist_basis = null
    if options.avatar == "mitten" { wrist_basis = mitten_right_wrist_basis() }
    fn aim_hand(pitch) {
        state.pitch = pitch
        let translation = [
            SHOULDER[0],
            SHOULDER[1] + Math.sin(pitch) * HAND_REACH - HAND_DROP,
            SHOULDER[2] - Math.cos(pitch) * HAND_REACH,
        ]
        let sa = Math.sin(pitch / 2.0)
        let ca = Math.cos(pitch / 2.0)
        let sb = Math.sin(HAND_YAW / 2.0)
        let cb = Math.cos(HAND_YAW / 2.0)
        let rotation = [sa * cb, ca * sb, sa * sb, ca * cb]
        if wrist_basis {
            let q = wrist_basis
            rotation = [ca * q[0] + sa * q[3], ca * q[1] - sa * q[2], ca * q[2] + sa * q[1], ca * q[3] - sa * q[0]]
        }
        npc.right.trs({
            translation = translation
            rotation_quat_xyzw = rotation
            scale = [1.0, 1.0, 1.0]
        })
    }

    // The right arm is held out with the pistol; the left arm relaxes.
    // set_effects: the NPC plasma rifle's, if it has one (see set_presented).
    let combat = { controller = null gun = null set_effects = null }
    fn shot(pose, mode) {
        if options["on_shot"] { options.on_shot(pose, mode) }
        if combat.controller && combat.controller["shot"] { combat.controller.shot(pose, mode) }
        if armory && !combat.gun.has_ammo() { emit_data(events, "GunEmpty") }
        if !ammo.wanted && !vehicle && combat.gun.low_on_ammo() {
            ammo.wanted = true
            ammo.retry = 0.0
            hooks.refresh_motion()
        }
    }
    fn disarmed() {
        if driver { driver.stop() }
        if hooks.eject { hooks.eject() }
        if combat.controller { combat.controller.stop() }
        npc.right_driver.set_pose_valid(false)
        rearm.phase = "seek"
        rearm.pickup = null
        rearm.route = null
        rearm.waypoint = 0
        rearm.chase = false
        cover.route = null
        cover.hold = false
        if cover_hold { cover_hold.pause() }
        hooks.refresh_motion()
        emit_data(events, "FindWeapon")
    }
    let sight = { elapsed = 2.0 visible = false }
    let motion_visibility = options["secondary_motion_observer"]
    let visibility = null
    if motion_visibility { visibility = secondary_motion_visibility(npc.model, npc.shield_mount, motion_visibility) }
    let sight_tick = on_global("FrameTick", fn(event) { sight.elapsed = sight.elapsed + event.dt_sec })
    fn can_attack() {
        if arrival.phase || !health.alive() || !combat.gun.has_ammo() || rearm.phase { return false }
        if (cover.route || cover.hold) && health.fraction() <= 0.5 { return false }
        if player && sight.elapsed >= 2.0 {
            sight.elapsed = 0.0
            let h = npc.head.world_trs().translation
            let origin = [h[0], h[1] + SHOULDER[1], h[2]]
            let p = player.world_trs().translation
            let d = [p[0] - origin[0], p[1] - origin[1], p[2] - origin[2]]
            let distance = Math.sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2])
            let hit = Physics.raycast(origin, d, distance)
            sight.visible = hit == null || hit.distance > distance - COVER_MARGIN
        }
        if player && !sight.visible { return false }
        return !state.seated || !driver || driver.can_fire()
    }
    if player {
        npc.left_driver.set_pose_valid(false)
        npc.right_driver.set_pose_valid(true)
        aim_hand(0.0)
        let weapon_name = options["weapon_name"]
        if !weapon_name { weapon_name = options.prefix + "_pistol" }
        let weapon = null
        if options["weapon"] == "plasma" {
            let rifle = plasma_rifle(weapon_name, {
                npc = true opaque_bucket = "near" world_damage = options["world_damage"]
                left_pointer = "#local_left_pointer" right_pointer = "#local_right_pointer" user = "#local_avatar"
            })
            weapon = rifle.assembly
            combat.set_effects = rifle.set_effects
        } else {
            weapon = ship_machine_pistol(weapon_name, {
                opaque_bucket = "near" ammunition = 128 full_auto = options["weapon"] == "auto_pistol"
                on_hit = fn(hit) { if hit.source_user != null { pistol_hit(hit) } }
                world_damage = options["world_damage"]
                shared_impacts = options["shared_impacts"]
                left_pointer = "#local_left_pointer" right_pointer = "#local_right_pointer" user = "#local_avatar"
            })
        }
        if !armory {
            for grab in weapon.grip.query_all("grabbable") { grab.remove_subtree() }
        }
        let grip_offset = [0.0, 0.0, -0.105]
        if wrist_basis { grip_offset = [-0.018, 0.0, -0.105] }
        let gun_mount = T.position(grip_offset[0], grip_offset[1], grip_offset[2]) {
            name = options.prefix + "_gun_mount"
        }
        let mount = gun_mount
        if wrist_basis {
            // Cancel the bone basis for the prop, and follow the solved wrist.
            let q = wrist_basis
            mount = T.rotation_quat(-q[0], -q[1], -q[2], q[3]) { gun_mount }
        }
        npc.right.attach(mount)
        on(npc.model, "GLTFInitialized", fn(event) {
            pistol_grip(event.gltf, "Right")
            if wrist_basis {
                let wrist = event.gltf.query("#J_Bip_R_Hand")
                if wrist { wrist.attach(mount) }
            }
        })
        combat.gun = mitten_weapon_slot(gun_mount, armory, can_attack, shot, disarmed, wrist_basis != null)
        combat.gun.equip(weapon, false)
    }
    // Shots leave from about shoulder height under the head.
    fn shoulder_world() {
        let h = npc.head.world_trs().translation
        return [h[0], h[1] + SHOULDER[1], h[2]]
    }
    // The heading of the NPC's frame in the world (its parent's turn).
    fn frame_yaw() {
        if !state.frame { return 0.0 }
        let q = state.frame.world_trs().rotation_quat_xyzw
        return 2.0 * Math.atan2(q[1], q[3])
    }
    // A step of the aim spring toward target from current, returning the new
    // angle; rate is the field of state holding that axis's angular velocity.
    fn spring_step(current, target, rate, dt) {
        let w = AIM_FREQUENCY
        state[rate] = state[rate] + (w * w * (target - current) - 2.0 * AIM_DAMPING * w * state[rate]) * dt
        return current + state[rate] * dt
    }
    // The antagonist moves the real muzzle toward the target. The legacy
    // practice profile takes a single aim sample and lets its rig tween to it.
    // With dt the muzzle follows the aim spring (fast and imprecise);
    // otherwise max_step limits each axis's turn.
    fn aim_at_player(max_step, dt) {
        let origin = shoulder_world()
        if max_step != null { origin = combat.gun.muzzle_pose().translation }
        let p = player.world_trs().translation
        let dx = p[0] - origin[0]
        let dz = p[2] - origin[2]
        state.aim_yaw = Math.atan2(-dx, -dz)
        let yaw = state.aim_yaw - frame_yaw()
        let pitch = Math.atan2(p[1] - origin[1], Math.sqrt(dx * dx + dz * dz))
        if dt != null {
            dt = Math.clamp(dt, 0.0, 0.05)
            state.error_time = state.error_time - dt
            if state.error_time <= 0.0 {
                let seed = state.error_rolls * 7.31 + options.position[0] * 3.7 + options.position[2] * 1.9
                state.error_yaw = (noise(seed) * 2.0 - 1.0) * AIM_ERROR_YAW
                state.error_pitch = (noise(seed + 17.0) * 2.0 - 1.0) * AIM_ERROR_PITCH
                state.error_rolls = state.error_rolls + 1
                state.error_time = AIM_ERROR_SECONDS
            }
            let delta = yaw + state.error_yaw - state.yaw
            delta = Math.atan2(Math.sin(delta), Math.cos(delta))
            yaw = spring_step(state.yaw, state.yaw + delta, "yaw_rate", dt)
            pitch = spring_step(state.pitch, pitch + state.error_pitch, "pitch_rate", dt)
        } else if max_step != null {
            let delta = yaw - state.yaw
            yaw = state.yaw + Math.clamp(Math.atan2(Math.sin(delta), Math.cos(delta)), -max_step, max_step)
            pitch = state.pitch + Math.clamp(pitch - state.pitch, -max_step, max_step)
        }
        face(yaw)
        aim_hand(pitch)
    }
    fn shot_lands(pose) {
        let s = shoulder_world()
        let c = Math.cos(state.pitch)
        let f = [-Math.sin(state.aim_yaw) * c, Math.sin(state.pitch), -Math.cos(state.aim_yaw) * c]
        if pose {
            s = pose.translation
            f = rotate(pose.rotation_quat_xyzw, [0.0, 0.0, -1.0])
        }
        let p = player.world_trs().translation
        let d = [p[0] - s[0], p[1] - s[1], p[2] - s[2]]
        let along = d[0] * f[0] + d[1] * f[1] + d[2] * f[2]
        let off = [d[0] - f[0] * along, d[1] - f[1] * along, d[2] - f[2] * along]
        let miss = Math.sqrt(off[0] * off[0] + off[1] * off[1] + off[2] * off[2])
        if along <= 0.0 || miss >= SHOT_HALF_WIDTH || (pose && along > 60.0) { return false }
        // Only check solid cover on a shot that can actually reach the player.
        let distance = Math.sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2])
        if pose { d = f distance = along }
        let hit = Physics.raycast(s, d, distance)
        return hit == null || hit.distance > distance - COVER_MARGIN
    }

    if combat.gun {
        let controller = options["combat"]
        if !controller { controller = practice_combat }
        combat.controller = controller({
            name = options.prefix gun = combat.gun aim = aim_at_player shot_lands = shot_lands
            on_player_hit = options["on_player_hit"] player_alive = options["player_alive"]
            can_attack = can_attack
            aiming = fn(active) { set_activity("attacking_target", active) }
        })
        if combat.controller["attacked"] {
            hooks.attacked = fn() {
                sight.elapsed = 2.0
                combat.controller.attacked()
            }
        }
        hooks.death = fn() {
            combat.controller.stop()
            cover.route = null
            cover.hold = false
            if cover_hold { cover_hold.pause() }
        }
        hooks.respawn = fn() {
            // Back up with a full weapon (an armory's weapons keep their count).
            ammo.wanted = false
            ammo.pickup = null
            ammo.route = null
            if !armory { combat.gun.refill() }
            if !rearm.phase { combat.controller.start() }
        }
    }

    // options.ground = { plan(here, goal), mark_hole(point) }: while walking
    // a route, one downward ray at a time looks for the floor just ahead
    // (a raycast against renderables, answered about a frame later). Where
    // it is missing (a hole cut in the deck) the hole goes to the planner and
    // the route is planned again around it before the next step.
    let ground = options["ground"]
    let probe = { ray = null root = null pending = false point = null replan = false wait = 0.0 }
    if ground {
        let ray = Raycast.event_driven().parent_forward(true).nearest_hit_only(true).max_distance(GROUND_PROBE_DEPTH) {
            name = options.prefix + "_ground_ray"
        }
        probe.ray = ray
        // Turned so the ray's forward (-Z) points down.
        probe.root = T.rotation(-Math.pi / 2.0, 0.0, 0.0) { name = options.prefix + "_ground_probe" ray }
        on(ray, "RayIntersected", fn(event) {
            if event.raycaster == ray { probe.pending = false }
        })
        on(ray, "RayMissed", fn(event) {
            if !probe.pending { return }
            probe.pending = false
            ground.mark_hole(probe.point)
            probe.replan = true
        })
    }
    fn probe_ahead(here, dx, dz, distance) {
        if !probe.ray || probe.pending || probe.replan { return }
        let ax = here[0] + dx / distance * GROUND_PROBE_AHEAD
        let az = here[2] + dz / distance * GROUND_PROBE_AHEAD
        probe.point = [ax, here[1], az]
        probe.root.set_translation([ax, here[1] + GROUND_PROBE_HEIGHT, az], "world")
        probe.pending = true
        probe.ray.request_raycast()
    }

    // Gravity walkers: the horizontal walking velocity, leaving Y to gravity.
    // A frame without a step stops them (see the activity tick).
    fn steer(vx, vz) {
        let linear = npc.velocity.linear()
        npc.velocity.translate([vx - linear[0], 0.0, vz - linear[2]])
    }
    fn walk_to(destination, dt, follow_height) {
        let here = npc.root.world_trs().translation
        let dx = destination[0] - here[0]
        let dz = destination[2] - here[2]
        let distance = Math.sqrt(dx * dx + dz * dz)
        if distance < 0.08 {
            if follow_height { npc.root.set_translation(destination, "world") }
            return true
        }
        let step = Math.clamp(travel_speed * state.speed_scale * dt / distance, 0.0, 1.0)
        // Climbs (follow_height) leave the floor on purpose.
        if !follow_height { probe_ahead(here, dx, dz, distance) }
        // While aiming at the player it keeps facing them, walking sideways
        // or backwards.
        if !activity.attacking_target { face(Math.atan2(-dx, -dz) - frame_yaw()) }
        if gravity_walker && !follow_height {
            let speed = travel_speed * state.speed_scale
            steer(dx / distance * speed, dz / distance * speed)
            state.stepped = true
            return false
        }
        if gravity_walker {
            // A scripted climb: no velocity, so gravity doesn't build up.
            let linear = npc.velocity.linear()
            npc.velocity.translate([-linear[0], -linear[1], -linear[2]])
        }
        let y = here[1]
        if follow_height { y = y + (destination[1] - y) * step }
        npc.root.set_translation([here[0] + dx * step, y, here[2] + dz * step], "world")
        return false
    }
    // Death and disarming both take Mitten out through the driver's door.
    fn ride_vehicle(ride) {
        state.seated = options["seated"] == true
        if driver && state.seated { ride.truck.set_remote_occupied(true) }
        let ground = T { name = options.prefix + "_ground" }
        ground
        let seat_pose = null
        if options.avatar == "mitten" {
            seat_pose = seated_lower_body_pose()
            ground.attach(seat_pose)
            on(events, "DataEvent", fn(event) {
                if event == "ApplySeatPose" && state.seated && npc.model.query("#J_Bip_C_Hips") {
                    seat_pose.overlay(npc.model)
                }
            })
            on(npc.model, "GLTFInitialized", fn(event) {
                if state.seated { emit_data(events, "ApplySeatPose") }
            })
        }
        fn chassis_point(local) {
            let pose = ride.chassis.world_trs()
            let r = rotate(pose.rotation_quat_xyzw, local)
            return [pose.translation[0] + r[0], pose.translation[1] + r[1], pose.translation[2] + r[2]]
        }
        // On foot beside the driver's door.
        fn place_at_door() {
            let door = chassis_point(ride.door)
            let ground_y = 0.0
            if ride["ground_y"] != null { ground_y = ride.ground_y }
            ground.attach(state.frame)
            state.frame.update_transform([door[0], ground_y, door[2]], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0])
            npc.root.update_transform([0.0, 0.0, 0.0])
        }
        fn eject() {
            if !state.seated { return }
            if driver { driver.stop() }
            state.seated = false
            if ride["on_seated"] { ride.on_seated(false) }
            if driver { bearing.pause() }
            // A claimed truck is released whoever drove it (a friendly
            // driver has no mitten_driver).
            if ride.truck && ride["claim_driver"] { ride.truck.release_script_driver() }
            else if driver { ride.truck.set_remote_occupied(false) }
            place_at_door()
            npc.set_legs_enabled(true)
        }
        // It spawned in the vehicle: it gets up at the door and boards.
        let home = hooks.home
        hooks.home = fn() {
            if !state.seated && ride.chassis { place_at_door() }
            else if ride["priority"] && !ride.chassis { home() }
        }
        fn board() {
            state.seated = true
            state.waiting_for_seat = false
            if ride["on_seated"] { ride.on_seated(true) }
            ride.chassis.attach(state.frame)
            state.frame.update_transform(ride.seat, [0.0, 0.0, 0.0], [1.0, 1.0, 1.0])
            npc.root.update_transform([0.0, 0.0, 0.0])
            npc.set_legs_enabled(false)
            // Apply after the leg solver has released its walking pose.
            if seat_pose { emit_data(events, "ApplySeatPose") }
            if driver {
                driver.stop()
                if !ride["claim_driver"] { ride.truck.set_remote_occupied(true) }
                bearing.play()
            }
            hooks.refresh_motion()
        }
        hooks.approach = fn(dt) {
            if !ride.chassis || ride["board_enabled"] == false { return false }
            let door = chassis_point(ride.door)
            let here = npc.root.world_trs().translation
            let dx = door[0] - here[0]
            let dz = door[2] - here[2]
            if dx * dx + dz * dz > BOARD_DISTANCE * BOARD_DISTANCE {
                let follow_height = ride["priority"] && !gravity_walker
                if follow_height { door[1] = ride.ground_y }
                walk_to(door, dt, follow_height)
                return false
            }
            let occupied = driver && ride.truck.drive_status().mounted
            if ride.truck && ride["claim_driver"] { occupied = !ride.truck.claim_script_driver() }
            if occupied {
                // With a driver, wait and look again on its bearing check;
                // without one (a friendly driver), keep trying at the door.
                if bearing {
                    state.waiting_for_seat = true
                    bearing.play()
                    hooks.refresh_motion()
                }
                return false
            }
            board()
            return true
        }
        hooks.remove_ground = fn() { ground.remove_subtree() }
        hooks.eject = eject
        hooks.set_chassis = fn(chassis) {
            ride.chassis = chassis
            if state.seated { board() }
        }
        let on_death = hooks.death
        hooks.death = fn() {
            if on_death { on_death() }
            eject()
        }
    }

    let p = options.position
    let frame = T.position(p[0], p[1], p[2]) {
        name = options.prefix + "_frame"
        npc.locomotion
        health.root
        events
        lie_timer
        if retry { retry }
        if cover_hold { cover_hold cover_cooldown }
        if bearing { bearing }
        if combat.controller && combat.controller.root { combat.controller.root }
        if probe.root { probe.root }
    }
    state.frame = frame
    // Respawns stand where the NPC first stood, facing its first heading.
    let spawn_point = npc.root.trs().translation
    hooks.home = fn() {
        npc.root.update_transform(spawn_point)
        face(options.yaw)
        if physics {
            let linear = npc.velocity.linear()
            npc.velocity.translate([-linear[0], -linear[1], -linear[2]])
        }
    }
    if vehicle { ride_vehicle(vehicle) }
    // Plans the route again from here to its end around newly marked holes.
    // The route table is updated in place, since callers hold it in
    // different fields. False when no way round exists yet.
    fn replan(path, route) {
        let fresh = ground.plan(npc.root.world_trs().translation, route.point(route.count - 1))
        if !fresh { return false }
        route.count = fresh.count
        route.length = fresh.length
        route.point = fresh.point
        path.waypoint = 0
        return true
    }
    fn follow(path, route, dt) {
        if probe.wait > 0.0 {
            probe.wait = probe.wait - dt
            if probe.wait > 0.0 { return false }
            probe.replan = true
        }
        if probe.replan {
            probe.replan = false
            if !replan(path, route) {
                probe.wait = REPLAN_RETRY_SECONDS
                return false
            }
        }
        if walk_to(route.point(path.waypoint), dt, route["follow_height"]) { path.waypoint = path.waypoint + 1 }
        return path.waypoint == route.count
    }

    fn refresh_motion() {
        let traveling = cover.route || rearm.pickup || rearm.phase == "return" || rearm.chase || resupply.route || ammo.wanted
        traveling = traveling || patrol_options
        traveling = traveling || (vehicle && !state.seated && !state.waiting_for_seat)
        let turning = driver && state.seated && driver.turning()
        let wandering = wanders || (!physics && !vehicle && strafe != 0.0)
        set_activity("moving_to_destination", health.alive() && (traveling || turning || wandering))
    }
    hooks.refresh_motion = refresh_motion

    // Leg rockets: a round on each thigh from the supply, then faster running
    // and a short flight when attacked. Rockets burn "thrust" while enabled
    // and "hover" in the air. In flight the climb burns the rounds' fuel and
    // hovering refills it (rocket_fuel.mms, as for players): a climb that runs
    // dry stops where it is and hovers. A teal bar shows under the health bar
    // during the flight.
    let rocket_supply = options["rocket_supply"]
    let starter_leg_rockets = options["starter_leg_rockets"]
    if rocket_supply || starter_leg_rockets {
        let legs = mitten_leg_rockets(npc.model)
        let flight = { phase = null altitude = 0.0 base = 0.0 ceiling = FLIGHT_HEIGHT hover = 0.0 ready = true }
        let fuel_bar = null
        if npc.health {
            fuel_bar = rocket_fuel_bar()
            npc.health.add_stacked(fuel_bar)
        }
        let flight_cooldown = after_seconds(events, FLIGHT_COOLDOWN_SECONDS, "FlightReady")
        frame.attach(flight_cooldown)
        fn update_rockets() {
            let enabled = health.alive() && legs.enabled()
            state.speed_scale = 1.0
            let mode = null
            if enabled {
                state.speed_scale = ROCKET_SPEED_SCALE
                mode = "thrust"
                if flight.phase { mode = "hover" }
            }
            legs.set_mode(mode)
        }
        fn set_altitude(value) {
            flight.altitude = value
            let t = npc.root.trs().translation
            npc.root.update_transform([t[0], flight.base + value, t[2]])
        }
        fn end_flight() {
            flight.phase = null
            set_altitude(0.0)
            if gravity_walker { npc.locomotion.set_enabled(true) }
            set_activity("flying", false)
            if fuel_bar { fuel_bar.hide() }
            flight.ready = false
            flight_cooldown.play()
        }
        hooks.evade = fn() {
            if flight.phase || !flight.ready || state.seated || !health.alive() || !legs.enabled() { return }
            flight.base = npc.root.trs().translation[1]
            flight.ceiling = FLIGHT_HEIGHT
            if starter_leg_rockets {
                let overhead = Physics.raycast(npc.head.world_trs().translation, [0.0, 1.0, 0.0], FLIGHT_HEIGHT + 0.25)
                if overhead { flight.ceiling = Math.clamp(overhead.distance - 0.25, 0.0, FLIGHT_HEIGHT) }
                if flight.ceiling <= 0.05 { return }
            }
            flight.phase = "up"
            npc.set_legs_enabled(false)
            if gravity_walker {
                // The rockets hold the NPC up: no gravity, no fall speed.
                npc.locomotion.set_enabled(false)
                let linear = npc.velocity.linear()
                npc.velocity.translate([-linear[0], -linear[1], -linear[2]])
            }
            set_activity("flying", true)
            update_rockets()
        }
        hooks.fly = fn(dt) {
            // A round taken off a leg mid-flight brings the NPC down.
            if flight.phase != "down" && !legs.enabled() { flight.phase = "down" }
            // Climbing burns fuel; hovering and the slow descent refill it.
            let fuel = burn_rocket_fuel(legs.rounds(), flight.phase == "up", dt)
            if fuel_bar { fuel_bar.show(fuel) }
            if flight.phase == "up" && fuel <= 0.0 {
                flight.phase = "hover"
                flight.hover = FLIGHT_HOVER_SECONDS
            }
            if flight.phase == "up" {
                set_altitude(Math.clamp(flight.altitude + FLIGHT_CLIMB_SPEED * dt, 0.0, flight.ceiling))
                if flight.altitude >= flight.ceiling {
                    flight.phase = "hover"
                    flight.hover = FLIGHT_HOVER_SECONDS
                }
            } else if flight.phase == "hover" {
                flight.hover = flight.hover - dt
                if flight.hover <= 0.0 { flight.phase = "down" }
            } else if flight.phase == "down" {
                set_altitude(Math.clamp(flight.altitude - FLIGHT_DESCENT_SPEED * dt, 0.0, FLIGHT_HEIGHT))
                if flight.altitude <= 0.0 {
                    end_flight()
                    npc.set_legs_enabled(true)
                    update_rockets()
                }
            }
        }
        // Called while moving, below cover and rearming and above patrol.
        // Returns true while walking to a cabinet. Leg slots are checked when
        // no walk is planned, every RESUPPLY_RETRY_SECONDS.
        hooks.resupply = fn(dt) {
            if !rocket_supply { return false }
            if !resupply.route {
                if resupply.retry > 0.0 {
                    resupply.retry = resupply.retry - dt
                    return false
                }
                resupply.retry = RESUPPLY_RETRY_SECONDS
                if legs.missing() == 0 { return false }
                let found = rocket_supply.nearest(npc.root.world_trs().translation)
                if !found { return false }
                resupply.route = found.route
                resupply.cabinet = found.cabinet
                resupply.waypoint = 0
                patrol.route = null
            }
            if follow(resupply, resupply.route, dt) {
                legs.mount(rocket_supply.take(resupply.cabinet, legs.missing()))
                resupply.route = null
                // Look again at once in case the cabinet ran out.
                resupply.retry = 0.0
                update_rockets()
                refresh_motion()
            }
            return true
        }
        // Missing a round, with a cabinet in reach that has some.
        hooks.wants_rockets = fn() {
            if !rocket_supply || !health.alive() || legs.missing() == 0 { return false }
            return resupply.route != null || rocket_supply.nearest(npc.root.world_trs().translation) != null
        }
        on(events, "DataEvent", fn(event) { if event == "FlightReady" { flight.ready = true } })
        let previous_death = hooks.death
        hooks.death = fn() {
            if previous_death { previous_death() }
            if flight.phase { end_flight() }
            resupply.route = null
            update_rockets()
        }
        if starter_leg_rockets {
            install_silver_leg_rockets(npc.model, options.prefix, true, update_rockets)
        }
        let previous_respawn = hooks.respawn
        hooks.respawn = fn() {
            if previous_respawn { previous_respawn() }
            if starter_leg_rockets {
                mount_silver_leg_rockets(npc.model, options.prefix, true)
                flight.ready = true
            }
            update_rockets()
        }
    }

    fn player_alive() { return !options["player_alive"] || options.player_alive() }

    // In order: a loaded weapon to collect; else ride the vehicle; else take
    // the player's weapon. Rechecked every retry, so a weapon that turns up
    // later still comes first.
    fn find_weapon() {
        if rearm.phase != "seek" || rearm.pickup || !health.alive() { return }
        if state.seated {
            // Weapons are reached on foot, so measure height from the ground.
            let seat = npc.root.world_trs().translation
            let ground_y = 0.0
            if vehicle["ground_y"] != null { ground_y = vehicle.ground_y }
            if armory.nearest([seat[0], ground_y, seat[2]]) { hooks.eject() }
        }
        rearm.pickup = armory.nearest(npc.root.world_trs().translation)
        rearm.waypoint = 0
        rearm.chase = false
        if !rearm.pickup {
            rearm.chase = !vehicle && player && player_alive() && armory.held_by_player() != null
            rearm.route = null
            retry.play()
        }
        refresh_motion()
    }

    fn finish_rearm() {
        rearm.phase = null
        combat.controller.start()
        refresh_motion()
    }

    // Holding a weapon again: back to the vehicle, or to the NPC's post.
    fn armed(weapon, rack_gun) {
        combat.gun.equip(weapon, rack_gun)
        npc.right_driver.set_pose_valid(true)
        rearm.pickup = null
        rearm.chase = false
        if vehicle {
            rearm.phase = "vehicle"
        } else {
            rearm.phase = "return"
            rearm.waypoint = 0
            rearm.route = armory.path(npc.root.world_trs().translation, options.position)
            if !rearm.route { finish_rearm() }
        }
        refresh_motion()
    }

    fn take_player_weapon() {
        let weapon = armory.held_by_player()
        rearm.route = null
        if weapon && weapon.take_from_player() { armed(weapon, false) }
    }

    // Walk up to the player, replanning when the route runs out or a retry
    // clears it (every half second), and take their weapon within reach.
    fn chase_player(dt) {
        let here = npc.root.world_trs().translation
        let target = player.world_trs().translation
        let dx = target[0] - here[0]
        let dz = target[2] - here[2]
        if dx * dx + dz * dz < TAKE_REACH * TAKE_REACH {
            take_player_weapon()
            return
        }
        if !rearm.route {
            rearm.route = armory.path(here, [target[0], here[1], target[2]])
            rearm.waypoint = 0
        }
        if rearm.route && follow(rearm, rearm.route, dt) { rearm.route = null }
    }

    fn advance_rearm(dt) {
        if rearm.phase == "vehicle" {
            if hooks.approach(dt) { finish_rearm() }
            return
        }
        if rearm.phase == "return" {
            if follow(rearm, rearm.route, dt) { finish_rearm() }
            return
        }
        if !rearm.pickup {
            // Nothing to collect: ride the vehicle, or go for the player's weapon.
            if vehicle && !state.seated { hooks.approach(dt) }
            if rearm.chase { chase_player(dt) }
            return
        }
        if !armory.available(rearm.pickup) {
            rearm.pickup = null
            find_weapon()
            return
        }
        if !follow(rearm, rearm.pickup.route, dt) { return }
        armed(rearm.pickup.weapon, true)
    }

    fn check_bearing() {
        if !health.alive() { return }
        if state.waiting_for_seat {
            state.waiting_for_seat = false
            refresh_motion()
            return
        }
        if !state.seated { return }
        if vehicle["claim_driver"] && !vehicle.truck.script_driver_active() {
            hooks.eject()
            refresh_motion()
            return
        }
        if !options["player_alive"] || options.player_alive() { driver.update() }
        else { driver.stop() }
        if !driver.turning() { bearing.play() }
        refresh_motion()
    }

    fn discard_empty_gun() {
        if health.alive() && combat.gun.ready() && !combat.gun.has_ammo() {
            combat.gun.discard(npc.root.world_trs().translation[1])
        }
    }

    on(events, "DataEvent", fn(event) {
        if event == "FindWeapon" { find_weapon() }
        if event == "GunEmpty" { discard_empty_gun() }
        if event == "CoverReady" { cover.cooldown = false }
        if event == "CoverHoldDone" { cover.hold = false }
        if event == "CheckBearing" { check_bearing() }
        if event == "LieDown" && !health.alive() {
            let kind = "back"
            if fall.count % 2 == 1 { kind = "side" }
            fall.count = fall.count + 1
            if lie_down(npc, kind, null) {
                fall.kind = kind
                if options["on_lie_down"] { options.on_lie_down(kind) }
            }
        }
    })

    fn resume_motion() {
        if rearm.phase == "seek" && !rearm.pickup { emit_data(events, "FindWeapon") }
        if armory && combat.gun && combat.gun.ready() && !combat.gun.has_ammo() { emit_data(events, "GunEmpty") }
        if bearing && (state.seated || state.waiting_for_seat) { bearing.play() }
        refresh_motion()
    }
    hooks.resume_motion = resume_motion

    // Plans a walk to the nearest loose ammo for the weapon, then reloads
    // from it within reach. Returns true while walking. Looks again every
    // RESUPPLY_RETRY_SECONDS when nothing is left to collect, and stops
    // wanting once the weapon is at least half full.
    let ammo_plan = null
    if options["ground"] { ammo_plan = options.ground.plan }
    else if patrol_options { ammo_plan = patrol_options.plan }
    else if armory { ammo_plan = armory.path }
    fn drop_ammo_walk() {
        ammo.pickup = null
        ammo.route = null
        ammo.retry = 0.0
    }
    fn seek_ammo(dt) {
        if !ammo.pickup {
            if ammo.retry > 0.0 {
                ammo.retry = ammo.retry - dt
                return false
            }
            ammo.retry = RESUPPLY_RETRY_SECONDS
            if rearm.phase || !combat.gun || !combat.gun.ready() || !combat.gun.low_on_ammo() {
                ammo.wanted = false
                refresh_motion()
                return false
            }
            let found = nearest_ammo(npc.root.world_trs().translation, combat.gun.ammo_kind(), ammo_plan)
            if !found { return false }
            ammo.pickup = found.pickup
            ammo.route = found.route
            ammo.waypoint = 0
            patrol.route = null
        }
        // Someone else took it, or moved it: look again.
        if !ammo_available(ammo.pickup) {
            drop_ammo_walk()
            return false
        }
        let pickup = ammo.pickup
        let here = npc.root.world_trs().translation
        if ammo_in_reach(here, pickup) {
            let rounds = take_ammo(pickup)
            if rounds > 0 { combat.gun.reload(rounds) }
            drop_ammo_walk()
            return true
        }
        if follow(ammo, ammo.route, dt) {
            // The route ended out of reach (blocked): skip this one.
            pickup.npc_unreachable = true
            drop_ammo_walk()
        }
        return true
    }

    fn advance_movement(dt) {
        let alive = health.alive()
        if vehicle && vehicle["priority"] && vehicle.chassis {
            if alive && !state.seated { hooks.approach(dt) }
            return
        }
        if rearm.phase {
            if alive { advance_rearm(dt) }
            return
        }
        if alive && cover.route {
            if follow(cover, cover.route, dt) {
                cover.route = null
                cover.hold = true
                cover_hold.play()
                refresh_motion()
            }
            return
        }
        if alive && ammo.wanted && !cover.hold && seek_ammo(dt) { return }
        // Fight whoever is in view (a player or a turret) before walking off
        // for leg rockets; a walk already under way resumes afterwards.
        let visible = alive && patrol_options && !cover.hold && player_alive() && can_attack()
        if alive && hooks.resupply && !cover.hold && !visible && hooks.resupply(dt) { return }
        if alive && patrol_options && !cover.hold {
            if visible {
                patrol.route = null
                patrol.hunting = false
                // Where they are, to hunt for if they slip out of sight.
                if player {
                    patrol.last_seen = player.world_trs().translation
                    patrol.hunt_left = HUNT_SECONDS
                }
                if !patrol.engaged && hooks.attacked { hooks.attacked() }
                patrol.engaged = true
                return
            }
            patrol.engaged = false
            // Lost sight: go to where they were last seen (patrol.hunt plans
            // the way) for up to HUNT_SECONDS, then carry on.
            if patrol.last_seen && patrol_options["hunt"] {
                if !patrol.hunting {
                    patrol.hunting = true
                    patrol.route = patrol_options.hunt(npc.root.world_trs().translation, patrol.last_seen)
                    patrol.waypoint = 0
                }
                patrol.hunt_left = patrol.hunt_left - dt
                if patrol.route && patrol.hunt_left > 0.0 && !follow(patrol, patrol.route, dt) { return }
                patrol.route = null
                patrol.last_seen = null
                patrol.hunting = false
            }
            if !patrol.route {
                if patrol.retry > 0.0 {
                    patrol.retry = patrol.retry - dt
                    return
                }
                patrol.route = patrol_options.plan(npc.root.world_trs().translation, patrol_options.points[patrol.corner])
                patrol.waypoint = 0
                if !patrol.route {
                    patrol.corner = (patrol.corner + 1) % len(patrol_options.points)
                    patrol.retry = 1.0
                    return
                }
            }
            if follow(patrol, patrol.route, dt) {
                patrol.route = null
                patrol.corner = (patrol.corner + 1) % len(patrol_options.points)
            }
            return
        }
        if vehicle && !state.seated && alive { hooks.approach(dt) }
        if driver && state.seated && driver.turning() { check_bearing() }
        if wanders {
            // Brown-noise wander: random kicks integrate into the walking
            // velocity, which leaks back toward a stop so it stays bounded.
            // Hold still while down.
            state.steps = state.steps + 1
            let kick = WANDER_KICK * Math.sqrt(dt)
            let white_x = 2.0 * noise(state.steps * 2.0) - 1.0
            let white_z = 2.0 * noise(state.steps * 2.0 + 1.0) - 1.0
            state.walk_x = state.walk_x + white_x * kick - state.walk_x * WANDER_LEAK * dt
            state.walk_z = state.walk_z + white_z * kick - state.walk_z * WANDER_LEAK * dt
            let walk_speed = Math.sqrt(state.walk_x * state.walk_x + state.walk_z * state.walk_z)
            if walk_speed > WANDER_MAX_SPEED {
                state.walk_x = state.walk_x * WANDER_MAX_SPEED / walk_speed
                state.walk_z = state.walk_z * WANDER_MAX_SPEED / walk_speed
            }
            let vx = 0.0
            let vz = 0.0
            if alive {
                vx = state.walk_x
                vz = state.walk_z
            }
            // translate adds velocity: steer toward the walk, leave Y to gravity.
            let linear = npc.velocity.linear()
            npc.velocity.translate([vx - linear[0], 0.0, vz - linear[2]])
        } else if alive && !vehicle && strafe != 0.0 {
            // Strafe back and forth along X.
            state.time = state.time + dt
            npc.root.update_transform([strafe * Math.sin(state.time * speed), 0.0, 0.0])
        }
    }
    // Arrival: wait on the ledge, then fall to the position with a little
    // forward drift, then patrol and fight as usual.
    fn advance_arrival(dt) {
        arrival.time = arrival.time + dt
        let to = options.position
        if arrival.phase == "wait" {
            if gravity_walker { steer(0.0, 0.0) }
            if arrival.time < options.arrival.wait_seconds { return }
            arrival.phase = "fall"
            arrival.time = 0.0
            return
        }
        if gravity_walker {
            // Walk off the ledge toward the position; gravity does the drop.
            let here = npc.root.world_trs().translation
            let dx = to[0] - here[0]
            let dz = to[2] - here[2]
            let distance = Math.sqrt(dx * dx + dz * dz)
            if distance > 0.3 {
                face(Math.atan2(-dx, -dz) - frame_yaw())
                steer(dx / distance * travel_speed, dz / distance * travel_speed)
            } else {
                steer(0.0, 0.0)
            }
            // The drop ends a moment after a fall from the ledge would have.
            if arrival.time < arrival.fall_seconds + 1.5 { return }
            arrival.phase = null
            set_activity("arriving", false)
            resume_motion()
            return
        }
        let t = Math.clamp(arrival.time / arrival.fall_seconds, 0.0, 1.0)
        let from = arrival.from
        let drop = 0.5 * ARRIVAL_GRAVITY * arrival.time * arrival.time
        let y = from[1] - drop
        if y < to[1] { y = to[1] }
        npc.root.set_translation([from[0] + (to[0] - from[0]) * t, y, from[2] + (to[2] - from[2]) * t], "world")
        if t < 1.0 { return }
        arrival.phase = null
        set_activity("arriving", false)
        resume_motion()
    }
    fn npc_tick(event) {
        if activity.arriving {
            advance_arrival(event.dt_sec)
            return
        }
        state.stepped = false
        if activity.moving_to_destination && !activity.flying {
            advance_movement(event.dt_sec)
            // A frame without a step stops a gravity walker.
            if gravity_walker && !state.stepped { steer(0.0, 0.0) }
        }
        if activity.attacking_target { combat.controller.advance(event.dt_sec) }
        if activity.flying { hooks.fly(event.dt_sec) }
    }
    // Timed under MITTENS_PROFILE=1 (Profile marks cost a flag check off).
    activity.tick = on(world, "FrameTick", fn(event) {
        Profile.begin("npc.tick")
        npc_tick(event)
        Profile.end("npc.tick")
    })
    activity.tick.bypass(true)
    if combat.controller { combat.controller.start() }
    // options.arrival = { from, wait_seconds }: start at world point from (a
    // ledge), wait there, then drop to position. can_attack holds fire until
    // landing, and no walking happens before it.
    if options["arrival"] {
        let from = options.arrival.from
        arrival.phase = "wait"
        arrival.from = from
        let height = from[1] - options.position[1]
        if height < 0.01 { height = 0.01 }
        arrival.fall_seconds = Math.sqrt(2.0 * height / ARRIVAL_GRAVITY)
        npc.root.set_translation(from, "world")
        set_activity("arriving", true)
    } else {
        resume_motion()
    }
    return {
        remove = fn() {
            if visibility { visibility.remove() }
            sight_tick.remove()
            if combat.controller { combat.controller.stop() }
            activity.tick.remove()
            if driver { driver.stop() }
            if state.seated && vehicle["claim_driver"] { vehicle.truck.release_script_driver() }
            if state.seated && vehicle["on_seated"] { vehicle.on_seated(false) }
            if combat.gun { combat.gun.dispose() }
            npc.dispose()
            // Already gone if it was removed with a vehicle it rode.
            if frame.is_alive() { frame.remove_subtree() }
            if hooks.remove_ground { hooks.remove_ground() }
        }
        // Whether anyone can see this NPC: off, its shots skip their effects
        // (logic, aim and hits carry on).
        set_presented = fn(on) { if combat.set_effects { combat.set_effects(on) } }
        root = frame npc = npc pistol_hit = pistol_hit plasma_hit = plasma_hit rocket_splash = rocket_splash alive = health.alive
        take_damage = take_damage health_fraction = health.fraction
        // "back" or "side" while lying down, else null.
        lying = fn() { return fall.kind }
        armed = fn() { return combat.gun != null && combat.gun.ready() }
        seated = fn() { return state.seated }
        // Still on its way to (or about to set off for) leg rockets.
        wants_leg_rockets = fn() { return hooks.wants_rockets != null && hooks.wants_rockets() }
        leave_vehicle = fn() { if hooks.eject { hooks.eject() refresh_motion() } }
        set_vehicle_chassis = fn(chassis) { if hooks.set_chassis { hooks.set_chassis(chassis) } }
        center = fn() { return npc.shield_mount.world_trs().translation }
        shield_integrity = fn() {
            if state.shield { return state.shield.integrity() }
            return 0.0
        }
    }
}
