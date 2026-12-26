import { monitor_static_material } from "../materials/monitor_static.mms"
import { anime_surface } from "../materials/anime_surface.mms"
import { fluorescent_light, cluster_light } from "../fluorescent_light.mms"
import { lcd_computer_monitor } from "./lcd_computer_monitor.mms"
import { computer_keyboard } from "./computer_keyboard.mms"
import { rolling_stool } from "./rolling_stool.mms"
import { remote_headset } from "./remote_headset.mms"
import { status_light } from "./status_light.mms"
import { desk_hardware } from "./desk_hardware.mms"
import { attack_switch } from "./attack_switch.mms"
import { paw_print } from "../internal/paw.mms"

// A security control room: a box a little wider than deep with its doorway
// in the middle of the +Z wall. Along the back (-Z) wall a desk shelf holds
// three LCD monitors, each with its own keyboard (Capture, Camera), and a
// higher shelf above; a rolling stool waits at the middle monitor and a
// wired VR headset hangs on the right-hand wall (remote_headset.mms): plug
// its cord into the mini PC under a monitor and put it on to be in what that
// monitor shows.
//
// Feeds: one per camera, then one per unit added with add_unit (a drone).
// Camera: the next feed on that monitor. Capture: that monitor's feed renders
// once (feed.capture()); every monitor showing that feed shows the new image
// when it's ready (CaptureReady). Arm and Scan toggle that camera's turret
// (armed: it shoots anyone in sight; scanning: it pans looking for them);
// their keys glow green while on, yellow while off. With a control state,
// a covered red switch right of each keyboard (attack_switch.mms): open its
// cover, then press it to let armed turrets shoot players too
// for the selected camera. The paw button beside it toggles whether that
// camera treats raiders as targets. Each desk has its own cover.
//
// The origin is on the floor at the room's centre. The room has no floor
// (stand it on one).
//
// options:
//   name; cameras (surveillance_camera results); width (8), depth (7),
//   height (3.4); door ([width, height], [1.4, 2.4]); material (walls);
//   scope (remote_headset's options: head, left, right, player_view, rider,
//   on_view; leave out for no headset; returned as headset); on_capture(camera_index) (optional: also told
//   when a capture is pressed, e.g. to send it to the other player);
//   left_wall (optional: a component hung centred on the left-hand wall,
//   facing into the room, e.g. a map); right_wall (optional: the same on
//   the right-hand wall, a metre toward the desk from its middle, clear of
//   the headset's hook and sign); control (optional: a shared control
//   state, as subway_control_state: the keyboards send their presses to it
//   and the room follows it, so every player's room agrees); mitten_spawner
//   (true, with control: paw-print Add and Remove buttons and the count of
//   NPC Mittens out, at the desk's right end); vent (optional: { x, width,
//   height }, an opening at the floor in the back wall, centred at x);
//   left_vent (optional: { z, width, height }, one in the left-hand wall,
//   centred at z);
//   right_door (optional: { z, width, height }, a doorway at the floor in
//   the right-hand wall, centred at z: the caller hangs a door in it);
//   surface (optional: a ground_surface result, { material, uri }: the
//   walls, ceiling and a 1 cm floor over the ground wear its texture, laid
//   by world position, all one combined mesh; material is then unused);
//   wall_color, ceiling_color, floor_color (optional: their colours, which
//   multiply the surface's texture); extra_stations (optional:
//   [{ position = [x, z], yaw }], more monitor stations, each on its own
//   short desk with its back to a wall: a monitor, keyboard, switch and a
//   socket for the headset, numbered after the back wall's three)
// Returns { root, monitors, capture(feed_index) (as the key),
// add_unit({ label, camera (a surveillance_camera result), drive(input)
// (optional), alive() (optional) }) (a drone: a feed every monitor can show,
// local to this room: its captures, Arm and Scan aren't in the control
// state), headset, set_active(on) (off while the room is unloaded: the
// monitors' lights and the headset's cord stop), dispose() } (dispose before removing it).
let MONITORS = 3
// An extra station's own desk (options.extra_stations).
let EXTRA_DESK_WIDTH = 1.8
// The attack switch's place: right of its keyboard, level with it.
let SWITCH_X = 0.5
let KEYBOARD_Z = 0.72
let MONITOR_WIDTH = 1.4
let DESK_HEIGHT = 0.75
let DESK_DEPTH = 0.9
// Over the monitors' tops (about 1.72 m).
let SHELF_HEIGHT = 2.0
let WALL = 0.3

fn box(position, size, color, material, solid) {
    let piece = T.position(position[0], position[1], position[2]).scale(size[0], size[1], size[2]) {
        R.cube() { material C.rgba(color[0], color[1], color[2], 1.0) }
    }
    if solid {
        let zone = Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
        piece.attach(zone)
    }
    return piece
}

// A shell box's drawing (in a combined mesh, which holds its material) and
// its collider.
fn shell_cube(part) {
    return T.position(part.position[0], part.position[1], part.position[2]).scale(part.size[0], part.size[1], part.size[2]) {
        R.cube() { C.rgba(part.color[0], part.color[1], part.color[2], 1.0) }
    }
}
fn shell_solid(part) {
    return T.position(part.position[0], part.position[1], part.position[2]).scale(part.size[0], part.size[1], part.size[2]) {
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
    }
}

export fn control_room(options) {
    let name = "control_room"
    let width = 8.0
    let depth = 7.0
    let height = 3.4
    let door = [1.4, 2.4]
    let cameras = []
    let material = null
    if options["name"] != null { name = options.name }
    if options["width"] != null { width = options.width }
    if options["depth"] != null { depth = options.depth }
    if options["height"] != null { height = options.height }
    if options["door"] != null { door = options.door }
    if options["cameras"] != null { cameras = options.cameras }
    if options["material"] != null { material = options.material }
    if !material { material = anime_surface() }
    let furniture = anime_surface()
    let wall = [0.32, 0.33, 0.36]
    let shelf = [0.55, 0.56, 0.58]
    // The ceiling darker than the walls.
    let ceiling_color = [0.16, 0.17, 0.19]
    let floor_color = [0.32, 0.33, 0.36]
    let surface = options["surface"]
    if options["wall_color"] != null { wall = options.wall_color }
    if options["ceiling_color"] != null { ceiling_color = options.ceiling_color }
    if options["floor_color"] != null { floor_color = options.floor_color }
    let hw = width / 2.0
    let hd = depth / 2.0
    let side = (width - door[0]) / 2.0

    // The back wall: whole, or round a vent's opening at the floor.
    let back = []
    let vent = options["vent"]
    if vent {
        let a = vent.x - vent.width / 2.0
        let b = vent.x + vent.width / 2.0
        let left = -hw - WALL
        let right = hw + WALL
        back.push({ position = [(left + a) / 2.0, height / 2.0, -hd - WALL / 2.0] size = [a - left, height, WALL] })
        back.push({ position = [(b + right) / 2.0, height / 2.0, -hd - WALL / 2.0] size = [right - b, height, WALL] })
        back.push({ position = [vent.x, (vent.height + height) / 2.0, -hd - WALL / 2.0] size = [vent.width, height - vent.height, WALL] })
    } else {
        back.push({ position = [0.0, height / 2.0, -hd - WALL / 2.0] size = [width + 2.0 * WALL, height, WALL] })
    }
    // Walls (the front one either side of the doorway and over it), solid,
    // and the ceiling.
    let shell = []
    for part in back { shell.push({ position = part.position size = part.size color = wall solid = true }) }
    let left_vent = options["left_vent"]
    if left_vent {
        let a = left_vent.z - left_vent.width / 2.0
        let b = left_vent.z + left_vent.width / 2.0
        shell.push({ position = [-hw - WALL / 2.0, height / 2.0, (-hd + a) / 2.0] size = [WALL, height, a + hd] color = wall solid = true })
        shell.push({ position = [-hw - WALL / 2.0, height / 2.0, (b + hd) / 2.0] size = [WALL, height, hd - b] color = wall solid = true })
        shell.push({ position = [-hw - WALL / 2.0, (left_vent.height + height) / 2.0, left_vent.z] size = [WALL, height - left_vent.height, left_vent.width]
            color = wall solid = true })
    } else {
        shell.push({ position = [-hw - WALL / 2.0, height / 2.0, 0.0] size = [WALL, height, depth] color = wall solid = true })
    }
    let right_door = options["right_door"]
    if right_door {
        let a = right_door.z - right_door.width / 2.0
        let b = right_door.z + right_door.width / 2.0
        shell.push({ position = [hw + WALL / 2.0, height / 2.0, (-hd + a) / 2.0] size = [WALL, height, a + hd] color = wall solid = true })
        shell.push({ position = [hw + WALL / 2.0, height / 2.0, (b + hd) / 2.0] size = [WALL, height, hd - b] color = wall solid = true })
        shell.push({ position = [hw + WALL / 2.0, (right_door.height + height) / 2.0, right_door.z] size = [WALL, height - right_door.height, right_door.width]
            color = wall solid = true })
    } else {
        shell.push({ position = [hw + WALL / 2.0, height / 2.0, 0.0] size = [WALL, height, depth] color = wall solid = true })
    }
    shell.push({ position = [-hw + side / 2.0 - WALL / 2.0, height / 2.0, hd + WALL / 2.0] size = [side + WALL, height, WALL] color = wall solid = true })
    shell.push({ position = [hw - side / 2.0 + WALL / 2.0, height / 2.0, hd + WALL / 2.0] size = [side + WALL, height, WALL] color = wall solid = true })
    shell.push({ position = [0.0, (door[1] + height) / 2.0, hd + WALL / 2.0] size = [door[0], height - door[1], WALL] color = wall solid = true })
    shell.push({ position = [0.0, height + WALL / 2.0, 0.0] size = [width + 2.0 * WALL, WALL, depth + 2.0 * WALL] color = ceiling_color solid = false })
    let walls = null
    if surface {
        // With a surface: one combined mesh in its material (a floor too,
        // 1 cm over the ground the room stands on, drawn only), the walls'
        // colliders beside it.
        let floor = { position = [0.0, 0.005, 0.0] size = [width, 0.01, depth] color = floor_color solid = false }
        let solids = []
        for part in shell {
            if part.solid { solids.push(part) }
        }
        walls = T {
            name = name + "_shell"
            CombineMesh {
                name = name + "_surfaces"
                surface.material
                Texture.with_uri(surface.uri)
                TextureFiltering.linear()
                for part in shell { shell_cube(part) }
                shell_cube(floor)
            }
            for part in solids { shell_solid(part) }
        }
    } else {
        walls = T {
            name = name + "_shell"
            for part in shell { box(part.position, part.size, part.color, material, part.solid) }
        }
    }
    let root = T {
        name = name
        walls
        // The desk shelf (on two legs) and the shelf above it.
        box([0.0, DESK_HEIGHT - 0.02, -hd + DESK_DEPTH / 2.0], [width - 0.4, 0.04, DESK_DEPTH], shelf, furniture, true)
        box([-hw + 0.4, DESK_HEIGHT / 2.0, -hd + DESK_DEPTH / 2.0], [0.05, DESK_HEIGHT, DESK_DEPTH - 0.1], shelf, furniture, true)
        box([hw - 0.4, DESK_HEIGHT / 2.0, -hd + DESK_DEPTH / 2.0], [0.05, DESK_HEIGHT, DESK_DEPTH - 0.1], shelf, furniture, true)
        box([0.0, SHELF_HEIGHT, -hd + 0.2], [width - 0.4, 0.04, 0.4], shelf, furniture, true)
    }
    // Two fixtures, one point light between them.
    for x in [-width / 4.0, width / 4.0] {
        let lamp = fluorescent_light({ name = name + "_light_" + x light = false })
        let lamp_spot = T.position(x, height, 0.0) { lamp }
        root.attach(lamp_spot)
    }
    root.attach(cluster_light(name + "_cluster_light", [0.0, height, 0.0], 3.2, 10.0))

    // What the feeds show: the cameras, then units added later (drones).
    // A feed's index is its unit's.
    let feeds = []
    let units = []
    for i in range(len(cameras)) {
        feeds.push({ feed = cameras[i].feed label = cameras[i].label })
        units.push({ label = cameras[i].label camera = cameras[i] index = i feed_index = i alive = cameras[i]["alive"] })
    }
    let static_material = null
    let static_tick = null
    if options["monitor_static"] {
        static_material = monitor_static_material()
        let seconds = 0.0
        static_tick = on(world, "FrameTick", fn(event) {
            seconds = seconds + event.dt_sec
            static_material.set_input("time_seconds", seconds)
        })
    }
    let monitors = []
    let spacing = 1.6
    fn mark_captured(feed_index) {
        for monitor in monitors { monitor.captured(feed_index) }
    }
    fn capture(feed_index) {
        if feed_index >= len(feeds) { return }
        let unit = units[feed_index]
        if !unit["alive"] || unit.alive() { feeds[feed_index].feed.capture() }
    }
    fn watch(feed_index, feed) {
        on(feed, "CaptureReady", fn(event) { mark_captured(feed_index) })
    }
    for i in range(len(feeds)) { watch(i, feeds[i].feed) }
    // Each keyboard works the camera its monitor shows: Capture, Camera
    // (the next one), and the turret's Arm and Scan toggles, which glow
    // green while on and yellow while off.
    let stations = []
    let control = options["control"]
    let scope_handle = { scope = null }
    // A camera's feed goes through the control state; a later unit's is
    // this room's own.
    fn shared(feed_index) { return control && feed_index < len(cameras) }
    fn refresh_keys() {
        for station in stations {
            if len(units) > 0 {
                let camera = units[station.monitor.selected()].camera
                station.keyboard.set_lit("Arm", camera.armed())
                station.keyboard.set_lit("Scan", camera.scanning())
            }
        }
    }
    // Monitor m shows feed f (and the headset, if plugged into it, follows).
    fn show_on(m, f) {
        monitors[m].show(f)
        refresh_keys()
        if scope_handle.scope { scope_handle.scope.feed_changed(m) }
    }
    // Presses go through the shared control state when there is one (it
    // decides, and every player's room follows it), else act here.
    fn press_camera(index, monitor) {
        let next = (monitor.selected() + 1) % len(feeds)
        if control { control.select(index, next) } else { show_on(index, next) }
    }
    fn press_capture(monitor) {
        let f = monitor.selected()
        if shared(f) { control.capture(f) } else { capture(f) }
        if options["on_capture"] && f < len(cameras) { options.on_capture(f) }
    }
    fn press_arm(monitor) {
        let f = monitor.selected()
        if shared(f) { control.toggle_armed(f) } else {
            units[f].camera.set_armed(!units[f].camera.armed())
            refresh_keys()
        }
    }
    fn press_scan(monitor) {
        let f = monitor.selected()
        if shared(f) { control.toggle_scanning(f) } else {
            units[f].camera.set_scanning(!units[f].camera.scanning())
            refresh_keys()
        }
    }
    // The cover opens and shuts through the control state; the button only
    // under an open cover (the control state checks too).
    fn wire_switch(index, switch) {
        on(switch.cover, "Click", fn(event) { control.toggle_cover(index) })
        on(switch.button, "Click", fn(event) {
            if control.state.covers[index].open { control.toggle_attack(index) }
        })
        on(switch.paw_button, "Click", fn(event) { control.toggle_raiders(index) })
    }
    fn wire(index, monitor, keyboard) {
        stations.push({ monitor = monitor keyboard = keyboard })
        on(keyboard.keys["Camera"], "Click", fn(event) { if len(feeds) > 0 { press_camera(index, monitor) } })
        on(keyboard.keys["Capture"], "Click", fn(event) { if len(feeds) > 0 { press_capture(monitor) } })
        on(keyboard.keys["Arm"], "Click", fn(event) { if len(units) > 0 { press_arm(monitor) } })
        on(keyboard.keys["Scan"], "Click", fn(event) { if len(units) > 0 { press_scan(monitor) } })
    }
    let monitor_lights = []
    let switches = []
    let station_xs = []
    let console_approaches = []
    // One station in `frame`, its desk's back edge along frame z = back:
    // a monitor, its keyboard, the attack switch, the status light and the
    // spot a raider stands at to work it.
    fn build_station(i, frame, x, back, approach_x) {
        let approach = T.position(approach_x, 0.0, back + DESK_DEPTH + 0.78) {}
        frame.attach(approach)
        console_approaches.push(approach)
        // Screens 1.4 m wide (2.5 times the monitor's own); the keyboards
        // stay their size.
        let monitor = lcd_computer_monitor(feeds, { static_material = static_material name = name + "_monitor_" + i width = MONITOR_WIDTH })
        // Each monitor starts on a different camera.
        if len(feeds) > 0 { monitor.show(i % len(feeds)) }
        let keyboard = computer_keyboard(["Capture", "Camera", "Arm", "Scan"], {
            name = name + "_keyboard_" + i toggles = ["Arm", "Scan"]
        })
        let monitor_spot = T.position(x, DESK_HEIGHT, back + 0.3) { monitor.root }
        let keyboard_spot = T.position(x, DESK_HEIGHT, back + KEYBOARD_Z) { keyboard.root }
        frame.attach(monitor_spot)
        frame.attach(keyboard_spot)
        monitors.push(monitor)
        wire(i, monitor, keyboard)
        if control {
            let switch = attack_switch({ name = name + "_attack_switch_" + i })
            let switch_spot = T.position(x + SWITCH_X, DESK_HEIGHT, back + KEYBOARD_Z) { switch.root }
            frame.attach(switch_spot)
            switches.push(switch)
            wire_switch(i, switch)
        }
        // A status light on the monitor's corner, following the camera it
        // shows (green watching, yellow with someone in its zone, red with
        // that turret attacking).
        let light = status_light(name + "_monitor_light_" + i, 0.008)
        monitor.corner.attach(light.root)
        monitor_lights.push({ monitor = monitor light = light })
    }
    // A mini PC under each monitor (the headset plugs in there), with its
    // outlet and cables; sockets[m] is monitor m's.
    let sockets = []
    fn build_hardware(label, frame, xs, back) {
        let hardware_options = { name = name + label stations = xs desk_height = DESK_HEIGHT back = back monitor_z = back + 0.3
            keyboard_z = back + KEYBOARD_Z }
        if control { hardware_options.peripheral_x = SWITCH_X }
        let hardware = desk_hardware(hardware_options)
        frame.attach(hardware.root)
        for socket in hardware.sockets { sockets.push(socket) }
    }
    for i in range(MONITORS) {
        let x = (i - (MONITORS - 1) / 2.0) * spacing
        station_xs.push(x)
        let approach_x = x
        // Leave room for the middle desk's rolling stool.
        if i == 1 { approach_x = x + 0.60 }
        build_station(i, root, x, -hd, approach_x)
    }
    build_hardware("_desk_hardware", root, station_xs, -hd)
    // Further stations on other walls (options.extra_stations), each on its
    // own short desk, its back to the wall at position [x, z] (room space),
    // turned by yaw (0 faces +Z, as the back wall's do).
    if options["extra_stations"] {
        for spot in options.extra_stations {
            let i = len(monitors)
            let frame = T.position(spot.position[0], 0.0, spot.position[1]).rotation(0.0, spot.yaw, 0.0) {
                name = name + "_station_" + i
                box([0.0, DESK_HEIGHT - 0.02, DESK_DEPTH / 2.0], [EXTRA_DESK_WIDTH, 0.04, DESK_DEPTH], shelf, furniture, true)
                for side in [-1.0, 1.0] {
                    box([side * (EXTRA_DESK_WIDTH / 2.0 - 0.1), DESK_HEIGHT / 2.0, DESK_DEPTH / 2.0], [0.05, DESK_HEIGHT, DESK_DEPTH - 0.1],
                        shelf, furniture, true)
                }
            }
            root.attach(frame)
            build_station(i, frame, 0.0, 0.0, 0.0)
            build_hardware("_desk_hardware_" + i, frame, [0.0], 0.0)
        }
    }
    // Twenty times a second: every brightness step of the lights' pulse.
    let light_clock = { elapsed = 0.0 }
    let light_tick = on(world, "FrameTick", fn(event) {
        if len(units) == 0 { return }
        light_clock.elapsed = light_clock.elapsed + event.dt_sec
        if light_clock.elapsed < 0.05 { return }
        let dt = light_clock.elapsed
        light_clock.elapsed = 0.0
        Profile.begin("monitor_lights")
        for entry in monitor_lights {
            let camera = units[entry.monitor.selected() % len(units)].camera
            let mode = 0
            if camera["watch_state"] {
                let watching = camera.watch_state()
                if watching.attacking { mode = 2 } else if watching.noticed { mode = 1 }
            }
            entry.light.update(mode, dt)
        }
        Profile.end("monitor_lights")
    })
    // Following the control state: now (this room may be built after
    // changes) and on every change.
    // Out of order or broken (the control state's camera damage): disarmed,
    // held still and drooping, until repaired.
    fn out_of_order(c) {
        let turret = control.state.turrets[c]
        return turret["offline"] == true || turret["broken"] == true
    }
    fn apply_turret(c) {
        if c >= len(cameras) { return }
        let turret = control.state.turrets[c]
        let working = !out_of_order(c)
        cameras[c].set_armed(turret.armed && working)
        cameras[c].set_scanning(turret.scanning && working)
    }
    fn apply_aim(c) {
        if c >= len(cameras) { return }
        let turret = control.state.turrets[c]
        if out_of_order(c) {
            cameras[c].set_manual(true)
            cameras[c].aim(cameras[c].angles().yaw, -1.1)
            return
        }
        cameras[c].set_manual(turret.manual)
        if turret.manual { cameras[c].aim(turret.yaw, turret.pitch) }
    }
    let watching = { handle = null }
    fn apply_damage_state(c) {
        if c >= len(cameras) { return }
        let turret = control.state.turrets[c]
        for monitor in monitors { monitor.set_feed_status(c, turret.offline, turret.broken) }
        let camera = cameras[c]
        if camera["set_damage_state"] { camera.set_damage_state(turret.offline, turret.broken, turret.ammo_destroyed) }
    }
    let extra_listeners = [light_tick]
    if static_tick { extra_listeners.push(static_tick) }
    fn apply_switches() {
        for m in range(len(switches)) {
            let camera = null
            if m < len(control.state.monitors) {
                camera = control.state.turrets[control.state.monitors[m]]
            }
            switches[m].set_cover(m < len(control.state.covers) && control.state.covers[m].open)
            switches[m].set_on(camera != null && camera.attack_players)
            switches[m].set_raiders(camera != null && camera.attack_raiders)
        }
    }
    if control {
        for m in range(len(monitors)) {
            if m < len(control.state.monitors) { monitors[m].show(control.state.monitors[m]) }
        }
        apply_switches()
        for c in range(len(cameras)) {
            apply_damage_state(c)
            apply_turret(c)
            apply_aim(c)
        }
        watching.handle = control.listen(fn(kind, index) {
            if kind == "monitor" && index < len(monitors) && control.state.monitors[index] < len(feeds) {
                show_on(index, control.state.monitors[index])
            }
            if kind == "turret" {
                apply_turret(index)
                refresh_keys()
            }
            if kind == "capture" { capture(index) }
            if kind == "aim" { apply_aim(index) }
            if kind == "camera_status" {
                apply_damage_state(index)
                apply_turret(index)
                apply_aim(index)
                refresh_keys()
            }
            if kind == "cover" || kind == "attack" || kind == "monitor" { apply_switches() }
        })
    }
    refresh_keys()
    // Something to hang on the left-hand wall (facing the monitors): a
    // component centred on its origin in its XY plane, facing +Z.
    if options["left_wall"] {
        let hanging = options.left_wall
        let wall_spot = T.position(-hw + 0.03, height / 2.0, 0.0).rotation(0.0, Math.pi / 2.0, 0.0) { hanging }
        root.attach(wall_spot)
    }
    if options["right_wall"] {
        let hanging = options.right_wall
        let wall_spot = T.position(hw - 0.03, height / 2.0, -1.0).rotation(0.0, -Math.pi / 2.0, 0.0) { hanging }
        root.attach(wall_spot)
    }
    // The Mitten spawner at the desk's right end: Remove and Add, each a paw
    // print to press, the count (out of the most) between them. It works
    // the control state's count.
    if control && options["mitten_spawner"] {
        let count_text = Text { "" C.rgba(0.95, 0.85, 0.55, 1.0) }
        fn show_count() { count_text.set_text("" + control.state.mittens + "/" + control.state.max_mittens) }
        fn paw_button(label, x, tint) {
            let caption = Text { label C.rgba(0.9, 0.9, 0.92, 1.0) }
            let paw = paw_print(tint)
            let button = T.position(x, DESK_HEIGHT, -hd + 0.55) {
                name = name + "_mitten_" + label
                T.position(0.0, 0.03, 0.0).scale(0.3, 0.06, 0.3) {
                    R.cube() { furniture C.rgba(0.18, 0.19, 0.22, 1.0) Raycastable.click_only() { interaction_priority(180) } }
                }
                // The paw lies on the button's top (it's drawn in its XY plane).
                T.position(0.0, 0.062, 0.01).rotation(-Math.pi / 2.0, 0.0, 0.0).scale(0.55, 0.55, 0.55) {
                    Raycastable.disabled()
                    paw
                }
                T.position(-0.06, 0.062, 0.17).rotation(-Math.pi / 2.0, 0.0, 0.0).scale(0.03, 0.03, 0.03) {
                    Raycastable.disabled()
                    caption
                }
            }
            root.attach(button)
            return button
        }
        let remove_button = paw_button("Remove", hw - 1.25, [0.95, 0.55, 0.60, 1.0])
        let add_button = paw_button("Add", hw - 0.55, [0.60, 0.95, 0.65, 1.0])
        let count_spot = T.position(hw - 1.0, DESK_HEIGHT + 0.01, -hd + 0.15).rotation(-0.6, 0.0, 0.0).scale(0.06, 0.06, 0.06) {
            Raycastable.disabled()
            count_text
        }
        root.attach(count_spot)
        on(remove_button, "Click", fn(event) { control.remove_mitten() })
        on(add_button, "Click", fn(event) { control.add_mitten() })
        show_count()
        let spawner_watch = control.listen(fn(kind, index) { if kind == "mittens" { show_count() } })
        extra_listeners.push(spawner_watch)
    }
    let stool = rolling_stool({ name = name + "_stool" })
    let stool_spot = T.position(0.0, 0.0, -hd + DESK_DEPTH + 0.5) { stool }
    root.attach(stool_spot)
    // The wired headset (options.scope): its hook and sign on the
    // right-hand wall, a socket at each monitor's mini PC; plugged into
    // monitor m it puts you in the unit m shows.
    if options["scope"] {
        let scope_options = options.scope
        scope_options.name = name + "_headset"
        scope_options.control = control
        scope_options.unit_for = fn(m) {
            if m < 0 || m >= len(monitors) || len(units) == 0 { return null }
            return units[monitors[m].selected() % len(units)]
        }
        let scope = remote_headset(scope_options)
        scope_handle.scope = scope
        // On the right-hand wall toward the doorway, facing into the room.
        let scope_spot = T.position(hw - 0.02, 0.0, 1.0).rotation(0.0, -Math.pi / 2.0, 0.0) { scope.root }
        root.attach(scope_spot)
        for m in range(len(monitors)) { sockets[m].attach(scope.socket(m)) }
    }
    // One more feed for every monitor (a drone); its first image now.
    fn add_unit(unit) {
        let f = len(feeds)
        feeds.push({ feed = unit.camera.feed label = unit.label })
        units.push({ label = unit.label camera = unit.camera feed_index = f drive = unit["drive"] alive = unit["alive"] })
        for monitor in monitors { monitor.add_feed(unit.camera.feed, unit.label) }
        watch(f, unit.camera.feed)
        capture(f)
    }
    fn set_active(on) {
        light_tick.bypass(!on)
        if scope_handle.scope { scope_handle.scope.set_active(on) }
    }
    // Before removing the room: release the scope.
    fn dispose() {
        if watching.handle { watching.handle.remove() }
        for listener in extra_listeners { listener.remove() }
        if scope_handle.scope { scope_handle.scope.dispose() }
        for camera in cameras { camera.dispose() }
        for switch in switches { switch.dispose() }
    }
    return { root = root monitors = monitors console_approaches = console_approaches
        capture = capture add_unit = add_unit set_active = set_active dispose = dispose headset = scope_handle.scope }
}
