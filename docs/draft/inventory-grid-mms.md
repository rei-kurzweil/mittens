# Inventory grid: MMS sketch

Status: wrist storage is implemented in
`assets/components/ui/inventory_grid.mms`. It uses one fitted transform per
item and restores scale after native pickup. The expanded hover layout
and its API below are a sketch. See the
[equipment-slot hover inventory strip](../task/equipment-slot-hover-inventory-strip.md)
for that work.

## Source of truth: the hierarchy

No table of contents in a closure. A grid is a fixed set of **cells** (built
once), and what's in the inventory is whatever the cells hold:

```text
slot anchor (on the bone)
├─ Zone ... receive_drops(0)          ← drops land here (ZoneDropped)
└─ T  "<name>_grid"                   ← grid root: layout state only
   ├─ T "<name>_rest"                 ← cells live here while not hovered
   │  ├─ T "<name>_cell_0"            (placed at its rest offset)
   │  │  └─ TOP.fit(size).shrink_only().on_top()
   │  │     └─ item                   ← the item itself, its only parent
   │  ├─ T "<name>_cell_1"
   │  │  └─ TOP.fit(...)              (empty: free)
   │  └─ ...
   └─ Overlay "<name>_shown"          ← cells move here while hovered
      └─ (frames: one quad per cell, built once, hidden at rest)
```

- **A cell is free when its fit has no transform child.** Count, order,
  and "is this item in here" are all queries on the cells, never a list
  kept alongside them. That removes the class of bug where the table said
  a cell was empty while an item sat in it
  ([the doubled wrist cell](../bugs/wrist-slot-item-returns-to-freed-cell-and-shrinks-twice.md)).
- **Item order is cell order** (cell index in the name, or its position
  in `_rest`'s children).
- **Per-item state rides on the item**: `own_world_scale` (its size before
  it went in), as `avatar_equipment.mms` does today. It belongs to the item
  and goes where the item goes.
- **The grid's own script state** is only presentation: is it shown, which
  pointers hover it, which cell is active. Losing it costs a redraw, never
  an item.

## API

```js
import { inventory_grid } from "../ui/inventory_grid.mms"

let wrist = inventory_grid({
    name = "equipment_left_wrist"
    capacity = 5
    cell_size = 0.06                 // TOP.fit cube at rest
    rest_spacing = 0.072             // centre-to-centre at rest, in a row
    rest_order = [0.0, 1.0, -1.0, 2.0, -2.0]   // which offset each cell takes
    shown_cell_size = 0.08           // bigger while hovered
    shown_spacing = 0.09
    color = [0.62, 0.80, 0.98]       // pastel blue frames
    active_color = [0.80, 0.94, 1.0] // the glowing one
})
anchor.attach(wrist.root)
on(zone, "ZoneDropped", fn(drop) { wrist.place(drop.target) })
```

Returns:

| member | does |
|---|---|
| `root` | attach under the slot's anchor |
| `place(item)` | into the first free cell, true; false when full |
| `free_cell()` | the first cell whose fit is empty, or null |
| `items()` | the cells' items, in cell order (a query, built on call) |
| `count()` | `len(items())` |
| `holds(item)` | whether `item`'s parent is one of this grid's fits |
| `show()` / `hide()` | lay the cells out in the overlay / put them back |

`place` is today's `place_in_slot` (fitted branch) minus the bookkeeping:

```js
fn place(item) {
    let fit = free_cell()
    if !fit { return false }
    item.own_world_scale = item.world_trs().scale
    fit.attach(item)
    item.trs({ translation = [0.0, 0.0, 0.0] rotation_quat_xyzw = FACE_UP scale = [1.0, 1.0, 1.0] })
    watch(item)
    if state.shown { refresh_frames() }
    return true
}

fn free_cell() {
    for fit in fits {                         // the fits, built once
        if !fit.query("transform") { return fit }   // empty fit: free
    }
    return null
}
```

`watch(item)` registers, on that item only:

- `GrabStart` (the item leaving): give back `own_world_scale`, emit
  `EquipmentRemoved:<slot>`, remove its listeners. Nothing to free: the
  cell is free because the item is no longer in it.
- `HoverStart` / `HoverEnd`: below.

## Hover

The items are the hover surface at rest (they're grabbable, so raycastable),
and the frames are while shown, so the grid never puts an extra pick surface
in front of the items (a click-only pad would steal desktop grabs).

```js
// state: { shown, hovering = {} (pointer -> cell index), active }
fn hover_start(pointer, index) {
    state.hovering[pointer] = index
    state.active = index
    if !state.shown { show() }
    light(index)                       // one colour/emissive write
}
fn hover_end(pointer) {
    state.hovering[pointer] = null
    // Nothing hovered by any pointer: hide after a short grace (a few
    // frames), so sliding from one cell to the next, or from an item to
    // its frame, doesn't flicker the overlay in and out.
    schedule_hide_if_unhovered()
}
```

- **Show**: move each cell from `_rest` into `_shown` (overlay) at its
  shown offset, unhide the frames. Overlay membership changes here and in
  hide only; while shown, moving between cells is one input write.
- **Hide**: move the cells back to their rest offsets; hide the frames.
- **Frames** are raycastable (`click_only`) quads behind each cell, so
  hovering an empty cell, or the gap round a small item, still counts.
  Hidden at rest (not raycastable then).
- **Pick**: grabbing an item (any grab, as now) takes it out; its
  `GrabStart` clears it, and the grid hides when no pointer hovers it.
  With the hover the active cell is just what the ray is on, so no
  separate "take active" path is needed for ray hover. Near (proximity)
  hover is later.

## avatar_equipment.mms after

- `install_wrist_slots` builds `inventory_grid` per wrist instead of
  `wrist_cell` and the `wrist_cells` / `wrist_rows` tables (deleted).
- `mount_equipment` and `detach_avatar_equipment` go through
  `grid.place` / `grid.items()`.
- Thighs (slice 2) get a grid for items without a kind; kinded items keep
  their aligned rest pose beside it.

## Still needed outside the grid

- **The release rule** (engine, from the doubled-cell bug): letting go of an
  item taken out of a cell must not put it back into the cell. With the
  hierarchy as truth that can no longer double items up, but the item would
  sit in the cell with its `GrabStart` watch already removed (so the next
  grab wouldn't give its size back). Releasing to the world instead keeps
  "in a cell" meaning "placed by the grid".
- **Own-wrist refusal** (engine `refuse_drops_from`), so a release doesn't
  land in the releasing hand's own grid.

## Open

- Shown layout: a row as at rest, or a 2-row block when capacity > 5?
- Show capacity (empty frames) or only filled cells? (Sketch: capacity,
  empty frames dimmer.)
- Remote players: build grids without hover listeners, so their slots
  never show.
