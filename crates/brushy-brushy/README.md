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

Scripts written before the rule, and newer ones not annotated yet, are
listed in `brushy-untyped.txt` at the workspace root, the built-in list:
Mittens compiles it into the engine, so `check` uses it with no flags, from
any directory (the crate's own binary reads it from the working directory). `--allowlist FILE` adds a
list: a file is exempt if either list names it. A listed file may break the rule; any other may not. The list
only shrinks: when a listed file passes, or is deleted, `check` fails until
its line is removed (and the tool is rebuilt).

Linting needs the host's vocabulary to parse: which names are components,
namespaces (`GraphicsSettings`) and static APIs. In this repository, run it
through the engine's `brushy` subcommand, which parses with the Mittens
registries:

```
cargo run --release -- brushy check                          # every script
cargo run --release -- brushy check examples/interceptor.mms
cargo test --test brushy                                     # the same, as a test
```

The crate's own binary (`cargo run -p brushy-brushy -- check`) parses with
no host vocabulary (any uppercase name is a component), for projects on the
standard runtime; Mittens scripts that use settings namespaces don't parse
that way. Hosts call `brushy_brushy::cli::run(args, allowlist, &parse)` with
their own allowlist text and parse function (`cli::run_status` returns the
exit status as a number).
