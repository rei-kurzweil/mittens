import { smoke_for } from "../smoke.mms"

// A short smoke trail from a weapon (the machine pistol after a long string
// or an overheat, the rocket launcher after a shot), like the damaged truck
// engine's: a world-space pool, so the smoke streams behind a moving gun.
// puff(seconds) smokes for at least that long from now (again extends it,
// never shortens it); then the emission stops and the last puffs fade out.
// The pool is built with the weapon (smoke_for), so the first puff in a
// fight builds nothing, and goes when the anchor does; the frame listener
// runs only while it's smoking or fading.
// anchor: where the smoke leaves (a node on the weapon).
export fn weapon_smoke(name, anchor) {
    let state = { effect = null tick = null left = 0.0 }

    fn finish() {
        if state.tick { state.tick.remove() }
        state.tick = null
    }
    fn dispose() {
        finish()
        if state.effect { state.effect.dispose() }
        state.effect = null
    }
    fn build() {
        let effect = smoke_for(anchor, {
            name = name + "_trail" capacity = 18 size = 0.028 lifetime = 1.1 growth = 3.0
            interval = 0.05 velocity = [0.0, 0.3, 0.0] max_opacity = 0.5
        })
        effect.root
        anchor.attach(effect.source)
        state.effect = effect
    }
    fn puff(seconds) {
        if !anchor.is_alive() { return }
        if !state.effect { build() }
        state.left = Math.max(state.left, seconds)
        state.effect.start()
        if state.tick { return }
        state.tick = on(world, "FrameTick", fn(event) {
            // The weapon went (a raider removed, say): its smoke goes too.
            if !anchor.is_alive() {
                dispose()
                return
            }
            let effect = state.effect
            if state.left > 0.0 {
                state.left = state.left - event.dt_sec
                if state.left <= 0.0 { effect.stop() }
            }
            effect.update(event.dt_sec)
            if state.left <= 0.0 && effect.stats().active == 0 { finish() }
        })
    }
    build()
    return { puff = puff dispose = dispose }
}
