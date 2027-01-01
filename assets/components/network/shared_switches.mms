import { f32, str } from "types"

// A few on/off switches that either player can flip, and both see the same.
//
//   let switches = shared_switches("garage.lights", [true, true], fn(index: f32, on: bool) { ... })
//   switches.toggle(0)
//
// `changed` hears every switch that flips, here or from the other player.
//
// Each flip counts one up; whichever player has the higher count is right, and
// the host is when both flipped at once. Nothing is sent at rest: a flip, or
// joining, is sent REPEATS times, and so is the answer to an older count.
// Returns { toggle(index), is_on(index), connect(socket, group, address,
// rank), disconnect() }; rank is 1 on the host and 2 on the client.
let SEND_INTERVAL = 0.1
let REPEATS = 5

export fn shared_switches(name: str, start: any, changed: any) -> any {
    let state = { on = [], seq = 0, out = null, incoming = null, repeats = 0, elapsed = 0.0, ticker = null }
    for value in start { state.on.push(value) }

    fn mask() -> f32 {
        let total = 0
        let bit = 1
        for value in state.on {
            if value { total = total + bit }
            bit = bit * 2
        }
        return total
    }
    fn apply(bits: f32) {
        let bit = 1
        for i in range(len(state.on)) {
            let value = Math.floor(bits / bit) % 2 == 1
            bit = bit * 2
            if value != state.on[i] {
                state.on[i] = value
                changed(i, value)
            }
        }
    }
    fn announce() {
        if !state.out { return }
        state.repeats = REPEATS
        state.elapsed = SEND_INTERVAL
        state.ticker.bypass(false)
    }
    state.ticker = on(world, "FrameTick", fn(event) {
        if !state.out || state.repeats <= 0 {
            state.ticker.bypass(true)
            return
        }
        state.elapsed = state.elapsed + event.dt_sec
        if state.elapsed < SEND_INTERVAL || !state.out.ready() { return }
        state.elapsed = 0.0
        state.repeats = state.repeats - 1
        state.out.write({ seq = state.seq, mask = mask() })
    })
    state.ticker.bypass(true)

    fn toggle(index: f32) {
        state.on[index] = !state.on[index]
        state.seq = state.seq + 1
        changed(index, state.on[index])
        announce()
    }
    fn connect(socket: any, group: any, address: str, rank: f32) {
        let kind = { seq: f32, mask: f32 }
        let out = socket.publish(name).to(address).type(kind)
        let incoming = socket.subscribe(name).from(address).type(kind)
        group.attach(out)
        group.attach(incoming)
        state.out = out
        state.incoming = incoming
        on(incoming, "UdpSample", fn(event) {
            if state.incoming != incoming { return }
            let value = event.value
            if value.seq < state.seq {
                if state.repeats <= 0 { announce() }
                return
            }
            if value.seq == state.seq && rank == 1 { return }
            state.seq = value.seq
            apply(value.mask)
        })
        announce()
    }
    fn disconnect() {
        state.out = null
        state.incoming = null
    }
    return { toggle = toggle, is_on = fn(index: f32) { return state.on[index] }, connect = connect, disconnect = disconnect }
}
