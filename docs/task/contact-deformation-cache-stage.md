# Contact deformation cache stage

Date: 2026-12-10
Status: proposed. Epic: [tactile deformation](epic/tactile-deformation.md).
Depends on [compute-cached mesh deformation](compute-cached-mesh-deformation.md)
(done). It goes after [morph cache plumbing](morph-deformation-cache-plumbing.md)
in the pass if both land.

## Outcome

A third step in `mesh-deformation.comp`: base, then morphs, then skin, then
**contacts**. It moves the cached vertices of soft renderables out of contact
shapes and writes the cached position and normal that every pass already
reads.

## Inputs

Per soft renderable (a new `GpuSoftJob`, or fields on `GpuDeformationJob`):

- `softness_base`: the index of its per-vertex softness in a new storage
  buffer. Each value is 0–1 and stored as 8 bits (packed 4 per `u32`), so
  5,525 body vertices take about 5.5 KB. Where it comes from is in
  [softness masks](softness-masks-and-avatar-regions.md).
- `params`: depth, falloff, bulge and stretch limits (below).
- `contact_base`, `contact_count`: a slice of the contact buffer, capped at
  **8 contacts** per renderable.

`GpuContact`, in the mesh's local space (the CPU transforms world contacts
once per renderable per update; a few matrices):

| Field | Meaning |
| --- | --- |
| `kind` | sphere, capsule, or plane (a half-space with a radius of influence) |
| `a`, `b`, `radius` | centre(s) and radius; a plane uses `a` as a point and `b` as its normal |
| `depth` | how far it presses in now (eased, see Recovery). Negative means pull (stretch) |
| `pull_dir` | for a stretch: the drag direction |

## The displacement

For each vertex, take the skinned (or base) position `p`, normal `n` and
softness `s`. Skip the vertex if `s == 0`. Then, for each contact:

1. **Dent.** If `p` is inside the contact shape inflated by
   `min(depth, params.depth * s)`, push `p` to the inflated surface along the
   shape's outward normal there.
2. **Bulge.** In a ring outside the contact, at distances from 0 to
   `params.falloff` past the surface, push `p` outward along `n`. The amount
   is `bulge * pressed_volume_share * bump(distance / falloff)`, so roughly
   the volume taken by the dent reappears around it. It's an approximation,
   not exact volume conservation.
3. **Stretch.** For a negative depth, move `p` toward `pull_dir` by
   `|depth| * s * bump(distance / falloff)`. The total is limited by
   `params.stretch`.

Sum the contributions and clamp the total length to `params.depth * s`, then
to `params.stretch * s`.

**Normals:** tilt `n` by the gradient of the dent and bulge field, which is
analytic for spheres, capsules and planes. Neighbours aren't needed. That's
enough for toon shading; check rims and outlines
([toon outline and shared deformation](toon-outline-component-and-shared-deformation.md)).

Everything is stateless per frame: the result depends only on this frame's
contacts. No per-vertex history buffer.

## Recovery

Contacts are eased on the CPU:

- `depth` moves toward its target with `params.press_time` while the contact
  is pressing;
- after release it moves toward 0 with `params.recover_time`, and the contact
  is dropped below 0.5 mm.

The renderable stays dirty only while some contact's eased depth is still
changing. Foam recovers slowly and avatars quickly. Presets are in
[soft furnishing assets](soft-furnishing-assets.md).

## Static soft meshes

Non-skinned renderables opt in with a job that has `bones_count = 0`, so the
compute shader skips skinning. They need a deformation range and
`deformed_base` like skinned meshes. Until their first contact they keep
their static path, and they switch back after recovery. Check that the
switch doesn't break instanced batches. If it does, a soft mesh always reads
the cache (one dispatch, at the switch only).

## Primitives that must agree

A GLTF's primitives are separate renderables: Mitten's body skin, shorts,
top, shoes and hair. The CPU builds one contact list per **instance** and
gives it to every soft primitive. The shorts sit a few millimetres outside the
skin, so they are reached first and pushed by the same rule. The skin under
them gets pushed by the same amount, so it doesn't poke through as long as
the two primitives' softness agrees. That's why masks come from shared joint
tables (see the masks ticket).

## Budgets

- At most 8 contacts per renderable, and 64 soft renderables dirty per
  frame. Anything over that waits a frame (log once).
- No work for renderables without contacts. Gathering contacts on the CPU is
  in the sources ticket and is event-driven or ticked at 30 Hz, never a full
  scan.
- Profile marks: `deform.contacts.gather`, `deform.contacts.upload`, and the
  stage's GPU time from the existing deformation timing.

## MMS surface (proposed)

```mms
GLTF.new("assets/models/mitten.glb") {
    Soft.tissue().regions(mitten_soft_regions)   // preset + mask table
}
T { R.mesh(pillow_mesh) { Soft.stuffing() } }
// Test contact: a sphere that presses wherever it is.
T.position(0.0, 0.5, 0.0) { SoftContact.sphere(0.04) }
```

`Soft.custom({ depth, falloff, bulge, stretch, press_time, recover_time })`
builds any other preset.

## Validation

- Headless: a unit sphere mesh and a sphere contact give the expected dent
  depth and bulge sign, and the clamps hold. Softness 0 vertices don't move.
  The normals tilt toward the dent.
- A pillow and Mitten's thigh pressed by a test sphere on desktop and in XR:
  mirrors and both eyes match.
- `MITTENS_PROFILE=1`: zero stage dispatches with nothing touching. Record
  timings with 8 contacts on Mitten.
