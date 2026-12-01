# brushy-brushy: MMS linter with a shrink-only exemption list

Date: 2026-12-01

Status: first slice implemented, unbuilt (`crates/brushy-brushy`).

Implements the lint half of [meowbyte](meowbyte.md)'s required type
annotations: a CLI that checks annotations are present, and a list of the
scripts written before the rule that may skip them.

## Slice 1 (implemented)

- **Syntax** (`meow-meow-script`), postfix as in
  `crates/meow-meow-script/docs/draft/typed-declarations-and-functions.md`:
  `let speed: f32 = 2.0`, `export let label: str = "x"`,
  `fn scale(v: vec3, by: f32): vec3 { ... }`. Stored as
  `AssignmentStatement::ty` and `Expression::Function::annotations`
  (`None` when absent); the unparser prints them; evaluation ignores them.
- **Rule**: named functions (`fn f` and `let f = fn`) annotate every
  parameter, and their return type when their own body has `return expr`;
  exported `let`s annotate their type. Anonymous functions are exempt.
- **Allowlist** `brushy-untyped.txt` at the workspace root. A listed file may
  break the rule; a listed file that passes or no longer exists is an error
  until its line is removed, so the list only shrinks.
- **CLI**: `brushy-brushy check [--root DIR] [--allowlist FILE] [PATH...]`
  (exit 1 on problems) and `brushy-brushy allowlist --write` (adopt once).
  Parses with any uppercase name as a component (the standard runtime's
  policy), so it needs no host catalog.
- **Guard**: `cargo test -p brushy-brushy` runs the check over the workspace.

## Next

1. Generate and commit `brushy-untyped.txt` (`cargo run -p brushy-brushy --
   allowlist --write --root .`).
2. Type names: check annotation names against `types` tags, component
   types and `any`; array and function types (`[str]`, `fn(f32): bool`).
3. Event types, so callback parameters can be annotated and the anonymous
   exemption narrowed.
4. The checker ([mms-static-analyzer](mms-static-analyzer.md)): names
   (meowbyte's resolver already lists unresolved ones), catalog calls,
   arity, then types; needs expression spans.
