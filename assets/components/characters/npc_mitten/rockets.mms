import { rocket_heat, rocket_heat_bar } from "../rocket_heat.mms"
import { after_seconds } from "../target_combat.mms"
import { mitten_leg_rockets, install_silver_leg_rockets, mount_silver_leg_rockets } from "../mitten_leg_rockets.mms"
import { RESUPPLY_RETRY_SECONDS } from "./movement.mms"

// With a rocket on each leg: running speed factor, and the flight taken
// when attacked (climb, hover, descend; then a cooldown).
let ROCKET_SPEED_SCALE = 1.6
let FLIGHT_HEIGHT = 3.0
let FLIGHT_CLIMB_SPEED = 3.5
let FLIGHT_DESCENT_SPEED = 1.8
let FLIGHT_HOVER_SECONDS = 3.0
let FLIGHT_COOLDOWN_SECONDS = 6.0

// Leg rockets (options.rocket_supply or options.starter_leg_rockets), on
// npc_mitten's shared context c: a round on each thigh from the supply,
// then faster running and a short flight when attacked. Rockets burn
// "thrust" while enabled and "hover" in the air. Climbing adds heat and
// hovering cools it. Overheated rockets shut off and the NPC comes down.
// The heat bar shows under the health bar during flight and lockout. Sets hooks.evade,
// hooks.fly(dt), hooks.resupply(dt) and hooks.wants_rockets().
export fn npc_rockets(c) {
    let options = c.options
    let npc = c.npc
    let state = c.state
    let hooks = c.hooks
    let events = c.events
    let health = c.health
    let resupply = c.resupply
    let patrol = c.patrol
    let rocket_supply = options["rocket_supply"]
    let starter_leg_rockets = options["starter_leg_rockets"]
    let legs = mitten_leg_rockets(npc.model)
    let flight = { phase = null altitude = 0.0 base = 0.0 ceiling = FLIGHT_HEIGHT hover = 0.0 ready = true }
    let heat = rocket_heat()
    let heat_bar = null
    if npc.health {
        heat_bar = rocket_heat_bar()
        npc.health.add_stacked(heat_bar)
    }
    let flight_cooldown = after_seconds(events, FLIGHT_COOLDOWN_SECONDS, "FlightReady")
    c.frame.attach(flight_cooldown)
    fn update_rockets() {
        let enabled = health.alive() && legs.enabled() && heat.cooldown == 0.0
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
    // falling: downed mid-air, so it drops from where it is (walking
    // locomotion's gravity) instead of snapping down to its takeoff height.
    fn end_flight(falling) {
        flight.phase = null
        if falling { flight.altitude = 0.0 } else { set_altitude(0.0) }
        if c.gravity_walker { npc.locomotion.set_enabled(true) }
        c.set_activity("flying", false)
        if heat_bar && heat.cooldown == 0.0 { heat_bar.hide() }
        flight.ready = false
        flight_cooldown.play()
    }
    let heat_tick = on(world, "FrameTick", fn(event) {
        let locked = heat.cooldown > 0.0
        heat.step(flight.phase == "up", event.dt_sec)
        if locked != (heat.cooldown > 0.0) {
            if heat.cooldown > 0.0 && flight.phase {
                if c.gravity_walker {
                    end_flight(true)
                    npc.set_legs_enabled(true)
                } else { flight.phase = "down" }
            }
            update_rockets()
        }
        if heat_bar {
            if flight.phase || heat.cooldown > 0.0 { heat_bar.show(heat.level, heat.cooldown) }
            else { heat_bar.hide() }
        }
        if !flight.phase && heat.level == 0.0 { hooks.rocket_heat_tick.bypass(true) }
    })
    hooks.rocket_heat_tick = heat_tick
    heat_tick.bypass(true)
    hooks.evade = fn() {
        if flight.phase || !flight.ready || state.seated || !health.alive() || !legs.enabled() || heat.cooldown > 0.0 { return }
        flight.base = npc.root.trs().translation[1]
        flight.ceiling = FLIGHT_HEIGHT
        if starter_leg_rockets {
            let overhead = Physics.raycast(npc.head.world_trs().translation, [0.0, 1.0, 0.0], FLIGHT_HEIGHT + 0.25)
            if overhead { flight.ceiling = Math.clamp(overhead.distance - 0.25, 0.0, FLIGHT_HEIGHT) }
            if flight.ceiling <= 0.05 { return }
        }
        flight.phase = "up"
        npc.set_legs_enabled(false)
        if c.gravity_walker {
            // The rockets hold the NPC up: no gravity, no fall speed.
            npc.locomotion.set_enabled(false)
            let linear = npc.velocity.linear()
            npc.velocity.translate([-linear[0], -linear[1], -linear[2]])
        }
        c.set_activity("flying", true)
        heat_tick.bypass(false)
        update_rockets()
    }
    hooks.fly = fn(dt) {
        // A round taken off a leg mid-flight brings the NPC down.
        if flight.phase != "down" && !legs.enabled() { flight.phase = "down" }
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
        if c.follow(resupply, resupply.route, dt) {
            legs.mount(rocket_supply.take(resupply.cabinet, legs.missing()))
            resupply.route = null
            // Look again at once in case the cabinet ran out.
            resupply.retry = 0.0
            update_rockets()
            c.refresh_motion()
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
        if flight.phase { end_flight(true) }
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
