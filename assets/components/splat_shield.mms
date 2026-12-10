import { energy_shield } from "./energy_sheild.mms"
import { gaussian_glow_material, glow_line, glow_point, keep_shared } from "./materials/glow_splat.mms"

// Experiment: energy_shield's shell as gaussian glow splats instead of the
// textured capsule. The capsule (radius 0.48, its straight part 0.96 tall)
// becomes:
//   - its top and bottom: one round analytic glow each, brightest in the
//     middle and fading outward;
//   - its sides: a few long vertical streaks round it, fainter.
// Splats are additive and never occlude, so a hit shield stays easy to see
// through. Its colour is the outermost layer left: yellow, magenta (red
// layer) or cyan (blue). On the wearer's own shield it's faint; anyone
// else's (another player's, an NPC's: observed) glows bright.
//
// splat_shield(name, beats_per_second, options): energy_shield with this
// shell; options as energy_shield's, plus observed (true: drawn bright; also
// bright whenever it's worn as an opponent's, set_worn's opponent).
let CAP_Y = 0.62
let CAP_RADIUS = 0.50
let STREAKS = 9
let STREAK_RADIUS = 0.48
let STREAK_LENGTH = 0.80
let STREAK_WIDTH = 0.07
let COLORS = { yellow = [1.0, 0.86, 0.22] red = [1.0, 0.25, 0.85] blue = [0.25, 0.85, 1.0] }
// [material intensity, cap alpha, streak alpha]: worn by you, observed.
let FAINT = [0.7, 0.35, 0.16]
let BRIGHT = [2.2, 0.9, 0.45]

// One glow material each way, kept alive across every shell's flash.
let shared = { faint = null bright = null }
fn material_for(observed) {
    if observed {
        if !shared.bright { shared.bright = keep_shared(gaussian_glow_material(BRIGHT[0])) }
        return shared.bright
    }
    if !shared.faint { shared.faint = keep_shared(gaussian_glow_material(FAINT[0])) }
    return shared.faint
}

// The shell for energy_shield's shell option: layer "yellow", "red" or
// "blue".
export fn splat_shield_shell(layer, observed) {
    let c = COLORS[layer]
    if c == null { c = COLORS.blue }
    let look = FAINT
    if observed { look = BRIGHT }
    let material = material_for(observed)
    return T {
        name = "splat_shield_shell"
        Raycastable.disabled()
        Selectable.off()
        material
        T.position(0.0, CAP_Y, 0.0) { glow_point(CAP_RADIUS, [c[0], c[1], c[2], look[1]]) }
        T.position(0.0, -CAP_Y, 0.0) { glow_point(CAP_RADIUS, [c[0], c[1], c[2], look[1]]) }
        // Each streak's line along local X, turned upright.
        for i in range(STREAKS) {
            let angle = i * 2.0 * Math.pi / STREAKS
            T.position(STREAK_RADIUS * Math.cos(angle), 0.0, STREAK_RADIUS * Math.sin(angle)).rotation(0.0, 0.0, Math.pi / 2.0) {
                glow_line(STREAK_LENGTH, STREAK_WIDTH, [c[0], c[1], c[2], look[2]])
            }
        }
    }
}

export fn splat_shield(name, beats_per_second, options) {
    let settings = {}
    if options {
        for key in ["worn", "observed"] {
            if options[key] != null { settings[key] = options[key] }
        }
    }
    settings.shell = splat_shield_shell
    return energy_shield(name, beats_per_second, settings)
}
