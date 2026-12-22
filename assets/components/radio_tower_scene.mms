import { make_rooftop_player } from "./characters/rooftop_player.mms"
import { player_dock } from "./ui/player_dock.mms"
import { gaussian_clouds } from "./backgrounds/gaussian_clouds.mms"
import { lilac_night_sky } from "./backgrounds/lilac_night_sky.mms"
import { kawaii_stars_glow } from "./backgrounds/kawaii_stars_glow.mms"
import { fountain_pond, fountain_night_look } from "./dreams_of_fountains_world.mms"
import { fall_respawn } from "./fall_respawn.mms"
import { peer_players } from "./network/peer_players.mms"
import { voice_controls } from "./network/voice_controls.mms"
import { shared_player_health } from "./network/shared_player_health.mms"
import { shared_ammo_stock } from "./network/shared_ammo_stock.mms"
import { radio_tower_layout } from "./radio_tower_platforms.mms"
import { radio_tower_skyline } from "./radio_tower_skyline.mms"
import { radio_tower_armory, EQUIPMENT_HIDE } from "./radio_tower_armory.mms"
import { radio_tower_station, SIMPLE_SPAWN_SHIFT } from "./radio_tower_station.mms"
import { tile_plinths } from "./tile_plinths.mms"
import { ship_input_controller } from "./ship_input_controller.mms"
import { player_down_hooks, player_ragdoll_hooks } from "./characters/downed.mms"
import { after_seconds } from "./characters/target_combat.mms"
import { require_leg_rockets_for_flight } from "./characters/rocket_flight_equipment.mms"
import { fountain_dawn_look } from "./dreams_of_fountains_world.mms"
import { sunrise_sky } from "./backgrounds/mountain_sunrise.mms"
import { subway_mitten_raiders } from "./towns/subway_mitten_raiders.mms"
import { sakura_pickup_fleet } from "./vehicles/sakura_pickup_fleet.mms"
import { mountable_turret } from "./mountable_turret.mms"
import { train_vehicle_impact } from "./trains/train_vehicle_impact.mms"
import { radio_tower_paths } from "./radio_tower_paths.mms"
import { mitten_rocket_supply } from "./characters/mitten_leg_rockets.mms"
import { radio_tower_rocket_cabinet } from "./radio_tower_rocket_cabinet.mms"
import { shared_impact } from "./network/shared_impact.mms"
import { apply_rocket_impact } from "./projectiles/rocket.mms"
import { sta_ammo_cabinet } from "./sta_ammo_cabinet.mms"
import { shared_mounts } from "./network/shared_mounts.mms"
import { arena_shields } from "./network/arena_shields.mms"
import { radio_tower_benchmark } from "./radio_tower_benchmark.mms"
import { set_group_editing } from "./editor_groups.mms"
import { xr_fps_readout } from "./xr_fps_readout.mms"
import { graduation_cap } from "./accessories/graduation_cap.mms"
import { shared_grabbable } from "./network/shared_grabbable.mms"

// A raider lies where it fell (a ragdoll you can pick up) for this long
// before it comes back, so a body stays a good 30 s.
let RAIDER_RESPAWN_SECONDS = 40.0

type RadioTowerOptions = {
    morning?: bool           // default false
    simple?: bool            // default false; only with morning
    ragdoll_deaths?: bool    // default true
}

export fn radio_tower_scene(options: RadioTowerOptions) {
    let use_xr = true
    let use_desktop = false
    let requested_view = Env.get("MITTENS_VIEW")
    let morning = options["morning"] == true
    // Radio Morning Simple: fewer platforms by the spawn (the centre and the
    // east block's passage), no tall blocks, the skyline's radio towers
    // further west along the road, and one weapon cabinet by the spawn and
    // one by the low-rises (plus the security room's rack).
    let simple = morning && options["simple"] == true
    // Raiders killed on foot fall as ragdolls (docs/draft/particle-ragdolls.md).
    let ragdoll_deaths = options["ragdoll_deaths"] != false
    let scene_name = "radio-tower"
    if morning { scene_name = "radio-morning" }
    if simple { scene_name = "radio-morning-simple" }
    // How far west the skyline stands (simple: toward the low-rises, still
    // south of the road).
    let skyline_shift = 0.0
    if simple { skyline_shift = -55.0 }
    // Simple: the spawn platform and the road stand SIMPLE_SPAWN_SHIFT
    // along z, away from the station (the outdoor turret is at its west
    // tunnel mouth, facing the halt), and the skyline further south still,
    // behind the tile plinths across the road from the station.
    let spawn_z = 0.0
    let skyline_z = 0.0
    if simple {
        spawn_z = SIMPLE_SPAWN_SHIFT
        skyline_z = -30.0
    }
    if requested_view == "desktop" || requested_view == "flat" {
        use_xr = false
        use_desktop = true
    } else if requested_view == "xr" || requested_view == "vr" {
        use_xr = true
        use_desktop = false
    }
    let chosen_view = "xr"
    if use_desktop { chosen_view = "desktop" }
    print("[" + scene_name + "] MITTENS_VIEW='" + requested_view + "', running " + chosen_view)



    RendererSettings { window_visible(use_desktop) window_size(1280, 800) }
    if use_xr { XR.on() } else { XR.off() }
    Clock.bpm(120.0)
    let sun = [0.57, 0.42, -0.70]
    let moon = [-0.70, 0.38, 0.60]
    BGC.rgba(0.028, 0.032, 0.050, 1.0)
    let ambient = AL.rgb(0.12, 0.12, 0.24) {}
    ambient

    let banks = [
        [-40.0, 9.0, -7.0, 19.0],
        [-46.0, 13.0, 16.0, 22.0],
        [-30.0, 10.5, -28.0, 16.0],
        [19.0, 9.5, -45.0, 23.0],
        [51.0, 15.5, -22.0, 28.0],
        [50.0, 20.0, 45.0, 22.0],
    ]
    let exterior = T {
        name = "radio_tower_exterior"
        if morning {
            sunrise_sky(sun, {
                zenith_color = [0.31, 0.53, 0.80] zenith_point = 0.90
                upper_color = [0.74, 0.83, 0.98] upper_point = 0.30
                horizon_color = [0.97, 0.87, 0.74] sun_horizon_color = [1.0, 0.73, 0.50]
                glow_color = [1.0, 0.86, 0.60] cloud_strength = 0.0
                below_color = [0.60, 0.69, 0.77]
            })
            T.position(sun[0] * 10.0, sun[1] * 10.0, sun[2] * 10.0) { DL.color(1.0, 0.84, 0.68).intensity(1.2) }
            T.position(-6.0, 7.0, -4.0) { DL.color(0.66, 0.78, 1.0).intensity(0.35) }
            gaussian_clouds(banks, {
                light_direction = sun light_color = [1.0, 0.93, 0.82] ambient_color = [0.96, 0.97, 1.0]
                ambient = 0.76 opacity = 0.39 splats_per_bank = 44.0 horizontal_scale = 2.0 falloff = 2.9
                directional_gain = 0.85
            })
            radio_tower_skyline(sun, {
                light_direction = sun light_color = [1.0, 0.93, 0.82] ambient_color = [0.96, 0.97, 1.0]
                ambient = 0.76 opacity = 0.44 splats_per_bank = 54.0 horizontal_scale = 2.0 falloff = 3.0
                directional_gain = 0.85 point_gain = 0.8 seed = 32.0
            }, skyline_shift, skyline_z)
        } else {
            lilac_night_sky({ moon_direction = moon })
            kawaii_stars_glow({}).root
            T.position(moon[0] * 10.0, moon[1] * 10.0, moon[2] * 10.0) { DL.color(0.55, 0.68, 1.0).intensity(0.75) }
            T.position(5.0, 7.0, -6.0) { DL.color(0.70, 0.58, 1.0).intensity(0.35) }
            gaussian_clouds(banks, {
                light_direction = moon light_color = [0.28, 0.35, 0.57] ambient_color = [0.15, 0.18, 0.30]
                ambient = 0.70 opacity = 0.43 splats_per_bank = 44.0 falloff = 4.3 directional_gain = 0.13
            })
            radio_tower_skyline(moon)
        }
    }
    exterior
    if morning { ambient.set_rgb(0.26, 0.27, 0.33) }

    let net = MultiplayerSession.from_env() {}
    net
    let host = net.is_host()
    let rank = 1
    let port = 7031
    let remote_port = 7032
    if !host { rank = 2 port = 7032 remote_port = 7031 }
    if morning { port = port + 10 remote_port = remote_port + 10 }
    let socket = UdpSocket.bind("0.0.0.0:" + port) {}
    socket
    on_global("UdpState", fn(event) {
        if event.message != "" { print("[" + scene_name + "] channel: " + event.message) }
    })

    let microphone = AudioInput {}
    let voice_level = Amplitude.rolling_window(0.080).highpass(120.0).highpass_resonance(0.707).from(microphone) {}
    // Voice chat with the other player (UDP 7015 host / 7016 client), heard
    // from their Mitten; X or M mutes, or holds to talk (Input settings).
    let voice = VoiceChat.from(microphone) {}
    voice
    voice_controls(voice, scene_name)
    let local = make_rooftop_player({
        prefix = "local" local_player = true avatar = "mitten" use_xr = use_xr use_desktop = use_desktop
        camera_far = 180.0 show_health = true voice_level = voice_level
        // The fps number beside the health bar (click it for the stats panel).
        hud_extra = xr_fps_readout([0.24, 0.0215, 0.0])
        mouth_tuning = { center_rms = 0.0475 range_rms = 0.085 amount = 1.0 }
    })
    local.label.set_text(net.local_name())
    let spawn = [4.5, 0.0, 0.72 + spawn_z]
    let peer_spawn = [4.5, 0.0, -0.72 + spawn_z]
    if !host {
        let host_spawn = spawn
        spawn = peer_spawn
        peer_spawn = host_spawn
    }
    local.root.update_transform(spawn)
    if use_desktop && !use_xr {
        // As the Subway Station: Input drives the player's root; looking up and
        // down pitches the head target.
        I.speed(2.0) {
            name = "local_desktop_locomotion"
            InputTransformMode.forward_z() { fps_rotation() roll_axis_y() pitch_target("../#local_head_target") }
            local.locomotion
        }
    } else { local.locomotion }
    if use_desktop {
        on_global("KeyUp", fn(event) { if event.code == "KeyV" { local.toggle_camera_view() } })
        PointerLock.new() { name = "radio_tower_pointer_lock" }
    }
    let layout = radio_tower_layout(morning, simple)
    if simple {
        // A weapon cabinet on the spawn platform, west of the silver one,
        // facing in; the low-rises' is placed once the road exists.
        layout.armory_spots = [
            { side = "spawn" x = -6.5 y = 0.0 z = -layout.center_size[1] / 2.0 + 0.4 + spawn_z yaw = 0.0 },
            { side = "lowrise" x = 0.0 y = 0.0 z = 0.0 yaw = Math.pi / 2.0 },
        ]
    }
    layout.viewer = fn() { return local.head.world_trs().translation }
    layout.omit_fountain = true
    let look = fountain_night_look(moon)
    if morning { look = fountain_dawn_look(sun) }
    let pond = fountain_pond(look, layout)
    let pond_root = T.position(0.0, 0.0, spawn_z) { name = "radio_tower_spawn_side" pond.root }
    exterior.attach(pond_root)
    fall_respawn("radio_tower_fall_respawn", { min_x = 3.0 max_x = 6.0 min_z = -1.0 + spawn_z max_z = 1.0 + spawn_z }, 0.0, 25.0)

    let health = shared_player_health(socket)
    health.root
    let blank = { set_health = fn(value) {} }
    health.bind(local.health, blank, null)
    // A downed desktop player can't walk (null in XR: the stick stops anyway).
    let down_hooks = player_down_hooks
    if ragdoll_deaths { down_hooks = player_ragdoll_hooks }
    let down = down_hooks(local, fn() { return { desktop = query("#local_desktop_locomotion") } })
    let respawn_events = T { name = "radio_tower_respawn_events" }
    respawn_events
    let respawn = after_seconds(respawn_events, 15.0, "Respawn")
    respawn_events.attach(respawn)
    on(respawn_events, "DataEvent", fn(event) {
        if event != "Respawn" { return }
        down.up()
        if local.velocity { local.velocity.reset() }
        local.root.update_transform(spawn)
        health.reset()
    })
    health.bind_death(fn(local_player) {
        if local_player { down.down() respawn.play() }
    })
    // Raiders score aimed shots against the local player separately from
    // their visual ray. Give a lethal scored shot a contact on the torso.
    fn local_landed_shot(pose: any) {
        if health.alive() || !pose { return }
        let head = local.head_target().world_trs().translation
        let at = [head[0], head[1] - 0.25, head[2]]
        let from = pose.translation
        let x = at[0] - from[0]
        let y = at[1] - from[1]
        let z = at[2] - from[2]
        let length = Math.sqrt(x*x + y*y + z*z)
        if length > 0.001 {
            let scale = 1.5 / length
            Damage.at(at[0], at[1], at[2], 0.18, 0.0).ragdoll_push(x*scale, y*scale, z*scale)
        }
    }
    let raiders = { group = null }
    fn rocket_splash(point: vec3) {
        // The launcher replays each impact on both machines.
        let at = local.head.world_trs().translation
        let dx = at[0] - point[0]
        let dy = at[1] - point[1]
        let dz = at[2] - point[2]
        if dx * dx + dy * dy + dz * dz <= 9.0 { health.local_hit(6.0) }
        if raiders.group { raiders.group.rocket_splash(point) }
    }
    let raider_rocket_impacts = shared_impact({ socket = socket name = "radio.raider_launcher" oriented = true
        apply = fn(point, amount, rotation) {
            apply_rocket_impact(point, amount, rotation)
            rocket_splash(point)
        } })
    let stock = shared_ammo_stock(socket, host, 300.0, 2.0)
    // Shared attachment frames: truck beds' and both players' equipment
    // slots. Each player's slots register as SLOT_IDS + 10 * rank + slot,
    // on both peers (this one's for the local player, the peer's copy for
    // the remote one), so a gun or cap worn by one rides the same slot on
    // the other's machine.
    let mounts = shared_mounts()
    let SLOT_IDS = 1000
    local.share_equipment(mounts, SLOT_IDS + 10 * rank)
    let armory = radio_tower_armory(layout, socket, rank, stock, health, rocket_splash, raiders, mounts)
    armory.root
    // By the spawn, at the centre's south edge facing it: a cabinet of
    // silver rounds only (one on each thigh to fly), restocking.
    let spawn_cabinet_at = [-3.0, 0.0, -layout.center_size[1] / 2.0 + 0.4 + spawn_z]
    let spawn_cabinet = sta_ammo_cabinet("radio_spawn_sta_silver", { shelves = 3 fast = true
        restock_seconds = 300.0 beats_per_second = 2.0 })
    let spawn_rockets = T.position(spawn_cabinet_at[0], spawn_cabinet_at[1], spawn_cabinet_at[2]) {
        name = "radio_spawn_rocket_cabinet"
        LOD.hysteresis(1.0) {
            spawn_cabinet
            LOD.level(EQUIPMENT_HIDE) {}
        }
    }
    exterior.attach(spawn_rockets)
    // A graduation cap on top of that cabinet, to wear on the head's slot;
    // shared, so the other player sees it carried and worn.
    let cap_grab = shared_grabbable({ socket = socket name = "radio.graduation_cap.grip"
        target = graduation_cap("radio_graduation_cap") rank = rank mounts = mounts })
    let cap_spot = T.position(spawn_cabinet_at[0] + 0.25, spawn_cabinet_at[1] + 1.54, spawn_cabinet_at[2]) {
        name = "radio_spawn_graduation_cap"
        cap_grab.root
    }
    exterior.attach(cap_spot)
    let pointers = []
    if use_desktop { pointers.push(query("[name='local_desktop_pointer']")) }
    if use_xr {
        pointers.push(query("#local_left_pointer"))
        pointers.push(query("#local_right_pointer"))
    }
    for pointer in pointers {
        armory.bind_pointer(pointer)
        cap_grab.bind_pointer(pointer)
    }
    // The truck's machine gun, while one is on its bed, and guns taken off
    // downed raiders: triggers (Space on desktop) reach them from a hand.
    let turret_state = { current = null }
    ship_input_controller(false, armory.grips, armory.pistols, fn(kind, event) {
        if turret_state.current { turret_state.current.ship_input(kind, event) }
        // Guns taken off downed raiders.
        if raiders.group { raiders.group.forward_input(kind, event) }
    })
    let xr_gamepad = query("#local_xr_locomotion")

    let station = radio_tower_station({ player = local socket = socket host = host rank = rank morning = morning simple = simple exterior = exterior
        raider_targets = fn() { if raiders.group { return raiders.group.targets() } return [] }
        on_turret_hit_ray = fn(hit) { if raiders.group { raiders.group.pistol_hit(hit) } }
        on_local_shot = fn() { health.local_hit(0.4) }
        exterior_visible = fn(visible) {
            exterior.set_rendered(visible)
            armory.set_cabinets_visible(visible)
            if morning && visible { ambient.set_rgb(0.26, 0.27, 0.33) }
            else { ambient.set_rgb(0.12, 0.12, 0.24) }
        }
        // The roof camera's view while you're shut in: the outside drawn,
        // the indoor lighting kept.
        exterior_drawn = fn(drawn) { exterior.set_rendered(drawn) }
        // The roof turret's silver rockets: raiders and the local player, as
        // its switches allow.
        on_turret_rocket = fn(point, turret) {
            if turret.attack_raiders && raiders.group { raiders.group.rocket_splash(point) }
            if turret.attack_players {
                let at = local.head.world_trs().translation
                let dx = at[0] - point[0]
                let dy = at[1] - point[1]
                let dz = at[2] - point[2]
                if dx * dx + dy * dy + dz * dz <= 9.0 { health.local_hit(6.0) }
            }
        }
        bind_item = fn(item) {
            if use_desktop { item.bind_pointer(query("#local_desktop_pointer")) }
            if use_xr {
                item.bind_pointer(query("#local_left_pointer"))
                item.bind_pointer(query("#local_right_pointer"))
            }
        }
    })
    station.security_room_extras.attach(armory.security_rack)
    // Flying over either train line (between its chevrons) cools leg rockets.
    if xr_gamepad { require_leg_rockets_for_flight(local.root, xr_gamepad, local.health, station.rail_recharge) }
    // Shield power-ups (as the Subway Station's): blue by the spawn, by each
    // armory and at the outdoor halt, yellow on the roofs block; click one to
    // use it. The other player sees it and their copy of your shield follows.
    let ring = layout.ring
    let shield_spots = [[1.5, 0.24, -layout.center_size[1] / 2.0 + 0.8 + spawn_z]]
    if !simple { shield_spots.push([ring[3].x - 2.5, ring[3].top + 0.24, -3.0]) }
    shield_spots.push([ring[0].x + 2.5, ring[0].top + 0.24, 3.5 + spawn_z])
    let lowrise_rockets = null
    if station.road {
        let spot = station.road.halt_spot
        shield_spots.push([spot[0], spot[1] + 0.24, spot[2]])
    }
    if !simple { shield_spots.push([ring[1].x, ring[1].top + 0.24, ring[1].z]) }
    if station.road {
        // The low-rises' weapon cabinet: on the side street's plot at its
        // north end by the main road, between the street and the first
        // block's front, facing the street (+x). Simple has no side street:
        // on the crossing's unfinished south arm instead, by its west edge.
        let street = station.road.side_street
        let j = street.junction
        let lowrise_at = [j[0] - 4.3, j[1], j[2] - street.road_half - 2.85]
        if simple { lowrise_at = [j[0] - street.road_half + 0.8, j[1], j[2] - street.road_half - 6.0] }
        lowrise_rockets = radio_tower_rocket_cabinet("radio_lowrise_rocket_cabinet", lowrise_at, Math.pi / 2.0, EQUIPMENT_HIDE)
        exterior.attach(lowrise_rockets.root)
        for spot in armory.spots {
            if spot.side == "lowrise" {
                spot.root.update_transform([lowrise_at[0], lowrise_at[1], lowrise_at[2] + 1.35])
            }
        }
    }
    let remote_shield_anchor = T { name = "radio_remote_shield_anchor" }
    let remote_shield_parking = T { name = "radio_remote_shield_parking" remote_shield_anchor }
    remote_shield_parking
    let shields = arena_shields(socket, rank, mounts, local,
        { root = remote_shield_anchor shield_mount = remote_shield_anchor }, shield_spots, health.can_fire)
    exterior.attach(shields.root)
    health.bind_shields(shields)
    station.train.on_front_strike(fn() { return local.root.world_trs().translation }, health.kill_local)
    if use_xr {
        on_global("XrButtonDown", fn(event) {
            if event.control == "ButtonY" && (!station.headset || !station.headset.viewing()) { local.toggle_camera_view() }
        })
    }

    let visibility = { indoors = false remote = null remote_head = null remote_drawn = true }
    let fleet = null
    let train_impacts = null
    fn visible_at(point: vec3) -> bool { return !station.indoors() || station.outside_view() || station.contains(point) }
    if simple && station.road {
        // Across the road from the station: two tile plinths (tile_plinths,
        // 15 m units) for buildings later, their grass tops at the road's
        // height at their middles, their north faces along its south edge.
        // West, by the crossing: 2x1x1 with a 1x1x1 block on its west half;
        // then 2x1x2.
        let road = station.road
        let edge = road.side_street.junction[2] - road.side_street.road_half - 0.3
        exterior.attach(tile_plinths("radio_morning_plinths", [
            { corner = [-94.0, road.surface_y(-79.0), edge - 15.0] blocks = [[0, -1, 0, 2, 1, 1], [0, 0, 0, 1, 1, 1]] },
            { corner = [-58.0, road.surface_y(-43.0), edge - 30.0] blocks = [[0, -1, 0, 2, 1, 2]] },
        ]))
    }
    if station.road {
        let road = station.road
        let park = road.parking
        // Each truck spawns with a machine-gun turret on the back of its bed,
        // facing out over the tailgate (in the cargo frame the bed floor is
        // 0.04 below the origin), as Sakura Simpler's plasma turret.
        fn truck_cargo(vehicle_id: str) -> any {
            let turret = mountable_turret("radio_truck_turret", {
                socket = socket channel = vehicle_id + ".turret" separate_footing = true gun = "machine"
                left_pointer = "#local_left_pointer" right_pointer = "#local_right_pointer" user = "#local_avatar"
                can_fire = health.can_fire
                on_hit = fn(hit) {
                    health.pistol_hit(hit)
                    if raiders.group { raiders.group.pistol_hit(hit) }
                }
            })
            turret_state.current = turret
            let turret_root = turret.root
            let turret_footing = turret.footing
            // Bind with let: a component written inline in a table stays unbuilt.
            let cargo = T {
                name = "radio_truck_cargo"
                T.position(0.0, -0.04, 0.52).rotation(0.0, Math.pi, 0.0) { turret_root }
            }
            let footing = T.position(0.0, -0.04, 0.52).rotation(0.0, Math.pi, 0.0) { turret_footing }
            return { root = cargo footing = footing connect = turret.connect disconnect = turret.disconnect turret_npc = turret.npc }
        }
        // MITTENS_TRUCK_TURRET=0 leaves the turret off (to tell whether it's
        // behind a truck or bed problem).
        let cargo_builder = truck_cargo
        if Env.get("MITTENS_TRUCK_TURRET") == "0" {
            cargo_builder = null
            print("[" + scene_name + "] MITTENS_TRUCK_TURRET=0: the truck has no turret")
        }
        fleet = sakura_pickup_fleet(socket, rank, null, park[1], true, null, {
            slots = [{ x = park[0] y = park[1] z = park[2] yaw = Math.pi / 2.0 color = [0.87, 0.76, 0.51] }]
            bed_cargo = cargo_builder
        })
        fleet.root
        train_impacts = train_vehicle_impact(station.train, fleet, socket, "radio.train")
        fn remote_head() -> any {
            if visibility.remote_head { return visibility.remote_head.world_trs().translation }
            return null
        }
        // Outside, raiders walk flat ground only: the centre, the apron to
        // the road and the pickup deck, where they spawn, the silver cabinet by the spawn and the
        // road's start are. The ring blocks' sloped trusses are for players.
        let center = [-layout.center_size[0] / 2.0, layout.center_size[0] / 2.0,
            -layout.center_size[1] / 2.0 + spawn_z, layout.center_size[1] / 2.0 + spawn_z]
        // Where the pickup deck meets the centre: the middle of their shared edge.
        let joint = [(Math.max(center[0], road.deck[0]) + Math.min(center[1], road.deck[1])) / 2.0, 0.0,
            (center[3] + road.deck[2]) / 2.0]
        let ground = radio_tower_paths([center, road.deck, road.apron], 0.0, [joint])
        let rocket_cabinets = [{ root = spawn_cabinet label = "radio_spawn_sta_silver"
            approach = [spawn_cabinet_at[0], 0.0, spawn_cabinet_at[2] + 0.9] }, station.silo_rocket_supply]
        if lowrise_rockets {
            rocket_cabinets.push({ root = lowrise_rockets.stock label = lowrise_rockets.label
                approach = lowrise_rockets.approach local_reach = 2.2 })
        }
        let rocket_supply = mitten_rocket_supply(rocket_cabinets, ground)
        raiders.group = subway_mitten_raiders({ layout = station.layout control = station.control player = local host = host
            socket = socket spawn_spots = road.spawns march_frame = station.march_frame road = road pickups = fleet mitten_truck = 0
            rocket_supply = rocket_supply resupply_before_combat = true
            breach_impacts = raider_rocket_impacts
            rocket_gunner = { impacts = raider_rocket_impacts }
            // They walk (or drive) to the outdoor halt and ride the train in.
            train = station.train halt = { approach = road.approach waits = road.waits inside = station.contains }
            console_approaches = station.consoles visible_at = visible_at remote_head = remote_head respawn_seconds = RAIDER_RESPAWN_SECONDS
            ragdoll_deaths = ragdoll_deaths
            hostiles = fn() {
                let targets = [{ point = local.head_target().world_trs().translation kind = "local" alive = health.alive }]
                let remote = remote_head()
                if remote { targets.push({ point = remote kind = "remote" alive = health.remote_alive }) }
                return targets
            }
            on_player_hit = health.local_hit on_remote_hit = health.remote_hit
            on_local_landed_shot = local_landed_shot })
        let raider_root = raiders.group.root
        raider_root
        // MITTENS_PROFILE=1: benchmarks/perf-<time>.mms around 3 coming out.
        radio_tower_benchmark({
            raiders = fn() { return len(raiders.group.positions()) }
            room = station.room
            viewing = fn() { return station.headset != null && station.headset.viewing() }
            position = fn() { return local.head_target().world_trs().translation }
        })
    }
    let grip_drawn = []
    for grip in armory.grips { grip_drawn.push(true) }
    let players = peer_players({
        net = net socket = socket remote_port = remote_port local = local use_xr = use_xr use_desktop = use_desktop
        remote_avatar = "mitten" remote_spawn = peer_spawn blend_root = true remote_shield_mount = true voice = true
        on_status = fn(text) { print("[" + scene_name + "] " + text) }
        on_remote = fn(remote) {
            remote.share_equipment(mounts, SLOT_IDS + 10 * (3 - rank))
            health.bind(local.health, remote.health, remote.hit_zone)
            remote.shield_mount.attach(remote_shield_anchor)
            remote_shield_anchor.trs({ translation = [0.0, 0.0, 0.0] rotation_quat_xyzw = [0.0, 0.0, 0.0, 1.0] scale = [1.0, 1.0, 1.0] })
            visibility.remote = remote.root
            visibility.remote_head = remote.head
            visibility.remote_drawn = true
        }
        on_remote_removed = fn() {
            // Keep the anchor: worn shields hold it.
            remote_shield_parking.attach(remote_shield_anchor)
            health.bind(local.health, blank, null)
            visibility.remote = null
            visibility.remote_head = null
        }
        on_connect = fn(group, address) {
            health.connect(group, address)
            armory.connect(group, address)
            cap_grab.connect(group, address)
            shields.connect(group, address)
            station.connect(group, address)
            if fleet {
                fleet.connect(group, address)
                raiders.group.connect(group, address)
                train_impacts.connect(group, address)
                raider_rocket_impacts.connect(group, address)
            }
        }
        on_disconnect = fn() {
            health.disconnect()
            armory.disconnect()
            cap_grab.disconnect()
            shields.disconnect()
            station.disconnect()
            if fleet {
                fleet.disconnect()
                raiders.group.disconnect()
                train_impacts.disconnect()
                raider_rocket_impacts.disconnect()
            }
        }
    })
    players.root
    on_global("FrameTick", fn(event) {
        players.tick(event.dt_sec)
        stock.tick(event.dt_sec)
        if fleet { fleet.tick(event.dt_sec) fleet.update_visibility(visible_at) }
        let indoors = station.indoors()
        if indoors || visibility.indoors {
            // Dropped weapons can stay parented to their racks. Use their live
            // positions so a weapon brought into the station keeps drawing.
            for i in range(len(armory.grips)) {
                let grip = armory.grips[i]
                let draw = !indoors || station.contains(grip.world_trs().translation)
                if draw != grip_drawn[i] { grip_drawn[i] = draw grip.set_rendered(draw) }
            }
            if visibility.remote {
                let draw = !indoors || station.contains(visibility.remote.world_trs().translation)
                if draw != visibility.remote_drawn {
                    visibility.remote_drawn = draw
                    visibility.remote.set_rendered(draw)
                }
            }
        }
        visibility.indoors = indoors
    })

    // The dock's Editor item: the editor settings panel and an active editor
    // only while open. Then the platforms, trusses, pond basin and truck frame
    // get click targets (editor_groups.mms); a gizmo move on one is recorded
    // for the editor's scene patch. Closing removes all of it.
    let edit_groups = pond.groups
    let edit_state = { truck = false }
    let editor_item = { id = "editor" label = "Editor" root_name = "radio_tower_editor"
        position = [0.6, 2.3, -2.2]
        build = fn() {
            // The parked truck's slot frame (moving it moves where it spawns).
            let truck = query("#sakura_twilight_pickup")
            if truck && !edit_state.truck {
                edit_state.truck = true
                edit_groups.push({ root = truck marker = true edit_box = [[0.0, 1.0, 0.0], [2.1, 1.9, 5.0]] })
            }
            set_group_editing(edit_groups, true)
            let ui = EditorUI.panels([{ panel = "settings" }])
            let editor = Editor.active()
            return T { name = "radio_tower_editor" ui editor }
        }
        close = fn() {
            set_group_editing(edit_groups, false)
            // The editor's shared gizmo stays on the last selection otherwise;
            // the next open makes a new one.
            let gizmo = query("#editor_transform_gizmo")
            if gizmo { gizmo.remove_subtree() }
        } }
    let panels = player_dock({
        prefix = "radio_tower" at = spawn yaw = Math.pi / 2.0 local = local use_xr = use_xr use_desktop = use_desktop
        extra_items = [editor_item]
        choices = [{ id = "mitten" label = "Mitten" }, { id = "lumae" label = "Lumae" },
            { id = "miku" label = "Miku" }, { id = "succubus" label = "Succubus" }]
    })
    exterior.attach(panels.root)
}
