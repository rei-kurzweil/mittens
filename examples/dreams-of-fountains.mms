// dreams-of-fountains.mms
//
// A lathed three-tier fountain in a round pond, on a floating 2x1 platform
// (dirt sides, a grassy top with pool tiles round the fountain and a tiled
// walkway to its far end). Pool-tile platforms stand round it at scattered
// heights, each with a tiled walkway round its edge and grass inside, deep
// enough to overlap vertically so metal trusses join neighbours side to side;
// one truss climbs from the central platform's far end to the nearest of
// them. Three taller tiled towers stand behind the fountain (from the spawn),
// so the pond has something tall to reflect, their tops joined by two
// trusses whose sunlit bars glow gold; a low dawn sun rakes across
// everything at 45 degrees to the grid. The pond's water heaves (MaterialBase.wave_grid) and reflects all
// this from a CubeCamera baked once, 1.5 m above the water between the
// fountain and you (not inside the fountain, or it would vanish from its own
// reflection): one texture read a pixel, no extra views per frame, in either
// eye.
//
// Platforms are built from single-sided quads (R.plane), one CombineMesh per
// material: tiles and grass split each top without overlapping, and the
// bodies are sides and a bottom only, so nothing is drawn under a top.
//
// The fountain and its rim are stone in the generic anime light ramp
// (anime_surface.frag, a custom MaterialBase()), with a wide ramp so the
// lathed curves keep their gradation.
import { f32, vec3, cube } from "types"
import { make_rooftop_player } from "../assets/components/characters/rooftop_player.mms"
import { player_dock } from "../assets/components/ui/player_dock.mms"
import { pool_tile_material } from "../assets/components/materials/pool_tiles.mms"
import { anime_surface_definition } from "../assets/components/materials/anime_surface.mms"
import { sunrise_sky } from "../assets/components/backgrounds/mountain_sunrise.mms"
import { ground_surface } from "../assets/components/materials/ground_surfaces.mms"
import { cartoon_grass } from "../assets/components/materials/cartoon_grass.mms"
import { truss, truss_span, truss_glow } from "../assets/components/truss.mms"
import { gaussian_glow_material } from "../assets/components/materials/glow_splat.mms"
import { fall_respawn } from "../assets/components/fall_respawn.mms"

// View flags: XR-only by default. Set use_desktop = true (and use_xr = false)
// for the desktop camera instead.
let use_xr = true
let use_desktop = false
// Webcam legs: start tools/mediapipe/run.sh (or run-web.sh) first, then set
// this true. The headset keeps head, body and arms; the camera drives the legs.
let webcam_legs = false

RendererSettings { window_visible(use_desktop) window_size(1280, 800) }
// Dawn: a low gold sun, SUN_ELEVATION up and SUN_AZIMUTH round from +x
// toward -z, so it strikes the axis-aligned blocks at 45 degrees rather than
// square on (try Math.pi * 80.0 / 180.0 for one face lit hard and its
// neighbour grazed). It shines from behind your right shoulder at the spawn,
// lighting the faces of the blocks you see in the pond. A faint blue sky fill
// from the opposite side, and the sunrise sky with its sun along SUN.
let SUN_AZIMUTH = Math.pi / 4.0
let SUN_ELEVATION = Math.pi * 14.0 / 180.0
let SUN = [Math.cos(SUN_ELEVATION) * Math.cos(SUN_AZIMUTH), Math.sin(SUN_ELEVATION),
    -Math.cos(SUN_ELEVATION) * Math.sin(SUN_AZIMUTH)]
// Golden rather than lilac: a brown-gold zenith, gold above the horizon,
// amber clouds. The clear colour behind it matches the horizon.
BGC.rgba(0.95, 0.72, 0.50, 1.0)
sunrise_sky(SUN, {
    zenith_color = [0.56, 0.40, 0.26] zenith_point = 0.85
    upper_color = [0.98, 0.70, 0.40] upper_point = 0.25
    horizon_color = [1.0, 0.80, 0.58] sun_horizon_color = [1.0, 0.52, 0.22]
    glow_color = [1.0, 0.78, 0.40] cloud_color = [0.98, 0.78, 0.58]
    below_color = [0.80, 0.58, 0.42]
})
AL.rgb(0.28, 0.27, 0.38)
T.position(SUN[0] * 10.0, SUN[1] * 10.0, SUN[2] * 10.0) { DL { intensity(1.35) color(1.0, 0.70, 0.42) } }
T.position(-SUN[0] * 10.0, 6.0, -SUN[2] * 10.0) { DL { intensity(0.25) color(0.55, 0.66, 1.0) } }

// Profiles are [radius, height] (R.lathe): a surface faces right of the way
// its profile is walked, so climbing faces out and descending faces in.
let RIM = [[3.2, 0.0], [3.2, 0.35], [3.05, 0.42], [2.9, 0.38], [2.85, 0.0]]
let FOUNTAIN = [
    [0.9, 0.0], [0.85, 0.25], [0.35, 0.35], [0.3, 0.9],                // foot and column
    [1.1, 0.95], [1.15, 1.05], [1.05, 1.1], [0.3, 1.05],               // lower bowl
    [0.22, 1.6], [0.6, 1.65], [0.62, 1.72], [0.55, 1.75], [0.2, 1.72], // upper bowl
    [0.12, 2.1], [0.0, 2.2]                                            // finial
]

// The central platform: 16 x 8 m along x, its top at y = 0. The fountain
// stands in the -x half on a 7 m tiled apron; you start in the +x half facing
// it, on the walkway that runs to the +x end, where the climbing truss leaves.
let CENTER_LENGTH = 16.0
let CENTER_DEPTH = 8.0
let CENTER_THICKNESS = 1.6
let FOUNTAIN_X = -4.0
let APRON_HALF = 3.5
let WALK_HALF = 1.0
let WATER_Y = 0.27
let WATER_RADIUS = 2.9
let PROBE = [FOUNTAIN_X + 1.9, WATER_Y + 1.5, 0.0]
// Roughly the ring of platforms: the box the reflection is projected onto.
// Its -x side is pulled in to the towers' faces (about 12-16 m out), since
// that's what the pond mostly shows from the spawn.
let BOX_MIN = [-15.0, -12.0, -30.0]
let BOX_MAX = [30.0, 20.0, 30.0]

// The ring: platforms RING_RADIUS out, at scattered heights (the first, due
// +x, is the truss's landing, higher than the centre). They are deep enough
// (PLATFORM_DEPTH) that neighbours always overlap vertically. WALKWAY: the
// tiled border's width on their tops.
let RING_COUNT = 6
let RING_RADIUS = 22.0
let PLATFORM_DEPTH = 8.0
let LANDING_TOP = 3.0
let WALKWAY = 1.6
// A truss's half section (truss.mms: rails 0.65 out, 0.13 thick): its centre
// sits this far under the deck it joins, so its top is flush with the deck.
let TRUSS_HALF = 0.72
// Three tall blocks behind the fountain from where you start ([x, z, size,
// top]), reaching from TOWER_BOTTOM well above the ring, so the pond shows
// them in its reflection. Each is joined by a truss to its nearest ring
// platform.
let TOWERS = [[-14.0, -7.0, 5.0, 9.0], [-13.5, 7.5, 4.5, 11.5], [-12.5, 0.0, 3.5, 7.0]]
let TOWER_BOTTOM = -8.0
// The glow along the sunlit bars of the trusses between the towers' tops
// (alpha is its brightness).
let GOLD_GLOW = [1.0, 0.62, 0.22, 1.0]
let GOLD_RADIUS = 0.54
// The lower trusses: the same gold along the bars of their top face.
let TOP_GLOW_RADIUS = 0.18
let TILE_TEXTURE = "assets/textures/pool/white-tiles-surface.png"
let GRASS_TEXTURE = "assets/textures/grass/cartoon-grass-tufts.png"

fn hash01(seed) {
    let x = Math.sin(seed * 12.9898 + 78.233) * 43758.5453
    return x - Math.floor(x)
}

fn ring_platforms() {
    let platforms = []
    for i in range(RING_COUNT) {
        let angle = 2.0 * Math.pi * i / RING_COUNT
        let top = -3.0 + 7.0 * hash01(i + 1.0)
        if i == 0 { top = LANDING_TOP }
        platforms.push({
            x = RING_RADIUS * Math.cos(angle) z = -RING_RADIUS * Math.sin(angle)
            size = 7.0 + 3.0 * hash01(i + 11.0) top = top depth = PLATFORM_DEPTH
        })
    }
    return platforms
}

// An upward quad over [x0, x1] x [z0, z1] at height y.
fn top_quad(rect, y) {
    let width = rect[1] - rect[0]
    let depth = rect[3] - rect[2]
    return T.position((rect[0] + rect[1]) / 2.0, y, (rect[2] + rect[3]) / 2.0).rotation(-Math.pi / 2.0, 0.0, 0.0).scale(width, depth, 1.0) {
        R.plane() {}
    }
}

// A box's four sides and bottom, facing out (no top: the top quads are it).
fn body_quads(x, z, width, depth, top, height) {
    let y = top - height / 2.0
    return T {
        T.position(x, y, z + depth / 2.0).scale(width, height, 1.0) { R.plane() {} }
        T.position(x, y, z - depth / 2.0).rotation(0.0, Math.pi, 0.0).scale(width, height, 1.0) { R.plane() {} }
        T.position(x + width / 2.0, y, z).rotation(0.0, Math.pi / 2.0, 0.0).scale(depth, height, 1.0) { R.plane() {} }
        T.position(x - width / 2.0, y, z).rotation(0.0, -Math.pi / 2.0, 0.0).scale(depth, height, 1.0) { R.plane() {} }
        T.position(x, top - height, z).rotation(Math.pi / 2.0, 0.0, 0.0).scale(width, depth, 1.0) { R.plane() {} }
    }
}

fn solid(x, z, width, depth, top, height) {
    return T.position(x, top - height / 2.0, z).scale(width, height, depth) {
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
    }
}

// A ring platform's top, [x0, x1, z0, z1] rects: a tiled border WALKWAY wide
// (full-length strips front and back, the sides between them) round grass.
fn ring_top(platform) {
    let h = platform.size / 2.0
    let x = platform.x
    let z = platform.z
    let w = WALKWAY
    return {
        tiles = [
            [x - h, x + h, z + h - w, z + h], [x - h, x + h, z - h, z - h + w],
            [x - h, x - h + w, z - h + w, z + h - w], [x + h - w, x + h, z - h + w, z + h - w]
        ]
        grass = [[x - h + w, x + h - w, z - h + w, z + h - w]]
    }
}

// The central top: the apron round the fountain and the walkway from it to
// the +x end are tiles; grass fills the rest, edge to edge with them.
fn center_top() {
    let hx = CENTER_LENGTH / 2.0
    let hz = CENTER_DEPTH / 2.0
    let a0 = FOUNTAIN_X - APRON_HALF
    let a1 = FOUNTAIN_X + APRON_HALF
    return {
        tiles = [[a0, a1, -APRON_HALF, APRON_HALF], [a1, hx, -WALK_HALF, WALK_HALF]]
        grass = [
            [-hx, hx, APRON_HALF, hz], [-hx, hx, -hz, -APRON_HALF],
            [-hx, a0, -APRON_HALF, APRON_HALF],
            [a1, hx, WALK_HALF, APRON_HALF], [a1, hx, -APRON_HALF, -WALK_HALF]
        ]
    }
}

// Where the line from a square platform's centre toward (x, z) leaves it.
fn edge_toward(platform, x, z) {
    let dx = x - platform.x
    let dz = z - platform.z
    let length = Math.sqrt(dx * dx + dz * dz)
    let ux = dx / length
    let uz = dz / length
    let reach = platform.size / 2.0 / Math.max(Math.abs(ux), Math.abs(uz))
    return [platform.x + ux * reach, platform.z + uz * reach]
}

// A truss from a to b ([x, y, z], the ends of its centre line): yawed, then
// pitched, stretched a little so whole bays span it exactly, and solid.
// surface: the bars' material. glow (optional, { material color radius
// faces }) adds an analytic glow along every bar of those faces (truss_glow);
// faces null means the truss's sun-facing side.
fn truss_between(a, b, surface, glow) {
    let dx = b[0] - a[0]
    let dy = b[1] - a[1]
    let dz = b[2] - a[2]
    let across = Math.sqrt(dx * dx + dz * dz)
    let length = Math.sqrt(across * across + dy * dy)
    let bays = Math.max(1, Math.round(length / truss_span(1)))
    let stretch = length / truss_span(bays)
    let yaw = Math.atan2(-dz, dx)
    // The truss's local +Z after the yaw is (sin yaw, 0, cos yaw); the pitch
    // turns about Z, so it doesn't move it.
    let face = "front"
    if SUN[0] * Math.sin(yaw) + SUN[2] * Math.cos(yaw) < 0.0 { face = "back" }
    // A plain name for the block below (a member expression there may not
    // attach the component).
    let glow_material = null
    let glow_faces = [face]
    if glow {
        glow_material = glow.material
        if glow.faces { glow_faces = glow.faces }
    }
    return T.position((a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (a[2] + b[2]) / 2.0) {
        name = "fountain_truss"
        T.rotation(0.0, yaw, 0.0) {
            T.rotation(0.0, 0.0, Math.atan2(dy, across)) {
                Zone.cube([length / 2.0, TRUSS_HALF, TRUSS_HALF]) { Collidable.static().friction(0.85) {} }
                T.scale(stretch, 1.0, 1.0) {
                    truss(bays, false, surface)
                    if glow { T { glow_material truss_glow(bays, glow_faces, glow.radius, glow.color) } }
                }
            }
        }
    }
}

// Deck to deck: from a's top edge facing b to b's top edge facing a, flush
// with both decks.
fn deck_span(a, b) {
    let from = edge_toward(a, b.x, b.z)
    let to = edge_toward(b, a.x, a.z)
    return { a = [from[0], a.top - TRUSS_HALF, from[1]] b = [to[0], b.top - TRUSS_HALF, to[1]] }
}

fn towers() {
    let out = []
    for tower in TOWERS {
        out.push({ x = tower[0] z = tower[1] size = tower[2] top = tower[3] depth = tower[3] - TOWER_BOTTOM })
    }
    return out
}

// A level truss between two blocks, side to side, halfway up the heights
// they share.
fn level_span(a, b) {
    let low = Math.max(a.top - a.depth, b.top - b.depth)
    let high = Math.min(a.top, b.top)
    let y = (low + high) / 2.0
    let from = edge_toward(a, b.x, b.z)
    let to = edge_toward(b, a.x, a.z)
    return { a = [from[0], y, from[1]] b = [to[0], y, to[1]] }
}

fn nearest(platforms, x, z) {
    let best = null
    let best_distance = 0.0
    for platform in platforms {
        let distance = (platform.x - x) * (platform.x - x) + (platform.z - z) * (platform.z - z)
        if !best || distance < best_distance {
            best = platform
            best_distance = distance
        }
    }
    return best
}

fn platforms_and_trusses() {
    // Trusses: anime shading with a strong warm rim.
    let steel = Material(anime_surface_definition("middle")).inputs({
        shade_color = [0.34, 0.30, 0.42] shade_strength = 0.55 shade_threshold = 0.1 lit_threshold = 1.4
        rim_color = [1.0, 0.86, 0.66] rim_strength = 0.7 rim_power = 2.0
    })
    let dirt = ground_surface("dirt", "middle")
    let ring = ring_platforms()
    let center = center_top()
    // The ring and the towers: tiled blocks with walkway-and-grass tops.
    let blocks = []
    for platform in ring { blocks.push(platform) }
    for tower in towers() { blocks.push(tower) }

    // Every top quad ({ rect, y }), and every body below a tiled top.
    let tile_tops = []
    let grass_tops = []
    for rect in center.tiles { tile_tops.push({ rect = rect y = 0.0 }) }
    for rect in center.grass { grass_tops.push({ rect = rect y = 0.0 }) }
    for platform in blocks {
        let top = ring_top(platform)
        for rect in top.tiles { tile_tops.push({ rect = rect y = platform.top }) }
        for rect in top.grass { grass_tops.push({ rect = rect y = platform.top }) }
    }

    // One CombineMesh per material, its quads built inline.
    let tiles = CombineMesh {
        name = "fountain_platform_tiles"
        // Lit faces take the sun's gold (light_tint 1).
        pool_tile_material(null, null, null, 1.0)
        C.rgba(0.92, 0.94, 0.96, 1.0)
        Texture.with_uri(TILE_TEXTURE)
        TextureFiltering.linear()
        for quad in tile_tops { top_quad(quad.rect, quad.y) }
        for platform in blocks { body_quads(platform.x, platform.z, platform.size, platform.size, platform.top, platform.depth) }
    }
    let grass = CombineMesh {
        name = "fountain_platform_grass"
        cartoon_grass("middle", { albedo = [0.80, 0.88, 0.56] shade_color = [0.50, 0.52, 0.56] lit_threshold = 1.2 light_tint = 1.0 })
        C.rgba(1.0, 1.0, 1.0, 1.0)
        Texture.with_uri(GRASS_TEXTURE)
        TextureFiltering.linear()
        for quad in grass_tops { top_quad(quad.rect, quad.y) }
    }
    let dirt_sides = CombineMesh {
        name = "fountain_platform_dirt"
        dirt.material
        C.rgba(1.0, 1.0, 1.0, 1.0)
        Texture.with_uri(dirt.uri)
        TextureFiltering.linear()
        body_quads(0.0, 0.0, CENTER_LENGTH, CENTER_DEPTH, 0.0, CENTER_THICKNESS)
    }
    let solids = T {
        name = "fountain_platform_colliders"
        solid(0.0, 0.0, CENTER_LENGTH, CENTER_DEPTH, 0.0, CENTER_THICKNESS)
        for platform in blocks { solid(platform.x, platform.z, platform.size, platform.size, platform.top, platform.depth) }
    }

    // Every truss's ends: up from the central platform's +x end onto the
    // landing, then ring neighbours, then each tower to its nearest ring
    // platform.
    let landing = ring[0]
    let spans = [{
        a = [CENTER_LENGTH / 2.0, -TRUSS_HALF, 0.0]
        b = [landing.x - landing.size / 2.0, landing.top - TRUSS_HALF, landing.z]
    }]
    for i in range(RING_COUNT) { spans.push(level_span(ring[i], ring[(i + 1) % RING_COUNT])) }
    let high = towers()
    for tower in high { spans.push(level_span(tower, nearest(ring, tower.x, tower.z))) }
    // The towers' tops, joined through the middle one: golden in the sun.
    let gold_glow = gaussian_glow_material(1.0)
    let gold = { material = gold_glow color = GOLD_GLOW radius = GOLD_RADIUS faces = null }
    let gold_tops = { material = gold_glow color = GOLD_GLOW radius = TOP_GLOW_RADIUS faces = ["top"] }
    let upper = [deck_span(high[2], high[0]), deck_span(high[2], high[1])]

    let root = T {
        name = "fountain_platforms"
        Raycastable.disabled()
        tiles
        grass
        dirt_sides
        solids
        for span in spans { truss_between(span.a, span.b, steel, gold_tops) }
        for span in upper { truss_between(span.a, span.b, steel, gold) }
    }
    return root
}

// A flat profile walked in toward the centre (faces up), in rings, so the
// wave_grid vertex stage has vertices to move.
fn disc(radius, rings) {
    let profile = []
    for i in range(rings + 1) { profile.push([radius * (1.0 - i / rings), 0.0]) }
    return profile
}

// The pond's rim as a ring of invisible blocks, so you walk round the water
// instead of into it.
fn rim_block(radius, angle, width) {
    return T.position(radius * Math.sin(angle), 0.5, radius * Math.cos(angle)).rotation(0.0, angle, 0.0).scale(width, 1.0, 0.4) {
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
    }
}

fn rim_collider(radius, count) {
    let width = 2.0 * Math.pi * radius / count * 1.15
    return T {
        name = "pond_rim_collider"
        for i in range(count) { rim_block(radius, 2.0 * Math.pi * i / count, width) }
    }
}

export fn fountain_pond() {
    let water = T.position(FOUNTAIN_X, WATER_Y, 0.0) { name = "pond_water" }

    // Five faces: seen from above, the water never reflects downward.
    let probe = CubeCamera.size(256).faces("+x -x +y +z -z").near(0.05).far(100.0).exclude(water)

    // wave_grid's vertex stage reads the block's first three fields.
    let definition = MaterialDefinition(MaterialBase.wave_grid()).fragment("assets/shaders/pond-water.frag").inputs({
        time_seconds: f32, big_height: f32, big_length: f32,
        ripple_height: f32, ripple_length: f32, reflection_strength: f32, reflection_floor: f32,
        water_color: vec3, probe_position: vec3, box_min: vec3, box_max: vec3,
        environment: cube
    })
    let stone = Material(anime_surface_definition("middle")).inputs({
        shade_color = [0.40, 0.34, 0.44] shade_strength = 0.6 shade_threshold = 0.0 lit_threshold = 1.2
        rim_color = [1.0, 0.86, 0.66] rim_strength = 0.25 rim_power = 3.0
    })
    let water_material = Material(definition).inputs({
        // Long, slow swells (four times the wavelength they had), twice the
        // height, so the surface rolls gently and the reflection holds together.
        time_seconds = 0.0 big_height = 0.024 big_length = 5.2
        ripple_height = 0.006 ripple_length = 1.4
        // Reflective from any angle (0.55 looking straight down, rising to
        // full at grazing), over a reddish-beige pool floor colour.
        reflection_strength = 1.0 reflection_floor = 0.55
        water_color = [0.66, 0.50, 0.42]
        probe_position = PROBE box_min = BOX_MIN box_max = BOX_MAX
        environment = probe
    })
    // Bound with let before attach (an inline node isn't built until bound).
    let surface = R.lathe(disc(WATER_RADIUS, 24), 64) { water_material C.rgba(1.0, 1.0, 1.0, 1.0) }
    water.attach(surface)

    let root = T {
        name = "fountain_pond"
        platforms_and_trusses()
        T.position(FOUNTAIN_X, 0.0, 0.0) {
            rim_collider(3.1, 24)
            R.lathe(RIM, 64) { stone C.rgba(0.62, 0.60, 0.56, 1.0) }
            R.lathe(FOUNTAIN, 48) { stone C.rgba(0.80, 0.78, 0.72, 1.0) }
        }
        water
        T.position(PROBE[0], PROBE[1], PROBE[2]) { probe }
    }

    // The waves move (one input write a frame). The cube bakes once, a
    // moment after load so every mesh has reached the GPU; bake again
    // whenever the scene changes.
    let state = { time = 0.0 baked = false }
    on_global("FrameTick", fn(event) {
        state.time = state.time + event.dt_sec
        water_material.set_input("time_seconds", state.time)
        if !state.baked && state.time > 0.5 {
            state.baked = true
            probe.bake()
        }
    })
    on(probe, "CaptureReady", fn(event) { print("[fountain] cube baked") })
    return { root = root probe = probe }
}

let pond = fountain_pond()
pond.root

// You: a Mitten (voice drives the mouth), on the walkway in the central
// platform's +x half, 8.5 m from the fountain, facing it (-x).
let microphone = AudioInput {}
let voice_level = Amplitude.rolling_window(0.080).highpass(120.0).highpass_resonance(0.707).from(microphone) {}
let mouth_tuning = { center_rms = 0.0475 range_rms = 0.085 amount = 1.0 }
let legs_sidecar = null
if webcam_legs { legs_sidecar = "127.0.0.1:7301" }
let local = make_rooftop_player({
    prefix = "local" local_player = true avatar = "mitten" use_xr = use_xr use_desktop = use_desktop
    camera_far = 120.0 voice_level = voice_level mouth_tuning = mouth_tuning
    mediapipe_legs = legs_sidecar
})
let spawn = [4.5, 0.0, 0.0]
local.root.update_transform(spawn)
if use_desktop && !use_xr {
    I.speed(2.0) {
        name = "local_desktop_locomotion"
        InputTransformMode.forward_z() { fps_rotation() roll_axis_y() }
        local.root
    }
} else { local.locomotion }
if use_xr { XR.on() } else { XR.off() }
if use_desktop {
    on_global("KeyUp", fn(event) { if event.code == "KeyV" { local.toggle_camera_view() } })
}
if use_xr {
    on_global("XrButtonDown", fn(event) { if event.control == "ButtonY" { local.toggle_camera_view() } })
}

// Falling off any platform puts you back by the spawn.
fall_respawn("fountain_fall_respawn", { min_x = 3.0 max_x = 6.0 min_z = -1.0 max_z = 1.0 }, 0.0, 25.0)

// The Panels dock by the spawn, turned to face the fountain: avatar, mirror,
// input, humanoid (height and floor), graphics and network.
let panels = player_dock({
    prefix = "fountain" at = spawn yaw = Math.pi / 2.0 local = local use_xr = use_xr use_desktop = use_desktop
    choices = [{ id = "mitten" label = "Mitten" }, { id = "lumae" label = "Lumae" },
        { id = "miku" label = "Miku" }, { id = "succubus" label = "Succubus" }]
})
panels.root
