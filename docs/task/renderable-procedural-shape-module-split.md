# Separate procedural shape construction from renderable lifecycle

`src/engine/ecs/component/renderable.rs` holds procedural shape parameters,
mesh registration, authored MMS serialization and ECS lifecycle code. Move
procedural construction and its authored representation into a cohesive
submodule. Keep the component lifecycle and instance handling in the parent.

Keep mesh registration and reuse rules intact. Perform geometry transforms
only when a mesh is built, and preserve the existing instance and batching
paths without extra per-frame allocations or dispatch.

Validate procedural shape MMS round trips and the pool slide liner geometry.
Compare mesh registration and draw batch counts on the same scene before and
after the split.

2026-12-03: `lathe` added a shape to `renderable.rs` (constructor, authored
shape, MMS serialization); its mesh builder went to its own module
(`mesh_lathe.rs`, beside `mesh_torus.rs`) and its cached registration to
`RenderAssets::lathe_mesh`. Move the lathe's renderable parts with the other
procedural shapes in this split.
