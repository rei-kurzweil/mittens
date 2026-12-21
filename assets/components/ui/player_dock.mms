import { avatar_picker_panel } from "../panels/avatar_picker_panel.mms"
import { avatar_settings_panel } from "../panels/avatar_settings_panel.mms"
import { input_settings_panel } from "../panels/input_settings_panel.mms"
import { graphics_settings_panel } from "../panels/graphics_settings_panel.mms"
import { network_settings_panel } from "../panels/network_settings_panel.mms"
import { mirror_panel } from "../panels/mirror_panel.mms"
import { dock, dock_dropzone } from "./dock.mms"

// The Panels dock most scenes put by the spawn (as Bliss and Minimal Town
// do): it opens the avatar picker and the mirror, input, humanoid (avatar
// settings: desired height, floor calibration, third-person view), graphics
// and network panels on demand. Collapse it from its title bar, or grab the
// title bar into the slot in front of the player to carry it along.
//
// Everything is placed relative to `at` ([x, y, z], on the floor where the
// player stands at spawn) turned by `yaw`; the player faces -Z of that frame,
// the panels stand in front, the dock to the left.
//
// options:
//   prefix (names), at, yaw, local (make_rooftop_player's local player),
//   use_xr, use_desktop, choices ([{ id, label }], the avatars to offer),
//   on_avatar_selected(choice) (optional: e.g. to reset health; the dock
//   already asks the player to switch), panels (optional: the ids to offer,
//   of "avatar", "mirror", "input", "humanoid", "graphics", "network";
//   all by default; e.g. leave out the mirror where mirrors don't render)
//   material (optional UI material for the dock and its panels)
//   extra_items (optional: one more group of dock items, e.g. an Editor item)
//   foveation_only, mobile (optional: passed to the graphics panel; mobile
//   for the Android renderer's refresh, foveation, skinning and glow rows)
// Returns { root (attach it), report(message) (the picker's status line) }.
type PlayerDockOptions = {
    prefix: str
    at: vec3
    yaw?: f32   // default 0.0
    local: any
    use_xr: bool
    use_desktop: bool
    choices: any
    on_avatar_selected?: any
    panels?: any   // default all
    material?: any
    extra_items?: any
    foveation_only?: bool   // default false
    mobile?: bool   // default false
}

export fn player_dock(options: PlayerDockOptions) -> any {
    let prefix = options.prefix
    let local = options.local
    let use_xr = options.use_xr
    let use_desktop = options.use_desktop
    let material = options["material"]
    let yaw = 0.0
    if options["yaw"] != null { yaw = options.yaw }
    let at = options.at
    let picker_status = { text = local.avatar_id() + " is active" }
    fn report(message: str) {
        picker_status.text = message
        let line = query("#" + prefix + "_avatar_picker_status")
        if line { line.set_text(message) }
        let shared_line = query("#avatar_picker_status")
        if shared_line { shared_line.set_text(message) }
    }
    fn select(choice: str) {
        local.select_avatar(choice, fn(message, success) {
            if success == true && options["on_avatar_selected"] { options.on_avatar_selected(choice) }
            report(message)
        })
    }
    let calibration = { file = null }
    if use_xr {
        calibration.file = XrSettings.floor.default_file()
        XrSettings.floor.set_correction_meters(XrSettings.floor.correction_meters({ file = calibration.file }))
    }
    fn apply_height() { local.apply_desired_height(report) }
    on_global("DataEvent", fn(event) {
        if event == "AvatarSettingsChanged" { apply_height() }
    })

    let panels = T {
        name = prefix + "_dock_panels"
        if material { material }
    }
    let items = {
        avatar = { id = "avatar" label = "Avatar" root_name = prefix + "_avatar_picker"
            position = [0.0, 2.0, -2.2]
            build = fn() {
                let picker = avatar_picker_panel({
                    root_name = prefix + "_avatar_picker"
                    status = picker_status.text
                    choices = options.choices
                    on_select = select
                })
                return T.position(-picker.width / 2.0, 0.0, 0.0) { picker.root }
            } }
        mirror = { id = "mirror" label = "Mirror" root_name = prefix + "_mirror_frame"
            position = [3.4, 1.4, -1.4] rotation = [0.0, -Math.pi / 4.0, 0.0]
            build = fn() { return mirror_panel({ name = prefix + "_mirror", width = 2.8, height = 1.6, quality = 1024 }) } }
        input = { id = "input" label = "Input" root_name = prefix + "_input_settings"
            position = [1.2, 2.3, -2.2]
            build = fn() { return input_settings_panel({ root_name = prefix + "_input_settings" }) } }
        humanoid = { id = "humanoid" label = "Humanoid" root_name = prefix + "_avatar_settings"
            position = [-4.65, 2.3, -2.2]
            build = fn() {
                return avatar_settings_panel({
                    root_name = prefix + "_avatar_settings"
                    show_xr = use_xr
                    calibration_file = calibration.file
                    material = material
                    on_height_recommitted = apply_height
                    camera_view = local.camera_view
                })
            } }
        graphics = { id = "graphics" label = "Graphics" root_name = prefix + "_graphics_settings"
            position = [-3.0, 2.3, -3.4]
            build = fn() { return graphics_settings_panel({
                root_name = prefix + "_graphics_settings" material = material
                foveation_only = options["foveation_only"] == true
                mobile = options["mobile"] == true
            }) } }
        network = { id = "network" label = "Network" root_name = prefix + "_network_settings"
            position = [2.8, 2.3, -3.4]
            build = fn() { return network_settings_panel({ root_name = prefix + "_network_settings" }) } }
    }
    // The dock's two groups, keeping only the panels asked for.
    fn offered_groups() -> any {
        let all = [[items.avatar, items.mirror], [items.input, items.humanoid, items.graphics, items.network]]
        // options.extra_items: one more group of dock items from the scene.
        if options["extra_items"] { all.push(options.extra_items) }
        let wanted = options["panels"]
        if !wanted { return all }
        let out = []
        for group in all {
            let kept = []
            for item in group {
                let keep = false
                for id in wanted { if id == item.id { keep = true } }
                if keep { kept.push(item) }
            }
            if len(kept) > 0 { out.push(kept) }
        }
        return out
    }
    let dock_root = dock({
        root_name = prefix + "_dock"
        material = material
        mount = panels
        groups = offered_groups()
    })
    let root = T.position(at[0], at[1], at[2]).rotation(0.0, yaw, 0.0) {
        name = prefix + "_dock_frame"
        panels
        T.position(-0.8, 1.6, -1.65) { dock_root }
    }
    // Right of and in front of the player, turned to face them.
    let slot = T.position(0.35, 1.25, -0.45).rotation(0.0, -0.66, 0.0) {
        dock_dropzone({ name = prefix + "_dock_slot" })
    }
    local.root.attach(slot)
    if use_desktop { local.watch_pointer(query("[name='local_desktop_pointer']"), "desktop") }
    if use_xr {
        local.watch_pointer(query("[name='local_left_pointer']"), "left")
        local.watch_pointer(query("[name='local_right_pointer']"), "right")
    }
    return { root = root report = report }
}
