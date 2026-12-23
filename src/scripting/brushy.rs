//! brushy-brushy with the Mittens vocabulary: scripts parse exactly as the
//! engine parses them (its components, namespaces and static APIs, from
//! `build_mittens_runtime`).
//!
//!   cargo run --release -- brushy check [PATH...]
//!
//! Run it after adding or changing `.mms` files (AGENTS.md).

/// The workspace's allowlist of scripts written before the annotation rule,
/// compiled in: `check` always exempts them. Rebuilding picks up edits.
pub const ALLOWLIST: &str = include_str!("../../brushy-untyped.txt");

/// Run brushy-brushy's command line on `args` (after `brushy`), parsing as
/// the engine does; returns the exit status (0 clean, 1 problems, 2 usage).
pub fn run(args: impl IntoIterator<Item = String>) -> u8 {
    let configured = super::runtime_config::build_mittens_runtime()
        .expect("the Mittens runtime specification is valid");
    let runtime = configured.runtime();
    let parse = |source: &str| runtime.parse_program_block(source).map_err(|error| error.to_string());
    brushy_brushy::cli::run_status(args, ALLOWLIST, &parse)
}
