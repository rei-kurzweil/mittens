// Focus 3 walkthrough using TTC's Union platform, track, and Toronto Rocket.
import { subway_station_platform, SUBWAY_SECTION } from "../../assets/components/subway_station_platform.mms"
import { subway_station_flare, FLARE_LENGTH } from "../../assets/components/subway_station_flare.mms"
import { subway_line_tunnel } from "../../assets/components/subway_line_tunnel.mms"
import { subway_car } from "../../assets/components/trains/subway_car.mms"
import { platform_signal } from "../../assets/components/ttc/platform_signal.mms"

BGC.rgba(0.02, 0.02, 0.025, 1.0)
AL.rgb(0.22, 0.21, 0.20)
GraphicsSettings.foveation.quality("medium")
XR.on()
let floor_file = XrSettings.floor.default_file()
XrSettings.floor.set_correction_meters(XrSettings.floor.correction_meters({ file = floor_file }))

let platform = subway_station_platform({
    name = "union_check_station" label = "Union" length = 90.0
    wall_tiles = "square" layout = "divided" union_east_alcove = true
})
platform.root.attach(platform.east)
platform.root.attach(platform.west)
platform.root

let car = subway_car({ name = "union_check_rocket" doors = true rocket_lights = true })
car.set_doors(1.0, 1.0)
T.position(platform.track_x, SUBWAY_SECTION.rail_y, 0.0) { car.root }

let signal = platform_signal({ name = "union_check_signal" lit = 0 mount = "wall" post = 0.3 })
T.position(platform.section.opening[1] - 0.25, 0.0, -44.0) { signal.root }

let opening = Math.max(-platform.section.opening[0], platform.section.opening[1])
let flare = subway_station_flare({
    name = "union_check_approach" length = FLARE_LENGTH opening_half = opening track_x = platform.track_x
})
let tunnel_start = -45.0 - FLARE_LENGTH
T.position(0.0, 0.0, tunnel_start) { flare.root }
let tunnel = subway_line_tunnel({ name = "union_check_tunnel" length = 30.0 end_wall = true })
T.position(0.0, 0.0, tunnel_start).rotation(0.0, Math.pi, 0.0) { tunnel.root }

// The left XR thumbstick moves the rig from the east platform.
T.position(platform.section.right - 1.2, 0.0, 0.0).rotation(0.0, Math.pi / 2.0, 0.0) {
    name = "union_check_player"
    InputXR.on() {
        InputXRGamepad { hand("left") locomotion() speed(1.4) }
        CXR {}
    }
}
