// options.arrival: the NPC drops from a ledge to its position under this.
let ARRIVAL_GRAVITY = 9.8

// options.arrival = { from, wait_seconds }, on npc_mitten's shared context
// c: c.begin_arrival() starts it at world point from (a ledge) to wait
// there, then drop to position with a little forward drift, then patrol and
// fight as usual; c.advance_arrival(dt) runs it while arriving. can_attack
// holds fire until landing, and no walking happens before it.
export fn npc_arrival(c) {
    let options = c.options
    let npc = c.npc
    let arrival = c.arrival
    fn advance_arrival(dt) {
        arrival.time = arrival.time + dt
        let to = options.position
        if arrival.phase == "wait" {
            if c.gravity_walker { c.steer(0.0, 0.0) }
            if arrival.time < options.arrival.wait_seconds { return }
            arrival.phase = "fall"
            arrival.time = 0.0
            return
        }
        if c.gravity_walker {
            // Walk off the ledge toward the position; gravity does the drop.
            let here = npc.root.world_trs().translation
            let dx = to[0] - here[0]
            let dz = to[2] - here[2]
            let distance = Math.sqrt(dx * dx + dz * dz)
            if distance > 0.3 {
                c.face(Math.atan2(-dx, -dz) - c.frame_yaw())
                c.steer(dx / distance * c.travel_speed, dz / distance * c.travel_speed)
            } else {
                c.steer(0.0, 0.0)
            }
            // The drop ends a moment after a fall from the ledge would have.
            if arrival.time < arrival.fall_seconds + 1.5 { return }
            arrival.phase = null
            c.set_activity("arriving", false)
            c.resume_motion()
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
        c.set_activity("arriving", false)
        c.resume_motion()
    }
    fn begin_arrival() {
        let from = options.arrival.from
        arrival.phase = "wait"
        arrival.from = from
        let height = from[1] - options.position[1]
        if height < 0.01 { height = 0.01 }
        arrival.fall_seconds = Math.sqrt(2.0 * height / ARRIVAL_GRAVITY)
        npc.root.set_translation(from, "world")
        c.set_activity("arriving", true)
    }
    c.advance_arrival = advance_arrival
    c.begin_arrival = begin_arrival
}
