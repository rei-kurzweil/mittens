# Wrist slot: an item let go in the air returns to its freed cell, and the next item shares it (shrunk twice)

Date: 2026-12-05

Status: open (cause found by reading; not reproduced under a debugger)

## Symptom

Putting things on a wrist sometimes stacks them onto something already
there; the newcomer (or both) end up shrunk much smaller than a wrist item
should be, and are then very hard to grab back off.

## Cause

Two pieces disagree about where a wrist item lives once it is grabbed:

1. `place_in_slot` (`assets/components/characters/avatar_equipment.mms`)
   puts a wrist item in a `TOP.fit(WRIST_SIZE)` cell of the wrist's row and
   records it in `wrist_cells`. On the item's next `GrabStart` it frees the
   cell (`entry.item = null`) and restores the item's world scale.
2. The grab remembers the item's parent at grab start, the fit **cell**
   (`original_parent`, `grabbable_system.rs` `start`). On release without a
   drop (let go in the air, or the drop went nowhere),
   `GrabbableSystem::release` reparents the item back to that parent. It only
   skips parents that are drop-receiving zones themselves, which a cell is
   not (thigh, back and head items sit directly under their zone, so they
   don't hit this).

So: take an item off a wrist, let go of it in the air, and it silently goes
back into its old cell (a fit, so it's shrunk again), while the slot's table
says that cell is empty. The next item dropped on that wrist gets the same
cell (`wrist_cell` returns the first entry with `item == null`); the fit now
shrinks both items together as one bound, so each looks shrunk twice, and
the first one is no longer tracked: grabbing it off doesn't restore its
`own_world_scale`, and a later drop records the shrunk scale as its own size.

## Repro (expected)

1. Put an item on the left wrist (drop it there with the right hand).
2. Grab it off with the right hand; let go of it away from every slot.
3. It snaps back onto the wrist, small. Put a second item on the same wrist.
4. Both now share one cell, smaller than WRIST_SIZE each; grabbing either
   off gives a too-small item.

## Fix proposal

- Engine (`GrabbableSystem::release`): don't return an item to its original
  parent when that parent belongs to a drop receiver's slot: walk up from
  the original parent to the first ancestor with a drop-receiving `Zone`
  child (the slot's anchor); if found, release to the world instead, as for
  a zone parent. This covers wrists, and any later fitted holder, without
  MMS bookkeeping.
- MMS, belt and braces: `wrist_cell` treats a cell as free only when it is
  also empty (no transform children), so a stray item can never be doubled
  up even if the table and the scene disagree.

## Validation

- A grabbable test: an item under a cell under an anchor with a
  drop-receiving zone, grabbed and released with no drop, ends at the
  world root with its world pose and scale.
- In XR: steps 1-4 above leave the first item in the world at its own
  size and the second alone in its cell.
