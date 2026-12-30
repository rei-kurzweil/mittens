import { ammo_available, ammo_in_reach, nearest_ammo, take_ammo } from "../mitten_ammo_supply.mms"
import { noise } from "./util.mms"

// The physics NPC's wander: kick strength (m/s per sqrt second), leak back
// toward a stop (per second) and a speed cap (m/s). Typical speed is about
// WANDER_KICK / sqrt(2 * WANDER_LEAK), here ~0.8 m/s.
let WANDER_KICK = 1.0
let WANDER_LEAK = 0.8
let WANDER_MAX_SPEED = 1.5
// How long a patrolling NPC hunts where it last saw its target.
let HUNT_SECONDS = 12.0
// options.ground: a ray straight down from this far ahead of each step and
// this high, reaching this deep, must find floor; a miss is a hole.
let GROUND_PROBE_AHEAD = 0.45
let GROUND_PROBE_HEIGHT = 0.6
let GROUND_PROBE_DEPTH = 1.2
// With no way round a hole, stand and plan again after this long.
let REPLAN_RETRY_SECONDS = 1.0
// Seconds between looks for a cabinet or loose ammo when there's nothing
// to collect.
export let RESUPPLY_RETRY_SECONDS = 2.0

// Getting about, on npc_mitten's shared context c: the ground probe
// (c.probe), c.steer(vx, vz) for gravity walkers, c.walk_to(destination, dt,
// follow_height, height_at), c.follow(path, route, dt) along a route,
// c.refresh_motion() and c.resume_motion() (whether it should be moving,
// and picking up where it left off), c.player_alive(), and
// c.advance_movement(dt): the vehicle, rearming, cover, the walk to loose
// ammo, leg-rocket resupply, patrol and hunting, wandering or strafing.
export fn npc_movement(c) {
    let options = c.options
    let npc = c.npc
    let state = c.state
    let hooks = c.hooks
    let activity = c.activity
    let combat = c.combat
    let rearm = c.rearm
    let resupply = c.resupply
    let patrol = c.patrol
    let cover = c.cover
    let ammo = c.ammo
    let events = c.events
    let health = c.health
    let armory = c.armory
    let player = c.player
    let vehicle = c.vehicle
    let patrol_options = c.patrol_options

    // options.ground = { plan(here, goal), mark_hole(point) }: while walking
    // a route, one downward ray at a time looks for the floor just ahead
    // (a raycast against renderables, answered about a frame later). Where
    // it is missing (a hole cut in the deck) the hole goes to the planner and
    // the route is planned again around it before the next step.
    let ground = options["ground"]
    let probe = { ray = null root = null pending = false point = null replan = false wait = 0.0 }
    c.probe = probe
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
    // height_at(x, z) (or null) is the walking surface's height, for routes that
    // know it: always on it, whatever height the walk began at.
    fn walk_to(destination, dt, follow_height, height_at) {
        let here = npc.root.world_trs().translation
        let dx = destination[0] - here[0]
        let dz = destination[2] - here[2]
        let distance = Math.sqrt(dx * dx + dz * dz)
        if distance < 0.08 {
            if height_at { npc.root.set_translation([destination[0], height_at(destination[0], destination[2]), destination[2]], "world") }
            else if follow_height { npc.root.set_translation(destination, "world") }
            return true
        }
        let step = Math.clamp(c.travel_speed * state.speed_scale * dt / distance, 0.0, 1.0)
        // Climbs (follow_height) leave the floor on purpose.
        if !follow_height { probe_ahead(here, dx, dz, distance) }
        // While aiming at the player it keeps facing them, walking sideways
        // or backwards.
        if !activity.attacking_target { c.face(Math.atan2(-dx, -dz) - c.frame_yaw()) }
        if c.gravity_walker && !follow_height {
            let speed = c.travel_speed * state.speed_scale
            steer(dx / distance * speed, dz / distance * speed)
            state.stepped = true
            return false
        }
        if c.gravity_walker {
            // A scripted climb: no velocity, so gravity doesn't build up.
            let linear = npc.velocity.linear()
            npc.velocity.translate([-linear[0], -linear[1], -linear[2]])
        }
        let y = here[1]
        if follow_height { y = y + (destination[1] - y) * step }
        if height_at { y = height_at(here[0] + dx * step, here[2] + dz * step) }
        npc.root.set_translation([here[0] + dx * step, y, here[2] + dz * step], "world")
        return false
    }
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
        if walk_to(route.point(path.waypoint), dt, route["follow_height"], route["height_at"]) { path.waypoint = path.waypoint + 1 }
        return path.waypoint == route.count
    }

    fn refresh_motion() {
        let traveling = cover.route || rearm.pickup || rearm.phase == "return" || rearm.chase || resupply.route || ammo.wanted
        traveling = traveling || patrol_options
        traveling = traveling || (vehicle && !state.seated && !state.waiting_for_seat)
        let turning = c.driver && state.seated && c.driver.turning()
        let wandering = c.wanders || (!c.physics && !vehicle && c.strafe != 0.0)
        c.set_activity("moving_to_destination", health.alive() && (traveling || turning || wandering))
    }
    fn resume_motion() {
        if rearm.phase == "seek" && !rearm.pickup { emit_data(events, "FindWeapon") }
        if armory && combat.gun && combat.gun.ready() && !combat.gun.has_ammo() { emit_data(events, "GunEmpty") }
        if c.bearing && (state.seated || state.waiting_for_seat) { c.bearing.play() }
        refresh_motion()
    }
    fn player_alive() { return !options["player_alive"] || options.player_alive() }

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
        if c["rocket_gunner"] && c.rocket_gunner.reloading() { return }
        if vehicle && vehicle["priority"] && vehicle.chassis {
            if alive && !state.seated { hooks.approach(dt) }
            return
        }
        if rearm.phase {
            if alive { c.advance_rearm(dt) }
            return
        }
        if alive && patrol_options && patrol_options["order"] {
            let order = patrol_options.order
            if order["walk"] { walk_to(order.walk, dt, false, null) }
            else { c.face(order.yaw - c.frame_yaw()) }
            return
        }
        if alive && cover.route {
            if follow(cover, cover.route, dt) {
                cover.route = null
                cover.hold = true
                c.cover_hold.play()
                refresh_motion()
            }
            return
        }
        if alive && ammo.wanted && !cover.hold && seek_ammo(dt) { return }
        // Fight whoever is in view (a player or a turret) before walking off
        // for leg rockets; a walk already under way resumes afterwards.
        let visible = alive && patrol_options && !cover.hold && player_alive() && c.can_attack()
        if alive && hooks.resupply && !cover.hold && (!visible || options["resupply_before_combat"])
            && hooks.resupply(dt) { return }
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
        if c.driver && state.seated && c.driver.turning() { c.check_bearing() }
        if c.wanders {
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
            // A downed NPC in the air keeps its momentum until it lands.
            if alive || npc.velocity.grounded() {
                let linear = npc.velocity.linear()
                npc.velocity.translate([vx - linear[0], 0.0, vz - linear[2]])
            }
        } else if alive && !vehicle && c.strafe != 0.0 {
            // Strafe back and forth along X.
            state.time = state.time + dt
            npc.root.update_transform([c.strafe * Math.sin(state.time * c.speed), 0.0, 0.0])
        }
    }
    c.steer = steer
    c.walk_to = walk_to
    c.follow = follow
    c.refresh_motion = refresh_motion
    c.resume_motion = resume_motion
    c.player_alive = player_alive
    c.advance_movement = advance_movement
    hooks.refresh_motion = refresh_motion
    hooks.resume_motion = resume_motion
}
