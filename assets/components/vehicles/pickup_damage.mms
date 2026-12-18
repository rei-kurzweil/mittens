import { core_damage } from "./core_damage.mms"

// The pickup's damage state: it owns operability, read from its parts'
// Integrity (damage received, whether or not the part can be cut).
//   engine block: smoking at 50%, burning at 30% (then burns down to a
//                 wreck in 10 s unless repaired), wrecked at 0 (explodes,
//                 stops driving); see core_damage. ENGINE_HP, 4.5 times a
//                 door's, and it reaches over the whole hood and grille, so
//                 any hit on the front counts
//   each wheel:   inoperable at 30%; every dead wheel costs a quarter of
//                 the truck's traction, and set_on_wheel(fn(index, dead))
//                 lets the truck take the wheel away (and back on repair).
//                 Front wheels have WHEEL_HP, rear ones REAR_WHEEL_HP
//   front wheels: both must work for the truck to drive or steer
//                 (drivable()); the engine is the only other part that
//                 stops it
//   rear wheels:  a dead one drops its corner and drags: the truck crawls
//                 but still drives
//   panels:       roof PANEL_HP (about one cut's worth: the cut threshold
//                 is 16), doors DOOR_HP and the bed BED_HP; the cuts
//                 themselves are their Destroyables'
//   bed:          inoperable at 20%: it takes both rear wheels with it and
//                 the back drops onto the ground. The truck crawls but still
//                 drives (bed_dead())
//   dead wheels:  each one's corner rests on the ground (the truck tilts
//                 onto it) and adds a quarter of drag(); with both front
//                 wheels gone the truck can't drive itself, but isn't
//                 wrecked: it stays, and can still be pushed
// Two measures: Destroyable.threshold (the truck's, per ~12 cm cell) is how
// much damage one spot takes before a chunk is cut out of it; these HP are
// how much a part takes in all, holed or not, before it stops working.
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
let DOOR_HP = PANEL_HP * 1.5
// Three times its old 40, so the bed outlasts a few hits near the back.
let BED_HP = 120.0
let ENGINE_HP = DOOR_HP * 4.5
let WHEEL_HP = 30.0
// The rear pair sit under the bed, where most hits on the back land.
let REAR_WHEEL_HP = 60.0
let WHEELS = [[-0.80, 0.38, -1.25], [0.80, 0.38, -1.25], [-0.80, 0.38, 1.15], [0.80, 0.38, 1.15]]
let FRONT = [0, 1]
let WHEEL_RECT = [0.26, 0.62]
// Panels: [name, centre, reach, top-down rect, hit points].
let PANELS = [
    ["roof", [0.0, 1.85, -0.20], 0.80, [-0.70, -0.85, 0.70, 0.35], PANEL_HP],
    ["door_left", [-0.85, 1.05, -0.25], 0.60, [-0.86, -0.80, -0.72, 0.25], DOOR_HP],
    ["door_right", [0.85, 1.05, -0.25], 0.60, [0.72, -0.80, 0.86, 0.25], DOOR_HP],
    ["bed", [0.0, 0.95, 1.40], 1.00, [-0.80, 0.40, 0.80, 2.35], BED_HP],
]
let BED_DEAD = 0.2
let REAR = [2, 3]

fn wheel_part(index, state, integrities) {
    let hp = WHEEL_HP
    if index == REAR[0] || index == REAR[1] { hp = REAR_WHEEL_HP }
    let integrity = Integrity.max(hp).reach(0.45).threshold("inoperable", 0.3) {
        name = "pickup_wheel_integrity_" + index
    }
    on(integrity, "DataEvent", fn(event) {
        if event == "inoperable" { state.kill_wheel(index) }
    })
    integrities["" + index] = integrity
    let p = WHEELS[index]
    return T.position(p[0], p[1], p[2]) { name = "pickup_wheel_part_" + index integrity }
}

fn panel_part(spec) {
    let integrity = Integrity.max(spec[4]).reach(spec[2]) { name = "pickup_" + spec[0] + "_integrity" }
    if spec[0] == "bed" {
        integrity = Integrity.max(spec[4]).reach(spec[2]).threshold("inoperable", BED_DEAD) { name = "pickup_bed_integrity" }
    }
    let p = spec[1]
    let part = T.position(p[0], p[1], p[2]) { name = "pickup_" + spec[0] + "_part" integrity }
    return { part = part integrity = integrity }
}

export fn pickup_damage(options) {
    let state = { dead_wheels = 0 dead = [false, false, false, false] on_drivable = null on_wheel = null bed_dead = false }
    state.drivable = fn() {
        for i in FRONT { if state.dead[i] { return false } }
        return true
    }
    state.notify = fn(was) {
        let now = state.drivable()
        if now != was && state.on_drivable { state.on_drivable(now) }
    }
    state.kill_wheel = fn(index) {
        if state.dead[index] { return }
        let was = state.drivable()
        state.dead[index] = true
        state.dead_wheels = state.dead_wheels + 1
        if state.on_wheel { state.on_wheel(index, true) }
        state.notify(was)
    }
    let integrities = {}
    let engine = core_damage({ prefix = "pickup_engine" position = [0.0, 0.95, -1.55] max = ENGINE_HP reach = 0.95
        wreck_blast = { radius = 8.0 speed = 6.0 spin = 4.0 } })
    let wheels = [wheel_part(0, state, integrities), wheel_part(1, state, integrities),
        wheel_part(2, state, integrities), wheel_part(3, state, integrities)]
    let panels = []
    for spec in PANELS { panels.push(panel_part(spec)) }
    let bed = panels[len(panels) - 1].integrity
    on(bed, "DataEvent", fn(event) {
        if event == "inoperable" && !state.bed_dead {
            state.bed_dead = true
            for i in REAR { state.kill_wheel(i) }
        }
    })
    let parts = T {
        name = "pickup_damage_parts"
        engine.part
        for wheel in wheels { wheel }
        for panel in panels { panel.part }
    }
    // What the readout draws, back to front: body panels, then wheels over them.
    // is_dead: stopped working whatever its own integrity says (rear wheels
    // taken by the bed).
    let readout = [{ name = "engine" integrity = engine.integrity dead = 0.0 rect = [-0.80, -2.30, 0.80, -0.90]
        is_dead = engine.wrecked }]
    for i in range(len(PANELS)) {
        let dead_at = 0.0
        let is_dead = fn() { return false }
        if PANELS[i][0] == "bed" {
            dead_at = BED_DEAD
            is_dead = fn() { return state.bed_dead }
        }
        readout.push({ name = PANELS[i][0] integrity = panels[i].integrity dead = dead_at rect = PANELS[i][3] is_dead = is_dead })
    }
    fn wheel_dead(i) { return fn() { return state.dead[i] } }
    for i in range(4) {
        let w = WHEELS[i]
        readout.push({ name = "wheel_" + i integrity = integrities["" + i] dead = 0.3 is_dead = wheel_dead(i)
            rect = [w[0] - WHEEL_RECT[0] / 2.0, w[2] - WHEEL_RECT[1] / 2.0, w[0] + WHEEL_RECT[0] / 2.0, w[2] + WHEEL_RECT[1] / 2.0] })
    }
    fn repair() {
        engine.repair()
        for index in range(4) { integrities["" + index].repair() }
        for panel in panels { panel.integrity.repair() }
        let was = state.drivable()
        state.bed_dead = false
        let came_back = state.dead
        state.dead = [false, false, false, false]
        state.dead_wheels = 0
        // After the reset, so drag() reads the repaired truck.
        for index in range(4) {
            if came_back[index] && state.on_wheel { state.on_wheel(index, false) }
        }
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
        drag = fn() { return 0.25 * state.dead_wheels }
        bed_dead = fn() { return state.bed_dead }
        set_on_drivable_changed = fn(callback) { state.on_drivable = callback }
        set_on_wheel = fn(callback) { state.on_wheel = callback }
        set_on_wrecked = engine.set_on_wrecked
        readout_parts = fn() { return readout }
    }
}
