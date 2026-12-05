// hover-glow-grid.mms
//
// HoverStart / HoverEnd: a grid of yellow, pink and cyan squares, circles and
// triangles on a terraced garden under the twilight moon. Each shape glows
// softly (a gaussian halo behind it, all halos one instanced draw); point a
// hand (or the mouse) at one and its glow and colour brighten until the
// pointer leaves. Each pointer sends its own start and end, so a shape stays
// lit while either hand is on it.
//
// Run: cargo run --release -- load examples/hover-glow-grid.mms
import { make_rooftop_player } from "../assets/components/characters/rooftop_player.mms"
import { kawaii_twilight_sky } from "../assets/components/backgrounds/kawaii-twilight-sky.mms"
import { terraced_garden } from "../assets/components/platforms/terraced_garden.mms"
import { gaussian_glow_material, glow_point, glow_rect } from "../assets/components/materials/glow_splat.mms"
import { fall_respawn } from "../assets/components/fall_respawn.mms"

// View flags: XR-only by default. Set use_desktop = true (and use_xr = false)
// for the desktop camera instead.
let use_xr = true
let use_desktop = false

RendererSettings { window_visible(use_desktop) window_size(1280, 800) }
AL.rgb(0.30, 0.26, 0.36)
T.position(-2.0, 6.0, -4.0) { DL { intensity(0.55) color(0.86, 0.82, 1.0) } }

Raycastable.disabled() {
    Selectable.off()
    kawaii_twilight_sky(false)
}

// The garden: its upper deck's floor is at the origin, the ramp runs down
// toward -Z onto the landing. It has no collision of its own.
terraced_garden()
fn solid(x, y, z, width, height, depth) {
    return T.position(x, y, z).scale(width, height, depth) {
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
    }
}
T {
    name = "garden_colliders"
    solid(0.0, -0.11, 0.0, 6.0, 0.22, 4.0)
    T.position(0.0, -0.7, -4.5).rotation(-0.2730087, 0.0, 0.0) { solid(0.0, -0.11, 0.0, 3.0, 0.22, 5.19230199) }
    solid(0.0, -1.51, -9.5, 7.0, 0.22, 5.0)
}

// The grid: rows of squares, circles and triangles, colours cycling across,
// standing at the deck's far edge and facing you.
let YELLOW = [1.0, 0.90, 0.40]
let PINK = [1.0, 0.58, 0.80]
let CYAN = [0.45, 0.92, 1.0]
let COLORS = [YELLOW, PINK, CYAN]
let SHAPES = ["square", "circle", "triangle"]
let COLUMNS = 6
let SIZE = 0.2
let SPACING = 0.3
let GLOW_RADIUS = 0.14
let GLOW_REST = 0.35  // halo alpha (its brightness) at rest
let GLOW_HOVER = 1.0  // and while hovered

fn shape_mesh(kind, color) {
    if kind == "circle" { return R.circle_2d() { C.rgba(color[0], color[1], color[2], 1.0) EM.on() Raycastable.click_only() } }
    if kind == "triangle" { return R.triangle() { C.rgba(color[0], color[1], color[2], 1.0) EM.on() Raycastable.click_only() } }
    return R.square() { C.rgba(color[0], color[1], color[2], 1.0) EM.on() Raycastable.click_only() }
}

fn halo(kind, color) {
    let rgba = [color[0], color[1], color[2], GLOW_REST]
    if kind == "square" { return glow_rect(SIZE, SIZE, GLOW_RADIUS, rgba) }
    return glow_point(SIZE * 0.5 + GLOW_RADIUS, rgba)
}

fn lighter(color, amount) {
    return [color[0] + (1.0 - color[0]) * amount, color[1] + (1.0 - color[1]) * amount,
        color[2] + (1.0 - color[2]) * amount, 1.0]
}

// Lit while any pointer is on it: every pointer sends its own start and end.
fn light_on_hover(shape, mesh, glow_mesh, color) {
    let cell = { pointers = 0 }
    fn light(on) {
        if on {
            glow_mesh.set_color([color[0], color[1], color[2], GLOW_HOVER])
            mesh.set_color(lighter(color, 0.45))
        } else {
            glow_mesh.set_color([color[0], color[1], color[2], GLOW_REST])
            mesh.set_color([color[0], color[1], color[2], 1.0])
        }
    }
    on(shape, "HoverStart", fn(event) {
        cell.pointers = cell.pointers + 1
        if cell.pointers == 1 { light(true) }
    })
    on(shape, "HoverEnd", fn(event) {
        cell.pointers = Math.max(0, cell.pointers - 1)
        if cell.pointers == 0 { light(false) }
    })
}

let shapes = []
let halos = []
for row in range(len(SHAPES)) {
    for column in range(COLUMNS) {
        let kind = SHAPES[row]
        let color = COLORS[(row + column) % len(COLORS)]
        let x = (column - (COLUMNS - 1) / 2.0) * SPACING
        let y = ((len(SHAPES) - 1) / 2.0 - row) * SPACING
        let mesh = shape_mesh(kind, color)
        let shape = T.position(x, y, 0.0).scale(SIZE, SIZE, 1.0) { name = "hover_" + kind mesh }
        // A little behind the shape, so the shape stays crisp on its glow.
        let glow = T.position(x, y, -0.01) { halo(kind, color) }
        shapes.push(shape)
        halos.push(glow)

        light_on_hover(shape, mesh, glow.query("renderable"), color)
    }
}

T.position(0.0, 1.35, -1.6) {
    name = "hover_grid"
    for shape in shapes { shape }
    T {
        name = "hover_grid_glow"
        Raycastable.disabled()
        gaussian_glow_material(1.0)
        for glow in halos { glow }
    }
}

// You: a Mitten on the upper deck, facing the grid (-Z).
let local = make_rooftop_player({
    prefix = "local" local_player = true avatar = "mitten" use_xr = use_xr use_desktop = use_desktop
    camera_far = 200.0
})
let spawn = [0.0, 0.0, 1.0]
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

// Off the edge: back onto the deck.
fall_respawn("hover_fall_respawn", { min_x = -1.0 max_x = 1.0 min_z = 0.5 max_z = 1.5 }, 0.0, 12.0)
