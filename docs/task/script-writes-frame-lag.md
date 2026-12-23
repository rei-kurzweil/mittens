# Script writes reach physics and queries a frame late

Status: open, 2026-12-23. Found mapping transform changes
([transform fan-out map](transform-fan-out-map.md), hotspot 5;
`examples/transform-fan-out.mms`, "Scripts a frame late").

Related: [TTC Line 1 Rocket cars](ttc-rocket-cars.md), item 10 (the train
on an engine track).

## Problem

MMS callbacks (FrameTick, Zone*, Ray*, Room* and the rest) are queued during
`SystemWorld::tick` and run after it (`universe.rs`,
`service_runtime_spec_callbacks`), and their intents flush at the end of the
frame (`process_commands`). So a script's transform write updates visuals
this frame, but static contacts, the raycast index, zone observation, LOD
and rooms see it only next frame. The Line 1 train is the visible case: the
cars move after physics ran, riders are carried by last frame's deck motion,
and pointer rays see last frame's poles.

## Options

1. Move the train (and anything else that moves riders) into the physics
   step: the engine track in the Rocket cars tracker, item 10. Fixes the
   train without changing script ordering.
2. Run FrameTick before physics: dispatch its MMS handlers synchronously at
   the start of the update, so their writes are in place for contacts and
   queries. Changes when scripts see the frame's input and physics results;
   needs an audit of scenes relying on post-physics FrameTick.
3. A second, late flush: after callbacks, re-run the raycast index flush and
   a contact sync for what scripts moved. Cheap, but doubles work for
   anything also moved earlier.

## Validation

- A test: a script moves a collider in FrameTick; a mover resting on it is
  corrected the same frame (option 2) or the train case moves into the step
  (option 1).
