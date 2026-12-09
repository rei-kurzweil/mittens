# Scriptable geometry bake passes in MMS

Status: first slice implemented for axis-aligned box shells and vertex AO.

Move the box shell and vertex AO calculations from the
[Radio Tower station shell](../../assets/components/radio_tower_station_shell.mms)
into two reusable native operations. MMS supplies ordinary tables and calls
each pass when it needs it. Radio Tower is the first caller. A two-box scene
validates that the calls also work outside the station.

## Proposed MMS calls

Start with one `Geometry` namespace. Each method is a host call that queues
one operation and returns promptly. The caller supplies an existing scene
component to own the output and receive completion events. Keep intermediate
geometry in Rust. MMS passes the owner between calls and uses its existing
events and control flow to decide whether to run the second pass.

| Host call | Inputs | Result owned by the scene component |
| --- | --- | --- |
| `Geometry.box_shell(owner, options)` | Axis-aligned boxes in owner-local coordinates, optional rectangular openings, and surface bindings. | Exposed panels grouped by surface, coarse collision panels, and metadata locating the joins. |
| `Geometry.bake_vertex_ao(owner, options)` | The completed shell, a fade width in metres, and the destination vertex channel. | A replacement render mesh per surface with support edges and a baked AO scalar at each vertex. |

Proposed syntax using the existing `DataEvent` mechanism. The option and
event names can be adjusted to fit the runtime binding conventions.

```mms
let shell = T { name = "station_shell" }
shell
on(shell, "DataEvent", fn(event) {
    if event == "BoxShellReady" {
        Geometry.bake_vertex_ao(shell, { width = 1.1 channel = "uv_x" })
    }
})
Geometry.box_shell(shell, {
    boxes = room_boxes
    openings = rail_openings
    surfaces = surface_bindings
})
```

Use a named host API binding such as the existing
[`Physics` namespace](../../src/scripting/physics_api.rs). A script can stop
after the shell pass or request AO later on the completed shell. It can use
normal scene components to attach, hide, or remove the result. Each pass
sends a completion event, with error status through the same event path.

## Box shell

- A box supplies `min`, `max`, and six `faces` surface tags in −X, +X, −Y,
  +Y, −Z, +Z order. Optional `backs` in the same order provide the tag for
  each inward-facing panel. Openings provide `axis` (0, 1, or 2), `plane`,
  and `rect` (`[a_min, a_max, b_min, b_max]` on the next two cyclic axes).
  A surface binding can supply `material`, `texture`, `color`, `collision`,
  and `uv_x`. Collision is enabled by default and `uv_x` reserves that
  channel for baked AO.
- Clip covered face areas and resolve coplanar overlaps deterministically.
  Keep the portals open and retain the exposed panels' winding, normals, and
  surface tags. Support a rotated scene parent by baking in owner-local space.
- Keep projected contact bounds and protrusion depth for the AO pass. Emit
  render groups by surface, including a group that Radio Tower can hide when
  the pool loads. Build collision from the coarse panels so collision follows
  the shell and openings at the original resolution.

## Vertex AO

- Consume the shell's join metadata. Split exposed panels at the contact,
  halfway through the fade, and at its outer limit. Sample the rounded
  distance falloff per vertex. With the station's 1.1 m width, the support
  edges are at 0.55 m and 1.1 m. Preserve the existing weaker response to
  shallow protrusions and use the strongest contribution at each vertex.
- First output target is explicitly selected `uv_x` for materials with a
  spare UV channel. Radio Tower's tile and grass shaders already read it and
  use world position for their textures. Require surface bindings to reserve
  the channel explicitly, and report an error for a group without that
  reservation. A dedicated AO attribute and baked RGB lighting are follow-ups
  to the mesh attribute contract.
- Publish the shaded result in the original surface groups. Keep the AO
  subdivisions out of collision and keep the pass independent of the
  [texture-atlas AO baker](ambient-occlusion-baking.md).

## Scheduling and ownership

Snapshot the inputs and queue work off the render thread. Publish each
completed result on the owning component. Keep its current visual and
collision on failure. Discard stale results when a newer bake supersedes them
or when the owner is removed. The authored MMS scene remains the source of
truth. The derived meshes belong to the runtime and can be rebuilt on load.

Each pass runs at construction or explicit rebuild. Preserve the station's
three shell batches and keep bake work out of the per-frame render path.
Reuse the geometry worker infrastructure where practical. A future
[general CSG binding](mesh-csg-operations.md) can produce geometry for a
later pass through the same internal boundary. Finding concave joins on an
arbitrary triangle mesh belongs to that later slice.

## Validation

- Invoke the shell pass alone, then invoke both passes in sequence using
  completion events. Check stable surface tags, deterministic output, and
  correct normals. Exercise invalid bounds, a stale result, and removal of
  an owner while its bake is pending.
- Validate two overlapping boxes with a rectangular opening. Check that
  covered faces disappear, the opening remains traversable, and all four
  corner samples survive the final mesh upload. Compare collision before
  and after the AO pass.
- Switch Radio Tower to the calls. Verify both rail openings, room
  transitions, the hidden pool facade, and the shaded corners on desktop
  and in XR. Compare load time, bake worker time, triangle count, shell
  draw count, and headset frame time against the MMS implementation.
