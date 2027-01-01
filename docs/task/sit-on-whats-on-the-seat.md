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

## Laps (slice 2, first draft, not compiled or run yet)

- Sitting down in a seat someone is in puts you in their lap. `Sitters` in
  `seat_stack.rs` asks which avatars have this `seat`, a peer's copy included;
  nothing is tested for overlap. It needs a cushion box, like items do.
- Up: their lift plus both thighs' thickness, hip joint to hip joint. Forward:
  half their thigh, about a torso's depth. So laps stack, and a book under the
  first counts. The cushion box's height still caps the lift.
- **Thickness is 0.2 of the thigh bone's length**, which the torso rig already
  measures (`AvatarControl.thigh_length`). Measured bone to skin: Mitten 7.8 cm
  (0.19), pc-rei 8.6 (0.20), Lumae 8.9 (0.20). All three are VRoid bodies; check
  Miku, Flandre and the succubus, and add a per-avatar override if they're off.
  Scanning vertices was worse: pc-rei's hoodie hem is weighted to the thighs and
  gave 13.9 cm.
- When whoever is underneath gets up, you come down onto the seat.
- Two players sitting at once both find the seat empty. Once each hears of the
  other, the client moves onto the host's lap.
- `forward` goes to peers with the lift: `probe.seat_forward()`, the ride
  announcement, and `avatar.sit_on(vehicle, seat, lift, forward)`.
- The pickup's driver seat still refuses a second player while it's driven, so
  laps are for its passenger seat and the train.

## Left

- With two players whoever is underneath doesn't react: no arms round, and their
  hands and head can pass through whoever is in their lap.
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
