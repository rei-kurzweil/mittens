# Radio Tower (`examples/radio-tower.mms`)

## Built

The XR multiplayer scene reuses the fountain, Gaussian clouds and Mitten
rig, with the two-peer session and health paths from the Subway Station.
The east platform has a through passage with a separate approach bridge, and
the ring trusses meet the rooftop decks. The interior builds on approach and
then uses render LOD. The passage collision and shell stay present.

Ammo availability and respawn generations are shared with the host. The
cabinet slot and timer stay alive while the 8 metre LOD hides stocked
pickups. A picked-up or dropped item leaves that cabinet LOD. Loose ammo
pose replication and arbitration of two simultaneous reloads from the same
slot are separate work. Check consumption in either direction, late joins,
lost snapshots, and restocking while a cabinet is outside the local view.

## Skyline and clouds in progress

- [ ] Switch Radio Tower to night and keep Splats of Dreams at golden dawn.
- [ ] Batch the two background towers and the horizontal truss, with concrete
  blocks measuring 6 × 1 × 10 metres.
- [ ] Put cloud banks around the tower tops. Flash the red beacon splats on
  immediately, then fade the halos and their point lights together.
- [ ] Use the renderer’s scene lights in the cloud shader. Confirm that the
  red light is visible in the surrounding clouds on both sides of the pulse.
- [ ] Check the framing, cloud overdraw, and both multiplayer spawns in XR.

## Follow-up split

Give terrain batching and truss layout in `dreams_of_fountains_world.mms`
their own module, leaving pond geometry, wave inputs
and the reflection probe in the pond builder. Keep shared material batches,
and compare the dawn, night, and Radio Tower draw counts and reflection
capture. Check walkable truss-to-deck seams and the east passage.
