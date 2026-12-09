// One living raider operates the desks in order. A different raider can
// finish the job if the operator goes down.
export fn mitten_control_room(control, approaches, inside) {
    let state = { operator = null desk = 0 step = 0 elapsed = 0.0 }
    fn destination(slot) {
        if slot != state.operator { return null }
        let desks = approaches()
        if !desks || state.desk >= len(desks) { return null }
        return desks[state.desk].world_trs().translation
    }
    fn tick(slots, dt) {
        let desks = approaches()
        if !desks || state.desk >= len(desks) { return }
        if state.operator {
            let slot = state.operator
            if !slot.current || !slot.current.alive() || !inside(slot.current.center()) {
                state.operator = null
                state.elapsed = 0.0
            }
        }
        if !state.operator {
            for slot in slots {
                if !slot.aboard && slot.current && slot.current.alive() && inside(slot.current.center()) {
                    state.operator = slot
                    break
                }
            }
        }
        if !state.operator { return }
        let target = desks[state.desk].world_trs().translation
        let feet = state.operator.current.root.world_trs().translation
        let dx = feet[0] - target[0]
        let dz = feet[2] - target[2]
        if dx * dx + dz * dz > 0.55 * 0.55 || Math.abs(feet[1] - target[1]) > 0.4 {
            state.elapsed = 0.0
            return
        }
        state.elapsed = state.elapsed + dt
        if state.elapsed < 1.0 { return }
        control.raider_console_step(state.desk, state.step)
        state.elapsed = 0.0
        state.step = state.step + 1
        if state.step < 4 { return }
        state.step = 0
        state.desk = state.desk + 1
        if state.desk >= len(desks) { state.operator = null }
    }
    return { tick = tick destination = destination }
}
