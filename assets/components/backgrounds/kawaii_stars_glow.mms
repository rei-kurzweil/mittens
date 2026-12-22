import { f32 } from "types"

// Glowing kawaii stars: chubby rounded yellow stars with a soft analytic
// glow and sparkle rays that twinkle, on a sphere round the scene. The
// glowing alternative to star_kawaii_background.mms (meshes): each star is
// one MaterialBase.splat() point (assets/shaders/splat-star-glow.frag), so
// every star is one instanced draw, and the twinkle is one input write a
// frame (time_seconds), not per star.
//
// Stars sit in the world (not a Background), radius metres from center, so
// keep the camera's far plane past radius plus how far you can roam.

let star_definition = MaterialDefinition(MaterialBase.splat())
    .fragment("assets/shaders/splat-star-glow.frag")
    .inputs({ intensity: f32, time_seconds: f32, twinkle: f32, points: f32, core: f32, flare: f32 })

// Warm yellows, from lemon to gold.
let YELLOWS = [[1.0, 0.92, 0.42], [1.0, 0.84, 0.30], [1.0, 0.96, 0.62], [1.0, 0.76, 0.26]]

// options (all optional): intensity (default 1.4); twinkle, how much a star
// dims at the bottom of its twinkle (0..1, default 0.45); points (default 5);
// core, the star's size as a fraction of its glow radius (default 0.38);
// flare, the sparkle rays' strength (default 0.35).
type StarGlowMaterialOptions = {
    intensity?: f32   // default 1.4
    twinkle?: f32     // default 0.45
    points?: f32      // default 5.0
    core?: f32        // default 0.38
    flare?: f32       // default 0.35
}

export fn star_glow_material(options: StarGlowMaterialOptions) -> any {
    if !options { options = {} }
    let inputs = { intensity = 1.4 time_seconds = 0.0 twinkle = 0.45 points = 5.0 core = 0.38 flare = 0.35 }
    for field in ["intensity", "twinkle", "points", "core", "flare"] {
        if options[field] != null { inputs[field] = options[field] }
    }
    return Material(star_definition).inputs(inputs)
}

fn hash01(seed: f32) -> f32 {
    let x = Math.sin(seed * 12.9898 + 78.233) * 43758.5453
    return x - Math.floor(x)
}

// Evenly spread directions (a golden-angle spiral), nudged by a hash so they
// don't line up.
fn sky_direction(index: f32, count: f32) -> vec3 {
    let i = index + 0.5
    let y = 1.0 - 2.0 * i / count + (hash01(index + 3.1) - 0.5) * 1.2 / count
    y = Math.clamp(y, -1.0, 1.0)
    let ring = Math.sqrt(1.0 - y * y)
    let theta = i * 2.399963229728653 + (hash01(index + 7.7) - 0.5) * 0.4
    return [Math.cos(theta) * ring, y, Math.sin(theta) * ring]
}

// options (all optional):
//   count: directions sampled before clumping (default 260);
//   radius: metres from center (default 85); center [x, y, z] (default origin);
//   size [smallest, largest]: glow radius in metres (default [0.45, 1.5]);
//     most stars are small, a few large;
//   lowest: the lowest view-direction Y a star sits at (default -0.25);
//   colors: [r, g, b] choices (default warm yellows);
//   and the material options above (intensity, twinkle, points, core, flare).
// Returns { root, material }. Add root to the scene once.
type KawaiiStarsGlowOptions = {
    count?: f32       // default 260
    radius?: f32      // default 85.0
    center?: vec3     // default [0.0, 0.0, 0.0]
    size?: vec2       // default [0.45, 1.5]
    lowest?: f32      // default -0.25
    colors?: any      // default YELLOWS
    intensity?: f32   // default 1.4
    twinkle?: f32     // default 0.45
    points?: f32      // default 5.0
    core?: f32        // default 0.38
    flare?: f32       // default 0.35
}

export fn kawaii_stars_glow(options: KawaiiStarsGlowOptions) -> any {
    if !options { options = {} }
    let count = 260
    if options["count"] != null { count = Math.floor(options.count) }
    let radius = 85.0
    if options["radius"] != null { radius = options.radius }
    let center = [0.0, 0.0, 0.0]
    if options["center"] != null { center = options.center }
    let size = [0.45, 1.5]
    if options["size"] != null { size = options.size }
    let lowest = -0.25
    if options["lowest"] != null { lowest = options.lowest }
    let colors = YELLOWS
    if options["colors"] != null { colors = options.colors }

    let material = star_glow_material(options)
    let stars = []
    for i in range(count) {
        let dir = sky_direction(i, count)
        // Clumps and gaps, thinning toward the horizon.
        let density = Math.perlin(dir[0] * 3.6 + 5.3, dir[1] * 3.6 - 1.7, dir[2] * 3.6 + 9.1)
        let thin = Math.smoothstep(dir[1], lowest, lowest + 0.3)
        if dir[1] > lowest && density > -0.1 && hash01(i + 41.0) < 0.35 + 0.65 * thin {
            let h = hash01(i + 19.0)
            let r = size[0] + (size[1] - size[0]) * h * h * h
            let c = colors[Math.floor(hash01(i + 23.0) * len(colors)) % len(colors)]
            // Slightly different colour and brightness per star: the shader
            // takes each star's twinkle phase from them.
            let shade = 0.94 + 0.06 * hash01(i + 29.0)
            let alpha = 0.7 + 0.3 * hash01(i + 31.0)
            stars.push({ dir = dir r = r color = [c[0], c[1] * shade, c[2] * shade, alpha] })
        }
    }
    // Points: zero width and height, the glow radius as Z scale.
    let root = T.position(center[0], center[1], center[2]) {
        name = "kawaii_stars_glow"
        Raycastable.disabled()
        Selectable.off()
        T {
            material
            for star in stars {
                T.position(star.dir[0] * radius, star.dir[1] * radius, star.dir[2] * radius).scale(0.0001, 0.0001, star.r) {
                    R.octagon() { C.rgba(star.color[0], star.color[1], star.color[2], star.color[3]) }
                }
            }
        }
    }

    if options["twinkle"] != 0.0 {
        let state = { time = 0.0 }
        on_global("FrameTick", fn(event) {
            state.time = state.time + event.dt_sec
            material.set_input("time_seconds", state.time)
        })
    }
    return { root = root material = material }
}
