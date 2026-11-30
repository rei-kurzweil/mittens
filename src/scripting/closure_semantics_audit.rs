//! Lists the script sites the closure semantics change in
//! `docs/task/meowbyte.md` affects (see `meow_meow_script::scope_audit`).
//!
//! cargo test --release --lib closure_semantics_audit -- --ignored --nocapture
//! Report: target/closure-audit.md
use meow_meow_script::scope_audit::{FindingKind, audit};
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
fn closure_semantics_audit() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let configured = crate::scripting::runtime_config::build_mittens_runtime().unwrap();
    let runtime = configured.runtime();
    let mut files = Vec::new();
    for dir in ["assets", "examples", "android", "crates"] {
        scripts(&root.join(dir), &mut files);
    }
    files.sort();
    let mut rows: Vec<(FindingKind, String)> = Vec::new();
    let mut unparsed = Vec::new();
    for file in &files {
        let relative = file.strip_prefix(root).unwrap_or(file).display().to_string();
        let source = std::fs::read_to_string(file).unwrap();
        let program = match runtime.parse_program(&source) {
            Ok(program) => program,
            Err(error) => {
                unparsed.push(format!("- `{relative}`: {error}"));
                continue;
            }
        };
        for finding in audit(&program, |name| runtime.provides_name(name)) {
            let declared = finding
                .declared_in
                .map(|path| format!(" (declared in `{}`)", path.join(" > ")))
                .unwrap_or_default();
            rows.push((
                finding.kind,
                format!("- `{relative}` `{}`: `{}`{declared}", finding.function.join(" > "), finding.name),
            ));
        }
    }
    let mut report = format!(
        "# Closure semantics audit\n\n{} scripts, {} not parsed. See docs/task/meowbyte.md.\n",
        files.len(),
        unparsed.len()
    );
    for (kind, title, note) in [
        (FindingKind::LostWrite, "Lost writes", "A function assigns a variable declared outside it; today the write is dropped after the call."),
        (FindingKind::StaleRead, "Stale reads", "A function reads an outer variable reassigned after it is created (or in a loop around it); today it sees the old value."),
        (FindingKind::DynamicLookup, "Dynamic lookups", "A function uses a name no enclosing scope declares; today only a caller's scope supplies it."),
    ] {
        let section: Vec<_> = rows.iter().filter(|(k, _)| *k == kind).map(|(_, row)| row.as_str()).collect();
        println!("{title}: {}", section.len());
        report += &format!("\n## {title} ({})\n\n{note}\n\n{}\n", section.len(), section.join("\n"));
    }
    if !unparsed.is_empty() {
        report += &format!("\n## Not parsed ({})\n\n{}\n", unparsed.len(), unparsed.join("\n"));
    }
    let out = root.join("target/closure-audit.md");
    std::fs::create_dir_all(out.parent().unwrap()).unwrap();
    std::fs::write(&out, report).unwrap();
    println!("{} scripts, {} not parsed; report: {}", files.len(), unparsed.len(), out.display());
}
