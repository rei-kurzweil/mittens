//! brushy-brushy: Meow Meow Script linter.
//!
//!   brushy-brushy check [--root DIR] [--allowlist FILE] [PATH...]
//!   brushy-brushy allowlist --write [--root DIR] [--allowlist FILE] [PATH...]
//!
//! `check` lints every `.mms` file under the paths (default: the root) and
//! exits 1 on violations. It uses the built-in allowlist (the workspace's
//! `brushy-untyped.txt`, compiled in) unless `--allowlist` names a file. `allowlist --write` writes an allowlist exempting
//! exactly the files that fail today (run once, when adopting the rule).
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use brushy_brushy::{ALLOWLIST, BUILT_IN_ALLOWLIST, check, generate_allowlist, parse_allowlist, scripts};

const USAGE: &str = "usage:
  brushy-brushy check [--root DIR] [--allowlist FILE] [PATH...]
  brushy-brushy allowlist --write [--root DIR] [--allowlist FILE] [PATH...]";

struct Args {
    command: String,
    write: bool,
    root: PathBuf,
    allowlist: Option<PathBuf>,
    paths: Vec<PathBuf>,
}

fn parse_args() -> Result<Args, String> {
    let mut args = std::env::args().skip(1);
    let command = args.next().ok_or(USAGE)?;
    let mut parsed = Args {
        command,
        write: false,
        root: PathBuf::from("."),
        allowlist: None,
        paths: Vec::new(),
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--write" => parsed.write = true,
            "--root" => parsed.root = args.next().ok_or("--root needs a directory")?.into(),
            "--allowlist" => parsed.allowlist = Some(args.next().ok_or("--allowlist needs a file")?.into()),
            "-h" | "--help" => return Err(USAGE.into()),
            flag if flag.starts_with('-') => return Err(format!("unknown option {flag}\n{USAGE}")),
            path => parsed.paths.push(path.into()),
        }
    }
    Ok(parsed)
}

/// The scripts to lint, relative to `root`.
fn files(root: &Path, paths: &[PathBuf]) -> Vec<PathBuf> {
    if paths.is_empty() {
        return scripts(root);
    }
    let mut files: Vec<PathBuf> = paths
        .iter()
        .flat_map(|path| {
            let absolute = root.join(path);
            if absolute.is_dir() {
                scripts(&absolute).into_iter().map(|file| path.join(file)).collect()
            } else {
                vec![path.clone()]
            }
        })
        .collect();
    files.sort();
    files.dedup();
    files
}

fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(args) => args,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };
    let allowlist_path = args.allowlist.clone().unwrap_or_else(|| args.root.join(ALLOWLIST));
    let files = files(&args.root, &args.paths);
    match args.command.as_str() {
        "check" => {
            let (allowlist, built_in) = match &args.allowlist {
                None => (parse_allowlist(BUILT_IN_ALLOWLIST), true),
                Some(path) => match std::fs::read_to_string(path) {
                    Ok(text) => (parse_allowlist(&text), false),
                    Err(error) => {
                        eprintln!("cannot read allowlist {}: {error}", path.display());
                        return ExitCode::from(2);
                    }
                },
            };
            let report = check(&args.root, &files, &allowlist);
            // A path subset can't tell whether other listed files still
            // exist, and neither can another project checked against the
            // built-in (workspace) list.
            let other_project = built_in && report.missing.len() == allowlist.len();
            let report = brushy_brushy::Report {
                missing: if args.paths.is_empty() && !other_project { report.missing } else { Vec::new() },
                ..report
            };
            for (file, findings) in &report.violations {
                for finding in findings {
                    println!("{file}:{}: {} ({})", finding.line, finding.message, finding.function);
                }
            }
            for (file, error) in &report.unparsed {
                println!("{file}: {error}");
            }
            for file in &report.now_clean {
                println!("{file}: passes now; remove it from {}", allowlist_path.display());
            }
            for file in &report.missing {
                println!("{file}: listed in {} but missing; remove the line", allowlist_path.display());
            }
            let problems = report.violations.values().map(Vec::len).sum::<usize>()
                + report.unparsed.len()
                + report.now_clean.len()
                + report.missing.len();
            println!(
                "brushy-brushy: {} scripts, {} files with violations, {} allowlisted",
                report.checked,
                report.violations.len(),
                allowlist.len()
            );
            if report.is_ok() { ExitCode::SUCCESS } else {
                eprintln!("{problems} problem(s)");
                ExitCode::FAILURE
            }
        }
        "allowlist" if args.write => {
            let text = generate_allowlist(&args.root, &files);
            let count = parse_allowlist(&text).len();
            if let Err(error) = std::fs::write(&allowlist_path, text) {
                eprintln!("cannot write {}: {error}", allowlist_path.display());
                return ExitCode::FAILURE;
            }
            println!("wrote {} ({count} of {} scripts exempt)", allowlist_path.display(), files.len());
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}
