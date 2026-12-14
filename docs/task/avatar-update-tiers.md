# Avatar update tiers

Per-avatar update rates for IK, spring bones and bone palettes by whether
anyone can see the avatar and how far it is, so NPCs nobody is looking at
closely stop paying full price. Driven by the NPC profile
(docs/task/npc-skinning-profile.md: a visible NPC Mitten costs about
0.55 to 0.6 ms of CPU update per frame, of which avatar IK is about 0.18,
spring bones about 0.12, contacts about 0.07 and both skinning passes about
0.022; hiding by room saves only the springs, `set_rendered(false)` saves
almost nothing).

## Tiers

| Tier | When | IK | Spring bones | Bone palette |
| --- | --- | --- | --- | --- |
| Near | visible, under ~15 m | every frame | on | every frame |
| Mid | visible, ~15 to 40 m | 1 in 2 frames | off | 1 in 2 frames |
| Far | visible, beyond ~40 m | 1 in 4 frames | off | 1 in 4 frames |
| Hidden | unloaded room, `set_rendered(false)`, or an LOD's empty level | primary arm only | off | skipped |

In every tier the root (moved by script or velocity), the body following
the root (`head_pose_body_xz_follow`) and the primary (gun) hand stay
exact: game logic reads them (movement, muzzle, held items). In Hidden the
other bones keep their last pose and ride the root, so bone-attached hit
zones stay plausible. Distances are starting values to tune.

## Finding the tier: the LOD system decides, consumers act

This follows docs/task/generalized-lod-policy-and-selection.md (accepted
direction): the LOD layer selects a tier, and each consumer decides what a
tier means (that ticket names "animation or secondary motion may choose
update rate"). So the distance bands come from the LOD system, not a second
distance check.

- **Distance (Near / Mid / Far):** `LodSystem` (`lod_system.rs`) already
  measures each LOD's distance to the viewer (XR head, else window camera)
  every frame, applies the graphics settings' distance scale and per-LOD
  hysteresis (`pick_level`), and keeps each LOD's current level
  (`shown`). Today a level change always switches subtrees (level 0 is
  the body, level k its k-th `LOD.level` child). Add a **selection-only
  LOD** that picks a level the same way but switches nothing, e.g.
  `LOD.bands(15.0, 40.0)` (level 0 under 15 m, 1 to 40 m, 2 beyond), and
  `LodSystem::level_of(lod)` to read it. An avatar carries one (npc_mitten
  adds it by default; a scene can tune it), and its tier is that LOD's
  level.
- **Hidden:** World's hidden set changes a revision counter whenever
  anything is hidden or shown (rooms, `set_rendered`, LOD levels). Only
  when it changes, recompute one hidden flag per avatar (its model's
  ancestor walk, `render_hidden_under`). Hidden overrides the band (the
  LOD system also skips LODs under hidden subtrees, so their level is
  stale anyway). An authored visual LOD's empty level hides the model, so
  it counts as Hidden through the same flag.
- The result is one small per-avatar store (tier, rank, last full update)
  that the IK, spring and skinning systems read: a lookup, no queries.
  Scenes and NPC scripts wire nothing beyond the LOD bands.

## Spreading reduced-rate updates

Avatars at a reduced rate don't all update on the same frame. Each tier
with a period `k` (Mid 2, Far 4) ranks its members in a stable order
(0, 1, 2, ...), and member `rank` updates on frames where
`(frame + rank) % k == 0`. So the work per frame is spread evenly by
count within the tier, not by global avatar index (which could bunch):

- 4 Far avatars: 1 updates each frame.
- 5 Far avatars: 2 update on one frame in 4, 1 on the others.
- 2 Mid avatars: 1 each frame.

Ranks are reassigned when a tier's membership changes; an avatar that
just changed tier may wait up to `k` frames for its next update, and one
moving to a nearer tier (or shown) gets a full update on its first frame
there, so the pose and palette catch up before it's drawn closer.

IK and the palette for an avatar update on the same frame (the palette
is built from that frame's solved joints), and its skeleton stays dirty
between updates.

## Where it lives

- **Selection: the LOD system.** The selection-only `LOD.bands` and
  `level_of` in `lod_system.rs` and the LOD component; the same bands,
  hysteresis and distance scale as visual LODs, and a step toward the
  generalized policy (projected coverage, viewer families) later, without
  changing the consumers.
- **Mapping and spreading: the avatar systems.** A tier store in
  `src/engine/ecs/system/avatar_control_system/update_tier.rs` (that folder
  is the avatar control system's module split,
  docs/task/avatar-control-system-module-split.md): per avatar, its LOD's
  level plus the hidden flag give the tier; ranks spread reduced-rate
  updates. It runs once per frame after the LOD system and before IK.
- **Consumers:** the IK systems (`ik/`), the secondary motion system and
  the skinned mesh system read an avatar's tier and whether this is its
  update frame.
- **Not in MMS scripts** (npc_mitten deciding its own tier and calling
  `set_presented`): every NPC would need a frame tick and script round
  trips, scripts can't change IK or skinning rates, and each scene would
  wire it. `set_presented` keeps its script-side part (shot effects).
- **Configuration in MMS:** the LOD bands on the avatar (`LOD.bands(...)`
  under the NPC's model root; npc_mitten adds a default). The local player
  gets none and is always Near.

## Slices

1. **Selection-only LOD, tier store and spring pause.** `LOD.bands` and
   `level_of`; the per-avatar store (its LOD's level, the hidden flag on
   revision change, ranks); npc_mitten adds default bands. Spring bones pause
   for Hidden (adding `set_rendered` and LOD hiding to today's room check
   in the secondary motion system) and for Mid and Far.
2. **Hidden IK.** Skip the body solver, legs, head and neck and the
   off-hand chain for Hidden avatars; keep the primary arm's chain and
   the body following the root. First check how the NPC gun is mounted
   (`npc_mitten/combat.mms`: on the hand target, or moved onto the hand
   bone `J_Bip_R_Hand` with a wrist basis): on the target, the gun is
   already right without the arm IK.
3. **Reduced rates.** Mid and Far run IK and build palettes on their
   spread frames only.
4. **Palette skip for Hidden** (the skinned mesh system skips building and
   writing palettes for a skeleton whose renderables are all hidden, kept
   dirty; see npc-skinning-profile.md): small on the CPU, saves the XR2
   about 18 KB of bone upload per NPC per frame.

## Measure

`examples/profile-npc-skinning.rs`, with a `far` case added (NPCs placed
past the Far distance, a viewer camera at the centre), after each slice:
4 and 8 NPCs, every case. Expected: Hidden close to `none` plus one arm
solve per NPC; Far about a quarter of Near's IK and palette cost; no
frame where every Far avatar updates at once (check the p95).
