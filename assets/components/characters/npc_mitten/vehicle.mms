import { seated_lower_body_pose } from "../../poses/mitten/floor-seated.pose.mms"
import { rotate } from "./util.mms"

// Distance from the driver's door at which the NPC can get back in.
let BOARD_DISTANCE = 1.4
// A standing gunner (ride.stand, the truck bed's machine gun) keeps this far
// behind the gun's handles, along the line out from its swing point, and
// holds a handle in each hand, palms turned in.
let GUNNER_BACK = 0.42
let GRIP_DROP = 0.075
let PALM_TURN = Math.pi / 2.0

// Riding options.vehicle (ride), on npc_mitten's shared context c: seated
// in it or on foot by its door, boarding (hooks.approach(dt)), getting out
// (hooks.eject()), moving to another chassis (hooks.set_chassis(chassis)),
// and with a driver, c.check_bearing() on its bearing timer. Death and
// disarming both take Mitten out through the driver's door.
//
// ride.stand: it rides standing (legs on, no seat pose), as the bed's
// gunner does; c.man_turret(gun) each frame puts it behind a mountable
// turret's handles (gun is the turret's npc table, null to let go).
export fn npc_vehicle(c, ride) {
    let options = c.options
    let npc = c.npc
    let state = c.state
    let hooks = c.hooks
    let events = c.events
    let driver = c.driver
    let bearing = c.bearing
    state.seated = options["seated"] == true
    fn standing() { return ride["stand"] == true }
    if driver && state.seated { ride.truck.set_remote_occupied(true) }
    let ground = T { name = options.prefix + "_ground" }
    ground
    let seat_pose = null
    if options.avatar == "mitten" {
        seat_pose = seated_lower_body_pose()
        ground.attach(seat_pose)
        on(events, "DataEvent", fn(event) {
            if event == "ApplySeatPose" && state.seated && !standing() && npc.model.query("#J_Bip_C_Hips") {
                seat_pose.overlay(npc.model)
            }
        })
        on(npc.model, "GLTFInitialized", fn(event) {
            if state.seated && !standing() { emit_data(events, "ApplySeatPose") }
        })
    }
    // A gravity walker's capsule and gravity stay off while seated: left on,
    // they pulled the body down through the moving chassis and the capsule
    // was pushed out of the seat or bed, so a "seated" rider (the turret's
    // gunner) stood or crouched beside the truck.
    fn set_riding_physics(riding) {
        if !npc.velocity { return }
        npc.velocity.reset()
        npc.locomotion.set_enabled(!riding)
    }
    fn chassis_point(local) {
        let pose = ride.chassis.world_trs()
        let r = rotate(pose.rotation_quat_xyzw, local)
        return [pose.translation[0] + r[0], pose.translation[1] + r[1], pose.translation[2] + r[2]]
    }
    // A truck that can't drive (ride.damage, or its own damage state) isn't
    // boarded.
    fn drivable() -> bool {
        let damage = ride["damage"]
        if !damage && ride["truck"] { damage = ride.truck["damage"] }
        return !damage || damage.drivable()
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
        man_turret(null)
        if driver { driver.stop() }
        state.seated = false
        if ride["on_seated"] { ride.on_seated(false) }
        if driver {
            bearing.pause()
            if ride.truck["set_powered"] { ride.truck.set_powered(false) }
        }
        // A claimed truck is released whoever drove it (a friendly
        // driver has no mitten_driver).
        if ride.truck && ride["claim_driver"] { ride.truck.release_script_driver() }
        else if driver { ride.truck.set_remote_occupied(false) }
        place_at_door()
        npc.set_legs_enabled(true)
        set_riding_physics(false)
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
        set_riding_physics(true)
        if standing() {
            npc.set_legs_enabled(true)
        } else {
            npc.set_legs_enabled(false)
            // Apply after the leg solver has released its walking pose.
            if seat_pose { emit_data(events, "ApplySeatPose") }
        }
        if driver {
            driver.stop()
            if !ride["claim_driver"] { ride.truck.set_remote_occupied(true) }
            // Lights and dash on, as for a player driver.
            if ride.truck["set_powered"] { ride.truck.set_powered(true) }
            bearing.play()
        }
        hooks.refresh_motion()
    }
    hooks.approach = fn(dt) {
        if !ride.chassis || ride["board_enabled"] == false || !drivable() { return false }
        let door = chassis_point(ride.door)
        let here = npc.root.world_trs().translation
        let dx = door[0] - here[0]
        let dz = door[2] - here[2]
        if dx * dx + dz * dz > BOARD_DISTANCE * BOARD_DISTANCE {
            let follow_height = ride["priority"] && !c.gravity_walker
            if follow_height { door[1] = ride.ground_y }
            c.walk_to(door, dt, follow_height, null)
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
    fn hand_on(target, grip, turn) {
        let pose = grip.world_trs()
        let drop = rotate(pose.rotation_quat_xyzw, [0.0, -GRIP_DROP, 0.0])
        let s = Math.sin(turn / 2.0)
        let w = Math.cos(turn / 2.0)
        target.trs({ translation = target.trs().translation rotation_quat_xyzw = [0.0, s, 0.0, w] scale = [1.0, 1.0, 1.0] })
        target.set_translation([pose.translation[0] + drop[0], pose.translation[1] + drop[1], pose.translation[2] + drop[2]], "world")
    }
    fn man_turret(gun) {
        if !gun || !state.seated || !standing() || !c.health.alive() {
            if state["manning"] {
                state.manning = false
                npc.left_driver.set_pose_valid(false)
                let held = c.combat.gun
                if held && held["weapon"] && held.weapon() { held.weapon().set_rendered(true) }
                c.aim_hand(0.0)
            }
            return
        }
        if !state["manning"] {
            state.manning = true
            npc.left_driver.set_pose_valid(true)
            npc.right_driver.set_pose_valid(true)
            // Both hands on the gun: its own pistol is put away.
            let held = c.combat.gun
            if held && held["weapon"] && held.weapon() { held.weapon().set_rendered(false) }
        }
        let grips = gun.grips()
        let a = grips[0].world_trs().translation
        let b = grips[1].world_trs().translation
        let pivot = gun.pivot()
        let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (a[2] + b[2]) / 2.0]
        let dx = mid[0] - pivot[0]
        let dz = mid[2] - pivot[2]
        let d = Math.sqrt(dx * dx + dz * dz)
        if d < 0.01 { return }
        let ux = dx / d
        let uz = dz / d
        // Stand behind the handles on the bed floor (the seat's height), in
        // chassis space, facing the swing point.
        let chassis = ride.chassis.world_trs()
        let feet = [mid[0] + ux * GUNNER_BACK, chassis.translation[1] + ride.seat[1], mid[2] + uz * GUNNER_BACK]
        let q = chassis.rotation_quat_xyzw
        let local = rotate([-q[0], -q[1], -q[2], q[3]],
            [feet[0] - chassis.translation[0], feet[1] - chassis.translation[1], feet[2] - chassis.translation[2]])
        state.frame.update_transform([local[0], ride.seat[1], local[2]], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0])
        c.face(Math.atan2(ux, uz) - c.frame_yaw())
        hand_on(npc.left, grips[0], -PALM_TURN)
        hand_on(npc.right, grips[1], PALM_TURN)
    }
    c.man_turret = man_turret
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

    fn check_bearing() {
        if !c.health.alive() { return }
        if state.waiting_for_seat {
            state.waiting_for_seat = false
            c.refresh_motion()
            return
        }
        if !state.seated { return }
        if ride["claim_driver"] && !ride.truck.script_driver_active() {
            hooks.eject()
            c.refresh_motion()
            return
        }
        if !options["player_alive"] || options.player_alive() { driver.update() }
        else { driver.stop() }
        if !driver.turning() { bearing.play() }
        c.refresh_motion()
    }
    c.check_bearing = check_bearing
}
