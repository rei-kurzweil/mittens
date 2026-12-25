import { shell_ui_material } from "./ui.mms"
import { thumbtack } from "../thumbtack.mms"
import { fastening_surface, fastening_world, fastening_local } from "../surface_fastener.mms"

let PANEL_WIDTH = 2.60
let PANEL_HEIGHT = 3.30
let EDGE = 0.10
let HEADER = 0.32
let CARD_UNIT = 0.05
let CARD_GAP = 0.05
let CARD_DEPTH = 0.008
let TACK_ROTATION = [Math.pi / 2.0, 0.0, 0.0]
let TACK_SCALE = [3.0, 3.0, 3.0]
let MAX_PINS = 24

export fn launcher_pins_panel(pointers: any, launch: any, starters: any) -> any {
    let size = UI.file_card_size()
    let card_width = size[0] * CARD_UNIT
    let card_height = size[1] * CARD_UNIT
    let panel = T {
        name = "launcher_pins_panel"
        shell_ui_material()
        T.position(0.0, 0.0, -0.014).scale(PANEL_WIDTH, PANEL_HEIGHT, 0.028) {
            R.cube() { C.rgba(0.92, 0.87, 0.79, 1.0) Raycastable.disabled() }
        }
        T.position(-PANEL_WIDTH / 2.0 + EDGE, PANEL_HEIGHT / 2.0 - 0.18, 0.009).scale(0.065, 0.065, 0.065) {
            Text.sdf(true) { "PINNED FILES" C.rgba(0.12, 0.08, 0.025, 1.0) }
        }
    }
    let receiver = fastening_surface(panel, PANEL_WIDTH, PANEL_HEIGHT)
    let held = { Left = null Right = null }
    let loose = { Left = null Right = null }
    let hover = { Left = null Right = null }
    let pinned = []
    let tacks = []
    let removed = []
    let staged = []
    let default_paths = {}
    let dismissed_paths = {}
    let known_paths = {}
    for entry in starters { default_paths[entry.path] = true }
    for saved in JSON.parse(App.launcher_pins()) {
        if !known_paths[saved.path] {
            known_paths[saved.path] = true
            if saved["hidden"] == true {
                removed.push(saved)
                dismissed_paths[saved.path] = true
            } else if !default_paths[saved.path] {
                staged.push(saved)
            }
        }
    }

    fn save() {
        let rows = []
        for card in pinned {
            if !default_paths[card.entry.path] {
                rows.push({ path = card.entry.path name = card.entry.name x = card.x y = card.y strength = card.tack.strength })
            }
        }
        for entry in removed {
            if dismissed_paths[entry.path] {
                rows.push({ path = entry.path name = entry.name x = 0.0 y = 0.0 strength = 1.0 hidden = true })
            }
        }
        App.save_launcher_pins(JSON.stringify(rows))
    }

    fn card_for(entry: any) -> any {
        let tile = UI.file_card(entry.name)
        let ink = C.rgba(0.0, 0.0, 0.0, 1.0) {}
        tile.query("#browser_filename_box").attach(ink)
        let node = T {
            name = "launcher_filename_card"
            T.position(-card_width / 2.0, card_height / 2.0, 0.0).scale(CARD_UNIT, CARD_UNIT, CARD_UNIT) {
                LayoutRoot {
                    available_width(size[0]) available_height(size[1]) unit_scale(1.0)
                    tile
                }
            }
        }
        panel.attach(node)
        let card = { entry = entry node = node face = fastening_surface(node, card_width, card_height) tack = null x = 0.0 y = 0.0 }
        on(node, "Click", fn(event) { if card.tack { launch(entry.path) } })
        return card
    }

    fn tack_for(strength: f32) -> any {
        let record = { node = thumbtack({ strength = strength }) card = null strength = strength }
        panel.attach(record.node)
        tacks.push(record)
        return record
    }

    fn park(card: any, x: f32, y: f32) {
        card.x = x
        card.y = y
        card.node.update_transform([x, y, CARD_DEPTH], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0])
    }

    fn reflow() {
        let positions = UI.file_card_grid((PANEL_WIDTH - 2.0 * EDGE) / CARD_UNIT, CARD_GAP / CARD_UNIT, len(pinned))
        for index in range(len(pinned)) {
            let at = positions[index]
            park(pinned[index], EDGE - PANEL_WIDTH / 2.0 + at[0] * CARD_UNIT,
                PANEL_HEIGHT / 2.0 - HEADER - at[1] * CARD_UNIT)
        }
    }

    fn attach_tack(card: any, tack: any) {
        card.node.attach(tack.node)
        tack.node.update_transform([card_width / 2.0 - 0.04, card_height / 2.0 - 0.04, 0.009], TACK_ROTATION, TACK_SCALE)
        card.tack = tack
        tack.card = card
        pinned.push(card)
        dismissed_paths[card.entry.path] = false
    }

    fn tray_tack() -> any {
        let tack = tack_for(1.0)
        tack.node.update_transform([EDGE - PANEL_WIDTH / 2.0, 0.13 - PANEL_HEIGHT / 2.0, 0.009], TACK_ROTATION, TACK_SCALE)
        return tack
    }
    let spare = tray_tack()

    fn follow(card: any, frame: any) {
        let aim = frame.world_trs()
        let target = fastening_world(aim, [0.0, 0.075, -0.34])
        let local = fastening_local(panel.world_trs(), target)
        if Math.abs(local[0]) < PANEL_WIDTH / 2.0 && Math.abs(local[1]) < PANEL_HEIGHT / 2.0 && Math.abs(local[2]) < 0.12 {
            let x = Math.clamp(local[0], (card_width - PANEL_WIDTH) / 2.0, (PANEL_WIDTH - card_width) / 2.0)
            let y = Math.clamp(local[1], (card_height - PANEL_HEIGHT) / 2.0, (PANEL_HEIGHT - card_height) / 2.0)
            park(card, x, y)
        } else {
            card.node.world_trs({ translation = target rotation_quat_xyzw = aim.rotation_quat_xyzw scale = [1.0, 1.0, 1.0] })
        }
    }

    fn bind_browser(browser: any) {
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
    fn already_pinned(path: str) -> bool {
        for card in pinned { if card.entry.path == path { return true } }
        return false
    }

    on_global("XrButtonDown", fn(event) {
        if event.control != "LeftGrip" && event.control != "RightGrip" { return }
        let hand = event.hand
        let target = hover[hand]
        if !target || held[hand] { return }
        let entry = FileBrowser.entry_at(target.browser, target.hit)
        if !entry || already_pinned(entry.path) { return }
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
        if !card.tack { loose[hand] = card }
    })
    on_global("FrameTick", fn(event) {
        for hand in ["Left", "Right"] {
            if held[hand] && !held[hand].tack { follow(held[hand], pointers[hand].frame) }
        }
    })

    on_global("PointerReleased", fn(event) {
        for tack in tacks {
            if event.target != tack.node || tack.card { continue }
            if len(pinned) < MAX_PINS {
                for hand in ["Left", "Right"] {
                    let card = held[hand]
                    if !card { card = loose[hand] }
                    if !card || card.tack || already_pinned(card.entry.path) { continue }
                    if !tack.node.fastener.pierces(card.face, receiver) { continue }
                    attach_tack(card, tack)
                    loose[hand] = null
                    if tack == spare { spare = tray_tack() }
                    reflow()
                    save()
                    return
                }
            }
            if tack == spare {
                panel.attach(tack.node)
                tack.node.update_transform([EDGE - PANEL_WIDTH / 2.0, 0.13 - PANEL_HEIGHT / 2.0, 0.009], TACK_ROTATION, TACK_SCALE)
            } else {
                let kept = []
                for other in tacks { if other != tack { kept.push(other) } }
                tacks = kept
                tack.node.remove_subtree()
            }
            return
        }
    })
    on_global("PointerGrabbed", fn(event) {
        for tack in tacks {
            if event.target != tack.node || !tack.card { continue }
            let card = tack.card
            let remaining = []
            for other in pinned { if other != card { remaining.push(other) } }
            pinned = remaining
            if default_paths[card.entry.path] && !dismissed_paths[card.entry.path] {
                let kept = []
                for entry in removed { if entry.path != card.entry.path { kept.push(entry) } }
                kept.push(card.entry)
                removed = kept
                dismissed_paths[card.entry.path] = true
            }
            card.node.remove_subtree()
            tack.card = null
            reflow()
            save()
            return
        }
    })

    for entry in starters {
        if len(pinned) + len(staged) < MAX_PINS && !dismissed_paths[entry.path] {
            attach_tack(card_for(entry), tack_for(1.0))
        }
    }
    for saved in staged { attach_tack(card_for(saved), tack_for(saved.strength)) }
    reflow()
    return { root = panel bind_browser = bind_browser clear_browser = clear_browser }
}
