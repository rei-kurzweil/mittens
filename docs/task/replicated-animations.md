# Replicated animations

Status: proposed 2027-01-01, nothing built. After
[attached objects](replicated-transforms.md#attached-objects-events-not-poses).

Seen: with two players in the garage (`examples/seat_adjustment.mms`), the red
lights along the pit blink out of step.

## Why

`ship_light.mms` blinks every light off one looping `Animation`. It starts when
that machine builds the garage, and `AnimationSystem` times it by that machine's
own clock. Nothing about animations is sent.

## What to send

Only animations that ask for it are shared; the rest stay local and cost nothing.

Not keyframes, and not the lights. An animation's place follows from when it
started, so these are sent, each once, repeated until acknowledged, and to
whoever joins later:

| Sent | Carries |
| --- | --- |
| playing or looping | which animation, and when it started, in shared time |
| paused | which animation, and where in it |

Which animation is a scene-written id, as for `Replicated`; component ids differ
between machines. Who may start or stop it follows the same ownership rules.

## Shared time first

There is none yet: the session measures no round trip. The client asks the host's
time now and then, takes half the round trip as the delay, and trusts the
quickest replies most. That gives each machine the host's time, to within half of
how uneven the two directions are. Corrections are eased in, so that no
animation jumps or runs backwards.

Start times are in seconds: a scene's BPM can differ or change.

## Loops need no delay

The peer works out where the loop is now from its start time. However late the
message is, both machines then show the same moment. For scenery that always
runs, such as the pit lights, even the message could go: a loop that takes its
phase from shared time is in step by itself.

## Toggled by a script or a player: a short delay

Shared time alone isn't enough when something is started or stopped at a moment
nobody knew of beforehand: the peer can't show it before hearing of it. So a
shared animation's play, loop and pause are set a little ahead, by at least the
one-way delay and with a cap (say 150 ms), and both machines wait for that
moment. A message later than that joins partway in.

An animation can opt out of the wait and start at once here, with the peer
joining partway in: for what a player does with their own hands, where a delay
would be felt.

A peer's body is itself shown slightly late, by the motion blend. An animation
tied to a hand should match the shown hand, not shared time.

## To watch

- Joining partway in runs the keyframes already passed, in order. That's right
  for ones that set something, wrong for sounds and for ones that spawn things.
- A keyframe that moves a `Replicated` transform would be sent twice: as the
  animation and as poses. Only one may drive it.
- Nothing is sent or computed for an animation nobody shares.

## Order

1. Shared time in the session, with tests for uneven and lost replies.
2. Loops taking their phase from it; the pit lights. Test: two windows blink
   together, also when one joins late.
3. Playing, looping and paused as events.
4. The short delay for toggles, and opting out of it.
