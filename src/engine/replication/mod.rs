//! Replicated transforms (docs/task/replicated-transforms.md): which machine
//! owns each shared object, and what each has to be told about it. No ECS and
//! no socket here; `ReplicationSystem` connects this to both.
mod protocol;
mod table;
#[cfg(test)]
mod tests;

pub use protocol::{MAX_BODY, MAX_ID_BYTES, Place, Sample};
pub use table::{Claim, Received, ReplicationEvent, ReplicationTable};
