# brushy-brushy: MMS linter with a shrink-only exemption list

Date: 2026-12-01

Status: first slice done 2026-12-01 (`crates/brushy-brushy`); 343 of 435
scripts are on the allowlist. Slice 2 (2026-12-21, unbuilt): `->` return
types, `type` declarations, skipped gitignored folders.

Implements the lint half of [meowbyte](meowbyte.md)'s required type
annotations: a CLI that checks annotations are present, and a list of the
scripts written before the rule that may skip them.

## Slice 1 (implemented)

- **Syntax** (`meow-meow-script`), postfix as in
  `crates/meow-meow-script/docs/draft/typed-declarations-and-functions.md`:
  `let speed: f32 = 2.0`, `export let label: str = "x"`,
  `fn scale(v: vec3, by: f32) -> vec3 { ... }`. Stored as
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

## Slice 2 (2026-12-21, written without a toolchain; build and test)

- **Return types use `->`** (`fn scale(v: vec3) -> vec3`); `): vec3` no
  longer parses. The `|>` pipe (never evaluated) and the `->` query operator
  are removed from meow-meow-script, with `QueryDesugarTransform` (never
  applied) and the VM `QUERY` opcode. Breaking: meow-meow-script 0.13.0.
- **`type` declarations** name an options-table shape for annotations:
  `type RadioTowerOptions = { morning?: bool, view?: str }` then
  `fn radio_tower_scene(options: RadioTowerOptions)`. `name?:` marks an
  optional field (absent reads give null); field types are names or nested
  records. `Statement::TypeDecl`, `TypeField::optional`. Type-only: both
  evaluators skip the statement and bind nothing, so `type` names are not
  values and `export type` is a parse error for now. `type` is a word, not a
  keyword (`type Name =` on one line), so `type` stays usable as a name.
  Runtime record types (`{ a: f32 }`, material schemas) reject `?`.
- **Vocabulary in use**: `f32`, `vec2`/`vec3`/`vec4`, `str`, `bool`, `any`,
  `cube`, and the file's `type` names. Nothing checks this yet (Next 1).
- **Scripts** skips hidden directories (`.git`, `.games`), `local` folders
  and `benchmarks/` (engine output); all are gitignored, so a fresh clone
  checks what a working copy does. Their allowlist lines, and lines for
  deleted scripts, are gone.

## Slice 3 (2026-12-21, unbuilt): the engine's vocabulary

The workspace run parsed with no host vocabulary, so every script using a
settings namespace or static API (`GraphicsSettings.bloom.toggle(false)`,
`Profile.enabled()`) failed to parse. Linting now takes a parse function
(`lint_program`, `check(.., parse)`, `cli::run(args, parse)`); Mittens
passes `Runtime::parse_program_block` from `build_mittens_runtime`, so
brushy reads scripts exactly as the engine does: `cargo run --example
brushy -- check`, and `cargo test --test brushy` (replacing the crate's own
repository test). `parse_open` is the no-vocabulary fallback for the crate's
binary.

The 111 scripts written after the rule but never annotated are listed in
their own section of `brushy-untyped.txt`, to be annotated area by area
with evidence for every narrowed type. AGENTS.md says to run brushy after
changing `.mms` files.

## Next

1. Type names: check annotation names against the vocabulary above (and
   `type` names in scope), so typos fail; array and function types (`[str]`,
   `fn(f32) -> bool`), nullable returns (`-> vec3?`) so functions that
   return null on some paths can say more than `any`.
   Decisions the first annotated scripts already lean on: record types are
   open (callers pass wider tables: `plasma_rifle` hands its whole
   `PlasmaRifleOptions` to `plasma_tuning(options: PlasmaTuningOptions)`);
   typed records may be indexed by a runtime key (`options[field]` over a
   list of field names in `apply_tuning`); parameters defaulted from null
   (`glow_splat`'s `intensity: f32`) need `f32?` or a default form.
1b. Exporting and importing `type` declarations, so an options type can be
   shared (needs a type-only export that the runtime ignores).
2. Event types, so callback parameters can be annotated and the anonymous
   exemption narrowed.
3. The checker ([mms-static-analyzer](mms-static-analyzer.md)): names
   (meowbyte's resolver already lists unresolved ones), catalog calls,
   arity, then types; needs expression spans.
