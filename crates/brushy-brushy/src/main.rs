//! brushy-brushy: Meow Meow Script linter (see `cli` for the commands).
//!
//! This binary parses with no host vocabulary, so a host's namespaces and
//! static APIs don't parse; in the Mittens repository use
//! `cargo run --example brushy -- check`, which parses as the engine does.
use std::process::ExitCode;

fn main() -> ExitCode {
    brushy_brushy::cli::run(std::env::args().skip(1), &brushy_brushy::parse_open)
}
