import { dock } from "./dock.mms"
import { graphics_settings_panel } from "../panels/graphics_settings_panel.mms"
import { input_settings_panel } from "../panels/input_settings_panel.mms"
import { network_settings_panel } from "../panels/network_settings_panel.mms"
import { xr_settings_panel } from "../panels/xr_settings_panel.mms"

type SettingsDockOptions = { prefix: str, calibration_file: any, show_xr?: bool }

// Settings for scenes with their own player rig. Place the returned dock
// where the player can reach it. Panels open beside it in the same frame.
export fn settings_dock(options: SettingsDockOptions) -> any {
    let prefix = options.prefix
    let mount = T { name = prefix + "_settings_panels" }
    let xr_name = prefix + "_xr_settings"
    let graphics_name = prefix + "_graphics_settings"
    let input_name = prefix + "_input_settings"
    let network_name = prefix + "_network_settings"
    let items = []
    if options["show_xr"] != false {
        items.push({ id = "xr" label = "XR settings" root_name = xr_name position = [0.85, 0.0, 0.0]
            build = fn() { return xr_settings_panel({ root_name = xr_name calibration_file = options.calibration_file }) } })
    }
    items.push({ id = "graphics" label = "Graphics" root_name = graphics_name position = [-2.75, 0.0, 0.0]
        build = fn() { return graphics_settings_panel({ root_name = graphics_name }) } })
    items.push({ id = "input" label = "Input" root_name = input_name position = [3.65, 0.0, 0.0]
        build = fn() { return input_settings_panel({ root_name = input_name }) } })
    items.push({ id = "network" label = "Network" root_name = network_name position = [0.85, -1.1, 0.0]
        build = fn() { return network_settings_panel({ root_name = network_name }) } })
    return T {
        mount
        dock({ root_name = prefix + "_dock" mount = mount groups = [items] })
    }
}
