import { f32, str } from "types"

// Reliable, ordered text events to the peer, as in shared_impact: a sample
// carries up to four consecutive events, and the peer acknowledges the last
// one it applied. send(text) queues one (up to 64 unacknowledged); the peer
// runs options.apply(text). Events sent while disconnected are dropped, so
// resend lasting state after connect.
export fn shared_events(options: any) -> any {
    let kind = { first: f32, count: f32, a: str, b: str, c: str, d: str }
    let state = { generation = 0 outgoing = null queue = {} first = 1 next = 1 received = 0 elapsed = 0.0 pump = null }

    fn queue_key(sequence: f32) -> str { return "" + (sequence % 64) }
    fn queued(sequence: f32) -> str {
        if sequence >= state.next { return "" }
        return state.queue[queue_key(sequence)]
    }

    fn flush() {
        if !state.outgoing || !state.outgoing.ready() || state.first == state.next { return }
        let first = state.first
        state.outgoing.write({
            first = first count = Math.clamp(state.next - first, 0, 4)
            a = queued(first) b = queued(first + 1) c = queued(first + 2) d = queued(first + 3)
        })
    }

    fn send(text: str) {
        if !state.outgoing || state.next - state.first >= 64 { return }
        state.queue[queue_key(state.next)] = text
        state.next = state.next + 1
        if state.next == state.first + 1 { state.pump.bypass(false) }
        flush()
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
        let event_name = options.name + ".events"
        let ack_name = event_name + ".ack"
        let outgoing = options.socket.publish(event_name).to(address).type(kind)
        let incoming = options.socket.subscribe(event_name).from(address).type(kind)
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
            for i in range(Math.clamp(Math.floor(sample.count), 0, 4)) {
                let sequence = sample.first + i
                if sequence == state.received + 1 {
                    options.apply(slots[i])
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
            flush()
        })
    }

    state.pump = on(world, "FrameTick", fn(event) {
        state.elapsed = state.elapsed + event.dt_sec
        if state.elapsed < 0.05 { return }
        state.elapsed = 0.0
        flush()
    })
    state.pump.bypass(true)
    // For good: whatever this belongs to is being removed.
    fn dispose() {
        disconnect()
        state.pump.remove()
    }
    return { send = send connect = connect disconnect = disconnect dispose = dispose }
}
