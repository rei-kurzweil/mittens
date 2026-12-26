import { velvet, chrome, brushed_metal, VELVET_RED } from "./ttc_materials.mms"

// TTC subway seats, a part for the new car. A seat is a red velvet cushion
// and backrest (worn pale in the middle, ttc_materials.mms velvet) with a
// shiny chrome bezel round the backrest's top and sides and the cushion's
// front and sides, on a dark pedestal. The backrest leans back a little.
//
// seat_bank(count, options): `count` seats side by side (2 or 3, the TTC's
// cluster sizes); seat(options) is one. Frame: the sitters face local +Z,
// the origin is on the floor under the middle of the bank, the backrest at
// -Z. Each bank is three combined meshes (velvet, chrome, pedestals).
// options (optional): name, color ([r, g, b] velvet).
// Returns { root, width, depth, seat_height }.
//
// seat_bank_parts(count, color): the bank's { velvet, chrome, frame } parts
// in its frame and its size, for the caller to combine many banks into one
// mesh of each (subway_car.mms).
//
// simple_seat_bank(count): the same bank from afar, as three boxes: a red
// cushion and backrest, and a silver frame behind them down to the floor.
// Returns { velvet, chrome }, to combine the same way.
type SeatOptions = { name?: str, color?: vec3 }

export let SEAT_WIDTH: f32 = 0.46
export let SEAT_HEIGHT: f32 = 0.45
let SEAT_GAP = 0.02
let CUSHION_DEPTH = 0.44
let CUSHION_THICK = 0.10
let BACK_BOTTOM = 0.50
let BACK_TOP = 1.02
let BACK_THICK = 0.08
// Radians the backrest leans back.
let BACK_LEAN = 0.12
let BEZEL = 0.025
let PEDESTAL = [0.08, 0.35, 0.30]
let FRAME_COLOR = [0.10, 0.10, 0.11]

fn block(position: vec3, size: vec3, color: vec3) -> any {
    return T.position(position[0], position[1], position[2]).scale(size[0], size[1], size[2]) {
        R.cube() { C.rgba(color[0], color[1], color[2], 1.0) }
    }
}

// The backrest's frame: leaning back about its bottom edge.
fn back_frame(x: f32, contents: any) -> any {
    let z = -CUSHION_DEPTH / 2.0 - BACK_THICK / 2.0 + 0.02
    let frame = T.position(x, BACK_BOTTOM, z).rotation(-BACK_LEAN, 0.0, 0.0) {}
    frame.attach(contents)
    return frame
}

export fn seat_bank_parts(count: f32, color: vec3) -> any {
    let width = count * SEAT_WIDTH + (count - 1) * SEAT_GAP
    let back_height = BACK_TOP - BACK_BOTTOM
    let cushion_y = SEAT_HEIGHT - CUSHION_THICK / 2.0
    let bezel_y = SEAT_HEIGHT - CUSHION_THICK
    let velvet_parts = []
    let chrome_parts = []
    let frame_parts = []
    for i in range(count) {
        let x = -width / 2.0 + SEAT_WIDTH / 2.0 + i * (SEAT_WIDTH + SEAT_GAP)
        // Cushion and backrest.
        velvet_parts.push(block([x, cushion_y, 0.0], [SEAT_WIDTH, CUSHION_THICK, CUSHION_DEPTH], color))
        velvet_parts.push(back_frame(x, block([0.0, back_height / 2.0, 0.0], [SEAT_WIDTH, back_height, BACK_THICK], color)))
        // Bezel: round the backrest's top and sides...
        // Bound with let: a component literal passed straight to a function
        // is a tree, not a live component, and attach needs a component.
        let bezel = T {
            block([0.0, back_height + BEZEL / 2.0, 0.0], [SEAT_WIDTH + 2.0 * BEZEL, BEZEL, BACK_THICK + 0.01], [1.0, 1.0, 1.0])
            for side in [-1.0, 1.0] {
                block([side * (SEAT_WIDTH + BEZEL) / 2.0, back_height / 2.0, 0.0], [BEZEL, back_height, BACK_THICK + 0.01], [1.0, 1.0, 1.0])
            }
        }
        chrome_parts.push(back_frame(x, bezel))
        // ...and under the cushion's front and sides.
        chrome_parts.push(block([x, bezel_y - BEZEL / 2.0, CUSHION_DEPTH / 2.0], [SEAT_WIDTH + 2.0 * BEZEL, BEZEL, BEZEL], [1.0, 1.0, 1.0]))
        for side in [-1.0, 1.0] {
            chrome_parts.push(block([x + side * (SEAT_WIDTH + BEZEL) / 2.0, bezel_y - BEZEL / 2.0, 0.0], [BEZEL, BEZEL, CUSHION_DEPTH], [1.0, 1.0, 1.0]))
        }
        frame_parts.push(block([x, PEDESTAL[1] / 2.0, 0.0], PEDESTAL, FRAME_COLOR))
    }
    let velvet_root = T { for part in velvet_parts { part } }
    let chrome_root = T { for part in chrome_parts { part } }
    let frame_root = T { for part in frame_parts { part } }
    return { velvet = velvet_root chrome = chrome_root frame = frame_root
        width = width depth = CUSHION_DEPTH + BACK_THICK seat_height = SEAT_HEIGHT }
}

export fn seat_bank(count: f32, options: SeatOptions) -> any {
    let name = "ttc_seat_bank"
    let color = VELVET_RED
    if options != null {
        if options.name != null { name = options.name }
        if options.color != null { color = options.color }
    }
    let parts = seat_bank_parts(count, color)
    let chrome_surface = chrome()
    let root = T {
        name = name
        CombineMesh {
            name = name + "_velvet"
            velvet()
            parts.velvet
        }
        CombineMesh {
            name = name + "_chrome"
            chrome_surface.material
            Texture.with_uri(chrome_surface.uri)
            TextureFiltering.linear()
            parts.chrome
        }
        CombineMesh {
            name = name + "_frame"
            // The car's shared anime material, untextured here.
            brushed_metal().material
            parts.frame
        }
    }
    return { root = root width = parts.width depth = parts.depth seat_height = parts.seat_height }
}

export fn simple_seat_bank(count: f32) -> any {
    let width = count * SEAT_WIDTH + (count - 1) * SEAT_GAP
    let back_height = BACK_TOP - BACK_BOTTOM
    let cushion = block([0.0, SEAT_HEIGHT - CUSHION_THICK / 2.0, 0.0], [width, CUSHION_THICK, CUSHION_DEPTH], VELVET_RED)
    let back = back_frame(0.0, block([0.0, back_height / 2.0, 0.0], [width, back_height, BACK_THICK], VELVET_RED))
    // From the floor to a bezel's height over the backrest, its front set
    // back 2 cm from the velvet's.
    let frame_height = BACK_TOP + BEZEL
    let frame = back_frame(0.0, block([0.0, frame_height / 2.0 - BACK_BOTTOM, -0.015],
        [width + 2.0 * BEZEL, frame_height, BACK_THICK - 0.01], [1.0, 1.0, 1.0]))
    let velvet_parts = T { cushion back }
    let chrome_parts = T { frame }
    return { velvet = velvet_parts chrome = chrome_parts }
}

export fn seat(options: SeatOptions) -> any {
    return seat_bank(1, options)
}
