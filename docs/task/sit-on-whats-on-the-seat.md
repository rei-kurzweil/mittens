# Task: sit on whatever is on the seat

## Outcome

Sitting down puts you on top of whatever is on the seat: the cushion, a book,
or another player's lap. A taken seat is never refused, and two riders never
overlap. Demo: [seat_adjustment.mms](../../examples/seat_adjustment.mms), where
the green README.md on the pickup's seat lifts a small driver to the
windshield.

## Now

- The demo scene exists. The book (`props/readme_book.mms`) is a loose prop and
  returns its `width`, `thickness` and `length`, but sitting ignores it.
- `Mountable.seat(hips)` is a fixed transform; the rider's hips go exactly there
  (`seated_alignment` when mounting, `ik/upper_body/seated.rs` every frame).
- A seat knows its local rider only (`AttachmentSystem::rider_by_mountable`), so
  two players can take the same one and overlap.
- Pickups and subway cars (`trains/subway_seat_places.mms`) have seats.

## To decide

- **What counts as on the seat.** Likely a small box above the cushion: loose
  props resting in it, plus the thighs of anyone seated there.
- **Height.** The hips frame plus the top of that stack. Both places above need
  the same height, and peers must get it too: with the ride announcement, or
  worked out from the same stack on their side.
- **Order.** Whoever sat first is at the bottom. Two players sitting at the same
  moment need one order on both machines.
- **Change while seated.** Someone below standing up, or the book pulled out.
- **Riding along.** The book has to move with the truck, as cargo in the bed does.
- **Picking the book up again.** In reach of a seat, a grip mounts it even when
  the ray hits a loose prop first (`gesture_grip.rs`), so the book on the seat
  can't be taken back from there.
- **Dashboard and roof.** How high is too high.

## File sizes

`subway_car.mms` and `attachment_system.rs` are large. The train's seats went in
their own module; the stack should too, not in `attachment_system.rs`.
