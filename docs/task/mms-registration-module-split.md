# MMS host and component registration module split

The MMS host dispatch, runtime configuration, and component registry combine
unrelated API families in large files. Move component configuration and
application for GLTF and other cohesive families into their own modules.
Keep service registration and dispatch with each service, following the XR
settings API. Keep the central files responsible for wiring the modules.
Keep native UI factories and grid placement together in the UI API. Reuse
card geometry and styles across browser and launcher callers, with no file I/O
or frame-by-frame layout work in the UI service.

Preserve direct operation-ID dispatch and component application without extra
lookups or allocations. Keep settings services idle between edits. Validate
RuntimeSpec component binding, scene serialization, settings callbacks, and
avatar imports before and after any split.

Keep `Acceleration` builders and vehicle methods together as the motion
vocabulary grows. Validate projectile acceleration, vehicle throttle release,
and explicit braking without adding a second script step.

`component_method_registry.rs` (2288 lines) keeps gaining per-component
arms. `Grabbable.set_enabled`/`is_enabled` and the `Ragdoll` grab methods
belong with an interaction family module (Grabbable, Climbable, Ragdoll
bindings), dispatched from the central match as `Ragdoll` already is through
`component_bindings/ragdoll.rs`.

Keep the File namespace's asset preflight with filesystem services. Reuse
the import resolver and test it through a picker click so it requires no
filesystem work on a frame callback.
