import { mitten_route } from "./characters/mitten_equipment.mms"

// Walking routes over Radio Tower's platforms for NPC Mittens: a waypoint
// graph with a node at each end of every walkable truss (a little in from
// the deck's edge, in line with the truss), an edge along each truss and
// between the nodes on one deck that see each other, searched shortest
// first.
//
// Decks: the centre (with extra_decks, [[min_x, max_x, min_z, max_z]] at
// its height, such as Radio Morning's pickup deck), every ring block's top
// and every tower's. A truss from layout.walkways counts when it climbs at
// most 20 degrees and no block stands in its way. Blocks rising through a
// deck (the towers on the west block) are walked round with CLEARANCE.
// Routes follow their points' heights (route.follow_height), so a raider
// glides up a truss instead of stepping off its side.
//
// plan(here, goal): a route when both are on decks, else null.
// lead(here, goal): the route to goal when here is on another deck than
// goal's, else null (already on it, or here is off the decks).

// tan(20 degrees)
let MAX_SLOPE = 0.364
// Nodes stand this far in from a truss's end.
let INSET = 0.6
// Room kept round a block, and the height a block must leave clear above
// the walking surface.
let CLEARANCE = 0.4
let HEADROOM = 1.6
// Sample spacing along a straight walk (m).
let STEP = 0.3
// How far above or below a deck's top a point still counts as on it.
let ON_DECK = 0.5

fn flat(a, b) {
    let dx = a[0] - b[0]
    let dz = a[2] - b[2]
    return Math.sqrt(dx * dx + dz * dz)
}

export fn radio_tower_paths(layout, extra_decks) {
    // Solid blocks: { id, rect = [min_x, max_x, min_z, max_z], bottom, top }.
    let blocks = []
    let decks = []
    fn add_block(x, z, size_x, size_z, top, depth) {
        let block = { id = len(blocks) rect = [x - size_x / 2.0, x + size_x / 2.0, z - size_z / 2.0, z + size_z / 2.0]
            bottom = top - depth top = top }
        blocks.push(block)
        return block
    }
    let center = layout.center_size
    let middle = add_block(0.0, 0.0, center[0], center[1], 0.0, center[2])
    let middle_rects = [middle.rect]
    for rect in extra_decks { middle_rects.push(rect) }
    decks.push({ rects = middle_rects top = 0.0 own = [middle] })
    for platform in layout.ring {
        let block = add_block(platform.x, platform.z, platform.size, platform.size, platform.top, platform.depth)
        decks.push({ rects = [block.rect] top = platform.top own = [block] })
    }
    for tower in layout.towers {
        let block = add_block(tower.x, tower.z, tower.size, tower.size, tower.top, tower.depth)
        decks.push({ rects = [block.rect] top = tower.top own = [block] })
    }

    fn inside(deck, p, margin) {
        for r in deck.rects {
            if p[0] >= r[0] - margin && p[0] <= r[1] + margin && p[2] >= r[2] - margin && p[2] <= r[3] + margin { return true }
        }
        return false
    }
    // The deck under p (an index), or -1.
    fn deck_at(p) {
        let found = -1
        let best = ON_DECK
        for i in range(len(decks)) {
            let dy = Math.abs(p[1] - decks[i].top)
            if dy <= best && inside(decks[i], p, 0.05) {
                found = i
                best = dy
            }
        }
        return found
    }
    fn skipped(block, ignore) {
        for id in ignore { if id == block.id { return true } }
        return false
    }
    fn blocked(p, y, ignore) {
        for block in blocks {
            if block.top > y + 0.05 && block.bottom < y + HEADROOM
                && p[0] > block.rect[0] - CLEARANCE && p[0] < block.rect[1] + CLEARANCE
                && p[2] > block.rect[2] - CLEARANCE && p[2] < block.rect[3] + CLEARANCE {
                if !skipped(block, ignore) { return true }
            }
        }
        return false
    }
    // A straight line from a to b, sampled every STEP. On a deck (deck >= 0)
    // it stays over the deck at its height; along a truss it climbs.
    fn clear(a, b, deck, ignore) {
        let count = Math.max(1, Math.floor(flat(a, b) / STEP)) + 1
        for k in range(count + 1) {
            let t = k / count
            let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
            let y = p[1]
            if deck >= 0 {
                y = decks[deck].top
                if !inside(decks[deck], p, 0.0) { return false }
            }
            if blocked(p, y, ignore) { return false }
        }
        return true
    }

    // Nodes ({ point, deck }) and each one's edges ([{ to, cost }]).
    let nodes = []
    let edges = []
    fn add_node(point, deck) {
        nodes.push({ point = point deck = deck })
        edges.push([])
        return len(nodes) - 1
    }
    fn link(i, j, cost) {
        edges[i].push({ to = j cost = cost })
        edges[j].push({ to = i cost = cost })
    }
    for walk in layout.walkways {
        let a = walk.a
        let b = walk.b
        let deck_a = deck_at(a)
        let deck_b = deck_at(b)
        if deck_a < 0 || deck_b < 0 || deck_a == deck_b { continue }
        let across = flat(a, b)
        if across < 0.01 || Math.abs(b[1] - a[1]) / across > MAX_SLOPE { continue }
        let ignore = []
        for block in decks[deck_a].own { ignore.push(block.id) }
        for block in decks[deck_b].own { ignore.push(block.id) }
        if !clear(a, b, -1, ignore) { continue }
        let ux = (b[0] - a[0]) / across
        let uz = (b[2] - a[2]) / across
        let from = [a[0] - ux * INSET, decks[deck_a].top, a[2] - uz * INSET]
        if !inside(decks[deck_a], from, 0.0) { from = a }
        let to = [b[0] + ux * INSET, decks[deck_b].top, b[2] + uz * INSET]
        if !inside(decks[deck_b], to, 0.0) { to = b }
        let i = add_node(from, deck_a)
        let j = add_node(to, deck_b)
        let dx = to[0] - from[0]
        let dy = to[1] - from[1]
        let dz = to[2] - from[2]
        link(i, j, Math.sqrt(dx * dx + dy * dy + dz * dz))
    }
    for i in range(len(nodes)) {
        for j in range(i + 1, len(nodes)) {
            let deck = nodes[i].deck
            if nodes[j].deck == deck && clear(nodes[i].point, nodes[j].point, deck, []) {
                link(i, j, flat(nodes[i].point, nodes[j].point))
            }
        }
    }

    // Dijkstra from here (joined to the nodes on its deck that it sees) to
    // goal (likewise). The waypoints, ending at goal, or null.
    fn search(here, here_deck, goal, goal_deck) {
        let count = len(nodes)
        let cost = []
        let previous = []
        let done = []
        for i in range(count) {
            cost.push(-1.0)
            previous.push(-1)
            done.push(false)
            if nodes[i].deck == here_deck && clear(here, nodes[i].point, here_deck, []) {
                cost[i] = flat(here, nodes[i].point)
            }
        }
        let best = -1.0
        let last = -1
        for k in range(count) {
            let u = -1
            for i in range(count) {
                if !done[i] && cost[i] >= 0.0 {
                    if u < 0 { u = i } else if cost[i] < cost[u] { u = i }
                }
            }
            if u < 0 { break }
            done[u] = true
            if nodes[u].deck == goal_deck && clear(nodes[u].point, goal, goal_deck, []) {
                let total = cost[u] + flat(nodes[u].point, goal)
                if best < 0.0 || total < best {
                    best = total
                    last = u
                }
            }
            for edge in edges[u] {
                let next = cost[u] + edge.cost
                if !done[edge.to] {
                    if cost[edge.to] < 0.0 || next < cost[edge.to] {
                        cost[edge.to] = next
                        previous[edge.to] = u
                    }
                }
            }
        }
        if last < 0 { return null }
        let backward = []
        let i = last
        for k in range(count) {
            if i < 0 { break }
            backward.push(nodes[i].point)
            i = previous[i]
        }
        let points = []
        for k in range(len(backward)) { points.push(backward[len(backward) - 1 - k]) }
        points.push(goal)
        return points
    }
    fn plan(here, goal) {
        let here_deck = deck_at(here)
        let goal_deck = deck_at(goal)
        if here_deck < 0 || goal_deck < 0 { return null }
        let points = null
        if here_deck == goal_deck && clear(here, goal, here_deck, []) { points = [goal] }
        else { points = search(here, here_deck, goal, goal_deck) }
        if !points { return null }
        let route = mitten_route(here, points)
        route.follow_height = true
        return route
    }
    fn lead(here, goal) {
        let here_deck = deck_at(here)
        let goal_deck = deck_at(goal)
        if here_deck < 0 || goal_deck < 0 || here_deck == goal_deck { return null }
        return plan(here, goal)
    }
    return { plan = plan lead = lead nodes = fn() { return len(nodes) } }
}
