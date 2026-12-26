import { f32, str, vec3 } from "types"
import { subway_mitten_raiders } from "../towns/subway_mitten_raiders.mms"
import { shared_rockets } from "../network/shared_rockets.mms"
import { station_place } from "./station_place.mms"
import { line_mitten_journey } from "./line_mitten_journey.mms"
import { line_truck_patrol } from "./line_truck_patrol.mms"
import { mitten_spawner } from "./mitten_spawner.mms"

// Raider Mittens on Line 1: up to the control state's max_mittens, sent from
// a panel on Union's east wall (mitten_spawner.mms). The Subway Station's
// raiders (subway_mitten_raiders.mms: their bodies, guns, fighting, breaching
// the security room's door, working its desks, and the peer's copies) with
// Line 1's own errands (line_mitten_journey.mms) and truck patrol
// (line_truck_patrol.mms). They hold a grudge: whoever hurts one, a turret
// included, is who it fights next.
//
// options: name, line (ttc_line_1's result), control, player, host, socket,
// truck (college_truck's result), health (shared_player_health), security
// (line_security's result), on_rocket(point) (what their rockets do to
// players), remote_head() (the other
// player's head position, or null).
// Returns { group (subway_mitten_raiders' result), root, tick(dt),
// connect(group, address), disconnect() }.
type LineMittensOptions = {
    name: str
    line: any
    control: any
    player: any
    host: bool
    socket: any
    truck: any
    health: any
    security: any
    on_rocket: any
    remote_head: any
}

// On Union's east wall, along its platform.
let PANEL_Z = 6.0
// npc_mitten's run; leg rockets make it 1.6 times that.
let RUN_SPEED = 1.94
let RESPAWN_SECONDS = 40.0

export fn line_mittens(options: LineMittensOptions) -> any {
    let line = options.line
    let health = options.health
    let hallway = line.security
    fn players() -> any {
        let out = [{ point = options.player.head_target().world_trs().translation kind = "local" alive = health.alive }]
        let remote = options.remote_head()
        if remote { out.push({ point = remote kind = "remote" alive = health.remote_alive }) }
        return out
    }
    // The security layout's coordinates in the scene, for the march's room
    // and the breach at its door.
    let place = station_place(hallway.stop)
    let origin = hallway.origin
    let march_frame = {
        approach = []
        world_point = fn(p: vec3) -> vec3 { return place.point(origin[0] + p[2], origin[1] + p[1], origin[2] - p[0]) }
        local_point = fn(p: vec3) -> vec3 {
            let s = place.local(p)
            return [origin[2] - s[2], s[1] - origin[1], s[0] - origin[0]]
        }
    }
    let journey = line_mitten_journey({ line = line control = options.control truck = options.truck players = players })
    let road = line_truck_patrol({ line = line truck = options.truck players = players })
    let made = { group = null }
    // Their breaching rounds hurt players and the door, not each other.
    fn breached(point: vec3) {
        options.on_rocket(point)
        if made.group { made.group.breach_impact(point) }
    }
    let impacts = shared_rockets({ socket = options.socket name = options.name + ".breach" on_explosion = breached
        launcher_exhaust = true })
    let graph = line.graph
    fn visible_at(point: vec3) -> bool {
        let room = graph.locate(point)
        return !room || graph.loaded(room)
    }
    let group = subway_mitten_raiders({
        layout = hallway.layout march_frame = march_frame control = options.control player = options.player host = options.host
        socket = options.socket spawn_spots = journey.spawns() journey = journey retaliate = true travel_speed = RUN_SPEED
        // Its cars to ride; the journey says when to get on and off.
        train = { root = line.train.root cars = fn() -> any { return line.train.parts } stopped_at = fn() -> any { return null } }
        pickups = options.truck.fleet mitten_truck = 0 road = road
        breach_impacts = impacts
        console_approaches = fn() -> any { return options.security.room.console_approaches }
        visible_at = visible_at remote_head = options.remote_head respawn_seconds = RESPAWN_SECONDS
        hostiles = players on_player_hit = health.local_hit on_remote_hit = health.remote_hit
    })
    made.group = group
    let group_root = group.root
    let panel = mitten_spawner({ name = options.name + "_spawner" control = options.control })
    let union = line.stops[0]
    let panel_spot = T.position(union.east_wall - 0.02, 1.35, PANEL_Z).rotation(0.0, -Math.pi / 2.0, 0.0) { panel }
    union.room.attach(panel_spot)
    let root = T { name = options.name group_root }
    return { group = group root = root
        tick = fn(dt: f32) { if options.host { road.tick(dt) } }
        connect = fn(channels: any, address: any) {
            group.connect(channels, address)
            impacts.connect(channels, address)
        }
        disconnect = fn() {
            group.disconnect()
            impacts.disconnect()
        } }
}
