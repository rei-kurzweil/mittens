# Damage a late joiner can see

Status: proposed 2026-12-31 from a two-player Line 1 playtest. Nothing built.
Builds on [replicated transforms](replicated-transforms.md).

## Problem

Hits are sent as they happen (`shared_impact.mms`: where, how hard) and each
machine cuts its own copy. Someone who joins later gets none of the earlier
ones: they see whole train walls where the others see holes, and bump into
walls the others walk through.

Two players connected from the start can differ too. An impact is a place in
the world, and a moving train isn't at exactly the same place on both machines.

## Approach

Send what is gone, not the hits that did it. In order of what it's worth:

1. **Whole things removed**: a wall section, a window or a fixture
   (`Destroyable.breakaway()`) that no longer exists. One bit each.
2. **Pieces of a wall removed**: a Destroyable box is cut into a fixed grid of
   cells, and a cell under `remove_below` of its volume is retired whole. Which
   cells are gone is one bit per cell. This is what makes an exploded wall look
   and collide the same.
3. **Marks on what's left** (dents, half-cut cells): not sent at first. A joiner
   sees those cells whole. Later, if it's missed: the last few cuts per cell, in
   the wall's own frame, replayed in order.

Steps 1 and 2 are small, stay the same size however many shots were fired, and
can be applied in any order or twice. Replaying every impact is none of those.

## What it needs

- **Names.** Both machines must mean the same wall. Component ids can't be
  sent. A Destroyable gets a written id within a `ReplicationScope`, for
  example car number plus the wall's place in the car's loop.
- **The same grid.** Cells are numbered from the wall's size and settings, so
  the message carries the cell count, and a mismatch is reported and ignored.
  Imported meshes have no grid: step 1 only.
- **Reading and setting it in the engine.** `DestroyableSystem` needs "which
  cells are gone" and "remove these cells", the second with no debris, sound or
  blast, on the same worker path as cuts so a badly damaged train doesn't stall
  the joiner's first seconds.
- **Who decides.** The host's state is the truth. It is sent once to a joiner,
  split over packets and acknowledged. Hits after that travel as they do now.
- **Ordering.** A hit that lands while the snapshot is on its way must not be
  lost: a cell gone on either side stays gone.
- **Repairs.** Anything that restores a wall counts up a generation number, so
  an old snapshot can't break it again.

Things other than walls already have their own state to send on join: turrets
(`subway_control_state`) do; trucks' wheels and engines need checking.

## Slices

1. Ids, and "gone" for whole sections and breakaway fixtures, sent on join.
   Line 1's train first.
2. Cells gone, per wall.
3. A slow check of both machines' bits while connected, to mend the differences
   the moving train causes.
4. Marks on remaining cells, only if missed.

## Checks

- Blow a hole in a car, then join: same hole, and both can walk through it.
- Join during a firefight: nothing is whole on one side and gone on the other
  once it's over.
- A snapshot applied twice changes nothing.
- Time to apply a heavily damaged train on the joiner, and its packet count.
