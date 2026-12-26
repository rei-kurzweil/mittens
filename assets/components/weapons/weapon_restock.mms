// Animation time is relative to the first keyframe. The clip stays idle
// visually and runs only after stock is used. Shared weapons defer a
// ready restock while held, and putting one down restarts its countdown
// (`restart`), so it never vanishes right after it's dropped.
let RESTOCK_SECONDS = 60.0

export fn weapon_restock(name: str, beats_per_second: f32, restore: any, seconds: f32) -> any {
    let state = { pending = false }
    if seconds == null { seconds = RESTOCK_SECONDS }
    let delay = seconds * beats_per_second
    let events = T {}
    let timer = Animation.paused().length(delay) {
        name = name + "_restock_timer"
        Keyframe.at(0.0) {}
        Keyframe.at(delay) { emit_data(events, "RestockDue") }
    }
    on(events, "DataEvent", fn(event) {
        if event == "RestockDue" && state.pending {
            state.pending = false
            restore()
        }
    })
    fn start() {
        if state.pending { return }
        state.pending = true
        timer.play()
    }
    fn cancel() {
        if !state.pending { return }
        state.pending = false
        timer.pause()
    }
    // Count the full time again from now: a running countdown starts over
    // (play() restarts the clip), and one that came due while held (`due`)
    // runs once more instead of restoring at once.
    fn restart(due: bool) {
        if !state.pending && !due { return }
        state.pending = true
        timer.play()
    }
    let root = T { timer events }
    return { root = root start = start cancel = cancel restart = restart }
}

// A pickup's stand stays put while its ammo can travel to a weapon or an
// equipment slot. Each refill has a unique name for round-arming messages.
export fn ammo_restock_slot(name: str, seconds: f32, beats_per_second: f32, make: any) -> any {
    return moving_restock_slot(name, seconds, beats_per_second, make, null)
}

// Items on a stand that moves (a cabinet on a train): each rests in `holder`,
// which goes to `loose` (a T at the scene's origin) when the item is first
// taken, so what's put down elsewhere stays there. Call it for every item;
// it brings the holder back to `anchor` and returns it.
export fn hold_until_taken(item: any, holder: any, anchor: any, loose: any) -> any {
    anchor.attach(holder)
    holder.attach(item)
    on(item, "GrabStart", fn(event) { if event.target == item { loose.attach(holder) } })
    return holder
}

// The same, on a stand that moves (`loose`: see hold_until_taken; null: it
// doesn't).
export fn moving_restock_slot(name: str, seconds: f32, beats_per_second: f32, make: any, loose: any) -> any {
    if seconds == null { return make(name) }
    let slot = T { name = name + "_stock" }
    let generation = 0
    let timer = null
    let holder = null
    if loose { holder = T { name = name + "_holder" } }
    fn refill() {
        let label = name
        if generation > 0 { label = name + "_restock_" + generation }
        generation = generation + 1
        let ammo = make(label)
        ammo.on_consumed = timer.start
        if loose { hold_until_taken(ammo, holder, slot, loose) } else { slot.attach(ammo) }
    }
    timer = weapon_restock(name, beats_per_second, refill, seconds)
    slot.attach(timer.root)
    refill()
    return slot
}
