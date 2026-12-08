// fountain-night-motion-blending.mms
//
// Dreams of Fountains at night (assets/components/dreams_of_fountains_world.mms
// in its night look): a navy sky, lilac at the horizon away from a crescent
// moon (lilac_night_sky.mms), glowing yellow kawaii stars that twinkle
// (kawaii_stars_glow.mms), blue moonlight from behind the fountain and a
// lilac fill from your side, so faces turn blue or lilac with their angle.
//
// On the grass to your left floats a live diagram of the multiplayer motion
// blending proposal (docs/task/multiplayer-motion-blending.md). Nothing in
// it is networked: a script plays the host and three clients side by side,
// so you can compare them.
//   - HOST: a dot swinging to and fro (every turn is an acceleration),
//     sending its position, velocity and acceleration 3 times a second.
//     Each packet drops to the three client lanes below it at once, taking
//     LATENCY seconds.
//   - TODAY: jumps to each update as it arrives (what clients do now).
//   - VELOCITY ONLY: jumps, then coasts at the sent velocity.
//   - PROPOSED: aims at where the host will be after T
//     (p + v*T + a*T*T/2) and steers there over T, snapping past SNAP and
//     settling when updates stop.
// Faint yellow dots in each client lane show where the host really is, and
// each lane shows its average error. A strip along the bottom scrolls the
// blend windows by: each correction starts one, the next takes over.
//
// Two looping Animations run in parallel with that: one steps through the
// proposal's four steps on the right (the lit card and a sliding cursor),
// the other changes what the host does (steady, packets lost for a while,
// a teleport) and says so under the steps.
//
// The per-frame maths here is script, which is fine for one diagram; the
// proposal puts it in a native MultiplayerBlendingSystem.
//
// XR only: your Mitten and the Panels dock, as in dreams-of-fountains.
import { make_rooftop_player } from "../assets/components/characters/rooftop_player.mms"
import { player_dock } from "../assets/components/ui/player_dock.mms"
import { fountain_pond, fountain_night_look } from "../assets/components/dreams_of_fountains_world.mms"
import { lilac_night_sky } from "../assets/components/backgrounds/lilac_night_sky.mms"
import { kawaii_stars_glow } from "../assets/components/backgrounds/kawaii_stars_glow.mms"
import { gaussian_glow_material, glow_point, glow_line } from "../assets/components/materials/glow_splat.mms"
import { ui_unlit_material } from "../assets/components/materials/ui_unlit.mms"
import { fall_respawn } from "../assets/components/fall_respawn.mms"

RendererSettings { window_visible(false) window_size(1280, 800) }

// The moon: low behind the fountain from the spawn (toward -x, a little
// toward +z), so it shows above the towers and in the pond. Azimuth runs
// from +x toward -z, as the dawn scene's sun does.
let MOON_AZIMUTH = Math.pi * 200.0 / 180.0
let MOON_ELEVATION = Math.pi * 24.0 / 180.0
let MOON = [Math.cos(MOON_ELEVATION) * Math.cos(MOON_AZIMUTH), Math.sin(MOON_ELEVATION),
    -Math.cos(MOON_ELEVATION) * Math.sin(MOON_AZIMUTH)]
BGC.rgba(0.02, 0.025, 0.07, 1.0)
lilac_night_sky({ moon_direction = MOON })
let stars = kawaii_stars_glow({})
stars.root
AL.rgb(0.12, 0.12, 0.24)
// Blue moonlight; a lilac fill from the opposite side, higher up.
T.position(MOON[0] * 10.0, MOON[1] * 10.0, MOON[2] * 10.0) { DL { intensity(0.9) color(0.55, 0.68, 1.0) } }
T.position(-MOON[0] * 10.0, 7.0, -MOON[2] * 10.0) { DL { intensity(0.55) color(0.80, 0.56, 1.0) } }

let pond = fountain_pond(fountain_night_look(MOON))
pond.root

// ---------------------------------------------------------------------------
// The diagram. Board-local metres: x right, y up, facing +z; the board is
// BOARD_WIDTH x BOARD_HEIGHT round its centre.

// The host sends every SEND seconds; packets take LATENCY. The proposal's
// settings, scaled to this send rate: T is 1.5 sends, SETTLE 3 sends.
let SEND = 1.0 / 3.0
let LATENCY = 0.12
let T_BLEND = 1.5 * SEND
let SETTLE = 3.0 * SEND
let SNAP = 1.0
// The host's swing: AMPLITUDE metres either side, once every PERIOD seconds.
let AMPLITUDE = 1.25
let PERIOD = 4.0

let BOARD_AT = [1.8, 1.6, 4.0]
let BOARD_FACES = [4.5, 1.6, 0.0]
let BOARD_WIDTH = 5.2
let BOARD_HEIGHT = 2.9
// The lanes: tracks from LANE_CX - LANE_HALF to LANE_CX + LANE_HALF, at
// these heights (host first).
let LANE_CX = -1.0
let LANE_HALF = 1.45
let LANES = [0.78, 0.26, -0.26, -0.78]
// The step cards' column.
let STEPS_X = 1.1
let STEPS_WIDTH = 1.45
let CARD_YS = [0.72, 0.30, -0.12, -0.54]
// The blend-window strip: metres a second it scrolls, and how many windows
// it keeps (enough to cross the lanes' width).
let STRIP_SPEED = 0.55
let STRIP_COUNT = 16
// Glows sit a little in front of the board; hidden ones shrink to nothing.
let GLOW_Z = 0.03
let TINY = [0.0001, 0.0001, 0.0001]
let ZERO = [0.0, 0.0, 0.0]
let ONE = [1.0, 1.0, 1.0]

let HOST = [1.0, 0.86, 0.40]
let TODAY = [1.0, 0.42, 0.52]
let COAST = [0.78, 0.56, 1.0]
let BLEND = [0.40, 0.95, 0.85]
let PACKET = [0.95, 0.95, 1.0]
let INK = [0.92, 0.92, 1.0]
let MUTED = [0.62, 0.64, 0.82]
let PANEL = [0.025, 0.03, 0.08]
let CARD = [0.06, 0.07, 0.16]
let CARD_LIT = [0.10, 0.28, 0.30]

let panel_material = ui_unlit_material()
let glow_material = gaussian_glow_material(1.0)

// A line of text, top-left at (x, y); size is one glyph cell. Returns
// { node, text } (text for set_text).
fn words(value, x, y, size, ink) {
    let text = Text { value C.rgba(ink[0], ink[1], ink[2], 1.0) EM.on() }
    let node = T.position(x, y, 0.01).scale(size, size, size) { text }
    return { node = node text = text }
}

fn plane(cx, cy, width, height, z, color) {
    let surface = R.plane() { panel_material C.rgba(color[0], color[1], color[2], 1.0) }
    let node = T.position(cx, cy, z).scale(width, height, 1.0) { surface }
    return { node = node surface = surface }
}

// A glow dot that moves: a node to update_transform.
fn dot(radius, color, alpha) {
    return T.scale(TINY[0], TINY[1], TINY[2]) { glow_point(radius, [color[0], color[1], color[2], alpha]) }
}

// A glow line along x whose length is the node's x scale.
fn stretch_line(radius, color, alpha) {
    return T.scale(TINY[0], TINY[1], TINY[2]) { glow_line(1.0, radius, [color[0], color[1], color[2], alpha]) }
}

fn place(node, x, y, z) { node.update_transform([x, y, z], ZERO, ONE) }
fn hide(node) { node.update_transform(ZERO, ZERO, TINY) }

fn centimetres(metres) { return "err " + Math.round(metres * 100.0) + " cm" }

fn motion_blending_board() {
    let title = words("MULTIPLAYER MOTION BLENDING", -2.45, 1.38, 0.1, INK)
    let tag = words("/ proposal", 0.35, 1.36, 0.05, MUTED)
    let subtitle = words("Slowed down: the game sends 20 updates a second, not 3. Packets take 0.12 s. Faint dots: where the host really is.", -2.45, 1.22, 0.042, MUTED)
    let lane_names = [
        "HOST: the truth, sending 3 updates a second",
        "TODAY: jump to each update as it arrives",
        "VELOCITY ONLY: jump, then coast at v",
        "PROPOSED: blend toward p + v*T + a*T*T/2"
    ]
    let lane_colors = [HOST, TODAY, COAST, BLEND]
    let labels = []
    let readouts = []
    for i in range(4) {
        labels.push(words(lane_names[i], LANE_CX - LANE_HALF, LANES[i] + 0.22, 0.05, lane_colors[i]))
        if i > 0 { readouts.push(words("err -", 0.55, LANES[i] + 0.05, 0.045, lane_colors[i])) }
    }
    let steps_heading = words("THE PROPOSAL, STEP BY STEP", STEPS_X, 1.0, 0.042, MUTED)
    let step_texts = [
        "1 A correction arrives:\n  position p, velocity v,\n  acceleration a",
        "2 Predict the host after T:\n  target = p + v*T + a*T*T/2",
        "3 Steer there over T:\n  v = (target - shown) / T",
        "4 Keep moving: the next\n  correction lands as T ends.\n  None for a while? Settle."
    ]
    // Lines in each step, to centre its text on its card.
    let step_lines = [3, 2, 2, 3]
    let cards = []
    let card_words = []
    for i in range(4) {
        cards.push(plane(STEPS_X + STEPS_WIDTH / 2.0, CARD_YS[i], STEPS_WIDTH, 0.38, 0.005, CARD))
        card_words.push(words(step_texts[i], STEPS_X + 0.06, CARD_YS[i] + step_lines[i] * 0.048 / 2.0, 0.048, INK))
    }
    let now_heading = words("NOW:", STEPS_X, -0.82, 0.05, BLEND)
    let now_title = words("STEADY", STEPS_X + 0.25, -0.82, 0.05, INK)
    let now_detail = words("The host swings to and fro;\nevery turn is an acceleration.", STEPS_X, -0.92, 0.045, MUTED)
    let strip_label = words("BLEND WINDOWS: each correction starts one over T; the next takes over", LANE_CX - LANE_HALF, -1.26, 0.038, MUTED)

    // Moving glows. Receivers are lanes 1-3; their ghosts show the host.
    let host_dot = dot(0.09, HOST, 1.0)
    let ghosts = [dot(0.06, HOST, 0.3), dot(0.06, HOST, 0.3), dot(0.06, HOST, 0.3)]
    let markers = [dot(0.09, TODAY, 1.0), dot(0.09, COAST, 1.0), dot(0.09, BLEND, 1.0)]
    let target_dot = dot(0.05, BLEND, 0.6)
    let aim = stretch_line(0.012, BLEND, 0.5)
    // Packets in flight: one dot per client lane, all falling together.
    let packets = []
    let packet_dots = []
    for i in range(3) {
        let dots = [dot(0.04, PACKET, 0.9), dot(0.04, PACKET, 0.9), dot(0.04, PACKET, 0.9)]
        for d in dots { packet_dots.push(d) }
        packets.push({ active = false sent = 0.0 x = 0.0 v = 0.0 a = 0.0 dots = dots })
    }
    // The strip scrolls left as one node; windows are placed in its frame
    // at (arrival time x STRIP_SPEED) and recycled oldest first.
    let windows = []
    for i in range(STRIP_COUNT) {
        windows.push({ at = -100.0 tick = dot(0.035, BLEND, 0.9) bar = stretch_line(0.014, BLEND, 0.55) })
    }
    let cursor = T.position(STEPS_X - 0.07, CARD_YS[0], GLOW_Z) {
        Transition { duration_beats(0.6) ease_in_out_sine() replace_same_target() }
        glow_point(0.06, [BLEND[0], BLEND[1], BLEND[2], 1.0])
    }
    let strip = T {
        name = "motion_blending_strip"
        for window in windows { window.tick }
        for window in windows { window.bar }
    }

    let backing = plane(0.0, 0.0, BOARD_WIDTH, BOARD_HEIGHT, 0.0, PANEL)
    let yaw = Math.atan2(BOARD_FACES[0] - BOARD_AT[0], BOARD_FACES[2] - BOARD_AT[2])
    let root = T.position(BOARD_AT[0], BOARD_AT[1], BOARD_AT[2]).rotation(0.0, yaw, 0.0) {
        name = "motion_blending_board"
        Raycastable.disabled()
        Selectable.off()
        backing.node
        for card in cards { card.node }
        title.node
        tag.node
        subtitle.node
        steps_heading.node
        for label in labels { label.node }
        for readout in readouts { readout.node }
        for card in card_words { card.node }
        now_heading.node
        now_title.node
        now_detail.node
        strip_label.node
        T {
            name = "motion_blending_glows"
            glow_material
            for y in LANES {
                T.position(LANE_CX, y, GLOW_Z - 0.005) { glow_line(2.0 * LANE_HALF + 0.1, 0.012, [MUTED[0], MUTED[1], MUTED[2], 0.25]) }
            }
            host_dot
            for ghost in ghosts { ghost }
            for marker in markers { marker }
            target_dot
            aim
            for d in packet_dots { d }
            cursor
            strip
        }
    }

    let sim = {
        now = 0.0 host_time = 0.0 phase = 0.0 send_timer = 0.0 dropping = false
        today = 0.0 coast = { x = 0.0 v = 0.0 }
        blend = { x = 0.0 bv = 0.0 since = 100.0 v = 0.0 a = 0.0 target = 0.0 }
        errors = [0.0, 0.0, 0.0] next_window = 0 window_row = 0
    }

    fn lane_x(x) { return LANE_CX + Math.clamp(x, -LANE_HALF, LANE_HALF) }

    fn host_state() {
        let w = 2.0 * Math.pi / PERIOD
        let angle = w * sim.host_time + sim.phase
        return { x = AMPLITUDE * Math.sin(angle) v = AMPLITUDE * w * Math.cos(angle) a = -AMPLITUDE * w * w * Math.sin(angle) }
    }

    fn add_window() {
        let window = windows[sim.next_window]
        sim.next_window = (sim.next_window + 1) % STRIP_COUNT
        sim.window_row = 1 - sim.window_row
        window.at = sim.now
        let start = sim.now * STRIP_SPEED
        let length = T_BLEND * STRIP_SPEED
        place(window.tick, start, -1.05, 0.0)
        // Alternate rows, so overlapping windows show side by side.
        window.bar.update_transform([start + length / 2.0, -1.13 - 0.06 * sim.window_row, 0.0], ZERO, [length, 1.0, 1.0])
    }

    // A packet lands in all three client lanes at once.
    fn arrive(packet) {
        packet.active = false
        for d in packet.dots { hide(d) }
        sim.today = packet.x
        sim.coast.x = packet.x
        sim.coast.v = packet.v
        let blend = sim.blend
        if Math.abs(packet.x - blend.x) > SNAP { blend.x = packet.x }
        blend.target = packet.x + packet.v * T_BLEND + 0.5 * packet.a * T_BLEND * T_BLEND
        blend.bv = (blend.target - blend.x) / T_BLEND
        blend.v = packet.v
        blend.a = packet.a
        blend.since = 0.0
        add_window()
        for i in range(3) { readouts[i].text.set_text(centimetres(sim.errors[i])) }
    }

    fn send(host) {
        for packet in packets {
            if !packet.active {
                packet.active = true
                packet.sent = sim.now
                packet.x = host.x
                packet.v = host.v
                packet.a = host.a
                return
            }
        }
    }

    fn tick(dt) {
        sim.now = sim.now + dt
        sim.host_time = sim.host_time + dt
        let host = host_state()
        place(host_dot, lane_x(host.x), LANES[0], GLOW_Z)
        for i in range(3) { place(ghosts[i], lane_x(host.x), LANES[i + 1], GLOW_Z) }

        sim.send_timer = sim.send_timer + dt
        if sim.send_timer >= SEND {
            sim.send_timer = sim.send_timer - SEND
            if !sim.dropping { send(host) }
        }
        for packet in packets {
            if packet.active {
                let age = sim.now - packet.sent
                if age >= LATENCY { arrive(packet) } else {
                    let f = age / LATENCY
                    for i in range(3) {
                        place(packet.dots[i], lane_x(packet.x), LANES[0] + (LANES[i + 1] - LANES[0]) * f, GLOW_Z + 0.01)
                    }
                }
            }
        }

        // Velocity only coasts on; the blend steers over T, then follows the
        // last correction's motion, easing to a stop after SETTLE.
        sim.coast.x = Math.clamp(sim.coast.x + sim.coast.v * dt, -LANE_HALF, LANE_HALF)
        let blend = sim.blend
        blend.since = blend.since + dt
        if blend.since <= T_BLEND {
            blend.x = blend.x + blend.bv * dt
        } else {
            let fade = 1.0 - Math.smoothstep(blend.since, SETTLE, SETTLE + 0.4)
            blend.x = blend.x + (blend.v + blend.a * blend.since) * fade * dt
        }
        blend.x = Math.clamp(blend.x, -LANE_HALF, LANE_HALF)

        let shown = [sim.today, sim.coast.x, blend.x]
        for i in range(3) {
            place(markers[i], lane_x(shown[i]), LANES[i + 1], GLOW_Z + 0.005)
            let error = Math.abs(Math.clamp(shown[i], -LANE_HALF, LANE_HALF) - Math.clamp(host.x, -LANE_HALF, LANE_HALF))
            sim.errors[i] = sim.errors[i] + (error - sim.errors[i]) * Math.min(1.0, dt * 1.5)
        }
        if blend.since <= T_BLEND {
            let from = lane_x(blend.x)
            let to = lane_x(blend.target)
            place(target_dot, to, LANES[3], GLOW_Z)
            aim.update_transform([(from + to) / 2.0, LANES[3], GLOW_Z - 0.002], ZERO, [Math.max(Math.abs(to - from), 0.002), 1.0, 1.0])
        } else {
            hide(target_dot)
            hide(aim)
        }

        strip.update_transform([LANE_CX + LANE_HALF - sim.now * STRIP_SPEED, 0.0, GLOW_Z], ZERO, ONE)
        for window in windows {
            if window.at > -50.0 && sim.now - window.at > 2.0 * LANE_HALF / STRIP_SPEED {
                window.at = -100.0
                hide(window.tick)
                hide(window.bar)
            }
        }
    }

    fn show_step(index) {
        for i in range(4) {
            let c = CARD
            if i == index { c = CARD_LIT }
            cards[i].surface.set_color([c[0], c[1], c[2], 1.0])
        }
        place(cursor, STEPS_X - 0.07, CARD_YS[index], GLOW_Z)
    }

    fn scenario(name, detail) {
        now_title.text.set_text(name)
        now_detail.text.set_text(detail)
    }

    fn set_dropping(on) { sim.dropping = on }
    // Half a swing on: the host is suddenly on the other side.
    fn teleport() { sim.phase = sim.phase + Math.pi }

    return { root = root tick = tick show_step = show_step scenario = scenario set_dropping = set_dropping teleport = teleport }
}

let board = motion_blending_board()
board.root
on_global("FrameTick", fn(event) { board.tick(Math.min(event.dt_sec, 0.1)) })

fn show_step(index) { board.show_step(index) }
fn steady() {
    board.set_dropping(false)
    board.scenario("STEADY", "The host swings to and fro;\nevery turn is an acceleration.")
}
fn lose_packets() {
    board.set_dropping(true)
    board.scenario("PACKETS LOST", "Velocity only coasts off;\nthe blend follows, then settles.")
}
fn packets_back() {
    board.set_dropping(false)
    board.scenario("PACKETS BACK", "Every lane picks the host up\nagain on the next update.")
}
fn teleport() {
    board.teleport()
    board.scenario("TELEPORT", "Past 1 m the blend snaps,\nas a respawn should.")
}

// Beats at the default 120 bpm: two a second. The steps: 2 s each.
Animation.looping().length(16.0) {
    Keyframe.at(0.0) { show_step(0) }
    Keyframe.at(4.0) { show_step(1) }
    Keyframe.at(8.0) { show_step(2) }
    Keyframe.at(12.0) { show_step(3) }
}
// In parallel, what the host does: 20 s round.
Animation.looping().length(40.0) {
    Keyframe.at(0.0) { steady() }
    Keyframe.at(16.0) { lose_packets() }
    Keyframe.at(19.0) { packets_back() }
    Keyframe.at(26.0) { teleport() }
    Keyframe.at(31.0) { steady() }
}

// ---------------------------------------------------------------------------
// You: a Mitten (voice drives the mouth), on the walkway 8.5 m from the
// fountain, facing it (-x), with the diagram to your left.
let microphone = AudioInput {}
let voice_level = Amplitude.rolling_window(0.080).highpass(120.0).highpass_resonance(0.707).from(microphone) {}
let mouth_tuning = { center_rms = 0.0475 range_rms = 0.085 amount = 1.0 }
let local = make_rooftop_player({
    prefix = "local" local_player = true avatar = "mitten" use_xr = true use_desktop = false
    camera_far = 120.0 voice_level = voice_level mouth_tuning = mouth_tuning
})
let spawn = [4.5, 0.0, 0.0]
local.root.update_transform(spawn)
local.locomotion
XR.on()
on_global("XrButtonDown", fn(event) { if event.control == "ButtonY" { local.toggle_camera_view() } })

// Falling off any platform puts you back by the spawn.
fall_respawn("fountain_fall_respawn", { min_x = 3.0 max_x = 6.0 min_z = -1.0 max_z = 1.0 }, 0.0, 25.0)

// The Panels dock by the spawn, turned to face the fountain.
let panels = player_dock({
    prefix = "fountain" at = spawn yaw = Math.pi / 2.0 local = local use_xr = true use_desktop = false
    choices = [{ id = "mitten" label = "Mitten" }, { id = "lumae" label = "Lumae" },
        { id = "miku" label = "Miku" }, { id = "succubus" label = "Succubus" }]
})
panels.root
