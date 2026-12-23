//! The command line, shared by brushy-brushy's own binary (which parses with
//! [`crate::parse_open`]) and hosts that parse with their vocabulary
//! (Mittens: `cargo run --release -- brushy check`).
//!
//!   check [--root DIR] [--allowlist FILE] [PATH...]
//!   allowlist --write [--root DIR] [--allowlist FILE] [PATH...]
//!
//! `check` lints every `.mms` file under the paths (default: the root) and
//! exits 1 on violations. A file is exempt if the built-in allowlist (the
//! caller's: Mittens compiles in its `brushy-untyped.txt`, the crate's own
//! binary reads the root's) or an `--allowlist` file names it. `allowlist --write` writes an allowlist exempting
//! exactly the files that fail today (run once, when adopting the rule).
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::{ALLOWLIST, Parse, Report, check, generate_allowlist, parse_allowlist, scripts};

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

fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Args, String> {
    let mut args = args.into_iter();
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

/// Run the CLI on `args` (without the program name), parsing scripts with
/// `parse`.
pub fn run(args: impl IntoIterator<Item = String>, built_in: &str, parse: Parse<'_>) -> ExitCode {
    ExitCode::from(run_status(args, built_in, parse))
}

/// [`run`]'s exit status as a number (0 clean, 1 problems, 2 usage or I/O),
/// for hosts that exit with `std::process::exit`. `built_in` is the
/// allowlist text exempt files are always listed in.
pub fn run_status(args: impl IntoIterator<Item = String>, built_in: &str, parse: Parse<'_>) -> u8 {
    let args = match parse_args(args) {
        Ok(args) => args,
        Err(message) => {
            eprintln!("{message}");
            return 2;
        }
    };
    let allowlist_path = args.allowlist.clone().unwrap_or_else(|| args.root.join(ALLOWLIST));
    let files = files(&args.root, &args.paths);
    match args.command.as_str() {
        "check" => {
            // A file is exempt if either list names it: the built-in list
            // (the workspace's, compiled in) or the `--allowlist` file.
            let built_in = parse_allowlist(built_in);
            let mut allowlist = built_in.clone();
            if let Some(path) = &args.allowlist {
                match std::fs::read_to_string(path) {
                    Ok(text) => allowlist.extend(parse_allowlist(&text)),
                    Err(error) => {
                        eprintln!("cannot read allowlist {}: {error}", path.display());
                        return 2;
                    }
                }
            }
            let report = check(&args.root, &files, &allowlist, parse);
            // A path subset can't tell whether other listed files still
            // exist. Checking another project, none of the built-in list's
            // files exist there: those entries aren't stale.
            let other_project = built_in.iter().all(|entry| report.missing.contains(entry));
            let missing = report
                .missing
                .iter()
                .filter(|entry| args.paths.is_empty() && !(other_project && built_in.contains(*entry)))
                .cloned()
                .collect();
            let report = Report { missing, ..report };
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
            if report.is_ok() { 0 } else {
                eprintln!("{problems} problem(s)");
                1
            }
        }
        "allowlist" if args.write => {
            let text = generate_allowlist(&args.root, &files, parse);
            let count = parse_allowlist(&text).len();
            if let Err(error) = std::fs::write(&allowlist_path, text) {
                eprintln!("cannot write {}: {error}", allowlist_path.display());
                return 1;
            }
            println!("wrote {} ({count} of {} scripts exempt)", allowlist_path.display(), files.len());
            0
        }
        _ => {
            eprintln!("{USAGE}");
            2
        }
    }
}
