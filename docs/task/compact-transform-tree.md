# Task: compact transform tree with dirty propagation

Date: 2026-11-29

Status: in progress. Supersedes step 3 (body-space bones) of
[transform-change-fan-out](../bugs/transform-change-fan-out.md) as the next
step; body-space storage stays a later option.

## Problem

Every transform write propagates immediately by walking the **world tree**
below it (`TransformSystem::propagate_subtree`). In the 2-NPC interceptor
profile, moving an avatar (its root or the head target it sits under)
walks ~1300 components, 4–6 times per avatar per frame. Only ~290 of those
are transforms and ~90 are renderables; about three in four are data
leaves (serialize, bone rest pose, bounds, texture, keyframe). Each visit
does several typed lookups, plus per-node debug-trace ancestor walks and a
`Vec` per transform for layout placement. `transform_changed` costs ~3.5 ms
per frame with 2 NPCs (1.1 ms with none).

A system that tracks a set of components (lights, skinning) is not enough
for transforms: propagation needs the hierarchy's **shape** and order, so
`TransformSystem` should keep its own.

## Design

### Compact tree

`TransformSystem` keeps a tree over the same components as the world, with
only the nodes propagation acts on:

- transforms and transform operators;
- consumers of a world matrix: renderables, Camera2D/3D;
- non-transform nodes that act as operators (camera-specific anchors).

Everything else is skipped; a node's tree parent is its nearest included
ancestor, which is how inheritance already works (non-transform nodes pass
their parent's world through).

Stored depth-first in flat arrays: component id, parent index, subtree end,
and flags. A node's subtree is one contiguous range, so propagating a moved
node is a loop over its range, not a stack walk over the world.

Flags fixed at build time replace per-visit checks: world parent is a
transform (camera updates), has a layout visual placement child
(`effective_local_model`), sits under a traced layout visual root (debug
traces), **special** (operators and camera anchors: hand the node's subtree
to the existing world walk, which keeps operator semantics exactly).

### Dirty marking and on-demand reads

- A write marks its node dirty and queues it as a dirty root; a write that
  does not change the local transform marks nothing.
- Reads go through `TransformSystem::transform_world` / `parent_world` /
  `world_model` (already the only readers outside `TransformSystem`). For a
  node with a dirty ancestor they compute the value from the nearest clean
  ancestor down (O(depth)), so read-after-write stays correct without
  propagating.
- At fixed flush points (before visual publication, skinning and the BVH
  refit), dirty roots with a dirty ancestor are dropped and each remaining
  range propagates once. Consumers in the range (renderables, lights,
  cameras, skin rigs, BVH refit) are updated from that pass.

### Staleness

The tree is one segment per world root. `World` notes each component whose
record changes (add, attach, detach, reparent, rename) or that is removed
(`take_tree_changes`); the tree then rebuilds only the segments of the roots
above those components (a patch, 2026-12-16). Battle recordings showed the
whole-tree rebuild on every `query_revision` change costing ~2 ms a frame
inside animation_signals (see battle-cost-query-revision.md). A full rebuild
still runs on a scene load (more than 8192 noted changes) or when a changed
node was shared between segments, at most once per frame; patches stop at
16k components walked per frame. While the tree is stale past either,
propagation uses the existing world walk, so results never depend on the
tree being current. `tree_rebuilds`, `tree_patches` and `tree_nodes` in
the frame timings show the upkeep per frame.

## Plan

1. **Tree as a propagation index.** Build the tree; `propagate_subtree`
   loops over the moved node's range, hands special nodes to the world
   walk, and falls back to the walk while the tree is stale. World
   matrices stay in the components. Same results; fewer, cheaper visits.
2. **Dirty marking and on-demand reads** in the accessors; writes stop
   propagating immediately.
3. **One pass per flush point** that feeds lights, skinning and BVH refits,
   replacing their ancestor indexes and the separate BVH walk.
4. **World matrices in the tree's arrays**; `transform_world` reads them.
5. Body-space bones only if moves are still costly.

### Next: batch neighbouring moves (note, 2027-01-01; not started)

`process_signals` drains all ready intents at once but runs them one by one, so
each `UpdateTransform` propagates before the next is written. IK queues upper
arm, forearm and hand together: the hand and a held gun are updated three
times. Counted before the compact tree: 276 + 261 + 258 nodes for one arm.

1. **Batch in the queue.** For a run of neighbouring `UpdateTransform` intents,
   write every local pose first, then call `transform_changed_batch` once; it
   already drops nodes that a batched ancestor covers. End the run at any other
   intent, at a write with a `TransitionComponent`, and at the signal limit.
   Matrices are current after each run, as now. Test that batched and single
   runs give identical matrices.
2. **Measure** with 4 and 8 NPCs, with `MITTENS_DEFER_IK_VISUALS` 0 and 1. That
   flag covers what this can't: repeats between IK stages, whose flushes must
   stay because each stage reads the last one's result.
3. **Then steps 2 and 3 of the plan above**, if transforms still show. A dirty
   node is a dirty range of the tree, and a range inside another is dropped, so
   limbs merge by themselves, with nothing about skeletons built in. Add a debug
   mode that checks each on-demand read against full propagation. Ranges don't
   overlap, so they are also where threads could split the work, an avatar each.

## Constraints

- Transform-parent followers and inverse-local dependents cross subtrees;
  they keep their dependent lists and propagate after the range.
- Shared (multi-parent) nodes appear once per parent in the walk; a moved
  shared node uses the world walk.
- Nothing between a write and its flush may read pushed state
  (`VisualWorld` instances, camera data) instead of the accessors. The BVH
  refit is already deferred to after the command flush; rendering reads
  visuals after the flush. Check each consumer in step 2.

## Validation

- Lib tests unchanged (`cargo test --release --lib`, diff against the last
  failure list); a test that range propagation matches the world walk with
  operators, cameras, layout placement and non-transform interior nodes.
- Interceptor CPU profile (`PERF=1 tests/profile-interceptor-cpu.sh`):
  `transform_changed` ms per call site, propagate nodes, and tree rebuilds
  per frame.

## Progress

- 2026-11-29: tracker written. Baseline: leaf-skip run (`ecb6904f`).
- 2026-11-29, part 1 (unbuilt at commit time): `transform_tree.rs` builds
  the tree in walk order; `TransformSystem::propagate_subtree` loops over
  the moved node's descendant range and hands special nodes (operators,
  camera anchors) to `propagate_subtree_walk`, the old walk. Both share
  `visit_child`; the tree's flags only skip checks that can't apply
  (follower target, layout placement and traces, cameras, renderables).
  The tree rebuilds on a `query_revision` change at most once per frame
  (`TransformSystem::begin_frame`), else the walk runs. Counters: tree
  rebuilds and stale-tree walks; "propagate nodes" now excludes data
  leaves on the tree path. Test: range propagation matches the walk with a
  non-transform interior node, a leaf, a fork operator and a scaled branch.
- Part 1 measured (2 NPCs): CPU work 17.1 → 15.9 ms, update 10.4 → 9.1 ms,
  `avatar_ik_and_flush` 1.24 → 0.58 ms, `mutation_executor.rs:330` 2.0 →
  1.4 ms; tree rebuilds 0.2 and stale-tree walks 2.8 per frame. But avatar
  moves still visited ~1100–1270 nodes: the avatar body sits under a
  transform operator, and a special node handed its whole subtree to the
  walk. Now a special node is evaluated once, at its pop event (the tree
  records visits and special pops in walk order, since an operator may read
  a sibling visited before its pop), and the range continues below it when
  its outputs are its world children; only operators that output other
  children (camera anchors, an invalid inverse-local) continue in the walk.
  The test adds a sampler that reads a later sibling.
- Measured after the operator fix (`7d9d7ad4`, 2 NPCs, means): CPU work
  15.9 → 15.0 ms (17.1 before the tree; 0 NPCs 8.6 → 8.1), update 9.1 → 8.2
  ms, propagate visits 12.6k → 5.8k per frame, `local_root` 1267 → 476
  nodes per move, NPC head targets ~1130 → ~440. `transform_changed` total
  ~1.7 ms per frame (3.5 ms before step 1 of the fan-out work);
  `mutation_executor.rs:330` 1.42 → 0.83 ms, `final_command_flush` 0.79 →
  0.43 ms, `velocity_contacts` 0.53 → 0.34 ms, `xr_input_and_contact` 0.53
  → 0.28 ms. The BVH refit walk is unchanged at ~15.9k nodes per frame.
- 2026-11-29, part 3a (unbuilt at commit time): the BVH refit queue reads
  the tree. The tree keeps its renderables in node order and each node the
  slice below it, so `transform_changed` queues a moved node's renderables
  from that slice instead of walking the world below it
  (`BvhSystem::queue_transform_subtree`, ~15.9k nodes per frame); the walk
  stays for a stale tree, a shared root, or a root the tree doesn't hold.
  The "BVH nodes" counter now counts renderables queued on the tree path.
  Lights and skinning already do one `AncestorIndex` lookup per change, not
  a walk, so they stay for now; folding them into the tree (and dropping
  both indexes) is part 3b. Test: the renderables listed below a root, an
  interior transform, an operator and a leaf match a world walk.
- Measured after part 3a (`f791cc2a`, 2 NPCs, means):
  - CPU work 15.0 → 14.3 ms (0 NPCs 8.1 → 8.1); update 8.2 → 7.6 ms.
  - BVH refit queue 15.9k nodes → 1.27k renderables per frame.
  - `transform_changed` total ~1.7 → ~1.3 ms per frame;
    `mutation_executor.rs:330` 0.83 → 0.61 ms.
  - Transforms are no longer the largest NPC cost. Script `FrameTick`
    callbacks are 2.1 ms per frame with 2 NPCs (0.09 with none, ~300 µs per
    call), then render record/submit at +1.0 ms. Lights and skinning
    (part 3b) and dirty marking (part 2) remain, each under the script cost.
- Side fixes found by the update profile (same interceptor run, means):
  - World selector queries are now listed by call site in `cpu.md`
    (`654f3a49`). Nearly all of them were SecondaryMotion rebuilding its
    SpringBone collider pool every frame: blink and mouth wrote morph
    weights through `get_component_by_id_as_mut::<GLTFComponent>`, which
    advances the spring collision revision. `World::gltf_morph_factors_mut`
    now writes morph weights without it (`2d87367e`).
  - World queries per frame 1,926 → 75 (0 NPCs) and 5,806 → 894 (2 NPCs).
    `secondary_motion` 0.34 → 0.09 ms and 1.05 → 0.39 ms; CPU work
    7.70 → 7.64 and 14.52 → 14.06 ms; update 7.84 → 7.23 ms with NPCs.
  - The remaining ~860 queries come from the frames that do change
    `query_revision` (12% of frames with NPCs): each one still rebuilds the
    whole pool, so `secondary_motion` p95 is 1.1 ms.
  - Bone uploads use one staging buffer and one copy per frame
    (`0d68d0dd`); `deformation_record` did not move measurably.
