# Radio Tower (`examples/radio-tower.mms`)

## Built

The XR multiplayer scene reuses the reflecting pond, Gaussian clouds and Mitten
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

## Skyline and clouds

- [x] Switch Radio Tower to night and keep Splats of Dreams at golden dawn.
- [x] Batch the two background towers and the horizontal truss, with concrete
  blocks measuring 6 × 1 × 10 metres.
- [x] Put cloud banks around the tower tops. Flash the red beacon splats on
  immediately, then fade the halos and their point lights together.
- [x] Use the renderer’s scene lights in the cloud shader. The animation test
  checks staggered flashes and matching halo and light fades.
- [ ] Check the framing, cloud overdraw, and both multiplayer spawns in XR.

The [morning variant](../../examples/radio-morning.mms) shares the station
and multiplayer setup. Its cloud banks spread twice as far along X and Z,
with softer opacity and brighter base colors. Nearby beacon point lights
still feed the live splat shader. Both variants hide the sky and exterior
while the local player is inside the station.

[Radio Morning Simple](../../examples/radio-morning-simple.mms)
(`radio_tower_scene({ morning = true simple = true })`) is the morning
variant with less by the spawn, for performance comparisons: only the
centre platform, the east block's passage and the truss between them (no
tall blocks or other ring blocks), the skyline's radio towers 55 m further
west along the road (still south of it), one weapon cabinet on the spawn
platform and one on the side street's plot by the low-rises (no ammo
cabinets; the silver rounds and the security room's rack stay), and three
shield power-ups. No editor patch.

- [ ] Check in XR: the low-rise cabinet's footing and facing, the skyline's
  framing from the spawn (it is near the 120 m far plane), raiders' routes.

## Train lines and station

`assets/components/radio_tower_line.mms`: the Subway Station's track (gravel
bed, rails, sleepers, materials) and two-car train on a 200 m straight
trestle at z = 30, west to east, the bed's bottom at y = 2.5. The bed rests on
25 m truss girders. Every 50 m a vertical truss stands 5 m from the track,
alternating sides, with a truss arm to the girders and a red beacon near its
top. The beacons flash in turn. The host runs the train, which stops at the
station for 12 s and waits 8 s at each end. The lower line's middle two
supports are skipped, and the upper track continues onto its own trestle.

The [station task](radio-tower-station.md) tracks the fitted pool-tile
shell, shared subway rooms, and loading checks. The map and control panel
also come from the shared interior.

- [x] Subway cars switch to three boxes from 30 m and stop drawing at 100 m.
  Their light goes with the detail; collision stays. This applies in the
  Subway Station too.
- [ ] In XR: check the train's LOD switch distances, the trestle's framing
  against the ring and clouds, and the beacon count (2 skyline + 4 line
  point lights) against the lit clouds.
- [ ] Decide whether the girders and bed get their own LOD. They are one
  batch each (about 180 truss bays) and the far end is about 100 m from
  the spawn. The rails already simplify at 40 m and 120 m.
- [ ] Build access from the ring to the lower line and add the far-stop ammo.

## Follow-up split

Keep rocket cabinet placement, stock lookup and the raiders' launcher
assignment separate from scene setup and train or pickup dispatch. Keep
the gunner's reload phases with its weapon and hand targets. Batch the cart
body, keep both wheels independently transformable, and only probe ground
while the cart moves. Validate cabinet LOD and restocks, solo and group
raider roles, the full reload cycle, and wheel motion before measuring XR2
scene costs.

When splitting the Radio Tower scene tests, keep cabinet placement and LOD
assertions with the small scene fixture. Keep stock and launcher timing
tests in the focused rocket fixture so they do not reload the full scene.

Keep player health, death transitions and the raider shot callback together
when splitting the shared Radio Tower scene. Keep scored hits on the
authoritative peer and reuse the queued damage path for ragdoll pushes.
Validate a lethal raider shot, respawn and peer-replayed weapon impacts.

Keep Radio Morning's road deck, spawn positions, and pickup waypoints in
one asset. Keep geometry batched by LOD, with collision present at all
distances. When extracting the shared scene's multiplayer wiring, keep
vehicle replication and its visibility tick together. Validate the road
grade and turning clearance with the full-size pickup and three raiders.

Give terrain batching and truss layout in `dreams_of_fountains_world.mms`
their own module, leaving pond geometry, wave inputs
and the reflection probe in the pond builder. Keep shared material batches,
and compare the dawn, night, and Radio Tower draw counts and reflection
capture. Check walkable truss-to-deck seams and the east passage.
