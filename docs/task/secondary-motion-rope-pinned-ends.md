# Rope: spring chains pinned at both ends

Date: 2026-12-05

Status: proposed. First user: the security room's
[wired headset](security-room-wired-headset.md) cord, which must swing when
the headset is picked up (so secondary motion, not IK). Needs
[the secondary motion split](secondary-motion-system-split.md) first.

## Outcome

A skinned cord of many bones (about 16 for 1.5 m) hangs between two moving
things, the headset and its plug, sagging under gravity and swinging when
either end moves, and goes straight (not past its length) when they're
pulled apart.

## IK or secondary motion?

Both, in one step. The constraint (both ends held, each segment its length)
is what FABRIK solves: a backward pass from the far end, a forward pass from
the root. But IK is a stateless pose solve per frame; a rope also needs
momentum, gravity and drag carried between frames. So it runs inside the
spring chain's fixed step, as position-based dynamics:

1. The existing spring step: each tail from momentum (current - previous),
   drag, gravity (stiffness 0: a rope has no rest shape to return to).
2. Pin: the last tail is set to the pin target's world position.
3. Relax: `iterations` (default 4) FABRIK passes, backward from the pinned
   tail and forward from the root's head, restoring each segment's length.
4. Momentum comes for free next step: it is read from the corrected
   positions.

If the ends are further apart than the chain's length, the passes can't
satisfy both: the forward pass wins (the root end is authoritative), the
segments lie straight toward the pin and the last tail falls short of it.
`tension()` reports how far (below).

FABRIK's passes in `ik/` and the rope's are the same few lines; share a
helper if they fit without bending either's types.

## API (MMS)

```js
Armature.joints(cord_root).give_automatic_weights() {
    cord_mesh
    SecondaryMotion {
        SpringBone.from_root("[name='cord_joint_1']")
            .stiffness(0.0).drag_force(0.25).gravity(1.0, [0, -1, 0])
            .pin_end(plug_socket)        // a transform: the last tail follows it
            .pin_iterations(4)
    }
}
```

- `pin_end(target)`: a `ComponentRef` like `center`; resolved at binding,
  not per frame.
- `pin_iterations(n)`: 1 to 16.
- Sleep: a pinned chain whose ends and tails have moved less than about
  1 mm for half a second stops stepping (no solve, no joint writes) and
  wakes when either end moves more than that. Today's chains on avatars
  step every frame; sleeping is only for pinned chains, so they don't
  change.
- An MMS method or event for tension: `chain.tension()` (metres short of
  the pin), or a `RopeTaut` event when it crosses a threshold, so the cord
  can pull the plug out (the headset ticket's slice 6).

## Where the code goes

- `SpringBoneComponent`: `pin_end: Option<ComponentRef>`,
  `pin_iterations: u32`, builder methods, `to_mms_ast`.
- Binding resolves the pin to a transform id (`BoundChain`).
- `secondary_motion_rope.rs`: the pin and relax passes, called from
  `simulate_step` after the per-joint loop when the chain has a pin.
- Collisions (when enabled) run after relaxing, as today after the length
  constraint; with a pin a contact may stretch a segment slightly, which is
  acceptable for a cord.
- Rotations: `apply_rotations` already turns tail directions into local
  rotations, so the skinned mesh follows. Twist about the cord is undefined
  (shortest arc); fine for a round cord.

## Performance

- Per pinned chain per fixed step: `iterations × 2 × bones` vector
  normalisations; 16 bones, 4 iterations is about 128, negligible.
- No allocation: positions in the chain's existing tail buffers.
- Asleep (hanging on the hook, or in a socket with nobody moving): no cost
  beyond one distance check per end per frame.
- Measure the security room with the cord asleep and swinging; record in
  this ticket.

## Slices

1. **Pin and relax** with tests: a chain pinned at both ends at rest hangs
   below the straight line between them (sag), every segment its length
   within 1 mm; ends further apart than the length: straight, last tail
   short by the difference, `tension()` equal to it; moving the pin swings
   the chain (momentum); zero pin iterations leaves today's behaviour; a
   settled chain sleeps and wakes when an end moves.
2. **MMS builders and tension** (`pin_end`, `pin_iterations`, `tension()`),
   documentation in the secondary motion spec.
3. **Device check** with the cord (headset ticket slice 5).

## Open questions

- Should the pinned end also get a rotation (the plug's direction) for the
  last bone, so the cord leaves the plug straight?
- Collisions with the desk and floor: are world colliders enough, or does
  the cord need a floor plane only?
