# Subway playtest follow-ups

## Wrist inventory

Use the fitted cell's actual child as occupancy. Restore the item's world scale
when the native grab has moved it out of the cell. Keep hover presentation and
expanded slot layout as follow-up work in [the inventory strip](equipment-slot-hover-inventory-strip.md).
Extract the grab start and release policy from `grabbable_system.rs` into a
lifecycle module when approved. Keep the active hold loop and transform writes
batched, and test wrist pickup, free release and repeated storage.

## Armory

Check all three shared weapons, including plasma charge depletion. Keep the
five-minute timer and defer a return until the holder releases the weapon.
Verify on host and client, including a weapon stored on a wrist when the
return is due.

## Crossing and control room

Drive the pickup over the rail crossing in both directions and along the
raider route. Check clearance with the train and crossing gates. Test takeover
with any living Mitten inside the security room, including on a connected client.
Keep the host authoritative and exclude the allied raiders from the turrets'
target list when runners enter the room.

Keep the security and transport wiring behind small scene assets when splitting
`examples/subway-station.mms` and the raiders' orchestration. Preserve the
existing four-per-second raider target pass and the control snapshot cadence.

## Turret desks

The covered red button and yellow paw button edit the selected camera's
player and raider hostility flags. The host snapshots both masks. A raider
at each of the three armed-camera desks waits one second per action in this
order: enable player hostility, disable raider hostility, scan, arm. Test
handoff if the operator goes down and check that the fourth, camera-only
feed stays passive. Keep console interaction and progress in the Mitten
behavior module. Split the console peripherals out of the main control room
if more hardware is added, keeping input callbacks event-driven.

Verify the shield rim's alpha in the main view and monitor capture. Check
that turret line-of-sight ignores its own equipment and still respects station
cover and closed doors.

Keep headset camera ownership and release together if the remote headset is
split. Keep the button path event-driven and verify B and Y, feed switching,
room unload, and avatar swaps. Move train strike effects and replication out
of the Subway Station example when approved. Preserve host-only vehicle
impacts and test fast front contact, side entry, and landing on the roof.

When splitting `transform_system.rs`, keep operator refresh and propagation
together. Reuse the retained fit result and refresh just the operator subtree
when bounds change. Verify a stored item shrinks under a static anchor and
unshrinks upon reparenting, with and without scale on the grab frame.
