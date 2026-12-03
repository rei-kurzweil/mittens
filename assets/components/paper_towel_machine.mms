import { ship_box } from "./ship_parts.mms"

// A wall paper towel dispenser you can pull towels from. One towel hangs
// out of the slot; grabbing it takes it (the next one hangs in its place),
// and letting go lays it flat and drops it, sliding to rest on whatever is
// below. A loose towel can be picked up again. The machine keeps `count`
// towels in turn: when one is needed for the slot, the one taken longest
// ago (not one in a hand) comes back. Local to this peer (not synced).
//
// Faces +Z like the other wall fixtures; the origin is the housing's middle.
// options (optional): name ("paper_towel_machine"), count (5).
let SHEET = [0.22, 0.17, 0.003]
let SLOT = [0.0, -0.19, 0.10]
// Hanging from the slot: the sheet's top edge just inside it.
let HANG = [0.0, -0.19 - 0.085 + 0.01, 0.10]
// Lying flat: a quarter turn about X (its face up), as a quaternion.
let FLAT = [-0.70710678, 0.0, 0.0, 0.70710678]

export fn paper_towel_machine(options) {
    let name = "paper_towel_machine"
    let count = 5
    if options && options["name"] != null { name = options.name }
    if options && options["count"] != null { count = options.count }
    let paper = Material(MaterialDefinition.anime())
    let towels = []
    let state = { hanging = -1 taken = 0 dropping = [] tick = null }
    let root = T {
        name = name
        CombineMesh {
            Material(MaterialDefinition.anime())
            ship_box([0.0, 0.0, 0.0], [0.42, 0.46, 0.18], [0.52, 0.59, 0.55])
            // A darker band round the slot and a window showing the stack.
            ship_box([SLOT[0], SLOT[1], 0.095], [0.32, 0.035, 0.012], [0.10, 0.15, 0.14])
            ship_box([0.0, 0.07, 0.092], [0.12, 0.16, 0.006], [0.95, 0.94, 0.86])
        }
    }

    // Spares wait inside the housing, out of sight.
    fn stow(towel) {
        towel.gravity.set_enabled(false)
        towel.motion.reset()
        towel.pose.update_transform([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0])
        towel.pose.set_rendered(false)
    }
    fn hang(towel) {
        towel.gravity.set_enabled(false)
        towel.motion.reset()
        towel.pose.update_transform(HANG, [0.0, 0.0, 0.0], [1.0, 1.0, 1.0])
        towel.pose.set_rendered(true)
    }
    // Released towels lie flat and fall from the next frame, once the grab
    // has handed them back to their own parent.
    fn drop_released(event) {
        for towel in state.dropping {
            if !towel.held {
                let here = towel.pose.world_trs()
                towel.pose.world_trs({ translation = here.translation rotation_quat_xyzw = FLAT scale = here.scale })
                towel.gravity.set_enabled(true)
            }
        }
        state.dropping = []
        state.tick.remove()
        state.tick = null
    }
    // The next towel into the slot: the one taken longest ago, not held.
    fn refill() {
        let best = -1
        for i in range(len(towels)) {
            let towel = towels[i]
            if !towel.held && i != state.hanging && (best < 0 || towel.taken < towels[best].taken) { best = i }
        }
        state.hanging = best
        if best >= 0 { hang(towels[best]) }
    }
    fn make(i) {
        let sheet = T.scale(SHEET[0], SHEET[1], SHEET[2]) {
            R.cube() { paper C.rgba(0.95, 0.94, 0.88, 1.0) }
        }
        let pose = T {
            name = name + "_towel_" + i
            Grabbable {}
            Raycastable.enabled()
            Zone.sphere(0.012) { Collidable.slide() {} }
            sheet
        }
        let motion = Velocity { name = name + "_towel_" + i + "_velocity" pose }
        let gravity = Gravity.enabled(false) { name = name + "_towel_" + i + "_gravity" motion }
        let towel = { pose = pose motion = motion gravity = gravity held = false taken = 0 }
        on(pose, "GrabStart", fn(event) {
            if event.target != pose { return }
            towel.held = true
            towel.gravity.set_enabled(false)
            towel.motion.reset()
            if state.hanging == i {
                state.taken = state.taken + 1
                towel.taken = state.taken
                refill()
            }
        })
        on(pose, "GrabEnd", fn(event) {
            if event.target != pose { return }
            towel.held = false
            state.dropping.push(towel)
            if !state.tick { state.tick = on(world, "FrameTick", drop_released) }
        })
        root.attach(gravity)
        return towel
    }
    for i in range(count) {
        let towel = make(i)
        towels.push(towel)
        stow(towel)
    }
    refill()
    return root
}
