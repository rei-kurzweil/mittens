# TTC Line 1: Toronto Rocket cars

Tracker for Line 1's train: riding it, its car types and its interior.
Earlier Union and train items: [ttc-union-polish-and-train-depth.md](ttc-union-polish-and-train-depth.md).

## Riding the cars

### 1. Boarding from the platform (first slice done, unbuilt)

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

Seen in a later playtest: walking off the platform traps you inside or
under the car floor (walls hold you; out only by the gangway or crawling
under), while jumping in from above always works. Two causes, stacked:
- The car floor sat 13 cm under the platforms (`RAIL_Y` -1.08 with
  `FLOOR_TOP` 0.95), and the floor exists only in the deck's context: in
  the doorway gap you fell in world space, and the board box (reaching 0.7
  m under the floor) caught you already in or under the floor slab.
- Nothing settled you: a contact resolves a capsule sunk in a thin slab by
  its shortest way out, which can be down through it.

Done (first slice):
- `subway_car`: `FLOOR_TOP` 1.08, level with the platforms (headroom 2.32
  m, doorways 1.97 m). The board box starts `BOARD_BELOW` (0.2 m) under the
  floor's top instead of 0.7 m, and reaches `BOARD_OUT` (0.15 m) past the
  sides, 5 cm over the platform's edge: you're carried before your foot is
  over the gap. No world-side floor.
- `StaticContactSystem`: a carry starting (`apply_carry` with a context)
  marks the root as settling; its capsule's next contact pass first lifts
  it onto the lowest deck floor top under its centre that it has sunk into
  by at most `SETTLE_HEIGHT` (0.5 m), clearing its downward speed.
- Test: `a_rider_boarding_sunk_into_its_decks_floor_settles_onto_it`.

Playtest after this slice: boarding works better, but feet still don't
find the floor standing until a crouch (which finds it correctly), so it
isn't settling; nothing is sunk to lift. The crouch probes from the
locomotion root instead of the capsule (`SupportQuery::new`, `kneeling`),
which suggests the standing capsule's bottom is more than the support
margin (5 cm) off the deck's floor. `MITTENS_FLOOR_DEBUG=1` now prints the
capsule's bottom and the deck the feet searched: compare the capsule
bottom with each foot's floor, standing in a car and on a platform.

Found: the feet do settle after a moment of standing still, through the XR
floor loop (`locomotion_contact.rs`: a gap held 0.15 s shifts the tracked
world until the soles rest). That loop only measures standing still, and
stillness was judged in world space, so in a moving car you were always
"walking" and it never ran. The stance is now taken in the deck's frame
(`lower_body/system.rs`, `want_gap`).

Playtest after that: Mitten's feet settle outside the train and inside it;
Miku's settle outside but not inside. Later: Miku finds footing but won't
settle without crouching on either surface, outside the train too, so
possibly a regression (or Miku-specific: her rig's sole offsets against the
5 cm support margin). Next, `MITTENS_FLOOR_DEBUG=1` lines from Miku standing
still outside and in a car, and from Mitten for comparison.

Diagnosed 2026-12-24 (MITTENS_FLOOR_DEBUG, Miku): the floor loop was
saturated, `contact 1.000` (its 1 m limit) on top of `manual -0.505` (the
saved XR floor correction): the floor was found, feet planted, a 12-13 cm
gap left. On the platform the legs stretched for it (`Limited`, feet 5-10 cm
up); on the deck the extra centimetre put it out of reach (`Rest`, no footing
until a crouch). The limit is now 2 m, and the debug line says `(AT LIMIT)`
when it's reached.

Also wanted: the train carries loose objects, such as the dock's panels set
down in a car, which are left behind today.
First tier done (2026-12-23, unbuilt): each car has a drop zone over its
inside (`subway_car`, `hold`); a grab let go there is adopted by the car
where it was let go (world pose kept), so it rides along exactly, with no
per-frame cost; let go outside after picking it up again, the grab puts it
back in the world. Things with their own velocity dropped in a car fall and
move in the car's frame, as children. Not covered: things moved by
`Draggable` alone (no grab), and things that roll in without being held.

Still open: the XR root-versus-capsule test above; mover depenetration
with an upward bias for every solid, not just on boarding; the windows
stayed where they were, so the floor's rise puts them 13 cm lower relative
to it (raise them if the inside reads wrong).

### 2. Feet on the car floor (done, unbuilt)

Avatars' feet didn't plant on the train floor, though they do on every
other surface in the scene.

Cause: the car's floor and walls exist only in its CollisionContext. Leg IK
finds footholds with `SupportQuery::new` → `CollidableBvh::query_support`
on the movement-contact index (`StaticContactSystem::support_index`), which
keeps context surfaces out of its tree, so a deck was never found. (Listed
as remaining in
[collision-contexts-and-vehicle-carry.md](collision-contexts-and-vehicle-carry.md).)

Done:
- `StaticContactSystem::capsule_context`: a capsule's outbound context
  while carried. `support_index` also prepares the outbound contexts.
- `CollidableBvh::context_query_support`: a context's surfaces feet may
  stand on (movement-only ones left out). Context queries scan instead of
  using a tree left stale by an unprepared change.
- `SupportQuery` takes the avatar's deck (context and frame matrix): it
  queries the deck's surfaces with the search box moved into the deck's
  frame, tests soles and the body there, and turns heights back into
  world heights. Exact while the deck stays upright; a tilted deck measures
  along its own up.
- `WalkingState::ride`: each frame a carried avatar's gait moves with its
  deck's motion since last frame (planted feet, the swing's ends, their
  supports, and the position the gait measures speed from, with its
  velocity turned), so feet aren't left behind and the car's speed isn't
  taken for walking.
- Test: `a_carried_avatar_stands_on_its_decks_collision_context` (a turned,
  offset deck; no support until carried; feet follow the deck up; none
  after leaving).

Not covered: avatars without collision (network and visual rigs) have no
capsule and so no outbound context; their feet still miss decks.
`WalkingState::ride` has no direct test (its state is private to the
module).

Validate: standing, walking, crouching and kneeling in a moving car, feet
on the floor without re-stepping while standing still; through the bend;
ordinary floors unchanged.

### 2b. Jitter while riding (done 2026-12-23)

Fixed by item 10: the cars ride a `PathConstraint` stepped in the physics
step before the carry, so riders move with the same step's deck motion.
Checked in the headset: riding is smooth (Mitten; Miku's feet are a separate
issue, item 2).

Riding a moving car, the rider jitters against it.

Likely cause (from reading): two clocks. The train moves in an MMS
`FrameTick` handler (`ttc_line_1_route.mms`, `place()` via
`update_transform`), once per rendered frame. The carry samples the car's
frame and moves riders once per fixed physics step (90 Hz,
`system_world_update.rs`, `step_carries` in the velocity loop), taking the
deck's velocity from that step's movement (`DeckMotion`). So:
- a frame with no fixed step (desktop above 90 fps, or an uneven
  wall-clock frame; desktop counts steps from the wall clock) moves the car
  but not its riders, who catch up a frame later: visible jitter;
- a frame with several steps (XR dropping to 45 fps, desktop at 60 fps
  alternating one and two) ends with riders in place, but the first step
  sees the whole move and the rest none, so the deck's velocity alternates
  between N times the real speed and zero. Boarding subtracts it and
  stepping off adds it back, so stepping off can fling or stall the rider.

XR at a steady 90 Hz runs one step a frame and shows neither.

Ruled out: the contact sweeps store a rider's previous centre in the
deck's coordinates (`previous_centers`), so the car's own motion isn't
swept.

For Line 1's train the fix is moving it on its track in the physics loop
(item 10): the carry's per-step reading of the car is then exact. The
interpolation below stays the fallback for vehicles a script moves.

Fallback fix (engine, covers every script-moved vehicle): spread each frame's deck
motion over that frame's fixed steps. The carry keeps the deck's frame at
the end of the last step; with N steps this frame, step k uses the frame
interpolated k/N of the way from it to the deck's current frame
(translation lerped, rotation slerped). Each step then sees an even share
and the deck's velocity is right. With no step, nothing moves the riders
and the next frame's steps share both frames' motion. Physics time is
unchanged; only which deck pose each step sees. Cost: one lerp and slerp
per carry deck per step.

The step count is known before the loop (`take_steps`), so the carry needs
it passed in.

Validate: desktop uncapped, at 144 Hz and at 60 Hz, standing still in a
moving car, no jitter; stepping off a moving car at 60 Hz and with the
Focus 3 at 45 fps leaves at the car's speed; `vehicle_carry_tests.rs`
gains a deck moved once per frame with 0, 1 and 2 steps per frame.

### 2c. Hair and secondary motion aboard (first slice done, unbuilt)

Spring bones simulate in world space: each joint's carried-over motion is
(current - previous) * (1 - drag) in world coordinates
(`secondary_motion_system.rs`), so on a moving car drag acts like still air
and hair streams to the back of the car. In a car there's little wind;
only the rider's own motion should move it.

The rule: secondary motion responds to motion relative to the air around
it, and an enclosed vehicle carries its air. Deciding by which driver moved
the body (inputs yes, force integration no) breaks on a jump or a fall
inside the car (gravity is force integration, and hair should lift) and on
being pushed. By frames it all falls out:
- walking, XR locomotion, jumping, falling, being pushed: motion relative
  to the car's air, so hair reacts;
- the car's own motion: the air moves with it, so hair doesn't;
- a scooter ridden inside the car: the scooter carries no air, so its
  motion is relative to the car's air and hair reacts.

So each carry deck says how much air it carries: 0 for an open deck (truck
bed, mech wing: still air, wind), 1 for an enclosed car. A body's air frame
is the innermost deck in its carry chain that carries air (rider on scooter
on train: the train), else the world. Before each spring step, move the
chain's state (current and previous tails) by that frame's step, scaled by
its air amount; partial amounts make a breezy open car. The carry already
has each deck's step (`DeckMotion`); nested carries (a scooter's deck
carried by the train) need the carry to follow a chain, which it doesn't
yet.

API sketch: `Mountable.carry().air(1.0)`.

Done (one level, no nesting):
- `Mountable.air(f32)` (0 to 1, default 0) on `MountableComponent`.
- `AttachmentSystem::air_frames`: each carried root on a deck with air,
  its deck frame (`deck_frame`, shared with `step_carries`) and amount.
- `SecondaryMotionSystem::set_air_frames`, set each frame before the
  spring tick (`system_world_update.rs`); `follow_air` moves a chain's
  tails (current and previous) with its root's deck frame since last
  frame, scaled by the air amount, before the chain steps. A reset forgets
  the frame.
- `subway_car`: the inside carry has `.air(1.0)`; the roof's keeps 0
  (wind up there).
- Test: `a_chain_in_a_vehicles_air_moves_with_the_vehicle_by_its_air_amount`.

Still to do: nested carries (a scooter in the car).

Validate: hair hangs still standing in a car through acceleration, the
bend and braking; it still moves when walking, turning the head or
jumping in the car; on the roof it streams back.

### 3. Walking between cars (done in MMS, unbuilt)

Open gangways mean leaving one car's carry for the next car's while both
move. A carry ends when the rider leaves its stay box (0.3 m past the car's
end, in the middle of Line 1's 0.6 m gap), and a gangway end's board box
reaches GANGWAY_BOARD (0.4 m) past its car's end, so the next car takes the
rider where the last let go (the rider is uncarried for one step between).
Each car's half bellows and plate reach GANGWAY_REACH (0.36 m) into the gap
in its own deck context, so the floor and sides are there on both sides of
the handoff. Test the handoff on straight track and on the bend, both
ways, standing and walking.

## The train on its track

### 10. Cars on a track (done 2026-12-23, first version; see the paths doc)

API and slices: [paths and PathConstraint](path-and-path-constraint.md)
(a `Path` as the source of truth, "show paths" in the editor, the track
built from it at load, then `PathConstraint` on `Velocity`).

Today the script moves the train: a `FrameTick` handler steps its speed
(accelerating at TRAIN_ACCEL to TRAIN_SPEED, braking on
`sqrt(2 * TRAIN_BRAKE * remaining)` to stop on its mark) and places every
car each frame from `line_point` (`ttc_line_1_route.mms`, `place()`), on
the frame clock rather than the physics clock (see 2b). A plain `Velocity`
won't do: it integrates straight-line and turning motion, so on bends the
cars drift off the rails and apart, and networked copies diverge.

A car on rails has one degree of freedom, its distance along the track,
`s`. Angular velocity isn't driven; it follows from the rails (speed times
curvature). The track is a basis that depends on `s` (forward along the
rail, up, sideways), and a car's velocity is a forward speed in it, as a
carried rider's velocity is in its car's basis: world, then the track's
frame at `s`, then the car, then the rider.

Plan:
- **Track** (engine data, built once at load): samples every 0.5 m of
  arc length, each a position and a rotation quaternion (TRS without
  scale; matrices don't interpolate). Lookup `s / spacing` (even spacing,
  no search); positions lerped, rotations slerped or normalized-lerped. On a
  curve of radius R a chord cuts inside the arc by `spacing^2 / (8 R)`,
  0.3 mm at 0.5 m and 100 m. MMS builds it once from `line_point` (Union,
  flares, bores, bend) instead of calling it per car per frame. Line 1 is a
  few thousand samples.
- **Rail constraint** on each car: the track, its `s` and its bogie
  spacing. Each physics step, before the carry: `s += speed * step`, then
  pose the car from the two bogie points at `s +- spacing / 2` (the car
  sits at their midpoint, facing from one to the other: a chord, as a real
  body rides its bogies, rather than today's tangent at its centre). Roll
  and pitch come from the rotation samples once the track has cant or
  grades.
- **Velocity**: only the car's forward speed is an input; the constraint
  sets everything else. Its world velocity, linear and turning, is the
  rate of change of that pose, which the carry reads exactly.
- **Coupling**: each car's `s` is the lead car's minus a fixed offset, so
  spacing can't drift.
- **Driving from MMS**: decisions only: throttle and brake, or a target
  speed with acceleration and braking, and reading `s`. A "stop at `s`"
  helper does the braking curve engine-side, so stations need no
  per-frame script. Multiplayer syncs `s` and speed, as it does now.
- **Threading**: physics (velocity, contacts, carry) is on the main
  thread; the track step joins that loop. Cost per car per step: a
  division, an index and two interpolations.

Removes from the script: `place()` and the per-frame motion in the
`FrameTick` handler.

Validate: three cars through the bend and the bores stay on the rails and
evenly spaced after many round trips; stops land on their marks at 45, 60,
90 and 144 fps; a rider standing in a car through the bend doesn't jitter
or drift; networked clients agree on `s` within a correction. Tests: a
track sample lookup and interpolation test, a car posed by its bogies on an
arc (chord, not tangent), coupled spacing over many steps.

## Car types and shape

### 4. Ceiling bevels (done, unbuilt)

The inside ceiling's two top edges bevelled: 40 cm across X, 20 cm up
(a 1:2 slope), from the walls' tops (3.20) to the ceiling (3.40). The
flat ceiling spans x ±1.02. Clear of the doors (3.05), the light banks
(±0.75) and the centre rail. The bevels stop at the end walls.

Done: `ceiling_bevel` in `subway_car.mms` (CEILING_BEVEL, CEILING_BEVEL_RISE),
two trim-coloured slabs in the shell batch, drawing only (no collision).
The door poles' tops (x ±1.15) end inside the slab.

Outside (done, unbuilt): the roof's long edges slope down 25 cm over 44 cm
(1:1.75), from 3.55 to 3.30 where the walls now stop (`roof_bevel`,
ROOF_BEVEL_DROP). Breakable and solid like the flat roof, in the same six
sections; the far LOD has the slope too. The roof's board and stay boxes
start lower so a rider landing on the slope boards.

Validate: no gaps at the end walls' top corners or above the doors, inside
and out; standing on and walking off the slope while the train moves.

### 5. Cab car and middle car (middle cars' ends done, unbuilt)

The Rockets are electric multiple units: every car is motored, and the
"engine" is a cab car. Two types:
- cab car: a cab at one end, a gangway at the other;
- middle car: gangways at both ends.

The three-car train is cab, middle, cab (the last turned round).
`subway_car`'s `gangway_minus` / `gangway_plus` open an end; Line 1 opens
every end between cars and keeps the train's two ends closed (still the
plain end wall and window, not a cab). Greybox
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

### 7. Gangways (greybox done, unbuilt)

- Inner car ends get a gangway opening instead of the end wall and window;
  the train's outer ends keep their cab walls.
- Bellows: two half-bellows, each on its own car, overlapping in the gap
  (like a double diaphragm). Costs nothing per frame. A bellows that bends
  with the curve would need per-frame transforms; not planned.
- Floor: a plate from each car end, overlapping. No turntable floor (a bus
  needs one because its joint carries load; a subway car sits on its own
  two bogies).
- The opening reaches GANGWAY_TOP, now 15 cm under the ceiling (2.17 m over
  the floor): it was fixed at 2.6 m in car space, which the floor's rise to
  1.08 m cut to a 1.52 m opening you had to crouch through.
- Playtest (2026-12-24): still annoying: falling into the gap, jumping
  out of the train by accident, and bumping a car's front while walking
  between cars, which knocks the player back a lot. First fix: the carry
  hands over between decks in the same physics step (`attachment_carry.rs`,
  `step_carries`); before, the step between ending one carry and starting
  the next had no floor under the rider. Still to look at if it persists:
  the knockback (on handover the capsule may overlap the next car's end or
  bellows, and contacts push it out the shortest way), and the gap's sides
  (each car's context holds only its own half bellows).
- Playtest: it's possible to fall through at a gangway (lower priority).
  Suspects: the handoff between cars takes a fixed step with no carry (the
  old carry ends, the next starts on the following step), and each plate
  is only 3 cm thick, in its own car's context.
- Check the Rocket's gangway width in photos.

Done: a 1.4 m wide opening up to GANGWAY_TOP in the end wall (panels either side,
a header above, a skirt below); a half bellows (two sides and a roof, dark
grey) and a floor plate per gangway end, each GANGWAY_REACH long, in the
car's deck context (drawn and solid); the +Z end's half 3 cm larger and its
plate 3 mm lower so two halves overlap without z-fighting. No glass in an
open end.

## Interior fittings

### 11. Seats and handles (done, unbuilt)

- Seat banks stand SEAT_INSET (10 cm) in from the side walls; their backs'
  tops went through the windows.
- The ceiling handles point from the centre rail straight at the walls,
  alternating left and right (`subway_train_handle.mms`, `handle_turn`).
  (They were tilted 30 degrees down; playtest asked for them level.)
- Their batches use `CombineMesh.keep_transforms()`: a plain CombineMesh's
  merged parts aren't registered for raycasts, so nothing in them could be
  gripped. They live in the car's `RaycastContext` (reach zone: the car plus
  REACH, 0.8 m), so the moving car doesn't refit them
  ([raycast contexts](raycast-contexts.md)).
- Poles and handles are `Climbable`: an XR grip holds the hand on them, so a
  rider can pull themself along the car or hang on. Climbing now keeps the
  hand's anchor in the held surface's frame (`climbing_system.rs`), or a
  moving car would drag the climber out of its back. Test:
  `a_held_surface_that_moves_carries_the_climber_with_it`.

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
