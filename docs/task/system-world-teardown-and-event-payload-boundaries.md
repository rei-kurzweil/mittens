# System-world teardown and event-payload module boundaries

Status: proposed follow-up. Further splits require an explicit request or approval.

## Observation

Adding the net system appended small, per-family blocks to two large files:

| File | Approximate lines | Growth point |
| --- | ---: | --- |
| `src/engine/ecs/system/system_world.rs` | 3,090 | `remove_subtree_immediate` per-component teardown chain |
| `src/scripting/runner.rs` | 2,190 | `event_arg_value` `EventSignal` → MMS `Value` conversion |

Every new I/O or interaction family adds another arm to both.

## Proposed split

- Move `event_arg_value` and its helpers (`headers_to_value`, `look_value`, …)
  into a `runner/event_payloads.rs` module grouped by family (input, HTTP, net,
  XR). Keep the function name stable: `documentation_tests.rs` locates the
  converter body by splitting on `fn event_arg_value` and `impl MeowMeowRunner`,
  so update that test in the same change.
- Move the teardown chain out of `remove_subtree_immediate` into a
  `system_world_teardown.rs` sibling (like `system_world_update.rs`), keeping
  a single pass over `owned_subtree(root)` and the existing typed lookups.

## Constraints and validation

No dynamic dispatch or per-node allocation in teardown; keep one subtree walk.
Validate with `cargo test --lib` (documentation catalog tests included) and a
subtree-removal-heavy scene such as `examples/sweeping-zone-query-events.mms`.
Keep light unregistration on that same pass. Verify that breaking a fixture
and unloading a streamed pool free their light slots without reordering the
surviving lights.

## Naming review (2026-11-13)

The multiplayer naming pass also updates the existing event/intent enums,
runner conversion, and world hooks. A future split should group signal enums
and intent routing by cohesive family alongside the payload/teardown proposal
above. Preserve enum representation, direct dispatch, and allocation behavior;
validate catalog coverage and multiplayer end-to-end tests. No split is part
of this rename.

## MMS channel integration

UDP integration adds registration routing, teardown and Sample payload conversion. Keep the native endpoint separate from the ECS adapter. Preserve batched/direct dispatch and avoid per-target per-frame allocations. Validate with channel MMS and avatar tests.

Remote-avatar pose support touches AVC/OpenXR registration only to select generic external pose ownership. Future splits should group pose-driver discovery/initialization separately from avatar solving, and tracked-device registration separately from XR frame orchestration. Preserve direct target handles and validate local/external hand isolation and IK activation.

## Pointer grab notifications

PointerGrabbed/PointerReleased add small event-family arms to the existing large
signal definition and MMS payload dispatch. Keep these direct matches together
until the proposed family split is approved; preserve scoped dispatch and avoid
scene queries or per-frame notification work. The large GrabbableSystem should
eventually separate grab lifecycle/notification from placement math and its
tests; retain direct placement updates and allocation behavior. Validate successful
versus rejected grabs, release/cleanup, scoped MMS payloads, and two-peer replication.

## UDP owner wiring

SystemWorld retains UdpSystem and passes it at adapter registration/update points.
No event-payload or rendering changes belong in this migration. Future subsystem
context grouping should retain explicit ownership and direct calls rather than
adding global state or per-datagram dispatch allocations.

## Native mount events

Native event consumers such as avatar mount membership belong with world
event dispatch if that code is split out. Keep native handling in the existing
single dispatch pass and validate mount event delivery with the rooftop scene.

When extracting text intent handling, keep intrinsic-size invalidation with
generated text updates. Verify that FPS digit-count changes reflow the label
without rebuilding its glyphs, and that same-width updates skip reflow.
