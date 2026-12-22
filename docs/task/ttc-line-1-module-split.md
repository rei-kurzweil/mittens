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
