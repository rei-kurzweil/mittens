//! Meowbyte: the MMS bytecode VM (docs/task/meowbyte.md, steps 5 and 6).
//!
//! - [`resolve`]: names to registers, upvalues and module slots (slice A);
//! - [`value`], [`heap`], [`convert`]: the 16-byte value, the session heap
//!   and the host boundary (slice B);
//! - [`chunk`]: instruction encoding, constants, line table and disassembly
//!   (slice C);
//! - [`compile`], [`machine`]: the compiler and the VM for the language core
//!   and closures (slices D and E). Host features (components, queries,
//!   imports, `on`) arrive in slices F and G.
pub mod chunk;
pub mod compile;
pub mod convert;
pub mod heap;
pub mod machine;
pub mod resolve;
pub mod value;

pub use machine::Vm;
