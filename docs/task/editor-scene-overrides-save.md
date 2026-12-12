# Editor saves: tests for the world save, and a scene overrides file for gizmo edits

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

### Part B: a scene overrides file (the workflow for script-built maps)
Don't write the generated tree back. Record what the gizmo changed, and
reapply it after the script builds the scene.

- **Edit log:** on `on_drag_end`, the gizmo system records
  `{ path, position, rotation_quat, scale }` for the dragged node, the final
  local TRS, in an `EditorOverrides` resource. The latest value per path wins.
- **Node path:** a stable key built from names, `name[i]` for the i-th sibling
  with that name, or `Kind#i` for unnamed nodes, e.g.
  `radio_tower_exterior/radio_tower_passage[2]`. It relies on the script
  building the same tree in the same order each run, which holds for these
  maps; a seeded `noise()` helps.
  - Warn when a path doesn't resolve on load, and keep the entry so it isn't
    silently dropped.
  - Name the things you plan to move. Unnamed `T.position` wrappers make
    fragile keys, so give platforms and decks a `name`.
- **File:** the scene's own `.overrides.mms` beside it. For example,
  `examples/radio-morning.overrides.mms`:
  ```
  // Editor overrides for radio-morning.mms (local TRS by node path).
  Overrides.set("radio_tower_exterior/radio_tower_passage[2]", {
      position = [18.0, 0.0, 1.5] rotation_quat = [0.0, 0.0, 0.0, 1.0] scale = [1.0, 1.0, 1.0] })
  ```
  Plain MMS calls keep it diffable and hand-editable. A save rewrites the
  whole file from the resource.
- **Apply:** the loader runs the scene script, then the overrides file if it
  exists. `Overrides.set` resolves the path and writes the transform. Paths
  that resolve later (nodes built in `on_load`, or room views) are retried
  when the subtree registers, then dropped with a warning after a timeout.
- **Editing a scene without wrapping it:** a `--edit` CLI flag (or
  `MITTENS_EDIT=1`) mounts the editor UI over any loaded scene, as `ED`
  does, so `radio-morning.mms` needs no source change to edit.
- **Saving:** a world panel "Save overrides" button, and a REPL command,
  `overrides save`, write `<scene>.overrides.mms`. The existing Save stays
  for hand-built `ED` scenes.
- **Folding into source (later):** a tool reports each override next to the
  call that built the node. That needs source spans on components, so it is
  out of scope here; the overrides file is the minimum.

### Slices
1. Part A tests 1 to 3, and fix the `BackgroundColor` overlay leak.
2. Part A tests 4 to 7: unsupported kinds skip with a warning, and one bad
   node no longer aborts the save.
3. The node path function, with tests: a path resolves to the same node
   across two builds of a loop-built scene; repeated names get indices.
4. The edit log on `on_drag_end`, the `Overrides` script API, and the
   overrides file writer and loader. Test: drag (simulated), save, load the
   scene fresh, and the transform matches.
5. The `--edit` mount and the "Save overrides" button, then try it on Radio
   Morning: move the halt or a ring block, save, restart.
6. Later: override other fields (color, set_rendered) and an undo stack on
   the same log.

## Constraints
- Recording happens only on drag end: no per-frame work, no allocations in
  the drag path.
- Saving is off the frame (or at least not on every tick). Check against the
  freeze bug.
- Collision follows moved nodes. Zones under a moved transform already do;
  baked meshes (CombineMesh, bake_vertex_ao) may need a rebake. Test
  moving a CombineMesh source.
