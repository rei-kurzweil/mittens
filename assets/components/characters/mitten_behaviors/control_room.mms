// One living raider operates the desks in order. A different raider can
// finish the job if the operator goes down. Once done they start over if a
// turret is turned back on them (or disarmed).
export fn mitten_control_room(control, approaches, inside) {
    let state = { operator = null camera = 0 step = 0 elapsed = 0.0 }
    fn destination(slot) {
        if slot != state.operator { return null }
        let desks = approaches()
        if !desks || len(desks) == 0 || state.camera >= len(control.state.turrets) { return null }
        return desks[Math.min(state.camera, len(desks) - 1)].world_trs().translation
    }
    // Every turret still working is armed, against players and not raiders.
    fn captured() {
        for turret in control.state.turrets {
            if !turret.broken && (!turret.armed || !turret.attack_players || turret.attack_raiders) { return false }
        }
        return true
    }
    fn tick(slots, dt) {
        if state.camera >= len(control.state.turrets) && !captured() { state.camera = 0 state.step = 0 }
        let desks = approaches()
        if !desks || len(desks) == 0 || state.camera >= len(control.state.turrets) { return }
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
        let target = desks[Math.min(state.camera, len(desks) - 1)].world_trs().translation
        // current.root stays at spawn. Locomotion moves the avatar beneath it.
        let feet = state.operator.current.npc.root.world_trs().translation
        let dx = feet[0] - target[0]
        let dz = feet[2] - target[2]
        if dx * dx + dz * dz > 0.55 * 0.55 || Math.abs(feet[1] - target[1]) > 0.4 {
            state.elapsed = 0.0
            return
        }
        state.elapsed = state.elapsed + dt
        if state.elapsed < 1.0 { return }
        control.raider_console_step(state.camera, state.step)
        state.elapsed = 0.0
        state.step = state.step + 1
        if state.step < 4 { return }
        state.step = 0
        state.camera = state.camera + 1
        if state.camera >= len(control.state.turrets) { state.operator = null }
    }
    return { tick = tick destination = destination captured = captured }
}
