// How close an unarmed NPC gets to the player before taking their weapon.
let TAKE_REACH = 0.9

// Getting a weapon back (options.armory), on npc_mitten's shared context c:
// c.find_weapon() (on "FindWeapon") picks, in order, a loaded weapon to
// collect, else riding the vehicle, else taking the player's weapon;
// c.advance_rearm(dt) walks there and arms, then heads back to the vehicle
// or its post.
export fn npc_rearm(c) {
    let options = c.options
    let npc = c.npc
    let state = c.state
    let hooks = c.hooks
    let rearm = c.rearm
    let combat = c.combat
    let health = c.health
    let armory = c.armory
    let player = c.player
    let vehicle = c.vehicle

    // Rechecked every retry, so a weapon that turns up later still comes
    // first.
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
            rearm.chase = !vehicle && player && c.player_alive() && armory.held_by_player() != null
            rearm.route = null
            c.retry.play()
        }
        c.refresh_motion()
    }

    fn finish_rearm() {
        rearm.phase = null
        combat.controller.start()
        c.refresh_motion()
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
        c.refresh_motion()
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
        if rearm.route && c.follow(rearm, rearm.route, dt) { rearm.route = null }
    }

    fn advance_rearm(dt) {
        if rearm.phase == "vehicle" {
            if hooks.approach(dt) { finish_rearm() }
            return
        }
        if rearm.phase == "return" {
            if c.follow(rearm, rearm.route, dt) { finish_rearm() }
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
        if !c.follow(rearm, rearm.pickup.route, dt) { return }
        armed(rearm.pickup.weapon, true)
    }
    c.find_weapon = find_weapon
    c.advance_rearm = advance_rearm
}
