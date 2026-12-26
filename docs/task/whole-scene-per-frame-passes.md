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

Still grows with the scene, measure before changing:

- `prepare_draw_cache` classifies every instance whenever any one changes
  opacity, texture, material or registration (a fade does each frame).
- `CombineMeshSystem::reconcile_and_build` visits every root each frame, and
  drawn ones with `keep_transforms` hash all their sources.
- `sync_deformation_ranges`, `refresh_command_dependencies` and
  `prepare_custom_programs`: one pass each per eye.

Compare `prep_ms`, `record_ms` and `worst_frame_ms` in recordings from the
same spot before and after; then a station platform against the front car.
