// Minimal Town for the plasma benchmark (profile_minimal_town_plasma in
// src/engine/graphics/vulkano_town_profile.rs, docs/task/minimal-town-plasma-benchmark.md).
// The same buildings and fight as examples/minimal-town.mms (the playable
// scene) with no window, headset, network peer or panels: the harness renders
// both eyes offscreen from the local player's head.
//
// Scenario: the local player is Miku holding a plasma rifle in the right hand
// on the main roof; three NPC Mittens join (the squad's first three slots).
// After BENCH_WARMUP seconds it cycles four BENCH_SEGMENT-second segments:
//   look       standing, facing the Mitten base
//   walk       a small circle, the view sweeping a little
//   fire       standing, firing (1.2 s bursts, 0.6 s apart, under overheat)
//   walk_fire  both
// The NPCs fight throughout; their hits on the player land on nothing.
// The harness replaces the two BENCH_ lines below from its environment.
let BENCH_WARMUP = 8.0
let BENCH_SEGMENT = 6.0

import { make_rooftop_player } from "../assets/components/characters/rooftop_player.mms"
import { minimal_town_buildings } from "../assets/components/towns/minimal_town_buildings.mms"
import { minimal_town_arena } from "../assets/components/towns/minimal_town_arena.mms"

RendererSettings { window_visible(false) window_size(1280, 800) }
Clock.bpm(120.0)
BGC.rgba(0.68, 0.56, 0.84, 1.0)
RenderGraph {
    EmissivePass {}
    Bloom { intensity(0.65) radius_ndc(0.035) emissive_scale(1.0) half_res(true) }
}
GraphicsSettings.bloom.toggle(false)
XR.off()

// Solo host: it runs the squad. The socket carries nothing without a peer.
let grab_rank = 1
let town = minimal_town_buildings(grab_rank)
town.root
let layout = town.layout
let roof_x = layout.roof_x
let roof_height = layout.roof_height
let mitten_base = layout.mitten_base
let socket = UdpSocket.bind("0.0.0.0:7011") {}
socket

let local = make_rooftop_player({
    prefix = "local" local_player = true avatar = "miku" use_xr = false use_desktop = false
    camera_far = 250.0 opaque_bucket = "near" show_health = true shield_mount = true
})
local.locomotion
// Where a peer's player would be; nobody joins here.
let remote_anchor = T { name = "sakura_twilight_remote_anchor" }
remote_anchor
let arena = minimal_town_arena({
    socket = socket grab_rank = grab_rank is_host = true town = town
    local = local remote_anchor = remote_anchor invulnerable = true
})
arena.root
arena.combat_health.bind(local.health, { set_health = fn(value) {} }, null)

// Three Mittens: the base roof's (machine pistol), the truck's driver (plasma
// rifle) and its gunner (machine pistol).
let squad = arena.squad
squad.press(true)
squad.press(true)
squad.press(true)
let bench_rifle = arena.rifles[0]
let bench_rifle_root = bench_rifle.root
local.right.attach(bench_rifle_root)
bench_rifle_root.update_transform([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0])
// Facing the Mitten base from the main roof.
let BENCH_LOOK_YAW = Math.atan2(roof_x - 0.5 - mitten_base[0], 2.6 - mitten_base[2])
let bench = { t = 0.0 firing = false send_elapsed = 0.0 }
on_global("FrameTick", fn(event) {
    bench.t = bench.t + event.dt_sec
    // As in the playable scene: scripted hand targets, and the 20 Hz tick.
    local.left_driver.set_pose_valid(true)
    local.right_driver.set_pose_valid(true)
    let wave = Math.sin(bench.t * 2.0) * 0.15
    local.left.update_transform([-0.35, -0.35 + wave, -0.25])
    local.right.update_transform([0.35, -0.35 - wave, -0.25])
    bench.send_elapsed = bench.send_elapsed + event.dt_sec
    if bench.send_elapsed >= 0.05 {
        arena.tick(bench.send_elapsed)
        bench.send_elapsed = 0.0
    }

    let s = bench.t - BENCH_WARMUP
    if s < 0.0 { return }
    let segment = Math.floor(s / BENCH_SEGMENT) % 4
    let walking = segment == 1 || segment == 3
    let shooting = segment == 2 || segment == 3
    let x = roof_x - 0.5
    let z = 2.6
    let yaw = BENCH_LOOK_YAW
    if walking {
        let angle = bench.t * 0.9
        x = x + 1.5 * Math.cos(angle)
        z = z + 1.5 * Math.sin(angle)
        yaw = yaw + 0.35 * Math.sin(bench.t * 0.6)
    }
    local.root.update_transform([x, roof_height, z], [0.0, yaw, 0.0], [1.0, 1.0, 1.0])
    let want = shooting && s % 1.8 < 1.2
    if want != bench.firing {
        bench.firing = want
        if want { bench_rifle.use_start(local.root) } else { bench_rifle.use_end() }
    }
})
