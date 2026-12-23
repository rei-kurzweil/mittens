//! The workspace's scripts pass brushy-brushy against the built-in allowlist
//! (`brushy-untyped.txt`): no new unannotated script, and no stale allowlist
//! entry. Scripts parse with the Mittens runtime, as the engine loads them.
use std::path::Path;

use brushy_brushy::{ALLOWLIST, check, parse_allowlist, scripts};

#[test]
fn workspace_scripts_follow_the_annotation_rule() {
    let configured = mittens_engine::scripting::runtime_config::build_mittens_runtime().unwrap();
    let runtime = configured.runtime();
    let parse = |source: &str| runtime.parse_program_block(source).map_err(|error| error.to_string());
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let report = check(root, &scripts(root), &parse_allowlist(mittens_engine::scripting::brushy::ALLOWLIST), &parse);
    let mut problems = Vec::new();
    for (file, findings) in &report.violations {
        for finding in findings {
            problems.push(format!("{file}:{}: {}", finding.line, finding.message));
        }
    }
    problems.extend(report.unparsed.iter().map(|(file, error)| format!("{file}: {error}")));
    problems.extend(report.now_clean.iter().map(|file| format!("{file}: passes now; remove it from {ALLOWLIST}")));
    problems.extend(report.missing.iter().map(|file| format!("{file}: in {ALLOWLIST} but missing; remove the line")));
    assert!(problems.is_empty(), "{} problem(s):\n{}", problems.len(), problems.join("\n"));
}
