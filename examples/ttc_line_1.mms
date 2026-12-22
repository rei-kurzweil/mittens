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
import { xr_settings_panel } from "../assets/components/panels/xr_settings_panel.mms"
import { subway_station_platform } from "../assets/components/subway_station_platform.mms"
import { subway_tunnel_straight, subway_tunnel_bend } from "../assets/components/subway_tunnel.mms"

// TTC Line 1, a first piece: one side-platform station (two platforms, the
// two tracks between them) with the line running north out of it into a
// big quarter-circle bend west, the way Line 1 swings round right after
// Union, then on west to a wall; south of the station a short stub ends in
// a wall too. The bend is four pieces, each streamed through its own LOD.
// No train yet, and no outside: there's no sky to load until there's
// somewhere outside to go.
//
//   cargo run --release -- load examples/ttc_line_1.mms
//
// Desktop (MITTENS_VIEW=desktop): WASD + mouse, V toggles the third-person
// camera. XR: sticks move, Y toggles it.
//
// The station: assets/components/subway_station_platform.mms; tunnels:
// subway_tunnel.mms; tube lights: platform_tube_light.mms.

// Local voice drives Mitten's mouth. Stays neutral without a microphone.
let microphone = AudioInput {}
let voice_level = Amplitude.rolling_window(0.080).highpass(120.0).highpass_resonance(0.707).from(microphone) {}
let mouth_tuning = { center_rms = 0.0475 range_rms = 0.085 amount = 1.0 }

RendererSettings { window_visible(use_desktop) window_size(1280, 800) }
// Eye/blink clip timestamps in the player rig use seconds converted to beats.
Clock.bpm(120.0)
BGC.rgba(0.02, 0.02, 0.025, 1.0)
// Underground: a low, slightly warm ambient; the tube lights do the rest.
AL.rgb(0.22, 0.21, 0.20)

let STATION_LENGTH = 150.0
let BEND_RADIUS = 80.0

let station = subway_station_platform({ name = "ttc_union" length = STATION_LENGTH })
station.root

// North: the bend west, then a straight run to a wall.
let bend = subway_tunnel_bend({ name = "ttc_union_bend" radius = BEND_RADIUS turn = "left" })
let north = T.position(0.0, 0.0, STATION_LENGTH / 2.0) {
    name = "ttc_line_1_north"
    bend.root
    T.position(bend.exit.position[0], 0.0, bend.exit.position[2]).rotation(0.0, bend.exit.yaw, 0.0) {
        subway_tunnel_straight({ name = "ttc_union_west_run" length = 60.0 end_wall = true })
    }
}
north

// South: a short stub, walled at its end.
T.position(0.0, 0.0, -STATION_LENGTH / 2.0).rotation(0.0, Math.pi, 0.0) {
    name = "ttc_line_1_south"
    subway_tunnel_straight({ name = "ttc_union_south_stub" length = 40.0 end_wall = true })
}

// Start on the east platform, facing the tracks.
let local = make_rooftop_player({ prefix = "local" local_player = true avatar = "mitten" use_xr = use_xr use_desktop = use_desktop voice_level = voice_level mouth_tuning = mouth_tuning })
local.label.set_text("")
local.root.update_transform([7.0, 0.0, 0.0])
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
// V (desktop) or Y (XR) toggles the third-person camera.
if use_desktop {
    on_global("KeyUp", fn(event) { if event.code == "KeyV" { local.toggle_camera_view() } })
    // Mouse look without holding a button: Escape frees the pointer, a left
    // click in the window takes it again.
    PointerLock.new() { name = "ttc_line_1_pointer_lock" }
}
if use_xr {
    on_global("XrButtonDown", fn(event) {
        if event.control == "ButtonY" { local.toggle_camera_view() }
    })
}
if use_xr {
    let xr_calibration_file = XrSettings.floor.default_file()
    XrSettings.floor.set_correction_meters(XrSettings.floor.correction_meters({file = xr_calibration_file}))
    T.position(8.5, 1.4, -3.0) {
        xr_settings_panel({ root_name = "ttc_line_1_xr_settings", calibration_file = xr_calibration_file })
    }
}
if !use_xr {
    // Scripted hand targets keep the desktop arms posed without tracking hardware.
    local.left_driver.set_pose_valid(true)
    local.right_driver.set_pose_valid(true)
}
