# Task: sit on whatever is on the seat

## Outcome

Sitting down puts you on top of whatever is on the seat: the cushion, a book,
or another player's lap. A taken seat is never refused, and two riders never
overlap. Demo: [seat_adjustment.mms](../../examples/seat_adjustment.mms), where
the green README.md on the pickup's seat lifts a small driver to the
windshield.

## Built (slice 1, not compiled or run yet)

- `Mountable.cushion(zone)`: a box over the seat, its floor on the cushion, its
  height the most anyone is lifted. Both front seats of the pickup have one.
- `seat_stack.rs`, called by `AttachmentSystem` once per frame: as someone sits,
  the highest Grabbable in the box sets their lift. Nothing is listed by kind.
  Worn, held and hinged things don't count. Later additions don't lift; what's
  taken away lets them down.
- The lift moves the rider and, as `avatar.seat_lift`, their hips. Peers get it
  with the ride announcement.
- The pickup's cab catches whatever is let go in it (`pickup_cab_cargo_zone`, one
  box for seats, dash and floor), as the bed does. Drop zones are read only when
  something is let go, so unused ones cost nothing per frame.
- A grip on a loose item in front of a seat takes it instead of sitting down.
- Every subway seat has a cushion box too. Its grip boxes are now the cushion
  and the backrest: the old one filled the space over the cushion, so anything
  lying there couldn't be reached. Line 1 has the book on a stand by the train's
  ammo cabinet ([train_readme.mms](../../assets/components/ttc/train_readme.mms)),
  shared as the train's guns are.

## Slice 2: laps

- A seat knows its local rider only (`AttachmentSystem::rider_by_mountable`), so
  two players can take the same one and overlap. Look for avatars whose `seat`
  is this one, local or a peer's.
- Lift by their lift plus their thighs' thickness, and move forward so the
  torsos don't overlap (about 20 cm; measure it too).
- **Thigh thickness from the mesh.** Nothing measures limbs today.
  `gltf_height.rs` already walks a model's skinned vertices at load, and meshes
  keep their joints and weights. Take the vertices weighted mostly to a thigh
  bone, and their distance from the hip-to-knee line; a high percentile is the
  thickness. Once per model, kept with it. Skirts and other parts with bones of
  their own fall out by weight; clothes weighted to the thigh count, as they
  should.
- Whoever sat first is at the bottom; the host settles ties.

## Left

- Between two players, a book on a moving truck is still sent as a world pose, so
  it trails on the other screen, and could let a rider down at speed. Fixed by
  [attach events](replicated-transforms.md#attached-objects-events-not-poses).
- Shared weapons let go in the cab attach on this machine only: the cab has no
  shared mount id, as the bed does.
- Items stay as they were let go, even in the air above the seat:
  [resting on surfaces](resting-held-objects-on-surfaces.md).
- Things that fall (bricks) count once they're Grabbable. Otherwise extend
  `Cushion::items`, the one place that says what can be on a seat.

## File sizes

`subway_car.mms` and `attachment_system.rs` are large. The train's seats went in
their own module; the stack should too, not in `attachment_system.rs`.
