# Per-frame work that grows with the whole scene

TTC Line 1, front car at Union, no Mittens (2026-12-25, GTX 1080, Focus 3):
20-29 fps; the stats panel read render (prep plus record) 11.5 ms, GPU 4.7,
velocity contacts 3.2, layout 2.5, scripts 0.8. The draw census: 257 draws of
972 instances, about what the Subway Station draws (268 of 864), but 11,008
renderables in the world against 3,125. So look at what walks everything, not
at what's drawn.

Changed (unbuilt and unmeasured when written):

- The hidden set (`ecs/system/render_visibility.rs`): was rebuilt, walking
  every component under every unloaded room, on any add or remove anywhere.
  Now patched from the topology log and the change in hidden roots.
- `mark_deformations_clean` looked up every instance in that set, per eye;
  now only the dirty ones.
- The sorted transparency pass classified every instance per eye; the
  candidates are now kept with the draw cache.
- `sync_material_instances` re-copied every material per eye; now only the
  changed. A map of every mesh's vertex count was built per eye; gone.

Changed 2026-12-26 for 0.13.1 (also unbuilt and unmeasured when written):

- `CombineMeshSystem::reconcile_and_build` skips batches in hidden subtrees
  (unloaded rooms) once built: they only follow their parent. An edit made
  while hidden is built when they're drawn again.
- It also removed every kept source's draw instance again each frame: about
  ten map lookups and a pass over all morph target links per source. Now it
  stops at the first check when there is nothing to remove.
- `prep_ms` and `record_ms` are split into `prep_*` and `record_*` phases, in
  `phases` of a performance recording and in the stats panel's slowest three.

Recording of 2026-12-26 08:03 UTC (Line 1, 93,800 components, 1,035 of 11,298
drawn), 66 s, means per frame:

| | calm (33 s) | busy (30 s) |
|---|---|---|
| fps / frame ms | 29.9 / 33.8 | 21.8 / 46.3 |
| update | 9.2 | 20.6 |
| of it `layout` | 2.5 | 10.5 |
| prep / record | 4.1 / 4.1 | 5.5 / 4.6 |
| of prep `prep_combined_meshes` | 3.5 | 3.5 |
| waiting for the GPU | 7.1 | 7.1 |

- The calm frame's work is about 24 ms end to end (the CPU waits for the GPU),
  just over the 22.2 ms a 45 fps frame has, so the headset holds it to 33.3.
- The `layout` phase is mostly not layout: it includes `ViewFollowSystem` and
  the main command flush. Its time follows `tree_patches`, i.e. components
  added or removed (correlation 0.96, about 9 ms each). `ViewFollow` searched
  the whole world for its source, once per controller, in every frame where the
  topology had changed anywhere. It now keeps a source that is still alive and
  still answers to its reference.
- `prep_combined_meshes`: every drawn `keep_transforms` batch walked and hashed
  its subtree each frame. A batch found current is now "settled": its meshes,
  materials and local transforms are compared directly until the topology log
  touches it.

Both fixes are unbuilt and unmeasured, and the `ViewFollow` cost is read from
the code and the correlation, not timed by itself. Compare `layout` against
`tree_patches`, and `prep_combined_meshes`, in the next recording.

The draw census (972 instances, front car at Union): a third were idle weapon
effects of stations out of sight (muzzle rays, plasma vents and flashes, kept
at scale zero, which still draws), a quarter the three train cars. Now idle
effects are hidden (`set_rendered`) and a car's eight seat banks are one mesh
per surface. The renderer has no view frustum culling: what's loaded draws,
behind the viewer too. All unmeasured.

Recording of 2026-12-27 00:06 UTC (Line 1, around Union, 94,354 components,
29 s, no shooting), means per frame. Not the same spot as the one before, so
the drop in objects drawn (1,035 to 502) isn't a like-for-like result:

| | seconds 0-10 | seconds 12-28 |
|---|---|---|
| fps | 33-44 | 44.0 |
| update | 9.0 | 5.6 |
| of it `velocity_contacts` | 2.9 | 0.7 |

- `layout` is under 0.1 ms and `prep_combined_meshes` 1.6 ms.
- The first stretch is probably the train running into Union (it leaves 10 s
  after the start), inferred from the timing, not recorded.
- `velocity_contacts` covered more than contacts. Now split, per physics step:
  `path_step` (bodies on paths advance), `path_propagation` (their subtrees'
  world matrices), `carry_riders`, `step_capsules`, `contact_index_sync` (the
  collider index takes in what moved); `velocity_contacts` keeps the contact
  tests and their corrections. Compare its old figures with the sum.
- Each second's worst frame is about 33 ms, one missed frame. Cause unknown.

Recordings of 2026-12-27 01:03 (train stopped) and 01:06 UTC (moving from
second 5), on the train, means per frame:

| | stopped | moving |
|---|---|---|
| fps | 44.4 | 40.4 |
| update | 5.6 | 9.0 |
| `contact_index_sync` | 0.43 | 1.39 |
| `path_propagation` | 0 | 0.93 |
| `physics_visuals_once` | 0.16 | 0.57 |
| `ray_gesture_input` + `xr_input_and_contact` | 0.54 | 1.27 |
| `velocity_contacts` | 0.26 | 0.49 |

Changed for it (unbuilt and unmeasured when written):

- `CollisionContext.step_barrier(true)`, set on the train cars' decks: a moving
  car's walls, roof, windows and cabinets get their world matrices once a
  frame, after the last physics step (`transform_deferral.rs`, `flag::HELD` in
  `transform_tree.rs`). `MITTENS_STEP_BARRIER=0` turns it off to compare.
- Frames with a projectile in flight (or a swept `ZoneContact` zone) don't hold
  anything: `ProjectileMotion` sweeps against its own index of every collider
  in the world, contexts included. Open: sweep contexts in their own space, as
  movers do, and drop the exception.
- `follow_pose` inverted the vehicle's matrix once per collider; now once per
  vehicle and sync. Its "hasn't moved in the vehicle" test allows for float
  noise growing with distance from the origin.
- Outside the decks, so still updated each step: doors, lights, handles, seats.

Measured 2026-12-27 on one ride each (10:27 with the barrier, 10:34 without),
train moving, means per frame: 41.0 against 37.7 fps, update 8.04 against 9.05
ms, `contact_index_sync` 0.72 against 1.34, `path_propagation` 0.54 against
1.02. `physics_visuals_once` and `xr_input_and_contact` rose 0.13 each. Stopped,
both rides are at 42 to 43 fps.

Then, for the input phases (unbuilt and unmeasured when written; 0.77 and 0.59
ms moving, 0.38 and 0.17 stopped):

- `xr_input_and_contact` ends with a contact pass whose sync rechecked every
  collider of every car after `physics_visuals_once` wrote their matrices. Parts
  held through the steps can't have moved in their car, so that write no longer
  tells the contact index (`transform_deferral::settling`,
  `World::ridden_transform_mut`); the projectiles' index still hears.
- `ray_gesture_input` refits the raycast index: the cars' fixed structure is now
  in a RaycastContext ([raycast contexts](raycast-contexts.md)).

Still grows with the scene, measure before changing:

- `resolve_world_root_query` scans every component for the roots, then searches
  below each: any reference resolved from the world root on a topology change
  costs as `ViewFollow` did.

- `prepare_draw_cache` classifies every instance whenever any one changes
  opacity, texture, material or registration (a fade does each frame).
- `CombineMeshSystem::reconcile_and_build` visits every root each frame.
- `sync_deformation_ranges`, `refresh_command_dependencies` and
  `prepare_custom_programs`: one pass each per eye.

Compare `prep_ms`, `record_ms` and `worst_frame_ms` in recordings from the
same spot before and after; then a station platform against the front car.

`prep_combined_meshes` (1.6 ms in every recording, moving or not) looked at each
batch every frame. It now visits only batches something touched
([mesh pipeline](mesh-baking-pipeline-review.md), step 1). Unbuilt and unmeasured
when written.
