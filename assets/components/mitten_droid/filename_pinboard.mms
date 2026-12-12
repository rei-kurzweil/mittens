import { ui_unlit_material } from "../materials/ui_unlit.mms"
import { thumbtack } from "../thumbtack.mms"
import { fastening_surface, fastening_world, fastening_local } from "../surface_fastener.mms"

let BOARD_WIDTH = 0.94
let BOARD_HEIGHT = 1.1
let CARD_WIDTH = 0.38
let CARD_HEIGHT = 0.084
let CARD_GAP = 0.008
let TACK_SCALE = [3.0, 3.0, 3.0]
let MAX_PINS = 24

export fn filename_pinboard(pointers, launch) {
    let ink = ui_unlit_material()
    let board = T {
        name = "launcher_pinboard"
        T.position(0.0, 0.0, -0.019).scale(BOARD_WIDTH, BOARD_HEIGHT, 0.038) {
            R.cube() { ink C.rgba(0.38, 0.25, 0.19, 1.0) Raycastable.disabled() }
        }
        T.position(-0.42, 0.50, 0.006).scale(0.034, 0.034, 0.034) {
            Text.sdf(true) { "Pinned files" C.rgba(1.0, 0.91, 0.75, 1.0) }
        }
    }
    let receiver = fastening_surface(board, BOARD_WIDTH, BOARD_HEIGHT)
    let held = { Left = null Right = null }
    let loose = { Left = null Right = null }
    let hover = { Left = null Right = null }
    let pinned = []
    let tacks = []

    fn save() {
        let rows = []
        for card in pinned {
            rows.push({ path = card.entry.path name = card.entry.name x = card.x y = card.y strength = card.bond.strength })
        }
        App.save_launcher_pins(JSON.stringify(rows))
    }

    fn card_for(entry) {
        let title = entry.name
        let font_scale = 0.022 * Math.min(1.0, 24.0 / Math.max(1.0, len(title)))
        let node = T {
            name = "launcher_filename_card"
            T.position(0.0, 0.0, -0.002).scale(CARD_WIDTH, CARD_HEIGHT, 0.004) {
                R.cube() { ink C.rgba(1.0, 0.96, 0.86, 1.0) Raycastable.click_only() }
            }
            T.position(-0.172, -0.007, 0.003).scale(font_scale, font_scale, font_scale) {
                Text.sdf(true) { title C.rgba(0.12, 0.08, 0.045, 1.0) }
            }
        }
        board.attach(node)
        let card = { entry = entry node = node face = fastening_surface(node, CARD_WIDTH, CARD_HEIGHT)
            bond = null x = 0.0 y = 0.0 }
        on(node, "Click", fn(event) { if card.bond { launch(entry.path) } })
        return card
    }

    fn tack_for(x, y, strength) {
        let tack = thumbtack({ strength = strength })
        board.attach(tack)
        tack.update_transform([x, y, 0.009], [Math.pi / 2.0, 0.0, 0.0], TACK_SCALE)
        let record = { node = tack card = null }
        tacks.push(record)
        return record
    }

    fn park(card, x, y) {
        card.x = Math.clamp(x, -(BOARD_WIDTH - CARD_WIDTH) / 2.0, (BOARD_WIDTH - CARD_WIDTH) / 2.0)
        card.y = Math.clamp(y, -0.43, 0.38)
        card.node.update_transform([card.x, card.y, CARD_GAP], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0])
    }

    fn follow(card, frame) {
        let aim = frame.world_trs()
        let target = fastening_world(aim, [0.0, 0.075, -0.34])
        let local = fastening_local(board.world_trs(), target)
        if Math.abs(local[0]) < BOARD_WIDTH / 2.0 && Math.abs(local[1]) < BOARD_HEIGHT / 2.0 && Math.abs(local[2]) < 0.12 {
            park(card, local[0], local[1])
        } else {
            card.node.world_trs({ translation = target rotation_quat_xyzw = aim.rotation_quat_xyzw scale = [1.0, 1.0, 1.0] })
        }
    }

    fn bind_browser(browser) {
        on(browser, "HoverStart", fn(event) {
            for hand in ["Left", "Right"] {
                if event.pointer == pointers[hand].pointer { hover[hand] = { browser = browser hit = event.renderable } }
            }
        })
        on(browser, "HoverEnd", fn(event) {
            for hand in ["Left", "Right"] {
                if event.pointer == pointers[hand].pointer && hover[hand] && hover[hand].hit == event.renderable { hover[hand] = null }
            }
        })
    }

    fn clear_browser() { hover.Left = null hover.Right = null }

    on_global("XrButtonDown", fn(event) {
        if event.control != "LeftGrip" && event.control != "RightGrip" { return }
        let hand = event.hand
        let target = hover[hand]
        if !target || held[hand] { return }
        let entry = FileBrowser.entry_at(target.browser, target.hit)
        if !entry { return }
        if loose[hand] { loose[hand].node.remove_subtree() loose[hand] = null }
        let card = card_for(entry)
        held[hand] = card
        follow(card, pointers[hand].frame)
    })
    on_global("XrButtonUp", fn(event) {
        if event.control != "LeftGrip" && event.control != "RightGrip" { return }
        let hand = event.hand
        let card = held[hand]
        if !card { return }
        held[hand] = null
        if !card.bond { loose[hand] = card }
    })
    on_global("FrameTick", fn(event) {
        for hand in ["Left", "Right"] {
            if held[hand] && !held[hand].bond { follow(held[hand], pointers[hand].frame) }
        }
    })

    on_global("PointerReleased", fn(event) {
        if len(pinned) >= MAX_PINS { return }
        for tack in tacks {
            if event.target != tack.node || tack.card { continue }
            for hand in ["Left", "Right"] {
                let card = held[hand]
                if !card { card = loose[hand] }
                if !card || card.bond { continue }
                let bond = tack.node.fastener.fasten(card.face, receiver)
                if !bond { continue }
                let at = fastening_local(board.world_trs(), card.node.world_trs().translation)
                card.x = at[0] card.y = at[1]
                card.bond = bond tack.card = card
                loose[hand] = null
                pinned.push(card)
                save()
                return
            }
        }
    })
    on_global("PointerGrabbed", fn(event) {
        for tack in tacks {
            if event.target != tack.node || !tack.card { continue }
            let remaining = []
            for card in pinned { if card != tack.card { remaining.push(card) } }
            pinned = remaining
            tack.card.node.remove_subtree()
            tack.card = null
            save()
            return
        }
    })

    for saved in JSON.parse(App.launcher_pins()) {
        let card = card_for(saved)
        park(card, saved.x, saved.y)
        let tack = tack_for(card.x, card.y + 0.032, saved.strength)
        card.node.attach(tack.node)
        tack.node.update_transform([0.0, 0.032, 0.0], [Math.pi / 2.0, 0.0, 0.0], TACK_SCALE)
        tack.card = card
        card.bond = { strength = saved.strength }
        pinned.push(card)
    }
    tack_for(-0.32, -0.49, 1.0)
    tack_for(-0.22, -0.49, 1.0)
    return { root = board bind_browser = bind_browser clear_browser = clear_browser }
}
