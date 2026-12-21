// The Subway Station map's measurements (examples/subway-station.mms), shared
// by its terrain (subway_loop_terrain), stations (subway_loop_stations) and
// train (subway_loop_train). Metres; y up.
//
// The line (subway_line_segments): one track, not a loop. Under the
// mountain it runs along its station straight (z = straight_z, x from
// -straight_half to +straight_half) and curves out at each end (radius
// curve_radius about (+-straight_half, 0)) through the mountain's south cliff
// (along z = 0), each in its own single-track tunnel. Outside, on a long
// grass terrace (top y = 0) whose dirt banks drop to a wide grass plain
// (y = -3), each end runs straight out a little, then turns away from the
// other: the west end west for a while, the east end east much further. The
// mountain is a plateau with a grassy top rising northward from y = 15 at its
// cliff (mountain.slant radians).
//
// The lower station is a hall round the north straight: a side platform
// north of the track (tiles, a caution line, pillars). Behind the platform a
// stairwell climbs in two flights with a landing between them to the upper
// station, deeper in the mountain: a side platform beside a straight line
// that runs along Z, crossing above the lower line, and dead-ends in its
// tunnel both ways.
export fn subway_loop_layout() -> any {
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
        // Beyond the portals (subway_line_segments): the run straight out of
        // each portal, the radius of the turn after it, and the long runs.
        line = { portal_run = 12.0 turn_radius = 30.0 west_run = 120.0 east_run = 260.0 }
        ballast_top = 0.3
        rail_y = rail_y
        gauge = 1.435
        car_floor = car_floor
        terrace = { min_x = -232.0 max_x = 372.0 max_z = 70.0 y = 0.0 }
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
        // Out the back (subway_back_line): the upper line runs on north from
        // its tunnel's end (upper.min_z) through the mountain's back wall
        // (a portal, its outer face at mouth_z) onto a steel trestle across a
        // cove between two rock headlands (west_cliff, east_cliff: tops below
        // the line), the sea (sea_y) under it and beyond, to a town on a
        // headland at the line's height (town) with its platform east of the
        // track and the track's end at end_z. Behind the mountain (z below
        // mountain.min_z) the plain gives way to the sea.
        back_line = {
            sea_y = -14.0 mouth_z = -92.5 end_z = -205.0
            west_cliff = { min_x = -90.0 max_x = 4.0 min_z = -150.0 top = 3.0 }
            east_cliff = { min_x = 20.0 max_x = 90.0 min_z = -140.0 top = 5.0 }
            town = { min_x = -30.0 max_x = 70.0 min_z = -235.0 max_z = -150.0 }
            platform = { min_x = 15.0 max_x = 20.0 min_z = -195.0 max_z = -165.0 }
        }
        // The security wing (subway_loop_security): from the upper
        // platform a corridor runs west (z between min_z and max_z) to a
        // stairwell that goes back down in two flights with a landing,
        // westward to the floor (y = 0), then on to the security room's door.
        // A tiled hallway from the upper station beside it leads to the
        // washroom and round a bend west to the pool hall. All of it is clear of both
        // lines' tunnels (the upper line runs at x 9 to 15; the lower line's
        // tunnels stay south of z = -33).
        // The boiler room (subway_loop_boiler_room): off the security
        // corridor's south side halfway along, a short hall (south leg
        // x between hall.min_x and hall.max_x, then west along z between
        // hall.min_z and hall.max_z) to a doorway high in the room's east
        // wall, onto a railed platform with a ladder down. The room: dark,
        // floor at the lower station's level, 2.5 times a station's height,
        // clear of the lower hall and the line's west tunnel.
        boiler = {
            hall = { min_x = -21.2 max_x = -18.8 min_z = -40.35 max_z = -37.95 }
            room = { min_x = -44.0 max_x = -26.0 min_z = -44.5 max_z = -33.8 floor = 0.0 ceiling = 15.0 }
        }
        security = {
            min_z = -51.5 max_z = -49.0 ceiling = upper_platform_top + 3.0
            stair_top_x = -24.0 steps = 24 step_run = 0.28 landing = 2.0
            room = { x = -45.5 z = -50.25 width = 8.0 depth = 7.0 height = 3.4 }
            // The tiled hallway: west from the upper station (link, z
            // between min_z and max_z) straight across its north-south leg
            // (washroom_hall) into the washroom; the leg runs north to its
            // bend, then west (z between pool_hall's min_z and max_z) to the
            // pool hall's entrance at pool_hall.min_x.
            link = { min_z = -58.6 max_z = -56.0 }
            washroom_hall = { min_x = -17.2 max_x = -14.8 min_z = -72.4 max_z = -56.0 }
            pool_hall = { min_x = -30.0 min_z = -72.4 max_z = -70.0 }
            // The washroom's middle; its door faces east onto the hallway,
            // in line with the link.
            washroom = { x = -21.5 z = -57.3 width = 10.0 depth = 8.0 }
            // The pool hall (indoor_pool), its entrance at x, its length west
            // (3 m behind the basin for the slide's ladder). Tall enough
            // (hall_height) that its top windows clear the mountain's top
            // and show the sky (subway_pool_footprint).
            pool = { x = -30.0 z = -71.2 width = 8.2 length = 17.0 basin_width = 3.5 basin_length = 9.0
                hall_height = 19.5 }
        }
        // The rocket silo (subway_loop_silo, built only where a scene asks
        // for it): behind the security room's back wall, its axis at x, z,
        // radius to the inside of its wall, from floor to its mouth at top;
        // ring floors at rings' heights. The silo vent leaves at vent_z.
        silo = { x = -57.0 z = -51.0 radius = 5.5 floor = 0.0 top = 18.0 rings = [4.5, 9.0, 13.5] vent_z = -47.2 }
    }
}

// The line, west end to east end, as segments: straight { from, to } ([x, z])
// or arc { center, radius, from, to } (yaw angles: angle a is the point
// center + radius (cos a, -sin a)). From the west end it runs east, turns
// north into the west portal, curves round under the mountain onto the
// station straight, curves out of the east portal heading south, turns east
// and runs on a long way. Each end beyond the portals: a short straight out
// of the portal ("forward a bit"), a turn away from the other end, then a
// long straight (the east one much longer).
export fn subway_line_segments(layout: any) -> any {
    let half = layout.straight_half
    let r = layout.curve_radius
    let out = layout.line.portal_run
    let turn = layout.line.turn_radius
    let px = half + r
    let pi = Math.pi
    return [
        { kind = "straight" from = [-px - turn - layout.line.west_run, out + turn] to = [-px - turn, out + turn] },
        { kind = "arc" center = [-px - turn, out] radius = turn from = -pi / 2.0 to = 0.0 },
        { kind = "straight" from = [-px, out] to = [-px, 0.0] },
        { kind = "arc" center = [-half, 0.0] radius = r from = pi to = pi / 2.0 },
        { kind = "straight" from = [-half, -r] to = [half, -r] },
        { kind = "arc" center = [half, 0.0] radius = r from = pi / 2.0 to = 0.0 },
        { kind = "straight" from = [px, 0.0] to = [px, out] },
        { kind = "arc" center = [px + turn, out] radius = turn from = pi to = 1.5 * pi },
        { kind = "straight" from = [px + turn, out + turn] to = [px + turn + layout.line.east_run, out + turn] },
    ]
}

fn segment_length(segment: any) -> f32 {
    if segment.kind == "straight" {
        let dx = segment.to[0] - segment.from[0]
        let dz = segment.to[1] - segment.from[1]
        return Math.sqrt(dx * dx + dz * dz)
    }
    return Math.abs(segment.to - segment.from) * segment.radius
}

// The line's length.
export fn subway_line_length(layout: any) -> f32 {
    let total = 0.0
    for segment in subway_line_segments(layout) { total = total + segment_length(segment) }
    return total
}

// How far along the line (from its west end) the station's middle is.
export fn subway_line_station(layout: any) -> f32 {
    let segments = subway_line_segments(layout)
    let s = 0.0
    for i in range(4) { s = s + segment_length(segments[i]) }
    return s + layout.straight_half
}

// Where the line is s metres from its west end (clamped to its ends):
// [x, z, yaw], yaw turning local +Z onto the direction toward the east end.
export fn subway_line_point(layout: any, s: f32) -> vec3 {
    let segments = subway_line_segments(layout)
    let d = s
    if d < 0.0 { d = 0.0 }
    let last = len(segments) - 1
    for i in range(len(segments)) {
        let segment = segments[i]
        let length = segment_length(segment)
        if d <= length || i == last {
            if d > length { d = length }
            if segment.kind == "straight" {
                let dx = (segment.to[0] - segment.from[0]) / length
                let dz = (segment.to[1] - segment.from[1]) / length
                return [segment.from[0] + dx * d, segment.from[1] + dz * d, Math.atan2(dx, dz)]
            }
            let sweep = 1.0
            if segment.to < segment.from { sweep = -1.0 }
            let a = segment.from + sweep * d / segment.radius
            // d/da of (cos a, -sin a) is (-sin a, -cos a); the way the line
            // runs follows the sweep.
            let hx = -Math.sin(a) * sweep
            let hz = -Math.cos(a) * sweep
            return [segment.center[0] + segment.radius * Math.cos(a), segment.center[1] - segment.radius * Math.sin(a),
                Math.atan2(hx, hz)]
        }
        d = d - length
    }
    return [0.0, 0.0, 0.0]
}

// The pool hall's outside, in the world: x0..x1, z0..z1 (indoor_pool's
// walls: its room is centred half a metre to local +X, which is world +Z
// as the hall is turned) and its roof's top, from floor (the corridor's
// height) up. The mountain's top is cut round it; its upper part shows
// above the grass.
export fn subway_pool_footprint(layout: any) -> any {
    let pool = layout.security.pool
    let floor = layout.upper.platform_top
    let half = pool.width / 2.0 + 0.16
    return {
        x0 = pool.x - pool.length - 0.16 x1 = pool.x + 0.16
        z0 = pool.z + 0.5 - half z1 = pool.z + 0.5 + half
        floor = floor top = floor + pool.hall_height + 0.16
    }
}
