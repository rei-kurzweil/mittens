import { ship_machine_pistol } from "../../weapons/ship_machine_pistol.mms"
import { plasma_rifle } from "../../weapons/plasma_rifle.mms"
import { practice_combat } from "../target_combat.mms"
import { mitten_weapon_slot } from "../mitten_equipment.mms"
import { pistol_grip } from "../../poses/bisket/pistol_grip.mms"
import { secondary_motion_visibility } from "../secondary_motion_visibility.mms"
import { COVER_MARGIN, SHOULDER } from "./aim.mms"
import { npc_rocket_gunner } from "./rocket_gunner.mms"

// The NPC's gun and fighting, on npc_mitten's shared context c: line of
// sight (c.can_attack()), the gun in its right hand (c.combat.gun, with a
// player to aim at), its combat controller (c.combat.controller, from
// options.combat or practice_combat) and what it does on going down and
// getting up; c.discard_empty_gun() drops an empty armory gun. Also the
// optional cover check on its secondary motion (c.motion_visibility, with
// options.secondary_motion_observer).
export fn npc_combat(c) {
    let options = c.options
    let npc = c.npc
    let state = c.state
    let hooks = c.hooks
    let combat = c.combat
    let rearm = c.rearm
    let cover = c.cover
    let ammo = c.ammo
    let events = c.events
    let health = c.health
    let armory = c.armory
    let player = c.player
    fn shot(pose, mode) {
        if options["on_shot"] { options.on_shot(pose, mode) }
        if combat.controller && combat.controller["shot"] { combat.controller.shot(pose, mode) }
        if armory && !combat.gun.has_ammo() { emit_data(events, "GunEmpty") }
        if !ammo.wanted && !c.vehicle && combat.gun.low_on_ammo() {
            ammo.wanted = true
            ammo.retry = 0.0
            hooks.refresh_motion()
        }
    }
    fn disarmed() {
        if c.driver { c.driver.stop() }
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
        if c.cover_hold { c.cover_hold.pause() }
        hooks.refresh_motion()
        emit_data(events, "FindWeapon")
    }
    let sight = { elapsed = 2.0 visible = false }
    let motion_visibility = options["secondary_motion_observer"]
    if motion_visibility { c.motion_visibility = secondary_motion_visibility(npc.model, npc.shield_mount, motion_visibility) }
    c.sight_tick = on_global("FrameTick", fn(event) { sight.elapsed = sight.elapsed + event.dt_sec })
    fn can_attack() {
        if c.arrival.phase || !health.alive() || !combat.gun.has_ammo() || rearm.phase { return false }
        // Working a vehicle's gun with both hands (c.man_turret).
        if state["manning"] { return false }
        if options["resupply_before_combat"] && c.resupply.route { return false }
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
            // Diagnostic (raiders not seeing a player behind them): what
            // blocked the look, for a target in range (not the parked marker).
            if !sight.visible && p[1] > -50.0 && distance < 40.0 {
                print("[npc] " + options.prefix + " sight blocked " + Math.round(hit.distance * 100.0) / 100.0 + " m along "
                    + Math.round(distance * 10.0) / 10.0 + " m, at " + Math.round(hit.point[0] * 10.0) / 10.0 + ", "
                    + Math.round(hit.point[1] * 10.0) / 10.0 + ", " + Math.round(hit.point[2] * 10.0) / 10.0)
            }
        }
        if player && !sight.visible { return false }
        return !state.seated || !c.driver || c.driver.can_fire()
    }
    c.can_attack = can_attack
    fn discard_empty_gun() {
        if health.alive() && combat.gun.ready() && !combat.gun.has_ammo() {
            combat.gun.discard(npc.root.world_trs().translation[1])
        }
    }
    c.discard_empty_gun = discard_empty_gun
    if !player { return }

    let wrist_basis = c.wrist_basis
    npc.left_driver.set_pose_valid(false)
    npc.right_driver.set_pose_valid(true)
    c.aim_hand(0.0)
    if options["rocket_gunner"] {
        let gunner = npc_rocket_gunner(c, can_attack)
        c.rocket_gunner = gunner
        combat.gun = gunner.gun
        combat.controller = gunner
        hooks.death = gunner.stop
        hooks.respawn = gunner.start
        return
    }
    // A downed NPC's gun can be taken. While it's alive the gun's Grabbable
    // is off (unless an armory lends it out); going down turns it on and adds
    // a pickup zone, and a player's grab moves the gun off the body for good.
    // options.on_weapon_taken(weapon) gives the scene the gun (to park it and
    // forward its triggers); options.on_taken_weapon_hit(hit, kind) gets its
    // hits once a player holds it. While the NPC fires it,
    // options.on_stray_hit(hit, kind) gets what its shots hit besides the
    // NPC itself: a miss can land on another NPC.
    let loot = { target = null binding = null taken = false spawns = 0 }
    fn set_grabbable(weapon, enabled) {
        for grab in weapon.grip.query_all("grabbable") { grab.set_enabled(enabled) }
    }
    fn taken_hit(hit, kind) {
        if options["on_taken_weapon_hit"] { options.on_taken_weapon_hit(hit, kind) }
    }
    fn stray_hit(hit, kind) {
        if !options["on_stray_hit"] { return }
        if hit["renderable"] && hit.renderable["player_hit_zone"] == npc.hit_zone { return }
        options.on_stray_hit(hit, kind)
    }
    fn make_weapon() {
        let weapon_name = options["weapon_name"]
        if !weapon_name { weapon_name = options.prefix + "_pistol" }
        if loot.spawns > 0 { weapon_name = weapon_name + "_" + loot.spawns }
        loot.spawns = loot.spawns + 1
        let weapon = null
        if options["weapon"] == "plasma" {
            let rifle = plasma_rifle(weapon_name, {
                npc = true opaque_bucket = "near" world_damage = options["world_damage"]
                on_hit = fn(hit) {
                    if loot.taken { taken_hit(hit, "plasma") } else if hit.source_user == null { stray_hit(hit, "plasma") }
                }
                left_pointer = "#local_left_pointer" right_pointer = "#local_right_pointer" user = "#local_avatar"
            })
            weapon = rifle.assembly
            combat.set_effects = rifle.set_effects
        } else {
            weapon = ship_machine_pistol(weapon_name, {
                opaque_bucket = "near" ammunition = 128 full_auto = options["weapon"] == "auto_pistol"
                on_hit = fn(hit) {
                    if hit.source_user == null {
                        if !loot.taken { stray_hit(hit, "pistol") }
                        return
                    }
                    if loot.taken { taken_hit(hit, "pistol") } else { c.pistol_hit(hit) }
                }
                world_damage = options["world_damage"]
                shared_impacts = options["shared_impacts"]
                left_pointer = "#local_left_pointer" right_pointer = "#local_right_pointer" user = "#local_avatar"
            })
        }
        if !armory { set_grabbable(weapon, false) }
        return weapon
    }
    let weapon = make_weapon()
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

    let controller = options["combat"]
    if !controller { controller = practice_combat }
    combat.controller = controller({
        name = options.prefix gun = combat.gun aim = c.aim_at_player shot_lands = c.shot_lands
        on_player_hit = options["on_player_hit"] player_alive = options["player_alive"]
        on_landed_shot = options["on_landed_shot"]
        can_attack = can_attack
        aiming = fn(active) { c.set_activity("attacking_target", active) }
    })
    if combat.controller["attacked"] {
        hooks.attacked = fn() {
            sight.elapsed = 2.0
            combat.controller.attacked()
        }
    }
    fn withdraw_loot() {
        if loot.binding { loot.binding.remove() loot.binding = null }
        if loot.target { loot.target.remove_subtree() loot.target = null }
    }
    fn offer_loot() {
        let held = combat.gun.weapon()
        if armory || !held || loot.binding { return }
        set_grabbable(held, true)
        // As an armory gun's: a pickup zone ahead of the body's hit zone.
        let pickup_target = T.scale(0.15, 0.17, 0.13) {
            Zone.cube([0.5, 0.5, 0.5]) {
                name = "mitten_weapon_pickup"
                Raycastable.drag_only() { interaction_priority(185.0) }
            }
        }
        held.grip.attach(pickup_target)
        loot.target = pickup_target
        loot.binding = on(world, "PointerGrabbed", fn(event) {
            if event.target != held.grip || combat.gun.weapon() != held { return }
            withdraw_loot()
            loot.taken = true
            combat.gun.release()
            // The player's now: the body going out of sight (set_presented)
            // must no longer turn its shots' effects off.
            if combat.set_effects {
                combat.set_effects(true)
                combat.set_effects = null
            }
            if options["on_weapon_taken"] { options.on_weapon_taken(held) }
        })
    }
    c.withdraw_loot = withdraw_loot
    hooks.death = fn() {
        combat.controller.stop()
        cover.route = null
        cover.hold = false
        if c.cover_hold { c.cover_hold.pause() }
        offer_loot()
    }
    hooks.respawn = fn() {
        // Up again: an untaken gun goes back to being the NPC's alone, and a
        // taken one is replaced.
        withdraw_loot()
        if loot.taken {
            loot.taken = false
            combat.gun.equip(make_weapon(), false)
        } else if !armory && combat.gun.weapon() {
            set_grabbable(combat.gun.weapon(), false)
        }
        // Back up with a full weapon (an armory's weapons keep their count).
        ammo.wanted = false
        ammo.pickup = null
        ammo.route = null
        if !armory { combat.gun.refill() }
        if !rearm.phase { combat.controller.start() }
    }
}
