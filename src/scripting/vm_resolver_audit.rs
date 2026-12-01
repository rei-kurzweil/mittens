//! Names the meowbyte resolver can't resolve, across every `.mms` file
//! (`meow_meow_script::vm::resolve`). Today these evaluate to symbols (flag
//! arguments); the list shows how close unknown names are to being errors.
//!
//! cargo test --release --lib vm_resolver_audit -- --ignored --nocapture
//! Report: target/vm-resolver-audit.md
use meow_meow_script::vm::resolve::resolve;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn scripts(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|name| name == "target" || name == ".git") {
                continue;
            }
            scripts(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "mms") {
            out.push(path);
        }
    }
}

#[test]
#[ignore = "report over every .mms file; run on demand"]
fn vm_resolver_audit() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let configured = crate::scripting::runtime_config::build_mittens_runtime().unwrap();
    let runtime = configured.runtime();
    let mut files = Vec::new();
    for dir in ["assets", "examples", "android", "crates"] {
        scripts(&root.join(dir), &mut files);
    }
    files.sort();
    // name -> files using it unresolved
    let mut unresolved: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut failed = Vec::new();
    for file in &files {
        let relative = file.strip_prefix(root).unwrap_or(file).display().to_string();
        let source = std::fs::read_to_string(file).unwrap();
        let program = match runtime.parse_program(&source) {
            Ok(program) => program,
            Err(error) => {
                failed.push(format!("- `{relative}`: parse: {error}"));
                continue;
            }
        };
        match resolve(&program, |name| runtime.provides_name(name)) {
            Ok(resolved) => {
                for name in resolved.unresolved() {
                    unresolved.entry(name.to_string()).or_default().push(relative.clone());
                }
            }
            Err(error) => failed.push(format!("- `{relative}`: resolve: {error}")),
        }
    }
    let mut report = format!(
        "# Meowbyte resolver audit\n\n{} scripts; {} unresolved names; {} not resolved. See docs/task/meowbyte.md.\n\n## Unresolved names\n\n",
        files.len(),
        unresolved.len(),
        failed.len()
    );
    for (name, users) in &unresolved {
        let shown: Vec<_> = users.iter().take(4).map(|user| format!("`{user}`")).collect();
        let more = if users.len() > 4 { format!(" and {} more", users.len() - 4) } else { String::new() };
        report += &format!("- `{name}` ({}): {}{more}\n", users.len(), shown.join(", "));
    }
    if !failed.is_empty() {
        report += &format!("\n## Not resolved ({})\n\n{}\n", failed.len(), failed.join("\n"));
    }
    let out = root.join("target/vm-resolver-audit.md");
    std::fs::create_dir_all(out.parent().unwrap()).unwrap();
    std::fs::write(&out, report).unwrap();
    println!(
        "{} scripts, {} unresolved names, {} not resolved; report: {}",
        files.len(),
        unresolved.len(),
        failed.len(),
        out.display()
    );
}
