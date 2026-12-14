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

### Results, 2026-12-14 (i5-10400, release, 480 frames)

Update ms per frame (avg), and the phases that move:

| Case | NPCs | update | avatar_ik_and_flush | secondary_motion | spring_propagation | static + velocity contacts | both skinning passes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| none | - | 0.008 | 0.001 | 0.000 | - | 0.000 | 0.000 |
| visible | 4 | 2.185 | 0.715 | 0.354 | 0.141 | 0.272 | 0.090 |
| room_hidden | 4 | 1.745 | 0.690 | 0.112 | - | 0.269 | 0.087 |
| script_hidden | 4 | 2.144 | 0.695 | 0.348 | 0.138 | 0.267 | 0.088 |
| unpresented | 4 | 1.768 | 0.705 | 0.097 | - | 0.276 | 0.089 |
| visible | 8 | 4.777 | 1.510 | 0.759 | 0.317 | 0.580 | 0.197 |
| room_hidden | 8 | 3.757 | 1.460 | 0.237 | - | 0.564 | 0.189 |
| script_hidden | 8 | 4.514 | 1.440 | 0.730 | 0.301 | 0.559 | 0.185 |
| unpresented | 8 | 3.894 | 1.495 | 0.211 | - | 0.578 | 0.205 |

(`-`: not in the top ten.) Rigs posed: 2 per NPC per frame; palette
matrices 284 per NPC per frame (about 18 KB of bone data each).

What it says:

- A visible NPC costs about 0.55 to 0.6 ms of CPU update per frame, and it
  scales linearly: 8 NPCs are a third of a 72 Hz frame on this CPU.
- **Avatar IK is the largest part, about 0.18 ms per NPC, and hiding
  saves none of it.** Next are springs (secondary motion and their
  propagation, about 0.12 ms per NPC visible) and contacts (about 0.07
  ms per NPC, though these NPCs don't use physics).
- Room hiding saves about 20% (0.44 ms for 4), all of it from springs
  pausing. `set_presented(false)` adds nothing on top.
- **`set_rendered(false)` saves almost nothing**: springs pause only under
  unloaded rooms (`room_hidden_under`), not under script hiding.
- The palette itself is small on the CPU: both skinning passes are about
  0.022 ms per NPC, so the palette skip saves at most that plus the bone
  upload (18 KB per NPC per frame), which matters more on the XR2.

Probe limits found: `skinned` / `drawn_skinned` / `drawn` and
`deforming` read 0 here, because the draw cache and deformation flags are
the renderer's (not built in a CPU-only run). Count hidden skinned
instances directly if those are needed.

### Split, 2026-12-14 (4 NPCs, visible / room_hidden)

The avatar IK phase split into its parts (each with the flush that
applies and propagates its transforms), script time, and what no phase
covers. ms per frame for 4 NPCs:

| Part | visible | room_hidden | per NPC |
| --- | ---: | ---: | ---: |
| arm chains + final flush (`avatar_ik_and_flush`) | 0.309 | 0.318 | 0.077 |
| head and neck (`ik_head_neck`) | 0.192 | 0.195 | 0.048 |
| legs (`ik_legs`) | 0.120 | 0.123 | 0.030 |
| hand targets (`ik_hand_targets`) | 0.051 | 0.052 | 0.013 |
| avatar control + bindings (`ik_avatar_control`) | 0.034 | 0.031 | 0.009 |
| body solver + torso (`ik_body_and_torso`) | 0.004 | 0.003 | 0.001 |
| springs (`secondary_motion` + `spring_propagation`) | 0.502 | 0.115 | 0.125 visible |
| contacts (`static_contact` + `velocity_contacts`) | 0.271 | 0.275 | 0.068 |
| `xr_input_and_contact` + `camera_xr` | 0.129 | 0.127 | 0.032 |
| skinning (both passes) | 0.090 | 0.094 | 0.023 |
| scripts (`script_ms`) | 0.157 | 0.152 | 0.039 |
| update outside every phase | 0.385 | 0.390 | 0.096 |
| **update** | **2.202** | **1.830** | |

So a visible NPC's ~0.55 ms is spread out: IK about 0.18 (mostly arms
and head/neck), springs about 0.125, contacts and XR-input contact about
0.10, scripts about 0.04, skinning about 0.02, and about 0.1 outside the
phases (it includes the scripts' callbacks; the rest is unattributed).
Hiding by room removes only the springs.

Worth a look on their own, apart from tiers: two arm chains plus a flush
costing 0.077 ms per NPC and head/neck 0.048 look high for what they solve,
which suggests the flushes (bone transform changes propagated through the
skeleton, fingers included) more than the solves; and contacts plus
XR-input contact at about 0.1 ms per NPC for NPCs without physics.

### IK breakdown: deferred visuals (in progress)

Why the IK parts cost what they do: every bone a solver writes
(`IntentValue::UpdateTransform`, e.g. `ik_system.rs` writes upper arm,
forearm, then hand) is applied on its own by the flush
(`SystemWorld::transform_changed`): the whole subtree under it gets its
world matrices, renderable instance transforms, cameras and lights
updated, its skin bindings marked and its BVH refits queued. The forearm
and hand subtrees include the fingers and the held gun (many renderables),
so an arm chain walks them three times, and head/neck the same for the
upper body, before the arms do it again.

Physics substeps already avoid this (`transform_deferral.rs`: matrices
only during the steps, then one batched full change that skips any
component whose ancestor is in the batch). The IK solvers read only world
matrices, so the IK phase can do the same: `MITTENS_DEFER_IK_VISUALS=1`
wraps the body solver through the arm chains in that deferral and applies
the visual side once in a new phase, `ik_deferred_visuals`. Opt-in while
measured. `frame_timings` counts the IK phase's transform writes and the
distinct transforms written (`ik_transform_writes`,
`ik_transforms_written`), shown on the probe's SPLIT line.

Run both and compare the IK parts plus `ik_deferred_visuals`:

```
for d in 0 1; do MITTENS_DEFER_IK_VISUALS=$d cargo run --release --example profile-npc-skinning -- visible 480 4 2>&1 | grep -E "SPLIT|rror"; done
```

To check before turning it on by default: what reads visuals inside the
phase (hand pose simulation raycasts against the BVH, which would see the
avatar's own parts one phase stale), and the full test suite.

## Order from the numbers

Superseded by docs/task/avatar-update-tiers.md (tiers selected by the LOD
system, spread updates); kept for the reasoning.

1. **IK for hidden NPCs** (the biggest share, untouched by hiding): an
   NPC nobody sees doesn't need its legs walked, hands placed or torso
   solved every frame. Its shots are judged by the aim, not the muzzle,
   while unpresented (`npc_mitten/aim.mms` `shot_lands`); bone-attached
   hit zones need a plausible pose, not a per-frame one. Skip the body
   and limb IK for hidden NPCs, or run it at a low rate (5 to 10 Hz),
   and snap back to full rate when shown. Needs a look at what reads the
   solved pose while hidden (hit zones, muzzle, held items).
2. **Pause springs under `set_rendered(false)` too** (the secondary motion
   system's check is `room_hidden_under` only): a small change that
   gives script-hidden NPCs the room-hidden saving.
3. **Contacts for non-physics NPCs** (`static_contact`,
   `velocity_contacts`): find what they test for an NPC without physics.
4. **Palette skip** (below): small on the CPU, worth it for the XR2's bone
   upload; cheap to do alongside.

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
