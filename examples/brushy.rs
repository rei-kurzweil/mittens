//! brushy-brushy with the Mittens vocabulary: scripts parse exactly as the
//! engine parses them (its components, namespaces and static APIs, from
//! `build_mittens_runtime`).
//!
//!   cargo run --example brushy -- check [PATH...]
//!
//! Run it after adding or changing `.mms` files (AGENTS.md).
use std::process::ExitCode;

fn main() -> ExitCode {
    let configured = mittens_engine::scripting::runtime_config::build_mittens_runtime()
        .expect("the Mittens runtime specification is valid");
    let runtime = configured.runtime();
    let parse = |source: &str| runtime.parse_program_block(source).map_err(|error| error.to_string());
    brushy_brushy::cli::run(std::env::args().skip(1), &parse)
}
