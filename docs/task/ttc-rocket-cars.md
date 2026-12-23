# TTC Line 1: Toronto Rocket cars

Tracker for Line 1's train: riding it, its car types and its interior.
Earlier Union and train items: [ttc-union-polish-and-train-depth.md](ttc-union-polish-and-train-depth.md).

## Riding the cars

### 1. Boarding from the platform (not started)

Stepping off the platform into a doorway often doesn't board you: you sink
into the car to the trackbed, standing through its floor, until a jump
boards you.

Likely cause (from reading, not seen in a run): boarding tests one point,
the world position of the rider's movement root (`#local_root` in
`rooftop_player.mms`; `attachment_system.rs` `auto_mount`, and
`deck_zone_holds` in `attachment_carry.rs` for staying aboard). In XR that
root is the play space's origin, while the capsule follows the head in room
scale, so boarding depends on where the play area's centre is, not where
you stand. The same mismatch was fixed for walls (see the capsule comment in
`rooftop_player.mms`). The carry doc's design says boarding starts "when the
rider's feet enter the carry zone"
([collision-contexts-and-vehicle-carry.md](collision-contexts-and-vehicle-carry.md)).

Also tight: the car's board box (`subway_car.mms`, `board`) reaches 4 cm
past the car's side; the platform edge is 10 cm from it (lane edge 1.6 m
from the track's middle, car half width 1.5 m).

Fix:
- Test the capsule's foot point (its bottom centre) for boarding and
  staying aboard, not the movement root.
- Widen the board box to the platform edge at the doorways.
- If it still happens on desktop (root and capsule coincide there), there
  is a second cause: trace the boarding test on a slow step off the edge.

Validate: on the Focus 3, standing away from the play area's centre, step
off the platform slowly into a doorway and land on the car floor; the same
on desktop; `vehicle_carry_tests.rs` gains a rider whose capsule is offset
from its root.

### 2. Feet on the car floor (not started)

Avatars' feet don't plant on the train floor, though they do on every other
surface in the scene.

Cause (confirmed in the code): the car's floor and walls exist only in its
CollisionContext. Leg IK finds footholds with `SupportQuery::new` →
`CollidableBvh::query_support` (`collidable_bvh.rs`) on the movement-contact
index (`StaticContactSystem::support_index`), which keeps context surfaces
out of its tree, so a deck is never found. Already listed as remaining in
the carry doc ("lower-body floor support on context decks").

Fix: while an avatar is carried (it has an outbound context,
`set_outbound_context`), its support query also searches that context's
`ContextSet`, transformed into world space by the context's frame.

Validate: standing, walking, crouching and kneeling on a moving car, feet on
the floor; still right on ordinary floors; a lower-body test with a deck in
a CollisionContext.

### 3. Walking between cars (after 1 and 2)

Open gangways mean leaving one car's carry for the next car's while both
move. Each car's stay and board boxes reach into the gap and overlap; test
the handoff on straight track and on a bend.

## Car types and shape

### 4. Ceiling bevels (not started)

The inside ceiling's two top edges bevelled: 40 cm across X, 20 cm up
(a 1:2 slope), from the walls' tops (3.20) to the ceiling (3.40). The
flat ceiling spans x ±1.02. Clear of the doors (3.05), the light banks
(±0.75) and the centre rail. The bevels stop at the end walls.

### 5. Cab car and middle car (not started)

The Rockets are electric multiple units: every car is motored, and the
"engine" is a cab car. Two types:
- cab car: a cab at one end, a gangway at the other;
- middle car: gangways at both ends.

The three-car train is cab, middle, cab (the last turned round). Greybox
in MMS now; full-detail models per type replace the shells later, while the
lights and interior fittings stay MMS for a while.

### 6. Raked cab nose (not started)

Built from `R.polygon` faces, each a 2D outline with at most one rotation,
as long as the nose only leans back (no taper in plan):
- end cap: the car's cross-section (walls, bevels, roof);
- sides: the side outline with a slanted front edge, turned 90 degrees;
- windshield: a rectangle rotated about X by the rake;
- the nose's bevel strips: trapezoids in each bevel's plane, one rotation
  about Z;
- roof: a rectangle ending where the rake meets it.

The front at height y: `z_front(y) = z_base - (y - y_base) * tan(rake)`.
Check the real rake in photos.

Gotcha: the polygon cache (`RenderAssets::polygon_mesh`) returns the first
mesh registered under a key without comparing points. Put the dimensions
(rake, bevel) in the key. Collision stays box zones.

### 7. Gangways (not started)

- Inner car ends get a gangway opening instead of the end wall and window;
  the train's outer ends keep their cab walls.
- Bellows: two half-bellows, each on its own car, overlapping in the gap
  (like a double diaphragm). Costs nothing per frame. A bellows that bends
  with the curve would need per-frame transforms; not planned.
- Floor: a plate from each car end, overlapping. No turntable floor (a bus
  needs one because its joint carries load; a subway car sits on its own
  two bogies).
- Check the Rocket's gangway width in photos.

## Lighting

### 8. Ceiling light banks (done, unbuilt)

`ttc/rocket_car_lights.mms`: two fluorescent banks either side of the
ceiling's middle (housing, lit diffuser, glow line, a tube light each, two
lights per car with the car's detail LOD). `subway_car`'s `rocket_lights`
option; Line 1 passes it, the Subway Station loop keeps its strips and
point light. Check the anime ramp inside a car; raise `intensity` (1.4) if
it reads as shade.

### 9. Near and far brightness (partly done)

The far LOD's window band is dark like the glass (done, unbuilt). The
close-up body is already lighter than the far box's (texture mean 0.86
against the far box's 0.62 to 0.70). If the near car still reads darker,
check the light count: the light buffer takes the first 64 lights in
registration order (`LightsSSBO::from_lights`), not the nearest, so the
cars' lights could push station lights out.
