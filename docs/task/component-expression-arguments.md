# Component expressions passed where a live component is expected

Status: open, 2026-12-23.

## Problem

A component expression in MMS (`T { ... }`, `Zone.cube(...) { ... }`) only
becomes a live component when it's emitted (a statement of its own, or a
child inside another component's body) or bound with `let`. Passed straight
to a host method, it's still an AST node, and the call fails at run time:

```text
runtime error: argument 1 to 'Transform.attach' has the wrong type:
expected component, got another kind of value
```

Hit twice in a day (`root.attach(T { name = ... line_path })` in
`ttc_line_1_route.mms`; a function returning `T { ... }` straight into
`attach` in `examples/transform-fan-out.mms`). The fix each time was binding
it first: `let frame = T { ... }` then `root.attach(frame)`. The rule is
easy to forget, and both the evaluator and brushy already know enough to
handle it.

## Where things are

- `meow-meow-script` is the language: tokenizer, parser, evaluator, the
  opt-in VM, type identities (`types.rs`). It names no engine components;
  the host describes its vocabulary as a catalog (components, builders,
  host methods, each with a `ValueSignature`), which Mittens builds in
  `src/scripting/runtime_config.rs`.
- It has two catalog-driven static passes already:
  `block_effect_analyzer.rs` (keyframe callbacks split into audio and
  visual work) and `scope_audit.rs` (closure capture audit for the VM).
  There is no general analyzer or type checker yet.
- The run-time check is `validate_args`
  (`crates/meow-meow-script/src/evaluator.rs`): it already sees each
  argument's declared type (`ValueType::Component` for `attach`).
- `brushy-brushy` depends only on `meow-meow-script`; the engine depends on
  it for `cargo run --release -- brushy` and passes its own parser.

No new shared crate is needed: the language crate is the shared core, and
the catalog is the interface between language and engine.

## Proposal

1. Run time: where `validate_args` finds a component expression for an
   argument declared `Component`, spawn it there and pass the live
   component. `attach` parents it at once; for a reference argument
   (`reach_zone(Zone.cube(...))`) the spawned component starts unparented,
   as a `let`-bound one does today.
2. Check time: a pass in `meow-meow-script` (beside the other two) walks
   the AST with a catalog and reports a component expression passed where a
   signature declares `Component`. Brushy runs it; the engine hands brushy
   its catalog along with the parser. Standalone brushy (no catalog) skips
   it.

Both: (1) removes the trap, (2) keeps it visible until (1) has run through
the existing scenes. The pass is also where the broader analyzer grows
(types per binding, per-name stacks for shadowing, vector math).

## A related trap: locals shadowing builders

Inside a component body, a call like `height(...)` resolves to a local
variable of that name before the builder: `let height = 1.05` in
`engineer_console` made the text box's `Style { height(...) }` fail with
"value is not callable: height". The check pass could report a local whose
name matches a builder of a component whose body is in its scope.

## Later

What still relies on component expressions staying AST nodes (the old UI
and editor paths, save and round-trip through `to_mms_ast`) is worth
listing; if evaluation always produced live components, this class of error
goes away entirely.

## Validation

- An evaluator test: `parent.attach(T { name = "x" })` attaches a live
  child; a component expression passed as a reference argument resolves.
- A brushy test: the same call is reported when (1) is off, with the line.
- `cargo test --test brushy` over every script stays clean.
