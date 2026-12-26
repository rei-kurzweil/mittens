// Overheat venting for the plasma rifle (and, scaled, a plasma cannon; the
// full-auto machine pistol's heat sink vents grey and white smoke through it
// too): four vents, diagonally up and down on both sides of the gun, puff
// wide gaussian streaks that fly out, lengthen and fade. Each vent cycles its
// puffs through blue, white and pink, and the vents run out of sync: the
// up-left and down-right pair alternate with the other pair, each nudged off
// the beat.
//
// plasma_rifle_overheated(options) builds it hidden; start() loops it and
// stop() hides it. Options (all optional): name, scale (1), period (seconds
// per puff cycle, 0.48), vents ([{ position, angle }] in the gun frame,
// forward -Z: position [x, y, z] and angle about Z, 0 pointing +X; by default
// four round a rifle's top cover), beats_per_second (2), colors (the puffs'
// [r, g, b] cycle, blue, white and pink).
// Returns { root, start, stop }.
import { f32, str } from "types"
import { gaussian_glow_material, glow_line, keep_shared } from "../materials/glow_splat.mms"

let BLUE = [0.25, 0.55, 1.0]
let WHITE = [1.0, 1.0, 1.0]
let PINK = [1.0, 0.4, 0.78]
let COLORS = [BLUE, WHITE, PINK]
let PUFFS = 3
let STEPS = 12
// Where a puff starts and ends along its vent (m at scale 1), its length at
// the start and the end, and its radius (wide, soft splats). A puff is gone
// by FADE_END of the way out.
let START = 0.0
let TRAVEL = 0.11
let LENGTH = 0.03
let GROW = 2.5
let RADIUS = 0.03
let FADE_END = 0.8
let QUARTER = 0.7853981634

let DEFAULT_VENTS = [
    { position = [0.026, 0.115, -0.08] angle = QUARTER phase = 0.0 },
    { position = [-0.026, 0.115, -0.08] angle = 3.0 * QUARTER phase = 0.5 },
    { position = [0.026, 0.115, -0.02] angle = -QUARTER phase = 0.62 },
    { position = [-0.026, 0.115, -0.02] angle = -3.0 * QUARTER phase = 0.12 },
]

let shared = { material = null }
fn vent_material() -> any {
    if !shared.material { shared.material = keep_shared(gaussian_glow_material(2.4)) }
    return shared.material
}

fn option(options: any, key: str, fallback: any) -> any {
    if options && options[key] != null { return options[key] }
    return fallback
}

export fn plasma_rifle_overheated(options: any) -> any {
    let label = option(options, "name", "plasma")
    let size = option(options, "scale", 1.0)
    let period = option(options, "period", 0.48)
    let vents = option(options, "vents", DEFAULT_VENTS)
    let bps = option(options, "beats_per_second", 2.0)
    let colors = option(options, "colors", COLORS)
    let material = vent_material()

    // puffs[i]: { reach (moves out along the vent's X), parts, phase, color }
    let puffs = []
    let root = T {
        name = label + "_overheat_vents"
        Raycastable.disabled()
        material
        for v in range(len(vents)) {
            let vent = vents[v]
            let p = vent.position
            T.position(p[0], p[1], p[2]).rotation(0.0, 0.0, vent.angle) {
                name = label + "_vent_" + v
                for k in range(PUFFS) {
                    let reach = T.scale(0.0, 0.0, 0.0) { glow_line(LENGTH * size, RADIUS * size, [1.0, 1.0, 1.0, 1.0]) }
                    reach
                    let phase = 0.0
                    if vent["phase"] != null { phase = vent.phase }
                    puffs.push({ reach = reach parts = reach.query_all("renderable")
                        phase = phase + k / PUFFS color = colors[(v + k) % len(colors)] })
                }
            }
        }
    }

    // t 0..1 through the cycle: every puff at its own point along its vent.
    fn at(t: f32) {
        for puff in puffs {
            let u = t + puff.phase
            u = u - Math.floor(u)
            let distance = (START + TRAVEL * u) * size
            let grow = 1.0 + (GROW - 1.0) * u
            // Quick to brighten, slow to fade.
            let alpha = Math.max(1.0 - u / FADE_END, 0.0) * 0.9
            if u < 0.15 { alpha = u / 0.15 * 0.9 }
            puff.reach.update_transform([distance, 0.0, 0.0], [0.0, 0.0, 0.0], [grow, 1.0, 1.0])
            for part in puff.parts { part.set_color([puff.color[0], puff.color[1], puff.color[2], alpha]) }
        }
    }
    // Not drawn at all until started again.
    fn hide() {
        root.set_rendered(false)
        for puff in puffs { puff.reach.update_transform([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]) }
    }
    // Each keyframe advances one step through the cycle (in order, so the
    // bodies need not capture the loop variable).
    let cycle = { step = 0 }
    fn advance() {
        at(cycle.step / STEPS)
        cycle.step = (cycle.step + 1) % STEPS
    }
    let step = period / STEPS
    let clip = Animation.paused().length(period * bps) {
        name = label + "_overheat_clip"
        for i in range(STEPS) {
            Keyframe.at(i * step * bps) { advance() }
        }
    }
    root.attach(clip)
    root.set_rendered(false)
    fn start() {
        cycle.step = 0
        root.set_rendered(true)
        clip.loop_anim()
    }
    fn stop() {
        clip.pause()
        hide()
    }
    return { root = root start = start stop = stop }
}
