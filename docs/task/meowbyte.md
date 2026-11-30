# Meowbyte: a bytecode VM for MMS

Date: 2026-11-30

Status: planning. Supersedes the 2026-11-26 "no VM yet, AOT first" note in
[`mms-bytecode-vm.md`](mms-bytecode-vm.md): Mittens builds a bytecode VM
("meowbyte") inside `crates/meow-meow-script`, after the VM-friendly
prerequisites below. That ticket's proposal (slots, chunks, host calls at the
boundary, value representation, differential tests) still applies; an AOT
tier can follow later on the same value model.

## Why now

The interceptor profile (2026-11-30, GTX 1080, 2 NPCs, a connected peer):
3.0 ms of `callback_invoke` per frame, almost all interpreter time. Removing
12 near-empty FrameTick callbacks saved 0.89 ms, about 70 µs each, because
every call and callback clones the closure's captured environment
(`evaluator.rs`, `self.scopes.push((*captured_env).clone())`).

## Semantics decided first (VM-friendly)

The VM implements these; the tree walker changes to them first so both agree.

1. **Closures capture variables by reference** (shared cells, as in
   JavaScript). A closure reads a captured variable's current value and its
   writes persist. Today it reads the value at closure creation and its writes
   land in a per-call copy and are lost.
2. **Fresh loop bindings.** `for x in ...` binds a new `x` per iteration, so
   handlers created in a loop keep their own value (as today).
3. **Lexical scoping only, with hoisting.** Each block's `let` and `fn`
   declarations are bindings from the start of the block; `fn` declarations
   are initialized at block entry (mutually recursive helpers in any order),
   `let` bindings at their statement. Today a name missing from a closure's
   snapshot falls back to the *caller's* scopes (dynamic scoping); scripts rely
   on it for helpers defined later in the file (`interceptor_range.mms`:
   `spawn_one` calls `add_actor`). Hoisting replaces that fallback, which is
   then removed.
4. **Tables are heap objects only** ([`mms-tables-as-heap-objects-only.md`](mms-tables-as-heap-objects-only.md)).
5. **Arrays are heap objects** ([`mms-shared-array-values.md`](mms-shared-array-values.md)):
   `let b = a` aliases. Vectors (below) stay values.

### Script audit

`closure_semantics_audit` (an ignored test in `src/scripting`) parses every
`.mms` file with the real parser and lists:

- **lost writes**: a function assigns a variable declared outside it (today
  the write is dropped after the call; with cells it persists);
- **stale reads**: a closure reads an outer variable that is reassigned after
  the closure is created, or inside a loop around it (today it sees the old
  value);
- **dynamic lookups**: a closure uses a name that no enclosing block declares
  even with hoisting (only the caller's scopes provide it today).

Each listed site is fixed in the script or confirmed harmless before the
semantics change.

First run (2026-11-30, 413 scripts): one real lost write,
`android/examples/sakura-stage.mms` (`editor_icons_ready`: the handler
re-ran its query and emissive switch every frame), now a table field. No
stale reads and no dynamic lookups once declarations are hoisted (forward
helper calls such as `spawn_one` → `add_actor` resolve lexically). Two
examples don't parse, unrelated to this change: `examples/html-layout.mms`
(`HtmlElement.body {`) and `examples/ik-rest-pose-vr.mms`.

## Steps

Before anything else (maintainer, 2026-11-30): remove the legacy evaluator,
per [legacy-world-evaluator-removal](legacy-world-evaluator-removal.md).
Its `RuntimeClosure`/`Value::Function` conversions in `src/scripting/host.rs`
would otherwise have to follow the closure change.

0. **Baselines**: `closure_call_bench` and `mms_scene_bench` results recorded
   in [`docs/benchmarks/mms-interpreter.md`](../benchmarks/mms-interpreter.md),
   plus the interceptor CPU profile.
1. **Closures by reference + hoisting** in the tree walker, after the audit.
   Tests: persistent captured writes, live reads, per-iteration loop
   bindings, forward `fn` references, no caller fallback.
2. **Heap-only tables** (finish).
3. **Heap arrays**, with their script audit.
4. **Meowbyte 1: resolver.** Names to local slots, upvalue cells and module
   slots; builtins and host operation IDs resolved once. The tree walker can
   use the resolved slots as well.
5. **Meowbyte 2: chunks, compiler, VM** behind a switch, with the
   differential harness (tree walker and VM produce the same host request
   stream and errors for every example and test scene).
6. **Meowbyte 3: vector instructions** (below).
7. Switch scenes to the VM; keep the tree walker as the reference.

## Vector and matrix instructions

MMS math today is arrays of numbers and hand-written quaternion code in
scripts. Meowbyte gets unboxed vector values and native instructions:

- **Values**: `vec2`, `vec3`, `vec4` (also quaternions) and `mat4` as
  immediate values (types already exist as tags in `types.rs`), not heap
  arrays; f32 components, matching the engine (transform channels, UDP
  samples), with scalar numbers staying f64.
- **Instructions** (register form, `op dst, a, b`):
  - component-wise `vadd`, `vsub`, `vmul`, `vscale` (vector × scalar),
    `vneg`, `vmin`, `vmax`, `vlerp`;
  - `dot`, `cross`, `length`, `length_sq`, `distance`, `normalize`;
  - `mat4_mul`, `mat4_mul_vec4`, `mat4_transform_point`,
    `mat4_transform_dir`, `mat4_inverse`, `mat4_transpose`;
  - `quat_mul`, `quat_rotate` (vector by quaternion), `quat_conj`,
    `quat_slerp`, `quat_from_euler`, `quat_from_axis_angle`, `quat_yaw`;
  - `swizzle` / lane get and set (`v.x`, `v.xz`).
- **Source**: operators on vector-typed values (`a + b`, `a * 2.0`) and named
  functions (`dot(a, b)`, `cross(a, b)`, `Quat.rotate(q, v)`, `m * v`). The
  tree walker gets the same functions natively first, so scripts can move off
  hand-written math before the VM, and the differential harness checks both.
- **Implementation**: the engine's math (`crate::utils::math`) or a SIMD crate
  behind one module, so instructions don't allocate. Transform reads and
  writes (`trs()`, `world_trs()`) return and accept vector values directly.

## Constraints

- No per-instruction allocation for numbers, vectors, bools, null and
  component handles; strings interned.
- Host calls stay at the `HostRequest` boundary, resolved by operation ID.
- Error messages keep source line and column (line table per chunk).
- Deferred phases (audio, visual, keyframes) stay a host-side gate.
