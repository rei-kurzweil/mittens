import { f32, vec3, vec4 } from "types"

// Two peers publish only while they own the pickup. A mount or control change
// claims it; simultaneous claims favor the host. The resting pose stays owned
// by the last driver so a late peer receives it along with the hydraulic state.
// options.probe (MotionProbe) and options.blend (MotionBlend) sit under the
// target: the owner sends its motion, and while this peer follows, the blend is
// the target's only writer (local contacts leave it alone then).
// options.follow_peer(following, occupied, scripted) hears of every change.
// occupied is sent as 1 for a player at the wheel, 2 for a scripted driver.
export fn pickup_replication(options) {
    let kind = {
        revision: f32, owner: f32, occupied: f32, powered: f32,
        translation: vec3, rotation: vec4, hydraulics: vec4
        linear: vec3, acceleration: vec3, angular: vec3
    }
    let state = { revision = 0 owner = 1 occupied = false scripted = false elapsed = 0.0 outgoing = null generation = 0 }
    fn owns() { return state.owner == options.rank }
    fn claim() {
        if !state.outgoing { return true }
        if !owns() {
            if state.occupied { return false }
            state.owner = options.rank
            state.revision = state.revision + 1
            print("[pickup] " + options.name + ": claimed by rank " + options.rank + " (now simulating here)")
            options.follow_peer(false, false, false)
        }
        return true
    }
    fn send() {
        if !owns() || !state.outgoing || !state.outgoing.ready() { return }
        let pose = options.target.world_trs()
        let occupied = 0.0
        let powered = 0.0
        if state.occupied { occupied = 1.0 }
        if state.occupied && options.scripted() { occupied = 2.0 }
        if options.powered() { powered = 1.0 }
        state.outgoing.write({
            revision = state.revision owner = state.owner occupied = occupied powered = powered
            translation = pose.translation rotation = pose.rotation_quat_xyzw hydraulics = options.hydraulics()
            linear = options.probe.linear() acceleration = options.probe.acceleration() angular = options.probe.angular()
        })
    }
    fn mount_changed(occupied) {
        let was_owner = owns()
        if occupied && !claim() { options.follow_peer(true, true, state.scripted) return }
        if !owns() { return }
        if state.occupied != occupied {
            state.occupied = occupied
            if was_owner { state.revision = state.revision + 1 }
        }
        send()
    }
    fn connect(group, address) {
        state.generation = state.generation + 1
        let generation = state.generation
        let outgoing = options.socket.publish(options.name).to(address).type(kind)
        let incoming = options.socket.subscribe(options.name).from(address).type(kind)
        group.attach(outgoing)
        group.attach(incoming)
        state.outgoing = outgoing
        if options.mounted() { mount_changed(true) }
        if !owns() { options.follow_peer(true, state.occupied, state.scripted) }
        on(incoming, "UdpSample", fn(event) {
            if generation != state.generation { return }
            let value = event.value
            if value.owner != 3 - options.rank || value.revision < state.revision { return }
            if value.revision == state.revision && value.owner > state.owner { return }
            let already_following = !owns()
            let occupied = value.occupied > 0.5
            let scripted = value.occupied > 1.5
            let changed = !already_following || occupied != state.occupied || scripted != state.scripted
            state.revision = value.revision
            state.owner = value.owner
            state.occupied = occupied
            state.scripted = scripted
            if changed {
                if !already_following {
                    print("[pickup] " + options.name + ": rank " + value.owner + " owns it (following its pose here)")
                }
                options.follow_peer(true, occupied, scripted)
                // Whoever was in their lap has just taken it over.
                if owns() { return }
            }
            options.blend.correct({ translation = value.translation rotation_quat_xyzw = value.rotation
                linear = value.linear acceleration = value.acceleration angular = value.angular })
            options.apply_controls(value.powered > 0.5, value.hydraulics)
        })
    }
    fn retire_channels() {
        state.generation = state.generation + 1
        state.outgoing = null
    }
    fn disconnect() {
        retire_channels()
        if !owns() {
            state.revision = state.revision + 1
            state.owner = options.rank
            state.occupied = false
            state.scripted = false
            options.follow_peer(false, false, false)
        }
    }
    let pump = on_global("FrameTick", fn(event) {
        if !state.outgoing { return }
        state.elapsed = state.elapsed + event.dt_sec
        if state.elapsed >= 0.05 { state.elapsed = 0.0 send() }
    })
    fn dispose() {
        retire_channels()
        pump.remove()
    }
    return { claim = claim mount_changed = mount_changed connect = connect disconnect = disconnect
        owns_motion = fn() { return !state.outgoing || owns() } dispose = dispose }
}
