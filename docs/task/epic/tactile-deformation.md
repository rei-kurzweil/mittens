# Tactile deformation: squishable avatars, furniture and plush

Date: 2026-12-10
Status: proposed epic. Nothing built.

## Outcome

Soft things give way when something presses on them, and spring back after:

- avatars where a hand, a controller or another avatar touches them;
- avatars against surfaces, such as Mitten sitting down and her shorts and
  thighs flattening on the seat;
- furniture foam, pillows, blankets and stuffed animals.

Displaced volume bulges out around the contact instead of vanishing. Pressing
into a soft region lets the body move a little closer to the surface, up to
that region's squish depth. Grabbing with a hand or controller can pull a
soft surface (stretch) as well as push it, and so can clicking and dragging
on desktop.

It's opt-in per renderable and per region. Nothing deforms unless the scene
asks for it. Hands, feet, the head and the face barely give. Thighs,
buttocks, hips and upper arms give the most.

Hair keeps its secondary motion, but it can be grabbed, locally and in
multiplayer ([contact sources](../contact-deformation-sources.md)).

## Shape of the solution

Skinning and morphs already run in a compute pass that writes a cached
deformed vertex buffer. Every graphics pass and both XR eyes read that buffer
through one lightweight vertex shader
([compute-cached mesh deformation](../compute-cached-mesh-deformation.md),
[its epic](gpu-cached-deformation-and-morph-targets.md)).

So contact deformation is **one more stage in that compute pass**, after
skinning. The answers to the opening questions:

- **No new vertex shader.** Graphics already reads the cached position and
  normal, so whatever the compute stage writes is what gets drawn.
- **No new graphics vertex attributes.** The per-vertex softness is an input
  of the compute stage only, a storage buffer beside the skin weights. The
  cached vertex layout (position plus packed normal) stays the same.
- **No new `MaterialBase`.** Deformation is independent of shading. A new
  base would mean forking every material family (anime surface, MToon,
  cutout, glow) into a soft variant. Any material on a soft mesh just works.
- **Static meshes need one change.** Pillows, foam and plush don't use the
  cache today. A soft static mesh gets a deformation job with no bones: the
  base vertices go through the contact stage only.
- **Cost only while touched.** The stage runs for a renderable only while it
  has a contact or is still springing back. That is the same dirty-job rule
  skinning uses. With nothing touching, there are no dispatches and no
  uploads.

## Tickets

| Ticket | What |
| --- | --- |
| [Contact deformation cache stage](../contact-deformation-cache-stage.md) | The compute stage: contact shapes, dent, bulge, stretch, normals, recovery, budgets |
| [Softness masks and avatar regions](../softness-masks-and-avatar-regions.md) | Which vertices give and how much: joint tables, bone-local filters, painted `_SOFTNESS`; the Mitten audit |
| [Contact deformation sources](../contact-deformation-sources.md) | Where contacts come from: colliders, hands and controllers, desktop drag, sitting, the physics allowance, hair grabs, multiplayer |
| [Soft furnishing assets](../soft-furnishing-assets.md) | Pillows, blankets with lace, plush, foam: meshes dense enough to dent, with parameter presets |
| [Cloth settle and bake](../cloth-settle-and-bake.md) | Sheer drapes and blankets that settle once and bake into a mesh |
| [Puppy room](../puppy-room-scene.md) | The demo scene that exercises all of it, built up slowly |
| [Puppy room window glow](../puppy-room-window-glow.md) | Layered Gaussian glow at the windows and the pink and gold view beyond |

## Order

1. The cache stage with a single test contact (a sphere you can move) on a
   static pillow, then on Mitten's thigh. No physics, desktop and XR.
2. Softness masks: the Mitten joint table, then the painted attribute for a
   custom model.
3. Sources: hands and controllers, then the seat and floor (sitting), then
   desktop drag, then multiplayer.
4. Assets and the room, in parallel with 1–3; the room starts rigid.
5. The physics allowance (moving closer by the squish depth), last, since it
   changes collision response.

## Constraints

- Desktop renderer first. The Android renderer (`android/`) supports only
  generic custom materials. Adding a deformation stage there is its own
  explicit scope change (AGENTS.md).
- Keep batching: soft renderables stay in their instanced batches, because
  they read `deformed_base` like skinned ones.
- Measure with `MITTENS_PROFILE=1`. Per-frame cost with nothing touched must
  be zero. Report dispatch count and time with two hands on one avatar, and
  sitting.
- Instrument from the start with Profile marks, for contact gathering and the
  stage dispatch.

## Open questions

- Does stretch, pulling a grabbed surface outward, belong in the same stage
  as the dent? It's proposed in the cache stage ticket as a negative-depth
  contact.
- Is a contact's recovery smoothed on the CPU per contact (proposed, so there
  is no per-vertex state), or per vertex on the GPU (better for many
  overlapping touches)?
- Are self-contacts in scope, such as thighs pressing together when seated?
  They would need the avatar's own proxies as sources. Proposed: later.
