import { f32 } from "types"
import { rocket_explosion, scaled_rocket_explosion } from "../projectiles/rocket_explosion.mms"
import { health_bar } from "../health_bar.mms"

// World damage uses one point per square-on pistol hit. Shield protection
// is rated at ten points per pistol hit, so a 50-point shield absorbs five.
let SHIELD = 5.0
let AMMO_X = -0.36
let shield_definition = MaterialDefinition(MaterialBase()).fragment("assets/shaders/turret-shield.frag")
    .inputs({ rim_power: f32 })

// health_scale multiplies the hull's health (and with it the ammo box's).
export fn turret_damage(name, mount, material, gun, on_stun, on_destroy, health_scale) {
    let hull = 60.0 * health_scale
    if gun == "rocket" { hull = hull * 1.2 }
    let shield = 0.0
    if gun { shield = SHIELD }
    let shield_view = null
    let ammunition = null
    if gun {
        let shield_material = Material(shield_definition).inputs({ rim_power = 3.0 })
        shield_view = T.scale(0.37, 0.27, 0.42) {
            name = name + "_shield"
            Raycastable.disabled()
            R.sphere() { shield_material C.rgba(0.28, 0.78, 1.0, 1.0) Opacity.opacity(0.28) }
        }
        let ammo_health = hull * 1.5
        let ammo_integrity = Integrity.max(ammo_health).reach(0.10).threshold("Detonate", 0.0) { name = name + "_ammo_integrity" }
        ammunition = T.position(AMMO_X, -0.045, 0.02) {
            name = name + "_ammo_box"
            ammo_integrity
            T.scale(0.18, 0.16, 0.24) {
                R.cube() { material C.rgba(0.27, 0.31, 0.26, 1.0) }
                Zone.cube([0.5, 0.5, 0.5]) { Collidable.static() Raycastable.enabled() }
            }
        }
        mount.attach(ammunition)
        on(ammo_integrity, "DataEvent", fn(event) {
            if event == "Detonate" { on_destroy(true) }
        })
    }
    let total = hull + shield
    let health = Integrity.max(total).reach(0.13)
        .threshold("Stun", (hull - hull / 3.0) / total)
        .threshold("Destroyed", 0.0) { name = name + "_hull_integrity" }
    let bar = null
    let bar_view = null
    if gun {
        bar = health_bar(null)
        bar_view = T.position(0.0, -0.24, 0.0).scale(0.051, 0.051, 0.051) {
            name = name + "_health_bar"
            bar
        }
    }
    let core = T {
        name = name + "_hull_hitbox"
        health
        if gun { shield_view bar_view }
        Zone.cube([0.12, 0.09, 0.15]) { Collidable.static() Raycastable.enabled() }
    }
    mount.attach(core)
    let display = { remaining = 0.0 integrity = total time = 0.0 shield_time = 0.0 tick = null }
    if gun {
        bar_view.set_rendered(false)
        shield_view.set_rendered(false)
        display.tick = on(world, "FrameTick", fn(event) {
            display.time = display.time + event.dt_sec
            if display.shield_time > 0.0 && display.time >= display.shield_time {
                shield_view.set_rendered(false)
                display.shield_time = 0.0
            }
            if display.remaining > 0.0 && display.time >= display.remaining {
                bar_view.set_rendered(false)
                display.remaining = 0.0
            }
            if display.remaining == 0.0 && display.shield_time == 0.0 { display.tick.bypass(true) }
        })
        display.tick.bypass(true)
    }
    on(health, "DataEvent", fn(event) {
        if event == "IntegrityDamaged" && gun {
            let current = health.fraction() * total
            let rest = Math.min(hull, current)
            if display.integrity > hull + 0.0001 && current < display.integrity {
                shield_view.set_rendered(true)
                display.shield_time = display.time + 0.4
            }
            if rest < Math.min(hull, display.integrity) - 0.0001 {
                bar.set_health(rest / hull)
                bar_view.set_rendered(true)
                display.remaining = display.time + 5.0
            }
            display.integrity = current
            display.tick.bypass(false)
        }
        if event == "Stun" && health.fraction() > 0.0 { on_stun() }
        if event == "Destroyed" { on_destroy(false) }
    })
    fn dispose() {
        if display.tick { display.tick.remove() display.tick = null }
    }
    return {
        dispose = dispose
        hit_hull = fn(amount) {
            let p = core.world_trs().translation
            Damage.at(p[0], p[1], p[2], 0.04, amount)
        }
        repair = fn() {
            health.repair()
            if gun {
                display.integrity = total
                display.remaining = 0.0
                display.shield_time = 0.0
                display.tick.bypass(true)
                shield_view.set_rendered(false)
                bar_view.set_rendered(false)
            }
        }
        destroy = fn(ammo) {
            let point = core.world_trs().translation
            if ammo && ammunition { point = ammunition.world_trs().translation }
            dispose()
            core.remove_subtree()
            if ammunition { ammunition.remove_subtree() }
            if ammo {
                Damage.at(point[0], point[1], point[2], 4.5, 28.0).blast(16.0, 12.0, 9.0)
                scaled_rocket_explosion(point, null, 2.5)
            } else {
                rocket_explosion(point, null)
            }
        }
    }
}
