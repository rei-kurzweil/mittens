// The Subway Station map's measurements (examples/subway-station.mms), shared
// by its terrain (subway_loop_terrain), stations (subway_loop_stations) and
// trains. Metres; y up.
//
// Two concentric circular tracks round the origin carry a train each. The
// south half (z > 0) runs in the open on a grass terrace (top y = 0) that
// ends in dirt banks down to a wide grass plain (y = -3). The north half
// (z < 0) runs in a tunnel under the mountain, a plateau whose dirt cliff
// faces south along z = 0 and whose grassy top is at y = 15; each side of
// the loop leaves the cliff through a double-track portal.
//
// Angles are yaw, as for railroad_arc and the train pivots: angle a puts a
// point at radius r at (r cos a, -r sin a), so the tunnel half is a in
// (0, pi) and the station's middle is a = pi / 2, at (0, -r).
//
// The lower station straddles the tracks at a = pi / 2: an island platform
// between them in a rectangular hall. Stairs from the platform's middle rise
// to the upper station, a side platform beside a straight line that crosses
// above the lower one along Z, dead-ended in its tunnel both ways.
export fn subway_loop_layout() {
    let rail_y = 0.56
    let car_floor = 0.95
    let slab_top = 7.0
    return {
        inner_radius = 38.0
        outer_radius = 50.0
        // Ballast top; the rail tops are rail_y.
        ballast_top = 0.3
        rail_y = rail_y
        gauge = 1.435
        car_floor = car_floor
        terrace = { min_x = -70.0 max_x = 70.0 max_z = 70.0 y = 0.0 }
        plain_y = -3.0
        mountain = { min_x = -90.0 max_x = 90.0 min_z = -90.0 top = 15.0 face = 1.0 }
        // The lower tunnel: an annulus of walls, its ceiling slab on top.
        tunnel = { inner = 34.5 outer = 53.5 height = 6.0 slab_top = slab_top }
        // The lower station hall, and its island platform between the tracks
        // (edges 1.6 m from each track's centre), platform_half_x either side
        // of x = 0.
        hall = { min_x = -18.0 max_x = 18.0 min_z = -58.0 max_z = -28.0 }
        platform = { inner = 39.6 outer = 48.4 top = rail_y + car_floor half_x = 16.0 }
        // Stairs up from the platform's middle along +X.
        stairs = { foot_x = -6.0 z = -44.0 width = 2.4 steps = 40 run = 11.2 }
        // The upper level: its floor is the lower slab's top; the line runs
        // along Z at x, its platform west of it (to platform_edge).
        upper = {
            floor = slab_top rail_y = slab_top + rail_y platform_top = slab_top + rail_y + car_floor
            ceiling = 13.0 x = 12.1 platform_edge = 10.4 tunnel_min_x = 9.0 tunnel_max_x = 15.5
            min_z = -86.0 max_z = -4.0
        }
        station_angle = Math.pi / 2.0
    }
}
