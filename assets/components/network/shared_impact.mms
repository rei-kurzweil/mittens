import { f32, vec4 } from "types"

// Each weapon has a fixed blast radius. A sample carries up to four
// consecutive impacts so the latest-value transport can recover a burst.
// oriented adds a rotation to each; velocity a world velocity too (shots
// rather than hits), and apply then takes it as a fourth argument, and
// send()'s tag (a number of the caller's, 0 without one) as a fifth.
// hit() applies here and on the peer; send() only on the peer.
type SharedImpactOptions = {
    socket: any
    name: str
    apply: any
    oriented?: bool
    velocity?: bool    // needs oriented
}

export fn shared_impact(options: SharedImpactOptions) -> any {
    let oriented = options["oriented"]
    let kind = { first: f32, count: f32, a: vec4, b: vec4, c: vec4, d: vec4 }
    if oriented {
        kind = { first: f32, count: f32, a: vec4, b: vec4, c: vec4, d: vec4,
            qa: vec4, qb: vec4, qc: vec4, qd: vec4 }
    }
    let moving = oriented && options["velocity"]
    if moving {
        kind = { first: f32, count: f32, a: vec4, b: vec4, c: vec4, d: vec4,
            qa: vec4, qb: vec4, qc: vec4, qd: vec4, va: vec4, vb: vec4, vc: vec4, vd: vec4 }
    }
    let empty = [0.0, 0.0, 0.0, 0.0]
    let state = { generation = 0 outgoing = null queue = {} first = 1 next = 1 received = 0 elapsed = 0.0 pump = null }

    fn queue_key(sequence: f32) -> str { return "" + (sequence % 64) }
    fn queued(sequence: f32, field: str) -> any {
        if sequence >= state.next { return empty }
        return state.queue[queue_key(sequence)][field]
    }

    fn send() {
        if !state.outgoing || !state.outgoing.ready() || state.first == state.next { return }
        let first = state.first
        let count = Math.clamp(state.next - first, 0, 4)
        let sample = {
            first = first count = count
            a = queued(first, "impact") b = queued(first + 1, "impact")
            c = queued(first + 2, "impact") d = queued(first + 3, "impact")
        }
        if oriented {
            sample.qa = queued(first, "rotation")
            sample.qb = queued(first + 1, "rotation")
            sample.qc = queued(first + 2, "rotation")
            sample.qd = queued(first + 3, "rotation")
        }
        if moving {
            sample.va = queued(first, "velocity")
            sample.vb = queued(first + 1, "velocity")
            sample.vc = queued(first + 2, "velocity")
            sample.vd = queued(first + 3, "velocity")
        }
        state.outgoing.write(sample)
    }

    fn send_shot(position: vec3, amount: f32, rotation: any, velocity: any, tag: any) {
        if !state.outgoing || state.next - state.first >= 64 { return }
        let moved = empty
        if velocity != null { moved = [velocity[0], velocity[1], velocity[2], 0.0] }
        if tag != null { moved = [moved[0], moved[1], moved[2], tag] }
        state.queue[queue_key(state.next)] = {
            impact = [position[0], position[1], position[2], amount] rotation = rotation velocity = moved
        }
        state.next = state.next + 1
        if state.next == state.first + 1 { state.pump.bypass(false) }
        send()
    }

    fn hit(position: vec3, amount: f32, rotation: any) {
        if moving { options.apply(position, amount, rotation, null, 0.0) }
        else { options.apply(position, amount, rotation) }
        send_shot(position, amount, rotation, null, null)
    }

    fn disconnect() {
        state.generation = state.generation + 1
        state.outgoing = null
        state.queue = {}
        state.first = 1
        state.next = 1
        state.received = 0
        state.elapsed = 0.0
        state.pump.bypass(true)
    }

    fn connect(group: any, address: str) {
        disconnect()
        let generation = state.generation
        let impact_name = options.name + ".impact"
        let ack_name = impact_name + ".ack"
        let outgoing = options.socket.publish(impact_name).to(address).type(kind)
        let incoming = options.socket.subscribe(impact_name).from(address).type(kind)
        let ack = options.socket.publish(ack_name).to(address).type(f32)
        let acknowledged = options.socket.subscribe(ack_name).from(address).type(f32)
        group.attach(outgoing)
        group.attach(incoming)
        group.attach(ack)
        group.attach(acknowledged)
        state.outgoing = outgoing
        on(incoming, "UdpSample", fn(event) {
            if generation != state.generation { return }
            let sample = event.value
            let slots = [sample.a, sample.b, sample.c, sample.d]
            let rotations = []
            if oriented { rotations = [sample.qa, sample.qb, sample.qc, sample.qd] }
            let velocities = []
            if moving { velocities = [sample.va, sample.vb, sample.vc, sample.vd] }
            for i in range(Math.clamp(Math.floor(sample.count), 0, 4)) {
                let sequence = sample.first + i
                if sequence == state.received + 1 {
                    let impact = slots[i]
                    let at = [impact[0], impact[1], impact[2]]
                    if moving {
                        let v = velocities[i]
                        options.apply(at, impact[3], rotations[i], [v[0], v[1], v[2]], v[3])
                    } else { options.apply(at, impact[3], rotations[i]) }
                    state.received = sequence
                }
            }
            if ack.ready() { ack.write(state.received) }
        })
        on(acknowledged, "UdpSample", fn(event) {
            if generation != state.generation { return }
            let last = Math.floor(event.value)
            if last < state.first || last >= state.next { return }
            for i in range(last - state.first + 1) { state.queue[queue_key(state.first + i)] = null }
            state.first = last + 1
            if state.first == state.next { state.pump.bypass(true) }
            send()
        })
    }

    state.pump = on(world, "FrameTick", fn(event) {
        state.elapsed = state.elapsed + event.dt_sec
        if state.elapsed < 0.05 { return }
        state.elapsed = 0.0
        send()
    })
    state.pump.bypass(true)
    return { hit = hit send = send_shot connect = connect disconnect = disconnect }
}
