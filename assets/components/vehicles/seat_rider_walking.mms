// A seat holds its rider still: walking is off while mounted and restored to
// its previous state on dismount, including a forced dismount (MountEnded
// still fires). The vehicle's script owns this; the attachment system only
// makes and removes the connection.
//
// A seat removed with its rider aboard (a truck replaced after a fall) may
// lose its own MountEnded handler with it, so whoever removes a seat calls
// mountable.release_rider() first. Restoring twice is harmless.
export fn hold_rider_walking(mountable) {
    let state = { previous = null rider = null }
    fn release() {
        let rider = state.rider
        if state.previous != null && rider && rider.is_alive() { rider.set_locomotion_enabled(state.previous) }
        state.previous = null
        state.rider = null
    }
    on(mountable, "MountStarted", fn(event) {
        let rider = event.rider
        if !rider.is_alive() { return }
        // A second start without an end keeps the walking state from before
        // the first.
        if state.previous == null { state.previous = rider.locomotion_enabled() }
        state.rider = rider
        rider.set_locomotion_enabled(false)
    })
    on(mountable, "MountEnded", fn(event) { release() })
    mountable.release_rider = release
}
