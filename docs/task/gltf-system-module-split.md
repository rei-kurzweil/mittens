# GLTF system module split

Status: proposed 2026-11-22 (AGENTS.md review signal; no split performed).

`src/engine/ecs/system/gltf_system.rs` is about 1.9k lines, roughly 600 of
them tests. It mixes four responsibilities:

1. **Resource import** (`load_gltf_resources`, `import_with_fallback`,
   accessor readers): parses a file once into cached CPU meshes, textures
   and skins.
2. **Instance spawn** (`spawn_node_recursive`, skin/morph binding in
   `tick_with_queue`): builds the per-instance ECS node tree.
3. **Upload** (`flush_imports`, `flush_mesh_imports_only`): registers cached
   meshes and uploads textures.
4. **Debug dumps and audits.**

Proposed split by responsibility: `gltf_import.rs` (1, plus the height
normalization already in `gltf_height.rs`), `gltf_spawn.rs` (2), and keep
`gltf_system.rs` as the system with upload and scheduling (3), with the debug
dumps beside import. Tests move with their responsibility.

Performance constraints: import stays once per cache key; spawn keeps
reading node transforms from the cached document without re-reading
buffers; uploads stay batched in `flush_imports`. Keep weighted rest-height
measurement on the opt-in import path and reuse the decoded CPU meshes and
skin matrices without adding work at spawn or per frame. Validate using the
existing GLTF system tests and a scene load of a skinned avatar on the twilight
rooftop, with identical mesh and texture cache counts before and after.

## Note (2026-12-16)

Instances now spawn from a `GltfSource` (parsed document and buffers) kept in
`LoadedGltf` from the first load, instead of `gltf::import` per instance,
which re-read the file and decoded every image each time (the 5-60 ms
battle hitches when mittens, rockets or smoke sections spawned). A split
should keep loading (`load_gltf_resources`, the source cache) apart from
per-instance spawning (`spawn_node_recursive`), so spawning can't reach for
the file again.

## Render skin palettes (2026-12-16)

The proposed import module should own render-palette compaction and its tests.
The compaction runs once per cache key after rest-height measurement, using the
decoded mesh weights and preserving the authored node hierarchy. Meshes shared
by multiple skins need consistent vertex joint indices.

Validate the boundary with a generated glTF that has shared meshes, unused
rig joints and zero-weight indices. Verify mesh and texture cache counts stay
stable and confirm Miku's imported palette shrinks while its attachment and
secondary-motion joints still resolve.

Keep the asset lookup used by the avatar picker with import path resolution.
The picker should check for local files only when requested and should use
the same paths as import. Validate both a missing local avatar and one found
through the project-root fallback.

Keep fallback material selection with instance spawn and authored material
resolution in the renderable system. Reuse the built-in programs without
creating a material per primitive. Validate static and skinned imports,
inherited material overrides and emission with the same mesh and pipeline
cache behavior.
