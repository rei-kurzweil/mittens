import { practice_target } from "../target_practice.mms"
import { mitten_antagonist } from "../characters/target_combat.mms"
import { subway_line_segments } from "./subway_loop_layout.mms"
import { mitten_route } from "../characters/mitten_equipment.mms"
import { subway_raider_transport } from "./subway_raider_transport.mms"

// NPC Mitten raiders for the Subway Station (docs/task/subway-npc-raiders.md):
// as many as the control state's count (the security room's paw buttons),
// up to four, each with a plasma rifle.
//
// With a train they ride it: each starts standing in a car (riding it by
// being attached to the car), fighting whoever they see through the
// windows. When it arrives at the central station (TrainArrived_Central_
// Station) each steps off onto the platform as a walker and marches to the
// security room's door: platform, stairwell door, both flights, the upper
// hall, the corridor and down its stairs, a route of points (march_route).
// Fighting comes first: whenever a hostile is in sight (players, armed
// turrets; options.hostiles) it stops to fight, then marches on. At the
// door it holds. Raiders can return by train after a death. Without a train
// they start on the platform of one of the line's
// end towns (east and west in turn) and respawn there.
//
// Targets: each raider aims at a marker of its own, moved four times a
// second to the nearest hostile within range. Its landing shots count
// against the local player (on_player_hit) while that's who it's aiming at,
// and against a turret (on_turret_hit) while aiming at that: shooting the
// security cameras out is what they're after.
//
// Respawning raiders come back by the Mittens' truck (options.mitten_truck,
// a slot of options.pickups), wherever it has got to: one drives it on along
// the road and into the east tunnel toward the lower platform whenever
// nobody is (bringing the nearest raider as its passenger), and once it's
// parked by the platform they come back on the platform beside it. While
// it's on its way, wrecked or being replaced, they ride the train
// (subway_raider_transport.mms).
//
// Run by the host (it spawns and removes them); not yet shown to the other
// player.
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
// remote_head() (optional: the other player's head position or null, so a
// raider doesn't drive the truck off with them aboard).
// Returns { root, positions() ([[x, y, z]] of those out) }.
let MAX = 4

// Raiders' marching speed (m/s); target_practice runs routes at 1.94.
let RAIDER_SPEED = 1.2

export fn subway_mitten_raiders(options) {
    let layout = options.layout
    let control = options.control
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
    let train = options["train"]
    let platform = layout.platform
    let march = march_route(layout)
    let root = T { name = "subway_mitten_raiders" }
    let slots = []
    for i in range(MAX) {
        // A marker the raider aims at, moved to its target (or out of sight).
        let marker = T.position(0.0, -100.0, 0.0) { name = "subway_mitten_" + i + "_target" }
        root.attach(marker)
        let ride = { truck = null chassis = null priority = true manual_drive = true
            board_enabled = false ground_y = layout.terrace.y }
        slots.push({ current = null spawns = 0 aboard = false replace = false marker = marker kind = null
            target = null walk_from = null drawn = true ride = ride })
    }
    let transport = subway_raider_transport(layout, options["pickups"], options["mitten_truck"], root, slots,
        options["remote_head"])
    // On the train: two to a car, either side of the aisle, a few metres apart.
    fn train_spot(i) {
        let cars = train.cars()
        let car = cars[i % len(cars)]
        let side = 0.55
        if Math.floor(i / len(cars)) % 2 == 1 { side = -0.55 }
        let along = -3.0 + Math.floor(i / len(cars)) * 6.0
        return { car = car position = [side, car.floor_top, along] }
    }
    fn spawn(i) {
        let slot = slots[i]
        if slot.current { return }
        slot.spawns = slot.spawns + 1
        let name = "subway_mitten_" + i
        let position = spots[i]
        let ride = null
        // A walker steps off where the rider stood; otherwise ride the train.
        let walking = slot.walk_from != null
        if walking { position = slot.walk_from }
        else if train {
            ride = train_spot(i)
            position = ride.position
        }
        let settings = {
            prefix = name avatar = "mitten" use_xr = true use_desktop = false
            position = position yaw = Math.pi strafe = 0.0
            respawn_seconds = options["respawn_seconds"] vehicle = slot.ride
            on_respawn = fn() { if train || options["pickups"] { slot.replace = true } }
            combat = mitten_antagonist player = slot.marker
            weapon = "plasma" weapon_name = name + "_plasma_" + slot.spawns
            // A landing shot hurts whoever it was aimed at: the local player
            // or a turret (a remote player's hits aren't counted yet).
            on_player_hit = fn(points) {
                if slot.kind == "local" && options["on_player_hit"] { options.on_player_hit(points) }
                if slot.kind == "turret" && options["on_turret_hit"] { options.on_turret_hit(slot.target.index, points) }
            }
            player_alive = fn() {
                if slot.kind == null { return false }
                return !slot.target["alive"] || slot.target.alive()
            }
        }
        if walking {
            settings.physics = true
        }
        // Train riders patrol after leaving the train, including when recruited
        // into the pickup. Riders built without gravity follow the route height.
        fn plan_route(plan, here, goal) {
            if slot.aboard { return null }
            let route = plan(here, goal)
            if route && !walking { route.follow_height = true }
            return route
        }
        settings.patrol = {
            plan = fn(here, goal) { return plan_route(march.plan, here, goal) }
            hunt = fn(here, goal) { return plan_route(march.hunt, here, goal) }
            points = [march.door]
        }
        settings.travel_speed = RAIDER_SPEED
        let target = practice_target(settings)
        if ride {
            ride.car.root.attach(target.root)
            slot.aboard = true
        } else {
            root.attach(target.root)
            slot.aboard = false
        }
        slot.current = target
        slot.drawn = true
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
    fn remove(i) {
        let slot = slots[i]
        if !slot.current { return }
        transport.removing(slot)
        slot.current.remove()
        slot.current = null
        slot.kind = null
        slot.target = null
    }
    // The raiders' frame listener (below), off while none are out.
    let ticking = { handle = null }
    // Match the count: the first `count` slots out, the rest removed.
    fn reconcile() {
        if !options.host { return }
        for i in range(MAX) {
            if i < control.state.mittens { spawn(i) } else {
                remove(i)
                slots[i].walk_from = null
            }
        }
        if ticking.handle { ticking.handle.bypass(control.state.mittens == 0) }
    }
    control.listen(fn(kind, index) { if kind == "mittens" { reconcile() } })
    // At the central station the riders become walkers on the platform,
    // beside where they stood in the car, and set off for the door.
    fn disembark(i) {
        let at = slots[i].current.root.world_trs().translation
        remove(i)
        slots[i].walk_from = [at[0], platform.top, platform.edge_z - 1.2]
        spawn(i)
    }

    // Who to fight: the nearest hostile within range, four times a second.
    let RANGE = 40.0
    fn hostiles() {
        if options["hostiles"] { return options.hostiles() }
        let alive = options["player_alive"]
        if alive && !alive() { return [] }
        return [{ point = options.player.head.world_trs().translation kind = "local" alive = alive }]
    }
    fn retarget() {
        let list = hostiles()
        for slot in slots {
            if slot.current && slot.current.alive() {
                let here = slot.current.center()
                let best = null
                let best_distance = RANGE
                for hostile in list {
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
            }
        }
    }
    // Each raider drawn only where options.visible_at says (switched only
    // when that changes).
    fn update_drawn() {
        if !options["visible_at"] { return }
        for slot in slots {
            if slot.current {
                let drawn = options.visible_at(slot.current.center())
                if drawn != slot.drawn {
                    slot.drawn = drawn
                    slot.current.root.set_rendered(drawn)
                    slot.current.set_presented(drawn)
                }
            }
        }
    }
    // One listener for every raider: respawn swaps each frame, targets four
    // times a second; off (bypassed) while none are out.
    let clock = { wait = 0.0 }
    ticking.handle = on(world, "FrameTick", fn(event) {
        if !options.host { return }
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
        Profile.begin("raiders.transport")
        transport.tick(event.dt_sec)
        Profile.end("raiders.transport")
        clock.wait = clock.wait - event.dt_sec
        if clock.wait > 0.0 { return }
        clock.wait = 0.25
        Profile.begin("raiders.retarget")
        retarget()
        Profile.end("raiders.retarget")
        Profile.begin("raiders.visibility")
        update_drawn()
        Profile.end("raiders.visibility")
    })
    ticking.handle.bypass(true)
    if train {
        on(train.root, "DataEvent", fn(event) {
            if event != "TrainArrived_Central_Station" || !options.host { return }
            for i in range(MAX) {
                if slots[i].current && slots[i].current.alive() && slots[i].aboard { disembark(i) }
            }
        })
    }
    reconcile()
    // Where the raiders out now are (their centres), for maps.
    fn positions() {
        let out = []
        for slot in slots { if slot.current { out.push(slot.current.center()) } }
        return out
    }
    fn targets() {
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
    // each raider out checks whether it's the one hit.
    fn pistol_hit(hit) {
        for slot in slots { if slot.current { slot.current.pistol_hit(hit) } }
    }
    fn plasma_hit(hit) {
        for slot in slots { if slot.current { slot.current.plasma_hit(hit) } }
    }
    fn rocket_splash(point) {
        for slot in slots { if slot.current { slot.current.rocket_splash(point) } }
    }
    return { root = root positions = positions targets = targets
        pistol_hit = pistol_hit plasma_hit = plasma_hit rocket_splash = rocket_splash }
}

// The way from the central platform to the security room's door, as points
// on the floors (x, y, z): out of the platform's middle (clear of the
// pillars), through the stairwell door, up the first flight east, across the
// landing, up the second flight west onto the upper platform, round the
// stairwell's hole to the corridor, along it and down its stairs to the door.
// plan(here, goal) is the route from the point nearest ahead of here to the
// end (null once at the door: hold there); door is the end.
fn march_route(layout) {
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
    ]
    let door = points[len(points) - 1]
    fn flat(a, b) {
        let dx = a[0] - b[0]
        let dz = a[2] - b[2]
        return Math.sqrt(dx * dx + dz * dz)
    }
    fn plan(here, goal) {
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
    fn nearest(p) {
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
    fn hunt(here, goal) {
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
    return { plan = plan hunt = hunt door = door points = points }
}
