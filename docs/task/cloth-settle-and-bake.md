# Cloth that settles and bakes into a mesh

Date: 2026-12-10
Status: proposed. Epic: [tactile deformation](epic/tactile-deformation.md).
First users: the [puppy room](puppy-room-scene.md)'s sheer drapes (the
windows, and the canopy over the kennel) and the bed's blanket.

## Outcome

Fabric is authored as a flat sheet with pins and colliders. It's simulated
until it settles, then baked into an ordinary static mesh. At runtime it
costs what any mesh costs, with no simulation. Live cloth (drapes that sway
when walked through) is a later, separate question.

## Simulation

Position-based dynamics on a grid of particles, the same scheme as the
[rope](secondary-motion-rope-pinned-ends.md) but in 2D:

- **Constraints:** structural (grid neighbours), shear (diagonals), and
  bending (two apart, weak), each with a stiffness. Solved with about 8–16
  iterations per step.
- **Pins:** particles fixed to points.
  - Window drapes: pinned along a curtain rod, gathered so the pin spacing is
    shorter than the cloth's width, which gives the folds.
  - The kennel canopy: pinned to a crown ring above the kennel and falling
    out and over it.
- **Collisions:** spheres, capsules, boxes and planes:
  - the bed's mattress and pillows' proxies under the blanket;
  - the kennel's roof and walls under the canopy;
  - the floor.

  The cloth keeps a thickness of 2–5 mm.
- **Settling:** gravity plus damping. It stops when the largest particle
  speed stays under 1 mm/s for 0.5 s, or after a step cap.
- A deterministic seed and a fixed step, so the same inputs give the same
  mesh.

## Baking

- Triangulate the grid. Normals come from the settled positions. UVs are the
  flat sheet's, so lace and fabric textures follow the folds.
- **When:**
  - an offline bake command writes `assets/models/generated/<name>.<hash>.glb`,
    keyed by a hash of the inputs (size, spacing, pins, colliders and
    stiffness). The scene loads the baked file when the hash matches;
  - otherwise (in development) it settles at load, logs how long that took,
    and offers to write the bake.

  Settling at load is fine on desktop for a few small sheets. It must not run
  on device.
- Baked cloth can be **soft** too: the blanket becomes a static soft mesh
  (`Soft.cloth_over(...)`), which the [cache stage](contact-deformation-cache-stage.md)
  dents where someone lies on it.

## Sheer fabric

- The drapes are thin and translucent. They're single-layer transparency
  ([the contract](single-layer-transparency-depth-write-contract.md)) with a
  low alpha and a soft backlight term, so window glow shows through. It's
  double-sided. Where two layers of a drape overlap, the order is static,
  since baked folds don't move, so sort them once at bake time.
- Lace at the hem: the cutout strip from
  [soft furnishing assets](soft-furnishing-assets.md).

## Proposed shape

- Rust: `cloth_bake` (the solver plus the `.glb` writer), unit-tested
  headless.
- MMS:

  ```mms
  ClothBake.sheet({ width, height, spacing, pins, colliders, stiffness })
  ```

  It returns a mesh component, from the baked file or settled at load.

## Validation

- Headless: a pinned square sheet over a sphere settles in under N steps, and
  no particle ends inside a collider. Segment lengths stay within 3% of rest.
  The same inputs give the same hash and the same vertices.
- In the room: the drapes hang with folds from the rods, the canopy rests on
  the kennel and the blanket follows the mattress and the pillows' shapes.
- Load time is logged with and without the bake.
