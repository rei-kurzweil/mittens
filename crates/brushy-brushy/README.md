# brushy-brushy

A Meow Meow Script linter. Its first rule supports the meowbyte VM
(`docs/task/meowbyte.md`, "Required type annotations"):

- named functions annotate every parameter (`fn scale(v: vec3, by: f32)`);
- named functions that return a value annotate the return type
  (`fn scale(...) -> vec3`);
- exported `let`s annotate their type (`export let speed: f32 = 2.0`).

Anonymous functions (event callbacks) are exempt until event types exist.

Options tables get a `type` declaration (type-only; erased at runtime):

```
type LampOptions = {
    color: vec4
    height?: f32   // optional: may be left out
}

fn lamp(options: LampOptions) { ... }
```

Hidden directories, `local` folders and `benchmarks/` are skipped (they're
gitignored).

Scripts written before the rule are listed in `brushy-untyped.txt` at the
workspace root, which is compiled into the binary as the built-in list:
`check` uses it with no flags, from any directory. `--allowlist FILE` adds a
list: a file is exempt if either list names it. A listed file may break the rule; any other may not. The list
only shrinks: when a listed file passes, or is deleted, `check` fails until
its line is removed (and the tool is rebuilt).

```
cargo run -p brushy-brushy -- check
cargo run -p brushy-brushy -- check --root . examples/interceptor.mms
cargo run -p brushy-brushy -- allowlist --write --root .   # once, when adopting the rule
```

`cargo test -p brushy-brushy` runs the same check over the workspace.
