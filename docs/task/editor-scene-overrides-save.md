# Editor saves: world save tests, an imperative patch (A) and source-linked literals (C)

Status: proposal, 2026-12-12. Related: `serialize-component-and-armature-viz-save-plan.md`
(Stage 4.1 leak, Stage 5 not done), `docs/bugs/mms-save-includes-editor-ui-and-omits-gltf-uri.md`,
`docs/bugs/world-panel-save-freezes-ui-and-degrades-scene-performance.md`,
`editor-transform-gizmo-translate-scale-mode.md`.

## Goal

Open a script-built map such as `examples/radio-morning.mms` in the editor,
move platforms with the gizmos, and keep those moves: written into the example,
or at minimum into a separate file that lists only what changed. The next load
should reapply them.

## How it works today

- **Turning the editor on:** only by wrapping a scene in `ED { ... }`.
  Radio Morning (`radio_tower_scene.mms`) has no `ED`.
- **Gizmo moves aren't recorded:** `gizmo_system.rs` `on_drag_move` writes
  the live transform (`set_position` / `set_rotation_quat` / `set_scale`
  send `UpdateTransform`); `on_drag_end` only clears the drag state. There is
  no edit log, dirty set or undo.
- **Saving re-serializes the evaluated tree:**
  - World panel Save (`editor/world_panel.rs` `save_world_panel_scene_to_path`)
    walks the `ED` roots minus `Serialize.off()` through
    `filtered_roots_to_ce_ast`. It always writes the hard-coded
    `assets/data/world.mms` (`world_panel_scene_path`).
  - CLI `save <file>` (`src/main.rs`) dumps everything, editor UI included.
- **Why that can't work for a script-built map:**
  - The save writes every loop iteration and every CombineMesh and LOD
    child as literals, never the function calls that built them.
  - Runtime helpers leak in unless each one remembers `Serialize.off()` (the
    `BackgroundColor { overlay { cube } }` bug).
  - Some components have no `to_mms_ast`. Audio nodes, `overlay` and
    `layout_visual_placement` write a bare `name {}`.
  - Materials, components shared by several parents, and keyframes with
    callbacks abort the save.
  - References other than the GUID-tracked kinds are lost.
- **Tests:** per-component `roundtrip_*` and `unparse_roundtrip_*` in
  `src/scripting/tests.rs`, and filtered-save checks in `destroyable_tests.rs`.
  Nothing covers the world panel save and load end to end:
  `set_world_panel_scene_path_for_tests` exists, but no test calls it.
- **What does round-trip:** transforms (position, rotation_quat and scale are
  written losslessly). That's the piece the proposal relies on.

## Proposal

### Part A: tests that pin down the whole-scene save (to fix what exists)
Add `src/engine/ecs/system/editor/world_panel_save_tests.rs` (run with
`cargo test --lib world_panel_save`). It uses
`set_world_panel_scene_path_for_tests` and a temp path. Each case loads an
`ED { ... }` scene, saves, reloads the file in a fresh world, and compares a
normalized tree: kinds, names, transforms and key fields.
1. Plain transforms and renderables.
2. A named nested hierarchy built in a loop. Names repeat; order is kept.
3. `BackgroundColor` with its runtime overlay. Expected to fail today
   (Stage 4.1); fix by marking the overlay root `Serialize.off()`.
4. GLTF with a URI (the bug doc's omission).
5. Text and layout: no glyph or `__bg` helpers in the output.
6. One case per kind without `to_mms_ast` (audio graph, overlay): either
   real serialization, or an explicit skip with a warning that names the
   kind. Never a bare `name {}` that doesn't parse back.
7. A material or shared component: the save reports which node it skipped
   and carries on. It doesn't abort the whole file.
8. Save timing on a dense scene: the freeze bug's repro as a `#[ignore]`
   bench.

### Part B: approach A, an imperative patch (do first)

**Status, 2026-12-12 (unbuilt):** the first version is in, with these changes
from the plan below:
- The patch is written into a marked region at the end of the loaded scene
  file itself (`scene_patch.rs`: `PATCH_BEGIN` / `PATCH_END`), not a
  separate `.patch.mms`. The region applies its moves on the scene's first
  frame and removes its frame handler. Loading is unchanged.
- Units are `Group {}` transforms (`group.rs`). The fountain platforms,
  trusses and pond basin are built as groups, and `editor_groups.mms` adds
  invisible click targets only while the editor is open.
- Radio Morning has an Editor dock item, with Save patch and Clear changes
  in the settings panel.
- Paths are anchored at the nearest uniquely named ancestor.

Not done yet: an editor delete recorded as `Removed`; `--edit`; the REPL
commands; and fully unregistering the editor's global click handler on
close (it now ignores clicks once its editor is gone).

Compared with the other approaches in `docs/editor-save-approaches.svg`.

The editor keeps a clearable set of tracked modifications since it started.
Saving writes `<scene>.patch.mms` beside the scene: one plain MMS function that
queries each node and calls its methods. It needs no new syntax.
```
// radio-morning.patch.mms (written by the editor; safe to edit by hand)
export fn apply_patch() {
    let passage = patch_node("T#radio_tower_exterior > T > T#radio_tower_passage", 2, 6)
    if passage { passage.update_transform([18.0, 0.0, 1.5], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0]) }
    let deck = patch_node("T#radio_tower_exterior > T#radio_morning_road > CombineMesh#radio_morning_pickup_deck", 0, 1)
    if deck { deck.remove_subtree() }
}
```
- **Selectors:** MMQ already has `Type#name`, `>` (child) and descendant
  matching (`crates/mittens-query/src/mmq/parser.rs`), and MMS has
  `query`/`query_all`. There is no nth-match.
  - The path is the chain from the world root: `Type#name` where a node has a
    name, `Type` where it doesn't, joined with `>`.
  - The patch adds the node's index among `query_all(path)` matches, and the
    match count when it was recorded.
  - `patch_node(path, index, count)`, a small MMS helper, warns when the count
    differs (the script changed shape), and returns null when the index is out
    of range. A miss is logged, never applied to the wrong node.
- **Modification set:** an `EditorModifications` world resource of
  `{ component_id -> Transform | Removed }`, plus the path, index and count
  captured when the edit is recorded (the node may be gone at save).
  - Recorded in `GizmoSystem::on_drag_end` (`gizmo_system.rs`), for the
    dragged target's transform. The final local TRS is read at save, so
    repeated drags collapse into one entry.
  - An editor delete records `Removed`.
  - The editor panel gets "Save patch" and "Clear changes" buttons, and the
    REPL gets `patch save` / `patch clear`.
- **Loading:** `mittens-engine load examples/x.mms` runs `examples/x.patch.mms`
  after the scene's first frame, if it exists, and calls its `apply_patch()`.
  Nodes built later (room views built in `on_load`) are a known gap: the
  helper can retry misses for a few seconds. `--no-patch` skips it.
- **Editing any scene:** `load --edit` mounts the editor UI over the loaded
  scene, as `ED` does, so Radio Morning needs no source change to edit.
- **Slices:**
  1. Path and index computation, with tests: the same node resolves across
     two builds of a loop-built scene; repeated names get indices; unnamed
     nodes use their type.
  2. `EditorModifications`, recorded on drag end. Test with a simulated
     drag.
  3. The writer for `<scene>.patch.mms`, and the `patch_node` helper.
     Test: write, parse back, apply to a fresh build, and the transforms
     match.
  4. Loading the patch after the scene, and `--no-patch`.
  5. `--edit`, plus the Save patch and Clear changes buttons; delete recorded
     as `Removed`. Then try it on Radio Morning.

### Part C: approach C, source-edit-friendly transforms (after A)
Where a transform was written with literal numbers, say
`T.position(7.0, 0.0, 10.5)`, an editor move rewrites those numbers in the
script file itself. The parser decides most of this ahead of time.

- **Parser flag:** a component expression is *source-edit-friendly* when:
  - its `position`, `rotation` and `scale` calls (constructor or chained)
    have only numeric literal arguments (`Number`, or unary minus on one), and
  - it isn't inside a `for` or `while` body.

  The parser stores each argument's source location on those calls only
  (`arg_spans`, ignored by equality, as `StatementSpans` is). Today only
  statements carry spans (`crates/meow-meow-script/src/ast.rs`).
- **Runtime count:** the parser can't know how many times a function runs,
  and most of a map is built inside functions. So each friendly expression
  gets a counter of the live nodes it has spawned, bumped at spawn and
  dropped at removal. The side table `AuthoredTransforms` holds
  `component_id -> { source_id, file, method spans, expression id }`.
- **Editor, on drag end:**
  - **Rewrite the source** when the expression's count is 1 and the file's
    hash matches the one at load:
    - Write the new local TRS: translation as is, rotation converted from the
      quaternion to Euler angles in the engine's order, scale as is.
    - Format the numbers, keeping a trailing `.0`, and splice their bytes.
    - Shift the other stored spans in that file by the length change.
  - **Otherwise record it in the patch (Part B).** That covers a count above
    1, a changed file, a missing `position` call, and an expression that
    isn't friendly.
- The tree-walking evaluator runs scenes by default. The VM (`MMS_VM=1`)
  records no links until a later slice.
- **Slices:**
  1. The parser flag and `arg_spans`, with tests: spans cover exactly each
     argument's text, including `-1.5`; a loop body isn't friendly; a
     variable argument isn't friendly.
  2. The evaluator passes the expression id and spans through
     `MaterializedOperation`, and the spawn counter.
  3. The `AuthoredTransforms` side table, filled at CE spawn.
  4. The splice writer: number formatting, hash check, span shifting. Test:
     move twice and the file has both edits with formatting kept.
  5. The editor tries C on drag end, then falls back to A.
  6. The VM path.

## Constraints
- Recording happens only on drag end: no per-frame work, no allocations in
  the drag path.
- Saving is off the frame (or at least not on every tick). Check against the
  freeze bug.
- Collision follows moved nodes. Zones under a moved transform already do;
  baked meshes (CombineMesh, bake_vertex_ao) may need a rebake. Test
  moving a CombineMesh source.
