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
//   turrets' damage: rockets that hit a camera (damage_camera, counted by
//     the host). Two put it out of order for repair_seconds (disarmed,
//     drooping), after which it's repaired and its damage forgotten; if it
//     takes eight more meanwhile (ten in all) it's broken for good. Both
//     reach the other player in the snapshot;
//   covers: each desk's attack switch cover (attack_switch.mms), open or
//     shut, by monitor;
//   attack_players: the attack switch, which only flips while that desk's
//     cover is open: off (the default), armed turrets shoot only raiders;
//     on, players too.
//
// The host decides: it runs the door timers and applies every change; the
// other player sends its presses to the host (repeated until acknowledged)
// and applies the host's state (sent five times a second and on every
// change). Whoever looks through a camera with the scope sends its aim.
// Alone, a player is its own host.
//
// options: socket, host, doors ([{ timed }]), cameras (count), monitors
// (count), door_seconds (30), max_mittens (4), repair_seconds (30).
// Returns { root (attach it), state, press_door(i), toggle_armed(c),
// toggle_scanning(c), select(m, c), capture(c), add_mitten(),
// remove_mitten(), toggle_cover(m), toggle_attack(m) (m's cover must be
// open), steer(c, on, yaw, pitch), damage_camera(c, rockets)
// (the host counts it; elsewhere it does nothing, as the host sees the same
// explosions),
// listen(fn(kind, index)) -> handle with remove(), connect(group, address),
// disconnect(), tick(dt) }. Listeners hear "door", "turret", "monitor",
// "capture", "aim", "mittens", "camera_status" (out of order or broken
// changed), "cover" (by monitor) and "attack" (0) with the index that changed.
let MAX_CAMERAS = 4
let MAX_MONITORS = 3
// Rockets that put a camera out of order, and in all that break it.
let OUT_OF_ORDER_ROCKETS = 2.0
let BROKEN_ROCKETS = 10.0

let POWERS = [1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0, 128.0]
fn bit(mask, i) { return Math.floor(mask / POWERS[i]) % 2 == 1 }

export fn subway_control_state(options) {
    let door_seconds = 30.0
    if options["door_seconds"] != null { door_seconds = options.door_seconds }
    let door_specs = options.doors
    let max_mittens = 4
    if options["max_mittens"] != null { max_mittens = options.max_mittens }
    let repair_seconds = 30.0
    if options["repair_seconds"] != null { repair_seconds = options.repair_seconds }
    let state = { doors = [] turrets = [] monitors = [] captures = [] mittens = 0 max_mittens = max_mittens
        covers = [] attack_players = false }
    for spec in door_specs { state.doors.push({ shut = false waiting = false timed = spec.timed }) }
    for c in range(options.cameras) {
        state.turrets.push({ armed = false scanning = false manual = false yaw = 0.0 pitch = 0.0
            damage = 0.0 offline = false broken = false })
        state.captures.push(0)
    }
    for m in range(options.monitors) {
        state.monitors.push(m % options.cameras)
        state.covers.push({ open = false })
    }

    // Listeners by slot; a removed one leaves its slot empty.
    let listeners = []
    fn notify(kind, index) {
        for callback in listeners { if callback { callback(kind, index) } }
    }
    fn listen(callback) {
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
        m0: f32, m1: f32, m2: f32, c0: f32, c1: f32, c2: f32, c3: f32, mittens: f32,
        offline: f32, broken: f32, covers: f32, attack: f32
    }
    let request_kind = { seq: f32, kind: f32, a: f32, b: f32 }
    let aim_kind = { camera: f32, manual: f32, yaw: f32, pitch: f32 }
    fn deciding() { return net.host || !net.connected }

    // Door timers (the deciding side): shut for door_seconds, then a wait.
    let events = T { name = "subway_control_events" }
    let timers = []
    fn door_timer(i, phase) {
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
                turret.damage = 0.0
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

    // What each press does, on the deciding side.
    fn apply_press(kind, a, b) {
        if kind == 1 {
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
        if kind == 9 && a < len(state.covers) && state.covers[a].open {
            state.attack_players = !state.attack_players
            notify("attack", 0)
        }
        net.urgent = true
    }
    // A rocket's worth of damage (or a fraction) to camera c; the host counts.
    fn damage_camera(c, rockets) {
        if !deciding() || c >= len(state.turrets) { return }
        let turret = state.turrets[c]
        if turret.broken { return }
        turret.damage = turret.damage + rockets
        if turret.damage >= BROKEN_ROCKETS {
            turret.broken = true
            turret.offline = true
            repairs[c].pause()
            net.urgent = true
            notify("camera_status", c)
        } else if !turret.offline && turret.damage >= OUT_OF_ORDER_ROCKETS {
            turret.offline = true
            repairs[c].play()
            net.urgent = true
            notify("camera_status", c)
        }
    }
    fn press(kind, a, b) {
        if deciding() {
            apply_press(kind, a, b)
            return
        }
        net.seq = net.seq + 1
        net.pending.push({ seq = net.seq kind = kind a = a b = b })
        net.urgent = true
    }

    fn mask(values, field) {
        let total = 0.0
        for i in range(len(values)) { if values[i][field] { total = total + POWERS[i] } }
        return total
    }
    fn send_snapshot() {
        if !net.out || !net.out.ready() { return }
        let attack_value = 0.0
        if state.attack_players { attack_value = 1.0 }
        net.sent_seq = net.sent_seq + 1
        let m = [0.0, 0.0, 0.0]
        for i in range(len(state.monitors)) { if i < MAX_MONITORS { m[i] = state.monitors[i] } }
        let c = [0.0, 0.0, 0.0, 0.0]
        for i in range(len(state.captures)) { if i < MAX_CAMERAS { c[i] = state.captures[i] } }
        net.out.write({
            seq = net.sent_seq ack = net.last_request
            doors_shut = mask(state.doors, "shut") doors_waiting = mask(state.doors, "waiting")
            armed = mask(state.turrets, "armed") scanning = mask(state.turrets, "scanning")
            m0 = m[0] m1 = m[1] m2 = m[2] c0 = c[0] c1 = c[1] c2 = c[2] c3 = c[3] mittens = state.mittens
            offline = mask(state.turrets, "offline") broken = mask(state.turrets, "broken")
            covers = mask(state.covers, "open") attack = attack_value
        })
    }
    fn apply_snapshot(value) {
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
            if offline != turret.offline || broken != turret.broken {
                turret.offline = offline
                turret.broken = broken
                notify("camera_status", i)
            }
        }
        let m = [value.m0, value.m1, value.m2]
        for i in range(len(state.monitors)) {
            if i < MAX_MONITORS && m[i] != state.monitors[i] {
                state.monitors[i] = m[i]
                notify("monitor", i)
            }
        }
        let c = [value.c0, value.c1, value.c2, value.c3]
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
        let attack = value.attack > 0.5
        if attack != state.attack_players {
            state.attack_players = attack
            notify("attack", 0)
        }
        // Drop the presses the host has.
        let still = []
        for request in net.pending { if request.seq > value.ack { still.push(request) } }
        net.pending = still
    }

    fn connect(group, address) {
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
    fn steer(c, on, yaw, pitch) {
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
    fn tick(dt) {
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
        press_door = fn(i) { press(1, i, 0) }
        toggle_armed = fn(c) { press(2, c, 0) }
        toggle_scanning = fn(c) { press(3, c, 0) }
        select = fn(m, c) { press(4, m, c) }
        capture = fn(c) { press(5, c, 0) }
        add_mitten = fn() { press(6, 0, 0) }
        remove_mitten = fn() { press(7, 0, 0) }
        toggle_cover = fn(m) { press(8, m, 0) }
        toggle_attack = fn(m) { press(9, m, 0) }
        steer = steer
        damage_camera = damage_camera
    }
}
