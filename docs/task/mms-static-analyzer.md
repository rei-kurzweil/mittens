# Task: MMS static analyzer (`mms check`)

## Status

Proposed, not implemented.

## Problem

Name and API mistakes in MMS surface only when the faulty code runs, often
deep inside a callback, and the error aborts the rest of that callback.

Motivating case (2026-11-28): `for` loops did not bind their variable in the
parser, so in

```mms
for text in control.query_all("text") { text.set_text(add_label()) }
```

`text` parsed as the `Text` component (component names match
case-insensitively unless bound), and `text.set_text(...)` became a call to an
unknown `Text` constructor. It failed only when `refresh_count_label()` ran at
the end of the interceptor's `spawn_one`, which aborted `spawn_npcs(2)` after
the first NPC. Every "2 NPC" benchmark had measured one NPC. The parser now
binds `for` variables (`parser.rs`,
`for_binding_shadows_a_component_name_in_its_body_only`), but nothing would
have flagged the error at load time.

## Outcome

A load-time pass over parsed MMS that reports, with file, line and column:

1. **Name resolution.** An identifier parsed as a component while a binding
   of the same name (`let`, parameter, `for`, import) is in scope, and
   identifiers bound nowhere (no binding, import, builtin, component or
   namespace).
2. **Catalog checks.** Unknown components, constructors and builder calls,
   checked against the runtime catalog (`spec.constructors` and the
   signatures `validate_args` already uses at evaluation time), so
   `Text.set_text` fails at load rather than inside a callback.
3. **Arity.** Calls to locally defined functions with the wrong number of
   arguments, where the callee resolves statically.
4. **Types, later.** Once type annotations land, check annotated `let`s,
   parameters, returns and struct/tag fields (`import { vec3 } from "types"`
   tags already describe payload shapes), and propagate known component
   method return types from the catalog.

Out of scope for the first slice: dynamic table keys (`options["x"]`),
methods on handles whose component type is not known statically, and
anything needing evaluation.

## Approach

- An AST pass beside `block_effect_analyzer.rs` in `meow-meow-script`, with
  a scope stack that mirrors the parser's `bound_names` handling (block, fn
  parameters, `for`). It reports diagnostics and never changes the AST.
- The catalog is an input, so the crate stays host-agnostic; the Mittens
  host passes its `ConfiguredRegistry` catalog.
- Tokens need spans carried into the AST nodes the analyzer reports on, if
  they are not there yet.
- Entry points: an `mms check <files…>` subcommand on the existing MMS CLI,
  and a Rust test that checks every `.mms` under `assets/` and `examples/`
  so regressions fail `cargo test`. Start with warnings, then make errors
  fatal once the tree is clean.

## Validation

- Unit fixtures per diagnostic, including the `for text in … { text.set_text }`
  case with the parser fix reverted (it must be reported) and with it
  applied (clean).
- The tree-wide test passes with zero errors, or an explicit, commented
  allowlist.
- Load-time cost: measure parse + check time on `examples/interceptor.mms`
  and its imports; the check runs once per load, never per frame.
