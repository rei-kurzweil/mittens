# Resting held objects on surfaces

Status: proposed, nothing built.

A held object should not pass through a table or a seat. Lowered at an angle,
its low edge stops at the surface while the rest keeps coming down, so it turns
until it lies flush. Let go there, it stays. First object: the garage's
README.md book (`examples/seat_adjustment.mms`).

## What exists

| Piece | Use here |
| --- | --- |
| `GrabbableSystem` | Has the held object and the pose the hand wants. No collision. |
| `StaticContactSystem` | Moves a body out of static surfaces by translation only, for upright capsules, spheres and axis-aligned boxes. Nothing turns. |
| `CollidableBvh` (`support_index`) | Finds nearby static surfaces, including those in a vehicle's collision context. Reusable as it is. |
| `box_sweep.rs` | Exact sweep of a rotated box against rotated boxes, without rotation of its own and not against triangle meshes. Stops a fast hand from going through a thin top. |
| `particle_constraint_solver.rs` | Ragdolls' rigid clusters: points move apart, then a rotation is fitted to them. That fit is the turning wanted here; its only surface is a flat floor. |
| `paint_placement.rs` | The editor's placing: aligns an asset's +Z to a surface normal at once. A snap, without collision or a hand. Not reused, except perhaps as a preview. |

## Proposal

A separate held-contact step, called by `GrabbableSystem` after it has the
hand's pose and before that is written. Not in `StaticContactSystem`: its
bodies are upright and never turn, and its loop is hot.

1. The object's box is an authored `Zone.cube`, else its measured bounds.
2. Sweep the box from last frame's pose to the wanted one, so it stops at a
   thin surface rather than behind it.
3. Push each corner out of the surfaces nearby, along the surface's normal.
4. Fit a rigid pose to the corrected corners and repeat a few times. One low
   corner turns the box; four lie flat.
5. Show that pose. The hand's own pose is kept, so lifting restores the angle.

Corners alone miss a table edge or a post under the middle of a face; also test
the surface's corners against the box.

- On release it keeps the solved pose. A nearly flush object (say within 10
  degrees) settles flat; one let go in the air hangs there, as now. Falling is a
  later step and needs a moving body.
- On a vehicle it has to become the vehicle's child, or the truck drives out
  from under it. The bed's drop zone does this for the bed.
- Shared objects: the owner solves and the others see the result, since only
  the pose is sent.
- Opt in per object at first. Tools (guns, rockets) are held close to bodies and
  would catch on things.
- Hand poses: the hand stays with the controller while the object stops, as the
  avatar's hand grips an object it can no longer reach. Release past some
  distance, or let the hand follow the object.

Cost only while something is held: one neighbourhood query and a few iterations
per held object per frame. No allocation per frame; add a profile mark.

## Surfaces that are missing

The garage's benches and rolling table are solid. The pickup's seats are not:
they are part of the painted body, and only the doors, roof, bed and wheel wells
have colliders. They need two boxes each (cushion and back). `RaycastContext`
and seated riders must keep working with them.

## Order

1. The solver alone with tests: tilted book on a flat top, over an edge, in a
   corner, under a fast hand, and no drift at rest.
2. Hooked into grabbing, for the book on the garage's table and benches.
3. Seat colliders, and staying on a moving truck.
4. Sitting on it: [what's on the seat](sit-on-whats-on-the-seat.md).
