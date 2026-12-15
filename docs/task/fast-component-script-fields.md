# Fast script fields and methods on components

Scripts hang values and functions on component handles, JavaScript-style
(`grip.equipment_kind = "weapon"`, `grip.ship_input = fn(...)`,
`assembly.reset_grip = fn() {...}`). Each access is far slower than the same
field on a table. Until that's fixed, keep hot per-object functions in
tables (a weapon returns `{ root, grip, ship_input, ... }` and callers keep
the table); this ticket is for making the component style fast.

## Why it's slow

`crates/meow-meow-script/src/vm/host_calls.rs`:

- A table field read, or a call to a function stored in a table, is a
  lookup inside the VM.
- A component script field (read, set, or called as a method through
  `component_method`) first runs `validate_receiver`, which sends
  `HostRequest::ValidateComponents { components: vec![id] }` to the engine
  on every access: a vector and a type string allocated, the component
  looked up and its type returned. Only then does the VM look in its
  per-component field map (`component_fields: HashMap<ComponentHandle,
  HashMap<Box<str>, VmValue>>`).

So every `grip.ship_input(kind, event)` is an engine round trip. Hot
example: `mitten_armory`'s `forward` calls it on every loose weapon for
every input event. Fields read once at setup cost little.

The check exists for good reasons: a field must not outlive its component
(a stale handle's fields are dropped, and calling them errors), a handle
from another session is refused, and setting a field must not shadow a
native member (`set_component_field` refuses names the component's type
already has as methods or properties, which needs the type).

## Directions

1. **Cache liveness, recheck only after removals.** The VM already prunes
   fields this way: `prune_component_fields` (`runtime.rs`) skips its
   engine check while `host.component_removals()` hasn't changed. Per-access
   validation could do the same: remember, per handle, the removal count it
   was last validated at (and its type); while no component has been
   removed since, a read or call needs no engine request. Removals are rare
   compared with field accesses. Keeps today's semantics exactly.
2. **A component's fields as a table with its handle.** The fields live in
   a VM table that also holds the component's handle (JavaScript-style:
   the object is a table; the native component is one of its members). A
   field access is then a table lookup; only touching the component itself
   (a native method or property, or `is_alive`) goes through
   `validate_receiver`. Dead components' tables are dropped when the
   removal count changes (as pruning does now). Prototype-style sharing
   (one methods table per "class", looked up when an object's own table
   misses) fits here too, so every pistol needn't hold its own closures.
3. **Type check once.** The native-member check on set needs the type; it
   can be cached with the handle (a component's type never changes), so
   setting a field needs no engine request either while it's live.

1 is the smallest change with no script-visible difference; 2 changes how
fields are stored and opens prototypes; 3 applies to either.

## Validation

- A field on a removed component still errors (stale handle) and its
  fields are dropped; a foreign session's handle is still refused; setting
  a native member's name still errors.
- A benchmark: a script calling a field method on a component N times a
  frame versus the same function in a table: per call, before and after.
  Target: within a small factor of the table call.
- Existing script tests for component fields and handle validation pass
  (vm and evaluator paths both).
