import { make_rooftop_player } from "../rooftop_player.mms"
import { after_seconds } from "../target_combat.mms"
import { mitten_driver } from "../mitten_driver.mms"
import { lie_down, ragdoll_down } from "../downed.mms"
import { npc_health } from "./health.mms"
import { npc_aim } from "./aim.mms"
import { npc_combat } from "./combat.mms"
import { npc_movement } from "./movement.mms"
import { npc_rearm } from "./rearm.mms"
import { npc_vehicle } from "./vehicle.mms"
import { npc_rockets } from "./rockets.mms"
import { npc_arrival } from "./arrival.mms"

// Metres per second (15% under the original 2.28).
let RUN_SPEED = 1.94

// An NPC Mitten: a rooftop player that wanders (or, without physics,
// strafes left and right), wears an energy shield and takes pistol and
// rocket damage. It drops the shield when it goes down and comes back with
// a fresh one.
//
// It's built from the modules beside this file, which share one context
// table (c below: the options, the body, the state tables and each
// module's functions): health.mms (health, shield, hits), aim.mms
// (turning, the arm, aiming, set_presented), combat.mms (the gun, line of
// sight, the controller), movement.mms (walking, routes, patrol, cover,
// ammo), rearm.mms, vehicle.mms, rockets.mms and arrival.mms. One
// FrameTick, bypassed while nothing is active, drives them all.
//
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
//   ragdoll()    optional: true to go down as a ragdoll this time (downed.mms
//                ragdoll_down) rather than into a set pose. Never while seated.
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
//                the limits of the driving area for repositioning; route
//                (ground points) has it drive around instead (mitten_driver).
//                damage (default truck.damage): not boarded unless drivable().
//                Without seated the NPC walks to the door first. claim_driver
//                reserves a networked truck; board_enabled can gate boarding.
//                set_vehicle_chassis(chassis) moves her to another vehicle
// The NPC's root may ride a moving, turned parent (a truck's chassis): it
// aims in world space and turns relative to that parent.
//
// Returns { root, npc, remove(), set_presented(on) (whether anyone can see
// it: see aim.mms), pistol_hit, plasma_hit, rocket_splash, take_damage,
// alive, health_fraction, lying, armed, seated, can_attack, reload_spare, wants_leg_rockets, cruise,
// leave_vehicle, set_vehicle_chassis, center, shield_integrity }.
export fn npc_mitten(options) {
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
    let player = options["player"]
    let vehicle = options["vehicle"]
    let driver = null
    if vehicle && vehicle["truck"] && player && !vehicle["manual_drive"] { driver = mitten_driver(vehicle, player) }
    let activity = { tick = null moving_to_destination = false attacking_target = false flying = false arriving = false }
    // chase: unarmed with nothing to collect and no vehicle, so going for the
    // player's weapon (route then leads to the player).
    let rearm = { phase = null waypoint = 0 route = null pickup = null chase = false }
    // A walk to a cabinet for leg rockets (see rocket_supply).
    let resupply = { route = null waypoint = 0 cabinet = null retry = 0.0 }
    let patrol = { route = null waypoint = 0 corner = 0 engaged = false retry = 0.0
        last_seen = null hunting = false hunt_left = 0.0 }
    let cover = { route = null waypoint = 0 hold = false cooldown = false }
    // A walk to loose ammo: wanted once the weapon is under half full.
    let ammo = { wanted = false route = null waypoint = 0 pickup = null retry = 0.0 }
    let events = T {}
    let retry = null
    if armory { retry = after_seconds(events, 0.5, "FindWeapon") }
    let retreat = options["retreat"]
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
        walk_x = 0.0 walk_z = 0.0 frame = null seated = false waiting_for_seat = false speed_scale = 1.0 cruising = false stepped = false
        yaw_rate = 0.0 pitch_rate = 0.0 error_yaw = 0.0 error_pitch = 0.0 error_time = 0.0 error_rolls = 0
        // The head target's place on the root before it last went down (see
        // aim.mms face); null until it has.
        standing_head = null }
    // Arrival (options.arrival): waiting on the ledge, then falling; null once landed.
    let arrival = { phase = null time = 0.0 from = null fall_seconds = 0.0 }
    let hooks = { death = null respawn = null set_chassis = null remove_ground = null eject = null approach = null
        refresh_motion = null resume_motion = null attacked = null evade = null resupply = null fly = null home = null
        wants_rockets = null cruise = null }
    // Each fall alternates lying on the back and curling on the side. The
    // body lies down a moment after going down, once a vehicle has let go.
    let fall = { count = 0 kind = null }
    let lie_timer = after_seconds(events, 0.1, "LieDown")
    // set_effects: the NPC plasma rifle's, if it has one (see set_presented).
    let combat = { controller = null gun = null set_effects = null }

    // The context every module shares (each adds its functions to it).
    let c = {
        options = options npc = npc physics = physics wanders = wanders gravity_walker = gravity_walker
        armory = armory player = player vehicle = vehicle driver = driver on_damage = options["on_damage"]
        strafe = strafe speed = speed travel_speed = travel_speed retreat = retreat patrol_options = options["patrol"]
        activity = activity rearm = rearm resupply = resupply patrol = patrol cover = cover ammo = ammo
        state = state arrival = arrival hooks = hooks fall = fall combat = combat
        events = events retry = retry cover_hold = cover_hold cover_cooldown = cover_cooldown bearing = bearing
        lie_timer = lie_timer health = null frame = null motion_visibility = null sight_tick = null probe = null
    }
    fn any_activity() {
        return activity.moving_to_destination || activity.attacking_target || activity.flying || activity.arriving
    }
    fn set_activity(name, active) {
        if activity[name] == active { return }
        // Walking ends: a gravity walker stops rather than coasting.
        if name == "moving_to_destination" && !active && gravity_walker { c.steer(0.0, 0.0) }
        let was_active = any_activity()
        activity[name] = active
        let is_active = any_activity()
        if was_active != is_active { activity.tick.bypass(!is_active) }
    }
    c.set_activity = set_activity

    npc_health(c)
    npc_aim(c)
    npc_combat(c)
    npc_movement(c)
    npc_rearm(c)
    let health = c.health
    let probe = c.probe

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
    c.frame = frame
    // Respawns stand where the NPC first stood, facing its first heading.
    let spawn_point = npc.root.trs().translation
    hooks.home = fn() {
        npc.root.update_transform(spawn_point)
        c.face(options.yaw)
        if physics {
            let linear = npc.velocity.linear()
            npc.velocity.translate([-linear[0], -linear[1], -linear[2]])
        }
    }
    if vehicle { npc_vehicle(c, vehicle) }
    if options["rocket_supply"] || options["starter_leg_rockets"] { npc_rockets(c) }
    npc_arrival(c)

    on(events, "DataEvent", fn(event) {
        if event == "FindWeapon" { c.find_weapon() }
        if event == "GunEmpty" { c.discard_empty_gun() }
        if event == "CoverReady" { cover.cooldown = false }
        if event == "CoverHoldDone" { cover.hold = false }
        if event == "CheckBearing" { c.check_bearing() }
        if event == "LieDown" && !health.alive() {
            let kind = "back"
            if fall.count % 2 == 1 { kind = "side" }
            fall.count = fall.count + 1
            state.standing_head = npc.head.trs().translation
            let ragdoll = options["ragdoll"] && !state.seated && options.ragdoll()
            let down = false
            if ragdoll { down = ragdoll_down(npc, kind) } else { down = lie_down(npc, kind, null) }
            if down {
                fall.kind = kind
                if options["on_lie_down"] { options.on_lie_down(kind) }
            }
        }
    })

    fn npc_tick(event) {
        if activity.arriving {
            c.advance_arrival(event.dt_sec)
            return
        }
        state.stepped = false
        state.turned = false
        if activity.moving_to_destination && !activity.flying && !state.cruising {
            c.advance_movement(event.dt_sec)
            // A frame without a step stops a gravity walker.
            if gravity_walker && !state.stepped { c.steer(0.0, 0.0) }
        }
        if c["rocket_gunner"] && !activity.flying { c.rocket_gunner.tick(event.dt_sec) }
        if activity.attacking_target { combat.controller.advance(event.dt_sec) }
        if activity.flying { hooks.fly(event.dt_sec) }
        // Last: nothing above turned it, so it looks around.
        c.idle_scan(event.dt_sec)
    }
    // Timed under MITTENS_PROFILE=1 (Profile marks cost a flag check off).
    activity.tick = on(world, "FrameTick", fn(event) {
        Profile.begin("npc.tick")
        npc_tick(event)
        Profile.end("npc.tick")
    })
    activity.tick.bypass(true)
    if combat.controller { combat.controller.start() }
    if options["arrival"] { c.begin_arrival() } else { c.resume_motion() }
    return {
        remove = fn() {
            if c.motion_visibility { c.motion_visibility.remove() }
            c.sight_tick.remove()
            if combat.controller { combat.controller.stop() }
            activity.tick.remove()
            if driver {
                driver.remove()
                if state.seated && vehicle.truck.is_alive() && vehicle.truck["set_powered"] { vehicle.truck.set_powered(false) }
            }
            if state.seated && vehicle["claim_driver"] { vehicle.truck.release_script_driver() }
            if state.seated && vehicle["on_seated"] { vehicle.on_seated(false) }
            if c["withdraw_loot"] { c.withdraw_loot() }
            if combat.gun { combat.gun.dispose() }
            npc.dispose()
            // Already gone if it was removed with a vehicle it rode.
            if frame.is_alive() { frame.remove_subtree() }
            if hooks.remove_ground { hooks.remove_ground() }
        }
        set_presented = c.set_presented
        root = frame npc = npc pistol_hit = c.pistol_hit plasma_hit = c.plasma_hit rocket_splash = c.rocket_splash
        alive = health.alive take_damage = c.take_damage health_fraction = health.fraction
        // "back" or "side" while lying down, else null.
        lying = fn() { return fall.kind }
        armed = fn() { return combat.gun != null && combat.gun.ready() }
        seated = fn() { return state.seated }
        // Its target is in sight and it's free to shoot at it.
        can_attack = c.can_attack
        // A fresh magazine or cell if its gun is low, from what it carries.
        reload_spare = fn() {
            let gun = combat.gun
            if gun && health.alive() && gun.ready() && gun.low_on_ammo() { gun.refill() }
        }
        // Still on its way to (or about to set off for) leg rockets.
        wants_leg_rockets = fn() { return hooks.wants_rockets != null && hooks.wants_rockets() }
        // Leg-rocket flight steered from outside (rockets.mms), or null
        // without leg rockets.
        cruise = hooks.cruise
        leave_vehicle = fn() { if hooks.eject { hooks.eject() c.refresh_motion() } }
        // Riding standing (vehicle.stand): work a mountable turret's npc
        // table with both hands each frame, or null to let go.
        man_turret = fn(gun) { if c["man_turret"] { c.man_turret(gun) } }
        set_vehicle_chassis = fn(chassis) { if hooks.set_chassis { hooks.set_chassis(chassis) } }
        center = fn() { return npc.shield_mount.world_trs().translation }
        shield_integrity = fn() {
            if state.shield { return state.shield.integrity() }
            return 0.0
        }
    }
}
