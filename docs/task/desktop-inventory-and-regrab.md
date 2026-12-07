# Flat play: taking items out of the body slots, and picking a weapon up again

Date: 2026-12-06

Status: first fix in place (unbuilt, untested).

Related: [hand-pose-driver-simulation.md](./hand-pose-driver-simulation.md)
(desktop holding), [equipment-slot-hover-inventory-strip.md](./equipment-slot-hover-inventory-strip.md)
(the slots), [released-item-drops-into-the-releasing-hands-own-wrist.md](../bugs/released-item-drops-into-the-releasing-hands-own-wrist.md).

## Report (Subway Station, flat)

"We can't grab things out of inventory, and if we put down a weapon it's
hard to grab it / pick it up again, I'm not sure it's even possible."

## Causes (static reading; none reproduced here)

1. **Letting go stows the item on the right wrist (confirmed by reading).**
   On flat, the right hand holds a grab out along the mouse ray, and the
   right wrist slot (a 6 cm sphere 3 cm behind the hand,
   `avatar_equipment.mms` `install_wrist_slots`) is the nearest drop
   receiver the held item overlaps. `drop_zones::drop_event` picks the
   nearest receiver, so "putting down" a pistol turned it into a 6 cm cube on
   the right wrist. This is the open XR bug linked above, which happens on
   every flat release.
2. **The mouse ray skips the first 0.75 m (confirmed by reading).** The
   desktop pointer is `Raycast.event_driven().min_distance(0.75)`
   (`rooftop_player.mms`). Items don't fall when let go (no gravity on the
   armory weapons), so a dropped weapon hangs where the hand held it, about
   0.45 to 0.65 m from the shoulder, inside the skipped range. It can't be
   clicked until you step back. The same distance hides the resting wrists
   (about 0.6 to 0.75 m from the eye).
3. **The wearer's own body takes the ray (suspected).** The local desktop
   body stayed Raycastable (only tracked XR bodies were disabled). The
   thigh, back and wrist items sit on the body's surface, so the body mesh
   in front of them can take the hit, especially from the third-person
   camera behind the player.
4. Not a cause: `shared_grabbable` ownership. A local grab always claims
   ownership (`grabbed` sets `owner = rank`), and the release path doesn't
   block a re-grab.

## Changed

- **Engine:** `drop_zones::drop_event` refuses receivers under the
  releasing pointer's own hand: the bone that is the parent of the
  pointer's `avatar_grab_attachment` (AVC's grip frame; desktop pointers
  get it from HandPoseDriverSimulationSystem). Letting go therefore puts an
  item down. The other hand's wrist, the thighs, the back and the head
  still take it. This also fixes the XR bug without the proposed per-zone
  `refuse_drops_from(pointer)` call: the grip frame already says which hand
  is letting go. Test: `a_hand_never_drops_into_its_own_wrist`
  (`src/scripting/shared_grab_tests.rs`).
- **`rooftop_player.mms`:** the local desktop body is
  `Raycastable.disabled()`, like a tracked XR body. The desktop ray starts
  at 0.3 m (was 0.75 m), which still skips the head slot's item.
- **`avatar_equipment.mms`:** each slot anchor (thighs, back, head, wrists)
  carries `Raycastable.enabled()`, so worn items stay clickable on a body
  that isn't (the nearest marker governs).

"Grab from inventory" on flat is now: aim at the item on your thigh or
wrist (first person: look down; third person: anywhere you can see it) and
grab with the right button. A `Grabbable.to_hand` item goes into the hand,
as with a controller.

## Alternatives not taken

- A key to draw a slot's item into the hand (number keys per slot, or one
  "draw" key cycling): needs a scripted grab (an MMS `Pointer.grab(target)`
  emitting `GrabStart` with the pointer's ray), which doesn't exist yet. It
  fits the inventory strip (slice 5) better than ray-picking a 6 cm wrist
  cube.
- Excluding the pointer's own held item from its ray, so the minimum
  distance could be lower still. Today the held item sits off the camera's
  ray (it hangs from the shoulder, not the eye), so 0.3 m should be enough.
- Gravity for let-go items, so a dropped weapon lands on the floor. That's
  a gameplay change for XR too, so it's left for later.

## Risks to check

- With the local body unraycastable on flat, anything that clicked your
  own body (none found) no longer can. NPC hits on the local player don't
  use the body mesh (`on_player_hit` is decided by the shooter, and XR
  bodies were already disabled).
- Pointing at an item on your own wrist makes the simulated right hand
  reach toward it. Only the left wrist can hold items on flat (the right
  hand can't stow into its own wrist), so this shouldn't loop.

## Validation (flat, Subway Station)

1. Grab a pistol (right button), let go: it stays in the air where the hand
   held it, at its own size, and isn't on the right wrist.
2. Right-click it again where it hangs: it comes back into the hand.
3. Hold a pistol, aim at your left thigh (first person: look down) so it
   overlaps the thigh, let go: it's on the thigh. Aim at it and right-click:
   back in the hand. Same from third person (V).
4. In XR: let go near the same hand's wrist: it drops. Bring it across to
   the other wrist: it's stored.
