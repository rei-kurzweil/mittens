# Transform changes walk the changed subtree four times, once per write

Date: 2026-11-29

Status: open. Step 1 done and measured; step 2 reduced to batching, which
measured no gain (see Progress).

## Symptom

In the 2-NPC interceptor profile after the query fixes
([benchmark](../benchmarks/interceptor-npc-profile.md), "After the query
fixes"), the four transform-change handlers are the largest group of
engine self time:

| Function | Self time |
|---|---|
| `TransformSystem::propagate_subtree` | 5.9% |
| `LightSystem::transform_changed` | 2.4% |
| `SkinnedMeshSystem::transform_subtree_changed` | 2.3% |
| `BvhSystem::queue_transform_subtree` | 0.9% |

That is about 11.5%, plus some of the SipHash (`hash_one` 3.0%,
`sip::Hasher::write` 1.8%) and malloc/free time they cause. Most of it
grows with NPCs, whose avatars have large bone subtrees that IK,
secondary motion and locomotion move every frame.

## How a transform change is handled today

Every write that changes a transform (an `UpdateTransform` intent,
`apply_transform_immediate`, IK and secondary motion write-backs,
`RegisterTransform`, and so on) calls `SystemWorld::transform_changed`
(`src/engine/ecs/system/system_world.rs`) right away, for that one
component:

1. **`TransformSystem::transform_changed`** (`transform_system.rs`):
   - Rebuilds the ancestor chain from the world root (or the nearest
     operator boundary) down to the component and recomputes each
     `matrix_world` on it. For each transform on the chain it probes the
     non-transform parents for operator boundaries.
   - `propagate_subtree` then walks **the whole subtree**. For every node
     it runs `evaluate_operator`, copies `children_of` into a new `Vec`,
     and does several typed lookups per child (transform-parent operator,
     `TransformComponent`, `effective_local_model`, Camera2D, Camera3D,
     Renderable). It writes `matrix_world` and pushes renderable models to
     `VisualWorld`.
   - **`LightSystem::transform_changed`** walks **the whole subtree
     again**. For every descendant it computes
     `TransformSystem::world_position` *before* checking whether the node
     is a `PointLightComponent`. With no lights under an avatar, that is
     a world-position read per bone, for nothing.
   - Then transform-parent and inverse-local dependents, each with their
     own `propagate_subtree` and light walk.
2. **`SkinnedMeshSystem::transform_subtree_changed`** walks **the whole
   subtree a third time**, doing two `HashMap` lookups per node
   (`joint_to_bindings`, `mesh_transform_to_bindings`) with the default
   SipHash hasher.
3. **`BvhSystem::queue_transform_subtree`** walks **it a fourth time**,
   allocating a `Vec` of children per node, to queue renderables for
   refit.

So one write costs about 4 × (size of its subtree), and nothing is shared
between writes in the same frame. When several transforms in one hierarchy
change in a frame (the NPC root moves, then IK writes each arm and spine
bone, then secondary motion writes each chain joint), the overlapping
subtrees are walked again for every write. The cost per frame is roughly
the sum of the changed subtrees' sizes × 4, not the number of nodes that
actually moved.

## Why it was built this way

- **Read-after-write.** Systems read `matrix_world` right after writing a
  parent: IK reads bone world matrices after moving the root, attachments
  read their anchor, secondary motion reads joint frames. Propagating
  immediately keeps every cached `matrix_world` correct at all times, at
  the cost of propagating once per write.
- **Each consumer owns its reaction.** Lights, skinning and the BVH each
  added "walk the subtree and find mine" at the single
  `transform_changed` hook. Each walk is simple on its own, but they add
  up, and none of them knows which of its components are actually under
  the changed root.
- See also [refresh-transform](../analysis/refresh-transform.md)
  (`UpdateTransformWorld`, refresh without value changes) and
  [gizmo-transform-propagation](../analysis/gizmo-transform-propagation.md).

## Proposed fix

### 1. Consumers find their own components without walking the subtree

Each consumer keeps track of what it cares about and checks whether the
changed root is an ancestor of it, instead of searching every descendant.

- **Lights.** `LightSystem` keeps the set of light components it has
  registered (it already upserts them by id). On a change at `root`, for
  each light check whether `root` is the light or one of its ancestors
  (walk up from the light, O(depth)), and update only those. Cost: lights
  × depth, instead of the subtree size. The interceptor has a few lights;
  an avatar has hundreds of bones. Until then, a one-line improvement:
  check for `PointLightComponent` before computing `world_position`.
- **Skinning.** A change at `root` affects a rig if `root` lies inside its
  skeleton or above it. Walk up from `root` until the first ancestor that
  is a joint or mesh transform of some binding (O(depth) lookups): that
  rig is dirty. For rigs entirely below `root`, check each rig's armature
  root against `root` (rigs × depth). Switch these maps to a fast hasher
  (FxHash or ahash) while there; `ComponentId` keys don't need SipHash's
  DoS resistance.
- **BVH.** Renderables can be numerous, so a walk is reasonable here. But
  it should not allocate per node, and it should share the walk that
  `propagate_subtree` already does: that walk already visits every
  renderable to push its model, and can queue the refit at the same time.

This step keeps immediate propagation and changes no results.

### 2. Each frame propagates each moved subtree once (design change)

- **Mark, don't propagate.** A transform write marks the component dirty.
- **Resolve on read.** `matrix_world` is resolved on read: a reader
  (`world_model`, `world_position`) recomputes from the nearest dirty
  ancestor down to itself. That keeps read-after-write correct without
  propagating everything on every write.
- **Flush once per frame.** At fixed flush points (before visual
  publication, before skinning, before the BVH refit), drop dirty roots
  that have a dirty ancestor, then propagate each remaining subtree once.
  That single walk collects the renderables, lights and joints it passes,
  and the consumers are notified from those lists.

This removes both the four walks per write and the overlap between writes
in the same frame. It changes when derived caches update, so it needs the
measurement and tests below first. It is also the natural point to run
independent avatar subtrees in parallel.

### 3. Body-space bones (plan, 2026-11-29; superseded)

Superseded by [compact-transform-tree](../task/compact-transform-tree.md):
keep absolute world matrices, propagate over a compact tree of transforms
only, and mark writes dirty instead of propagating each one. Steps 1–2
below (accessors) are done and are what that design builds on.

Every node caches an absolute `matrix_world` (parent world × local,
`propagate_subtree`), so moving an avatar root or the head target it
follows rewrites every node below it, ~1300–1500 per move, 4–6 moves per
avatar per frame. Skinning already cancels rigid moves
(`inverse(mesh_world) × joint_world × IBM`) and runs once per rig per frame,
so the cost is the propagation, not skinning.

1. **Accessor (done 2026-11-29).** `Transform::matrix_world` is private;
   reads go through `matrix_world()`, writes through `set_matrix_world()`
   (`matrix_world_mut()` for in-place edits, mostly tests), and
   `Transform::from_model` replaces the struct literals. No behavior change.
2. **Reads through the world (done 2026-11-29).** Production code outside
   `TransformSystem` reads a component's world matrix only through
   `TransformSystem::transform_world` (the transform itself),
   `parent_world` (nearest transform above) or `world_model` (itself or
   above), and writers that set local and world together use
   `set_cached_world`. What still touches `matrix_world()` directly is
   render-side (eye cameras, visual instances, mirrors) or tests.
   `Transform` is shared with the renderer, so the type can't restrict the
   setter; `rg "set_matrix_world|matrix_world_mut" src` outside
   `transform_system.rs` and tests should stay render-only.
3. **Boundary at the avatar model root.** Nodes below store a matrix
   relative to it; `world_model` returns `boundary_world × body_matrix`, so
   pointers, raycasters and attachments always read a current value.
   Propagation from above stops at the boundary: an avatar move updates one
   matrix. IK, animation and springs still update the bones they write.
4. **Consumers.** Skinning reads body-space joint matrices directly (drops
   `inverse(mesh_world)`); visual publication and the BVH take mesh pieces'
   world matrices from `world_model`.

## Progress

- 2026-11-29, step 1: `ancestor_index.rs` (node → tracked keys below it,
  rebuilt when `query_revision` changes; since 2026-12-16 patched per
  change from `World::topology_changes_since`, re-climbing only the keys at
  or below a changed node). `LightSystem` keeps its registered
  lights and updates only those below the changed node, with no subtree
  walk. Unregistered lights are no longer picked up by a transform change;
  `register_light` covers them. `SkinnedMeshSystem::transform_subtree_changed`
  uses the same index over its joint and mesh-transform maps, with the same
  result as the walk. The BVH refit queue walks the child slices instead of
  copying them. The BVH walk is not yet shared with `propagate_subtree`:
  propagation follows operator outputs and skips unresolved
  transform-parent targets, so merging the two walks would change which
  renderables are queued. The SipHash maps stay: with the index, each
  change does one lookup.
- Counters added (below), so the next profile shows the remaining walks
  and how often the indexes rebuild.
- Step 1 measured (interceptor, 2 NPCs, GTX 1080): CPU work 17.8 → 16.7 ms,
  update 11.1 → 9.9 ms. `LightSystem::transform_changed` (2.4%) is gone from
  the perf top 60, `transform_subtree_changed` fell from 2.3% to 0.4%,
  `avatar_ik_and_flush` from 1.64 to 1.19 ms, and `final_command_flush` from
  1.21 to 0.85 ms. Per frame: 120 `transform_changed` calls (47 at 0 NPCs)
  visit 18.6k nodes in `propagate_subtree` (about 150 per call) and 16.1k in
  the BVH queue, in a world of 12.7k components. Walking 1.5× the world
  twice per frame for about 120 moved roots supports step 2. Index rebuilds
  average 1.0 per frame but happen only in the 11% of frames with topology
  changes. `final_command_flush` peaked at 12.3 ms in one frame (3.7 ms
  before). Check whether a spawn burst there rebuilt the indexes many times
  (one rebuild per spawned transform between topology changes). If so,
  rebuild at most once per frame and walk the small new subtree for calls in
  between.

- 2026-11-29, step 2 (reduced) and the rebuild fix. Full deferral was not
  attempted: 198 direct `matrix_world` reads in 56 files would all have to
  go through an on-demand accessor, and one missed read means silently
  stale matrices. Instead:
  - `SystemWorld::transform_changed_batch` (`system_world_transform.rs`)
    for loops that write several transforms before reading any back
    (static contact, attachment carries, gizmo anchors, secondary-motion
    chain roots). It drops duplicates and skips a component when a batched
    ancestor covers it: both plain transforms, only plain transforms between
    them, no inverse-local dependents. Transform-parent followers are indexed
    under every ancestor of their target (`sync_parent_index`), so the
    ancestor's call refreshes them. Matrices are current after every call,
    as before.
  - `AncestorIndex::refresh` rebuilds at most once per frame
    (`begin_frame` from `SystemWorld::tick`). Later in the frame a stale
    index makes lights and skinning walk the subtree instead, so a spawn
    burst costs a few small walks, not many full rebuilds.
  - The profile counts skipped batch entries and fallback walks, and every
    `transform_changed` call by call site (`#[track_caller]`), so the next
    report shows where the remaining calls come from.
- Step 2 (reduced) measured: CPU work 16.7 → 16.4 ms (2 NPCs), 8.5 → 8.5
  ms (0 NPCs), so within noise. The batches skipped **nothing**: the
  secondary-motion batch (`system_world_update.rs:538`, 70 calls per frame,
  24 at 0 NPCs) holds one root per spring chain, and chains don't nest, so
  no root is below another. The other batched loops barely run in this
  scene. The overlap that step 2 assumed isn't there between these writers.
  The rebuild fix worked: index rebuilds 1.0 → 0.4 per frame, 5.7 small
  fallback walks per frame instead, and `final_command_flush` max 12.3 →
  3.3 ms. Second-largest caller: `apply_transform_immediate` (43.7 calls per
  frame), which is every `UpdateTransform` intent and transition sample;
  `update_transform` and it now pass `#[track_caller]` through, and each call
  site records its propagate nodes, BVH nodes and time, so the next profile
  shows which writers cause the 18.5k propagate visits.

- Where the propagation goes (2 NPCs, per frame; `target/interceptor-cpu`
  run after `f483368e`). `transform_changed` takes about 3.5 ms (1.1 ms at 0
  NPCs). Most of the 18.6k propagate visits come from moving **whole
  avatars**, several times per frame:
  - player `local_root` 4.4 calls × 1507 nodes, `local_head_target` 1 ×
    1457 (the avatar follows the head target, so moving it re-propagates the
    whole avatar), `transform in local_avatar` 1 × 529;
  - per NPC: head target 1 × 1310, root (`PatchTransformTrs`,
    `mutation_executor.rs:372`) ~0.85 × 1310, avatar transform 1 × 801.
    The root patch re-walks 2089 of its 2090 nodes, already walked by the
    head-target move earlier that frame.
  - Together about 13k of the 18.6k nodes. Arm IK adds the nested-chain
    case: `J_Bip_R_UpperArm` 276, `LowerArm` 261, `Hand` 258 nodes (the held
    weapon is under the hand), written one after another, so about 500 of
    each arm's ~790 visits are repeats.
  - `UpdateTransform` intents (`mutation_executor.rs:330`): 3942 of 10646
    nodes re-walked after a descendant's call. Spring chains (line 538) are
    cheap: 70 calls × 11 nodes.

- Avatar census (`AVATAR_SUBTREE` in the ship profile log, `aed39bb7`).
  The avatar component sits under its head target, so moving the head
  target or anything above it moves the whole avatar. Per NPC: head target
  1307 nodes, of which 286 transforms, 87 renderables, 19 zones; the model
  root 795, of which 166 transforms, 46 renderables, 17 zones, 15
  raycastables, 14 collidables. No transform-parent followers track an NPC;
  two track the player's head target (462 nodes). About three in four nodes
  are data leaves (serialize, bone rest pose, bounds, texture, keyframe,
  spring config), and `propagate_subtree` popped each one to evaluate it as
  a possible operator. It now handles a non-operator leaf in its parent's
  loop and doesn't push it; same results, about a quarter of the pops.
  For step 3, a boundary at the model root keeps ~46 renderables and ~45
  zones/colliders/raycastables in world space per move; the other ~510
  nodes under the head target (weapons, IK targets, capsule) stay outside it.

## Measure first

Add to `update_cpu_profile` (and the interceptor CPU report):

- `transform_changed` calls per frame;
- nodes visited per frame by each walk (propagate, light, skinned, BVH);
- the sum of changed subtree sizes against distinct nodes visited. A large
  ratio confirms the overlap and sizes the benefit of step 2.

## Validation

- Before and after step 1: `transform_system`, light, skinned mesh, BVH and
  avatar tests pass, plus a test that a light under a moved parent still
  updates and one under an unrelated subtree is not visited.
- Interceptor CPU profile (`tests/profile-interceptor-cpu.sh`, `PERF=1`):
  the four functions above shrink; `avatar_ik_and_flush`,
  `secondary_motion` and `final_command_flush` per NPC drop.
- Step 2 additionally needs read-after-write tests: write a parent, read a
  child's world matrix in the same frame, with operators (sampler, hinge,
  inverse-local, transform-parent) in the chain.
