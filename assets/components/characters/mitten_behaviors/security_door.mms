import { rocket } from "../../projectiles/rocket.mms"

// Station coordinates run east from the door along the corridor. Any walker
// can use the squad's breach rounds, including a lone pistol carrier.
export fn security_door_attack(control, room, frame, impacts) {
    let door_x = room.x + room.depth / 2.0
    fn local(p) {
        if frame { return frame.local_point(p) }
        return p
    }
    fn world_at(x, y, z) {
        if frame { return frame.world_point([x, y, z]) }
        return [x, y, z]
    }
    let aim = world_at(door_x + 0.4, 1.2, room.z)
    let stand = world_at(door_x + 7.0, 0.0, room.z)
    let state = { next = 0.0 }
    fn shut() { return len(control.state.doors) > 1 && control.state.doors[1].shut }
    // Count impacts at the slab, including player rockets. A shot at the
    // adjacent wall or one fired through the open doorway does no damage.
    fn impact(point) {
        if !shut() { return }
        let p = local(point)
        if Math.abs(p[0] - door_x - 0.15) <= 0.33 && Math.abs(p[2] - room.z) <= 0.75
            && p[1] >= 0.0 && p[1] <= 2.4 { control.hit_security_door() }
    }
    // Called on the host's staggered decision beat. Reposition even when
    // the player closes the door after a walker has passed the firing line.
    fn order(feet, now) {
        if !shut() { return null }
        let p = local(feet)
        let distance = p[0] - door_x
        if distance < 0.0 || distance > 7.6 || Math.abs(p[2] - room.z) > 1.3 || p[1] < -0.6 || p[1] > 4.5 { return null }
        let yaw = Math.atan2(stand[0] - aim[0], stand[2] - aim[2])
        if Math.abs(distance - 7.0) > 0.35 || Math.abs(p[2] - room.z) > 0.35 {
            return { walk = stand }
        }
        if now >= state.next {
            state.next = now + 3.0
            // The firing line is on the lower flight. Aim down from the
            // walker's height and start the round clear of its body.
            let pitch = Math.atan2(-p[1], distance - 1.3)
            let launch = world_at(door_x + distance - 0.9, p[1] + 1.2, room.z)
            let cy = Math.cos(yaw / 2.0)
            let sy = Math.sin(yaw / 2.0)
            let cp = Math.cos(pitch / 2.0)
            let sp = Math.sin(pitch / 2.0)
            let pose = { translation = launch rotation_quat_xyzw = [cy*sp, sy*cp, -sy*sp, cy*cp] scale = [1.0, 1.0, 1.0] }
            let shot = rocket({ pose = pose
                impact = impacts.hit fast = false })
            if impacts["launch"] { impacts.launch(pose, [0.0, 0.0, 0.0], false, shot.flight) }
        }
        return { yaw = yaw }
    }
    return { order = order impact = impact }
}
