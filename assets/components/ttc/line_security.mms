import { control_room } from "../control_room/control_room.mms"
import { surveillance_camera } from "../control_room/surveillance_camera.mms"
import { subway_dark_surface } from "../towns/subway_loop_terrain.mms"
import { shared_grabbable } from "../network/shared_grabbable.mms"
import { hall_concrete, hall_sign, HALL_CONCRETE, HALL_CEILING } from "./hall_parts.mms"

// Line 1's security: seven pistol turrets, one on the east platform's ceiling
// at each of TURRET_STATIONS (Bloor-Yonge, Wellesley, College and King), two on the upper
// platform up Bloor-Yonge's stairs and one just outside the security room,
// over its blast door; and the security room at the end of the
// corridor up there (upper_wing.mms), with five monitors: they start on the turrets
// nearest the room, and each can show any. A monitor's keyboard
// captures a picture, changes camera, arms its turret and turns scanning on
// and off; the covered red switch beside it lets the turret shoot players
// and the paw button raider Mittens. Two more paws at the desk's right end
// send a raider Mitten and take one away, from here only. The wired headset looks through them.
// Both blast doors, the corridor's and the silo's (security_depths.mms), shut
// and open only from buttons in here: shut out, you need rockets, or the
// crawl-through vents by the boiler room.
//
// options: name, line (ttc_line_1's result), player (make_rooftop_player's
// result, its locomotion attached), control (subway_control_state with
// seven cameras, five monitors and two doors: the
// corridor's, and the silo's (shut = true: it starts shut)),
// extra_targets (optional: fn() -> more target entries, { point, kind
// ("npc" for a raider), alive() }), on_local_shot (optional: a shot landed
// on you), socket and rank (the vents' grates move for both players),
// bind_item (optional: fn(item), a grate's shared_grabbable, to bind the local
// pointers), on_turret_hit (optional: fn(hit, turret), a turret's hit that may hurt
// raiders; turret is the attacker entry raiders hold it against: { kind,
// index, at(), alive() }).
// Returns { room (the control_room), cameras, security_room (its Room),
// connect(group, address), disconnect(),
// dispose() }.
type LineSecurityOptions = {
    name: str
    line: any
    player: any
    control: any
    extra_targets?: any
    on_local_shot?: any
    on_turret_hit?: any
    socket: any
    rank: f32
    bind_item?: any
}
export let TURRET_STATIONS: any = ["bloor_yonge", "wellesley", "college", "king"]
// A room stays drawn this long for a capture.
let CAPTURE_HOLD = 5.0
let WATCH_SECONDS = 0.2
// From the platform's back wall, and from its +Z end.
let TURRET_INSET = 1.5
let TURRET_FROM_END = 3.0
let OPEN_COLOR = [0.25, 0.80, 0.35, 1.0]
let SHUT_COLOR = [0.90, 0.18, 0.14, 1.0]

export fn line_security(options: LineSecurityOptions) -> any {
    let name = options.name
    let line = options.line
    let graph = line.graph
    let control = options.control
    let player = options.player
    // Where the turrets are, nearest the security room first (the monitors
    // start on the first five; Camera steps to the rest): { id, label, room, turret
    // ({ at, yaw, pitch, arm }, in the room's frame) }.
    let posts = []
    let upstairs = line.security.platform_turrets
    for i in range(len(upstairs)) {
        posts.push({ id = "upper_" + (i + 1) label = "Upper platform " + (i + 1) room = line.security.platform_room turret = upstairs[i] })
    }
    posts.push({ id = "security_door" label = "Security door" room = line.security.hallway_room turret = line.security.turret })
    for id in TURRET_STATIONS {
        for stop in line.stops {
            if stop.id != id { continue }
            // At the +Z end, looking back along the whole platform.
            posts.push({ id = id label = stop.label room = stop.room turret = {
                at = [stop.platform_wall - TURRET_INSET, stop.platform_ceiling, stop.platform_half - TURRET_FROM_END]
                yaw = 0.0 pitch = -0.2 arm = 0.0 } })
        }
    }

    let cameras = []
    // Who the turrets may notice, with their rooms: looked up once for all
    // of them. Each machine's turrets watch its own player.
    let watch = { entries = [] wait = 0.0 }
    let watch_tick = on(world, "FrameTick", fn(event) {
        watch.wait = watch.wait - event.dt_sec
        if watch.wait > 0.0 { return }
        watch.wait = WATCH_SECONDS
        Profile.begin("line_security.watch")
        let entries = [{ point = player.head_target().world_trs().translation kind = "local" room = null }]
        if options["extra_targets"] { for entry in options.extra_targets() { entries.push(entry) } }
        for entry in entries { entry.room = graph.locate(entry.point) }
        watch.entries = entries
        // A turret runs only while its room is drawn (you're near, or its
        // picture or the headset wants it) or someone is in it.
        for i in range(len(cameras)) {
            let room = posts[i].room
            let awake = graph.loaded(room)
            for entry in entries { if entry.room == room { awake = true } }
            cameras[i].set_awake(awake)
        }
        Profile.end("line_security.watch")
    })

    let rooms = { security = null control_room = null }
    fn add_turret(index: f32, post: any) {
        let mounted = { camera = null }
        let entry = { kind = "turret" index = index
            at = fn() -> vec3 { return mounted.camera.eye.world_trs().translation }
            alive = fn() -> bool { return mounted.camera.alive() } }
        let camera = surveillance_camera({
            name = name + "_turret_" + post.id label = post.label yaw = 0.0 pitch = post.turret.pitch gun = "pistol"
            targets = fn() { return watch.entries }
            in_area = fn(entry) { return entry.room == post.room }
            hostile = fn(entry) {
                let turret = control.state.turrets[index]
                if entry.kind == "local" { return turret.attack_players }
                return turret.attack_raiders
            }
            on_shot = fn(entry) { if entry.kind == "local" && options["on_local_shot"] { options.on_local_shot() } }
            on_hit = fn(hit) {
                if control.state.turrets[index].attack_raiders && options["on_turret_hit"] { options.on_turret_hit(hit, entry) }
            }
            // Someone in sight: a picture now and every 2 s, while the
            // monitors could be seen.
            on_sighting = fn() {
                if !rooms.control_room || !graph.loaded(rooms.security) { return }
                graph.hold(post.room, CAPTURE_HOLD)
                rooms.control_room.capture(index)
            }
            on_stun = fn() { control.stun_camera(index) }
            on_destroy = fn(ammo) { control.destroy_camera(index, ammo) }
        })
        mounted.camera = camera
        // Drawn with its room.
        let at = post.turret.at
        let spot = T.position(at[0], at[1], at[2]).rotation(0.0, post.turret.yaw, 0.0) { camera.root }
        if post.turret.arm > 0.0 {
            // On a bracket from the wall behind it instead of a ceiling.
            let arm = post.turret.arm
            let bracket = T.position(0.0, 0.02, arm / 2.0 - 0.03).scale(0.08, 0.04, arm + 0.06) {
                R.cube() { C.rgba(0.30, 0.31, 0.33, 1.0) }
            }
            spot.attach(bracket)
        }
        post.room.attach(spot)
        cameras.push(camera)
    }
    for i in range(len(posts)) { add_turret(i, posts[i]) }

    // Before the control room listens: a capture draws its room first.
    let capture_watch = control.listen(fn(kind, index) {
        if kind == "capture" && index < len(posts) { graph.hold(posts[index].room, CAPTURE_HOLD) }
    })

    let place = line.security.room
    let depths = line.security.depths
    let hw = place.width / 2.0
    let hd = place.depth / 2.0
    let scope = null
    let view = player.xr_camera()
    let rider = query("#local_xr_rider")
    if view {
        scope = { head = player.head head_target = player.head_target left = player.left right = player.right
            player_view = player.xr_camera rider = rider camera_view = player.camera_view
            on_view = fn(index) {
                if index >= 0 && index < len(posts) { graph.view_from(posts[index].room) } else { graph.view_from(null) }
            } }
    }
    let room = control_room({
        name = name + "_room" cameras = cameras width = place.width depth = place.depth height = place.height
        material = subway_dark_surface() surface = hall_concrete()
        wall_color = HALL_CONCRETE ceiling_color = HALL_CEILING floor_color = HALL_CONCRETE
        scope = scope control = control mitten_spawner = true right_door = depths.side_door
        left_vent = depths.left_vent
        // Three along the back wall and one each side of the doorway make five;
        // the left-hand wall, with the vent, stays clear.
        extra_stations = [
            // Clear of the frame the blast door slides into.
            { position = [(0.7 + hw) / 2.0, hd - 0.2] yaw = Math.pi },
            { position = [-(0.7 + hw) / 2.0, hd] yaw = Math.pi }
        ]
    })
    let room_root = T.position(place.at[0], place.at[1], place.at[2]).rotation(0.0, place.yaw, 0.0) { room.root }
    let contents = T { name = name + "_security" room_root }

    // The blast doors follow the shared control state's: the corridor's,
    // then the silo's.
    let doors = [line.security.door, depths.door]
    let lamps = [[], []]
    fn button(index: f32, spec: any) -> any {
        let cap = R.cube() {
            C.rgba(OPEN_COLOR[0], OPEN_COLOR[1], OPEN_COLOR[2], 1.0)
            Raycastable.click_only() { interaction_priority(180) }
        }
        lamps[index].push(cap)
        let press = T.position(0.0, 0.0, 0.03).scale(0.12, 0.12, 0.04) { cap }
        on(press, "Click", fn(event) { control.press_door(index) })
        return T.position(spec.at[0], spec.at[1], spec.at[2]).rotation(0.0, spec.yaw, 0.0) {
            T.scale(0.2, 0.2, 0.04) { R.cube() { C.rgba(0.15, 0.16, 0.18, 1.0) } }
            press
        }
    }
    let room_button = button(0, line.security.buttons.inside)
    let silo_button = button(1, depths.button)
    contents.attach(room_button)
    contents.attach(silo_button)
    let silo_at = depths.button.at
    let silo_sign = hall_sign("Silo", [silo_at[0] + 1.0, 2.75, silo_at[2]], 0.0, 0.16)
    contents.attach(silo_sign)
    fn apply_door(index: f32) {
        let shut = control.state.doors[index].shut
        let color = OPEN_COLOR
        if index == 1 { depths.set_silo_open(!shut) }
        if shut { doors[index].shut() color = SHUT_COLOR } else { doors[index].open() }
        for lamp in lamps[index] { lamp.set_color(color) }
    }
    for i in range(2) { apply_door(i) }
    let door_watch = control.listen(fn(kind, index) { if kind == "door" && index < 2 { apply_door(index) } })

    rooms.security = line.security.add_room("bloor_yonge_security", "Security", contents,
        [[place.at[0], place.at[1] + place.height / 2.0, place.at[2]], [hw, place.height / 2.0 + 0.2, hd], place.yaw])
    rooms.control_room = room
    graph.link(line.security.hallway_room, rooms.security)
    // The vents' grates: whoever pulls one off moves it for both players.
    let grates = []
    let grate_roots = []
    for i in range(len(depths.grates)) {
        let grate = shared_grabbable({ socket = options.socket rank = options.rank name = name + ".grate." + i target = depths.grates[i].target })
        if options["bind_item"] { options.bind_item(grate) }
        grates.push(grate)
        grate_roots.push(grate.root)
    }
    depths.link_security(rooms.security, grate_roots)
    room.set_active(false)
    let loaded_watch = on(rooms.security, "RoomLoaded", fn(event) { room.set_active(event.loaded) })

    fn connect(group: any, address: any) { for grate in grates { grate.connect(group, address) } }
    fn disconnect() { for grate in grates { grate.disconnect() } }
    fn dispose() {
        watch_tick.remove()
        capture_watch.remove()
        door_watch.remove()
        loaded_watch.remove()
        room.dispose()
        for door in doors { door.dispose() }
    }
    return { room = room cameras = cameras security_room = rooms.security connect = connect disconnect = disconnect dispose = dispose }
}
