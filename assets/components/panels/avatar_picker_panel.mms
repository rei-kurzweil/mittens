// The caller supplies the avatar choices and owns avatar construction.
//
// Without show_actors, a card calls on_select(choice_id) for the local player.
// With show_actors = true the panel shows every actor in the world
// (docs/task/actors-and-agents.md): a row of chips picks who is choosing
// (the local player first), each card lists the actors using that avatar,
// and a card sets the chosen actor's avatar. The caller loads avatars from
// the actors' ActorChanged signals. An optional unavailable_reason(choice_id)
// returns a status message when a choice cannot be applied.
let UNIT_SCALE = 0.06
let CARD_WIDTH = 6.5
let CHIP_HEIGHT = 0.95
let CHIP = [0.80, 0.74, 0.92, 1.0]
let CHIP_SELECTED = [0.45, 0.32, 0.70, 1.0]
let CHIP_TEXT = [0.12, 0.10, 0.16, 1.0]
let CHIP_SELECTED_TEXT = [1.0, 1.0, 1.0, 1.0]

fn avatar_button(choice, on_select) {
    let button = T {
        name = "avatar_picker_" + choice.id
        Raycastable.click_only() { interaction_priority(180.0) }
        Style {
            display("flex") width(CARD_WIDTH) height(3.6)
            text_align("center") vertical_align("middle")
            font_size(0.68)
            background_color([0.88, 0.81, 0.66, 1.0]) background_z(0.01)
        }
        // The layout background supplies a single hit surface under the whole label.
        T.position(0.0, 0.0, 0.03) { Raycastable.disabled() Text.sdf(true) { choice.label } }
    }
    on(button, "Click", fn(event) { on_select(choice.id) })
    return button
}

// A small label brick. Clickable chips carry their own hit surface (the
// layout background), like the avatar cards.
fn chip(label, chip_width, selected, clickable) {
    let background = CHIP
    let text = CHIP_TEXT
    if selected {
        background = CHIP_SELECTED
        text = CHIP_SELECTED_TEXT
    }
    let face = T.position(0.0, 0.0, 0.03) { Raycastable.disabled() Text.sdf(true) { label } }
    if clickable {
        return T {
            Raycastable.click_only() { interaction_priority(181.0) }
            Style {
                display("flex") width(chip_width) height(CHIP_HEIGHT)
                text_align("center") vertical_align("middle") font_size(0.5)
                background_color(background) background_z(0.012) color(text)
            }
            face
        }
    }
    return T {
        Style {
            display("flex") width(chip_width) height(CHIP_HEIGHT)
            text_align("center") vertical_align("middle") font_size(0.5)
            background_color(background) background_z(0.012) color(text)
        }
        face
    }
}

// Actors by panel order; equal orders keep world order.
fn sorted_actors() {
    let actors = query_all("actor")
    let taken = {}
    let sorted = []
    for pass in range(len(actors)) {
        let best = -1
        for i in range(len(actors)) {
            if !taken["" + i] && (best < 0 || actors[i].order() < actors[best].order()) { best = i }
        }
        taken["" + best] = true
        sorted.push(actors[best])
    }
    return sorted
}

export fn avatar_picker_panel(options) {
    let show_actors = options["show_actors"] == true
    let status = Text.sdf(true) { name = "avatar_picker_status" options.status }
    let panel_width = 1.6
    for choice in options.choices { panel_width = panel_width + CARD_WIDTH + 0.45 }
    let state = { selected = null chips = [] bindings = [] }
    // Chip mounts: the "choosing for" row and one stack under each card.
    let actor_row = null
    if show_actors {
        actor_row = T {
            name = "avatar_picker_actors"
            Style { display("flex") flex_direction("row") flex_wrap("wrap") width(100%) gap(0.3) }
        }
    }
    let stacks = {}
    for choice in options.choices {
        stacks[choice.id] = T {
            name = "avatar_picker_" + choice.id + "_actors"
            Style { display("flex") flex_direction("column") width(CARD_WIDTH) row_gap(0.2) }
        }
    }
    fn select(id: str) {
        if !show_actors {
            options.on_select(id)
            return
        }
        let actor = state.selected
        if actor && actor.is_alive() {
            let unavailable_reason = options["unavailable_reason"]
            if unavailable_reason {
                let message = unavailable_reason(id)
                if message {
                    status.set_text(message)
                    return
                }
            }
            actor.set_avatar(id)
        }
    }
    let cards = T {
        Style { display("flex") flex_direction("row") width(100%) gap(0.45) }
        for choice in options.choices {
            T {
                Style { display("flex") flex_direction("column") width(CARD_WIDTH) row_gap(0.3) }
                avatar_button(choice, select)
                stacks[choice.id]
            }
        }
    }
    let title = "Your avatar"
    if show_actors { title = "Avatars" }
    let content = T {
        Style {
            display("flex") flex_direction("column") width(panel_width)
            padding(0.8) row_gap(0.55)
            background_color([0.98, 0.95, 0.84, 1.0]) background_z(-0.02)
            color([0.12, 0.10, 0.16, 1.0])
        }
        T {
            Style { display("block") width(100%) height(1.25) font_size(0.82) }
            T.position(0.0, 0.0, 0.03) { Text.sdf(true) { title } }
        }
    }
    if show_actors { content.attach(actor_row) }
    content.attach(cards)
    let status_row = T {
        Style { display("block") width(100%) height(1.45) font_size(0.60) }
        T.position(0.0, 0.0, 0.03) { status }
    }
    content.attach(status_row)
    let panel = T {
        name = options.root_name
        Selectable.off()
        Unlit {}
        LayoutRoot {
            available_width(panel_width)
            unit_scale(UNIT_SCALE)
            content
        }
    }

    fn chooseable(actor) { return actor.kind() != "replica" || actor.represents() != "player" }
    fn refresh() {
        for old in state.chips { old.remove_subtree() }
        state.chips = []
        let actors = sorted_actors()
        let selected_alive = false
        for actor in actors {
            if actor == state.selected { selected_alive = true }
        }
        if !selected_alive {
            state.selected = null
            for actor in actors {
                if !state.selected && actor.kind() == "player" { state.selected = actor }
            }
            for actor in actors {
                if !state.selected && chooseable(actor) { state.selected = actor }
            }
        }
        for actor in actors {
            let selected = actor == state.selected
            // Other people choose their own avatars: no chip to choose for them.
            if chooseable(actor) {
                let pick = chip(actor.label(), 3.3, selected, true)
                on(pick, "Click", fn(event) {
                    state.selected = actor
                    refresh()
                })
                actor_row.attach(pick)
                state.chips.push(pick)
            }
            let stack = stacks[actor.avatar()]
            if stack {
                let worn = chip(actor.label(), CARD_WIDTH, selected, false)
                stack.attach(worn)
                state.chips.push(worn)
            }
        }
    }
    if show_actors {
        refresh()
        // Label and avatar changes, and actors added or removed. Stops with
        // the panel.
        fn refresh_while_open(event) {
            if panel.is_alive() {
                refresh()
                return
            }
            for binding in state.bindings { binding.remove() }
            state.bindings = []
        }
        state.bindings.push(on_global("ActorChanged", refresh_while_open))
        state.bindings.push(on_global("ActorsChanged", refresh_while_open))
    }
    return { root = panel width = panel_width * UNIT_SCALE set_status = fn(text) { status.set_text(text) } }
}
