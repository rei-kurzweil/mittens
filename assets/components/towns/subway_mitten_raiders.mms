import { security_door_attack } from "../characters/mitten_behaviors/security_door.mms"
import { npc_mitten } from "../characters/npc_mitten/npc_mitten.mms"
import { mitten_antagonist } from "../characters/target_combat.mms"
import { subway_line_segments } from "./subway_loop_layout.mms"
import { mitten_route } from "../characters/mitten_equipment.mms"
import { subway_raider_transport } from "./subway_raider_transport.mms"
import { mitten_control_room } from "../characters/mitten_behaviors/control_room.mms"
import { shared_npc } from "../network/npc_replication.mms"
import { PLASMA_HEALTH, PLASMA_SHIELD, launch_plasma_bolt, show_plasma_impact } from "../projectiles/plasma_bolt.mms"

// NPC Mitten raiders for the Subway Station (docs/task/subway-npc-raiders.md):
// as many as the control state's count (the security room's paw buttons),
// up to four, each with its slot's weapon (default_weapon: plasma rifle,
// full-auto machine pistol, rocket launcher, in turn) and leg rockets.
//
// With a train they ride it: each starts standing in a car (riding it by
// being attached to the car), fighting whoever they see through the
// windows. When it arrives at the central station (TrainArrived_Central_
// Station) each steps off onto the platform as a walker and marches to the
// security room's door: platform, stairwell door, both flights, the upper
// hall, the corridor and down its stairs, a route of points (march_route).
// Fighting comes first: whenever a hostile is in sight (players, armed
// turrets; options.hostiles) it stops to fight, then marches on. At the
// end of the route it holds. Raiders can return by train after a death. Without a train
// they start on the platform of one of the line's
// end towns (east and west in turn) and respawn there.
//
// Targets: each raider aims at a marker of its own, moved four times a
// second to the nearest hostile within range. Its landing shots count
// against the local player (on_player_hit) while that's who it's aiming at,
// and against a turret (on_turret_hit) while aiming at that: shooting the
// security cameras out is what they're after.
//
// The third raider deploys by the Mittens' pickup and drives into the station.
// Respawning raiders come back by the Mittens' truck (options.mitten_truck,
// a slot of options.pickups), wherever it has got to: one drives it on along
// the road and into the east tunnel toward the lower platform whenever
// nobody is (bringing the nearest raider as its passenger), and once it's
// parked by the platform they come back on the platform beside it. While
// it's on its way, wrecked or being replaced, they ride the train
// (subway_raider_transport.mms).
//
// Run by the host (it spawns, moves and fights them). Each raider is a
// shared_npc link (npc_replication.mms): the host sends its pose and events
// (spawn, shots, falls, new lives) to the other player, who sees a puppet,
// is shot by the host's raiders (the host reports those hits through
// on_remote_hit, shared_player_health's remote_hit) and reports their own
// pistol and plasma hits on the puppets back. The host sends nothing to
// itself. connect(group, address) and disconnect() follow the peer.
//
// options: layout, control (subway_control_state), player (the local
// player), host, train (optional: subway_loop_train), hostiles (optional:
// fn() returning [{ point, kind, index }], kind "local" for the local
// player's head, else "remote" or "turret" (index: which camera); without
// it, the local player's head), on_player_hit(points) and player_alive()
// (optional: combat health), on_turret_hit(index, points) (optional),
// visible_at(point) (optional: whether a raider there is drawn, asked four
// times a second for each; a raider not drawn still moves and fights),
// pickups (sakura_pickup_fleet) and mitten_truck (its slot index),
// socket (for the links), on_remote_hit(points) (optional: a landing shot
// aimed at the other player), on_damage(cue) (optional: the puppets' hit
// cues),
// remote_head() (optional: the other player's head position or null, so a
// raider doesn't drive the truck off with them aboard),
// rocket_supply (optional: a mitten_stock_rocket_supply or
// mitten_rocket_supply): raiders then start without leg rockets and fetch
// a pair first (and again whenever they're missing one and not fighting);
// the driver sets off in the truck only once it has them,
// halt (optional, with train: { approach, waits, inside(point) }): walkers
// outside the station (inside false) walk approach to their spot in waits
// (by slot) and board the train when it stands at its west end stop; they
// step off at the station as train riders do.
// ragdoll_deaths (optional): raiders killed off the train and the truck fall
// as ragdolls (downed.mms ragdoll_down) on the host; the other player still
// sees the puppet lie down.
// journey (optional, in place of halt and the march; ttc/line_mitten_journey.mms):
// where each raider goes on another map. { begin(slots, transport,
// consoles), order(slot, i, feet, now) (a patrol order, { walk } or { yaw },
// or null), boards(slot, i, feet) (the train standing there), alights(slot,
// i, at) (where to step off, or null), watch_stuck(feet), tick(dt) },
// retaliate (true: a raider that's hurt goes for whoever did it first: the
// attacker given with the hit, else the nearest player), travel_speed (m/s).
// pistol_hit(hit, attacker), plasma_hit(hit, attacker): attacker (optional)
// is { kind, index, at(), alive() }, such as the turret that fired.
// Returns { breach_impact(point), root, positions() ([[x, y, z]] of those out, puppets on the
// other player's side), connect, disconnect, ... }.
let MAX = 4
let DRIVER_SLOT = 2

// A plasma bolt's hit on a puppet reaches this far (sakura_mitten_squad's).
let PLASMA_RADIUS = 0.8

// The replicated weapon models are a plasma rifle, then two automatic
// pistols. A scene can give the third host raider a launcher and cart via
// rocket_gunner. Its impacts replicate through a separate channel.
let WEAPON_CYCLE = ["plasma", "auto_pistol", "auto_pistol"]
fn default_weapon(i: f32) -> str {
    return WEAPON_CYCLE[i % len(WEAPON_CYCLE)]
}

// Raiders' marching speed (m/s); npc_mitten runs routes at 1.94.
let RAIDER_SPEED = 1.2
// Below this a raider has fallen out of the world (fall_respawn's catch
// volume starts at -25): it starts a new life, as after a death.
let LOST_Y = -20.0
// A raider this close to its spot at the halt (flat, m) boards.
let BOARD_REACH = 4.0
// Outside the station a walker that hasn't got STUCK_RADIUS m from where it
// was in STUCK_SECONDS (not fighting, riding or waiting at the halt) is
// stuck (beside the raised road, off the map): it starts a new life.
let STUCK_RADIUS = 1.0
let STUCK_SECONDS = 20.0
// A raider goes for whoever hurt it for this long after the last hit, up to
// this far; others this close to it join in.
let GRUDGE_SECONDS = 10.0
let GRUDGE_RANGE = 60.0
let GRUDGE_SHARED = 12.0
let STRAY = { kind = "stray" }
// Guns taken off downed raiders kept at once; past this the oldest one
// nobody holds is removed.
let MAX_LOOSE_WEAPONS = 6

type SubwayMittenRaidersOptions = {
    layout: any
    control: any
    player: any
    host: bool
    train?: any
    halt?: { approach: any, waits: any, inside: any }
    hostiles?: any
    player_alive?: any
    on_player_hit?: any
    on_remote_hit?: any
    on_turret_hit?: any
    on_local_landed_shot?: any
    on_damage?: any
    visible_at?: any
    pickups?: any
    mitten_truck?: f32
    road?: any
    remote_head?: any
    socket?: any
    rocket_supply?: any   // default: starter leg rockets
    resupply_before_combat?: bool
    rocket_gunner?: any
    ragdoll_deaths?: bool   // default false
    respawn_seconds?: f32
    spawn_spots?: any   // default the end towns' platforms
    weapons?: any   // default default_weapon
    march_frame?: any
    breach_impacts?: any
    console_approaches?: any
    journey?: any
    retaliate?: bool   // default false
    travel_speed?: f32   // default RAIDER_SPEED
}

export fn subway_mitten_raiders(options: SubwayMittenRaidersOptions) -> any {
    let layout = options.layout
    let control = options.control
    let driver_slot = DRIVER_SLOT
    if options["rocket_gunner"] { driver_slot = 0 }
    let segments = subway_line_segments(layout)
    let platform_top = layout.rail_y + layout.car_floor
    // On each end platform, north of the track (as the platforms stand).
    let east = segments[8].to
    let west = segments[0].from
    let spots = [
        [east[0] - 12.0, platform_top, east[1] - 3.6],
        [west[0] + 12.0, platform_top, west[1] - 3.6],
        [east[0] - 22.0, platform_top, east[1] - 3.6],
        [west[0] + 22.0, platform_top, west[1] - 3.6],
    ]
    if options["spawn_spots"] { spots = options.spawn_spots }
    let train = options["train"]
    let platform = layout.platform
    let march = march_route(layout, options["march_frame"])
    let breach = null
    if options.host && options["breach_impacts"] {
        breach = security_door_attack(control, layout.security.room, options["march_frame"], options.breach_impacts)
    }
    let consoles = null
    if options["console_approaches"] { consoles = mitten_control_room(control, options.console_approaches, march.in_room) }
    let root = T { name = "subway_mitten_raiders" }
    let slots = []
    // Guns players took off downed raiders: parked under the raiders' root
    // (they outlive the raider), their triggers reaching them through
    // forward_input and their hits landing on raiders.
    let loose_weapons = []
    fn keep_weapon(weapon: any) {
        let pose = weapon.world_trs()
        root.attach(weapon)
        weapon.world_trs(pose)
        loose_weapons.push(weapon)
        if len(loose_weapons) <= MAX_LOOSE_WEAPONS { return }
        let kept = []
        let dropped = false
        for loose in loose_weapons {
            if !dropped && !loose.player_holds() {
                loose.remove_subtree()
                dropped = true
            } else {
                kept.push(loose)
            }
        }
        loose_weapons = kept
    }
    fn forward_input(kind: str, event: any) {
        for loose in loose_weapons { loose.grip.ship_input(kind, event) }
    }
    for i in range(MAX) {
        let weapon = default_weapon(i)
        if options["weapons"] { weapon = options.weapons[i] }
        // A marker the raider aims at, moved to its target (or out of sight).
        let marker = T.position(0.0, -100.0, 0.0) { name = "subway_mitten_" + i + "_target" }
        root.attach(marker)
        let ride = { truck = null chassis = null priority = true manual_drive = true
            board_enabled = false ground_y = layout.terrace.y }
        let slot = { weapon = weapon boarding = false current = null spawns = 0 aboard = false replace = false marker = marker kind = null
            target = null walk_from = null truck_deployment = false drawn = true ride = ride link = null linked = false puppet = null
            attacker = null grudge_until = 0.0 condition = 0.0 }
        // linked (host): whether the link has this raider spawned. A raider
        // replaced in place (off the train, a respawn) is a new life on the
        // same puppet, not a remove and spawn, so the puppet isn't rebuilt.
        slot.link = shared_npc({
            socket = options["socket"] name = "subway.raider." + i host = options.host pump = false
            prefix = "subway_mitten_" + i avatar = "mitten" position = spots[i]
            starter_leg_rockets = true
            on_damage = options["on_damage"]
            current = fn() { return slot.current }
            // The count comes from the control state, not link requests.
            spawn = fn() {} remove = fn() {}
            on_puppet_spawned = fn(puppet_root) {
                slot.puppet = puppet_root
                slot.drawn = true
            }
            on_present = fn(present) { if !present { slot.puppet = null } }
            // A plasma rifle's bolts, shown only: the host decides hits.
            // Pistols use the link's own beams (no shot_effect).
            shot_effect = plasma_shots(slot, weapon, root, i)
        })
        root.attach(slot.link.root)
        slots.push(slot)
    }
    // options.halt: an outdoor stop where walkers wait for the train, board
    // it when it stands there and ride it in (Radio Morning).
    let halt = options["halt"]
    fn flat_distance(a: vec3, b: vec3) -> f32 {
        let dx = a[0] - b[0]
        let dz = a[2] - b[2]
        return Math.sqrt(dx * dx + dz * dz)
    }
    // On the halt's platform: near any raider's spot there, at its height.
    fn on_halt_platform(here: vec3) -> bool {
        for wait in halt.waits {
            if flat_distance(here, wait) < BOARD_REACH && Math.abs(here[1] - wait[1]) < 0.8 { return true }
        }
        return false
    }
    // Outside the station: on along halt.approach from the point nearest
    // ahead of here (as march_route plans), to this raider's spot on the
    // platform. Null once there: it waits.
    fn halt_route(here: vec3, i: f32) -> any {
        let wait = halt.waits[i]
        if flat_distance(here, wait) < 0.5 && Math.abs(here[1] - wait[1]) < 0.5 {
            // Diagnostic (raiders not boarding): once per arrival at its spot.
            if !slots[i].at_halt {
                slots[i].at_halt = true
                print("[raiders] raider " + i + " waits at the halt, at " + Math.round(here[0] * 10.0) / 10.0 + ", "
                    + Math.round(here[1] * 10.0) / 10.0 + ", " + Math.round(here[2] * 10.0) / 10.0)
            }
            return null
        }
        slots[i].at_halt = false
        let points = halt.approach
        let start = 0
        let best = -1.0
        for k in range(len(points)) {
            let score = flat_distance(here, points[k]) + Math.abs(here[1] - points[k][1]) * 4.0
            if best < 0.0 || score < best {
                best = score
                start = k
            }
        }
        if start + 1 < len(points) && flat_distance(here, points[start + 1]) < flat_distance(points[start], points[start + 1]) {
            start = start + 1
        }
        let route = []
        for k in range(len(points) - start) { route.push(points[start + k]) }
        route.push(wait)
        return mitten_route(here, route)
    }
    let transport = subway_raider_transport(layout, options["pickups"], options["mitten_truck"], root, slots,
        options["remote_head"], options["road"])
    // On the train: two to a car, either side of the aisle, a few metres apart.
    fn train_spot(i: f32) -> any {
        let cars = train.cars()
        let car = cars[i % len(cars)]
        let side = 0.55
        if Math.floor(i / len(cars)) % 2 == 1 { side = -0.55 }
        let along = -3.0 + Math.floor(i / len(cars)) * 6.0
        return { car = car position = [side, car.floor_top, along] }
    }
    let clock = { now = 0.0 turn = 0 }
    // Health and worn shield together, as hit points.
    fn condition(slot: any) -> f32 {
        if !slot.current { return 0.0 }
        return slot.current.health_fraction() * 10.0 + slot.current.shield_integrity() / 10.0
    }
    fn spawn(i: f32) {
        let slot = slots[i]
        if slot.current { return }
        slot.spawns = slot.spawns + 1
        let name = "subway_mitten_" + i
        let position = spots[i]
        let ride = null
        // A walker steps off where the rider stood; otherwise ride the train
        // (with spawn spots, only when boarding it at the halt).
        let walking = slot.walk_from != null
        let boarding = slot.boarding
        slot.boarding = false
        if walking { position = slot.walk_from }
        else if train && (boarding || !options["spawn_spots"]) {
            ride = train_spot(i)
            position = ride.position
        }
        let settings = {
            prefix = name avatar = "mitten" use_xr = true use_desktop = false
            position = position yaw = Math.pi strafe = 0.0
            respawn_seconds = options["respawn_seconds"] vehicle = slot.ride
            on_respawn = fn() {
                if train || options["pickups"] { slot.replace = true } else { slot.link.respawned() }
            }
            on_shot = fn(pose, mode) { slot.link.shot(pose, mode) }
            on_lie_down = fn(kind) { slot.link.down(kind) }
            // Off the train and the truck, a death can be a ragdoll: their
            // floors move, a ragdoll's doesn't.
            ragdoll = fn() { return options["ragdoll_deaths"] == true && !slot.aboard && !slot["truck_deployment"] }
            combat = mitten_antagonist player = slot.marker
            starter_leg_rockets = options["rocket_supply"] == null
            rocket_supply = options["rocket_supply"]
            resupply_before_combat = options["resupply_before_combat"]
            weapon = slot.weapon weapon_name = name + "_" + slot.weapon + "_" + slot.spawns
            on_weapon_taken = keep_weapon
            on_taken_weapon_hit = fn(hit, kind) {
                if kind == "plasma" { plasma_hit(hit) } else { pistol_hit(hit) }
            }
            // A raider's miss can hit another raider (who doesn't hold it
            // against anyone).
            on_stray_hit = fn(hit, kind) {
                if kind == "plasma" { plasma_hit(hit, STRAY) } else { pistol_hit(hit, STRAY) }
            }
            // A landing shot hurts whoever it was aimed at: either player or
            // a turret.
            on_player_hit = fn(points) {
                if slot.kind == "local" && options["on_player_hit"] { options.on_player_hit(points) }
                if slot.kind == "remote" && options["on_remote_hit"] { options.on_remote_hit(points) }
                if slot.kind == "turret" && options["on_turret_hit"] { options.on_turret_hit(slot.target.index, points) }
            }
            on_landed_shot = fn(pose) {
                if slot.kind == "local" && slot.weapon != "plasma" && options["on_local_landed_shot"] {
                    options.on_local_landed_shot(pose)
                }
            }
            player_alive = fn() {
                if slot.kind == null { return false }
                return !slot.target["alive"] || slot.target.alive()
            }
        }
        if walking || (options["spawn_spots"] && !ride) {
            settings.physics = true
        }
        if options["rocket_gunner"] && i == 2 && !ride {
            settings.rocket_gunner = options.rocket_gunner
        }
        // The truck's gunner lands its turret's shots through these.
        slot.player_hit = settings.on_player_hit
        slot.target_alive = settings.player_alive
        // Train riders patrol after leaving the train, including when recruited
        // into the pickup. Riders built without gravity follow the route height.
        fn plan_route(plan: any, here: vec3, goal: vec3) -> any {
            if slot.aboard || slot.truck_deployment { return null }
            let destination = null
            if consoles { destination = consoles.destination(slot) }
            let route = null
            let outside = halt && !halt.inside(here)
            if destination { route = mitten_route(here, [destination]) }
            // A journey moves them by orders (retarget).
            else if options["journey"] { return null }
            else if outside { route = halt_route(here, i) }
            else { route = plan(here, goal) }
            if route && !walking { route.follow_height = true }
            return route
        }
        settings.patrol = {
            order = null
            plan = fn(here, goal) { return plan_route(march.plan, here, goal) }
            hunt = fn(here, goal) { return plan_route(march.hunt, here, goal) }
            points = [march.door]
        }
        slot.patrol = settings.patrol
        settings.travel_speed = RAIDER_SPEED
        if options["travel_speed"] != null { settings.travel_speed = options.travel_speed }
        let target = npc_mitten(settings)
        if ride {
            ride.car.root.attach(target.root)
            slot.aboard = true
        } else {
            root.attach(target.root)
            slot.aboard = false
        }
        slot.current = target
        slot.attacker = null
        slot.condition = condition(slot)
        slot.drawn = true
        if slot.linked { slot.link.respawned() } else {
            let pose = target.root.world_trs()
            slot.link.spawned_at(pose.translation, pose.rotation_quat_xyzw)
            slot.linked = true
        }
        // Drawn from the start only where it can be seen.
        if options["visible_at"] {
            let drawn = options.visible_at(target.center())
            if !drawn {
                slot.drawn = false
                target.root.set_rendered(false)
                target.set_presented(false)
            }
        }
    }
    fn remove(i: f32) {
        let slot = slots[i]
        if !slot.current { return }
        transport.removing(slot)
        slot.current.remove()
        slot.current = null
        slot.truck_deployment = false
        slot.kind = null
        slot.target = null
    }
    // The raiders' frame listener (below), off while none are out.
    let ticking = { handle = null }
    // Match the count: the first `count` slots out, the rest removed.
    fn reconcile() {
        if !options.host { return }
        for i in range(MAX) {
            if i < control.state.mittens {
                let slot = slots[i]
                if i == driver_slot && !slot.current {
                    slot.walk_from = transport.stage_driver()
                    slot.truck_deployment = slot.walk_from != null
                    // With a rocket supply the driver fetches leg rockets
                    // first; the frame tick dispatches it after.
                    if slot.truck_deployment && !options["rocket_supply"] { transport.dispatch_driver(slot) }
                }
                spawn(i)
            } else {
                remove(i)
                slots[i].walk_from = null
                if slots[i].linked {
                    slots[i].link.removed()
                    slots[i].linked = false
                }
            }
        }
        if ticking.handle { ticking.handle.bypass(control.state.mittens == 0) }
    }
    control.listen(fn(kind, index) { if kind == "mittens" { reconcile() } })
    // At the central station the riders become walkers on the platform,
    // beside where they stood in the car, and set off for the door.
    fn disembark(i: f32) {
        let at = slots[i].current.root.world_trs().translation
        remove(i)
        let frame = options["march_frame"]
        if frame {
            let local = frame.local_point(at)
            slots[i].walk_from = frame.world_point([local[0], platform.top, platform.edge_z - 1.2])
        } else {
            slots[i].walk_from = [at[0], platform.top, platform.edge_z - 1.2]
        }
        spawn(i)
    }
    // At the halt: aboard the train standing there (its west end stop).
    fn board(i: f32) {
        remove(i)
        slots[i].walk_from = null
        slots[i].boarding = true
        spawn(i)
    }

    // Off a train standing at a station, onto its platform.
    fn step_off(i: f32, at: vec3) {
        remove(i)
        slots[i].walk_from = at
        spawn(i)
    }

    // ---- Who hurt it (options.retaliate). ----
    fn nearest_player(here: vec3) -> any {
        let found = null
        let best = GRUDGE_RANGE
        for hostile in hostiles() {
            if hostile.kind == "turret" || (hostile["alive"] && !hostile.alive()) { continue }
            let d = [hostile.point[0] - here[0], hostile.point[1] - here[1], hostile.point[2] - here[2]]
            let distance = Math.sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2])
            if distance < best {
                best = distance
                found = hostile
            }
        }
        if !found { return null }
        // Followed as it moves: looked up again by kind.
        let kind = found.kind
        fn now() -> any {
            for hostile in hostiles() { if hostile.kind == kind { return hostile } }
            return null
        }
        return { kind = kind
            at = fn() { let one = now() if one { return one.point } return null }
            alive = fn() { let one = now() return one != null && (!one["alive"] || one.alive()) } }
    }
    // A slot lost health or shield since it was last looked at: whoever did
    // it (attacker, else the nearest player) is who it and those by it fight.
    fn check_hurt(slot: any, attacker: any) {
        if !options["retaliate"] || !slot.current { return }
        let left = condition(slot)
        let hurt = left < slot.condition - 0.001
        slot.condition = left
        if !hurt || !slot.current.alive() || (attacker && attacker.kind == "stray") { return }
        let here = slot.current.center()
        let who = attacker
        if !who { who = nearest_player(here) }
        if !who { return }
        for one in slots {
            if !one.current || !one.current.alive() { continue }
            let c = one.current.center()
            if one != slot && (one.attacker || flat_distance(c, here) > GRUDGE_SHARED || Math.abs(c[1] - here[1]) > 3.0) { continue }
            one.attacker = who
            one.grudge_until = clock.now + GRUDGE_SECONDS
            one.decided = -1.0
        }
    }
    // Its attacker as a hostile entry, while it still has a grudge.
    fn grudge(slot: any, here: vec3) -> any {
        let who = slot.attacker
        if !who { return null }
        let point = null
        if clock.now < slot.grudge_until && (!who["alive"] || who.alive()) { point = who.at() }
        if point {
            let d = [point[0] - here[0], point[1] - here[1], point[2] - here[2]]
            if d[0] * d[0] + d[1] * d[1] + d[2] * d[2] <= GRUDGE_RANGE * GRUDGE_RANGE {
                return { point = point kind = who.kind index = who["index"] alive = who["alive"] }
            }
        }
        slot.attacker = null
        return null
    }

    // Who to fight: whoever hurt it, else the nearest hostile within range, four times a second.
    let RANGE = 40.0
    fn hostiles() -> any {
        if options["hostiles"] { return options.hostiles() }
        let alive = options["player_alive"]
        if alive && !alive() { return [] }
        return [{ point = options.player.head.world_trs().translation kind = "local" alive = alive }]
    }
    fn retarget(slot: any, i: f32, list: any, now: f32) {
        if !slot.current || !slot.current.alive() { return }
        let here = slot.current.center()
        let best = grudge(slot, here)
        let provoked = best != null
        let best_distance = RANGE
        let operating = !provoked && consoles && consoles.destination(slot)
        slot.patrol.order = null
        if breach && !provoked {
            if !slot.aboard && !slot.current.seated() && !slot.truck_deployment {
                slot.patrol.order = breach.order(slot.current.npc.root.world_trs().translation, now)
                if slot.patrol.order { operating = true }
            }
        }
        for hostile in list {
            if operating || provoked { break }
            let d = [hostile.point[0] - here[0], hostile.point[1] - here[1], hostile.point[2] - here[2]]
            let distance = Math.sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2])
            if distance < best_distance {
                best = hostile
                best_distance = distance
            }
        }
        if best {
            slot.marker.update_transform(best.point, [0.0, 0.0, 0.0], [1.0, 1.0, 1.0])
            slot.kind = best.kind
            slot.target = best
        } else if slot.kind != null {
            // Nobody in range: the marker goes far underground, out of sight.
            slot.marker.update_transform([here[0], -100.0, here[2]], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0])
            slot.kind = null
            slot.target = null
        }
        // On its way, unless it's fighting someone in sight.
        let journey = options["journey"]
        if !journey || operating || slot.aboard || slot.truck_deployment || slot.current.seated() { return }
        if best && slot.current.can_attack() { return }
        // Orders come before looking for ammo, so it carries spares.
        slot.current.reload_spare()
        slot.patrol.order = journey.order(slot, i, slot.current.npc.root.world_trs().translation, now)
    }
    // Drawn only where options.visible_at says (switched only when that
    // changes).
    fn update_drawn(slot: any) {
        if !options["visible_at"] || !slot.current { return }
        let drawn = options.visible_at(slot.current.center())
        if drawn != slot.drawn {
            slot.drawn = drawn
            slot.current.root.set_rendered(drawn)
            slot.current.set_presented(drawn)
        }
    }
    // One listener for every raider: respawn swaps each frame; then one
    // raider per frame in turn gets its targets, drawing and (the driver)
    // dispatch, each at most four times a second. The work is spread over
    // frames rather than all four landing on one. Off (bypassed) while
    // none are out.
    for slot in slots { slot.decided = -1.0 }
    // See STUCK_SECONDS. Kept to walkers outside the station: inside, a
    // raider holds at the end of its march.
    fn stuck_outside(slot: any) -> bool {
        let here = slot.current.root.world_trs().translation
        let journey = options["journey"]
        let unwatched = !halt || slot["at_halt"] == true || on_halt_platform(here) || halt.inside(here)
        if journey { unwatched = !journey.watch_stuck(here) }
        let busy = !slot.current.alive() || slot.aboard || slot.truck_deployment || slot.kind != null
            || unwatched || (slot.ride && slot.ride["chassis"])
            || (consoles && consoles.destination(slot))
        if busy {
            slot.still_at = null
            return false
        }
        if !slot["still_at"] || flat_distance(here, slot.still_at) > STUCK_RADIUS {
            slot.still_at = here
            slot.still_since = clock.now
            return false
        }
        if clock.now - slot.still_since < STUCK_SECONDS { return false }
        slot.still_at = null
        return true
    }
    // One raider's turn (at most four times a second each): the driver's
    // dispatch, boarding at the halt, targets and drawing.
    fn decide(dt: f32) {
        clock.now = clock.now + dt
        let turn = clock.turn
        clock.turn = (clock.turn + 1) % MAX
        let due = slots[turn]
        if !due.current || due.replace || clock.now - due.decided < 0.25 { return }
        due.decided = clock.now
        if halt && !due.aboard && due.current.alive() && train.stopped_at() == "West"
            && on_halt_platform(due.current.root.world_trs().translation) {
            print("[raiders] raider " + turn + " boards the train at the halt")
            board(turn)
            return
        }
        let journey = options["journey"]
        if journey && due.current.alive() {
            if due.aboard {
                let off = journey.alights(due, turn, due.current.root.world_trs().translation)
                if off {
                    step_off(turn, off)
                    return
                }
            } else if !due.truck_deployment && journey.boards(due, turn, due.current.npc.root.world_trs().translation) {
                board(turn)
                return
            }
        }
        if stuck_outside(due) {
            print("[raiders] raider " + turn + " stuck outside the station for " + STUCK_SECONDS + " s: respawning")
            due.replace = true
            return
        }
        if !journey && turn == driver_slot && due.truck_deployment && due.current.alive() && !due.current.wants_leg_rockets() {
            transport.dispatch_driver(due)
        }
        Profile.begin("raiders.retarget")
        check_hurt(due, null)
        retarget(due, turn, hostiles(), clock.now)
        Profile.end("raiders.retarget")
        Profile.begin("raiders.visibility")
        update_drawn(due)
        Profile.end("raiders.visibility")
    }
    ticking.handle = on(world, "FrameTick", fn(event) {
        if !options.host { return }
        // Gone with a truck it rode (removed under it) or fallen off the map:
        // nothing else would ever respawn it. Checked every frame: a falling
        // raider crosses LOST_Y and reaches fall_respawn's catch volume
        // (which would put it by the spawn with its plan stale) within a
        // quarter second, quicker than its turn in decide comes round.
        for i in range(MAX) {
            let slot = slots[i]
            if !slot.current || slot.replace { continue }
            if !slot.current.root.is_alive() || slot.current.root.world_trs().translation[1] < LOST_Y {
                print("[raiders] raider " + i + " lost (removed or fallen off the map): respawning")
                slot.replace = true
            }
        }
        for i in range(MAX) {
            if slots[i].replace {
                let slot = slots[i]
                slot.replace = false
                remove(i)
                slot.walk_from = null
                if i < control.state.mittens {
                    slot.walk_from = transport.respawn_at(slot)
                    spawn(i)
                    transport.recruit(slot)
                }
            }
        }
        Profile.begin("raiders.decide")
        decide(event.dt_sec)
        Profile.end("raiders.decide")
        // Last, so an error in a trip (a truck part gone, say) can't stop
        // the raiders boarding the train or fighting.
        Profile.begin("raiders.transport")
        transport.tick(event.dt_sec)
        if options["journey"] { options.journey.tick(event.dt_sec) }
        if consoles { consoles.tick(slots, event.dt_sec) }
        Profile.end("raiders.transport")
    })
    ticking.handle.bypass(true)
    if options["journey"] { options.journey.begin(slots, transport, consoles) }
    if train {
        on(train.root, "DataEvent", fn(event) {
            if !options.host { return }
            if event == "TrainArrived_Central_Station" {
                for i in range(MAX) {
                    if slots[i].current && slots[i].current.alive() && slots[i].aboard { disembark(i) }
                }
            }
            // At the halt every raider on the platform boards at once; the
            // rest say where they are (the truck's riders should be here).
            if halt && event == "TrainArrived_West_Station" {
                let stopped = train.stopped_at()
                if stopped == null { stopped = "null" }
                print("[raiders] train arrived at the halt (stopped_at " + stopped + ")")
                for i in range(MAX) {
                    let slot = slots[i]
                    if !slot.current || !slot.current.alive() || slot.aboard { continue }
                    let here = slot.current.root.world_trs().translation
                    if on_halt_platform(here) {
                        print("[raiders] raider " + i + " boards the train at the halt")
                        board(i)
                    } else {
                        let wait = halt.waits[i]
                        let state = "walking"
                        if slot.truck_deployment { state = "the truck's driver" }
                        else if slot.ride.chassis { state = "riding or boarding the truck" }
                        print("[raiders] train at the halt; raider " + i + " (" + state + ") is " + Math.round(flat_distance(here, wait))
                            + " m from its spot, " + Math.round((here[1] - wait[1]) * 10.0) / 10.0 + " m above it, at "
                            + Math.round(here[0]) + ", " + Math.round(here[1]) + ", " + Math.round(here[2]))
                    }
                }
            }
        })
    }
    reconcile()

    // The links' shared 20 Hz beat while connected (slow: once a second);
    // on the other player's side it also draws each puppet only where
    // visible_at says, four times a second.
    let links = { connected = false elapsed = 0.0 slow = 0.0 view = 0.0 handle = null }
    fn update_puppets_drawn() {
        if !options["visible_at"] { return }
        for slot in slots {
            let puppet = slot.puppet
            if puppet && puppet.is_alive() {
                let p = puppet.world_trs().translation
                let drawn = options.visible_at([p[0], p[1] + 0.96, p[2]])
                if drawn != slot.drawn {
                    slot.drawn = drawn
                    puppet.set_rendered(drawn)
                }
            }
        }
    }
    links.handle = on(world, "FrameTick", fn(event) {
        links.elapsed = links.elapsed + event.dt_sec
        if links.elapsed < 0.05 { return }
        let dt = links.elapsed
        links.elapsed = 0.0
        links.slow = links.slow + dt
        let slow = links.slow >= 1.0
        if slow { links.slow = 0.0 }
        Profile.begin("raiders.links")
        for slot in slots { slot.link.pulse(dt, slow) }
        if !options.host {
            links.view = links.view + dt
            if links.view >= 0.25 {
                links.view = 0.0
                update_puppets_drawn()
            }
        }
        Profile.end("raiders.links")
    })
    links.handle.bypass(true)
    fn disconnect() {
        links.connected = false
        links.handle.bypass(true)
        for slot in slots {
            slot.link.disconnect()
            slot.puppet = null
        }
    }
    fn connect(group: any, address: str) {
        disconnect()
        if !options["socket"] { return }
        for slot in slots { slot.link.connect(group, address) }
        links.connected = true
        links.elapsed = 0.0
        links.slow = 0.0
        links.handle.bypass(false)
    }

    // Where the raiders out now are (their centres), for maps; on the other
    // player's side, the puppets'.
    fn positions() -> any {
        let out = []
        for slot in slots {
            if slot.current { out.push(slot.current.center()) }
            else if slot.puppet && slot.puppet.is_alive() {
                let p = slot.puppet.world_trs().translation
                out.push([p[0], p[1] + 0.96, p[2]])
            }
        }
        return out
    }
    fn targets() -> any {
        let out = []
        for slot in slots {
            let target = slot.current
            if target && target.alive() {
                out.push({ point = target.center() kind = "npc"
                    alive = fn() { return slot.current == target && target.alive() } })
            }
        }
        return out
    }
    // Hits from anyone's guns and rockets (players', turrets', drones'):
    // each raider out checks whether it's the one hit. On the other
    // player's side the puppets report pistol and plasma hits to the host
    // (rockets replay on both sides, so the host applies their splash).
    fn pistol_hit(hit: any, attacker: any) {
        for slot in slots {
            if slot.current {
                slot.current.pistol_hit(hit)
                check_hurt(slot, attacker)
            }
            if !options.host { slot.link.pistol_hit(hit) }
        }
    }
    fn plasma_hit(hit: any, attacker: any) {
        for slot in slots {
            if slot.current {
                slot.current.plasma_hit(hit)
                check_hurt(slot, attacker)
            }
            if !options.host && hit["hit_point"] {
                slot.link.area_hit(hit.hit_point, PLASMA_RADIUS, PLASMA_HEALTH, PLASMA_SHIELD)
            }
        }
    }
    fn rocket_splash(point: vec3) {
        if breach { breach.impact(point) }
        for slot in slots { if slot.current { slot.current.rocket_splash(point) } }
    }
    // A breaching round of their own: it only wears the door down.
    fn breach_impact(point: vec3) { if breach { breach.impact(point) } }
    return { breach_impact = breach_impact root = root positions = positions targets = targets connect = connect disconnect = disconnect
        pistol_hit = pistol_hit plasma_hit = plasma_hit rocket_splash = rocket_splash forward_input = forward_input
        train_target = fn(index: f32) -> any { return slots[index].current } }
}

// A plasma raider's shot replay on the other player's side, or null.
fn plasma_shots(slot: any, weapon: str, root: any, index: f32) -> any {
    if weapon != "plasma" { return null }
    // The rifle's shot sound (plasma_rifle.mms), from where each shot leaves.
    let voice = AudioClip.wav("assets/audio/tool/laser_machine_pistol_A.0.wav") {
        name = "subway_mitten_" + index + "_plasma_sound" AudioGain(0.3)
    }
    let speaker = T { name = "subway_mitten_" + index + "_plasma_speaker" AudioOutput { voice } }
    root.attach(speaker)
    return fn(position, rotation, mode) {
        if !slot.drawn { return }
        speaker.world_trs({ translation = position rotation_quat_xyzw = rotation scale = [1.0, 1.0, 1.0] })
        voice.play()
        launch_plasma_bolt({ pose = { translation = position rotation_quat_xyzw = rotation }
            impact = fn(point, damage, splash) { show_plasma_impact(point, splash) } })
    }
}

// The way from the central platform to the security room's door, as points
// on the floors (x, y, z): out of the platform's middle (clear of the
// pillars), through the stairwell door, up the first flight east, across the
// landing, up the second flight west onto the upper platform, round the
// stairwell's hole to the corridor, along it and down its stairs to the door.
// plan(here, goal) is the route from the point nearest ahead of here to the
// end inside the security room, through its doorway.
fn march_route(layout: any, frame: any) -> any {
    let platform = layout.platform
    let well = layout.stairwell
    let upper = layout.upper
    let wing = layout.security
    let near_lane = (well.near_z[0] + well.near_z[1]) / 2.0
    let far_lane = (well.far_z[0] + well.far_z[1]) / 2.0
    let landing_y = (platform.top + upper.platform_top) / 2.0
    let corridor_z = (wing.min_z + wing.max_z) / 2.0
    let door_x = wing.room.x + wing.room.depth / 2.0
    let points = [
        [(well.min_x + well.foot_x) / 2.0, platform.top, platform.edge_z - 3.0],
        [(well.min_x + well.foot_x) / 2.0, platform.top, layout.hall.min_z + 1.0],
        [(well.min_x + well.foot_x) / 2.0, platform.top, near_lane],
        [well.foot_x - 0.3, platform.top, near_lane],
        [well.landing_x + 0.6, landing_y, near_lane],
        [well.landing_x + 0.9, landing_y, far_lane],
        [well.foot_x - 0.6, upper.platform_top, far_lane],
        [well.foot_x - 2.0, upper.platform_top, (far_lane + corridor_z) / 2.0 - 0.4],
        [upper.hall.min_x - 1.0, upper.platform_top, corridor_z],
        [wing.stair_top_x + 0.4, upper.platform_top, corridor_z],
        [door_x + 1.2, 0.0, corridor_z],
        [wing.room.x, 0.0, corridor_z],
    ]
    if frame {
        let transformed = []
        for point in frame.approach { transformed.push(point) }
        for point in points { transformed.push(frame.world_point(point)) }
        points = transformed
    }
    let door = points[len(points) - 1]
    fn flat(a: vec3, b: vec3) -> f32 {
        let dx = a[0] - b[0]
        let dz = a[2] - b[2]
        return Math.sqrt(dx * dx + dz * dz)
    }
    fn plan(here: vec3, goal: vec3) -> any {
        if flat(here, door) < 1.5 { return null }
        // Start from the nearest point (by floor and distance): the vertical
        // gap counts heavily so a raider below a point isn't sent to it.
        let start = 0
        let best = -1.0
        for i in range(len(points)) {
            let p = points[i]
            let score = flat(here, p) + Math.abs(here[1] - p[1]) * 4.0
            if best < 0.0 || score < best {
                best = score
                start = i
            }
        }
        // Already past it toward the next? Go on to the next.
        if start + 1 < len(points) && flat(here, points[start + 1]) < flat(points[start], points[start + 1]) {
            start = start + 1
        }
        let route = []
        for i in range(len(points) - start) { route.push(points[start + i]) }
        return mitten_route(here, route)
    }
    // The nearest route point to p (by floor and distance).
    fn nearest(p: vec3) -> f32 {
        let found = 0
        let best = -1.0
        for i in range(len(points)) {
            let score = flat(p, points[i]) + Math.abs(p[1] - points[i][1]) * 4.0
            if best < 0.0 || score < best {
                best = score
                found = i
            }
        }
        return found
    }
    // To a spot near the route (where a hostile was last seen), either way
    // along it: from the point nearest here to the one nearest the spot,
    // then to the spot.
    fn hunt(here: vec3, goal: vec3) -> any {
        let from = nearest(here)
        let to = nearest(goal)
        let route = []
        let step = 1
        if to < from { step = -1 }
        let i = from
        for k in range(Math.abs(to - from) + 1) {
            route.push(points[i])
            i = i + step
        }
        route.push(goal)
        return mitten_route(here, route)
    }
    fn in_room(p: vec3) -> bool {
        if frame { p = frame.local_point(p) }
        let room = wing.room
        return p[0] > room.x - room.depth / 2.0 && p[0] < door_x - 0.35
            && Math.abs(p[2] - room.z) < room.width / 2.0 && p[1] >= -0.1 && p[1] <= room.height
    }
    return { plan = plan hunt = hunt door = door points = points in_room = in_room }
}
