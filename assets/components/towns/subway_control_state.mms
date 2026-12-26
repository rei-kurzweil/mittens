import { f32 } from "types"

// The Subway Station control room's shared state, kept apart from the
// security wing (which each player's machine builds and removes as they go in
// and out of the mountain) so it lives on whether the wing is loaded or not:
//   doors: shut, and (timed doors) waiting before they can shut again;
//   turrets: armed, scanning, and steered (manual) with their aim;
//   monitors: which camera each shows;
//   captures: a count per camera (each new one renders a capture locally);
//   mittens: how many NPC Mittens should be out (alive or waiting to
//     respawn), up to max_mittens;
//   turrets' damage: native hitboxes report stun or destruction to the
//     host. A stunned turret repairs after repair_seconds. Permanent
//     destruction and ammo detonations replicate with the snapshot;
//   covers: each desk's attack switch cover (attack_switch.mms), open or
//     shut, by monitor;
//   attack_players and attack_raiders: hostility flags per camera. The
//     red player switch requires the desk cover to be open.
//
// The host decides: it runs the door timers and applies every change; the
// other player sends its presses to the host (repeated until acknowledged)
// and applies the host's state (sent five times a second and on every
// change). Whoever looks through a camera with the scope sends its aim.
// Alone, a player is its own host.
//
// options: socket, host, doors ([{ timed, shut (optional: starts shut) }]), cameras (count), monitors
// (count), door_seconds (30), max_mittens (4), repair_seconds (30),
// security_door (1: the security room's door, by index, which rockets breach
// for good) and security_door_hits (10: how many it takes).
// Returns { root (attach it), state, press_door(i), toggle_armed(c),
// toggle_scanning(c), select(m, c), capture(c), add_mitten(),
// remove_mitten(), toggle_cover(m), toggle_attack(m) (m's cover must be
// open), steer(c, on, yaw, pitch), stun_camera(c), destroy_camera(c, ammo)
// (the host counts it; elsewhere it does nothing, as the host sees the same
// explosions),
// listen(fn(kind, index)) -> handle with remove(), connect(group, address),
// disconnect(), tick(dt) }. Listeners hear "door", "turret", "monitor",
// "capture", "aim", "mittens", "camera_status" (out of order or broken
// changed), "cover" (by monitor) and "attack" (by camera).
// The most a snapshot carries (its m and c fields).
let MAX_CAMERAS = 8
let MAX_MONITORS = 6
// Rockets that put a camera out of order, and in all that break it.

let POWERS = [1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0, 128.0]
fn bit(mask: f32, i: f32) -> bool { return Math.floor(mask / POWERS[i]) % 2 == 1 }

type SubwayControlStateOptions = {
    socket: any
    host: bool
    doors: any
    cameras: f32
    monitors: f32
    door_seconds?: f32   // default 30.0
    max_mittens?: f32   // default 4
    repair_seconds?: f32   // default 30.0
    security_door?: f32   // default 1
    security_door_hits?: f32   // default 10
}

export fn subway_control_state(options: SubwayControlStateOptions) -> any {
    let door_seconds = 30.0
    if options["door_seconds"] != null { door_seconds = options.door_seconds }
    let door_specs = options.doors
    let max_mittens = 4
    if options["max_mittens"] != null { max_mittens = options.max_mittens }
    let repair_seconds = 30.0
    if options["repair_seconds"] != null { repair_seconds = options.repair_seconds }
    let state = { doors = [] turrets = [] monitors = [] captures = [] mittens = 0 max_mittens = max_mittens
        covers = [] }
    for spec in door_specs { state.doors.push({ shut = spec["shut"] == true waiting = false timed = spec.timed }) }
    for c in range(options.cameras) {
        state.turrets.push({ armed = false scanning = false manual = false yaw = 0.0 pitch = 0.0
            offline = false broken = false ammo_destroyed = false attack_players = false attack_raiders = true })
        state.captures.push(0)
    }
    for m in range(options.monitors) {
        state.monitors.push(m % options.cameras)
        state.covers.push({ open = false })
    }

    // Listeners by slot; a removed one leaves its slot empty.
    let listeners = []
    fn notify(kind: str, index: f32) {
        for callback in listeners { if callback { callback(kind, index) } }
    }
    fn listen(callback: any) -> any {
        let slot = len(listeners)
        listeners.push(callback)
        return { remove = fn() { listeners[slot] = null } }
    }

    let net = {
        host = options.host out = null requests = null aim_out = null connected = false
        seq = 0 ack = 0 last_request = 0 pending = [] elapsed = 0.0 urgent = false
        sent_seq = 0 aim_elapsed = 0.0
    }
    let snapshot_kind = {
        seq: f32, ack: f32, doors_shut: f32, doors_waiting: f32, armed: f32, scanning: f32,
        m0: f32, m1: f32, m2: f32, m3: f32, m4: f32, m5: f32,
        c0: f32, c1: f32, c2: f32, c3: f32, c4: f32, c5: f32, c6: f32, c7: f32, mittens: f32,
        offline: f32, broken: f32, ammo_destroyed: f32, covers: f32, attack_players: f32, attack_raiders: f32
    }
    let request_kind = { seq: f32, kind: f32, a: f32, b: f32 }
    let aim_kind = { camera: f32, manual: f32, yaw: f32, pitch: f32 }
    fn deciding() -> bool { return net.host || !net.connected }

    // Door timers (the deciding side): shut for door_seconds, then a wait.
    let events = T { name = "subway_control_events" }
    let timers = []
    fn door_timer(i: f32, phase: str) -> any {
        return Animation.paused().length(door_seconds * 2.0) {
            Keyframe.at(0.0) {}
            Keyframe.at(door_seconds * 2.0) { emit_data(events, phase + i) }
        }
    }
    for i in range(len(door_specs)) {
        let shut_timer = door_timer(i, "DoorOpen")
        let wait_timer = door_timer(i, "DoorReady")
        events.attach(shut_timer)
        events.attach(wait_timer)
        timers.push({ shut = shut_timer wait = wait_timer })
    }
    // Camera repairs (the deciding side): out of order for repair_seconds.
    let repairs = []
    for c in range(options.cameras) {
        let repair = Animation.paused().length(repair_seconds * 2.0) {
            Keyframe.at(0.0) {}
            Keyframe.at(repair_seconds * 2.0) { emit_data(events, "CameraRepaired" + c) }
        }
        events.attach(repair)
        repairs.push(repair)
    }
    on(events, "DataEvent", fn(event) {
        for c in range(len(state.turrets)) {
            let turret = state.turrets[c]
            if event == "CameraRepaired" + c && turret.offline && !turret.broken {
                turret.offline = false
                net.urgent = true
                notify("camera_status", c)
            }
        }
        for i in range(len(state.doors)) {
            let door = state.doors[i]
            if event == "DoorOpen" + i && door.shut {
                door.shut = false
                door.waiting = true
                timers[i].wait.play()
                net.urgent = true
                notify("door", i)
            }
            if event == "DoorReady" + i && door.waiting {
                door.waiting = false
                net.urgent = true
                notify("door", i)
            }
        }
    })

    // Only the host counts impacts. The normal door snapshot and map
    // listeners carry the resulting open state to everyone.
    let security = { hits = 0 door = 1 most = 10 }
    if options["security_door"] != null { security.door = options.security_door }
    if options["security_door_hits"] != null { security.most = options.security_door_hits }
    fn security_door_shut() -> bool { return len(state.doors) > security.door && state.doors[security.door].shut }
    fn hit_security_door() {
        if !net.host || !security_door_shut() { return }
        security.hits = security.hits + 1
        if security.hits < security.most { return }
        state.doors[security.door].shut = false
        net.urgent = true
        notify("door", security.door)
    }

    // What each press does, on the deciding side.
    fn apply_press(kind: f32, a: f32, b: f32) {
        if kind == 1 {
            if a == security.door && security.hits >= security.most { return }
            let door = state.doors[a]
            if !door.timed {
                door.shut = !door.shut
            } else {
                if door.shut || door.waiting { return }
                door.shut = true
                timers[a].shut.play()
            }
            notify("door", a)
        }
        if kind == 2 {
            state.turrets[a].armed = !state.turrets[a].armed
            notify("turret", a)
        }
        if kind == 3 {
            state.turrets[a].scanning = !state.turrets[a].scanning
            notify("turret", a)
        }
        if kind == 4 {
            state.monitors[a] = b
            notify("monitor", a)
        }
        if kind == 5 {
            state.captures[a] = state.captures[a] + 1
            notify("capture", a)
        }
        if kind == 6 && state.mittens < state.max_mittens {
            state.mittens = state.mittens + 1
            notify("mittens", 0)
        }
        if kind == 7 && state.mittens > 0 {
            state.mittens = state.mittens - 1
            notify("mittens", 0)
        }
        if kind == 8 && a < len(state.covers) {
            state.covers[a].open = !state.covers[a].open
            notify("cover", a)
        }
        // The switch only flips under an open cover (checked here, where it's
        // decided, so a late press after the other player shut it does nothing).
        if (kind == 9 || kind == 10) && a >= 0 && a < len(state.monitors) && b >= 0 && b < len(state.turrets) {
            let turret = state.turrets[b]
            if kind == 9 && state.covers[a].open { turret.attack_players = !turret.attack_players }
            if kind == 10 { turret.attack_raiders = !turret.attack_raiders }
            notify("attack", b)
        }
        net.urgent = true
    }
    fn stun_camera(c: f32) {
        if !deciding() || c >= len(state.turrets) { return }
        let turret = state.turrets[c]
        if turret.offline { return }
        turret.offline = true
        repairs[c].play()
        net.urgent = true
        notify("camera_status", c)
    }
    fn raider_console_step(camera: f32, step: f32) {
        if !net.host || len(state.monitors) == 0 || camera >= len(state.turrets) { return }
        let desk = Math.min(camera, len(state.monitors) - 1)
        let turret = state.turrets[camera]
        if step == 0 {
            state.monitors[desk] = camera
            state.covers[desk].open = true
            turret.attack_players = true
            notify("monitor", desk)
            notify("cover", desk)
            notify("attack", camera)
        }
        if step == 1 {
            turret.attack_raiders = false
            notify("attack", camera)
        }
        if step == 2 {
            turret.scanning = true
            turret.manual = false
            notify("aim", camera)
            notify("turret", camera)
        }
        if step == 3 {
            turret.armed = true
            notify("turret", camera)
        }
        net.urgent = true
    }
    fn destroy_camera(c: f32, ammo: any) {
        if !deciding() || c >= len(state.turrets) { return }
        let turret = state.turrets[c]
        if turret.broken { return }
        turret.broken = true
        turret.offline = true
        turret.ammo_destroyed = ammo == true
        repairs[c].pause()
        net.urgent = true
        notify("camera_status", c)
    }
    fn press(kind: f32, a: f32, b: f32) {
        if deciding() {
            apply_press(kind, a, b)
            return
        }
        net.seq = net.seq + 1
        net.pending.push({ seq = net.seq kind = kind a = a b = b })
        net.urgent = true
    }

    fn mask(values: any, field: str) -> f32 {
        let total = 0.0
        for i in range(len(values)) { if values[i][field] { total = total + POWERS[i] } }
        return total
    }
    fn send_snapshot() {
        if !net.out || !net.out.ready() { return }
        net.sent_seq = net.sent_seq + 1
        let m = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
        for i in range(len(state.monitors)) { if i < MAX_MONITORS { m[i] = state.monitors[i] } }
        let c = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
        for i in range(len(state.captures)) { if i < MAX_CAMERAS { c[i] = state.captures[i] } }
        net.out.write({
            seq = net.sent_seq ack = net.last_request
            doors_shut = mask(state.doors, "shut") doors_waiting = mask(state.doors, "waiting")
            armed = mask(state.turrets, "armed") scanning = mask(state.turrets, "scanning")
            m0 = m[0] m1 = m[1] m2 = m[2] m3 = m[3] m4 = m[4] m5 = m[5]
            c0 = c[0] c1 = c[1] c2 = c[2] c3 = c[3] c4 = c[4] c5 = c[5] c6 = c[6] c7 = c[7] mittens = state.mittens
            offline = mask(state.turrets, "offline") broken = mask(state.turrets, "broken")
            ammo_destroyed = mask(state.turrets, "ammo_destroyed")
            covers = mask(state.covers, "open") attack_players = mask(state.turrets, "attack_players")
            attack_raiders = mask(state.turrets, "attack_raiders")
        })
    }
    fn apply_snapshot(value: any) {
        for i in range(len(state.doors)) {
            let door = state.doors[i]
            let shut = bit(value.doors_shut, i)
            let waiting = bit(value.doors_waiting, i)
            if shut != door.shut || waiting != door.waiting {
                door.shut = shut
                door.waiting = waiting
                notify("door", i)
            }
        }
        for i in range(len(state.turrets)) {
            let turret = state.turrets[i]
            let armed = bit(value.armed, i)
            let scanning = bit(value.scanning, i)
            if armed != turret.armed || scanning != turret.scanning {
                turret.armed = armed
                turret.scanning = scanning
                notify("turret", i)
            }
            let offline = bit(value.offline, i)
            let broken = bit(value.broken, i)
            let ammo_destroyed = bit(value.ammo_destroyed, i)
            if offline != turret.offline || broken != turret.broken || ammo_destroyed != turret.ammo_destroyed {
                turret.offline = offline
                turret.broken = broken
                turret.ammo_destroyed = ammo_destroyed
                notify("camera_status", i)
            }
        }
        let m = [value.m0, value.m1, value.m2, value.m3, value.m4, value.m5]
        for i in range(len(state.monitors)) {
            if i < MAX_MONITORS && m[i] != state.monitors[i] {
                state.monitors[i] = m[i]
                notify("monitor", i)
            }
        }
        let c = [value.c0, value.c1, value.c2, value.c3, value.c4, value.c5, value.c6, value.c7]
        for i in range(len(state.captures)) {
            if i < MAX_CAMERAS && c[i] > state.captures[i] {
                state.captures[i] = c[i]
                notify("capture", i)
            }
        }
        if value.mittens != state.mittens {
            state.mittens = value.mittens
            notify("mittens", 0)
        }
        for i in range(len(state.covers)) {
            let open = bit(value.covers, i)
            if open != state.covers[i].open {
                state.covers[i].open = open
                notify("cover", i)
            }
        }
        for i in range(len(state.turrets)) {
            let turret = state.turrets[i]
            let players = bit(value.attack_players, i)
            let raiders = bit(value.attack_raiders, i)
            if players != turret.attack_players || raiders != turret.attack_raiders {
                turret.attack_players = players
                turret.attack_raiders = raiders
                notify("attack", i)
            }
        }
        // Drop the presses the host has.
        let still = []
        for request in net.pending { if request.seq > value.ack { still.push(request) } }
        net.pending = still
    }

    fn connect(group: any, address: any) {
        net.connected = true
        net.pending = []
        if net.host {
            net.out = options.socket.publish("control.state").to(address).type(snapshot_kind)
            group.attach(net.out)
            let incoming = options.socket.subscribe("control.request").from(address).type(request_kind)
            group.attach(incoming)
            on(incoming, "UdpSample", fn(sample) {
                let value = sample.value
                if value.seq <= net.last_request { return }
                net.last_request = value.seq
                apply_press(value.kind, value.a, value.b)
            })
        } else {
            net.requests = options.socket.publish("control.request").to(address).type(request_kind)
            group.attach(net.requests)
            let incoming = options.socket.subscribe("control.state").from(address).type(snapshot_kind)
            group.attach(incoming)
            on(incoming, "UdpSample", fn(sample) { apply_snapshot(sample.value) })
        }
        net.aim_out = options.socket.publish("control.aim").to(address).type(aim_kind)
        group.attach(net.aim_out)
        let aims = options.socket.subscribe("control.aim").from(address).type(aim_kind)
        group.attach(aims)
        on(aims, "UdpSample", fn(sample) {
            let value = sample.value
            let turret = state.turrets[value.camera]
            if !turret { return }
            turret.manual = value.manual > 0.5
            turret.yaw = value.yaw
            turret.pitch = value.pitch
            notify("aim", value.camera)
        })
        net.urgent = true
    }
    fn disconnect() {
        net.connected = false
        net.out = null
        net.requests = null
        net.aim_out = null
        net.pending = []
        // The other player's steering ends with them.
        for i in range(len(state.turrets)) {
            if state.turrets[i].manual {
                state.turrets[i].manual = false
                notify("aim", i)
            }
        }
    }
    // Looking through camera c with the scope: on, and its aim while on.
    let steering = { camera = -1 yaw = 0.0 pitch = 0.0 dirty = false }
    fn steer(c: f32, on: bool, yaw: f32, pitch: f32) {
        if on {
            steering.camera = c
            steering.yaw = yaw
            steering.pitch = pitch
        } else if steering.camera == c {
            steering.camera = -1
        }
        steering.dirty = true
        if !on && net.aim_out && net.aim_out.ready() {
            net.aim_out.write({ camera = c manual = 0.0 yaw = yaw pitch = pitch })
        }
    }
    fn tick(dt: f32) {
        net.elapsed = net.elapsed + dt
        net.aim_elapsed = net.aim_elapsed + dt
        if net.aim_out && steering.camera >= 0 && net.aim_elapsed >= 0.05 && net.aim_out.ready() {
            net.aim_elapsed = 0.0
            net.aim_out.write({ camera = steering.camera manual = 1.0 yaw = steering.yaw pitch = steering.pitch })
        }
        if !net.urgent && net.elapsed < 0.2 { return }
        net.elapsed = 0.0
        net.urgent = false
        if net.host { send_snapshot() }
        if !net.host && net.requests && net.requests.ready() {
            for request in net.pending {
                net.requests.write({ seq = request.seq kind = request.kind a = request.a b = request.b })
            }
        }
    }
    let root = T { name = "subway_control_state" events }
    return {
        root = root state = state listen = listen connect = connect disconnect = disconnect tick = tick
        hit_security_door = hit_security_door security_door_shut = security_door_shut
        press_door = fn(i) { press(1, i, 0) }
        toggle_armed = fn(c) { press(2, c, 0) }
        toggle_scanning = fn(c) { press(3, c, 0) }
        select = fn(m, c) { press(4, m, c) }
        capture = fn(c) { press(5, c, 0) }
        add_mitten = fn() { press(6, 0, 0) }
        remove_mitten = fn() { press(7, 0, 0) }
        toggle_cover = fn(m) { press(8, m, 0) }
        toggle_attack = fn(m) { if m < len(state.monitors) { press(9, m, state.monitors[m]) } }
        toggle_raiders = fn(m) { if m < len(state.monitors) { press(10, m, state.monitors[m]) } }
        steer = steer
        stun_camera = stun_camera destroy_camera = destroy_camera raider_console_step = raider_console_step
    }
}
