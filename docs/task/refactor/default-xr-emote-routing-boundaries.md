# Default XR emote routing boundaries

Keep XR input ownership and headset wheel lifetime in the XR emote system.
It shares the engine's MMS host lease, and its only output to the gamepad
system is the local rig that owns the right stick for emotes. The integration
adds small entry points to the system scheduler, gamepad, event dispatch,
and MMS component registry.

A later split can move the XR input and controller builders out of the
component registry, group scoped event delivery in the signal dispatcher, and
keep the general scheduler from taking on individual systems' state. Keep
raw input delivery independent of default action routing and preserve the order of
pose updates, input sampling, MMS callbacks, and command application. Keep the
runtime UI exclusion alongside other authored-scene serialization policies.

Keep rig lookup cached and build the wheel only when first used. Maintain a
single wheel per active avatar, with no per-draw allocations or repeated
material and mesh creation. Profile topology-heavy scenes before changing
the discovery cache or routing. Validate default, opt-out, controller loss,
camera ownership changes, and scene teardown against the same XR input
sequence.
