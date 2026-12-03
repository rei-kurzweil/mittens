import { core_damage } from "./core_damage.mms"

// The pickup's damage state: it owns operability, read from its parts'
// Integrity (damage received, whether or not the part can be cut).
//   engine block: smoking at 50%, burning at 25%, wrecked at 0 (explodes,
//                 stops driving); see core_damage. ENGINE_HP, 4.5 times a
//                 panel's, and it reaches over the whole hood and grille, so
//                 any hit on the front counts
//   each wheel:   inoperable at 30%; every dead wheel costs a quarter of
//                 the truck's traction, and set_on_wheel(fn(index, dead))
//                 lets the truck take the wheel away (and back on repair)
//   front wheels: both must work for the truck to drive or steer
//                 (drivable()); a dead rear wheel only costs traction
//   panels:       doors, roof and bed keep PANEL_HP (about one cut's worth:
//                 the cut threshold is 16), for the damage readout only; the
//                 cuts themselves are their Destroyables'
// Chassis space (forward is -Z: wheels 0 and 1 are the front pair). Attach
// `parts` to the chassis frame; the truck's set_control_input scales
// throttle by traction(), and only brakes when it isn't drivable() or is
// wrecked(). operable_wheels() counts the working wheels;
// set_on_drivable_changed(fn(drivable)) hears the front pair fail or be
// repaired (an AI driver can give up or bail out). on_wrecked(callback) lets
// a scene respawn or remove the truck; repair() restores everything and
// stops the smoke and fire. readout_parts(): [{ name, integrity, dead
// (the fraction at which it stops working), rect ([min_x, min_z, max_x,
// max_z], top-down chassis space) }] for truck_damage_readout.
let PANEL_HP = 16.0
let ENGINE_HP = PANEL_HP * 4.5
let WHEEL_HP = 30.0
let WHEELS = [[-0.80, 0.38, -1.25], [0.80, 0.38, -1.25], [-0.80, 0.38, 1.15], [0.80, 0.38, 1.15]]
let FRONT = [0, 1]
let WHEEL_RECT = [0.26, 0.62]
// Panels: [name, centre, reach, top-down rect].
let PANELS = [
    ["roof", [0.0, 1.85, -0.20], 0.80, [-0.70, -0.85, 0.70, 0.35]],
    ["door_left", [-0.85, 1.05, -0.25], 0.60, [-0.86, -0.80, -0.72, 0.25]],
    ["door_right", [0.85, 1.05, -0.25], 0.60, [0.72, -0.80, 0.86, 0.25]],
    ["bed", [0.0, 0.95, 1.40], 1.00, [-0.80, 0.40, 0.80, 2.35]],
]

fn wheel_part(index, state, integrities) {
    let integrity = Integrity.max(WHEEL_HP).reach(0.45).threshold("inoperable", 0.3) {
        name = "pickup_wheel_integrity_" + index
    }
    on(integrity, "DataEvent", fn(event) {
        if event == "inoperable" && !state.dead[index] {
            let was = state.drivable()
            state.dead[index] = true
            state.dead_wheels = state.dead_wheels + 1
            if state.on_wheel { state.on_wheel(index, true) }
            state.notify(was)
        }
    })
    integrities["" + index] = integrity
    let p = WHEELS[index]
    return T.position(p[0], p[1], p[2]) { name = "pickup_wheel_part_" + index integrity }
}

fn panel_part(spec) {
    let integrity = Integrity.max(PANEL_HP).reach(spec[2]) { name = "pickup_" + spec[0] + "_integrity" }
    let p = spec[1]
    let part = T.position(p[0], p[1], p[2]) { name = "pickup_" + spec[0] + "_part" integrity }
    return { part = part integrity = integrity }
}

export fn pickup_damage(options) {
    let state = { dead_wheels = 0 dead = [false, false, false, false] on_drivable = null on_wheel = null }
    state.drivable = fn() {
        for i in FRONT { if state.dead[i] { return false } }
        return true
    }
    state.notify = fn(was) {
        let now = state.drivable()
        if now != was && state.on_drivable { state.on_drivable(now) }
    }
    let integrities = {}
    let engine = core_damage({ prefix = "pickup_engine" position = [0.0, 0.95, -1.55] max = ENGINE_HP reach = 0.95 })
    let wheels = [wheel_part(0, state, integrities), wheel_part(1, state, integrities),
        wheel_part(2, state, integrities), wheel_part(3, state, integrities)]
    let panels = []
    for spec in PANELS { panels.push(panel_part(spec)) }
    let parts = T {
        name = "pickup_damage_parts"
        engine.part
        for wheel in wheels { wheel }
        for panel in panels { panel.part }
    }
    // What the readout draws, back to front: body panels, then wheels over them.
    let readout = [{ name = "engine" integrity = engine.integrity dead = 0.0 rect = [-0.80, -2.30, 0.80, -0.90] }]
    for i in range(len(PANELS)) {
        readout.push({ name = PANELS[i][0] integrity = panels[i].integrity dead = 0.0 rect = PANELS[i][3] })
    }
    for i in range(4) {
        let w = WHEELS[i]
        readout.push({ name = "wheel_" + i integrity = integrities["" + i] dead = 0.3
            rect = [w[0] - WHEEL_RECT[0] / 2.0, w[2] - WHEEL_RECT[1] / 2.0, w[0] + WHEEL_RECT[0] / 2.0, w[2] + WHEEL_RECT[1] / 2.0] })
    }
    fn repair() {
        engine.repair()
        for index in range(4) {
            integrities["" + index].repair()
            if state.dead[index] && state.on_wheel { state.on_wheel(index, false) }
        }
        for panel in panels { panel.integrity.repair() }
        let was = state.drivable()
        state.dead = [false, false, false, false]
        state.dead_wheels = 0
        state.notify(was)
    }
    return {
        parts = parts
        engine = engine.integrity
        repair = repair
        wrecked = engine.wrecked
        traction = fn() {
            if engine.wrecked() || !state.drivable() { return 0.0 }
            return Math.clamp(1.0 - 0.25 * state.dead_wheels, 0.0, 1.0)
        }
        drivable = fn() { return state.drivable() && !engine.wrecked() }
        operable_wheels = fn() { return 4 - state.dead_wheels }
        set_on_drivable_changed = fn(callback) { state.on_drivable = callback }
        set_on_wheel = fn(callback) { state.on_wheel = callback }
        set_on_wrecked = engine.set_on_wrecked
        readout_parts = fn() { return readout }
    }
}
