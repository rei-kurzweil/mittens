# Pickup truck: two layers of suspension

Status: proposed 2026-12-26 from a playtest ("not springy or tilty; off the
platform onto the tracks it barely tips"). Slice 1 and
the drawing half of slice 2 written 2026-12-31, not yet built or tried.

## Built so far

`Spring.ground(radius)` (`src/engine/ecs/system/spring_system.rs`) is a wheel on
a spring under any body a Velocity moves; `pickup_springs.mms` puts four on the
truck, and its belly spheres went up to 0.25 m off the ground. It differs from
the design below:

- The strut is a height eased toward the ground at 40 per second rather than a
  second spring. The ground is found with five vertical rays per wheel in the
  contact pass's own index, not a swept tyre: one index query per wheel per
  step, no second index.
- Springs push straight up, so a bump takes no forward speed and a parked truck
  doesn't creep down a slope.
- The mass is taken as spread the way the wheels are, so pitch, roll and bounce
  share one frequency (1.6 Hz, damping 0.4).
- A truck without gravity (on stands, or moved by a peer) isn't sprung.

Left: rest lengths from the hydraulics and dead wheels (they still pose the body
on top of the springs), slice 3, wheels on a peer's screen, trucks standing in a
collision context (a train's floor; they rest on their belly there), and no
casts for trucks at rest.

## Why it didn't tip

- `velocity_drive::step` turns the chassis only while it is supported, and only
  toward the supporting surface's normal (at most 2 rad/s). On a ramp that
  works. Off a ledge, the rear is still on flat ground, so the normal is up and
  there is nothing to follow; once in the air nothing turns it.
- That turn is added to the step's angular velocity and not kept, so the body
  has no rotational momentum to carry over an edge.
- Contacts push the truck's position and velocity. They apply no torque.
- The springs are drawn only. `pickup_ride_height.mms` poses the body from
  four requested lengths (the hydraulics panel, dead wheels); nothing is
  measured from the ground.

`sakura_twilight_pickup_coasts_and_follows_an_incline` fails on this since the
trucks got faster: at a driver's speed the truck most likely leaves the ramp's
crest and stays level. Keep the test as it is; this work should make it pass.

## Design

Per wheel, two springs in series, stepped with the fixed physics steps:

1. **Strut (wheel to ground).** The wheel moves along its strut between full
   bump and full droop. It is cast down from its mount with the tyre's radius,
   ignoring the truck itself. Stiff, about 8 to 10 Hz: small bumps move the
   wheel and not the body. No ground in reach: the wheel hangs at full droop
   and carries nothing.
2. **Spring and damper (wheel to body).** Soft, about 1.5 Hz with a damping
   ratio near 0.3: this is the bounce and lean. At 1.5 Hz the static sag is
   about 11 cm, so it needs about 20 cm of travel, then a bump stop.

Each spring pushes the body up at its own mount. The sum moves the body; the
offsets from the centre of mass turn it, with a box's inertia. Pitch and roll
velocity is kept between steps, so:

- off a ledge the front wheels drop and stop pushing, the rear ones still push,
  and the nose goes down and keeps going in the air;
- braking dips the nose, acceleration squats the rear, turning leans the body
  (drive, brake and grip forces act at the ground, below the centre of mass);
- landing compresses the springs and settles.

It belongs to the engine beside the native drive, configured from
`Acceleration.drive()` and `bind_wheel` (names to be settled), in its own file
rather than in `velocity_drive.rs`. Scripts read each wheel's compression and
contact.

## What it touches

- **Colliders.** The truck's movement zones hold it up today. They must sit
  above the wheels' reach and act only as the belly and bumpers, or the body
  will rest on them. They also stay upright while the body tilts; they need to
  follow it.
- **Drive.** Traction only from wheels on the ground, replacing the single
  `support_up`. The pull toward the ground's slope goes away.
- **Hydraulics and damage.** The panel sets rest lengths; a dead wheel's strut
  gives no support, so that corner falls by itself.
- **Riders, cargo and turrets** follow the chassis already; check comfort in
  VR, as the seat will now pitch and roll.
- **Multiplayer.** The owner simulates and sends the body's pose as now; the
  peer works out its wheels' heights locally.
- **Cost.** Four casts per truck per physics step. Trucks at rest should skip
  them. Measure before and after with several trucks.

## Slices

1. Four struts and springs, body torque and kept pitch and roll; the belly
   colliders raised. Driver's truck only, others unchanged.
2. Wheels and coils drawn from the real compression; hydraulics and damage
   through rest lengths.
3. Lean from braking, acceleration and turning; tune in the headset.
4. Scripted drivers, peers, and skipping trucks at rest.

## Tests

- Driven slowly off a 1 m ledge, the nose is down before the rear leaves it.
- Parked on flat ground it settles level, still, at its authored height.
- Dropped 1 m it compresses, rebounds and settles within about 2 s.
- One wheel on a kerb rolls the body without lifting the other three.
- The incline test above.
- The same drop at 60, 90 and 120 Hz steps ends within a small tolerance.
