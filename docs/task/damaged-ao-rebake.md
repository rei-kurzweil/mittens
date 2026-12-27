# AO re-bake after damage, mediated by the destruction system

Date: 2026-12-03

Status: proposed.

## Today

A pickup's painted body is a `CombineMesh.keep_transforms()` batch with
`AmbientOcclusion.texcoord0()`: one combined instance, an atlas-UV mesh and a
baked AO texture (on a worker since 2026-12-03,
`combine_mesh_occlusion.rs`; shared by every intact truck). Each imported
part carries its own `Destroyable`.

Since 2026-12-27 (unbuilt) a cut only takes the cut part out of the batch
(`CombineMeshSystem::hide_part`); the other parts keep their AO, and what is
left to bring back is the cut parts' own. Before that, on the first cut the
batch unpacked
(`destroyable_group.rs` / `destroyable_imported.rs`): every part becomes its
own instance with the batch's style minus the AO texture
(`CombineMeshSystem::unpacked_appearance`, because the texture only matches
the combined atlas UVs), and cut parts are redrawn from cell meshes. So a
truck loses all its AO at the first hit, and nothing brings it back.

## Outcome

Once a damaged truck stops changing, its AO is re-baked in the background
for its current shape (holes included: light now reaches inside) and comes
back on every part. Further hits drop AO only on the parts they change,
until the next re-bake.

## Design

The destruction system mediates: it knows when a batch's geometry changes
and what each part draws now.

1. **Mark.** When a cut commits on a part whose batch has AO, mark that
   batch root dirty with the time (`last_change`). Parts that change lose
   their AO texture at once (their mesh no longer matches it); untouched
   parts keep the previous bake's mesh and texture.
2. **Settle.** A batch is re-baked once nothing on it has been cut, or is
   being cut (`Surface::busy`, pending impacts), for `SETTLE` (about 1.5 s).
   This coalesces a burst of hits into one bake.
3. **Gather.** Collect what each part draws now in the batch root's space:
   an intact part's source mesh, a cut part's view or cell meshes, each with
   its model relative to the root. Concatenate them into one mesh,
   recording each piece's triangle range. Skip parts that are gone (broken
   away or fully destroyed).
4. **Bake.** Submit to the same worker queue as intact batches, keyed by
   content hash (so two trucks shot identically share one bake). Move the
   job/queue half of `combine_mesh_occlusion.rs` into a shared
   `ao_bake::jobs` used by both. A newer change on the batch supersedes an
   in-flight bake: its result is dropped when it lands (see below).
5. **Split and apply.** The bake keeps triangle order (`UvAtlas::indices`
   emits input triangle t as output triangle t; pieces share no vertices),
   so cut the atlas mesh back into one mesh per piece by its triangle
   range, remapping vertices. Each piece's instance gets its atlas-UV mesh
   (`VisualWorld::update`) and the batch's new texture
   (`update_texture`). Pieces stay separate instances, so destruction keeps
   working on them unchanged.
6. **Retire.** A damaged batch's texture is unique to it: free the previous
   one when a newer bake applies, and when the truck is removed or
   respawned (respawned trucks are intact and use the shared bake again).

## Never the same work twice

Each damaged batch keeps three numbers: its damage `revision` (bumped by
every committed cut on any of its parts; the destruction `Surface` already
counts per part), the revision its applied AO was baked from (`baked`) and
the one in flight (`baking`).

- **Debounce:** a re-bake is only considered once the batch has been quiet
  for `SETTLE`; every new cut restarts that wait. A burst of hits is one
  bake.
- **No repeat by revision:** when it settles, if `revision` equals `baked`
  or `baking`, nothing happens. Any number of re-bake triggers for the same
  damage state collapse into one bake.
- **No repeat by content:** the gathered mesh is hashed (the same key the
  bake cache uses). If it matches the applied or in-flight bake's key
  (damage that changed nothing visible), the revision is just marked baked.
  If another batch already baked or is baking that key, it shares that job
  and its texture instead of baking again.
- **Superseded:** a bake finishing for an older revision than the batch's
  current one is not applied (the next settle bakes the newer state); its
  texture is freed unless another batch shares it.

## Where the code goes

`destroyable_system.rs` is 1137 lines. Per AGENTS.md this lands in a new
`destroyable_occlusion.rs` (dirty batches, settle timer, gather, split and
apply), called from `DestroyableSystem::prepare` at one point after cuts
commit, plus the small shared job queue under `graphics/ao_bake/`. No new
per-frame work when nothing is dirty: one empty-map check.

## Performance

- The bake runs off the main thread (BVH-pruned, all cores; a truck body
  should take well under a second, to be measured).
- Gather copies the damaged truck's current meshes once per re-bake, not
  per frame.
- Memory: one 512 x 512 RGBA texture (1 MB) per damaged truck, freed as
  above. A cap on concurrent jobs (say 2) keeps a battle from flooding the
  cores; later dirty batches wait their turn.
- Cut parts are many small cell meshes: one instance each as today; their
  meshes are swapped once per re-bake.

## Open questions

- `SETTLE` length, and whether a truck still moving (driven) should wait.
- Cell meshes' triangle count after heavy damage: if it grows far past the
  intact body's ~2200, lower the resolution or radius for re-bakes.
- Networking: none. AO is local; both peers re-bake their own copy.

## Validation

- Unit: split of a combined atlas mesh back into pieces (vertex and
  triangle counts, UVs in range); a superseded bake is dropped; a burst of
  cuts makes one bake; settling twice at one revision starts no second
  bake; two batches with identical damage share one job.
- Device: shoot a truck: AO drops on hit parts only, comes back about a
  second after the last hit with the hole's edges shaded; no frame hitches
  (the log's bake time line says "(worker)").
