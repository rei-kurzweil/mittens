# NPC skinning: profile, then skip palettes for hidden NPCs

Follow-up to the room graph's skinning consumers
(docs/task/room-system-distance-streaming.md, "Consumers of the loaded
mask"). Hidden skinned instances already get no GPU deformation job
(`VisualWorld::deforms_now`) and their secondary motion pauses under
unloaded rooms. Every hidden NPC still has its bone palette built and
written each frame it moves.

## 1. Profile (this slice)

`examples/profile-npc-skinning.rs`: CPU only, no window or OpenXR. It loads
a small scene of N NPC Mittens (npc_mitten without physics: each strafes in
place and aims and fires at a target in the middle, so its skeleton moves
every frame), inside a Room of a RoomGraph, with a CPU uploader so mesh
and skin bindings are real. One case per process:

| Case | What's hidden |
| --- | --- |
| `none` | no NPCs: the floor |
| `visible` | nothing |
| `room_hidden` | their room is unloaded |
| `script_hidden` | each root `set_rendered(false)`, room loaded |
| `unpresented` | room unloaded and each NPC `set_presented(false)` |

```
cargo run --release --example profile-npc-skinning -- <case> 480 4
```

It prints one `RESULT` line per run: update and prepare (avg, p50, p95),
the update phases that matter here (`initial_skinning`,
`spring_visuals_and_skinning`, `avatar_ik_and_flush`, `secondary_motion`,
`transform_tick`, `animation`, `frame_tick_dispatch`, `callback_invoke`),
rigs posed and palette matrices written per frame, and how many instances
would get a GPU deformation job per frame (`deforming`). A `PHASES` line
lists the ten most expensive phases.

Engine support added for it: `frame_timings::drain(frames)` (the figures
since the last drain, for probes that drive their own frames) and
`FrameTimings::phase_ms(name)`; `VisualWorld::world_counts` is public.

Run 4 and 8 NPCs for each case on the GTX 1080 machine; record the table
here. GPU deformation and bone upload time need the GPU harness
(`vulkano_sakura_profile.rs`) or MITTENS_PROFILE=1 in VR: compare
`gpu` and `skinned N of M` between a loaded and an unloaded room.

What the numbers decide:

- `room_hidden` vs `visible` on `initial_skinning` +
  `spring_visuals_and_skinning` and `palette_matrices`: what the palette
  skip can save.
- `avatar_ik_and_flush`, `transform_tick`, `frame_tick_dispatch`: the cost
  that stays (joints must keep posing, and the NPC scripts keep running).
- `unpresented` vs `room_hidden`: what `set_presented` already saves, and
  whether rooms should drive it.

## 2. Skip palettes for hidden skeletons (next slice)

What a hidden NPC still needs is its joints: aiming, IK, muzzle poses and
hit tests all read joint transforms. NPC hits use zones attached to bones
(transform children), and nothing reads skin palettes besides the renderer:
`set_skin_matrices` / `set_shared_skin_matrices` are called only by the
skinned mesh system and tube trails, and the posed-mesh raycasting in
docs/spec/skinned-mesh-raycasting.md is a proposal. So the palette is
only for drawing.

In `SkinnedMeshSystem::tick` (`skinned_mesh_system.rs`), a skeleton group
whose renderables are all hidden (`VisualWorld::is_component_hidden`,
the same test `deforms_now` uses: unloaded rooms and `set_rendered`)
skips building its palettes and `set_shared_skin_matrices`, and keeps its
bindings dirty. When it is shown again, the next tick builds the palette
from the current joints before the frame draws, and its deformation runs
first (the instance stayed `deformation_dirty`). Joint transforms keep
updating in the transform system as now.

- Counters: palettes skipped per frame in `frame_timings` (beside rigs
  posed), and in the probe's `RESULT` line.
- Tests: a hidden skeleton writes no palette and stays dirty; shown
  again, it writes the current pose on the next tick; a skeleton with one
  hidden and one drawn renderable still writes (the drawn one needs it).
- Re-run the probe: `room_hidden` / `script_hidden` palette matrices drop
  to 0 and the skinning phases toward `none`'s.

## 3. Later

- Rooms drive `set_presented` (NPCs in unloaded rooms move in coarse steps
  with springs paused) instead of each scene wiring it.
- Distance detail for visible NPCs, cheapest first: skin and deform far
  NPCs every 2nd or 3rd frame; fewer bones far away (fingers, face,
  springs); a low-poly skinned proxy mesh only if the numbers show vertex
  or deformation cost matters (more likely on the XR2 than the 1080).
- NPC room membership (docs/task/room-npc-membership.md) so roaming and
  outdoor NPCs hide by room too.
