# Tokens (v1)

This document defines:

1. The **lexical tokens** of Meow Meow Script (MMS).
2. How **component aliases** (short names) work in component expressions.

## 1) Lexical tokens

### Whitespace and comments

- Whitespace is ignored except as a separator.
- Line comment: `// ...` to end-of-line.
- Block comment: `/* ... */` (not nestable).

### Identifiers

- Identifiers are case-sensitive.
- Practically: `[A-Za-z_][A-Za-z0-9_]*` (matching current tokenizer behavior).

### Literals

- String: `"..."` with escapes: `\"`, `\\`, `\n`, `\r`, `\t`.
- Number: parsed as `f64`.
- Keywords: `true`, `false`, `null`.

### Punctuation

`{ } ( ) [ ] , . = ;`

### Keywords

Reserved words (cannot be used as identifiers):

- `let`, `if`, `else`, `return`, `new`, `true`, `false`, `null`

### Source of truth

The canonical Rust definitions live in:

- [src/meow_meow/token.rs](src/meow_meow/token.rs)

## 2) Component aliases (short names)

Component expressions start with a component type identifier:

```txt
T { TXT { "hi" } }
```

The language defines no component names and no short names. A host
declares its components on its `RuntimeSpec`, and may give each one aliases
(`ComponentBuilder::alias`); an alias resolves to its component wherever the
canonical name would.

Mittens' short names (`T` for `Transform`, `PL` for `PointLight`, `TL` for
`TubeLight`, ...) are one table in the engine:
`src/scripting/component_shortforms.rs`.

### Collision rules

- Aliases are case-sensitive.
- If an identifier is both a shortform and a canonical component name, **the canonical name wins** (recommended), or the host registry can resolve after expansion.
- If two aliases collide, the host must change one (no implicit shadowing).
