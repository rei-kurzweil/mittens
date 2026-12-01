# Task: remove the legacy `world_evaluator.rs`, editor breakage accepted

Date: 2026-11-29

Status: proposed; the maintainer has decided to remove it even though editor
features break.

## Decision

Remove `src/scripting/world_evaluator.rs` from production now instead of
waiting for editor parity. Most of the editor is going to be remade, so
editor panels, the asset catalog and paint/data UI that only work through
the legacy evaluator may stop working until they are rebuilt on the crate
evaluator. Non-editor behavior must not regress.

This makes §5 ("make `world_evaluator.rs` unreachable from production") and
the Phase 2 deletion of
[mms-mittens-runtime-cutover-and-legacy-deletion](mms-mittens-runtime-cutover-and-legacy-deletion.md)
the plan. It drops that ticket's requirement to route editor entry points
first. That ticket's Phase 2 authorization gate counts as satisfied for
`world_evaluator.rs` only, not for the rest of Phase 2.

## Why now

- Two evaluators give the same MMS different meanings. The legacy one
  resolves `import … from "types"` as a file path
  (`world_evaluator.rs:936`), so any module that uses type tags fails there.
- The asset scan (`asset_system.rs` `scan_assets_dir`) runs through it,
  walks `read_dir` unsorted and returns on the first error. On a machine
  whose filesystem lists `washroom_fixtures.mms` first (it imports
  `"types"` through `ship_parts.mms` → `materials/emissive_surface.mms`),
  the catalog is empty and about 111 lib tests fail (2026-11-29, VR machine).
  How many fail depends on the machine.
- The file is migration-frozen (3.8k lines) and keeps the legacy value
  model (`src/scripting/object.rs`, `MaterializedCE`) alive.

## Inventory (2026-11-29)

### Animation system: tests only

The production keyframe and animation path no longer calls the legacy
evaluator. `eval_runtime_closure` and `scripting::object::RuntimeClosure`
appear only in `animation_system.rs`'s test module (from line 425). Port
those tests to `SessionCallbackRef`-based keyframes or delete them with the
legacy path. See
[mms-animation-keyframe-legacy-execution-removal](mms-animation-keyframe-legacy-execution-removal.md),
and confirm its remaining items are done.

### Live scenes: legacy object model, not the evaluator

`src/scripting/host.rs` (spawn ~`:414`, register ~`:463`) converts the crate
evaluator's component trees with `external_tree_to_legacy` into legacy
`MaterializedCE` and spawns them through `component_registry::spawn_tree` /
`spawn_tree_uninitialized`. This is the fallback for components that have no
RuntimeSpec constructor, counted by `legacy_component_fallbacks`. It
doesn't run `world_evaluator.rs`, but it depends on `object.rs`, so deleting
the value model breaks live scenes, not just the editor. It must be
replaced, not dropped: either cover the remaining components with RuntimeSpec
constructors (cutover §2 and §4) or spawn directly from `mms` trees.

### Non-editor callers that must keep working

| Caller | Use | Route to |
|---|---|---|
| `pose_capture_system.rs:710` | Pose library manifest via `MeowMeowRunner::load_module_file` | Crate evaluator module load |
| `scripting/repl/backend.rs` (`eval_mms_fn`, 2 calls) | MMS-language REPL | **Removed 2026-11-30** (maintainer: rebuild later on the crate evaluator). Nothing called `enable_meow_meow_repl`; the `ls`/`cd` scene REPL in `engine/repl` stays. |
| `scripting/runner.rs` module helpers (`load_module_file`, `load_module_source`, `call_mms_module_fn`, `materialize_mms_module_component*`, `spawn_mms_module_component*`; 26 references) | Shared entry points for every caller here | Reimplement on the crate evaluator or delete with their callers |

### Editor callers: may break

| File | Calls | What stops working if not ported |
|---|---|---|
| `panel_system.rs` | 2 | Editor panel shells and layout tree |
| `editor_inspector_system_stopgap_mms_adapter.rs` | 1 | Settings panel re-render |
| `asset_system.rs` | 6 | Asset catalog scan, previews, assets panel items |
| `data_renderer_system.rs` | 2 | Data-driven rows |
| `editor_paint_system.rs` | 1 | Paint asset root |
| `editor/world_panel.rs` | 2 | World panel content |

Where a caller can't move cheaply, have it report a clear "not available
until the editor rebuild" error. It must not fall back silently to something
else.

## Porting priority (maintainer, 2026-11-29)

Port callers to the crate evaluator in this order:

1. **Editor settings panel**: `editor_inspector_system_stopgap_mms_adapter.rs`
   settings re-render. Check whether its shell comes from `panel_system.rs`
   (`spawn_editor_panel_layout_tree`, `decorate_panel_root_ce`); if it does,
   that part of the panel shell moves with it.
2. **Inspector panel**: `editor_inspector_system.rs` rows and the stopgap
   adapter's inspector path. Goal: open or refresh it again when an object
   is selected with the transform gizmo.
3. **Paint panel**: `editor_paint_system.rs`.
4. **Pose capture**: `pose_capture_system.rs` library manifest.
5. **Assets**: `asset_system.rs` catalog scan, previews and panel items
   (sort the scan and skip bad modules first; see step 4 below).
6. **Others**: `data_renderer_system.rs`, `editor/world_panel.rs`, the rest
   of `panel_system.rs`, the REPL.

The live spawn fallback in `host.rs` (step 3) isn't in this list. It blocks
deleting `object.rs`, not porting these callers, so it can proceed in
parallel.

## Progress

- 2026-11-30: the maintainer put this ahead of the closure and VM work in
  [meowbyte](meowbyte.md). Step 1 is
  `src/scripting/legacy_evaluator_guard.rs` (35 references in 12 files).
- 2026-11-30: pose capture evaluates its manifest with the crate evaluator
  and `mms::StandardHost` (the legacy registry still spawns the tree, which
  step 3 replaces). The animation system's legacy test module was never
  compiled (`#[cfg(all(test, any()))]`) and is removed; keyframe stepping
  coverage belongs with `SessionCallbackRef` keyframes. `paw_capture.rs`
  already used the crate evaluator; `eval_with_runtime_spec*` are free
  functions in `runner.rs` now, not `MeowMeowRunner` methods.
- 2026-11-30: `src/scripting/module_calls.rs` replaces the legacy module
  helpers: `module_functions` (exports by parsing, for the asset catalog),
  `materialize_module_export`/`materialize_module_roots` (a component tree
  through `mms::StandardHost`, for panel shells, data rows, the inspector
  body and world panel scene loads) and `spawn_module_export` (live, through
  `MittensHost`, initialized or not, for assets, paint and the world panel
  status). As before, a call keeps no session, so module `on(...)` handlers
  are dropped. Paint templates hold the module path instead of a loaded
  module. The paint and grid example tests evaluate with the crate
  evaluator. No production file references the legacy evaluator now; the
  guard allows only the module declaration in `scripting/mod.rs`.
- 2026-11-30: `world_evaluator.rs` is deleted, with `MeowMeowRunner`,
  `LoadedMmsModule` and the module helpers in `runner.rs`. Example launchers
  load through `Universe::load_mms_source_at_path`. Tests use
  `scripting::live_eval` (a retained crate session; `service` runs queued
  callbacks, keyframes tick through `tick_with_runtime_session` or the
  executor) and `module_calls`. Tests that read the legacy value model were
  rewritten as MMS `assert(...)` scripts; the evaluator-thread smoke test is
  gone. The guard now allows no references anywhere in `src`.
- 2026-11-30: first test run after the deletion. The crate evaluator gained
  `assert(cond, msg)`, arithmetic on unit values (`-a`, `a / 2.0`, `a + b` in one unit) and a Math.perlin
  arity message. `materialize_module_export` drops `on(...)` registrations
  as spawning does (the world panel factory registers handlers, and the
  pure host refused them). `RendererSettings.msaa_samples` was never a
  builder; the legacy path ignored it, so `pc-rei-mirror-example` drops it.
  Known gap: a module call keeps no session, so keyframe blocks in a
  spawned factory never run and nothing reports it. Retaining a session
  per module call (or rejecting keyframe callbacks only) is open.
- 2026-12-01: step 3, part 1. The component registry builds the crate's
  `mms::MaterializedCE` directly (`spawn_tree`, `spawn_tree_uninitialized`,
  `ce_ast_to_materialized`); `external_tree_to_legacy` and the legacy
  `MaterializedCE`/`CeChild`/`RuntimeClosure` types are gone, as are the
  legacy `Value::ComponentExpr` and `Value::Module` variants. Engine-built
  trees (panel mounts, placeholders, tests) use `scripting::tree_build`.
  Only per-node arguments still convert, through `host::engine_value`, to
  the engine's script value (`scripting::object::Value`).
  `legacy_component_fallbacks` now counts registry builds, not conversions.
- 2026-12-01: step 3, part 2. `scripting::object::Value` is plain data:
  `Function`, `Object` and the legacy heap, `ObjectWorld` and its scope
  frames (with their tests) are deleted, leaving `object.rs` at the value
  enum. Heap tables already arrived as maps through `host.rs`, so the five
  engine `Value::Object` branches are gone; passing a function to engine
  code is now a conversion error, as component trees and modules are. The
  VM changes only the `host.rs` conversion. Part 1 ran clean (no new test
  failures against `target/failures-before.txt`).
- 2026-12-01: part 2 builds and runs with no new test failures. The
  legacy evaluator removal is complete.
- Next: meowbyte step 2 (AST spans).
- Earlier plan for step 3: the live spawn fallback (`external_tree_to_legacy` and
  `component_registry::spawn_tree`), which keeps `object.rs` alive.

## Steps

1. **Guard.** Add a test that fails when production code (outside
   `#[cfg(test)]`) references `world_evaluator`, keeping a shrinking
   allowlist.
2. **Non-editor routing.** Pose library loading and the REPL go through
   the crate evaluator. Keep `runner.rs` helpers only where they can be
   reimplemented there.
3. **Live fallback.** Replace `external_tree_to_legacy` +
   `component_registry::spawn_tree` in `host.rs` so live scenes need no
   `object.rs` types. Watch `legacy_component_fallbacks` drop to zero in the
   example scenes.
4. **Editor callers.** Port the cheap ones; turn the rest into explicit
   unavailable errors. Sort the asset scan and keep going past a bad module,
   whether or not it moves.
5. **Delete** `world_evaluator.rs`, then the parts of `object.rs` and the
   legacy conversion types that nothing references, then the
   `pub use world_evaluator::*` re-export in `scripting/mod.rs`.
6. **Tests.** Delete tests that only exercise deleted internals. Port the ones
   that check observable behavior. Mark editor tests that are expected to
   fail `#[ignore = "editor rebuild: legacy-world-evaluator-removal"]` so
   the suite stays green and the list is greppable.

## Validation

- `cargo test --release --lib` passes, with the ignored editor tests listed
  in this ticket. The result must be the same on every machine; the
  directory order of `assets/` can no longer matter.
- Example scenes (interceptor, sakura twilight, bliss, mittens corp, truck
  bed) load and run with `legacy_component_fallbacks == 0`.
- Pose capture loads its library manifest.
- The interceptor CPU profile is unchanged or better
  (`tests/profile-interceptor-cpu.sh`).
- `rg world_evaluator src` finds nothing outside the guard test.
