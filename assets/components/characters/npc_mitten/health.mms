import { player_death } from "../../player_death.mms"
import { splat_shield } from "../../splat_shield.mms"
import { laser_damage_scale, machine_pistol_shield_damage, MACHINE_PISTOL_HEALTH } from "../../weapons/ship_machine_pistol.mms"
import { PLASMA_HEALTH, PLASMA_SHIELD } from "../../projectiles/plasma_bolt.mms"
import { after_seconds } from "../target_combat.mms"
import { get_up } from "../downed.mms"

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
// ground (downed.mms). local_health's respawn_seconds option overrides it.
let RESPAWN_SECONDS = 30.0
let NPC_RESPAWN_SECONDS = 60.0

// bar: a health_bar. center: the transform splash distance is measured from.
// on_damage(cue), on_death(), on_respawn() and respawn_seconds are optional.
// hit(points) is a shot that lands and blast(point) a rocket explosion; with
// a charged energy shield worn (wear_shields(source), source() returning the
// worn shield or null) shots drain the shield instead of health, and a blast
// takes its shield share from the shield while its health share always gets
// through. damage(amount, cue) is health damage itself.
export fn local_health(bar, center, options) {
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

// The NPC's health (c.health, a local_health) and worn shield, what going
// down and getting up do, and its hits: c.pistol_hit(hit), c.plasma_hit(hit),
// c.rocket_splash(point), c.take_damage(points, shield_amount) and
// c.seek_cover(). c is npc_mitten's shared context.
export fn npc_health(c) {
    let options = c.options
    let npc = c.npc
    let state = c.state
    let hooks = c.hooks
    let rearm = c.rearm
    let cover = c.cover
    let patrol = c.patrol
    let on_damage = c.on_damage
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
    let respawn_seconds = NPC_RESPAWN_SECONDS
    if options["respawn_seconds"] != null { respawn_seconds = options.respawn_seconds }
    let health = local_health(npc.health, npc.shield_mount, {
        on_damage = on_damage respawn_seconds = respawn_seconds
        on_death = fn() {
            drop_shield()
            if hooks.death { hooks.death() }
            // On the ground it stops; in the air it keeps its momentum and
            // falls (lie_down leaves an airborne body's velocity alone too).
            if c.physics && npc.velocity.grounded() {
                let linear = npc.velocity.linear()
                npc.velocity.translate([-linear[0], 0.0, -linear[2]])
            }
            hooks.refresh_motion()
            c.lie_timer.play()
            if options["on_down"] { options.on_down() }
        }
        on_respawn = fn() {
            c.lie_timer.pause()
            get_up(npc)
            if hooks.home { hooks.home() }
            c.fall.kind = null
            patrol.route = null
            patrol.engaged = false
            patrol.retry = 0.0
            wear_shield()
            if hooks.respawn { hooks.respawn() }
            hooks.resume_motion()
            if options["on_respawn"] { options.on_respawn() }
        }
    })
    c.health = health
    wear_shield()

    fn seek_cover() {
        // Every hit lands here: a chance to fly up first.
        if hooks.evade { hooks.evade() }
        let retreat = c.retreat
        let player = c.player
        if !retreat || !player || !health.alive() || rearm.phase || cover.route || cover.cooldown { return }
        let shield = 0.0
        if state.shield { shield = state.shield.integrity() }
        if health.fraction() >= 0.5 && shield >= 50.0 { return }
        let route = retreat(npc.root.world_trs().translation, player.world_trs().translation)
        if !route || route.length < 0.3 { return }
        cover.route = route
        cover.waypoint = 0
        cover.cooldown = true
        c.cover_cooldown.play()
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
            health.damage(laser_damage_scale(hit) * MACHINE_PISTOL_HEALTH, 1.0)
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
    c.seek_cover = seek_cover
    c.pistol_hit = pistol_hit
    c.plasma_hit = plasma_hit
    c.rocket_splash = rocket_splash
    c.take_damage = take_damage
}
