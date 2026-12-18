# Separate ragdoll binding, simulation and pose output

Keep the ragdoll lifecycle and frame scheduling in `ragdoll_system.rs`.
Move humanoid binding and constraint construction together into a rig module.
Group bone reconstruction, head-target placement and the collision handoff
into a pose module once the handoff is stable. Keep impact intake and
distance falloff together with waking and resuming the particle simulation.

Keep fixed substeps on the existing solver arrays. Preserve batched transform
propagation and avoid per-frame rig lookups or allocations for frozen bodies.
Run the particle solver, ragdoll and avatar capsule tests. Compare active and
frozen ragdoll frame timings with several raiders on XR2 before merging a split.

Keep tracked head writes and scripted pose ownership together if
`openxr_system.rs` is split. Preserve per-frame pose propagation for hands
and camera use. Validate headset tracking before death and after respawn, and
check that OpenXR leaves the simulated head pose intact while downed.

Extract damage intake from `destroyable_system.rs` with the impact dispatch
that feeds integrity, blasts and ragdolls. Preserve the existing one-pass
queue drain and skip destruction work for push-only impacts. Validate intact
geometry after a push-only impact and test damage, debris and blast behavior.
