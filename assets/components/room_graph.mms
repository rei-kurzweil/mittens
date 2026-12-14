// A room graph in MMS: the mock the native Room / RoomGraph components
// replaced (docs/task/room-system-distance-streaming.md). The Subway Station
// and Radio Tower use the native ones; the puppy room still uses this.
// room_box below is shared by both.
//
// A room has an id, views, zones and callbacks. Entering a zone makes its
// room current. Leaving the room's last occupied zone switches you to
// another room you still occupy. With no occupied zones, the graph keeps
// the current room or switches to the configured fallback. Links are undirected.
// The rooms within load_distance links of yours are loaded: their views
// drawn (T.set_rendered), the rest not drawn. Rooms keep their state and
// collision either way: this switches drawing, not existence.
//
// room_graph(options): options.player (the movement root whose zone events
// count), load_distance (1), local_point(world_point) for a placed graph,
// fallback_room (optional room id to use when the player leaves every zone).
// graph.room({ id, views ([T]), zones ([Zone]), with ([ids] also loaded
//   while this is your room), on_load(), on_unload() (each time it becomes
//   loaded or not; build lazily in on_load), on_enter(), on_exit() (each
//   time it becomes or stops being your room) })
// graph.link(a, b)
// graph.start(id): your room to begin with; applies the loading.
// graph.hold(id, seconds): keep a room loaded for at least that long
//   wherever you are (a camera capturing it, say); hold again to extend.
// graph.release(id, after): end a hold that many seconds from now.
// graph.draw_with(node, [ids]): node (a T) drawn while any of those rooms
//   is loaded: for what stands between rooms (a door, a grate in a
//   doorway), which neither room's view alone should own.
// graph.view_from(id or null): a second viewpoint (looking through a
//   camera somewhere else): the rooms within load_distance of it load too,
//   until view_from(null).
// graph.current(), graph.loaded(id), graph.distance(id) (links from your
// room, or -1 if further than any room: a level-of-detail signal),
// graph.rooms() ([{ id, label, links, loaded, boxes }], for maps; label is
// the spec's, or null; boxes its room_box zones' [x0, x1, y0, y1, z0, z1]),
// graph.links() ([[a, b]]), graph.on_change(fn(current)),
// graph.on_loaded(fn(id, loaded)) (each time a room becomes loaded or not),
// graph.locate([x, y, z]) (the id of a room whose room_box zones hold the
// point, or null: where someone is, for maps; asked, never per frame).
// A room spec may also give a label (its name on maps).
//
// room_box(name, x0, x1, y0, y1, z0, z1): a zone over a world box with
// events on: { zone, spot } (attach spot). The zone keeps its box, so
// graph.locate knows the room's extent.
export fn room_box(name, x0, x1, y0, y1, z0, z1) {
    let zone = Zone.cube([(x1 - x0) / 2.0, (y1 - y0) / 2.0, (z1 - z0) / 2.0]).enable_events() { name = name }
    zone.box = [x0, x1, y0, y1, z0, z1]
    let spot = T.position((x0 + x1) / 2.0, (y0 + y1) / 2.0, (z0 + z1) / 2.0) { zone }
    return { zone = zone spot = spot }
}

export fn room_graph(options) {
    let player = options.player
    let local_point = options["local_point"]
    let fallback_room = options["fallback_room"]
    let load_distance = 1
    if options["load_distance"] != null { load_distance = options.load_distance }
    // rooms[i]: { id, spec, links ([indices]), loaded, occupied (zones you're
    // in), entered (when you last entered it) }.
    let rooms = []
    let index = {}
    let edges = []
    let state = { current = -1 viewpoint = -1 clock = 0 listeners = [] load_listeners = [] distances = [] now = 0.0 tick = null }
    // draw_with entries: { node, rooms ([indices]), drawn }.
    let shared = []
    fn update_shared(entry) {
        let on = false
        for i in entry.rooms { if rooms[i].loaded == true { on = true } }
        if on != entry.drawn {
            entry.drawn = on
            entry.node.set_rendered(on)
        }
    }

    fn find(id) {
        let i = index[id]
        if i == null { print("[room_graph] unknown room " + id) }
        return i
    }
    // Hops from room `from` (your room by default) to every room (-1:
    // unreached) by breadth-first search, as far as there are rooms.
    fn measure_from(from) {
        let distances = []
        for room in rooms { distances.push(-1) }
        if from < 0 { return distances }
        distances[from] = 0
        let frontier = [from]
        for step in range(len(rooms)) {
            let ahead = []
            for i in frontier {
                for j in rooms[i].links {
                    if distances[j] < 0 {
                        distances[j] = step + 1
                        ahead.push(j)
                    }
                }
            }
            frontier = ahead
        }
        return distances
    }
    fn measure() { return measure_from(state.current) }
    fn set_loaded(i, on) {
        let room = rooms[i]
        if room.loaded == on { return }
        room.loaded = on
        if on && room.spec["on_load"] { room.spec.on_load() }
        let views = room.spec["views"]
        if views { for view in views { view.set_rendered(on) } }
        if !on && room.spec["on_unload"] { room.spec.on_unload() }
        for listener in state.load_listeners { listener(room.id, on) }
    }
    fn apply() {
        state.distances = measure()
        let seen = null
        if state.viewpoint >= 0 { seen = measure_from(state.viewpoint) }
        let wanted = []
        for i in range(len(rooms)) {
            let d = state.distances[i]
            let near = d >= 0 && d <= load_distance
            if seen && seen[i] >= 0 && seen[i] <= load_distance { near = true }
            wanted.push(near || rooms[i].held_until > state.now)
        }
        if state.current >= 0 {
            let extra = rooms[state.current].spec["with"]
            if extra {
                for id in extra {
                    let j = find(id)
                    if j != null { wanted[j] = true }
                }
            }
        }
        // Load before unloading, so nothing shared goes missing between.
        for i in range(len(rooms)) { if wanted[i] { set_loaded(i, true) } }
        for i in range(len(rooms)) { if !wanted[i] { set_loaded(i, false) } }
        for entry in shared { update_shared(entry) }
    }
    fn switch_to(i) {
        if i == state.current { return }
        let before = state.current
        state.current = i
        if before >= 0 && rooms[before].spec["on_exit"] { rooms[before].spec.on_exit() }
        apply()
        if rooms[i].spec["on_enter"] { rooms[i].spec.on_enter() }
        for listener in state.listeners { listener(rooms[i].id) }
    }
    fn entered(i) {
        state.clock = state.clock + 1
        rooms[i].occupied = rooms[i].occupied + 1
        rooms[i].entered = state.clock
        switch_to(i)
    }
    fn exited(i) {
        let room = rooms[i]
        if room.occupied > 0 { room.occupied = room.occupied - 1 }
        if i != state.current || room.occupied > 0 { return }
        // Still in another room's zones: the one entered last.
        let best = -1
        for j in range(len(rooms)) {
            if rooms[j].occupied > 0 && (best < 0 || rooms[j].entered > rooms[best].entered) { best = j }
        }
        if best >= 0 { switch_to(best) }
        else if fallback_room != null {
            let fallback = find(fallback_room)
            if fallback != null { switch_to(fallback) }
        }
    }
    // Holds keep a room loaded wherever you are, until a time on the
    // graph's own clock, which runs (on FrameTick) only while a hold does.
    fn expire(event) {
        state.now = state.now + event.dt_sec
        let changed = false
        let holding = false
        for room in rooms {
            if room.held_until > 0.0 {
                if room.held_until <= state.now {
                    room.held_until = 0.0
                    changed = true
                } else { holding = true }
            }
        }
        if !holding && state.tick {
            state.tick.remove()
            state.tick = null
        }
        if changed { apply() }
    }
    fn hold_until(i, until) {
        rooms[i].held_until = until
        if !state.tick { state.tick = on(world, "FrameTick", expire) }
        apply()
    }
    fn hold(id, seconds) {
        let i = find(id)
        if i == null { return }
        let until = state.now + seconds
        if until > rooms[i].held_until { hold_until(i, until) }
    }
    fn release(id, after) {
        let i = find(id)
        if i == null || rooms[i].held_until == 0.0 { return }
        hold_until(i, state.now + after)
    }
    fn view_from(id) {
        let i = -1
        if id != null {
            let found = find(id)
            if found != null { i = found }
        }
        if i == state.viewpoint { return }
        state.viewpoint = i
        apply()
    }
    fn watch(i, zone) {
        on(zone, "ZoneEntered", fn(event) { if event.movement_target == player { entered(i) } })
        on(zone, "ZoneExited", fn(event) { if event.movement_target == player { exited(i) } })
    }
    fn room(spec) {
        let i = len(rooms)
        // Neither loaded nor not until the first apply, which sets every
        // room's drawing and calls on_load or on_unload once for each.
        let boxes = []
        rooms.push({ id = spec.id spec = spec links = [] loaded = null occupied = 0 entered = 0 held_until = 0.0 boxes = boxes })
        index[spec.id] = i
        let zones = spec["zones"]
        if zones {
            for zone in zones {
                watch(i, zone)
                if zone["box"] { boxes.push(zone.box) }
            }
        }
    }
    fn draw_with(node, ids) {
        let indices = []
        for id in ids {
            let i = find(id)
            if i != null { indices.push(i) }
        }
        let entry = { node = node rooms = indices drawn = null }
        shared.push(entry)
        update_shared(entry)
    }
    fn link(a, b) {
        let i = find(a)
        let j = find(b)
        if i == null || j == null { return }
        rooms[i].links.push(j)
        rooms[j].links.push(i)
        edges.push([a, b])
    }
    fn start(id) {
        let i = find(id)
        if i == null { return }
        if state.current == i { apply() }
        else { switch_to(i) }
    }
    return {
        room = room link = link start = start hold = hold release = release view_from = view_from draw_with = draw_with
        current = fn() {
            if state.current < 0 { return null }
            return rooms[state.current].id
        }
        loaded = fn(id) {
            let i = find(id)
            return i != null && rooms[i].loaded == true
        }
        distance = fn(id) {
            let i = find(id)
            if i == null || i >= len(state.distances) { return -1 }
            return state.distances[i]
        }
        rooms = fn() {
            let out = []
            for room in rooms {
                let names = []
                for j in room.links { names.push(rooms[j].id) }
                out.push({ id = room.id label = room.spec["label"] links = names loaded = room.loaded boxes = room.boxes })
            }
            return out
        }
        links = fn() { return edges }
        locate = fn(point) {
            if local_point { point = local_point(point) }
            for room in rooms {
                for b in room.boxes {
                    if point[0] >= b[0] && point[0] <= b[1] && point[1] >= b[2] && point[1] <= b[3]
                        && point[2] >= b[4] && point[2] <= b[5] { return room.id }
                }
            }
            return null
        }
        on_change = fn(callback) { state.listeners.push(callback) }
        on_loaded = fn(callback) { state.load_listeners.push(callback) }
    }
}
