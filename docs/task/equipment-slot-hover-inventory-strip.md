# Equipment slots: hover to lay out a slot's contents as a strip

Date: 2026-12-05

Status: proposed (slices below; nothing implemented)

Related bugs, to fix first:
[wrist items doubling up in a freed cell](../bugs/wrist-slot-item-returns-to-freed-cell-and-shrinks-twice.md),
[letting go stores into the same hand's wrist](../bugs/released-item-drops-into-the-releasing-hands-own-wrist.md).

## What the slots hold today

`assets/components/characters/avatar_equipment.mms`:

- **Thighs** (each), **back**, **head**: one item of each `equipment_kind`
  (`weapon`, `rocket`, `magazine`), so a thigh holds up to three kinded
  items side by side (kinded items take the slot's rest pose plus their
  `equipment_offset`). Items without a kind aren't limited, but they stay
  where they were let go and pile up on top of each other.
- **Wrists**: five cells each in a row across the wrist (centre, right,
  left, ...), 7.2 cm apart; each cell is a `TOP.fit(0.06)` that shrinks its
  one item to a 6 cm cube. A sixth item is refused.

## Goal

Bringing a hand to a wrist or thigh **lays out that slot's whole contents**
as a strip of connected square cells (pastel blue/green), drawn on top of
the scene. The cell the hand is nearest **glows**. Grabbing then takes that
cell's item; moving away (or grabbing) closes the strip.

## Existing pieces

- **Overlay drawing exists**: renderables with an `Overlay {}` ancestor draw
  in the overlay phase, on top of every other phase (`OverlayComponent`,
  `renderable_system` style walk; the panel overlay path). Membership changes
  rebuild the overlay stream: fine at hover edges, not every frame.
- **Hover events don't exist**: `PointerEnter`/`PointerLeave` are still a
  proposal ([pointer hover lifecycle](pointer-hover-lifecycle-and-gizmo-feedback.md)),
  and they're ray-based. A slot hover is a **proximity** hover (an XR hand
  within a few cm of its slot), which is what an XR grab already uses
  (`pointer_grab_distance`: 5 cm for controllers).
- `ZoneEntered` fires only for Collidable movers (capsules), not for a hand,
  so it isn't a hover source without making hands physical.

## Slices

1. **Fix the two bugs.** Engine release rule for slot holders, the
   cell-is-empty check, and per-pointer refusal on wrists. Without these
   the strip would show doubled and stray items.
2. **Thigh rows.** Give thighs (then back and head) cells like the wrists,
   so every slot's items have a known order and place: kinded items keep
   their rest pose, unkinded ones get the next cell instead of piling up.
   Decide each slot's capacity (proposal: thighs 5, back 3, head 1).
3. **Slot hover in MMS (no engine change).** For the local player only, at
   10-20 Hz: each hand pointer's distance to the six slot anchors; within a
   slot's radius (with hysteresis, e.g. enter 8 cm, leave 12 cm) it's that
   hand's hovered slot, and the nearest occupied cell is the active one.
   Emits `DataEvent`s `SlotHoverStart:<slot>`, `SlotHoverCell:<slot>:<i>`,
   `SlotHoverEnd:<slot>`. Cost: 12 distance checks a tick. Profile marks
   around the tick.
4. **The strip.** On `SlotHoverStart`, build (once per slot, then reuse) a
   row of square cell frames under an `Overlay` in the slot's frame, one per
   capacity cell: pastel unlit frames, the active one emissive and brighter
   (`EM`, or a halo splat). On hover, move the slot's items under the
   overlay row (each into its cell's `TOP.fit`, laid out), and back on
   `SlotHoverEnd`. Only the active cell's glow changes per
   `SlotHoverCell`, which is a colour/emissive input write, not a rebuild.
5. **Pick from the strip.** While a slot is hovered, a grab from that hand
   takes the active cell's item (not whatever its ray or proximity would
   otherwise pick); the strip closes. The item regains its own size
   (`own_world_scale`), as now.
6. **Engine proximity hover (later, only if slice 3 isn't enough).** A
   per-pointer "grab candidate" enter/leave edge from the grab system (the
   same query a trigger press runs), so any grabbable, not just slots, can
   react to a hand nearing it. This joins the pointer hover lifecycle task
   rather than being separate.

## Constraints

- Overlay membership changes only at hover start and end; per-frame work
  while hovering is one active-cell input write.
- In XR the overlay ignores depth: keep the strip small and close to the
  slot (a few cm above the wrist or thigh surface) so it doesn't fight
  stereo depth. Check it on the Focus 3 before adding more.
- Android draws generic custom materials only. Check whether its renderer
  has an overlay phase before relying on one there, and don't add a legacy
  fallback.
- Remote players' slots never show the strip.

## Open questions

- Should the strip show empty cells (capacity) or only filled ones? This
  proposal shows capacity, with empty cells dimmer, so you can see where a
  new item would go.
- Colour per slot (wrists blue, thighs green), or one colour?
- Desktop: a ray hover over a slot could open the same strip once ray hover
  exists (slice 6 or the hover lifecycle task).
