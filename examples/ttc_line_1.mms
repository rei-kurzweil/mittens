// View flags: XR by default. Launch with MITTENS_VIEW=desktop for a desktop
// window (mouse look with pointer lock), or MITTENS_VIEW=xr.
let use_xr = true
let use_desktop = false
let requested_view = Env.get("MITTENS_VIEW")
if requested_view == "desktop" || requested_view == "flat" {
    use_xr = false
    use_desktop = true
} else if requested_view == "xr" || requested_view == "vr" {
    use_xr = true
    use_desktop = false
}

import { make_rooftop_player } from "../assets/components/characters/rooftop_player.mms"
import { player_dock } from "../assets/components/ui/player_dock.mms"
import { ttc_line_1 } from "../assets/components/ttc_line_1_route.mms"
import { line_security } from "../assets/components/ttc/line_security.mms"
import { subway_control_state } from "../assets/components/towns/subway_control_state.mms"
import { peer_players } from "../assets/components/network/peer_players.mms"
import { shared_mounts } from "../assets/components/network/shared_mounts.mms"
import { shared_ammo_stock } from "../assets/components/network/shared_ammo_stock.mms"
import { line_armories } from "../assets/components/ttc/line_armories.mms"
import { train_readme } from "../assets/components/ttc/train_readme.mms"
import { concourse_rockets } from "../assets/components/ttc/concourse_rockets.mms"
import { line_health } from "../assets/components/ttc/line_health.mms"
import { college_truck } from "../assets/components/ttc/college_truck.mms"
import { line_mittens } from "../assets/components/ttc/line_mittens.mms"
import { train_strikes } from "../assets/components/trains/train_strikes.mms"
import { cab_turret } from "../assets/components/ttc/cab_turret.mms"
import { xr_fps_readout } from "../assets/components/xr_fps_readout.mms"
import { ship_input_controller } from "../assets/components/ship_input_controller.mms"
import { require_leg_rockets_for_flight } from "../assets/components/characters/rocket_flight_equipment.mms"
import { log_marker_pad } from "../assets/components/tools/log_marker_pad.mms"

// TTC Line 1, blocked out underground: Union (full length: a track, a
// platform, a divider of panels, a track and the east platform) in the
// middle of a U. From each end a big quarter bend turns the line north: on
// the left four tunnel pieces to St Andrew, on the right the Yonge side,
// King to Finch, a tunnel piece before each (shorter stations for now).
// Each station has its real kind of platforms: side, island, Davisville's
// centre track, Sheppard-Yonge's island and sides; wider stations flare
// out from the tunnel. Tunnels have safety alcoves to step into. Every station and tunnel piece is a room: only those within
// two links of yours are drawn (Graphics settings > Rooms > Room depth
// shifts that). A train starts toward Union after 10 s, then stops at
// every station to Finch and back, passing through the open Davisville trench.
//
//   cargo run --release -- load examples/ttc_line_1.mms
//
// Desktop (MITTENS_VIEW=desktop): WASD + mouse, V toggles the third-person
// camera. XR: sticks move, Y toggles it.
//
// Two players: run it on two machines with the usual session environment
// (MultiplayerSession.from_env; UDP 7061 host / 7062 peer). Each sees the
// other's Mitten. The host runs the train; the peer sees it where the
// host's is.
//
// Weapons: the train's middle car, College, Bloor-Yonge, Eglinton and Finch
// each have a weapon cabinet (an STA launcher, a plasma rifle, a machine gun,
// a machine pistol), an ammo cabinet and silver rockets, and Union and those
// stations a shield or two (ttc/line_armories.mms). Ammo goes only into a gun
// you're holding. Guns and ammo are
// shared: taken on one machine, gone on the other, and restocked for both.
// The green README.md on the stand by the middle car's ammo cabinet can be
// put on any of the train's seats: sit there and you sit on it.
// A rocket on each thigh flies (XR), up to three times as fast the longer
// you thrust. Rockets can be shot: in the air one hit does it, on a shelf
// about four. Health and your frame rate show over your view; at 0 you're
// down for 15 s, then back at Union (ttc/line_health.mms).
//
// A pickup with a machine gun on its bed stands on College's west platform,
// and comes back there 12 s after it's wrecked (ttc/college_truck.mms).
// Up to four raider Mittens come out at Union, sent with the paw buttons on
// the security room's desk (ttc/line_mittens.mms): by train, or flying up the tunnel, to Bloor-Yonge, where
// they take the security room and turn the turrets on you; then all but one
// crew College's truck and hunt along the track the train doesn't use. They
// fight whoever hurts them, turrets included.
// The train hurts whatever its front hits or it runs over while it moves
// (trains/train_strikes.mms).
// The override throttle runs toward Finch above its white centre mark,
// holds at neutral, and runs toward Union below it.
// The train's front car has a plasma turret across from the engineer's
// console: drag the panel in front of it down to fire out, and the front
// window too (ttc/cab_turret.mms).
//
// Up the stairs in Union's east recess is its concourse, over the two
// platforms, with a line of fare gates, a rocket crate, and two launchers.
// Bloor-Yonge's east platform has two
// staircases. One goes down to a bit of Line 2 crossing underneath (its
// centre platform and a stretch of tunnel each way, no trains on it yet). The
// other goes up to Radio Morning's old upper station (ttc/upper_wing.mms):
// its platform, two washrooms (women's, non-binary), the pool hall, and the
// security corridor, past the boiler room and down to the security room
// behind a blast door; off that, behind another (shut at first), is the
// missile silo, its mouth barred, with stars over it. Both blast doors open
// and shut only from inside the security room. Crawl-through vents join the
// security room to the boiler room and the boiler room to the silo: pull the
// grates off. Five monitors there watch seven turrets, one each at
// King, College, Wellesley and Bloor-Yonge, two on the upper platform and one over the
// corridor's blast door:
// Capture, Camera, Arm and Scan on each keyboard, and beside it who the
// turret may shoot (the covered red switch: players; the paw: raider
// Mittens). They start disarmed.
//
// The line: assets/components/ttc_line_1_route.mms (stations:
// subway_station_platform.mms and their flares subway_station_flare.mms,
// bends: subway_tunnel.mms, straight tunnels:
// subway_line_tunnel.mms, the train: trains/subway_car.mms).

// Local voice drives Mitten's mouth. Stays neutral without a microphone.
let microphone = AudioInput {}
let voice_level = Amplitude.rolling_window(0.080).highpass(120.0).highpass_resonance(0.707).from(microphone) {}
let mouth_tuning = { center_rms = 0.0475 range_rms = 0.085 amount = 1.0 }

RendererSettings { window_visible(use_desktop) window_size(1280, 800) }
// Eye/blink clip timestamps in the player rig use seconds converted to beats.
Clock.bpm(120.0)
BGC.rgba(0.02, 0.02, 0.025, 1.0)
// Underground: a low, slightly warm ambient; the tube lights do the rest.
let ambient = AL.rgb(0.22, 0.21, 0.20) {}
ambient

// The session: host and peer each bind their own port.
let net = MultiplayerSession.from_env() {}
net
let host = net.is_host()
let rank = 1
let port = 7061
let remote_port = 7062
if !host { rank = 2 port = 7062 remote_port = 7061 }
let socket = UdpSocket.bind("0.0.0.0:" + port) {}
socket
on_global("UdpState", fn(event) { if event.message != "" { print("[ttc_line_1] channel: " + event.message) } })

// The host runs the train; the peer follows it.
let line = ttc_line_1({ name = "ttc_line_1" socket = socket host = host ambient = ambient })
line.root

// Start on Union's east platform, facing the tracks; the peer starts
// beside you.
let east_wall = line.union_east_wall
let SPAWN = [east_wall - 1.2, 0.0, 0.0]
let PEER_SPAWN = [east_wall - 1.2, 0.0, 2.0]
let local = make_rooftop_player({ prefix = "local" local_player = true avatar = "mitten" use_xr = use_xr use_desktop = use_desktop voice_level = voice_level mouth_tuning = mouth_tuning
    // Health and shield, with the fps number beside them (click it for the
    // stats panel).
    show_health = true hud_extra = xr_fps_readout([0.24, 0.0215, 0.0]) })
local.label.set_text(net.local_name())
local.root.update_transform(SPAWN)

// Weapons, ammo and shields along the line, shared and restocking; hits on
// either player count.
let stock = shared_ammo_stock(socket, host, 300.0, 2.0)
let mounts = shared_mounts()
let SLOT_IDS = 1000
local.share_equipment(mounts, SLOT_IDS + 10 * rank)
// The raider Mittens' group, once built.
let raiders = { group = null }
let combat = line_health({ name = "ttc_line_1_health" socket = socket rank = rank mounts = mounts local = local spawn = SPAWN
    on_splash = fn(point) { if raiders.group { raiders.group.rocket_splash(point) } } })
combat.root
let health = combat.health
let armory = line_armories({ line = line socket = socket rank = rank stock = stock health = health on_rocket = combat.splash raiders = raiders mounts = mounts })
armory.root
combat.add_shields(armory.shield_spots)
let truck = college_truck({ name = "ttc_college_truck" line = line socket = socket rank = rank can_fire = health.can_fire
    on_hit = fn(hit) {
        health.pistol_hit(hit)
        if raiders.group { raiders.group.pistol_hit(hit) }
    } })
truck.root
let cab = cab_turret({ name = "ttc_cab_turret" car = line.train.front socket = socket can_fire = health.can_fire
    on_hit = fn(hit) {
        health.plasma_hit(hit)
        if raiders.group { raiders.group.plasma_hit(hit) }
    } })
if use_desktop && !use_xr {
    // WASD moves (Shift runs), the mouse turns the root and pitches the
    // head target, so the body stays upright.
    I.speed(2.0) {
        name = "local_desktop_locomotion"
        InputTransformMode.forward_z() { fps_rotation() roll_axis_y() pitch_target("../#local_head_target") }
        local.locomotion
    }
} else { local.locomotion }
if use_xr { XR.on() } else { XR.off() }
if use_desktop {
    // Mouse look without holding a button: Escape frees the pointer, a left
    // click in the window takes it again.
    PointerLock() { name = "ttc_line_1_pointer_lock" }
}
// The dock's Editor item: the editor settings panel (show paths, zones,
// body support...) and an active editor only while it's open; closing it
// removes both.
let editor_item = { id = "editor" label = "Editor" root_name = "ttc_line_1_editor"
    position = [0.6, 2.3, -2.2]
    build = fn() {
        let ui = EditorUI.panels([{ panel = "settings" }])
        let editor = Editor.active()
        return T { name = "ttc_line_1_editor" ui editor }
    }
    close = fn() {
        // The editor's shared gizmo stays on the last selection otherwise;
        // the next open makes a new one.
        let gizmo = query("#editor_transform_gizmo")
        if gizmo { gizmo.remove_subtree() }
    } }
let panels = player_dock({
    prefix = "ttc_line_1" at = [east_wall + 2.4, 0.0, -4.0] yaw = Math.pi / 2.0 local = local use_xr = use_xr use_desktop = use_desktop
    extra_items = [editor_item]
    choices = [{ id = "mitten" label = "Mitten" },
        { id = "miku" label = "Miku" }, { id = "succubus" label = "Succubus" },
        { id = "flandre" label = "flandre" }]
})
panels.root
// A log marker pad by the dock: click a shape to print a findable line
// (four hearts in its colour and its shape) to stdout during a playtest.
let marker = log_marker_pad({ name = "ttc_line_1_log_marker" label = "ttc" })
let marker_spot = T.position(east_wall + 1.7, 1.2, -3.2).rotation(0.0, Math.pi / 2.0, 0.0) { marker.root }
marker_spot

// The armory's guns answer the local pointers and triggers.
let pointers = []
if use_desktop { pointers.push(query("[name='local_desktop_pointer']")) }
if use_xr {
    pointers.push(query("#local_left_pointer"))
    pointers.push(query("#local_right_pointer"))
}
// A green book by the train's shelves, to put on a seat and sit on.
let readme = train_readme({ car = line.train.parts[1] loose = armory.root socket = socket rank = rank mounts = mounts })
for pointer in pointers {
    armory.bind_pointer(pointer)
    readme.bind_pointer(pointer)
}
let upstairs_supply = concourse_rockets({ concourse = line.union_concourse player = local.root pointers = pointers
    grips = armory.grips socket = socket rank = rank mounts = mounts can_fire = health.can_fire on_explosion = combat.splash })
// Leg rockets fly (XR): a rocket from the armory on each thigh turns flight
// on, with its heat bar on the health HUD. No recharge zones here; heat
// cools while hovering.
let xr_gamepad = query("#local_xr_locomotion")
if xr_gamepad { require_leg_rockets_for_flight(local.root, xr_gamepad) }
// The turrets and the security room, its state shared with the peer. The
// room's door is the first; fifteen rockets break it open.
let control = subway_control_state({ socket = socket host = host doors = [{ timed = false }, { timed = false shut = true }] cameras = 7 monitors = 5
    max_mittens = 4 security_door = 0 security_door_hits = 15 })
control.root
let security = line_security({ name = "ttc_line_1_security" line = line player = local control = control socket = socket rank = rank
    bind_item = fn(item) { for pointer in pointers { item.bind_pointer(pointer) } }
    on_local_shot = fn() { health.local_hit(0.4) }
    extra_targets = fn() { if raiders.group { return raiders.group.targets() } return [] }
    on_turret_hit = fn(hit, turret) { if raiders.group { raiders.group.pistol_hit(hit, turret) } } })
// Raider Mittens, sent from the security room's desk.
let peer = { head = null }
let mittens = line_mittens({ name = "ttc_line_1_mittens" line = line control = control player = local host = host socket = socket
    truck = truck health = health security = security on_rocket = combat.splash_player
    remote_head = fn() { if peer.head { return peer.head.world_trs().translation } return null } })
mittens.root
raiders.group = mittens.group
// At top speed the front hits like two rockets and the underside like one.
// Both scale with speed; the sides, roof and inside are safe.
let strikes = train_strikes({ name = "ttc_line_1_train_strike" socket = socket train = line.train.motion })
strikes.add_player(fn() { return local.root.world_trs().translation }, health.local_hit)
strikes.add_trucks(truck.fleet)
strikes.add_raiders(fn() { return raiders.group })
// Triggers reach the held guns, and the truck's and the cab's turrets.
ship_input_controller(false, armory.grips, armory.pistols, fn(kind, event) {
    raiders.group.forward_input(kind, event)
    truck.ship_input(kind, event)
    cab.ship_input(kind, event)
})

// The other player: built when they join; the cabinets travel on the same
// channel group.
let players = peer_players({
    net = net socket = socket remote_port = remote_port local = local use_xr = use_xr use_desktop = use_desktop
    remote_avatar = "mitten" remote_spawn = PEER_SPAWN blend_root = true remote_shield_mount = true
    on_status = fn(text) { print("[ttc_line_1] " + text) }
    on_remote = fn(remote) {
        remote.share_equipment(mounts, SLOT_IDS + 10 * (3 - rank))
        combat.bind_remote(remote)
        peer.head = remote.head
    }
    on_remote_removed = fn() {
        peer.head = null
        combat.unbind_remote()
    }
    on_connect = fn(group, address) {
        combat.connect(group, address)
        armory.connect(group, address)
        readme.connect(group, address)
        upstairs_supply.connect(group, address)
        truck.connect(group, address)
        mittens.connect(group, address)
        security.connect(group, address)
        cab.connect(group, address)
        line.train.connect(group, address)
        strikes.connect(group, address)
        line.connect(group, address)
        control.connect(group, address)
    }
    on_disconnect = fn() {
        combat.disconnect()
        armory.disconnect()
        readme.disconnect()
        upstairs_supply.disconnect()
        truck.disconnect()
        mittens.disconnect()
        security.disconnect()
        cab.disconnect()
        line.train.disconnect()
        strikes.disconnect()
        line.disconnect()
        control.disconnect()
    }
})
players.root
on_global("FrameTick", fn(event) {
    players.tick(event.dt_sec)
    stock.tick(event.dt_sec)
    truck.tick(event.dt_sec)
    mittens.tick(event.dt_sec)
    line.train.tick(event.dt_sec)
    control.tick(event.dt_sec)
})
