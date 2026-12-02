// The Subway Station map's measurements (examples/subway-station.mms), shared
// by its terrain (subway_loop_terrain), stations (subway_loop_stations) and
// train (subway_loop_train). Metres; y up.
//
// The loop: one track shaped like a running track round the origin. Its
// north straight (z = straight_z, x from -straight_half to +straight_half)
// runs under the mountain through the lower station; its south straight
// (z = -straight_z) runs in the open on a grass terrace (top y = 0) that
// ends in dirt banks down to a wide grass plain (y = -3). Two half circles
// (radius curve_radius about (+-straight_half, 0)) join them, each passing
// out through the mountain's south cliff (along z = 0) in its own
// single-track tunnel. The mountain is a plateau with a grassy top rising
// northward from y = 15 at its cliff (mountain.slant radians).
//
// The lower station is a hall round the north straight: a side platform
// north of the track (tiles, a caution line, pillars). Behind the platform a
// stairwell climbs in two flights with a landing between them to the upper
// station, deeper in the mountain: a side platform beside a straight line
// that runs along Z, crossing above the lower line, and dead-ends in its
// tunnel both ways.
export fn subway_loop_layout() {
    let rail_y = 0.56
    let car_floor = 0.95
    let slab_top = 7.0
    let platform_top = rail_y + car_floor
    let upper_platform_top = slab_top + rail_y + car_floor
    let flight_steps = 20
    return {
        straight_half = 30.0
        straight_z = -30.0
        curve_radius = 30.0
        ballast_top = 0.3
        rail_y = rail_y
        gauge = 1.435
        car_floor = car_floor
        terrace = { min_x = -72.0 max_x = 72.0 max_z = 70.0 y = 0.0 }
        plain_y = -3.0
        mountain = { min_x = -90.0 max_x = 90.0 min_z = -90.0 top = 15.0 face = 1.0 slant = 0.1 }
        // Single-track tunnels: walls half_width either side of the track.
        tunnel = { half_width = 3.0 height = 6.0 slab_top = slab_top }
        hall = { min_x = -25.0 max_x = 25.0 min_z = -42.3 max_z = -26.4 }
        // North of the track: its edge 1.6 m from the track's centre.
        platform = { min_x = -23.0 max_x = 23.0 min_z = -42.3 edge_z = -31.6 top = platform_top }
        // The stairwell behind the platform: the first flight climbs +X
        // along near_z, the landing spans the well's east end, the second
        // flight climbs back -X along far_z to the upper platform. Its door
        // from the platform is the well's west end (x from min_x to foot_x).
        stairwell = {
            min_x = -6.0 max_x = 6.0 min_z = -48.0 max_z = -42.3
            foot_x = -3.0 landing_x = 2.6 steps = flight_steps
            near_z = [-44.9, -42.6] far_z = [-47.7, -45.1]
            step_rise = (upper_platform_top - platform_top) / (2.0 * flight_steps)
            step_run = 0.28
        }
        upper = {
            floor = slab_top rail_y = slab_top + rail_y platform_top = upper_platform_top
            ceiling = 13.0 x = 12.0 platform_edge = 10.4 tunnel_min_x = 9.0 tunnel_max_x = 15.0
            min_z = -86.0 max_z = -4.0
            hall = { min_x = -8.0 max_x = 16.0 min_z = -62.0 max_z = -40.0 }
        }
        // The security wing (subway_loop_security): from the upper
        // platform a corridor runs west (z between min_z and max_z) to a
        // stairwell that goes back down in two flights with a landing,
        // westward to the floor (y = 0), then on to the security room's door.
        // A branch off the corridor leads north to the washroom.
        security = {
            min_z = -51.5 max_z = -49.0 ceiling = upper_platform_top + 3.0
            stair_top_x = -24.0 steps = 24 step_run = 0.28 landing = 2.0
            room = { x = -45.5 z = -50.25 width = 8.0 depth = 7.0 height = 3.4 }
            washroom_branch = { min_x = -17.2 max_x = -14.8 min_z = -60.0 }
            washroom = { min_x = -21.0 max_x = -11.0 min_z = -68.0 max_z = -60.0 }
        }
    }
}

// The loop's length.
export fn subway_loop_length(layout) {
    return 4.0 * layout.straight_half + 2.0 * Math.pi * layout.curve_radius
}

// Where the loop is s metres along from the west end of the north straight,
// going east along it: [x, z, yaw], yaw turning local +Z onto the direction
// of travel. The station's middle is at s = straight_half.
export fn subway_loop_point(layout, s) {
    let half = layout.straight_half
    let r = layout.curve_radius
    let straight = 2.0 * half
    let curve = Math.pi * r
    let total = 2.0 * straight + 2.0 * curve
    let d = s - total * Math.floor(s / total)
    // North straight, eastward.
    if d < straight { return [-half + d, -r, Math.pi / 2.0] }
    d = d - straight
    // East half circle, round through +X to the south.
    if d < curve {
        let a = d / r
        return [half + r * Math.sin(a), -r * Math.cos(a), Math.atan2(Math.cos(a), Math.sin(a))]
    }
    d = d - curve
    // South straight, westward.
    if d < straight { return [half - d, r, -Math.pi / 2.0] }
    d = d - straight
    // West half circle, round through -X to the north.
    let a = d / r
    return [-half - r * Math.sin(a), r * Math.cos(a), Math.atan2(-Math.cos(a), -Math.sin(a))]
}
