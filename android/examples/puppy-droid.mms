// The puppy room on the Android renderer: the beige hallway and the pink
// bedroom (golden window splats, the door left ajar with its light fan, the
// princess bed and teddy bears), without the pool rooms (the hall's right
// leg ends in a wall). You play the rooftop player's skinned avatar; the
// Panels dock round the corner in the hall's left leg changes avatar and
// opens the humanoid, input and graphics panels (no mirror: the Android
// renderer has none). Single player.
//
// Launch it from the launcher after android/packaging/sync-project.sh.
// Unsupported material bases fail loudly on this renderer: if the scene
// returns to the launcher with an error, that names what to replace.
import { make_rooftop_player } from "../../assets/components/characters/rooftop_player.mms"
import { fall_respawn } from "../../assets/components/fall_respawn.mms"
import { puppy_room } from "../../assets/components/rooms/puppy_room/puppy_room.mms"
import { player_dock } from "../../assets/components/ui/player_dock.mms"
import { shell_ui_material } from "../../assets/components/mitten_droid/ui.mms"

BGC.rgba(0.02, 0.02, 0.03, 1.0)
AL.rgb(0.035, 0.03, 0.04)

// STAGE space: y = 0 is the headset's calibrated floor. Apply the shared
// floor correction saved from the Humanoid panel (here or in the launcher).
let xr_calibration_file = XrSettings.floor.default_file()
XrSettings.floor.set_correction_meters(XrSettings.floor.correction_meters({file = xr_calibration_file}))

let local = make_rooftop_player({
    prefix = "local" local_player = true avatar = "mitten" use_xr = true use_desktop = false camera_far = 60.0
    pointer_material = shell_ui_material()
    // The engine's emote wheel uses desktop material components.
    emote_wheel = false
})
local.label.set_text("You")

// Lamps unlit (no emissive base here), no pool rooms.
let room = puppy_room(local.root, { pools = false mobile = true })
room.sky
room.root

local.root.update_transform(room.spawn)
local.locomotion
on_global("XrButtonDown", fn(event) {
    if event.control == "ButtonY" { local.toggle_camera_view() }
})

fall_respawn("puppy_droid_fall_respawn", { min_x = room.spawn[0] - 0.3 max_x = room.spawn[0] + 0.3
    min_z = room.spawn[2] - 0.3 max_z = room.spawn[2] + 0.3 }, 0.0, 25.0)

// The Panels dock in the hall's left leg, round the corner from the spawn.
let panels = player_dock({
    prefix = "puppy_droid" at = room.dock_at yaw = room.dock_yaw local = local use_xr = true use_desktop = false
    choices = [{ id = "mitten" label = "Mitten" }, { id = "lumae" label = "Lumae" },
        { id = "miku" label = "Miku" }, { id = "succubus" label = "Succubus" }]
    panels = ["avatar", "input", "humanoid", "graphics"]
    material = shell_ui_material()
    foveation_only = true
})
panels.root

on_global("FrameTick", fn(event) {
    room.door.tick(event.dt_sec)
    room.tick(event.dt_sec)
})
