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

## Train line in progress

`assets/components/radio_tower_line.mms`: the Subway Station's track (gravel
bed, rails, sleepers, materials) and two-car train on a 200 m straight
trestle at z = 30, west to east, the bed's bottom at y = 2.5. The bed rests on
25 m truss girders. Every 50 m a vertical truss stands 5 m from the track,
alternating sides, with a truss arm to the girders and a red beacon near its
top. The beacons flash in turn. The host runs the train (`subway_loop_train`
with a `line`, no station: end to end, 8 s at each end).

- [x] Subway cars switch to three boxes from 30 m and stop drawing at 100 m.
  Their light goes with the detail; collision stays. This applies in the
  Subway Station too.
- [ ] In XR: check the train's LOD switch distances, the trestle's framing
  against the ring and clouds, and the beacon count (2 skyline + 4 line
  point lights) against the lit clouds.
- [ ] Decide whether the girders and bed get their own LOD. They are one
  batch each (about 180 truss bays) and the far end is about 100 m from
  the spawn. The rails already simplify at 40 m and 120 m.
- [ ] Extend the line, and maybe add a platform so it can be boarded.

## Follow-up split

Give terrain batching and truss layout in `dreams_of_fountains_world.mms`
their own module, leaving pond geometry, wave inputs
and the reflection probe in the pond builder. Keep shared material batches,
and compare the dawn, night, and Radio Tower draw counts and reflection
capture. Check walkable truss-to-deck seams and the east passage.
