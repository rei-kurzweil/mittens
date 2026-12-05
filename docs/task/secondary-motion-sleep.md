# Secondary motion sleeps per chain once nothing drives it

Date: 2026-12-05

Status: proposed. Needed by [rope pins](secondary-motion-rope-pinned-ends.md)
(the security room's headset cord); useful for every spring chain.

## Outcome

A spring chain (a branch: hair strand, tail, cord) keeps simulating while
anything drives it and until its own swing has died down, then stops costing
anything: no steps, no joint writes, no transform propagation, no re-skinning
for it. It wakes the frame a driver moves, continuing from the pose it slept
in (no pop).

## Today

- `ReturnToRestWhenStill` (child of a `SpringBone`,
  `secondary_motion_constraint_system.rs`): measures the chain's anchor
  (linear speed plus angular speed at 10 cm, smoothed over 0.1 s). Still
  below `motion_threshold` (0.02 m/s) for `still_for` (0.4 s), the chain's
  rest weight blends to 1 in 0.25 s: it is drawn at its **imported rest
  pose** and stops stepping (`state.parked`). Motion above 1.5x the
  threshold wakes it.
- Gaps:
  1. **Wrong pose to stop in** for anything whose rest pose isn't how it
     hangs: a cord built in a U would snap back to the U.
  2. **Cuts swings short:** only the anchor is measured. When the anchor
     stops while the chain is still swinging, the swing is blended out 0.4 s
     later.
  3. **Parked isn't free:** with rest weight 1, `tick_with_collisions` still
     calls `apply_rotations` (writes every joint's local rotation) and pushes
     the chain's root into the dirty roots every frame, so transform
     propagation and skinning run for a chain that isn't moving.
  4. Only the anchor drives it; a pinned chain has a second driver (its pin
     target).

## Design

A sleep mode on `ReturnToRestWhenStill` (or a sibling `SleepWhenSettled`;
one component, one system, with a mode):

```js
SpringBone.from_root(...) {
    ReturnToRestWhenStill.sleep().motion_threshold(0.02).still_for(0.4)
}
```

- **Drivers:** the anchor (the chain root's parent: carries all primary
  motion, i.e. animation, locomotion, being held) and, for a pinned chain,
  the pin target. Measured as today (one world pose read per driver per
  frame).
- **Settled:** every driver still for `still_for`, **and** the chain's own
  motion has died down: the largest tail movement per fixed step below
  `settle_epsilon` (default 0.5 mm) for `still_for`. The second test is
  what keeps it warm through the end of a swing.
- **Asleep:** stop stepping, and also stop `apply_rotations` and the dirty
  root push. The joints keep the local transforms last written, i.e. the
  simulated pose it settled in (no blend to rest). Tails and momentum are
  left as they were.
- **Wake:** any driver's smoothed speed above 1.5x the threshold, or the
  chain reset or reconfigured. On wake, `reset_state` rebases tails to the
  current (slept) pose with zero momentum, which equals the pose it slept
  in, so nothing pops.
- **Rest mode unchanged:** `ReturnToRestWhenStill` without `.sleep()`
  still blends to rest; but gap 3 is fixed for it too: once fully at rest
  (weight 1 and the rest pose written once) it skips writes and dirty
  marking until its weight changes.

Per chain, so each branch of an avatar's hair sleeps on its own; a chain
whose anchor shares a moving parent with others wakes with them, since
they share the driver.

## Performance

- Asleep: one or two world pose reads and a smoothed-speed update per
  chain per frame; no joint writes, no transform propagation, no skinning
  work from it.
- The settle test adds one max over the chain's tail deltas per step, from
  buffers the step already holds.
- Measure: a standing Mitten (hair, tail, skirt chains) with and without
  sleep, and the security room with the cord on its hook; record frame
  times here.

## Slices

1. **Parked chains stop writing** (gap 3, rest mode): skip
   `apply_rotations` and the dirty push once at rest. *Test:* a parked
   chain's joints receive no writes after the first frame at rest; a wake
   resumes them.
2. **Sleep mode:** settle on drivers and the chain's own motion, freeze in
   the simulated pose, wake on a driver. *Tests:* a swinging chain whose
   anchor stops keeps swinging until it settles; asleep it writes nothing;
   moving the anchor wakes it with no pose jump.
3. **Pin target as a second driver** (with the rope ticket).
4. **Opt the avatars in** where it looks right (hair and tails), after a
   device check that sleeping while standing still doesn't look frozen
   (breathing and idle animation move the anchor, so they keep it awake).

## Open questions

- `settle_epsilon` and `still_for` defaults for a cord versus hair.
- Should idle animation (breathing) count as driving? It does by the anchor
  measure; that keeps hair warm on an idle avatar, which may be what we
  want, or a threshold above breathing.
