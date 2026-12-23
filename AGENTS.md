# Implementation guidelines

- Keep source files focused on cohesive responsibilities. File length is a
  review signal, not an automatic split threshold.
- Before adding to a file that appears oversized, create or update a ticket
  under `docs/task/` proposing a responsibility-based split, including relevant
  performance constraints and validation. Continue the requested scoped change
  without automatically performing that split; implement it when explicitly
  requested or approved.
- Avoid unrelated refactors solely to meet line-count targets, and avoid tiny
  per-function or per-primitive modules when a coherent component-family module
  is the better boundary.
- Module splits must preserve performance: retain batched/direct hot paths,
  avoid introducing per-draw allocations, repeated resource/pipeline creation,
  or runtime dispatch just to separate files. Measure meaningful changes.
- The new Android scene renderer lives in `android/` and initially supports
  generic custom material definitions only, with an opaque/albedo surface base.
  Do not add legacy material pipelines or silent legacy fallbacks.
- Target the XR2 GPU's hardware tiling through attachment lifetime/load/store,
  transient/lazy memory where supported, and avoiding unnecessary copies and
  intermediate targets. Treat new rendering features as explicit scope changes.

# Meow Meow Script

- After adding or changing `.mms` files, run brushy-brushy on them:
  `cargo run --release -- brushy check <files>` (the engine's `brushy`
  subcommand; it parses with the engine's components, namespaces and static
  APIs). `cargo test --test brushy` checks
  every script in the repository.
- New and changed scripts follow brushy's annotation rule: named functions
  type every parameter (`x: f32`) and, when they return a value, their
  return type (`-> vec3`); exported `let`s are typed. Options tables get a
  `type` declaration (`type LampOptions = { color: vec4, height?: f32 }`).
- Narrow a type only when the function body and its callers show it;
  otherwise use `any`. Don't guess types to make the check pass.
- Don't add files to `brushy-untyped.txt`; remove a file's line once it is
  annotated.
