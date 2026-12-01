//! Meowbyte: the MMS bytecode VM (docs/task/meowbyte.md, steps 5 and 6).
//!
//! - [`resolve`]: names to registers, upvalues and module slots (slice A);
//! - [`value`], [`heap`], [`convert`]: the 16-byte value, the session heap
//!   and the host boundary (slice B);
//! - [`chunk`]: instruction encoding, constants, line table and disassembly
//!   (slice C).
//!
//! Nothing here runs scripts yet; the compiler and dispatch loop are slices
//! D and E.
pub mod chunk;
pub mod convert;
pub mod heap;
pub mod resolve;
pub mod value;
