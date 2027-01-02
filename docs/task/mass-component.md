# A Mass component

Proposed 2027-01-02. Nothing built.

## Why

`Pushable.mass` and `Blastable.mass` are separate numbers for the same thing:
the garage's cart (`rolling_cart.mms`) has 2.0 for one and 1.2 for the other.
Neither is a weight, and what does the pushing has none, so a player and a truck
at the same speed push the cart equally hard.

## Shape

```
Velocity {
    T { ... }
    Gravity {}
    Mass.kg(40.0) {}
    Pushable {}
    Blastable.spin(0.5) {}
}
```

- A `Mass` belongs to the nearest `Velocity` above it. A body can have several,
  which add up; a mass is never moved by two. An inner `Velocity` is a boundary,
  as for `Gravity`.
- So a load counts by being attached: the book on the cart, cargo in a truck's
  bed. First version: only a `Mass` directly under the `Velocity`. Adding up what
  is below it comes later, worked out when something is attached or taken off and
  never by searching each frame. Seated riders aren't under the truck in the tree
  and need adding separately.
- `Pushable` and `Blastable` lose `mass` and only say what a body reacts to.
  A body without a `Mass` needs a default that keeps today's behaviour.
- Avatars get one from their height, which a script can override.

## Pushing

Today (`static_contact_push.rs`): contact passes add up how far a body's static
zones pushed others out, and once a frame the body gains that distance over the
frame time, divided by `Pushable.mass`, as speed.

- The pushed body gains `pusher / (pusher + pushed)` of the speed difference, so
  the push has to remember who pushed, not only how far.
- The pusher loses the rest. Today a truck loses all its speed into the cart, as
  into a wall (`resolve_contact_velocity`).
- Rough numbers: a 60 kg player walking at 1.5 m/s into a 1500 kg truck gives it
  0.06 m/s a frame, and its tyres' grip takes about 0.14 (friction 0.85, 60 fps).
  It shouldn't budge on level ground.
- The gain is per frame, so it depends on the frame rate. Settle that here too.

## Blasts

`Damage.blast` speeds are tuned for small numbers (a truck is 1.6). Keep what
trucks do now and scale from there, with a cap on the speed: a 40 kg cart would
otherwise get 40 times a truck's.

## Later

Throwing, ragdolls, and trucks hitting each other.

## Checks

- The same walk moves a light cart and not a parked truck; a truck at speed
  sends the cart off and keeps most of its own.
- Rockets move a truck as they did.
- A cart pushed for a few seconds goes equally far at 60 and 90 fps.

Related: [surface contact and coupled motion](surface-contact-and-coupled-motion.md),
[blasts and loose items](blast-impulse-and-loose-items.md).
