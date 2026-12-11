// Locally pause each secondary-motion root when solid cover blocks the
// observer's view. This only affects the supplied avatar's model.
// Returns { remove(), hold(on) }: hold(true) keeps it paused whatever the
// cover (e.g. while the NPC isn't drawn at all), hold(false) lets the cover
// check decide again. Springs that arrive with the model (after it loads)
// get the current state too.
export fn secondary_motion_visibility(model, center, observer) {
    let state = { elapsed = 1.0 paused = false blocked = false held = false }
    fn apply() {
        let paused = state.blocked || state.held
        if paused == state.paused { return }
        state.paused = paused
        for motion in model.query_all("secondary_motion") { motion.set_paused(paused) }
    }
    on(model, "GLTFInitialized", fn(event) {
        for motion in model.query_all("secondary_motion") { motion.set_paused(state.paused) }
    })
    let tick = on_global("FrameTick", fn(event) {
        state.elapsed = state.elapsed + event.dt_sec
        if state.elapsed < 1.0 { return }
        state.elapsed = 0.0
        let from = observer.world_trs().translation
        let to = center.world_trs().translation
        let d = [to[0] - from[0], to[1] - from[1], to[2] - from[2]]
        let distance = Math.sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2])
        let blocked = false
        if distance > 1.2 {
            let start = [from[0] + d[0] * 0.6 / distance, from[1] + d[1] * 0.6 / distance,
                from[2] + d[2] * 0.6 / distance]
            let hit = Physics.raycast(start, d, distance - 0.6)
            blocked = hit != null && hit.distance < distance - 1.2
        }
        state.blocked = blocked
        apply()
    })
    return {
        remove = fn() { tick.remove() }
        hold = fn(on) {
            state.held = on
            apply()
        }
    }
}
