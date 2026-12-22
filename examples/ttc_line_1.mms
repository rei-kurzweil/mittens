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
import { ttc_line_1 } from "../assets/components/ttc_line_1_route.mms"

// TTC Line 1, blocked out underground: Union (a full-length side-platform
// station) in the middle of a U. From each end a big quarter bend turns
// the line north: on the left twelve tunnel pieces to St Andrew, on the
// right five times as far with King, Queen, Dundas, College, Wellesley,
// Sherbourne, Rosedale, St Clair and Eglinton (shorter stations for now)
// and three tunnel pieces between each. Tunnels have safety alcoves to
// step into. Every station and tunnel piece is a room: only those within
// two links of yours are drawn (Graphics settings > Rooms > Room depth
// shifts that). A train rolls into Union 10 s after you arrive, stops,
// heads back up the line and comes in again. No outside yet, so no sky.
//
//   cargo run --release -- load examples/ttc_line_1.mms
//
// Desktop (MITTENS_VIEW=desktop): WASD + mouse, V toggles the third-person
// camera. XR: sticks move, Y toggles it.
//
// The line: assets/components/ttc_line_1_route.mms (stations:
// subway_station_platform.mms, bends: subway_tunnel.mms, straight tunnels:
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
AL.rgb(0.22, 0.21, 0.20)

let line = ttc_line_1({ name = "ttc_line_1" })
line.root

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
if use_desktop {
    // Mouse look without holding a button: Escape frees the pointer, a left
    // click in the window takes it again.
    PointerLock() { name = "ttc_line_1_pointer_lock" }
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
