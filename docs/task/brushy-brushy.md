# brushy-brushy: MMS linter with a shrink-only exemption list

Date: 2026-12-01

Status: first slice done 2026-12-01 (`crates/brushy-brushy`); 343 of 435
scripts are on the allowlist.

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
- **Built-in list**: the binary compiles `brushy-untyped.txt` in
  (`BUILT_IN_ALLOWLIST`), so `check` needs no `--allowlist`; the flag adds
  a list (a file is exempt if either names it). Checking another project against the built-in
  list skips the stale-entry check.
- **CLI**: `brushy-brushy check [--root DIR] [--allowlist FILE] [PATH...]`
  (exit 1 on problems) and `brushy-brushy allowlist --write` (adopt once).
  Parses with any uppercase name as a component (the standard runtime's
  policy), so it needs no host catalog.
- **Guard**: `cargo test -p brushy-brushy` runs the check over the workspace.

## Next

1. Type names: check annotation names against `types` tags, component
   types and `any`; array and function types (`[str]`, `fn(f32): bool`).
2. Event types, so callback parameters can be annotated and the anonymous
   exemption narrowed.
3. The checker ([mms-static-analyzer](mms-static-analyzer.md)): names
   (meowbyte's resolver already lists unresolved ones), catalog calls,
   arity, then types; needs expression spans.
