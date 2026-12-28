# Split TTC Line 1 construction from train operation

Move train movement, door sequencing and replication out of
`assets/components/ttc_line_1_route.mms`. Keep the route's room construction
and station placement together. Pass station centres, track profiles and
platform sides to the train once at construction.

Keep the train's direct per-car transform writes and reuse the same profile
and station data throughout a run. Compare frame costs through a bend and
during door animation, keeping the existing room graph and network cadence.
Validate the whole shuttle in both directions and compare door timing and
platform alignment on host and peer.

Keep the strike damage reference speed on the train's motion interface,
derived from the same limit as its path constraint. Verify damage at half and
full throttle in both directions, including the front and underfloor zones.

If the subway car grows further, extract its carry-deck and boarding assembly
from `assets/components/trains/subway_car.mms`. Preserve the shell batching,
the local-space deck collision index and the door leaves' shared transforms.
Verify both sides of a doorway from inside and outside, roof boarding,
moving-car carry and the existing render LOD distances.

Separate the shared station platform shell and room geometry from surface
finishes and station-specific fittings in
`assets/components/subway_station_platform.mms`. Keep walls and floors in
the same surface-batched bake and generate a single skirting mesh per
station. Compare station load time and draw counts, then check room culling,
stair headroom and track/platform alignment at Union and on the north run.

Keep the bore track profile with its portal adapters and leave the room graph
and train on the same route distances when extracting route construction.
Keep the outdoor terrain and skyline in their room, with culled sky draws
and stable material batches. Compare room streaming, train clearance and
frame costs through each portal in both directions.

Keep Union's platform bakes separate so either side can be hidden before
render submission. Preserve the shared divider, portal approach rooms and
platform collision. Validate the default two-link view from both platforms
and approaches, then compare visible draws and lights at Union.

Union's second floor (`ttc/union_concourse.mms`), Line 2's crossing under
Bloor-Yonge (`ttc/line_2_crossing.mms`), the wing up its other stairs
(`ttc/upper_wing.mms`, with `ttc/upper_stairs.mms`, the security corridor
`ttc/security_hallway.mms`, and the boiler room, vents and silo
`ttc/security_depths.mms`), and the turrets and security room
(`ttc/line_security.mms`) are already modules of their own; the route only
places them and links their rooms. The line uses about 75 rooms of the
graph's 128 (`MAX_ROOMS`, a u128 mask). The wing is laid out by
`towns/subway_loop_layout.mms` and shares the Subway Station's upper platform
(`towns/subway_upper_station.mms`) and tiled hallway, washrooms and pool hall
(`towns/subway_tiled_wing.mms`). `blast_door_frame.mms` is the blast doors'
frame on its own; `towns/subway_loop_security.mms` still has its own copy to
replace with it.

Validate (unbuilt so far): the climb from Bloor-Yonge to the upper platform
and back, headroom where the stairs go under its floor; both vents crawled in
both directions with the grates off, on both players' machines; the silo's
mouth dark with stars from its floor; the wing's rooms not drawn from Line 1's
platform; the first entry to the tiled hallway, which builds the washrooms and
the pool hall at once (a hitch to measure).

Weapons and shields (`ttc/line_armories.mms`), health (`ttc/line_health.mms`),
College's truck (`ttc/college_truck.mms`) and the front car's turret
(`ttc/cab_turret.mms`) are built by the scene from the route's result
(`stops`, `graph`, `train.front`), not by the route. The car's opening front
window and gun port (`front_opens`) are `trains/sliding_panel.mms` in the
car's deck; when the car is split, move its end walls and front out together.

Keep Union's concourse placement in the route result and its rocket supply
with the scene's weapons. Check that the launchers and rounds are absent
before the first upstairs visit, then spawn once on host and peer. Preserve
the event-driven trigger and idle network state before the first visit.

Raider Mittens (`ttc/line_mittens.mms`, their errands in
`ttc/line_mitten_journey.mms`, the truck's patrol in
`ttc/line_truck_patrol.mms`) reuse the Subway Station's group; its own split
is `mitten-raiders-module-split.md`. `station_place.mms` converts between a
station's coordinates and the scene's.

Not started: a blast door that rockets carve (15 silver rounds to get
through, a hole smaller than their usual cut). `Destroyable.threshold` can
hold the count, since damage adds up per cell; the hole's size needs a limit
on the cut radius in `DestroyableComponent`, as the cut always uses the
impact's own. Until then the door opens for good after 15 hits.

Validate (unbuilt so far): the front window and gun port slide and stay
put on a moving train and on the peer; the cab turret's bolts leave through
the open port and stop at the shut one; the truck returns to College once
wrecked, on both machines, and drives there without clipping; the cabinets
at the five stations stand clear of walls, doorways and turrets; up Union's stairs, across the bridge and through
the gates, and from Line 2 down to the security corridor, the boiler room and
the silo (its grille holds a flying player in; stars show in its top room),
without falls or z-fighting; the six turrets'
Capture, Camera, Arm, Scan and target switches on host and peer; both
washrooms' mirrors and taps; the stairs down to Line 2 and headroom under
its ceiling's edge; frame cost on Bloor-Yonge's platform with Line 2 loaded
below; frame cost of a capture (its station draws for
5 s) and of the security room's six monitors.
