// A kitchen sink counter, a stand-in for a GLB model: a base cabinet with
// two doors, a dark stone top and an undermount stainless steel basin, with
// the chrome faucet (faucet.mms, the washrooms' too) behind it. Washrooms
// keep their own basins (sink_counter.mms, washroom_fixtures.mms); only the
// faucet is shared. Every size is a multiple of 5 cm:
//   counter 1.80 x 0.60 m, 0.90 high (a 0.05 top); basin 0.60 x 0.40,
//   0.20 deep, its centre 0.30 left of the counter's; toe kick 0.10.
//
// The origin is on the floor at the counter's centre; it runs along X, its
// back (the wall) at -Z, its front at +Z.
// Returns its root T with faucet (the faucet.mms root: set_active(on),
// connect, ...) on it, and one collision box. The faucet starts inactive
// (no polling); turn it on while its room is loaded.
import { faucet } from "../faucet.mms"
import { furniture_surface, stainless_steel, piece, piece_solid, CHROME_MATCAP } from "./furniture_parts.mms"

let LENGTH = 1.80
let DEPTH = 0.60
let HEIGHT = 0.90
let TOP = 0.05
let KICK = 0.10
let BASIN = [0.60, 0.20, 0.40]
let BASIN_X = -0.30
let SHEET = 0.01
let STONE = [0.16, 0.16, 0.18]
let CABINET = [0.90, 0.89, 0.85]
let KICK_COLOR = [0.20, 0.20, 0.22]

export fn kitchen_sink(name) {
    let m = furniture_surface()
    let steel = stainless_steel()
    let hl = LENGTH / 2.0
    let hd = DEPTH / 2.0
    let top_y = HEIGHT - TOP / 2.0
    // The hole in the top: x in [x0, x1], z in [-bz, bz].
    let x0 = BASIN_X - BASIN[0] / 2.0
    let x1 = BASIN_X + BASIN[0] / 2.0
    let bz = BASIN[2] / 2.0
    let bottom = HEIGHT - TOP - BASIN[1]
    let tap = faucet({ name = name + "_faucet" reach = 0.20 height = 0.30 water_to = -0.20 })
    let root = T {
        name = name
        CombineMesh {
            m
            // The cabinet, its toe kick set back, two doors and the top
            // round the basin's hole.
            piece([0.0, KICK + (HEIGHT - TOP - KICK) / 2.0, -0.01], [LENGTH, HEIGHT - TOP - KICK, DEPTH - 0.02], CABINET, m)
            piece([0.0, KICK / 2.0, -0.05], [LENGTH, KICK, DEPTH - 0.10], KICK_COLOR, m)
            for side in [-1.0, 1.0] {
                piece([side * hl / 2.0, KICK + (HEIGHT - TOP - KICK) / 2.0, hd - 0.01], [hl - 0.02, HEIGHT - TOP - KICK - 0.04, 0.02], CABINET, m)
            }
            piece([(-hl + x0) / 2.0, top_y, 0.0], [x0 + hl, TOP, DEPTH], STONE, m)
            piece([(x1 + hl) / 2.0, top_y, 0.0], [hl - x1, TOP, DEPTH], STONE, m)
            piece([BASIN_X, top_y, (-hd - bz) / 2.0], [BASIN[0], TOP, hd - bz], STONE, m)
            piece([BASIN_X, top_y, (hd + bz) / 2.0], [BASIN[0], TOP, hd - bz], STONE, m)
        }
        CombineMesh {
            steel
            Texture.with_uri(CHROME_MATCAP)
            TextureFiltering.linear()
            // The basin: a floor and four walls just inside the hole's edge.
            piece([BASIN_X, bottom + SHEET / 2.0, 0.0], [BASIN[0], SHEET, BASIN[2]], [1.0, 1.0, 1.0], steel)
            for side in [-1.0, 1.0] {
                piece([BASIN_X + side * (BASIN[0] / 2.0 - SHEET / 2.0), bottom + BASIN[1] / 2.0, 0.0], [SHEET, BASIN[1], BASIN[2]], [1.0, 1.0, 1.0], steel)
                piece([BASIN_X, bottom + BASIN[1] / 2.0, side * (bz - SHEET / 2.0)], [BASIN[0], BASIN[1], SHEET], [1.0, 1.0, 1.0], steel)
                // A door handle, 0.15 long, near the doors' meeting edge.
                piece([side * 0.10, HEIGHT - TOP - 0.15, hd + 0.02], [0.02, 0.15, 0.02], [1.0, 1.0, 1.0], steel)
            }
        }
        // The drain.
        T.position(BASIN_X, bottom + SHEET + 0.001, 0.0).rotation(-Math.pi / 2.0, 0.0, 0.0).scale(0.08, 0.08, 1.0) {
            Raycastable.disabled()
            R.circle_2d() { m C.rgba(0.10, 0.10, 0.11, 1.0) }
        }
        T.position(BASIN_X, HEIGHT, -hd + 0.05) { tap }
        piece_solid([0.0, HEIGHT / 2.0, 0.0], [LENGTH, HEIGHT, DEPTH])
    }
    root.faucet = tap
    tap.set_active(false)
    return root
}
