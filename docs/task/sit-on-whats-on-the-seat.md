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
- The pickup's driver seat takes a second player too: they sit in the driver's lap
  without the controls, and get them when the driver leaves. It still refuses
  while an NPC drives, who has no lap.

## Floating over the seat (from a playtest, not compiled or run yet)

Everyone sat one to two books too high on a bare seat. Three things in the code
add up to it; which mattered most is unconfirmed:

- The hips went at one height, 8 or 9 cm over the cushion. Now each rider's are
  their own thighs' thickness (0.2 of the thigh) above the cushion box's floor.
- Desktop: the mouse turned the head about the eyes, and the hips follow the
  head. Looking down raised them; looking aside leaned the spine 36 degrees and
  slid the hips 3 cm (Miku squirmed in the seat). A seated desktop head joint now
  stays over the hips and the view swings about it (`seated_mount` in
  `head_neck_body_constraint.rs`). A headset's head is left where it is.
- Sitting down puts the head, as it is at that moment, where an upright one goes.
  Leaning in to grab the seat and then straightening up lifted the hips. For the
  first 2 s the rider is taken down instead.

## Left

- A tilted item lifts by its whole box. Let-go items should settle flat on what's
  under them ([resting-held-objects-on-surfaces.md](resting-held-objects-on-surfaces.md)).
- With two players whoever is underneath doesn't react: no arms round, and their
  hands and head can pass through whoever is in their lap.
- Playtest, 2027-01-01: someone sat on the book and drove off, the book stayed
  behind and they dropped. It was attached to the truck only on the machine that
  let it go. Now it is on both
  ([attached objects](replicated-transforms.md#attached-objects-events-not-poses)),
  unbuilt. If it still happens, also alone, the cab's drop zone missed the book.
- One stack per seat, updated by events (agreed 2027-01-02, next). Now each rider
  has their own, and what's under them is looked at again every frame.
  - It exists while somebody sits there, and lists what's on the seat from the
    bottom up, riders included: book, A, B. Sitting down adds you on top.
  - Everything in it is carried by the vehicle: sitting down attaches what lies
    loose on the seat.
  - Something leaving it (grabbed, reparented, removed, got up) lets down whoever
    is above. Frames are only needed while easing down and for the first 2 s.
  - Every machine keeps the list and moves only its own rider. If two sit down at
    once, the host's order holds.
- Shared weapons let go in the cab attach on this machine only: the cab has no
  shared mount id, as the bed does.
- Items stay as they were let go, even in the air above the seat:
  [resting on surfaces](resting-held-objects-on-surfaces.md).
- Things that fall (bricks) count once they're Grabbable. Otherwise extend
  `Cushion::items`, the one place that says what can be on a seat.

## File sizes

`subway_car.mms` and `attachment_system.rs` are large. The train's seats went in
their own module; the stack should too, not in `attachment_system.rs`.
