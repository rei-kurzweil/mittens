import { smoke } from "../smoke.mms"
import { player_death } from "../player_death.mms"
import { explosion_sound } from "../explosion_sound.mms"

// A vehicle's vital part (an engine block, a mech's core) by damage
// received: smoking at 50%, burning at 30% (a glowing flame and light),
// wrecked at 0 (the death burst and explosion sound, then the owner's
// on_wrecked hook). Once
// burning it burns down on its own (Integrity.burns_below, BURN_RATE of
// its integrity a second: 10 s from 30% to wrecked) unless repaired, so a
// fire never runs forever. The
// smoke pool stays in the world so the trail streams behind a moving
// vehicle; it updates per frame only while smoking.
// options: prefix (names), position (vehicle space), max, reach,
//          smoke_size, flame_scale (size of the burning glow)
// Returns { part (attach to the vehicle frame), integrity, wrecked(),
//           repair(), set_on_wrecked(callback) }.
let BURN_AT = 0.3
let BURN_RATE = 0.03

fn flame(prefix, scale) {
    return T.position(0.0, 0.15, 0.0) {
        name = prefix + "_fire"
        Raycastable.disabled()
        T.scale(0.45 * scale, 0.30 * scale, 0.45 * scale) {
            R.sphere() {
                C.rgba(1.0, 0.45, 0.12, 1.0)
                Material(MaterialDefinition.toon())
                EM.on().intensity(2.4)
            }
        }
        PL.color(1.0, 0.55, 0.20).intensity(3.0).distance(6.0 * scale)
    }
}

export fn core_damage(options) {
    let prefix = options.prefix
    let p = options.position
    let smoke_size = 0.30
    if options["smoke_size"] != null { smoke_size = options.smoke_size }
    let flame_scale = 1.0
    if options["flame_scale"] != null { flame_scale = options.flame_scale }
    let state = { wrecked = false smoke = null tick = null fire = null on_wrecked = null }
    let integrity = Integrity.max(options.max).reach(options.reach)
        .threshold("smoking", 0.5).threshold("burning", BURN_AT).threshold("wrecked", 0.0)
        .burns_below(BURN_AT, BURN_RATE) {
        name = prefix + "_integrity"
    }
    let source = T.position(0.0, 0.35, 0.0) { name = prefix + "_smoke_source" }
    let part = T.position(p[0], p[1], p[2]) { name = prefix integrity source }

    fn stop_smoke() {
        if state.tick { state.tick.remove() }
        state.tick = null
        if state.smoke {
            state.smoke.stop()
            state.smoke.root.remove_subtree()
        }
        state.smoke = null
    }
    fn start_smoke() {
        if state.smoke { return }
        let effect = smoke({
            name = prefix + "_smoke" capacity = 24 size = smoke_size lifetime = 2.4 growth = 2.4
            interval = 0.10 velocity = [0.0, 0.9, 0.0] max_opacity = 0.7
        })
        // The pool stays in the world, so the trail streams behind the vehicle.
        effect.root
        source.attach(effect.source)
        effect.start()
        state.smoke = effect
        // The vehicle (and the source with it) can be removed while it
        // smokes, e.g. a wreck cleared away: then the pool goes too.
        state.tick = on(world, "FrameTick", fn(event) {
            if !source.is_alive() {
                stop_smoke()
                return
            }
            effect.update(event.dt_sec)
        })
    }
    fn start_fire() {
        if state.fire { return }
        let fire = flame(prefix, flame_scale)
        source.attach(fire)
        state.fire = fire
    }
    on(integrity, "DataEvent", fn(event) {
        if event == "smoking" { start_smoke() }
        if event == "burning" {
            start_smoke()
            start_fire()
        }
        if event == "wrecked" {
            state.wrecked = true
            let at = part.world_trs().translation
            if options["wreck_blast"] {
                let blast = options.wreck_blast
                Damage.at(at[0], at[1], at[2], 1.0, 0.0).blast(blast.radius, blast.speed, blast.spin)
            }
            player_death(at, 2.0)
            explosion_sound(at)
            if state.on_wrecked { state.on_wrecked() }
        }
    })
    fn repair() {
        integrity.repair()
        state.wrecked = false
        stop_smoke()
        if state.fire { state.fire.remove_subtree() }
        state.fire = null
    }
    return {
        part = part
        integrity = integrity
        repair = repair
        wrecked = fn() { return state.wrecked }
        set_on_wrecked = fn(callback) { state.on_wrecked = callback }
    }
}
