import { seated_lower_body_pose } from "../../poses/mitten/floor-seated.pose.mms"
import { rotate } from "./util.mms"

// Distance from the driver's door at which the NPC can get back in.
let BOARD_DISTANCE = 1.4

// Riding options.vehicle (ride), on npc_mitten's shared context c: seated
// in it or on foot by its door, boarding (hooks.approach(dt)), getting out
// (hooks.eject()), moving to another chassis (hooks.set_chassis(chassis)),
// and with a driver, c.check_bearing() on its bearing timer. Death and
// disarming both take Mitten out through the driver's door.
export fn npc_vehicle(c, ride) {
    let options = c.options
    let npc = c.npc
    let state = c.state
    let hooks = c.hooks
    let events = c.events
    let driver = c.driver
    let bearing = c.bearing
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
            let follow_height = ride["priority"] && !c.gravity_walker
            if follow_height { door[1] = ride.ground_y }
            c.walk_to(door, dt, follow_height)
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
