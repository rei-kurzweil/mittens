import { platform_concrete_surface } from "./materials/subway_platform_surfaces.mms"
import { tunnel_tubes, tunnel_lamp_string, TUBE_SPACING } from "./ttc/tunnel_light.mms"
import { LEDGE_WIDTH, LEDGE_HEIGHT } from "./subway_line_tunnel.mms"
import { anime_surface } from "./materials/anime_surface.mms"
import { keep_shared } from "./materials/glow_splat.mms"
import { electric_track_lod, electric_arc_lod, PLATE_COLOR, RAIL_COLOR } from "./trains/electric_track.mms"
import { SUBWAY_SECTION } from "./subway_station_platform.mms"

// Double-track subway tunnels in the station's cross-section
// (SUBWAY_SECTION): a box tunnel, dark grey concrete, the two tracks
// track_x either side of its middle, bare fluorescent tubes about every
// TUBE_SPACING metres up where the walls meet the ceiling and one lamp
// string per piece (ttc/tunnel_light.mms). The bends have
// subway_line_tunnel's raised ledges along the walls' feet.
//
// subway_tunnel_straight(options): a straight run from the origin along +Z
// (a box shell), optionally walled off at its far end.
//
// subway_tunnel_bend(options): a circular bend (a quarter turn unless
// sweep says otherwise) starting at the origin heading +Z and turning
// left (toward -X) or right (+X), radius measured to the tunnel's middle.
// It is split into `segments` pieces (4), each its own root centred on its
// stretch of curve, so a piece and everything in it can be streamed in and
// out on its own. Each piece's walls, floor and ceiling are smooth annular
// sectors (R.helix: a flat ring sector with walls up its inner and outer
// edges, and a second, upside down, for the ceiling), drawn through a LOD
// that drops them past BEND_LOD.shell (the lights go with their room);
// its rails have their own LOD (electric_track.mms). Its colliders (floor and
// walls, short straight chords) always stay. Returns { root, segments, exit }:
// segments [{ root, center, yaw, half_length }] (yaw: the heading at the
// piece's middle; half_length: half its chord), exit { position, yaw } where the next piece
// goes (yaw turns local +Z onto the way out).
type SubwayTunnelStraightOptions = { name: str, length: f32, end_wall?: bool }
type SubwayTunnelBendOptions = { name: str, radius: f32, turn: str, sweep?: f32, segments?: f32 }

export let BEND_LOD: any = { shell = 220.0 }
let DARK = [0.20, 0.20, 0.22]
// Collider chords on the bends are at most this long.
let CHORD = 4.0
// Helix steps on the bends are at most this long.
let STEP = 1.0

let shared = { rail = null }
fn materials() -> any {
    if !shared.rail {
        shared.rail = keep_shared(anime_surface())
    }
    return shared
}

fn solid(position: vec3, size: vec3) -> any {
    return T.position(position[0], position[1], position[2]).scale(size[0], size[1], size[2]) {
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
    }
}

export fn subway_tunnel_straight(options: SubwayTunnelStraightOptions) -> any {
    let s = SUBWAY_SECTION
    let w = s.trackway_half
    let t = s.wall
    let length = options.length
    let bottom = s.slab_top - s.slab
    let roof = s.tunnel_ceiling + 0.3
    let concrete = platform_concrete_surface("middle", 3.0)
    let dark = ["dark", "dark", "dark", "dark", "dark", "dark"]
    let boxes = [
        { min = [-w - t, bottom, 0.0] max = [w + t, s.slab_top, length] faces = dark },
        { min = [-w - t, s.slab_top, 0.0] max = [-w, s.tunnel_ceiling, length] faces = dark },
        { min = [w, s.slab_top, 0.0] max = [w + t, s.tunnel_ceiling, length] faces = dark },
        { min = [-w - t, s.tunnel_ceiling, 0.0] max = [w + t, roof, length] faces = dark },
    ]
    if options.end_wall == true {
        boxes.push({ min = [-w, s.slab_top, length - t] max = [w, s.tunnel_ceiling, length] faces = dark })
    }
    let surfaces = {}
    surfaces["bed"] = { material = concrete.material texture = concrete.uri color = [0.115, 0.075, 0.068, 1.0] }
    boxes[0].faces = ["dark", "dark", "dark", "bed", "dark", "dark"]
    surfaces["dark"] = { material = concrete.material texture = concrete.uri color = [DARK[0], DARK[1], DARK[2], 1.0] }
    let m = materials()
    let root = T { name = options.name }
    let shell = T { name = options.name + "_shell" }
    root.attach(shell)
    Geometry.box_shell(shell, { boxes = boxes surfaces = surfaces })
    let tubes = Math.max(1, Math.round(length / TUBE_SPACING))
    let spots = []
    for side in [-1.0, 1.0] {
        for i in range(tubes) {
            spots.push({ position = [side * (w - 0.23), s.tunnel_ceiling - 0.48, (i + 0.5) * length / tubes] yaw = 0.0 })
        }
    }
    root.attach(tunnel_tubes(options.name + "_lights", spots))
    let lamps = T.position(0.0, s.tunnel_ceiling - 0.35, length / 2.0) {
        tunnel_lamp_string(options.name + "_lamps", length, tubes)
    }
    root.attach(lamps)
    for side in [-1.0, 1.0] {
        let track = T.position(side * s.track_x, 0.0, length / 2.0) {
            electric_track_lod(options.name + "_track_" + side, length, s.gauge, 0.7, s.rail_y, PLATE_COLOR, RAIL_COLOR, m.rail)
        }
        root.attach(track)
    }
    return root
}

// Angles here are yaw as T.rotation and railroad_arc take them: angle 0 is
// +X from the bend's centre, positive toward -Z, so a point at angle b is
// (cx + R cos b, -R sin b). R.helix measures the other way (positive
// toward +Z), so its angles are the negatives.
export fn subway_tunnel_bend(options: SubwayTunnelBendOptions) -> any {
    let s = SUBWAY_SECTION
    let w = s.trackway_half
    let t = s.wall
    let r = options.radius
    let sweep = Math.pi / 2.0
    let count = 4
    if options.sweep != null { sweep = options.sweep }
    if options.segments != null { count = options.segments }
    let left = options.turn == "left"
    // Left: the centre is r to -X and the angle falls from 0; right: r to
    // +X, rising from pi. Either way the bend leaves the origin along +Z.
    let cx = r
    let b0 = Math.pi
    let dir = 1.0
    if left {
        cx = -r
        b0 = 0.0
        dir = -1.0
    }
    let step = sweep / count
    let concrete = platform_concrete_surface("middle", 3.0)
    let m = materials()
    let wall_height = s.tunnel_ceiling - s.slab_top
    let root = T { name = options.name }
    let segments = []

    // A sector's surfaces, round the bend's centre at the local origin.
    fn sector(a_start: f32, a_sweep: f32, steps: f32) -> any {
        return CombineMesh {
            concrete.material
            Texture.with_uri(concrete.uri)
            TextureFiltering.linear()
            T.position(0.0, s.slab_top + 0.002, 0.0) {
                R.helix(r - w, r + w, 0.0, a_start, a_sweep, steps, 0.0) {
                    C.rgba(0.115, 0.075, 0.068, 1.0)
                }
            }
            T.position(0.0, s.slab_top, 0.0) {
                R.helix(r - w, r + w, 0.0, a_start, a_sweep, steps, wall_height) {
                    C.rgba(DARK[0], DARK[1], DARK[2], 1.0)
                }
            }
            // Upside down: turning half round X mirrors the angles.
            T.position(0.0, s.tunnel_ceiling, 0.0).rotation(Math.pi, 0.0, 0.0) {
                R.helix(r - w, r + w, 0.0, -(a_start + a_sweep), a_sweep, steps, 0.0) {
                    C.rgba(DARK[0], DARK[1], DARK[2], 1.0)
                }
            }
        }
    }

    for k in range(count) {
        let bs = b0 + dir * step * k
        let be = bs + dir * step
        let bm = (bs + be) / 2.0
        let center = [cx + r * Math.cos(bm), 0.0, -r * Math.sin(bm)]
        let back = [cx - center[0], 0.0, -center[2]]
        let arc = step * r
        let chord = 2.0 * r * Math.sin(step / 2.0)
        let a_start = Math.min(-bs, -be)
        let steps = Math.max(2, Math.ceil(arc / STEP))
        let name = options.name + "_" + k
        let pieces = Math.max(1, Math.ceil((r + w + t) * step / CHORD))
        // The ledges in short chords, as the colliders below.
        let ledges = []
        for i in range(pieces) {
            for side in [-1.0, 1.0] {
                let x = r + side * (w - LEDGE_WIDTH / 2.0)
                ledges.push({ b = bs + dir * step * (i + 0.5) / pieces x = x
                    chord = 2.0 * x * Math.sin(step / pieces / 2.0) + 0.1 })
            }
        }
        // Tubes along each upper corner, the same count each side so they
        // pair up across the tunnel, and one lamp string on the chord with a
        // lamp at each pair.
        let spots = []
        let tubes = Math.max(1, Math.round(arc / TUBE_SPACING))
        for side in [-1.0, 1.0] {
            let radius = r + side * (w - 0.23)
            for i in range(tubes) {
                let b = bs + dir * step * (i + 0.5) / tubes
                spots.push({ position = [radius * Math.cos(b), s.tunnel_ceiling - 0.48, -radius * Math.sin(b)] yaw = b })
            }
        }
        let segment = T.position(center[0], center[1], center[2]) {
            name = name
            T {
                name = name + "_shell"
                LOD.radius(chord / 2.0 + w + t) {
                    T.position(back[0], back[1], back[2]) {
                        sector(a_start, step, steps)
                        CombineMesh {
                            concrete.material
                            Texture.with_uri(concrete.uri)
                            TextureFiltering.linear()
                            for ledge in ledges {
                                T.rotation(0.0, ledge.b, 0.0) {
                                    T.position(ledge.x, s.slab_top + LEDGE_HEIGHT / 2.0, 0.0).scale(LEDGE_WIDTH, LEDGE_HEIGHT, ledge.chord) {
                                        R.cube() { C.rgba(DARK[0], DARK[1], DARK[2], 1.0) }
                                    }
                                }
                            }
                        }
                    }
                    LOD.level(BEND_LOD.shell) {}
                }
            }
            T.position(back[0], back[1], back[2]) {
                tunnel_tubes(name + "_lights", spots)
                T.rotation(0.0, bm, 0.0) {
                    T.position(r * Math.cos(step / 2.0), s.tunnel_ceiling - 0.35, 0.0) {
                        tunnel_lamp_string(name + "_lamps", chord, tubes)
                    }
                }
            }
            // Floor and walls, solid in short chords.
            T.position(back[0], back[1], back[2]) {
                name = name + "_solid"
                for i in range(pieces) {
                    let b = bs + dir * step * (i + 0.5) / pieces
                    let inner = 2.0 * (r - w - t / 2.0) * Math.sin(step / pieces / 2.0) + 0.1
                    let outer = 2.0 * (r + w + t / 2.0) * Math.sin(step / pieces / 2.0) + 0.1
                    T.rotation(0.0, b, 0.0) {
                        solid([r, s.slab_top - 0.25, 0.0], [2.0 * (w + t), 0.5, outer])
                        solid([r, s.tunnel_ceiling + 0.15, 0.0], [2.0 * (w + t), 0.30, outer])
                        solid([r - w - t / 2.0, s.slab_top + wall_height / 2.0, 0.0], [t, wall_height, inner])
                        solid([r + w + t / 2.0, s.slab_top + wall_height / 2.0, 0.0], [t, wall_height, outer])
                    }
                }
                for ledge in ledges {
                    T.rotation(0.0, ledge.b, 0.0) {
                        solid([ledge.x, s.slab_top + LEDGE_HEIGHT / 2.0, 0.0], [LEDGE_WIDTH, LEDGE_HEIGHT, ledge.chord])
                    }
                }
            }
            T.position(back[0], back[1], back[2]) {
                for side in [-1.0, 1.0] {
                    electric_arc_lod(name + "_track_" + side, r + side * s.track_x, bs, be,
                        s.gauge, 0.7, s.rail_y, PLATE_COLOR, RAIL_COLOR, m.rail)
                }
            }
        }
        root.attach(segment)
        // The heading along the curve at the piece's middle (yaw turning
        // local +Z onto it) and half its chord, for a region round it.
        let yaw = Math.atan2(-dir * Math.sin(bm), -dir * Math.cos(bm))
        segments.push({ root = segment center = center yaw = yaw half_length = chord / 2.0 })
    }
    let b1 = b0 + dir * sweep
    // Left ends heading -X (yaw -sweep), right heading +X (yaw sweep).
    let exit = { position = [cx + r * Math.cos(b1), 0.0, -r * Math.sin(b1)] yaw = dir * sweep }
    return { root = root segments = segments exit = exit }
}
