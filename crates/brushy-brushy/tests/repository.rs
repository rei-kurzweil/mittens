//! The workspace's scripts pass brushy-brushy against `brushy-untyped.txt`:
//! no new unannotated script, and no stale allowlist entry.
use std::path::Path;

use brushy_brushy::{ALLOWLIST, check, parse_allowlist, scripts};

#[test]
fn workspace_scripts_follow_the_annotation_rule() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let allowlist_path = root.join(ALLOWLIST);
    let text = std::fs::read_to_string(&allowlist_path).unwrap_or_else(|_| {
        panic!(
            "no {ALLOWLIST} at the workspace root; create it once with\n  \
             cargo run -p brushy-brushy -- allowlist --write --root .\nand commit it"
        )
    });
    let report = check(&root, &scripts(&root), &parse_allowlist(&text));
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
