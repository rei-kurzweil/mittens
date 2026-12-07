# Letting go of an item puts it straight into that hand's own wrist slot

Date: 2026-12-05

Status: fixed 2026-12-06, unbuilt (see below)

## Symptom

Letting go of something you're holding often stores it on the same hand's
wrist instead of dropping it, so putting an object down can't be told apart
from putting it away.

## Cause

On release, `drop_zones::drop_event` offers the item to the **nearest**
enabled drop receiver it overlaps (or whose shape holds its origin). A wrist
slot is a 6 cm sphere 3 cm back from the hand that's holding the item, so it
is almost always the nearest receiver for anything that hand lets go of.
Nothing about a receiver says which hands may drop into it.

## Wanted behaviour

A wrist takes an item only from the **other** hand: an item let go by the
left hand can go into the right wrist (not the left), and vice versa. The
thighs, back and head are unchanged. Putting something away is then always
a deliberate cross-body move.

## Fix proposal

- Engine: a drop receiver can name pointers it refuses
  (`Zone...receive_drops(index).refuse_drops_from(pointer)`, more than one
  allowed). `drop_event` already knows the releasing pointer; refused
  receivers are filtered out before the nearest one is picked, so a thigh
  the item also overlaps can still take it.
- MMS: `install_wrist_slots` takes each side's own pointer (the rooftop
  player's `local_left_pointer` / `local_right_pointer`; on desktop,
  HandProxy makes the desktop pointer the right hand) and refuses it on that
  side's wrist. Remote players' wrists don't receive local drops anyway.

## Validation

- A drop-zone test: two receivers, the nearer refusing the releasing
  pointer: the farther one gets `ZoneDropped`; with only the refusing one,
  no drop.
- In XR: let go with the left hand near the left wrist: the item drops into
  the world. Bring it across to the right wrist: it's stored.

## Fixed (2026-12-06)

Without a new MMS call: `drop_zones::drop_event` refuses receivers under
the releasing pointer's own hand, the bone over its `avatar_grab_attachment`
(AVC's grip frame; HandPoseDriverSimulationSystem lends it to a desktop
pointer). The same rule covers flat play, where every release used to stow
the item on the right wrist. Test: `a_hand_never_drops_into_its_own_wrist`
(`src/scripting/shared_grab_tests.rs`). See
[desktop-inventory-and-regrab.md](../task/desktop-inventory-and-regrab.md).
