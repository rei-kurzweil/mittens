
# MMS signal guide

This is the canonical doc for the engine’s “signals-first” layer.

The doc is intentionally split into three parts:

1) Current design / goal (what to rely on)
2) Unsettled decisions (what’s still in flux)
3) Current status (what is implemented today)

## Event bindings in MMS

```mms
let binding = on(world, "FrameTick", fn(event) {})
binding.bypass(true)
binding.bypass(false)
binding.remove()
```

`on(component, signal, handler)` retains subtree routing. `on(world, signal,
handler)` observes events throughout this engine world without introducing a
universal scene parent. Both return a session-owned event binding.

`bypass(true)` retains the connection and skips native dispatch before argument
conversion/MMS queueing. Bypassed frame bindings do not request FrameTick
generation. `remove()` releases the connection and closure permanently; repeated
removal is harmless, and bypassing a removed binding reports a stale handle.
The compatibility `on_global` alias returns the same kind of handle.

## Current design / goal

### What a signal is

A `Signal` is a typed message with:

- `scope: ComponentId` — where it “happened” (used for subtree-scoped dispatch)
- `event: Option<EventSignal>` — fact/observation payload (routed to handlers)
- `intent: Option<IntentSignal>` — side-effect request payload (executed at drain points)

Timing (`SignalWhen`) lives on `IntentSignal` (not events).

`SignalWhen::AtBeat(b)` means the signal is held until transport beat $\ge b$.

### Intent/event model replaces the older action/event split

The canonical model is now:

- `IntentSignal` = side-effect request
- `EventSignal` = observed fact

Older docs may refer to an “action” layer or `ActionMethod` as if it were the public conceptual API. That is historical terminology only.

`ActionComponent` and `ActionSystem` have been removed. Deferred animation is
authored only with executable `Keyframe.at(...) { ... }` blocks that capture
live component handles.

This is a breaking API and authoring change in `mittens-engine` 0.7. Existing
Rust code must call component methods or emit intents directly; existing MMS
must replace `Action.*` children with method calls inside keyframe blocks.

### Every intent has one recipient

An intent dispatch addresses exactly one `ComponentId`. Recipient fields use
the singular name `component_id`; topology intents use `parent` and `child`.
If a caller needs to affect several components it emits several intents in
deterministic order.

`Signal.scope` remains the origin and routing context. It is not an execution
recipient and pipeline routing may rewrite the intent recipient without
changing the signal scope. Semantic collections such as selection entries,
visualization `scope_roots`, HTTP headers, and query results remain vectors.

### One stream, explicit drain points

The core invariant is:

- Signals are **emitted** freely during systems/ticks.
- Signals are **executed and observed** only at explicit **drain points**.

Drain points are implemented by `SystemWorld::process_signals(...)`.

At a high level, each drain point does:

1. Move locally-staged signals into the main bus.
2. Promote due timed signals (`AtBeat`) into the ready queue.
3. For each ready signal (up to a cap):
   - run the engine’s execution stages
   - then dispatch handlers as observers

### Two-stage intent execution

Intent execution is intentionally split into two layers:

- **Intent interpretation stage**: `rx::RxIntentExecutor`
  - Runs for high-level `IntentValue`s that expand into follow-up intents/events.
  - Emits follow-up work via `SignalEmitter`.

- **Default executor stage**: `SystemWorld::execute_intent_signal(...)`
  - Applies canonical engine side effects (register/remove/update, system registration, etc).

After execution, `RxWorld` dispatches handlers for observation.

Design goal: handlers should be observers/emitters, not “the place where mutations happen”.

#### Guideline: where intent logic lives

- If an intent can be fulfilled with a **small amount of code** and is **not system-specific** (e.g. topology helpers like attach/detach/remove), implement it directly in the **IntentExecutor**.
- If fulfilling an intent is more than a few lines, or clearly belongs to a system, the **IntentExecutor should still “own” fulfilling the intent**, but it should delegate to the appropriate system.
  - Example: an intent that affects rendering should delegate to Renderable/Texture/Visual systems.
  - Example: an intent that affects physics should delegate to the velocity or static-contact systems.

### Scoped dispatch

Handlers are registered at `(SignalKind, scope_root)`.

When a signal with `scope = S` is dispatched, the engine walks ancestry:

`S, parent(S), parent(parent(S)), ...`

and invokes any handlers registered at any of those nodes.

This gives you “subscribe to a subtree” semantics without global filtering.

Important clarification:

- this is **ancestor-bubbling only**
- a parent can observe child-scoped events
- a child cannot observe parent-scoped events just by registering a scoped handler

So the current runtime does **not** provide a second propagation mode such as
"child listens to parent events".

If a component needs to react to an upstream event and expose a component-local semantic
event (for example `ScrollingComponent` projecting ancestor `DragMove` into a local
`Scrolling` event), the current model is:

- register a handler at the upstream scope
- map the upstream event in handler code
- emit a new event scoped to the component that owns the behavior

See [docs/draft/event-signal-pipelines.md](../../draft/event-signal-pipelines.md) for the draft
proposal to formalize that pattern as an event routing/projection layer.

Example: listen for topology changes in a subtree:

```rust
use cat_engine::engine::ecs;

fn on_parent_changed(
  _world: &mut ecs::World,
  _emit: &mut dyn ecs::SignalEmitter,
  signal: &ecs::Signal,
) {
  let Some(ecs::EventSignal::ParentChanged { child, old_parent, new_parent }) = signal.event.as_ref() else {
    return;
  };
  println!("child={child:?} old={old_parent:?} new={new_parent:?}");
}

fn setup(universe: &mut cat_engine::engine::Universe, scope_root: ecs::ComponentId) {
  universe.add_signal_handler(ecs::SignalKind::ParentChanged, scope_root, on_parent_changed);
}
```

### Scheduling: can attach/detach/remove be timed?

Yes: signals carry `when`, and `RxWorld` supports a holding pen for `SignalWhen::AtBeat`.

Practical semantics (important): timing delays *eligibility*; resolution happens at execution time.
So if you schedule something structural like `Attach` / `Detach` / `RemoveSubtree`:

- It executes at the due drain point.
- It is best-effort with respect to world state at that time.
  - If the referenced `ComponentId`s no longer exist, the operation should effectively no-op.
  - If topology has changed, the operation applies to the current topology.

Design constraint / goal (not fully enforced yet):

- Only **intent-ish** operations should be scheduled.
- Facts/events (e.g. `ParentChanged`) should not be scheduled.
- Low-level internal registrations (e.g. `RegisterRenderable`) should not be scheduled.

### Subtree deletion: no `*Immediate`

Subtree deletion is represented by `IntentValue::RemoveSubtree { target: Vec<ComponentId> }`.

There is no `RemoveSubtreeImmediate` variant. Deletion happens at drain points via the default
executor, which:

- detaches the root (if still attached) and emits `ParentChanged`
- performs best-effort system teardown (renderables/collision/etc)
- removes the component subtree from `World`

This keeps “when does deletion happen?” aligned with drain points and avoids duplicated API
surface area.

## Unsettled decisions

- **Type shape**: keep one flat `IntentValue` enum that mixes user intents and internal mutations, or split into explicit `UserIntent`/`EcsMutation` enums?
- **Scheduling policy**: should we hard-forbid `AtBeat` for low-level internal ops and events at the type level?
- **Failure semantics**: when a scheduled signal references missing components, should we (a) silently no-op, (b) return an error somewhere, or (c) emit a structured failure event?
- **Re-entrancy**: if handlers emit more signals, do they run in the same drain point or always at the next one? What are the budgets/caps per stage?
- **Ordering guarantees**: do we need a single total order across “intent vs events”, or is staged ordering sufficient? Should signals carry a `seq: u64`?
- **Global handlers**: keep global handlers in `RxWorld`, or require explicit scope roots only?
- **Handler API**: keep public handlers as `fn` pointers, or move to `HandlerId` + boxed closures for ergonomics?
- **Where intent logic lives**: how far do we push `RxIntentExecutor` vs keeping a legacy interpreter layer around system-owned mutations?

## Current status (2026-07-19)

- `SignalWhen::{Now, AtBeat}` exists and timed signals are held pending until `ClockSystem` beat is due.
- Drain-point execution lives in `SystemWorld::process_signals(...)`.
- `CommandQueue` is a transitional per-frame staging emitter (no raw pointers); it drains into `SystemWorld.rx` at drain points.
- `RemoveSubtreeImmediate` is gone; `RemoveSubtree { target }` is the one subtree deletion action.
- `SetTextImmediate` is gone; `SetText` executes at drain points and rebuilds the glyph subtree.
- `RxIntentExecutor` interprets high-level `IntentValue`s and the mutation
  executor applies canonical side effects.

## MMS exposure labels and limitations

The catalogs below describe the implementation as it exists, not proposed syntax. Event labels are **observable with payload**, **observable with partial payload**, **observable with `null`**, or **unavailable**. Intent labels are **available through a live method/builtin**, **indirectly emitted by component lifecycle**, or **engine-only**.

Three limitations are especially easy to miss:

- `LayoutRootSizeAvailable` exists in the engine but is not accepted by MMS `on(...)`.
- Many accepted event names dispatch correctly but `event_arg_value` converts their handler argument to `null`.
- Partial payloads intentionally omit engine fields: `DataEvent` omits its component payload; XR events omit `source_component`; and `TextInputChanged` omits `component_id`.

All examples are syntax-checked. `parse-only` examples for internal or unsupported signals demonstrate the closest real MMS relationship; they do not claim that MMS can construct an engine signal directly.

## Event catalog

### Runtime and routing

#### `FrameTick`
<!-- catalog:signal source="FrameTick" kind="event" mms="observable-payload" -->
**Event.** A rendered frame began; the payload reports elapsed seconds. The runtime and routing subsystem produces it; scoped RX handlers consume it at a signal drain point after execution stages. Events are immediate observations, bubble from the signal scope to ancestor handler scopes, and do not carry `SignalWhen`. Related components are the producers or scopes named by the variant and its subsystem. MMS `on(...)` accepts this event. Handler exposure: **Observable with payload**. Sources: [event definition](../../../src/engine/ecs/signals/signal.rs), [MMS handler names](../../../src/scripting/host.rs), and [payload conversion](../../../src/scripting/runner.rs).
```mms parse-only
let scope = Transform {}
on(scope, "FrameTick", fn(event) { print(event) })
scope
```

#### `KeyDown`, `KeyPress`, and `KeyUp`
<!-- catalog:signal source="KeyDown" kind="event" mms="observable-payload" -->
<!-- catalog:signal source="KeyPress" kind="event" mms="observable-payload" -->
<!-- catalog:signal source="KeyUp" kind="event" mms="observable-payload" -->
**Events.** Gameplay keyboard events are available scene-wide through `on(world, ...)` without an
`Input` component. An initial press emits `KeyDown` followed by `KeyPress`; each OS repeat emits
only `KeyPress`; release emits only `KeyUp`. `KeyPress` is not committed text input, and movement
should use held state plus `FrameTick` rather than repeat frequency. These events are suppressed
while a text input owns keyboard focus. Losing focus releases keys previously delivered to the
scene. Escape remains a window-level exit shortcut, so its callback is not guaranteed to run.

The callback receives exactly `{ code, key }`. `code` is the layout-independent physical-key name
(for example `"KeyW"`, `"ArrowUp"`, or `"ShiftLeft"`) or `null` for an unidentified physical key.
`key` preserves the logical, layout-dependent value and case, or is a named value such as
`"Enter"`, `"Dead"`, or `"Unidentified"`; it is not guaranteed to be committed text.

```mms parse-only
on(world, "KeyDown", fn(event) {
    print("down code=" + event.code + " key=" + event.key)
})
on(world, "KeyPress", fn(event) { print("press " + event.key) })
on(world, "KeyUp", fn(event) { print("up " + event.key) })
```

#### `MouseWheel`, `MouseLook`, `MouseButtonDown`, and `MouseButtonUp`
<!-- catalog:signal source="MouseWheel" kind="event" mms="observable-payload" -->
<!-- catalog:signal source="MouseLook" kind="event" mms="observable-payload" -->
<!-- catalog:signal source="MouseButtonDown" kind="event" mms="observable-payload" -->
<!-- catalog:signal source="MouseButtonUp" kind="event" mms="observable-payload" -->
**Events.** Scene-wide mouse input, available through `on(world, ...)` (or `on_global`) without an
`Input` component, and suppressed like the key events while a text input owns keyboard focus.
`MouseWheel` reports this frame's wheel motion as `{ delta_x, delta_y }` (positive `delta_y`
scrolls up). `MouseLook` reports this frame's right-button drag in pixels as `{ delta_x,
delta_y }`: the movement the desktop `Input` turns with, so a script that has switched the Input's
rotation off can take the look itself. `MouseButtonDown` and `MouseButtonUp` fire when a button
goes down or up wherever the cursor is, unlike `Click`, which only reports a press and release that
land on something clickable; the callback receives `{ button }`, one of `"left"`, `"right"`,
`"middle"`, `"back"`, `"forward"` or `"other"`.

```mms parse-only
on(world, "MouseWheel", fn(event) { print("wheel " + event.delta_y) })
on(world, "MouseLook", fn(event) { print("look " + event.delta_x + ", " + event.delta_y) })
on(world, "MouseButtonDown", fn(event) { if event.button == "middle" { print("middle down") } })
on(world, "MouseButtonUp", fn(event) { print(event.button + " up") })
```

#### `DataEvent`
<!-- catalog:signal source="DataEvent" kind="event" mms="observable-partial-payload" -->
**Event.** User code emitted a named cross-subtree data event. The runtime and routing subsystem produces it; scoped RX handlers consume it at a signal drain point after execution stages. Events are immediate observations, bubble from the signal scope to ancestor handler scopes, and do not carry `SignalWhen`. Related components are the producers or scopes named by the variant and its subsystem. MMS `on(...)` accepts this event. Handler exposure: **Observable with partial payload**. Sources: [event definition](../../../src/engine/ecs/signals/signal.rs), [MMS handler names](../../../src/scripting/host.rs), and [payload conversion](../../../src/scripting/runner.rs).
```mms parse-only
let scope = Transform {}
on(scope, "DataEvent", fn(event) { print(event) })
scope
```

### Topology and transforms

#### `ParentChanged`
<!-- catalog:signal source="ParentChanged" kind="event" mms="observable-null" -->
**Event.** A component was attached, detached, or reparented. The topology and transforms subsystem produces it; scoped RX handlers consume it at a signal drain point after execution stages. Events are immediate observations, bubble from the signal scope to ancestor handler scopes, and do not carry `SignalWhen`. Related components are the producers or scopes named by the variant and its subsystem. MMS `on(...)` accepts this event. Handler exposure: **Observable with `null`**. Sources: [event definition](../../../src/engine/ecs/signals/signal.rs), [MMS handler names](../../../src/scripting/host.rs), and [payload conversion](../../../src/scripting/runner.rs).
```mms parse-only
let scope = Transform {}
on(scope, "ParentChanged", fn(event) { print(event) })
scope
```

### Rendering and assets

#### `AttachmentChanged`
<!-- catalog:signal source="AttachmentChanged" kind="event" mms="observable-payload" -->
**Event.** A live attachment to a shared leaf Material declaration was added or
removed. Payload: `parent`, `child`, and `attached`. It is scoped to the source
declaration; multiple parents do not produce a singular `ParentChanged` event.
Observe it directly on the source. Low-level World assembly does not emit
runtime topology events. See [the sharing checkpoint](../../task/shared-materials-xr-checkpoint.md).

#### `GltfInitialized`
<!-- catalog:signal source="GltfInitialized" kind="event" mms="observable-payload" -->
**Event.** A glTF asset finished spawning and its runtime nodes can be queried. The rendering and assets subsystem produces it; scoped RX handlers consume it at a signal drain point after execution stages. Events are immediate observations, bubble from the signal scope to ancestor handler scopes, and do not carry `SignalWhen`. Related components are the producers or scopes named by the variant and its subsystem. MMS `on(...)` accepts this event. Handler exposure: **Observable with payload**. Sources: [event definition](../../../src/engine/ecs/signals/signal.rs), [MMS handler names](../../../src/scripting/host.rs), and [payload conversion](../../../src/scripting/runner.rs).
```mms parse-only
let scope = Transform {}
on(scope, "GLTFInitialized", fn(event) { print(event) })
scope
```

### Interaction and physics

#### `RayIntersected`
<!-- catalog:signal source="RayIntersected" kind="event" mms="observable-payload" -->
**Event.** A raycast hit a renderable. Payload: `raycaster`, `renderable`, `distance`, `origin`, `direction`, `hit_point`, `normal`. The interaction and physics subsystem produces it; scoped RX handlers consume it at a signal drain point after execution stages. Events are immediate observations, bubble from the signal scope to ancestor handler scopes, and do not carry `SignalWhen`. Related components are the producers or scopes named by the variant and its subsystem. MMS `on(...)` accepts this event. Handler exposure: **Observable with payload**. Sources: [event definition](../../../src/engine/ecs/signals/signal.rs), [MMS handler names](../../../src/scripting/host.rs), and [payload conversion](../../../src/scripting/runner.rs).
```mms parse-only
let scope = Transform {}
on(scope, "RayIntersected", fn(event) { print(event) })
scope
```

#### `RayMissed`
<!-- catalog:signal source="RayMissed" kind="event" mms="observable-payload" -->
**Event.** A raycast asked for with `request_raycast()` (or `request_raycast_from(source)`, whose start moves with the transform `source` until it's cast, about a frame later: a gun's muzzle on someone running) hit nothing within its `max_distance`. It goes to the raycaster's scope, the counterpart of `RayIntersected` for that raycaster, so a script waiting on a result knows a miss from a result still to come. Rays cast every frame for pointers don't report misses. Payload: `raycaster`, `origin`, `direction`, `max_distance`. Sources: [event definition](../../../src/engine/ecs/signals/signal.rs), [emitter](../../../src/engine/ecs/system/raycast_pointer.rs), and [payload conversion](../../../src/scripting/runner.rs).
```mms parse-only
let ray = Raycast.event_driven().parent_forward(true).max_distance(40.0) {}
on(ray, "RayMissed", fn(event) { print(event.max_distance) })
ray.request_raycast()
```

#### `ZoneEntered`
<!-- catalog:signal source="ZoneEntered" kind="event" mms="observable-payload" -->

Emitted once when a `Zone.enable_events()` sensor observes a new enabled slide
mover. Scoped to the sensor. Payload: `zone`, `other_zone`, `collidable`,
`movement_target`, and `movement_target_offset` (movement target parent-space vec3).

#### `ZoneExited`
<!-- catalog:signal source="ZoneExited" kind="event" mms="observable-payload" -->

Emitted once when a previously observed live pair separates, with the same
component identities and captured offset. Disabled or removed participants
retire their pairs without delivering stale handles. These signals apply no
contact response. See [Zone observation rules](../../task/zone-enter-events-and-teleport-pits.md).

#### `ZoneDropped`
<!-- catalog:signal source="ZoneDropped" kind="event" mms="observable-payload" -->

On an ordinary grip release, the engine queries receivers authored with
`Zone.receive_drops(index)`. It sends a single event to the closest compatible
overlapping zone. Payload fields are `zone` (the receiver), `pointer`, `target`
(the released Transform), and `other_zone` (the item's overlapping probe).
`other_zone` is null when an item without a zone is tested at its origin.

#### `ZoneContact`
<!-- catalog:signal source="ZoneContact" kind="event" mms="observable-payload" -->

Emitted when a moving zone with a `Collidable` runs into static geometry. A
zone is moving when a `Velocity` drives a transform above it; nothing else is
authored. Scoped to the moving zone, so handlers on the zone or any ancestor
receive it. The sweep is continuous: a thin wall crossed between steps is
still reported. Linear and angular motion are both swept, so a zone carried
around a yawing pivot sees what it passes, and an outer `Velocity` carries
zones below nested ones.

`ZoneEntered`/`ZoneExited` answer "is something inside this region?" for
sensor zones. `ZoneContact` answers "did this moving zone hit something solid?"
and is a single moment with no matching exit.

Payload: `zone`, `collidable`, `velocity` (the one whose step made contact),
`other_zone`, `other_collidable`,
`point` (world contact point on the other surface), `normal` (world, facing
the mover), and `fraction` (`[0, 1]` along the step).

- **Opt-in and cost.** Nothing is swept unless a `ZoneContact` handler can
  observe the moving zone, either scoped to it or an ancestor, or global. A
  global handler sweeps every moving zone. Which zones a Velocity carries is
  cached and recomputed only when the scene structure changes.
- **Override.** `Collidable.velocity(ref)` (a handle, selector, or `@uuid:`)
  names the one `Velocity` that moves the zone, instead of every Velocity
  above it. Use it for a zone moved by a Velocity elsewhere in the tree, or to
  pick one of several nested Velocities. An unresolved reference sweeps
  nothing; it does not fall back to inference.
- **Shapes.** Cube zones sweep as oriented boxes against box surfaces at any
  rotation; flush contact counts as clear. Sphere zones use the sphere sweep.
  Damaged triangle meshes are not box-swept, and capsules are skipped rather
  than approximated.
- **Once per contact.** A contact is reported when it begins, and again only
  after the mover has separated from that surface. Only the nearest new
  contact per mover per step is delivered.
- **Observational.** The event never stops, truncates, or reverses motion;
  the handler owns the response. Surfaces under the velocity's own target
  are ignored. Only the moving zone hears the event; a static zone that was
  hit is not notified.

```mms parse-only
let motion = Velocity { T { Zone.cube([0.5, 0.5, 0.5]) { Collidable.static() {} } } }
on(motion, "ZoneContact", fn(event) { print(event.other_zone) })
motion
```

#### `PostureChanged`
<!-- catalog:signal source="PostureChanged" kind="event" mms="observable-payload" -->

Emitted when the body solver switches an avatar's posture, scoped to its
`AvatarControl`. Payload: `avatar`, `mode` and `previous` (`"vertical"` or
`"horizontal"`), `pose` (`"standing"` or `"hands_and_knees"`; lying poses
will join horizontal later), and `reason` (`"head_height"`,
`"crouch_exhausted"`, or `"forced"` by `AVC.posture(...)`). It fires when the
switch is decided; the visible blend takes about 0.35 s after it. The solvers
themselves share mode state directly and do not depend on this event.

```mms parse-only
let avatar = AVC.posture("auto") {}
on(avatar, "PostureChanged", fn(e) { print(e.pose) })
avatar
```

#### `MountStarted`
<!-- catalog:signal source="MountStarted" kind="event" mms="observable-payload" -->
**Event.** `AttachmentSystem` committed a Rider-to-Mountable relationship. The
payload contains live `rider` and `mountable` component handles. The event is
scoped to the `Mountable`, and MMS `on(...)` accepts it.
```mms parse-only
let vehicle = Mountable {}
on(vehicle, "MountStarted", fn(event) {
    print(event.rider, event.mountable)
})
vehicle
```

#### `MountEnded`
<!-- catalog:signal source="MountEnded" kind="event" mms="observable-payload" -->
**Event.** `AttachmentSystem` ended or unwound a Rider-to-Mountable
relationship. The payload contains live `rider` and `mountable` component
handles. The event is scoped to the `Mountable`, and MMS `on(...)` accepts it.
```mms parse-only
let vehicle = Mountable {}
on(vehicle, "MountEnded", fn(event) {
    print(event.rider, event.mountable)
})
vehicle
```

#### `DragStart`
<!-- catalog:signal source="DragStart" kind="event" mms="observable-null" -->
**Event.** A gesture crossed into the dragging state. The interaction and physics subsystem produces it; scoped RX handlers consume it at a signal drain point after execution stages. Events are immediate observations, bubble from the signal scope to ancestor handler scopes, and do not carry `SignalWhen`. Related components are the producers or scopes named by the variant and its subsystem. MMS `on(...)` accepts this event. Handler exposure: **Observable with `null`**. Sources: [event definition](../../../src/engine/ecs/signals/signal.rs), [MMS handler names](../../../src/scripting/host.rs), and [payload conversion](../../../src/scripting/runner.rs).
```mms parse-only
let scope = Transform {}
on(scope, "DragStart", fn(event) { print(event) })
scope
```

#### `DragMove`
<!-- catalog:signal source="DragMove" kind="event" mms="observable-null" -->
**Event.** An active drag moved during the current tick. The interaction and physics subsystem produces it; scoped RX handlers consume it at a signal drain point after execution stages. Events are immediate observations, bubble from the signal scope to ancestor handler scopes, and do not carry `SignalWhen`. Related components are the producers or scopes named by the variant and its subsystem. MMS `on(...)` accepts this event. Handler exposure: **Observable with `null`**. Sources: [event definition](../../../src/engine/ecs/signals/signal.rs), [MMS handler names](../../../src/scripting/host.rs), and [payload conversion](../../../src/scripting/runner.rs).
```mms parse-only
let scope = Transform {}
on(scope, "DragMove", fn(event) { print(event) })
scope
```

#### `DragEnd`
<!-- catalog:signal source="DragEnd" kind="event" mms="observable-null" -->
**Event.** An active drag ended. The interaction and physics subsystem produces it; scoped RX handlers consume it at a signal drain point after execution stages. Events are immediate observations, bubble from the signal scope to ancestor handler scopes, and do not carry `SignalWhen`. Related components are the producers or scopes named by the variant and its subsystem. MMS `on(...)` accepts this event. Handler exposure: **Observable with `null`**. Sources: [event definition](../../../src/engine/ecs/signals/signal.rs), [MMS handler names](../../../src/scripting/host.rs), and [payload conversion](../../../src/scripting/runner.rs).
```mms parse-only
let scope = Transform {}
on(scope, "DragEnd", fn(event) { print(event) })
scope
```

#### `GrabStart`
<!-- catalog:signal source="GrabStart" kind="event" mms="observable-payload" -->
**Event.** A pointer attached an eligible `Grabbable` target. Payload:
`pointer`, `target`, `raycaster`, `renderable`, `ray_origin_world`,
`ray_dir_world`.
```mms parse-only
let scope = Transform {}
on(scope, "GrabStart", fn(event) { print(event) })
scope
```

#### `GrabEnd`
<!-- catalog:signal source="GrabEnd" kind="event" mms="observable-payload" -->
**Event.** A pointer released its attached `Grabbable` target. Payload:
`pointer`, `target`.
```mms parse-only
let scope = Transform {}
on(scope, "GrabEnd", fn(event) { print(event) })
scope
```

#### `PointerGrabbed`
<!-- catalog:signal source="PointerGrabbed" kind="event" mms="observable-payload" -->
**Event.** A local `Grabbable` hold successfully attached. Emitted once on the
holding pointer, after native grab acquisition. Payload: `pointer`, `target` (the
moved Transform, including `Grabbable.parent()` resolution). Rejected grabs do
not emit this event. This is a notification, not a cancellable permission request.
Climbing and attachment mounting are separate interactions.
```mms parse-only
let pointer = Pointer {}
on(pointer, "PointerGrabbed", fn(event) { print(event.target) })
pointer
```

#### `PointerReleased`
<!-- catalog:signal source="PointerReleased" kind="event" mms="observable-payload" -->
**Event.** A local `Grabbable` hold ended. Emitted once on its pointer, with
`pointer` and `target`, on ordinary release or invalidated hold cleanup (including
external reparenting). IDs can refer to removed components during cleanup; a
removed pointer has no live scoped listener. This does not drive a second grab or
release operation.
```mms parse-only
let pointer = Pointer {}
on(pointer, "PointerReleased", fn(event) { print(event.target) })
pointer
```

#### `HoverStart`
<!-- catalog:signal source="HoverStart" kind="event" mms="observable-payload" -->
**Event.** A pointer's ray came to rest on something it would click: the
same choice as a press (highest interaction priority, then nearest, among
click-capturing hits), with no button held. Sent to that renderable's scope,
so it bubbles to the button, menu item or inventory cell that owns it. Every
pointer casts each frame while any `HoverStart` or `HoverEnd` handler
exists, and not at all otherwise; a cast made only for hover sends no
`RayIntersected`. Each pointer sends its own: a target under two pointers
gets two. Payload: `pointer`, `raycaster`, `renderable`, `hit_point`.
Sources: [event definition](../../../src/engine/ecs/signals/signal.rs),
[emitter](../../../src/engine/ecs/system/raycast_hover.rs) and
[payload conversion](../../../src/scripting/runner.rs).
```mms parse-only
let button = T { R.cube() { Raycastable.click_only() } }
on(button, "HoverStart", fn(event) { print(event.pointer) })
button
```

#### `HoverEnd`
<!-- catalog:signal source="HoverEnd" kind="event" mms="observable-payload" -->
**Event.** That pointer's ray left what it was hovering: it moved off, onto
something else (the old target's `HoverEnd` comes before the new one's
`HoverStart`, in the same frame), or the pointer stopped casting. A target
that was removed gets none. Payload: `pointer`, `raycaster`, `renderable`.
Sources as for `HoverStart`.
```mms parse-only
let button = T { R.cube() { Raycastable.click_only() } }
on(button, "HoverEnd", fn(event) { print(event.renderable) })
button
```

#### `Click`
<!-- catalog:signal source="Click" kind="event" mms="observable-null" -->
**Event.** A drag ended within the click displacement threshold. The interaction and physics subsystem produces it; scoped RX handlers consume it at a signal drain point after execution stages. Events are immediate observations, bubble from the signal scope to ancestor handler scopes, and do not carry `SignalWhen`. Related components are the producers or scopes named by the variant and its subsystem. MMS `on(...)` accepts this event. Handler exposure: **Observable with `null`**. Sources: [event definition](../../../src/engine/ecs/signals/signal.rs), [MMS handler names](../../../src/scripting/host.rs), and [payload conversion](../../../src/scripting/runner.rs).
```mms parse-only
let scope = Transform {}
on(scope, "Click", fn(event) { print(event) })
scope
```

#### `ActorChanged`
<!-- catalog:signal source="ActorChanged" kind="event" mms="observable-payload" -->
**Event.** An actor's label or avatar changed through `set_label` or `set_avatar` (not when the value was already the same). Scoped to the actor; the payload contains the live `actor`. See [`ActorComponent`](components.md#actorcomponent).
```mms parse-only
let actor = Agent.script().label("CPU 1").avatar("mitten") {}
on(actor, "ActorChanged", fn(event) { print(event.actor.avatar()) })
actor
```

#### `ActorsChanged`
<!-- catalog:signal source="ActorsChanged" kind="event" mms="observable-null" -->
**Event.** An actor was added to or removed from the world. Unscoped, so only `on_global` handlers receive it; the handler gets `null`. Query the actors again (`query_all("actor")`).
```mms parse-only
on_global("ActorsChanged", fn(event) { print(len(query_all("actor"))) })
```

#### `ToggleChanged`
<!-- catalog:signal source="ToggleChanged" kind="event" mms="observable-payload" -->
**Event.** A `Toggle` changed value. The payload contains the live toggle component and its boolean `value`.
```mms parse-only
let scope = Transform {}
on(scope, "ToggleChanged", fn(event) { print(event.value) })
scope
```

#### `CaptureReady`
<!-- catalog:signal source="CaptureReady" kind="event" mms="observable-payload" -->
**Event.** A capture-target `Camera3D` (`capture_target(width, height)`) has rendered its `capture()` into its texture, which surfaces sample with `Texture.camera(camera)`. Scoped to the camera. A `CubeCamera` emits it too, once every face of a `bake()` is done. The payload contains the live `camera` component.
```mms parse-only
let feed = C3D.capture_target(512, 288) {}
on(feed, "CaptureReady", fn(event) { print("captured") })
feed
```

#### `RoomChanged`
<!-- catalog:signal source="RoomChanged" kind="event" mms="observable-payload" -->
**Event.** The viewer's current room in a `RoomGraph` changed: they walked into another room's region, or a script called `set_current`. Scoped to the graph. The payload contains the live `graph`, the room left (`from`, `null` before the first room) and the room entered (`to`).
```mms parse-only
let rooms = RoomGraph.load_distance(1) {}
on(rooms, "RoomChanged", fn(event) { print(event.to) })
rooms
```

#### `RoomLoaded`
<!-- catalog:signal source="RoomLoaded" kind="event" mms="observable-payload" -->
**Event.** A `Room` became loaded (drawn, `loaded` true) or unloaded in its graph. Rooms start unloaded and emit nothing until their first change. Scoped to the room. The payload contains the live `graph` and `room`, and `loaded`.
```mms parse-only
let lobby = Room {}
on(lobby, "RoomLoaded", fn(event) { print(event.loaded) })
lobby
```

#### `SliderChanged`
<!-- catalog:signal source="SliderChanged" kind="event" mms="observable-payload" -->
**Event.** A `Slider` received a user or emitting programmatic value change. The payload contains the live slider component and its normalized numeric `value`.
```mms parse-only
let slider = Slider.range(0.0, 1.0)
on(slider, "SliderChanged", fn(event) { print(event.value) })
slider
```

#### `SliderCommitted`
<!-- catalog:signal source="SliderCommitted" kind="event" mms="observable-payload" -->
**Event.** A slider drag completed. The payload contains the live slider component and its final normalized numeric `value`.
```mms parse-only
let slider = Slider.range(0.0, 1.0)
on(slider, "SliderCommitted", fn(event) { print(event.value) })
slider
```

#### `SelectionChanged`
<!-- catalog:signal source="SelectionChanged" kind="event" mms="observable-null" -->
**Event.** The complete state of a selection scope changed. The interaction and physics subsystem produces it; scoped RX handlers consume it at a signal drain point after execution stages. Events are immediate observations, bubble from the signal scope to ancestor handler scopes, and do not carry `SignalWhen`. Related components are the producers or scopes named by the variant and its subsystem. MMS `on(...)` accepts this event. Handler exposure: **Observable with `null`**. Sources: [event definition](../../../src/engine/ecs/signals/signal.rs), [MMS handler names](../../../src/scripting/host.rs), and [payload conversion](../../../src/scripting/runner.rs).
```mms parse-only
let scope = Transform {}
on(scope, "SelectionChanged", fn(event) { print(event) })
scope
```

#### `SelectionAdded`
<!-- catalog:signal source="SelectionAdded" kind="event" mms="observable-null" -->
**Event.** An entry was added to a selection scope. The interaction and physics subsystem produces it; scoped RX handlers consume it at a signal drain point after execution stages. Events are immediate observations, bubble from the signal scope to ancestor handler scopes, and do not carry `SignalWhen`. Related components are the producers or scopes named by the variant and its subsystem. MMS `on(...)` accepts this event. Handler exposure: **Observable with `null`**. Sources: [event definition](../../../src/engine/ecs/signals/signal.rs), [MMS handler names](../../../src/scripting/host.rs), and [payload conversion](../../../src/scripting/runner.rs).
```mms parse-only
let scope = Transform {}
on(scope, "SelectionAdded", fn(event) { print(event) })
scope
```

#### `SelectionRemoved`
<!-- catalog:signal source="SelectionRemoved" kind="event" mms="observable-null" -->
**Event.** An entry was removed from a selection scope. The interaction and physics subsystem produces it; scoped RX handlers consume it at a signal drain point after execution stages. Events are immediate observations, bubble from the signal scope to ancestor handler scopes, and do not carry `SignalWhen`. Related components are the producers or scopes named by the variant and its subsystem. MMS `on(...)` accepts this event. Handler exposure: **Observable with `null`**. Sources: [event definition](../../../src/engine/ecs/signals/signal.rs), [MMS handler names](../../../src/scripting/host.rs), and [payload conversion](../../../src/scripting/runner.rs).
```mms parse-only
let scope = Transform {}
on(scope, "SelectionRemoved", fn(event) { print(event) })
scope
```

#### `SelectionCleared`
<!-- catalog:signal source="SelectionCleared" kind="event" mms="observable-null" -->
**Event.** All entries were removed from a selection scope. The interaction and physics subsystem produces it; scoped RX handlers consume it at a signal drain point after execution stages. Events are immediate observations, bubble from the signal scope to ancestor handler scopes, and do not carry `SignalWhen`. Related components are the producers or scopes named by the variant and its subsystem. MMS `on(...)` accepts this event. Handler exposure: **Observable with `null`**. Sources: [event definition](../../../src/engine/ecs/signals/signal.rs), [MMS handler names](../../../src/scripting/host.rs), and [payload conversion](../../../src/scripting/runner.rs).
```mms parse-only
let scope = Transform {}
on(scope, "SelectionCleared", fn(event) { print(event) })
scope
```

#### `ProjectileHit`
<!-- catalog:signal source="ProjectileHit" kind="event" mms="observable-payload" -->
**Event.** A zone with a `ProjectileImpact` hit another zone. Scoped to the projectile's zone. Payload: `zone`, `other_zone`, `point`, `normal`. Sources: [event definition](../../../src/engine/ecs/signals/signal.rs), [MMS handler names](../../../src/scripting/host.rs), and [payload conversion](../../../src/scripting/runner.rs).
```mms parse-only
let shot = Zone.sphere(0.2) { Collidable.sensor() {} ProjectileImpact {} }
on(shot, "ProjectileHit", fn(event) { print(event.point) })
shot
```

### Text and layout

#### `Scrolling`
<!-- catalog:signal source="Scrolling" kind="event" mms="observable-null" -->
**Event.** A scrolling component consumed drag motion and changed offset. The text and layout subsystem produces it; scoped RX handlers consume it at a signal drain point after execution stages. Events are immediate observations, bubble from the signal scope to ancestor handler scopes, and do not carry `SignalWhen`. Related components are the producers or scopes named by the variant and its subsystem. MMS `on(...)` accepts this event. Handler exposure: **Observable with `null`**. Sources: [event definition](../../../src/engine/ecs/signals/signal.rs), [MMS handler names](../../../src/scripting/host.rs), and [payload conversion](../../../src/scripting/runner.rs).
```mms parse-only
let scope = Transform {}
on(scope, "Scrolling", fn(event) { print(event) })
scope
```

#### `TextInputFocusChanged`
<!-- catalog:signal source="TextInputFocusChanged" kind="event" mms="observable-null" -->
**Event.** The focused text-input component changed. The text and layout subsystem produces it; scoped RX handlers consume it at a signal drain point after execution stages. Events are immediate observations, bubble from the signal scope to ancestor handler scopes, and do not carry `SignalWhen`. Related components are the producers or scopes named by the variant and its subsystem. MMS `on(...)` accepts this event. Handler exposure: **Observable with `null`**. Sources: [event definition](../../../src/engine/ecs/signals/signal.rs), [MMS handler names](../../../src/scripting/host.rs), and [payload conversion](../../../src/scripting/runner.rs).
```mms parse-only
let scope = Transform {}
on(scope, "TextInputFocusChanged", fn(event) { print(event) })
scope
```

#### `TextInputChanged`
<!-- catalog:signal source="TextInputChanged" kind="event" mms="observable-partial-payload" -->
**Event.** Text or caret state changed in a text input. The text and layout subsystem produces it; scoped RX handlers consume it at a signal drain point after execution stages. Events are immediate observations, bubble from the signal scope to ancestor handler scopes, and do not carry `SignalWhen`. Related components are the producers or scopes named by the variant and its subsystem. MMS `on(...)` accepts this event. Handler exposure: **Observable with partial payload**. Sources: [event definition](../../../src/engine/ecs/signals/signal.rs), [MMS handler names](../../../src/scripting/host.rs), and [payload conversion](../../../src/scripting/runner.rs).
```mms parse-only
let scope = Transform {}
on(scope, "TextInputChanged", fn(event) { print(event) })
scope
```

#### `LayoutRootSizeAvailable`
<!-- catalog:signal source="LayoutRootSizeAvailable" kind="event" mms="unavailable" -->
**Event.** Layout completed and computed root dimensions became available. The text and layout subsystem produces it; scoped RX handlers consume it at a signal drain point after execution stages. Events are immediate observations, bubble from the signal scope to ancestor handler scopes, and do not carry `SignalWhen`. Related components are the producers or scopes named by the variant and its subsystem. MMS `on(...)` rejects this name. Constructing a layout root is the closest real relationship. Sources: [event definition](../../../src/engine/ecs/signals/signal.rs), [MMS handler names](../../../src/scripting/host.rs), and [payload conversion](../../../src/scripting/runner.rs).
```mms parse-only
LayoutRoot { Text { "content" } }
```

### XR

#### `XrButtonDown`
<!-- catalog:signal source="XrButtonDown" kind="event" mms="observable-partial-payload" -->
**Event.** An XR button crossed into the pressed state. The xr subsystem produces it; scoped RX handlers consume it at a signal drain point after execution stages. Events are immediate observations, bubble from the signal scope to ancestor handler scopes, and do not carry `SignalWhen`. Related components are the producers or scopes named by the variant and its subsystem. MMS `on(...)` accepts this event. Handler exposure: **Observable with partial payload**. Sources: [event definition](../../../src/engine/ecs/signals/signal.rs), [MMS handler names](../../../src/scripting/host.rs), and [payload conversion](../../../src/scripting/runner.rs).
```mms parse-only
let scope = Transform {}
on(scope, "XrButtonDown", fn(event) { print(event) })
scope
```

#### `XrButtonUp`
<!-- catalog:signal source="XrButtonUp" kind="event" mms="observable-partial-payload" -->
**Event.** An XR button crossed into the released state. The xr subsystem produces it; scoped RX handlers consume it at a signal drain point after execution stages. Events are immediate observations, bubble from the signal scope to ancestor handler scopes, and do not carry `SignalWhen`. Related components are the producers or scopes named by the variant and its subsystem. MMS `on(...)` accepts this event. Handler exposure: **Observable with partial payload**. Sources: [event definition](../../../src/engine/ecs/signals/signal.rs), [MMS handler names](../../../src/scripting/host.rs), and [payload conversion](../../../src/scripting/runner.rs).
```mms parse-only
let scope = Transform {}
on(scope, "XrButtonUp", fn(event) { print(event) })
scope
```

#### `XrButtonChanged`
<!-- catalog:signal source="XrButtonChanged" kind="event" mms="observable-partial-payload" -->
**Event.** An XR button analog value changed. The xr subsystem produces it; scoped RX handlers consume it at a signal drain point after execution stages. Events are immediate observations, bubble from the signal scope to ancestor handler scopes, and do not carry `SignalWhen`. Related components are the producers or scopes named by the variant and its subsystem. MMS `on(...)` accepts this event. Handler exposure: **Observable with partial payload**. Sources: [event definition](../../../src/engine/ecs/signals/signal.rs), [MMS handler names](../../../src/scripting/host.rs), and [payload conversion](../../../src/scripting/runner.rs).
```mms parse-only
let scope = Transform {}
on(scope, "XrButtonChanged", fn(event) { print(event) })
scope
```

#### `XrAxisChanged`
<!-- catalog:signal source="XrAxisChanged" kind="event" mms="observable-partial-payload" -->
**Event.** An XR two-axis control changed. The xr subsystem produces it; scoped RX handlers consume it at a signal drain point after execution stages. Events are immediate observations, bubble from the signal scope to ancestor handler scopes, and do not carry `SignalWhen`. Related components are the producers or scopes named by the variant and its subsystem. MMS `on(...)` accepts this event. Handler exposure: **Observable with partial payload**. Sources: [event definition](../../../src/engine/ecs/signals/signal.rs), [MMS handler names](../../../src/scripting/host.rs), and [payload conversion](../../../src/scripting/runner.rs).
```mms parse-only
let scope = Transform {}
on(scope, "XrAxisChanged", fn(event) { print(event) })
scope
```

#### `XrEyeTrackingUpdated`
<!-- catalog:signal source="XrEyeTrackingUpdated" kind="event" mms="observable-payload" -->
**Event.** The generic XR eye-tracking source published a new sample. The MMS
payload contains optional `combined_look`, `left_look`, `right_look`, and
`combined_openness` values.
```mms parse-only
let scope = Transform {}
on(scope, "XrEyeTrackingUpdated", fn(event) { print(event.combined_look) })
scope
```

#### `XrEyeTrackingHtcUpdated`
<!-- catalog:signal source="XrEyeTrackingHtcUpdated" kind="event" mms="observable-payload" -->
**Event.** The HTC eye-tracking source published a new sample. The MMS payload
contains `left` and `right` tables with optional look, position, openness, and
pupil-diameter fields.
```mms parse-only
let scope = Transform {}
on(scope, "XrEyeTrackingHtcUpdated", fn(event) { print(event.left.look) })
scope
```

#### `XrGamepadLocomotion`
<!-- catalog:signal source="XrGamepadLocomotion" kind="event" mms="observable-payload" -->
**Event.** An `InputXRGamepad` started or stopped moving the rig with the stick. Payload: `active`. Sources: [event definition](../../../src/engine/ecs/signals/signal.rs), [MMS handler names](../../../src/scripting/host.rs), and [payload conversion](../../../src/scripting/runner.rs).
```mms parse-only
let pad = InputXRGamepad {}
on(pad, "XrGamepadLocomotion", fn(event) { print(event.active) })
pad
```

#### `XrGamepadFlightChanged`
<!-- catalog:signal source="XrGamepadFlightChanged" kind="event" mms="observable-payload" -->
**Event.** An `InputXRGamepad` entered or left flight (see `set_flight_enabled`). Payload: `flying`. Sources: [event definition](../../../src/engine/ecs/signals/signal.rs), [MMS handler names](../../../src/scripting/host.rs), and [payload conversion](../../../src/scripting/runner.rs).
```mms parse-only
let pad = InputXRGamepad {}
on(pad, "XrGamepadFlightChanged", fn(event) { print(event.flying) })
pad
```

### HTTP

#### `HttpRequest`
<!-- catalog:signal source="HttpRequest" kind="event" mms="observable-payload" -->
**Event.** An enabled HTTP server accepted a request. The http subsystem produces it; scoped RX handlers consume it at a signal drain point after execution stages. Events are immediate observations, bubble from the signal scope to ancestor handler scopes, and do not carry `SignalWhen`. Related components are the producers or scopes named by the variant and its subsystem. MMS `on(...)` accepts this event. Handler exposure: **Observable with payload**. Sources: [event definition](../../../src/engine/ecs/signals/signal.rs), [MMS handler names](../../../src/scripting/host.rs), and [payload conversion](../../../src/scripting/runner.rs).
```mms parse-only
let scope = Transform {}
on(scope, "HttpRequest", fn(event) { print(event) })
scope
```

#### `HttpResponse`
<!-- catalog:signal source="HttpResponse" kind="event" mms="observable-payload" -->
**Event.** An HTTP client request completed successfully. The http subsystem produces it; scoped RX handlers consume it at a signal drain point after execution stages. Events are immediate observations, bubble from the signal scope to ancestor handler scopes, and do not carry `SignalWhen`. Related components are the producers or scopes named by the variant and its subsystem. MMS `on(...)` accepts this event. Handler exposure: **Observable with payload**. Sources: [event definition](../../../src/engine/ecs/signals/signal.rs), [MMS handler names](../../../src/scripting/host.rs), and [payload conversion](../../../src/scripting/runner.rs).
```mms parse-only
let scope = Transform {}
on(scope, "HttpResponse", fn(event) { print(event) })
scope
```

#### `HttpError`
<!-- catalog:signal source="HttpError" kind="event" mms="observable-payload" -->
**Event.** An HTTP client or server operation failed. The http subsystem produces it; scoped RX handlers consume it at a signal drain point after execution stages. Events are immediate observations, bubble from the signal scope to ancestor handler scopes, and do not carry `SignalWhen`. Related components are the producers or scopes named by the variant and its subsystem. MMS `on(...)` accepts this event. Handler exposure: **Observable with payload**. Sources: [event definition](../../../src/engine/ecs/signals/signal.rs), [MMS handler names](../../../src/scripting/host.rs), and [payload conversion](../../../src/scripting/runner.rs).
```mms parse-only
let scope = Transform {}
on(scope, "HttpError", fn(event) { print(event) })
scope
```

### Networking

#### `MultiplayerConnected`
<!-- catalog:signal source="MultiplayerConnected" kind="event" mms="observable-payload" -->
**Event.** The local session has a peer id: immediately for a host, after the welcome handshake for a client. Payload: `peer_id`, `is_host`. The net subsystem produces it on the `MultiplayerSession` component; scoped RX handlers consume it at a signal drain point after execution stages. Events are immediate observations, bubble from the signal scope to ancestor handler scopes, and do not carry `SignalWhen`. MMS `on(...)` accepts this event. Handler exposure: **Observable with payload**. Sources: [event definition](../../../src/engine/ecs/signals/signal.rs), [MMS handler names](../../../src/scripting/host.rs), [payload conversion](../../../src/scripting/runner.rs), and [net system](../../../src/engine/ecs/system/multiplayer_system.rs).
```mms parse-only
let net = MultiplayerSession.host() {}
on(net, "MultiplayerConnected", fn(event) { print(event) })
net
```

#### `MultiplayerPeerJoined`
<!-- catalog:signal source="MultiplayerPeerJoined" kind="event" mms="observable-payload" -->
**Event.** Another peer entered the session roster. Payload: `peer_id`, `name`. The net subsystem produces it on the `MultiplayerSession` component; scoped RX handlers consume it at a signal drain point after execution stages. Events are immediate observations, bubble from the signal scope to ancestor handler scopes, and do not carry `SignalWhen`. MMS `on(...)` accepts this event. Handler exposure: **Observable with payload**. Sources: [event definition](../../../src/engine/ecs/signals/signal.rs), [MMS handler names](../../../src/scripting/host.rs), [payload conversion](../../../src/scripting/runner.rs), and [net system](../../../src/engine/ecs/system/multiplayer_system.rs).
```mms parse-only
let net = MultiplayerSession.host() {}
on(net, "MultiplayerPeerJoined", fn(event) { print(event) })
net
```

#### `MultiplayerPeerLeft`
<!-- catalog:signal source="MultiplayerPeerLeft" kind="event" mms="observable-payload" -->
**Event.** A peer left, timed out, or the client lost its host. Payload: `peer_id`, `name`. The net subsystem produces it on the `MultiplayerSession` component; scoped RX handlers consume it at a signal drain point after execution stages. Events are immediate observations, bubble from the signal scope to ancestor handler scopes, and do not carry `SignalWhen`. MMS `on(...)` accepts this event. Handler exposure: **Observable with payload**. Sources: [event definition](../../../src/engine/ecs/signals/signal.rs), [MMS handler names](../../../src/scripting/host.rs), [payload conversion](../../../src/scripting/runner.rs), and [net system](../../../src/engine/ecs/system/multiplayer_system.rs).
```mms parse-only
let net = MultiplayerSession.host() {}
on(net, "MultiplayerPeerLeft", fn(event) { print(event) })
net
```

#### `MultiplayerMessage`
<!-- catalog:signal source="MultiplayerMessage" kind="event" mms="observable-payload" -->
**Event.** An application message arrived through `MultiplayerSession.send`. Clients receive host broadcasts; the host receives client messages. Payload: `sender` (peer id), `name`, `text`. The net subsystem produces it on the `MultiplayerSession` component; scoped RX handlers consume it at a signal drain point after execution stages. Events are immediate observations, bubble from the signal scope to ancestor handler scopes, and do not carry `SignalWhen`. MMS `on(...)` accepts this event. Handler exposure: **Observable with payload**. Sources: [event definition](../../../src/engine/ecs/signals/signal.rs), [MMS handler names](../../../src/scripting/host.rs), [payload conversion](../../../src/scripting/runner.rs), and [net system](../../../src/engine/ecs/system/multiplayer_system.rs).
```mms parse-only
let net = MultiplayerSession.host() {}
on(net, "MultiplayerMessage", fn(event) { print(event) })
net
```

#### `MultiplayerError`
<!-- catalog:signal source="MultiplayerError" kind="event" mms="observable-payload" -->
**Event.** A session bind, send, timeout, or configuration problem. Payload: `phase`, `message`. The net subsystem produces it on the `MultiplayerSession` component; scoped RX handlers consume it at a signal drain point after execution stages. Events are immediate observations, bubble from the signal scope to ancestor handler scopes, and do not carry `SignalWhen`. MMS `on(...)` accepts this event. Handler exposure: **Observable with payload**. Sources: [event definition](../../../src/engine/ecs/signals/signal.rs), [MMS handler names](../../../src/scripting/host.rs), [payload conversion](../../../src/scripting/runner.rs), and [net system](../../../src/engine/ecs/system/multiplayer_system.rs).
```mms parse-only
let net = MultiplayerSession.host() {}
on(net, "MultiplayerError", fn(event) { print(event) })
net
```

#### `ReplicatedAdded`
<!-- catalog:signal source="ReplicatedAdded" kind="event" mms="observable-payload" -->
**Event.** A `Replicated` registered with its `ReplicationScope`, on this machine only; it says nothing about other players. Scoped to the scope. Handlers added by the script that made the objects hear of them. Payload: `id`, `target`. See [sharing objects](../multiplayer.md#share-objects).
```mms parse-only
let scope = ReplicationScope {}
on(scope, "ReplicatedAdded", fn(event) { print(event.id) })
scope
```

#### `ReplicatedRemoved`
<!-- catalog:signal source="ReplicatedRemoved" kind="event" mms="observable-payload" -->
**Event.** A `Replicated` of this scope was removed. Scoped to the scope. Payload: `id`. See [sharing objects](../multiplayer.md#share-objects).
```mms parse-only
let scope = ReplicationScope {}
on(scope, "ReplicatedRemoved", fn(event) { print(event.id) })
scope
```

#### `ReplicatedMatched`
<!-- catalog:signal source="ReplicatedMatched" kind="event" mms="observable-payload" -->
**Event.** A peer has this object too, so it is shared from here on. Scoped to the scope. Payload: `id`, `target`, `peer_id`. See [sharing objects](../multiplayer.md#share-objects).
```mms parse-only
let scope = ReplicationScope {}
on(scope, "ReplicatedMatched", fn(event) { print(event.peer_id) })
scope
```

#### `ReplicatedUnknown`
<!-- catalog:signal source="ReplicatedUnknown" kind="event" mms="observable-payload" -->
**Event.** The host shares an id that isn't in this scene (yet); if an object with it is added later, they are matched then. Sent to every scope. Payload: `id`, `peer_id`. See [sharing objects](../multiplayer.md#share-objects).
```mms parse-only
let scope = ReplicationScope {}
on(scope, "ReplicatedUnknown", fn(event) { print(event.id) })
scope
```

#### `ReplicatedOwnerChanged`
<!-- catalog:signal source="ReplicatedOwnerChanged" kind="event" mms="observable-payload" -->
**Event.** Somebody took a shared object over. Scoped to the `Replicated`, and reaches its scope. Payload: `id`, `target`, `owner` and `previous` (peer ids; null while it isn't shared with anyone), `is_mine`. See [sharing objects](../multiplayer.md#share-objects).
```mms parse-only
let scope = ReplicationScope {}
on(scope, "ReplicatedOwnerChanged", fn(event) { if event.is_mine { print(event.id) } })
scope
```

## Intent catalog

### Runtime and routing

#### `Noop`
<!-- catalog:signal source="Noop" kind="intent" mms="action" -->
**Intent — Available through a live method/builtin.** Requests the `Noop` operation. It is emitted by a supported live method or engine code and consumed at a drain point. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `SpawnComponentTree`
<!-- catalog:signal source="SpawnComponentTree" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `SpawnComponentTree` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `Print`
<!-- catalog:signal source="Print" kind="intent" mms="action" -->
**Intent — Available through a live method/builtin.** Requests the `Print` operation. It is emitted by a supported live method or engine code and consumed at a drain point. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
print("intent example")
```

#### `ReplExec`
<!-- catalog:signal source="ReplExec" kind="intent" mms="engine-only" -->
**Intent — Engine-only.** Requests the `ReplExec` operation. Only engine code emits this internal operation; MMS has no direct constructor, method, or builtin for it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterRouter`
<!-- catalog:signal source="RegisterRouter" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterRouter` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterHttpServer`
<!-- catalog:signal source="RegisterHttpServer" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterHttpServer` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterHttpClient`
<!-- catalog:signal source="RegisterHttpClient" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterHttpClient` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterInput`
<!-- catalog:signal source="RegisterInput" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterInput` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterTransparentCutout`
<!-- catalog:signal source="RegisterTransparentCutout" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterTransparentCutout` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterEditor`
<!-- catalog:signal source="RegisterEditor" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterEditor` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterEditorUI`
<!-- catalog:signal source="RegisterEditorUI" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Registers an authored `EditorUI` and materializes its configured shared panel workspace.
```mms parse-only
EditorUI {}
```

#### `RegisterSignalRouteUpward`
<!-- catalog:signal source="RegisterSignalRouteUpward" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterSignalRouteUpward` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RemoveSignalRouteUpward`
<!-- catalog:signal source="RemoveSignalRouteUpward" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RemoveSignalRouteUpward` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RefreshEditorWorldPanel`
<!-- catalog:signal source="RefreshEditorWorldPanel" kind="intent" mms="engine-only" -->
**Intent — Engine-only.** Rebuilds the editor's world panel projection; the editor workspace coalesces these. It is scoped to the affected component and executes at an explicit drain point. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `ToggleSyncValue`
<!-- catalog:signal source="ToggleSyncValue" kind="intent" mms="action" -->
**Intent — Available through a live method/builtin.** Sets a `Toggle`'s value without emitting `ToggleChanged`, from `sync_value(bool)`. It is scoped to the affected component and executes at an explicit drain point. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
let toggle = Toggle {}
toggle.sync_value(true)
```

### Topology and transforms

#### `SetPosition`
<!-- catalog:signal source="SetPosition" kind="intent" mms="action" -->
**Intent — Available through a live method/builtin.** Requests the `SetPosition` operation. It is emitted by a supported live method or engine code and consumed at a drain point. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
let target = Transform {}
Transform {}
target
```

#### `VelocityTranslate`
<!-- catalog:signal source="VelocityTranslate" kind="intent" mms="live-api" -->
**Intent — Available through a live Velocity method.** `translate` and
`translate_world` submit one velocity change for the named component. The
velocity system resolves any local rotation basis when this intent is handled;
it updates stored parent-local velocity, then integration moves the child
transform. Successful application emits a `VelocityChanged` data event scoped
to the `Velocity` component; `linear()` can read the applied value in that
handler. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [velocity system](../../../src/engine/ecs/system/velocity_system.rs), [mutation executor](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS method registry](../../../src/scripting/component_method_registry.rs).
```mms parse-only
let vel = Velocity { T {} }
vel.translate([0.0, 0.0, -0.25])
```

#### `LookAt`
<!-- catalog:signal source="LookAt" kind="intent" mms="live-api" -->
**Intent — Available through a live method/builtin.** Requests the `LookAt` operation. A live component method or evaluator builtin requests this intent; the RX/default executor or owning system consumes it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
let node = Transform {}
node.look_at([0, 0, -1])
```

#### `Attach`
<!-- catalog:signal source="Attach" kind="intent" mms="action" -->
**Intent — Available through a live method/builtin.** Requests the `Attach` operation. It is emitted by a supported live method or engine code and consumed at a drain point. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
let target = Transform {}
Transform {}
target
```

#### `QueryFindComponent`
<!-- catalog:signal source="QueryFindComponent" kind="intent" mms="engine-only" -->
**Intent — Engine-only.** Requests the `QueryFindComponent` operation. Only engine code emits this internal operation; MMS has no direct constructor, method, or builtin for it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `QueryFindAllComponents`
<!-- catalog:signal source="QueryFindAllComponents" kind="intent" mms="engine-only" -->
**Intent — Engine-only.** Requests the `QueryFindAllComponents` operation. Only engine code emits this internal operation; MMS has no direct constructor, method, or builtin for it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `AttachClone`
<!-- catalog:signal source="AttachClone" kind="intent" mms="action" -->
**Intent — Available through a live method/builtin.** Requests the `AttachClone` operation. It is emitted by a supported live method or engine code and consumed at a drain point. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
let target = Transform {}
Transform {}
target
```

#### `Detach`
<!-- catalog:signal source="Detach" kind="intent" mms="action" -->
**Intent — Available through a live method/builtin.** Requests the `Detach` operation. It is emitted by a supported live method or engine code and consumed at a drain point. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
let target = Transform {}
Transform {}
target
```

#### `DetachChild`
<!-- catalog:signal source="DetachChild" kind="intent" mms="action" -->
**Intent.** `parent.detach(child)` removes exactly that attachment, preserving
the child and any other parents. Runtime execution refreshes the affected scope
and emits the corresponding topology event.

#### `DetachAll`
<!-- catalog:signal source="DetachAll" kind="intent" mms="action" -->
**Intent.** `child.detach_all()` removes every incoming attachment without
destroying the child or its outgoing attachments. Each removed shared Material
edge emits `AttachmentChanged`. Structural children retain their ordinary
single-parent detach behavior.

#### `RemoveChild`
<!-- catalog:signal source="RemoveChild" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RemoveChild` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RemoveChildren`
<!-- catalog:signal source="RemoveChildren" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RemoveChildren` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RemoveSubtree`
<!-- catalog:signal source="RemoveSubtree" kind="intent" mms="action" -->
**Intent — Available through a live method/builtin.** Requests the `RemoveSubtree` operation. It is emitted by a supported live method or engine code and consumed at a drain point. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
let target = Transform {}
Transform {}
target
```

#### `RegisterTransform`
<!-- catalog:signal source="RegisterTransform" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterTransform` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `UpdateTransformWorld`
<!-- catalog:signal source="UpdateTransformWorld" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `UpdateTransformWorld` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `UpdateTransform`
<!-- catalog:signal source="UpdateTransform" kind="intent" mms="action" -->
**Intent — Available through a live method/builtin.** Requests the `UpdateTransform` operation. It is emitted by a supported live method or engine code and consumed at a drain point. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
let target = Transform {}
Transform {}
target
```

#### `VelocityReset`
<!-- catalog:signal source="VelocityReset" kind="intent" mms="action" -->

Emitted by `velocity.reset()`. Clears linear speed and grounded state, plus
contact/observer sweep history for the Velocity's driven transform. Enabled
state and configuration are retained. It performs no pose update; MMS can
separately call `rig.update_transform(...)` when respawning.

#### `SetTransformTrs`
<!-- catalog:signal source="SetTransformTrs" kind="intent" mms="live-api" -->
**Intent — Available through a live method/builtin.** Transfers one complete copied TRS value into a transform in explicitly selected local or world space. World-space values are converted through the target's effective parent basis when the intent executes; conversion failure leaves the target unchanged. MMS currently emits this through `transform.world.trs(value)`, while the local `transform.trs(value)` path retains the established `UpdateTransform` intent. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS method registry](../../../src/scripting/component_method_registry.rs).
```mms parse-only
let source = Transform {}
let target = Transform {}
let pose = source.world.trs()
target.world.trs(pose)
```

#### `RemoveTransform`
<!-- catalog:signal source="RemoveTransform" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RemoveTransform` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterTransformGizmo`
<!-- catalog:signal source="RegisterTransformGizmo" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterTransformGizmo` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

### Rendering and assets

#### `SetColor`
<!-- catalog:signal source="SetColor" kind="intent" mms="action" -->
**Intent — Available through a live method/builtin.** Requests the `SetColor` operation. It is emitted by a supported live method or engine code and consumed at a drain point. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
let target = Transform {}
Transform {}
target
```

#### `SetEmissiveIntensity`
<!-- catalog:signal source="SetEmissiveIntensity" kind="intent" mms="action" -->
**Intent — Available through a live method/builtin.** Requests the `SetEmissiveIntensity` operation. It is emitted by a supported live method or engine code and consumed at a drain point. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
let target = Transform {}
Transform {}
target
```

#### `GLTFArmatureVisible`
<!-- catalog:signal source="GLTFArmatureVisible" kind="intent" mms="live-api" -->
**Intent — Available through a live method/builtin.** Requests the `GLTFArmatureVisible` operation. A live component method or evaluator builtin requests this intent; the RX/default executor or owning system consumes it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterRenderable`
<!-- catalog:signal source="RegisterRenderable" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterRenderable` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RemoveRenderable`
<!-- catalog:signal source="RemoveRenderable" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RemoveRenderable` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterStencilClip`
<!-- catalog:signal source="RegisterStencilClip" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterStencilClip` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `UnregisterStencilClip`
<!-- catalog:signal source="UnregisterStencilClip" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `UnregisterStencilClip` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterCamera3d`
<!-- catalog:signal source="RegisterCamera3d" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterCamera3d` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterCamera2d`
<!-- catalog:signal source="RegisterCamera2d" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterCamera2d` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `MakeActiveCamera`
<!-- catalog:signal source="MakeActiveCamera" kind="intent" mms="live-api" -->
**Intent — Available through a live method/builtin.** Requests the `MakeActiveCamera` operation. A live component method or evaluator builtin requests this intent; the RX/default executor or owning system consumes it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Camera3D {}
```

#### `RegisterUv`
<!-- catalog:signal source="RegisterUv" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterUv` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterLight`
<!-- catalog:signal source="RegisterLight" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterLight` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterColor`
<!-- catalog:signal source="RegisterColor" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterColor` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterOpacity`
<!-- catalog:signal source="RegisterOpacity" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterOpacity` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterBackgroundColor`
<!-- catalog:signal source="RegisterBackgroundColor" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterBackgroundColor` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterRendererSettings`
<!-- catalog:signal source="RegisterRendererSettings" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterRendererSettings` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterRenderGraph`
<!-- catalog:signal source="RegisterRenderGraph" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterRenderGraph` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterAmbientLight`
<!-- catalog:signal source="RegisterAmbientLight" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterAmbientLight` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterEmissive`
<!-- catalog:signal source="RegisterEmissive" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterEmissive` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterLightQuantization`
<!-- catalog:signal source="RegisterLightQuantization" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterLightQuantization` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterToonOutline`
<!-- catalog:signal source="RegisterToonOutline" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Registers a `ToonOutline` modifier and propagates its effective parameters to matching renderables and source-linked GLTF projections. User MMS authors the component rather than this enum variant. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
ToonOutline.width(0.012) {}
```

#### `RegisterGLTF`
<!-- catalog:signal source="RegisterGLTF" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterGLTF` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterNormalVis`
<!-- catalog:signal source="RegisterNormalVis" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterNormalVis` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `MirrorSetEnabled`
<!-- catalog:signal source="MirrorSetEnabled" kind="intent" mms="action" -->
**Intent — Available through a live method/builtin.** Turns a `Mirror` on or off, from `set_enabled(bool)`. It is scoped to the affected component and executes at an explicit drain point. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
let mirror = Mirror {}
mirror.set_enabled(false)
```

#### `SetHapticVibration`
<!-- catalog:signal source="SetHapticVibration" kind="intent" mms="action" -->
**Intent — Available through a live method/builtin.** Starts, replaces or stops a `HapticActuator`'s vibration, from `vibrate(...)` and `stop()`. It is scoped to the affected component and executes at an explicit drain point; the haptic system plays it at the end of the frame's update. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [haptic system](../../../src/engine/ecs/system/haptic_system.rs).
```mms parse-only
let actuator = HapticActuator {}
actuator.vibrate({ seconds = 0.03 strength = 0.8 })
```

#### `SetParticleEmission`
<!-- catalog:signal source="SetParticleEmission" kind="intent" mms="action" -->
**Intent — Available through a live method/builtin.** Starts, replaces or (with no config) stops the particle emission attached to a transform, from `Transform.set_particle_emission(...)`. It is scoped to the affected component and executes at an explicit drain point. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `SetTubeTrail`
<!-- catalog:signal source="SetTubeTrail" kind="intent" mms="action" -->
**Intent — Available through a live method/builtin.** Starts, replaces or (with no config) stops the tube trail attached to a transform, from `Transform.set_tube_trail(...)`. It is scoped to the affected component and executes at an explicit drain point. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `CameraVisualizationSet`
<!-- catalog:signal source="CameraVisualizationSet" kind="intent" mms="engine-only" -->
**Intent — Engine-only.** Shows or hides editor visualizations of cameras under the given scope roots, from the editor settings panel. It is scoped to the affected component and executes at an explicit drain point. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `ZoneVisualizationSet`
<!-- catalog:signal source="ZoneVisualizationSet" kind="intent" mms="engine-only" -->
**Intent — Engine-only.** Shows or hides editor visualizations of zones under the given scope roots, from the editor settings panel. It is scoped to the affected component and executes at an explicit drain point. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

### Interaction and physics

#### `SelectionSet`
<!-- catalog:signal source="SelectionSet" kind="intent" mms="live-api" -->
**Intent — Available through a live method/builtin.** Requests the `SelectionSet` operation. A live component method or evaluator builtin requests this intent; the RX/default executor or owning system consumes it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `ToggleSet`
<!-- catalog:signal source="ToggleSet" kind="intent" mms="live-api" -->
**Intent — Available through engine UI synchronization.** Sets one or more `Toggle` values, updates their active highlight, and emits `ToggleChanged` only when the value changes.
```mms parse-only
Toggle.off()
```

#### `SliderSet`
<!-- catalog:signal source="SliderSet" kind="intent" mms="live-api" -->
**Intent — Available through live slider methods.** Normalizes a slider value, moves its thumb, and optionally emits `SliderChanged`. `set_value(...)` emits while `sync_value(...)` is silent.
```mms parse-only
let slider = Slider.range(0.0, 1.0)
slider.sync_value(0.5)
slider
```

#### `RegisterSlider`
<!-- catalog:signal source="RegisterSlider" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Creates the stable native track/thumb mounts, attaches authored visuals or defaults, and makes their renderables interactive.
```mms parse-only
Slider.range(0.0, 1.0)
```

#### `SpringBoneVisualizationSet`
<!-- catalog:signal source="SpringBoneVisualizationSet" kind="intent" mms="engine-only" -->
**Intent — Engine-only.** Adds, updates, or removes an EditorUI-owned spring-bone visualization request.
```mms parse-only
EditorUI {}
```

#### `RequestRaycast`
<!-- catalog:signal source="RequestRaycast" kind="intent" mms="action" -->
**Intent — Available through a live method/builtin.** Requests the `RequestRaycast` operation. It is emitted by a supported live method or engine code and consumed at a drain point. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
let target = Transform {}
Transform {}
target
```

#### `RegisterRaycast`
<!-- catalog:signal source="RegisterRaycast" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterRaycast` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterRaycastable`
<!-- catalog:signal source="RegisterRaycastable" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterRaycastable` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterRider`
<!-- catalog:signal source="RegisterRider" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Records a `Rider` with the attachment system so `Mountable.auto_mount_zone(...)` can test its movement root each frame without searching the world. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs) and [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs).
```mms parse-only
Rider {}
```

#### `RegisterPointer`
<!-- catalog:signal source="RegisterPointer" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterPointer` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RemoveRaycast`
<!-- catalog:signal source="RemoveRaycast" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RemoveRaycast` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RemoveRaycastable`
<!-- catalog:signal source="RemoveRaycastable" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RemoveRaycastable` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterDraggable`
<!-- catalog:signal source="RegisterDraggable" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Registers a `Draggable` with the drag system when the component initializes. It is scoped to the affected component and executes at an explicit drain point. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterGrabbable`
<!-- catalog:signal source="RegisterGrabbable" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Registers a `Grabbable` (or `Climbable`) with the grab system when the component initializes. It is scoped to the affected component and executes at an explicit drain point. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterMountable`
<!-- catalog:signal source="RegisterMountable" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Registers a `Mountable` with the mount system when the component initializes. It is scoped to the affected component and executes at an explicit drain point. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `VelocityRotate`
<!-- catalog:signal source="VelocityRotate" kind="intent" mms="action" -->
**Intent — Available through a live method/builtin.** Adds an angular velocity delta (rad/s) to a `Velocity`, in local or world space, from `rotate(vec3)` / `rotate_world(vec3)`; blasts also emit it. It is scoped to the affected component and executes at an explicit drain point. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
let velocity = Velocity {}
velocity.rotate([0.0, 1.0, 0.0])
```

### Text and layout

#### `SetText`
<!-- catalog:signal source="SetText" kind="intent" mms="action" -->
**Intent — Available through a live method/builtin.** Requests the `SetText` operation. It is emitted by a supported live method or engine code and consumed at a drain point. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
let target = Transform {}
Transform {}
target
```

#### `SetLayoutAvailableWidth`
<!-- catalog:signal source="SetLayoutAvailableWidth" kind="intent" mms="live-api" -->
**Intent — Available through a live method/builtin.** Requests the `SetLayoutAvailableWidth` operation. A live component method or evaluator builtin requests this intent; the RX/default executor or owning system consumes it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `SetLayoutAvailableHeight`
<!-- catalog:signal source="SetLayoutAvailableHeight" kind="intent" mms="live-api" -->
**Intent — Available through a live method/builtin.** Requests the `SetLayoutAvailableHeight` operation. A live component method or evaluator builtin requests this intent; the RX/default executor or owning system consumes it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `SetLayoutInspect`
<!-- catalog:signal source="SetLayoutInspect" kind="intent" mms="live-api" -->
**Intent — Available through a live method/builtin.** Requests the `SetLayoutInspect` operation. A live component method or evaluator builtin requests this intent; the RX/default executor or owning system consumes it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterScrolling`
<!-- catalog:signal source="RegisterScrolling" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterScrolling` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterTexture`
<!-- catalog:signal source="RegisterTexture" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterTexture` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterTextureFiltering`
<!-- catalog:signal source="RegisterTextureFiltering" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterTextureFiltering` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterText`
<!-- catalog:signal source="RegisterText" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterText` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterTextInput`
<!-- catalog:signal source="RegisterTextInput" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterTextInput` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `TextInputSetFocus`
<!-- catalog:signal source="TextInputSetFocus" kind="intent" mms="live-api" -->
**Intent — Available through a live method/builtin.** Requests the `TextInputSetFocus` operation. A live component method or evaluator builtin requests this intent; the RX/default executor or owning system consumes it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `TextInputClearFocus`
<!-- catalog:signal source="TextInputClearFocus" kind="intent" mms="live-api" -->
**Intent — Available through a live method/builtin.** Requests the `TextInputClearFocus` operation. A live component method or evaluator builtin requests this intent; the RX/default executor or owning system consumes it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `TextInputInsertText`
<!-- catalog:signal source="TextInputInsertText" kind="intent" mms="live-api" -->
**Intent — Available through a live method/builtin.** Requests the `TextInputInsertText` operation. A live component method or evaluator builtin requests this intent; the RX/default executor or owning system consumes it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `TextInputBackspace`
<!-- catalog:signal source="TextInputBackspace" kind="intent" mms="live-api" -->
**Intent — Available through a live method/builtin.** Requests the `TextInputBackspace` operation. A live component method or evaluator builtin requests this intent; the RX/default executor or owning system consumes it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `TextInputDeleteForward`
<!-- catalog:signal source="TextInputDeleteForward" kind="intent" mms="live-api" -->
**Intent — Available through a live method/builtin.** Requests the `TextInputDeleteForward` operation. A live component method or evaluator builtin requests this intent; the RX/default executor or owning system consumes it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `TextInputMoveCaret`
<!-- catalog:signal source="TextInputMoveCaret" kind="intent" mms="live-api" -->
**Intent — Available through a live method/builtin.** Requests the `TextInputMoveCaret` operation. A live component method or evaluator builtin requests this intent; the RX/default executor or owning system consumes it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `TextInputMoveCaretTo`
<!-- catalog:signal source="TextInputMoveCaretTo" kind="intent" mms="live-api" -->
**Intent — Available through a live method/builtin.** Requests the `TextInputMoveCaretTo` operation. A live component method or evaluator builtin requests this intent; the RX/default executor or owning system consumes it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

### Animation, avatar, and poses

#### `InitializePoseCapture`
<!-- catalog:signal source="InitializePoseCapture" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `InitializePoseCapture` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `PoseCapture`
<!-- catalog:signal source="PoseCapture" kind="intent" mms="engine-only" -->
**Intent — Engine-only.** Requests the `PoseCapture` operation. Only engine code emits this internal operation; MMS has no direct constructor, method, or builtin for it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `PoseApply`
<!-- catalog:signal source="PoseApply" kind="intent" mms="live-api" -->
**Intent — Available through a live method/builtin.** Requests the `PoseApply` operation. A live component method or evaluator builtin requests this intent; the RX/default executor or owning system consumes it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
PoseCapturePose("idle")
```

#### `PoseReset`
<!-- catalog:signal source="PoseReset" kind="intent" mms="engine-only" -->
**Intent — Engine-only.** Requests the `PoseReset` operation. Only engine code emits this internal operation; MMS has no direct constructor, method, or builtin for it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterAvatarControl`
<!-- catalog:signal source="RegisterAvatarControl" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterAvatarControl` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterAvatarBodyYaw`
<!-- catalog:signal source="RegisterAvatarBodyYaw" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterAvatarBodyYaw` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterIkChain`
<!-- catalog:signal source="RegisterIkChain" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterIkChain` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterSecondaryMotion`
<!-- catalog:signal source="RegisterSecondaryMotion" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterSecondaryMotion` operation. `SecondaryMotion`, `SpringBone`, and `SpringJoint` creation and initialization emit this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting component and executes at an explicit drain point. The secondary-motion system retains root, child, joint, GLTF, and resolved-transform ownership so its frame tick performs no graph discovery. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [component lifecycle](../../../src/engine/ecs/component/secondary_motion.rs).
```mms parse-only
SecondaryMotion {}
```

#### `SecondaryMotionConfigurationChanged`
<!-- catalog:signal source="SecondaryMotionConfigurationChanged" kind="intent" mms="component-lifecycle" -->
**Intent — Emitted by engine/editor mutation paths.** Announces an in-place `SpringBone` or `SpringJoint` field edit. The mutation executor uses retained reverse ownership to rebind only the affected chain. Builder calls made before component initialization require no notification. Direct unsignaled mutation is outside the runtime contract. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs) and [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs).

#### `RegisterJointRetargetBasis`
<!-- catalog:signal source="RegisterJointRetargetBasis" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Registers an authored `JointRetargetBasis` source with the retained cache and resolves it only within its owning GLTF armature. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [component lifecycle](../../../src/engine/ecs/component/joint_retarget_basis.rs).

#### `RegisterHumanoidBoneMap`
<!-- catalog:signal source="RegisterHumanoidBoneMap" kind="intent" mms="component-lifecycle" -->

**Intent — Indirectly emitted by component lifecycle.** Registers and resolves a GLTF-owned
humanoid map without frame polling.

#### `UnregisterHumanoidBoneMap`
<!-- catalog:signal source="UnregisterHumanoidBoneMap" kind="intent" mms="component-lifecycle" -->

**Intent — Indirectly emitted by component lifecycle.** Removes the authored source and invalidates
its retained report.

#### `HumanoidBoneMapGltfInitialized`
<!-- catalog:signal source="HumanoidBoneMapGltfInitialized" kind="intent" mms="component-lifecycle" -->

**Intent — Indirectly emitted from `GltfInitialized`.** Re-resolves only the affected GLTF report.

#### `HumanoidBoneMapTopologyChanged`
<!-- catalog:signal source="HumanoidBoneMapTopologyChanged" kind="intent" mms="component-lifecycle" -->

**Intent — Indirectly emitted from relevant parent changes.** Refreshes a retained report for late
camera anchors or armature topology changes.

#### `RetargetBasisConfigurationChanged`
<!-- catalog:signal source="RetargetBasisConfigurationChanged" kind="intent" mms="component-lifecycle" -->
**Intent — Emitted by future engine/editor mutation paths.** Replaces a source definition atomically through the retained system. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs) and [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs).

#### `JointRetargetBasisGltfInitialized`
<!-- catalog:signal source="JointRetargetBasisGltfInitialized" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by GLTF lifecycle.** Resolves only retained basis sources waiting on the initialized GLTF. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs) and [retained runtime](../../../src/engine/ecs/system/joint_basis_retargeting_system.rs).

#### `UnregisterJointRetargetBasis`
<!-- catalog:signal source="UnregisterJointRetargetBasis" kind="intent" mms="component-lifecycle" -->
**Intent — Emitted by component teardown.** Removes a definition source and republishes a surviving non-conflicting definition for its target when possible. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs) and [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs).

#### `SecondaryMotionTopologyChanged`
<!-- catalog:signal source="SecondaryMotionTopologyChanged" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by topology lifecycle.** The global `ParentChanged` handler targets the affected retained root, chain, joint configuration, or imported transform. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs) and [retained runtime](../../../src/engine/ecs/system/secondary_motion_system.rs).

#### `SecondaryMotionGltfInitialized`
<!-- catalog:signal source="SecondaryMotionGltfInitialized" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by GLTF lifecycle.** Retries only roots retained under the initialized or respawned GLTF. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs) and [retained runtime](../../../src/engine/ecs/system/secondary_motion_system.rs).

#### `UnregisterSecondaryMotion`
<!-- catalog:signal source="UnregisterSecondaryMotion" kind="intent" mms="component-lifecycle" -->
**Intent — Emitted by component teardown.** Removes retained ownership and binding state for affected roots, chains, joint configurations, GLTFs, or imported transforms. The current subtree-removal coordinator also invokes the same cleanup directly. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs) and [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs).

#### `ResetSecondaryMotion`
<!-- catalog:signal source="ResetSecondaryMotion" kind="intent" mms="component-lifecycle" -->
**Intent — Emitted by explicit engine reset paths.** Rebinds the targeted chain, root, or GLTF-owned roots without enabling frame-time discovery. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs) and [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs).

#### `RegisterAnimation`
<!-- catalog:signal source="RegisterAnimation" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterAnimation` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `SetAnimationState`
<!-- catalog:signal source="SetAnimationState" kind="intent" mms="live-api" -->
**Intent — Available through a live method/builtin.** Requests the `SetAnimationState` operation. A live component method or evaluator builtin requests this intent; the RX/default executor or owning system consumes it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
let animation = Animation {}
animation.play()
```

#### `RegisterKeyframe`
<!-- catalog:signal source="RegisterKeyframe" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterKeyframe` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `StepAnimation`
<!-- catalog:signal source="StepAnimation" kind="intent" mms="action" -->
**Intent — Available through a live method/builtin.** Steps an `Animation` to its next or previous keyframe, from `next()` / `previous()`. It is scoped to the affected component and executes at an explicit drain point. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
let animation = Animation {}
animation.next()
```

### Audio and timing

#### `AudioGraphRebuild`
<!-- catalog:signal source="AudioGraphRebuild" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `AudioGraphRebuild` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `AudioLowPassSetCutoffHz`
<!-- catalog:signal source="AudioLowPassSetCutoffHz" kind="intent" mms="live-api" -->
**Intent — Available through a live method/builtin.** Requests the `AudioLowPassSetCutoffHz` operation. A live component method or evaluator builtin requests this intent; the RX/default executor or owning system consumes it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `AudioBandPassSetCenterHz`
<!-- catalog:signal source="AudioBandPassSetCenterHz" kind="intent" mms="live-api" -->
**Intent — Available through a live method/builtin.** Requests the `AudioBandPassSetCenterHz` operation. A live component method or evaluator builtin requests this intent; the RX/default executor or owning system consumes it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `OscillatorSetEnabled`
<!-- catalog:signal source="OscillatorSetEnabled" kind="intent" mms="live-api" -->
**Intent — Available through a live method/builtin.** Requests the `OscillatorSetEnabled` operation. A live component method or evaluator builtin requests this intent; the RX/default executor or owning system consumes it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `OscillatorSetPitch`
<!-- catalog:signal source="OscillatorSetPitch" kind="intent" mms="live-api" -->
**Intent — Available through a live method/builtin.** Requests the `OscillatorSetPitch` operation. A live component method or evaluator builtin requests this intent; the RX/default executor or owning system consumes it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `OscillatorScheduleSetPitch`
<!-- catalog:signal source="OscillatorScheduleSetPitch" kind="intent" mms="live-api" -->
**Intent — Available through a live method/builtin.** Requests the `OscillatorScheduleSetPitch` operation. A live component method or evaluator builtin requests this intent; the RX/default executor or owning system consumes it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `AudioSchedulePlay`
<!-- catalog:signal source="AudioSchedulePlay" kind="intent" mms="live-api" -->
**Intent — Available through a live method/builtin.** Requests the `AudioSchedulePlay` operation. A live component method or evaluator builtin requests this intent; the RX/default executor or owning system consumes it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
AudioOscillator.sin()
```

#### `RegisterAudioOutput`
<!-- catalog:signal source="RegisterAudioOutput" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterAudioOutput` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `AudioGraphDirtyImmediate`
<!-- catalog:signal source="AudioGraphDirtyImmediate" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `AudioGraphDirtyImmediate` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterAudioOscillator`
<!-- catalog:signal source="RegisterAudioOscillator" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterAudioOscillator` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterAudioClip`
<!-- catalog:signal source="RegisterAudioClip" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterAudioClip` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterAudioBufferSize`
<!-- catalog:signal source="RegisterAudioBufferSize" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterAudioBufferSize` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterClock`
<!-- catalog:signal source="RegisterClock" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterClock` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `ScheduleAudioOp`
<!-- catalog:signal source="ScheduleAudioOp" kind="intent" mms="engine-only" -->
**Intent — Engine-only.** Requests the `ScheduleAudioOp` operation. Only engine code emits this internal operation; MMS has no direct constructor, method, or builtin for it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `ScheduleAudioGraphSwap`
<!-- catalog:signal source="ScheduleAudioGraphSwap" kind="intent" mms="engine-only" -->
**Intent — Engine-only.** Requests the `ScheduleAudioGraphSwap` operation. Only engine code emits this internal operation; MMS has no direct constructor, method, or builtin for it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `ScheduleAudioPitchSetHz`
<!-- catalog:signal source="ScheduleAudioPitchSetHz" kind="intent" mms="engine-only" -->
**Intent — Engine-only.** Requests the `ScheduleAudioPitchSetHz` operation. Only engine code emits this internal operation; MMS has no direct constructor, method, or builtin for it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `ScheduleAudioOscillatorEnabled`
<!-- catalog:signal source="ScheduleAudioOscillatorEnabled" kind="intent" mms="engine-only" -->
**Intent — Engine-only.** Requests the `ScheduleAudioOscillatorEnabled` operation. Only engine code emits this internal operation; MMS has no direct constructor, method, or builtin for it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `ScheduleAudioGainSet`
<!-- catalog:signal source="ScheduleAudioGainSet" kind="intent" mms="engine-only" -->
**Intent — Engine-only.** Requests the `ScheduleAudioGainSet` operation. Only engine code emits this internal operation; MMS has no direct constructor, method, or builtin for it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

### XR

#### `RetryXrRuntime`
<!-- catalog:signal source="RetryXrRuntime" kind="intent" mms="engine-only" -->
**Intent — Engine-only.** Requests the `RetryXrRuntime` operation. Only engine code emits this internal operation; MMS has no direct constructor, method, or builtin for it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterXr`
<!-- catalog:signal source="RegisterXr" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterXr` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterInputXr`
<!-- catalog:signal source="RegisterInputXr" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterInputXr` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterControllerXr`
<!-- catalog:signal source="RegisterControllerXr" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterControllerXr` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterInputXrGamepad`
<!-- catalog:signal source="RegisterInputXrGamepad" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RegisterInputXrGamepad` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RemoveInputXr`
<!-- catalog:signal source="RemoveInputXr" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RemoveInputXr` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RemoveControllerXr`
<!-- catalog:signal source="RemoveControllerXr" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RemoveControllerXr` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RemoveInputXrGamepad`
<!-- catalog:signal source="RemoveInputXrGamepad" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Requests the `RemoveInputXrGamepad` operation. Component creation, initialization, teardown, or topology work emits this intent indirectly; user MMS does not author the enum variant. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterEyeTracking`
<!-- catalog:signal source="RegisterEyeTracking" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Registers an eye-tracking source component with the eye-tracking system when it initializes. It is scoped to the affected component and executes at an explicit drain point. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RemoveEyeTracking`
<!-- catalog:signal source="RemoveEyeTracking" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Unregisters an eye-tracking source component when it is removed. It is scoped to the affected component and executes at an explicit drain point. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `RegisterHandTracking`
<!-- catalog:signal source="RegisterHandTracking" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Registers a `HandTracking` component with the hand-tracking system when it initializes. It is scoped to the affected component and executes at an explicit drain point. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `UnregisterHandTracking`
<!-- catalog:signal source="UnregisterHandTracking" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Unregisters a `HandTracking` component when it is removed. It is scoped to the affected component and executes at an explicit drain point. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
Transform {}
```

#### `SetXrFlightEnabled`
<!-- catalog:signal source="SetXrFlightEnabled" kind="intent" mms="action" -->
**Intent — Available through a live method/builtin.** Enables or disables flight on an `InputXRGamepad`, with a speed scale, from `set_flight_enabled(bool, scale?)`. It is scoped to the affected component and executes at an explicit drain point. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
let pad = InputXRGamepad {}
pad.set_flight_enabled(true, 2.0)
```

### HTTP

#### `HttpClientRequest`
<!-- catalog:signal source="HttpClientRequest" kind="intent" mms="live-api" -->
**Intent — Available through a live method/builtin.** Requests the `HttpClientRequest` operation. A live component method or evaluator builtin requests this intent; the RX/default executor or owning system consumes it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
HttpClient {}
```

#### `RegisterMultiplayerSession`
<!-- catalog:signal source="RegisterMultiplayerSession" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Binds the session's UDP endpoint when a `MultiplayerSession` initializes; only one session may be active per process. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [net system](../../../src/engine/ecs/system/multiplayer_system.rs).
```mms parse-only
MultiplayerSession.host() {}
```

#### `RegisterMotionBlending`
<!-- catalog:signal source="RegisterMotionBlending" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Adds a `MotionBlend` or `MotionProbe` to `MultiplayerBlendingSystem`'s id sets when it initializes; removal takes it out again, so the system never searches the tree. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [blending system](../../../src/engine/ecs/system/multiplayer_blending_system.rs).
```mms parse-only
T { MotionBlend {} }
```

#### `RegisterReplicated`
<!-- catalog:signal source="RegisterReplicated" kind="intent" mms="component-lifecycle" -->
**Intent — Indirectly emitted by component lifecycle.** Adds a `Replicated` to `ReplicationSystem` when it initializes; it joins its scope on the system's next pass. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [replication system](../../../src/engine/ecs/system/replication_system.rs).
```mms parse-only
T { Replicated.id("book") {} }
```

#### `MultiplayerSend`
<!-- catalog:signal source="MultiplayerSend" kind="intent" mms="live-api" -->
**Intent — Available through a live method/builtin.** `MultiplayerSession.send(name, text)` queues one unreliable application datagram (client to host, or host to all clients). Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [net system](../../../src/engine/ecs/system/multiplayer_system.rs).
```mms parse-only
MultiplayerSession.host() {}
```

#### `HttpServerReply`
<!-- catalog:signal source="HttpServerReply" kind="intent" mms="live-api" -->
**Intent — Available through a live method/builtin.** Requests the `HttpServerReply` operation. A live component method or evaluator builtin requests this intent; the RX/default executor or owning system consumes it. It is scoped to the requesting/affected component and executes at an explicit drain point; `AtBeat` delays eligibility when the producer supplies timed metadata. Related components and systems are the targets named by the variant; see executor matching for exact effects. Sources: [intent definition](../../../src/engine/ecs/signals/signal.rs), [intent interpretation](../../../src/engine/ecs/signals/intent_executor.rs), [mutation execution](../../../src/engine/ecs/signals/mutation_executor.rs), and [MMS component registry](../../../src/scripting/component_registry.rs).
```mms parse-only
HttpServer {}
```

#### `UdpSample`
<!-- catalog:signal source="UdpSample" kind="event" mms="observable-payload" -->
An unbound typed subscription received a new latest value. Payload: value. Consumed through on(subscription, "UdpSample", callback). Native bindings apply directly instead of allocating callback payloads.

#### `UdpState`
<!-- catalog:signal source="UdpState" kind="event" mms="observable-payload" -->
Socket/channel readiness or error observation. Payload: ready, message. Consumed through scoped or global handlers.

#### `RegisterUdp`
<!-- catalog:signal source="RegisterUdp" kind="intent" mms="component-lifecycle" -->
Activates socket/channel participation through the normal component lifecycle. User code creates and attaches handles rather than authoring this intent.

#### `RegisterMediaPipeTracking`
<!-- catalog:signal source="RegisterMediaPipeTracking" kind="intent" mms="component-lifecycle" -->
Registers a MediaPipeTracking component with MediaPipeTrackingSystem, which binds its socket on the next frame. Emitted by the component's init.

#### `PatchTransformTrs`
<!-- catalog:signal source="PatchTransformTrs" kind="intent" mms="live-api" -->
Emitted by Transform.set_translation/set_rotation_quat. Merges requested channels against the current local/world transform at execution, preserving untouched channels across independently queued writes.
