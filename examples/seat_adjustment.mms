// Seat adjustment: a small driver can't see over a pickup's dashboard. Put the
// green README.md on the truck's seat and sit on it. The garage holds the
// truck, another up on jack stands, work benches, and the book on a rolling
// table with a note saying what to do.
//
// So far the scene only sets this up: a rider still sits on the seat itself,
// wherever the book is.
//
//   cargo run --release -- load examples/seat_adjustment.mms
//   MITTENS_VIEW=desktop cargo run --release -- load examples/seat_adjustment.mms
// Desktop: WASD and mouse look, V toggles camera, right click grabs, sits and
// stands up. XR: grips do. In the dock, Avatar has Flandre, who is small, and
// Humanoid sets any avatar's height.

import { make_rooftop_player } from "../assets/components/characters/rooftop_player.mms"
import { player_dock } from "../assets/components/ui/player_dock.mms"
import { require_leg_rockets_for_flight } from "../assets/components/characters/rocket_flight_equipment.mms"
import { repair_garage } from "../assets/components/rooms/repair_garage.mms"
import { pickup_truck } from "../assets/components/vehicles/pickup_truck.mms"
import { jack_stand } from "../assets/components/vehicles/jack_stand.mms"
import { workbench, rolling_table, ROLLING_TABLE_HEIGHT } from "../assets/components/furniture/garage_benches.mms"
import { readme_book } from "../assets/components/props/readme_book.mms"
import { paper_note } from "../assets/components/props/paper_note.mms"

let requested_view = Env.get("MITTENS_VIEW")
let use_desktop = requested_view == "desktop" || requested_view == "flat"
let use_xr = !use_desktop

RendererSettings { window_visible(use_desktop) window_size(1280, 800) }
Clock.bpm(120.0)
BGC.rgba(0.0, 0.0, 0.0, 1.0)
AL.rgb(0.40, 0.41, 0.44)

repair_garage("seat_adjustment_garage")

// The trucks face the entranceway (-Z), brakes on.
let PARKED = [2.3, 0.0, -2.2]
let RAISED = [-2.9, 0.45, -2.2]
// The underside of a truck's chassis, above its wheels' feet.
let CHASSIS_UNDERSIDE = 0.40

let parked = pickup_truck([1.0, 0.86, 0.34], null, true, { vehicle_id = "garage_parked_pickup" })
T.position(PARKED[0], PARKED[1], PARKED[2]) { name = "seat_adjustment_truck" parked }
parked.query("#pickup_truck").set_control_input({ brake = true })

// The other one hangs there without gravity; the stands only look the part.
let raised = pickup_truck([0.55, 0.70, 0.88], null, false, { vehicle_id = "garage_raised_pickup" })
T.position(RAISED[0], RAISED[1], RAISED[2]) { name = "seat_adjustment_raised_truck" raised }
raised.query("#pickup_truck").set_control_input({ brake = true })
for x in [-0.42, 0.42] {
    for z in [-0.75, 1.55] {
        T.position(RAISED[0] + x, 0.0, RAISED[2] + z) {
            jack_stand("jack_stand_" + x + "_" + z, RAISED[1] + CHASSIS_UNDERSIDE)
        }
    }
}

// Work benches along the left wall, fronts to the room.
for z in [-4.2, -1.2, 1.8] {
    T.position(-6.12, 0.0, z).rotation(0.0, Math.pi / 2.0, 0.0) { workbench("workbench_" + z, 2.6) }
}

// The table, pulled up beside the parked truck's driver's door, a bit askew.
let book = readme_book("readme_book")
let note = paper_note("readme_note", [0.20, 0.25], "Put the green\nbook on the\nseat in the\ntruck, then\nsit on it.", 13.0)
T.position(-0.25, 0.0, -0.7).rotation(0.0, 0.30, 0.0) {
    name = "seat_adjustment_table"
    rolling_table("rolling_table")
    T.position(0.20, ROLLING_TABLE_HEIGHT, 0.02).rotation(0.0, -0.12, 0.0) { book.root }
    T.position(-0.17, ROLLING_TABLE_HEIGHT, 0.05).rotation(0.0, 0.16, 0.0) { note }
}

let spawn = [0.0, 0.02, 4.6]
let microphone = AudioInput {}
let voice = Amplitude.rolling_window(0.080).highpass(120.0).highpass_resonance(0.707).from(microphone) {}
let local = make_rooftop_player({
    prefix = "local", local_player = true, avatar = "mitten", use_xr = use_xr, use_desktop = use_desktop
    camera_far = 60.0, voice_level = voice, mouth_tuning = { center_rms = 0.0475, range_rms = 0.085, amount = 1.0 }
    opaque_bucket = "near"
})
local.root.update_transform(spawn)
if use_desktop {
    I.speed(2.0) {
        name = "local_desktop_locomotion"
        InputTransformMode.forward_z() { fps_rotation() roll_axis_y() pitch_target("../#local_head_target") }
        local.locomotion
    }
    PointerLock() { name = "seat_adjustment_pointer_lock" }
    XR.off()
} else {
    local.locomotion
    XR.on()
}
let xr_gamepad = query("#local_xr_locomotion")
if xr_gamepad { require_leg_rockets_for_flight(local.root, xr_gamepad) }

let panels = player_dock({
    prefix = "seat_adjustment", at = spawn, local = local, use_xr = use_xr, use_desktop = use_desktop
    choices = [
        { id = "mitten", label = "Mitten" }, { id = "miku", label = "Miku" },
        { id = "succubus", label = "Succubus" }, { id = "flandre", label = "Flandre" },
    ]
})
panels.root
