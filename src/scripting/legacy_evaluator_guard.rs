//! Guard for docs/task/legacy-world-evaluator-removal.md: the legacy
//! evaluator is deleted and nothing in `src` (tests included) may bring back
//! its module, runner or module helpers.
use std::path::Path;

/// Names that reach the legacy evaluator: the module, its runner and the
/// runner's module helpers.
const PATTERNS: &[&str] = &[
    "world_evaluator",
    "MeowMeowRunner",
    "eval_runtime_closure",
    "eval_mms_fn",
    "load_module_file",
    "load_module_source",
    "call_mms_module_fn",
    "materialize_mms_module_component",
    "spawn_mms_module_component",
];

/// Lines matching a pattern, per file. The legacy evaluator is deleted
/// (2026-11-30), so nothing may reference it.
const ALLOWED: &[(&str, usize)] = &[];

fn exempt(path: &str) -> bool {
    path == "src/scripting/legacy_evaluator_guard.rs"
}

fn rust_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn no_new_references_to_the_legacy_evaluator() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    rust_files(&root.join("src"), &mut files);
    let mut new = Vec::new();
    let mut can_shrink = Vec::new();
    for file in files {
        let relative = file.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
        if exempt(&relative) {
            continue;
        }
        let source = std::fs::read_to_string(&file).unwrap();
        let count = source
            .lines()
            .filter(|line| PATTERNS.iter().any(|pattern| line.contains(pattern)))
            .count();
        let allowed = ALLOWED
            .iter()
            .find(|(path, _)| *path == relative)
            .map_or(0, |(_, allowed)| *allowed);
        if count > allowed {
            new.push(format!("{relative}: {count} (allowed {allowed})"));
        } else if count < allowed {
            can_shrink.push(format!("{relative}: {count} (allowed {allowed})"));
        }
    }
    if !can_shrink.is_empty() {
        println!("lower these ALLOWED entries:\n{}", can_shrink.join("\n"));
    }
    assert!(
        new.is_empty(),
        "new legacy evaluator references (docs/task/legacy-world-evaluator-removal.md):\n{}",
        new.join("\n")
    );
}
