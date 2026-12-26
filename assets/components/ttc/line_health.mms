import { f32, str, vec3 } from "types"
import { shared_player_health } from "../network/shared_player_health.mms"
import { arena_shields } from "../network/arena_shields.mms"
import { player_ragdoll_hooks } from "../characters/downed.mms"
import { after_seconds } from "../characters/target_combat.mms"
import { on_sta_round_detonated } from "../projectiles/sta_rocket_ammo.mms"

// Health on Line 1, as Radio Morning's: 10 points and the built-in shield,
// shared with the other player. At 0 you fall where you stand and come back
// at `spawn` RESPAWN_SECONDS later. Rockets (fired, shot down or going off
// on a shelf) splash whoever is within 3 m.
//
// options: name, socket, rank, mounts, local (make_rooftop_player with
// show_health), spawn, on_splash(point) (optional: each blast, for others).
// Returns { root, health (shared_player_health), splash(point),
// splash_player(point) (without on_splash),
// add_shields(positions) (once, before anyone connects), bind_remote(remote),
// unbind_remote(), connect(group, address), disconnect() }.
type LineHealthOptions = { name: str, socket: any, rank: f32, mounts: any, local: any, spawn: vec3, on_splash?: any }

let RESPAWN_SECONDS = 15.0
let SPLASH_REACH = 3.0
let SPLASH_POINTS = 6.0
let SHIELDS_HIDE = 40.0

export fn line_health(options: LineHealthOptions) -> any {
    let name = options.name
    let local = options.local
    let health = shared_player_health(options.socket)
    let health_root = health.root
    let blank = { set_health = fn(value: f32) {} }
    health.bind(local.health, blank, null)
    // A downed desktop player can't walk (null in XR: the stick stops anyway).
    let down = player_ragdoll_hooks(local, fn() { return { desktop = query("#local_desktop_locomotion") } })
    let events = T { name = name + "_respawn_events" }
    let respawn = after_seconds(events, RESPAWN_SECONDS, "Respawn")
    events.attach(respawn)
    on(events, "DataEvent", fn(event) {
        if event != "Respawn" { return }
        down.up()
        if local.velocity { local.velocity.reset() }
        local.root.update_transform(options.spawn)
        health.reset()
    })
    health.bind_death(fn(local_player: bool) {
        if local_player { down.down() respawn.play() }
    })
    // Rocket hits replay on both machines: each checks its own player.
    fn splash_player(point: vec3) {
        let at = local.head.world_trs().translation
        let dx = at[0] - point[0]
        let dy = at[1] - point[1]
        let dz = at[2] - point[2]
        if dx * dx + dy * dy + dz * dz <= SPLASH_REACH * SPLASH_REACH { health.local_hit(SPLASH_POINTS) }
    }
    fn splash(point: vec3) {
        splash_player(point)
        if options["on_splash"] { options.on_splash(point) }
    }
    on_sta_round_detonated(fn(point: vec3, fast: any) { splash(point) })

    // The peer's worn shield hangs here; parked while there's no peer.
    let anchor = T { name = name + "_remote_shield_anchor" }
    let parking = T { name = name + "_remote_shield_parking" anchor }
    let root = T { name = name health_root events parking }
    let worn = { shields = null }
    fn add_shields(positions: any) {
        let shields = arena_shields(options.socket, options.rank, options.mounts, local,
            { root = anchor shield_mount = anchor }, positions, health.can_fire, { hide_beyond = SHIELDS_HIDE })
        worn.shields = shields
        root.attach(shields.root)
        health.bind_shields(shields)
    }
    fn bind_remote(remote: any) {
        health.bind(local.health, remote.health, remote.hit_zone)
        remote.shield_mount.attach(anchor)
        anchor.trs({ translation = [0.0, 0.0, 0.0] rotation_quat_xyzw = [0.0, 0.0, 0.0, 1.0] scale = [1.0, 1.0, 1.0] })
    }
    fn unbind_remote() {
        // Keep the anchor: worn shields hold it.
        parking.attach(anchor)
        health.bind(local.health, blank, null)
    }
    fn connect(group: any, address: any) {
        health.connect(group, address)
        if worn.shields { worn.shields.connect(group, address) }
    }
    fn disconnect() {
        health.disconnect()
        if worn.shields { worn.shields.disconnect() }
    }
    return { root = root health = health splash = splash splash_player = splash_player add_shields = add_shields
        bind_remote = bind_remote unbind_remote = unbind_remote connect = connect disconnect = disconnect }
}
