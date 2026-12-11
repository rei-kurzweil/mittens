import { tripod_light } from "../tripod_light.mms"
import { button } from "../button.mms"
import { arena_audio } from "../arena_audio.mms"
import { local_health } from "../characters/npc_mitten/health.mms"
import { npc_mitten } from "../characters/npc_mitten/npc_mitten.mms"
import { mitten_antagonist } from "../characters/target_combat.mms"
import { mitten_armory } from "../characters/mitten_equipment.mms"
import { player_down_hooks } from "../characters/downed.mms"
import { shield_pickups } from "../shield_pickups.mms"
import { interceptor_path_finding } from "./interceptor_paths.mms"
import { shared_sta_launcher } from "../weapons/shared_sta_launcher.mms"
import { ship_machine_pistol, apply_machine_pistol_impact } from "../weapons/ship_machine_pistol.mms"
import { shared_impact } from "../network/shared_impact.mms"
import { PLASMA_HEALTH, PLASMA_SHIELD } from "../projectiles/plasma_bolt.mms"
import { sta_ammo_cabinet } from "../sta_ammo_cabinet.mms"
import { bullet_magazine } from "../weapons/bullet_magazine.mms"
import { plasma_rifle } from "../weapons/plasma_rifle.mms"
import { plasma_rifle_ammo } from "../weapons/plasma_rifle_ammo.mms"
import { ship_input_controller } from "../ship_input_controller.mms"
import { shared_npc } from "../network/npc_replication.mms"
import { mitten_rocket_supply } from "../characters/mitten_leg_rockets.mms"

// Most NPC Mitten the pedestals can add.
let NPC_MAX = 12
// By index % 2 (indices start at 1): the even-numbered Mittens carry plasma.
let NPC_WEAPONS = ["plasma", "pistol"]

fn stand(x, y, z, width, height, depth, material) {
    return T.position(x, y, z).scale(width, height, depth) {
        R.cube() { material C.rgba(0.18, 0.17, 0.24, 1.0) }
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static() {} }
    }
}

fn mitten_pedestal(name, label, x, z, tint, material, action) {
    // Fixed size so short labels still get a pedestal-wide click surface.
    let control = button(label, {
        compact = true background_color = tint color = [0.12, 0.07, 0.15, 1.0]
        width = 6.6 height = 1.7
    })
    let face = T.position(-0.29, 1.17, 0.23).scale(0.086, 0.086, 0.086) {
        name = name + "_control"
        LayoutRoot { available_width(7.0) available_height(2.0) control }
    }
    on(control, "Click", fn(event) { action() })
    return T.position(x, 0.0, z) {
        name = name
        stand(0.0, 0.08, 0.0, 0.50, 0.16, 0.48, material)
        stand(0.0, 0.58, 0.0, 0.22, 0.84, 0.26, material)
        stand(0.0, 1.10, 0.0, 0.65, 0.20, 0.40, material)
        face
    }
}

// Seconds a new Mitten stands on the hangar roof before dropping in.
let ARRIVAL_WAIT_SECONDS = 3.0

export fn interceptor_range(local, socket, rank, roof_y, spawn_x, spawn_z, material, is_host) {
    let sounds = arena_audio()
    // Shield power-ups (the player wears a built-in shield): a blue one
    // beside the spawn and a yellow one by the pistol rack (range root space,
    // on the roof). Click one to use it; shots drain the shield before your
    // health. A peer sees power-ups used and their effect.
    let shields = shield_pickups("interceptor", [[spawn_x - 1.3, 0.0, spawn_z - 1.65], [2.3, 0.0, -8.2]],
        local, ["[name='local_left_pointer']", "[name='local_right_pointer']", "[name='local_desktop_pointer']"], { socket = socket rank = rank })
    // Downed for 30 s: lying on the ground, unable to move.
    let player_down = player_down_hooks(local, null)
    // Benchmark mode (scripted, see set_benchmark_mode): the player takes no
    // damage, so NPC combat runs the whole capture, and the pedestals ignore
    // clicks, so a swept laser cannot add or remove NPCs.
    let benchmark = { enabled = false }
    let player = local_health(local.health, local.shield_mount, {
        on_damage = sounds.damage on_respawn = player_down.up
        on_death = fn() {
            shields.put_back()
            player_down.down()
        }
    })
    player.wear_shields(shields.worn)
    let pistol_impacts = shared_impact({ socket = socket name = "interceptor.pistols" apply = apply_machine_pistol_impact oriented = true })
    // Up to NPC_MAX NPCs, added and removed one at a time from the pedestals.
    // Each slot keeps its network link; requested is the client's own view
    // of which slots it has asked the host to fill. Each filled slot is an
    // actor: an Agent on the host, a replica on the client (labelled "CPU n").
    // A slot remembers its avatar after it empties.
    let npcs = { slots = [] spawn_seconds = 0.0 host_peer = 0 connected = false fast = 0.0 slow = 0.0 }
    for index in range(NPC_MAX) {
        npcs.slots.push({
            index = index + 1 current = null spawns = 0 position = null link = null requested = false
            avatar = "mitten" actor = null
        })
    }
    let actors = T { name = "interceptor_cpu_actors" }
    fn npc_count() {
        let count = 0
        for slot in npcs.slots {
            if is_host && slot.current { count = count + 1 }
            if !is_host && slot.requested { count = count + 1 }
        }
        return count
    }
    fn add_label() { return "Add Mitten " + npc_count() + "/" + NPC_MAX }
    // Secondary motion (hair, bow) on both NPCs, switched from a pedestal.
    // Applied when toggled and when an NPC or puppet spawns; nothing polls.
    let secondary = { enabled = true }
    fn apply_secondary_motion(subtree) {
        for motion in subtree.query_all("secondary_motion") { motion.set_paused(!secondary.enabled) }
    }
    // One FrameTick for the range: the spawn clock, and while a peer is
    // connected the 20 Hz beat (once a second for empty slots) for every
    // slot's link, instead of a FrameTick per link.
    on_global("FrameTick", fn(event) {
        let dt = event.dt_sec
        npcs.spawn_seconds = npcs.spawn_seconds + dt
        if !npcs.connected { return }
        npcs.fast = npcs.fast + dt
        if npcs.fast < 0.05 { return }
        npcs.slow = npcs.slow + npcs.fast
        let slow = npcs.slow >= 1.0
        if slow { npcs.slow = 0.0 }
        for slot in npcs.slots { slot.link.pulse(npcs.fast, slow) }
        npcs.fast = 0.0
    })
    fn hash01(value) {
        let raw = Math.sin(value * 12.9898 + 78.233) * 43758.5453
        return raw - Math.floor(raw)
    }
    // Rows of four along the far end of the 28 x 34 m deck from the players'
    // spawn, 6 m apart, each row 3 m further in, so NPCs cross the map to
    // reach the armory and the rocket cabinet beside the spawn. Each appears
    // first on the hangar roof (7.82 m up, its far edge at 12.45 m), waits
    // ARRIVAL_WAIT_SECONDS there, then drops off the edge to that place.
    fn slot_spawn(slot) {
        let seed = npcs.spawn_seconds * 41.0 + slot.spawns * 19.0 + slot.index * 53.0 + spawn_x * 7.0
        let k = slot.index - 1
        let column = k % 4
        let row = Math.floor(k / 4)
        let inward = 1.0
        let yaw = Math.pi
        if spawn_z < 0.0 {
            inward = -1.0
            yaw = 0.0
        }
        let x = -9.0 + 6.0 * column + (hash01(seed) * 2.0 - 1.0) * 1.2
        let z = -15.5 * inward + 3.0 * row * inward
        let ledge = Math.clamp(x, -9.8, 9.8)
        return { position = [x, roof_y, z] yaw = yaw from = [ledge, roof_y + 7.82, -12.0 * inward] }
    }
    fn range_pistol(label) {
        return ship_machine_pistol(label, {
            opaque_bucket = "near" ammunition = 192 world_damage = true shared_impacts = pistol_impacts
            left_pointer = "#local_left_pointer" right_pointer = "#local_right_pointer" user = "#local_avatar"
            on_hit = fn(hit) {
                if hit.source_user != null {
                    for slot in npcs.slots {
                        if slot.current { slot.current.pistol_hit(hit) }
                        if slot.link { slot.link.pistol_hit(hit) }
                    }
                }
            }
        })
    }
    let pistols = [range_pistol("interceptor_rack_pistol_0"), range_pistol("interceptor_rack_pistol_1"),
        range_pistol("interceptor_rack_pistol_2")]
    let spawn_left = range_pistol("interceptor_spawn_pistol_left")
    let spawn_right = range_pistol("interceptor_spawn_pistol_right")
    let paths = interceptor_path_finding(roof_y)
    let armory = mitten_armory([
        { weapons = pistols approach = [0.0, roof_y, -8.25] },
        { weapons = [spawn_left] approach = [-4.6, roof_y, 4.55] },
        { weapons = [spawn_right] approach = [4.6, roof_y, 4.55] },
    ], paths)
    // NPCs leave their patrol for this cabinet (beside the player's spawn) to
    // fill their leg rocket slots. Its open side faces +Z.
    let ammo_cabinet = sta_ammo_cabinet("interceptor_sta_ammo_cabinet")
    let rocket_supply = mitten_rocket_supply([
        { root = ammo_cabinet label = "interceptor_sta_ammo_cabinet" approach = [1.20, roof_y, 5.65] },
    ], paths)
    // The host owns every NPC. None exists in the initial scene; each is
    // spawned on request at its slot's place on the far side of the deck.
    fn refresh_count_label() {
        let control = query("#interceptor_spawn_mitten_control")
        if control {
            for text in control.query_all("text") { text.set_text(add_label()) }
        }
    }
    fn spawn_one(state) {
        if state.current { return }
        let index = state.index
        let placement = slot_spawn(state)
        let weapon_name = "interceptor_mitten_" + index + "_pistol"
        if state.spawns > 0 { weapon_name = weapon_name + "_" + state.spawns }
        state.spawns = state.spawns + 1
        add_actor(state)
        let target = npc_mitten({
            prefix = "interceptor_mitten_" + index avatar = state.avatar use_xr = true use_desktop = false
            position = placement.position yaw = placement.yaw strafe = 0.0
            arrival = { from = placement.from wait_seconds = ARRIVAL_WAIT_SECONDS }
            // Walk under gravity, colliding like the player: they can fall
            // into holes rockets cut. The ground probe (options.ground with
            // paths.mark_hole) is off for now.
            physics = true
            combat = mitten_antagonist player_alive = player.alive
            health_view = local.health_view player = local.shield_mount on_damage = sounds.damage
            on_player_hit = fn(points) { if !benchmark.enabled { player.hit(points) } }
            world_damage = true shared_impacts = pistol_impacts weapon_name = weapon_name
            // Every other Mitten (the even-numbered ones) carries a plasma rifle.
            weapon = NPC_WEAPONS[index % 2]
            armory = armory retreat = paths.retreat rocket_supply = rocket_supply
            patrol = { plan = paths.plan points = [[-11.35, roof_y, -13.5], [11.35, roof_y, -13.5],
                [11.35, roof_y, 13.5], [-11.35, roof_y, 13.5]] }
            on_shot = fn(pose, mode) { state.link.shot(pose, mode) }
            on_lie_down = fn(kind) { state.link.down(kind) }
            on_respawn = fn() { state.link.respawned() }
        })
        target.root
        state.current = target
        state.actor.set_body(target.root)
        apply_secondary_motion(target.root)
        state.position = placement.position
        if is_host {
            let trs = target.root.world_trs()
            state.link.spawned_at(trs.translation, trs.rotation_quat_xyzw)
        }
        refresh_count_label()
    }
    fn despawn_body(state) {
        state.current.remove()
        state.current = null
        state.position = null
    }
    fn remove_one(state) {
        if !state.current { return }
        despawn_body(state)
        drop_actor(state)
        if is_host { state.link.removed() }
        refresh_count_label()
    }
    // The slot's actor: an Agent here on the host, a replica of the host's on
    // a client. Choosing its avatar (the avatar panel) respawns the NPC on the
    // host; a client asks the host through the slot's link.
    fn add_actor(state) {
        if state.actor { return }
        let name = "interceptor_cpu_" + state.index
        let actor = null
        // The host remembers each CPU's avatar between sessions (not in
        // benchmarks, which always use Mitten).
        if is_host && benchmark.enabled {
            actor = Agent.script().label("CPU " + state.index).avatar(state.avatar).order(10 + state.index) { name = name }
        } else if is_host {
            actor = Agent.script().label("CPU " + state.index).avatar(state.avatar).remember("interceptor.cpu" + state.index).order(10 + state.index) { name = name }
            state.avatar = actor.avatar()
        } else {
            let label = "CPU " + state.index
            actor = Actor.replica(npcs.host_peer).represents("agent").label(label).avatar(state.avatar).order(10 + state.index) { name = name }
        }
        actors.attach(actor)
        on(actor, "ActorChanged", fn(event) {
            if actor.avatar() != state.avatar { choose_avatar(state, actor.avatar()) }
        })
        state.actor = actor
    }
    fn drop_actor(state) {
        if !state.actor { return }
        state.actor.remove_subtree()
        state.actor = null
    }
    fn choose_avatar(state, avatar) {
        state.avatar = avatar
        if state.actor && state.actor.avatar() != avatar { state.actor.set_avatar(avatar) }
        state.link.set_avatar(avatar)
        if is_host && state.current {
            despawn_body(state)
            spawn_one(state)
        }
    }
    // The pedestals: one more NPC (up to NPC_MAX), or one fewer. A client
    // asks the host through the slot's link.
    fn add_npc() {
        for slot in npcs.slots {
            if is_host && !slot.current {
                spawn_one(slot)
                return
            }
            if !is_host && !slot.requested {
                slot.requested = true
                slot.link.request(true)
                refresh_count_label()
                return
            }
        }
    }
    fn remove_npc() {
        for i in range(NPC_MAX) {
            let slot = npcs.slots[NPC_MAX - 1 - i]
            if is_host && slot.current {
                remove_one(slot)
                return
            }
            if !is_host && slot.requested {
                slot.requested = false
                slot.link.request(false)
                refresh_count_label()
                return
            }
        }
    }
    // Scripted: add count NPCs (benchmarks and tests).
    fn spawn_npcs(count) {
        for i in range(count) { add_npc() }
    }
    fn make_npc_link(state) {
        let name = "interceptor_mitten_" + state.index
        let link = shared_npc({
            socket = socket name = name host = is_host pump = false
            prefix = name avatar = "mitten" position = [spawn_x, roof_y, spawn_z]
            health_view = local.health_view on_damage = sounds.damage
            on_puppet_spawned = fn(puppet_root) { apply_secondary_motion(puppet_root) }
            current = fn() { return state.current }
            spawn = fn() { spawn_one(state) }
            remove = fn() { remove_one(state) }
            choose_avatar = fn(avatar) { choose_avatar(state, avatar) }
            on_present = fn(present) {
                if present { add_actor(state) } else { drop_actor(state) }
            }
            on_avatar = fn(avatar) {
                state.avatar = avatar
                if state.actor && state.actor.avatar() != avatar { state.actor.set_avatar(avatar) }
            }
        })
        state.link = link
        return link
    }
    for slot in npcs.slots { make_npc_link(slot) }
    fn secondary_motion_label() {
        if secondary.enabled { return "Secondary: On" }
        return "Secondary: Off"
    }
    // Local only: each peer chooses for the NPCs it renders.
    fn set_secondary_motion(enabled) {
        secondary.enabled = enabled
        for slot in npcs.slots {
            if slot.current { apply_secondary_motion(slot.current.root) }
            apply_secondary_motion(slot.link.root)
        }
        let control = query("#interceptor_secondary_motion_control")
        if control {
            for text in control.query_all("text") { text.set_text(secondary_motion_label()) }
        }
    }
    // peer_id: the other peer's session id (the host's, on a client).
    fn connect(group, address, peer_id) {
        if peer_id != null { npcs.host_peer = peer_id }
        pistol_impacts.connect(group, address)
        for slot in npcs.slots { slot.link.connect(group, address) }
        npcs.connected = true
        npcs.fast = 0.0
        npcs.slow = 0.0
    }
    fn disconnect() {
        pistol_impacts.disconnect()
        for slot in npcs.slots { slot.link.disconnect() }
        npcs.connected = false
    }
    // Two rocket launchers: one by the spawn, one beside the pistol rack.
    fn make_launcher(label, weapon_id) {
        let made = shared_sta_launcher(label, {
            socket = socket weapon_id = weapon_id rank = rank restock_beats_per_second = 2.0
            left_pointer = "#local_left_pointer" right_pointer = "#local_right_pointer" user = "#local_avatar"
            can_fire = fn(user) { return player.alive() }
            on_explosion = fn(point) {
                sounds.damage(1.0)
                for slot in npcs.slots {
                    if slot.current { slot.current.rocket_splash(point) }
                }
                if !benchmark.enabled { player.blast(point) }
            }
        })
        made.bind_pointer(query("#local_left_pointer"))
        made.bind_pointer(query("#local_right_pointer"))
        return made
    }
    let launcher = make_launcher("interceptor_sta_launcher", "interceptor.sta")
    let rack_launcher = make_launcher("interceptor_rack_sta_launcher", "interceptor.sta.2")
    // A plasma bolt hurts a Mitten whose body is within 0.8 m of the hit
    // (PLASMA_HEALTH, or PLASMA_SHIELD off a charged shield). Also for the
    // scene's plasma turrets.
    fn plasma_hit(hit) {
        for slot in npcs.slots {
            if slot.current {
                let c = slot.current.center()
                let d = [hit.hit_point[0] - c[0], hit.hit_point[1] - c[1], hit.hit_point[2] - c[2]]
                if d[0] * d[0] + d[1] * d[1] + d[2] * d[2] < 0.64 { slot.current.take_damage(PLASMA_HEALTH, PLASMA_SHIELD) }
            }
        }
    }
    // WIP plasma rifle beside the rack launcher.
    let rifle = plasma_rifle("interceptor_plasma_rifle", {
        socket = socket weapon_id = "interceptor.plasma.1" rank = rank opaque_bucket = "near"
        left_pointer = "#local_left_pointer" right_pointer = "#local_right_pointer" user = "#local_avatar"
        can_fire = fn(user) { return player.alive() }
        on_hit = plasma_hit
    })
    rifle.bind_pointer(query("#local_left_pointer"))
    rifle.bind_pointer(query("#local_right_pointer"))
    let extra_input = { tools = [] }
    let root = T.position(0.0, roof_y, 0.0) {
        name = "interceptor_range"
        sounds.root
        actors
        for slot in npcs.slots { slot.link.root }
        armory.root
        paths.root
        shields.root
        tripod_light("interceptor_tripod_key", [-4.55, 0.0, 2.65], [0.0, roof_y + 1.15, 0.0],
            SL.color(0.89, 0.72, 0.55).intensity(1.95).distance(8.0).angle(0.46).penumbra(0.46),
            { tint = [0.85, 0.68, 0.53] intensity = 1.7 })
        tripod_light("interceptor_tripod_fill", [4.65, 0.0, -2.85], [0.0, roof_y + 1.1, 0.0],
            SL.color(0.51, 0.62, 0.82).intensity(1.55).distance(8.0).angle(0.46).penumbra(0.46),
            { tint = [0.49, 0.60, 0.78] intensity = 1.5 })
        T.position(0.0, 0.0, 5.15) {
            stand(0.0, 0.48, 0.0, 0.60, 0.96, 0.58, material)
            T.position(0.0, 1.04, 0.0) { launcher.root }
        }
        T.position(-2.4, 0.0, -7.0) {
            stand(0.0, 0.48, 0.0, 0.60, 0.96, 0.58, material)
            T.position(0.0, 1.04, 0.0) { rack_launcher.root }
        }
        T.position(-3.4, 0.0, -7.0) {
            stand(0.0, 0.48, 0.0, 0.60, 0.96, 0.58, material)
            T.position(0.0, 1.04, 0.0) { rifle.root }
            // Two plasma cells (200 shots each) beside it.
            T.position(0.2, 0.98, 0.2) { plasma_rifle_ammo("interceptor_plasma_cell_1") }
            T.position(-0.2, 0.98, 0.2) { plasma_rifle_ammo("interceptor_plasma_cell_2") }
        }
        T.position(1.20, 0.0, 4.9) {
            ammo_cabinet
            T.position(0.0, 0.98, -0.18) { Zone.cube([0.48, 0.98, 0.025]) { Collidable.static() {} } }
        }
        // A spare 128-round magazine beside each pistol: push it into the
        // pistol's handle to refill it.
        T.position(-4.6, 0.0, 5.25) {
            stand(0.0, 0.46, 0.0, 0.68, 0.92, 0.58, material)
            T.position(0.0, 1.0, 0.0) { spawn_left }
            T.position(0.22, 0.98, 0.2) { bullet_magazine("interceptor_spawn_magazine_left") }
        }
        T.position(4.6, 0.0, 5.25) {
            stand(0.0, 0.46, 0.0, 0.68, 0.92, 0.58, material)
            T.position(0.0, 1.0, 0.0) { spawn_right }
            T.position(0.22, 0.98, 0.2) { bullet_magazine("interceptor_spawn_magazine_right") }
        }
        T.position(0.0, 0.0, -7.0) {
            name = "interceptor_pistol_rack"
            stand(0.0, 0.48, 0.0, 2.20, 0.96, 0.66, material)
            for index in range(len(pistols)) {
                T.position((index - 1.0) * 0.7, 1.04, 0.0) { pistols[index] }
                T.position((index - 1.0) * 0.7 + 0.2, 1.02, 0.22) { bullet_magazine("interceptor_rack_magazine_" + index) }
            }
        }
        mitten_pedestal("interceptor_spawn_mitten", add_label(), spawn_x + 0.48, spawn_z - 1.65,
            [0.59, 0.77, 0.57, 1.0], material, fn() { if !benchmark.enabled { add_npc() } })
        mitten_pedestal("interceptor_remove_mitten", "Remove Mitten", spawn_x + 1.19, spawn_z - 1.65,
            [0.85, 0.50, 0.55, 1.0], material, fn() { if !benchmark.enabled { remove_npc() } })
        mitten_pedestal("interceptor_secondary_motion", secondary_motion_label(), spawn_x + 1.90, spawn_z - 1.65,
            [0.62, 0.66, 0.88, 1.0], material, fn() {
                if !benchmark.enabled { set_secondary_motion(!secondary.enabled) }
            })
        let all_pistols = [pistols[0], pistols[1], pistols[2], spawn_left, spawn_right]
        ship_input_controller(false, [launcher.grip, rack_launcher.grip, rifle.grip], all_pistols, fn(kind, event) {
            armory.forward(kind, event)
            for tool in extra_input.tools { tool(kind, event) }
        })
    }
    return { root = root launcher = launcher launchers = [launcher, rack_launcher, rifle] paths = paths armory = armory
        plasma_hit = plasma_hit can_fire = fn(user) { return player.alive() }
        // Scene weapons (turrets) that take trigger and Space input.
        add_input = fn(tool) { extra_input.tools.push(tool) }
        shields = shields connect = connect disconnect = disconnect spawn_npcs = spawn_npcs
        add_npc = add_npc remove_npc = remove_npc npc_count = npc_count
        set_secondary_motion = set_secondary_motion
        set_benchmark_mode = fn(enabled) { benchmark.enabled = enabled } }
}
