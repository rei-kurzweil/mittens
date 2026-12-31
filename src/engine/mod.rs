pub mod app_launch;
pub mod benchmark;
#[cfg(feature = "desktop")]
pub mod cli;
pub mod ecs;
pub mod graphics;
pub(crate) mod actor_avatars;
pub(crate) mod network_settings;
pub mod repl;
pub(crate) mod replication;
pub(crate) mod startup_trace;
pub mod transform;
pub mod universe;
pub mod user_input;
pub mod udp;
pub mod udp_channels;
pub mod vr_perf;
pub mod frame_timings;
#[cfg(feature = "desktop")]
pub mod windowing;

#[cfg(feature = "desktop")]
pub use cli::CLI;
pub use transform::{TransformMatrix, TransformSpace, TransformTrs, TransformTrsError};
pub use universe::Universe;
#[cfg(feature = "desktop")]
pub use windowing::Windowing;

/// Engine-level error type placeholder.
#[derive(Debug)]
pub enum EngineError {
    Windowing(String),
}

pub type EngineResult<T> = Result<T, EngineError>;
pub mod runtime_assets;

pub(crate) mod update_phases;
#[cfg(test)]
pub(crate) mod update_cpu_profile;
#[cfg(not(test))]
#[path = "update_cpu_profile_off.rs"]
pub(crate) mod update_cpu_profile;
