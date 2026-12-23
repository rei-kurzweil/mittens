//! brushy-brushy: Meow Meow Script linter (see `cli` for the commands).
//!
//! This binary parses with no host vocabulary, so a host's namespaces and
//! static APIs don't parse; in the Mittens repository use
//! `cargo run --release -- brushy check`, which parses as the engine does.
//! Its built-in allowlist is the working directory's `brushy-untyped.txt`,
//! when there is one.
use std::process::ExitCode;

fn main() -> ExitCode {
    let built_in = std::fs::read_to_string(brushy_brushy::ALLOWLIST).unwrap_or_default();
    brushy_brushy::cli::run(std::env::args().skip(1), &built_in, &brushy_brushy::parse_open)
}
