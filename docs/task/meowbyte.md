# Meowbyte: a bytecode VM for MMS

Date: 2026-11-30

Status: in progress (steps 0–4 done; step 5, the resolver, next). Supersedes the 2026-11-26 "no VM yet, AOT first" note in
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

## Design focus (maintainer, 2026-12-01)

Three choices carry most of the expected speedup. Each step below serves one
of them, and each has a measurement that says whether it worked.

1. **Names resolve at compile time.** At runtime no variable is looked up by
   name and no scope is copied. The resolver (step 5) gives every name one
   home:
   - a local is a register in its function's frame;
   - a captured local is an upvalue (see the Lua rule below);
   - a module-level binding or import is a module slot;
   - captured locals follow Lua (maintainer, 2026-12-01): a captured local
     stays an ordinary register while its function runs, and closures reach
     it through an *open* upvalue (a register index, so the register file
     can grow). When the frame returns, or a block or loop iteration that
     declared it ends, `CLOSE` moves the value into a heap cell and the
     upvalue points there instead (*closed*). Closures that capture the
     same local share one upvalue through the session's open-upvalue list.
     The defining function never pays for capture; a cell is allocated only
     when a closure outlives the frame. Observable semantics are unchanged.
   - builtins and host operations are IDs fixed at compile time (no string
     matching, no `to_lowercase` per call).

   Step 3 is the tree walker's half: closures share cells instead of copying
   the visible scope at creation and on every call. Measure:
   `closure_call_bench`'s call and closure columns go flat (today 65.6 µs per
   call with 1,024 names in scope against 1.05 µs with none).
2. **A register VM, Lua 5 style.** Locals and temporaries are registers, so
   `a = b + c` is one `ADD a, b, c`:
   - one register file (`Vec<Value>`) per session; a call's frame is a window
     `[base, base + frame_size)`, so a call allocates nothing once the file
     has grown;
   - the compiler allocates temporaries stack-fashion above the locals;
   - a call puts the callee and its arguments in consecutive registers
     (`CALL a, argc, retc`), so there is no separate operand stack. This
     refines [`mms-bytecode-vm.md`](mms-bytecode-vm.md), which kept a stack
     for arguments and temporaries;
   - fixed 32-bit instructions (8-bit opcode, operands `A B C` or `A Bx`),
     constants in a per-chunk pool, a line table from statement spans
     (step 2);
   - dispatch is a `match` loop over the opcode.

   Measure: instructions executed per NPC callback, and the 2-NPC script
   time per frame (step 7).
3. **A small value that is cheap to copy.** The VM's value type is its own,
   at most 16 bytes, with a `size_of` test that fails if it grows:
   - immediate: null, bool, number (`f64`), unit values, component handles,
     type tags, and `vec2`/`vec3` (f32 lanes);
   - strings interned or held in the heap; tables, arrays, closures and
     cells are heap handles, so copying any value is a word copy, never a
     deep copy;
   - the heap is owned by the session and addressed by index handles (slot
     and generation), not `Arc<Mutex<…>>` and not `Rc`: scripts run on one
     thread at a time, but a session may move to a worker thread as a whole
     (`worker.rs`), so the heap moves with it and needs no locks. Freeing
     (reference counts in the heap, or mark and sweep between callbacks with
     registers, module slots and retained callbacks as roots) is decided in
     step 4;
   - `vec4`, quaternions and `mat4` don't fit in 16 bytes: they stay heap
     values until the vector instructions show whether a 24-byte value pays
     for itself.

   The tree walker keeps `mms::Value` as the reference implementation; the
   differential harness compares host request streams, not values, so the
   two value types never need to match. Values convert only at the
   `HostRequest` boundary.

## Priority (maintainer, 2026-11-30)

Until the compiler and VM run NPC scripts and are benchmarked against the
tree walker, work is limited to clearing what is in the way of that, or next
to it. No other script performance work in the meantime.

## Steps

0. **Baselines** (recorded 2026-11-30): `closure_call_bench` and `mms_scene_bench` results
   in [`docs/benchmarks/mms-interpreter.md`](../benchmarks/mms-interpreter.md),
   plus the interceptor CPU profile with `CONNECT=1` (2 NPCs:
   `callback_invoke` 3.02 ms per frame on 2026-11-30, after the shared link
   FrameTick). These are what the VM is measured against.
1. **Remove the legacy evaluator** (done 2026-12-01: evaluator deleted
   2026-11-30; the registry spawns crate trees and the engine's script
   value is plain data, so only `host.rs` converts evaluator values)
   ([legacy-world-evaluator-removal](legacy-world-evaluator-removal.md)):
   one evaluator, one value model. Its `RuntimeClosure`/`Value::Function`
   conversions in `src/scripting/host.rs` would otherwise have to follow
   the closure change.
2. **Source spans in the AST** (statements and expressions): needed for the
   VM's line tables, checker errors and audit locations. Statements done
   2026-12-01: `BlockStatement.spans` runs parallel to `statements`
   (`span_of(i)`, `Span::line_column`; `parse_program_block` for top
   level), never affects equality, and code-built blocks have none.
   Expression spans wait for the checker, which is their first consumer.
3. **Closures by reference + hoisting** in the tree walker (design focus 1).
   Tests: persistent captured writes, live reads, per-iteration loop
   bindings, forward `fn` references, no caller fallback. Then rerun
   `closure_call_bench`. Done 2026-12-01: no new test failures; call and
   closure cost are flat in scope size (1,024 names: call 65.6 → 1.39 µs,
   closure creation 166 → 0.70 µs; [results](../benchmarks/mms-interpreter.md)).
   Implementation
   (`evaluator_scopes.rs`, `tests/closure_semantics.rs`): every variable is
   a shared `Binding`; a closure captures the bindings of the outer names
   its body mentions; a call runs with only those and its parameters, so
   the caller's scopes are gone; blocks hoist `let`/`fn`/import names and
   create their functions at entry; a declared-but-unrun `let` is skipped by
   reads and reassignments, so an outer variable of the same name stays
   visible until it runs. A name nothing declares still evaluates to a
   symbolic identifier (used for flag arguments), not an error; the
   resolver can tell the two apart. Recursive local functions form a
   reference cycle (the VM heap's collector, step 4).
4. **Heap-only tables** (finish) and **heap arrays**, with their audit: the
   aliasing semantics both evaluators share. Also decide how the VM heap
   frees objects (design focus 3). Done 2026-12-01, no new test failures
   (`tests/heap_arrays.rs`):
   - the tree walker's heap was append-only (every table literal evaluated
     stayed allocated until the session ended); objects are now reference
     counted and freed with their last handle;
   - `[...]` is a heap array (`Object::Array`): `let b = a` aliases,
     closures and table fields share it, `xs[i] = v` writes through it
     (bounds-checked), `for` iterates a copy taken at loop start;
   - `==` on arrays compares contents, so `[1, 2] == [1, 2]` still holds;
     tables compare by identity as before;
   - the host boundary is one place, `Evaluator::dispatch`: requests and
     evaluation results leave as plain copies (`Value::detached`: arrays and
     tables become `Value::Array`/`Value::Map`), and arrays from the host
     become heap arrays (`Value::adopted`), so engine code is unchanged;
   - audit: all 28 `.push(` sites in `assets/` and `examples/` push to a
     fresh local or a table field, so none relied on arrays being copied.

   **VM heap freeing (decided):** tracing mark and sweep between callbacks,
   not reference counts. Cycles are ordinary in MMS (a state table holding
   a handler that captures the table; a recursive local `fn`), and
   reference counting never frees them; between callbacks no register is
   live, so the roots are just module slots, retained callbacks and session
   bindings. The tree walker keeps reference counting (and leaks those
   cycles) as the reference implementation.
   Incremental since 2026-12-01: the first paced collector paused a
   callback for 2 ms (interceptor, 2 NPCs); `Heap::step` now marks or
   sweeps a bounded slice per evaluation or callback (2048 objects plus
   twice the allocation since the last step), with an insertion write
   barrier (`Heap::barrier`) on stores into tables, arrays and upvalues,
   allocation during a collection born marked, and a root rescan before
   sweeping. That still paused 1.7 ms (each step about 0.25 ms of sweeping,
   7 callbacks a frame; 0.33 ms worst frame with collection off), so each
   step also stops after 50 µs (`Heap::step_until`), unless the heap holds
   more than 3x what survived the last collection (`Heap::behind`).
5. **Meowbyte 1: resolver** (design focus 1). Names to registers,
   upvalues and module slots; builtins and host operation IDs resolved once.
6. **Meowbyte 2: chunks, register compiler, VM** (design focus 2 and 3)
   behind a switch, untyped (dynamic values), with the differential harness
   (tree walker and VM produce the same host request stream and errors for
   every example and test scene).

### Slices for steps 5 and 6

Each slice is testable on its own; the first three need no engine changes.

| Slice | Scope | Tested by |
|---|---|---|
| **A. Resolver** | Per function: locals to registers, hoisting (block pre-declaration), module slots, upvalue descriptors (from the parent's register or the parent's upvalue, as in Lua), which locals are captured and where `CLOSE` goes (returns, block exits, each loop iteration), builtins and host operations to IDs; a list of names nothing declares | A resolution dump per identifier (`Local(r3)`, `Upvalue(1)`, `Module(7)`, `Builtin(len)`, `Unresolved`), golden tests; unresolved names across `assets/` and `examples/` reported |
| **B. Value and heap** | The VM value (≤ 16 bytes, `size_of` test), the session heap (index + generation handles; tables, arrays, closures, closed upvalue cells, strings), mark and sweep between callbacks, conversion to and from `mms::Value` at the boundary | Unit tests: size, handle reuse after free, cycle collection, round trips |
| **C. Chunks** | Instruction encoding (32-bit, `A B C` / `A Bx`), constant pool, line table from statement spans, a disassembler | Encode/decode round trips; disassembly golden tests |
| **D. Core VM** | Compiler and dispatch loop for locals, arithmetic, comparison, `if`/`while`/`for`, tables, arrays, index and field access, script calls and returns, `assert`/`print`/`len`/`range`/`push`, `Math` | The tree walker's pure-language tests (`Hostless`) run on both; results compared |
| **E. Closures** | `CLOSURE`, `GETUPVAL`/`SETUPVAL`, the open-upvalue list, `CLOSE` | `tests/closure_semantics.rs` and `tests/heap_arrays.rs` pass on the VM |
| **F. Host calls** | Component method calls, queries, `on(...)` (callbacks are VM closures), host APIs, imports and modules | Hostless and `StandardHost` tests on both evaluators |
| **G. Component expressions** | `T { ... }` bodies, builder calls, properties, deferred keyframe bodies; trees built by the VM | Materialization tests compare trees from both evaluators |
| **H. Switch and differential harness** | A per-session switch; run every example and test scene on both and compare host request streams and errors | The harness over `examples/` and the scene tests |

Then step 7, the NPC benchmark (interceptor with 2 NPCs needs D–H).

Progress: A, B and C done 2026-12-01 (all crate tests pass), in
`crates/meow-meow-script/src/vm/` (`resolve.rs`; `value.rs`, `heap.rs`,
`convert.rs`; `chunk.rs`). The resolver records uses in traversal order
(hoisted functions at block entry, then statements); the compiler (D) walks
the same order. The audit `vm_resolver_audit` (Mittens, ignored test) lists
unresolved names across every script in `target/vm-resolver-audit.md`.
Audit (2026-12-01): 418 scripts, 0 unresolved names, so no standard flag
list is needed yet; the 2 unparsed files are the known broken examples.

D and E done 2026-12-01 (all crate tests pass on both evaluators): `vm/compile.rs` (resolves while
emitting, through the resolver's scope primitives) and `vm/machine.rs`
(`Vm`: frames over one register file, Lua-style open/closed upvalues,
native number arithmetic with the tree walker's `binary_values` for other
operand types, builtins, module slots kept across `eval`s, mark and sweep
after each evaluation). Host features compile to code that fails when
reached. `tests/closure_semantics.rs` and `tests/heap_arrays.rs` run every
script on both evaluators.

F1 done 2026-12-01 (`tests/vm_host.rs` passes on both evaluators): `Session::use_vm()` routes evaluation,
callback invocation, callback release and component-field pruning to the
VM, which parses with the session's runtime. `vm/host_calls.rs` follows the
tree walker's paths for component methods and script fields, `query`,
`query_all` and `->`, `on`/`on_global` with VM closures as callbacks and
`binding.bypass`/`remove`, and namespace and top-level host APIs.
`tests/vm_host.rs` runs each case on both evaluators.

F2 done 2026-12-01 (tests pass on both evaluators): each imported module has its own slot
table (`Module`; 0 is the session's program), loaded through
`HostRequest::LoadSource` relative to the importer's identity, run once and
cached by identity; closures and frames carry their module. `IMPORTMODULE`
and `GETEXPORT` read exported names only. `import ast` and positional
imports wait for G (they import component templates).

G done 2026-12-01 (tests pass on both evaluators): component expressions compile to
`TREE`/`TREEOP`/`TREEADD`/`TREEEND` (header constructor and builder calls,
body builder calls, properties with the tree walker's capture rule and
props-only bodies, children, attached live components, positionals, then
catalog validation); deferred bodies (`Keyframe`) compile to closures kept
as session callbacks (`TREEDEFER`) with per-statement `PHASEGUARD`s for the
audio/visual passes; `LIVE` registers trees in `let`s, reassignments and
function returns; `STMTVALUE` emits top-level trees (not while an import
runs) and attaches live components. `tests/vm_components.rs` compares the
trees both evaluators send. Not yet: `import ast` and positional imports
(module templates).

H done 2026-12-01: `MMS_VM=1` (or any value but `0`)
starts every retained Mittens scene session on the VM
(`runner::new_session`; tests use `runner::with_vm`), so
`MMS_VM=1 cargo run --release -- load examples/x.mms` runs a scene on it.
`vm_differential` (ignored test) loads every example on both evaluators and
compares load errors, queued intents and the world's components by type and
name; report in `target/vm-differential.md`. First full run: 128 of 129 examples
build the same scene on both evaluators, none panic; the other,
`pipe-demo.mms`, fails on both (`|>` is unimplemented in either), only the
message differs. Fixed on the way: field names past 256 constants in one
function (GETFIELDR/SETFIELDR), `import ast` and positional imports, error
wording. Still to do: G's leftovers above (component expressions, registration of returned
trees, keyframe bodies and their phase split), H (the switch in Mittens
and the example harness).
7. **Benchmark NPC scripts** on both: the interceptor profile (2 NPCs,
   `CONNECT=1`) and `mms_scene_bench`, VM against tree walker.
8. **Types**: annotations required (below), the checker, then typed
   instructions; **Meowbyte 3: vector instructions** (below).
9. Switch scenes to the VM; keep the tree walker as the reference.

## Required type annotations (maintainer, 2026-11-30)

Annotations become required instead of optional (reverses the "gradual"
rule in `crates/meow-meow-script/docs/draft/type-system-epic.md`), so the
compiler knows types without runtime checks:

- required: function parameters and return types, `let` without an
  initializer, exported bindings;
- inferred: `let` with an initializer;
- `any` for values that really are dynamic (untyped host results).

A checker enforces it for every file except those on a migration list
(today's scripts), which may only shrink, as
`src/scripting/legacy_evaluator_guard.rs` does for legacy references.
The lint and the list are [brushy-brushy](brushy-brushy.md) (CLI in
`crates/brushy-brushy`, list in `brushy-untyped.txt`).
Prerequisites: AST spans (step 2), annotation parsing, typed host bindings
in `RuntimeSpec`, the checker ([mms-static-analyzer](mms-static-analyzer.md)).
The untyped VM (step 6) doesn't wait for this.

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
