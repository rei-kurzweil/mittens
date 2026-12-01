//! Loads every example on both evaluators (the tree walker and the meowbyte
//! VM, `runner::with_vm`) and compares the scene each builds: load errors,
//! queued intents, and the world's components by type and name.
//!
//! cargo test --release --lib vm_differential -- --ignored --nocapture
//! Report: target/vm-differential.md
use std::collections::BTreeMap;
use std::path::Path;

use crate::engine::ecs::{CommandQueue, RxWorld, World};
use crate::engine::graphics::RenderAssets;
use crate::scripting::live_eval::live_eval;
use crate::scripting::runner::with_vm;

#[derive(Debug, PartialEq)]
struct Scene {
    errors: Vec<String>,
    intents: usize,
    /// "Type name" -> count.
    components: BTreeMap<String, usize>,
}

fn load(path: &str, source: &str) -> Result<Scene, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut world = World::default();
        let mut rx = RxWorld::default();
        let mut emit = CommandQueue::new();
        let mut assets = RenderAssets::new();
        let out = live_eval(source, Some(path), &mut world, &mut rx, Some(&mut assets), &mut emit);
        let mut components = BTreeMap::new();
        for id in world.all_components() {
            let key = format!(
                "{} {}",
                world.component_name(id).unwrap_or("?"),
                world.component_label(id).unwrap_or("")
            );
            *components.entry(key).or_insert(0) += 1;
        }
        Scene { errors: out.errors, intents: out.intents.len(), components }
    }))
    .map_err(|panic| {
        panic
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| panic.downcast_ref::<&str>().map(|text| text.to_string()))
            .unwrap_or_else(|| "panic".into())
    })
}

/// What differs between two loads, briefly.
fn difference(walked: &Scene, compiled: &Scene) -> Vec<String> {
    let mut notes = Vec::new();
    if walked.errors != compiled.errors {
        notes.push(format!("errors: tree walker {:?}; vm {:?}", walked.errors, compiled.errors));
    }
    if walked.intents != compiled.intents {
        notes.push(format!("intents: tree walker {}; vm {}", walked.intents, compiled.intents));
    }
    let mut keys: Vec<&String> = walked.components.keys().chain(compiled.components.keys()).collect();
    keys.sort();
    keys.dedup();
    let changed: Vec<String> = keys
        .into_iter()
        .filter_map(|key| {
            let (a, b) = (walked.components.get(key).copied().unwrap_or(0), compiled.components.get(key).copied().unwrap_or(0));
            (a != b).then(|| format!("`{key}` {a} vs {b}"))
        })
        .take(8)
        .collect();
    if !changed.is_empty() {
        notes.push(format!("components (tree walker vs vm): {}", changed.join(", ")));
    }
    notes
}

#[test]
#[ignore = "loads every example twice; run on demand"]
fn vm_differential() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files: Vec<_> = std::fs::read_dir(root.join("examples"))
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "mms"))
        .collect();
    files.sort();
    let (mut same, mut different, mut failed) = (Vec::new(), Vec::new(), Vec::new());
    for file in &files {
        let relative = file.strip_prefix(root).unwrap().display().to_string();
        let source = std::fs::read_to_string(file).unwrap();
        let walked = with_vm(false, || load(&relative, &source));
        let compiled = with_vm(true, || load(&relative, &source));
        match (walked, compiled) {
            (Ok(walked), Ok(compiled)) => {
                let notes = difference(&walked, &compiled);
                if notes.is_empty() {
                    same.push(relative);
                } else {
                    different.push(format!("- `{relative}`\n  - {}", notes.join("\n  - ")));
                }
            }
            (walked, compiled) => failed.push(format!(
                "- `{relative}`: tree walker {}; vm {}",
                walked.err().unwrap_or_else(|| "ok".into()),
                compiled.err().unwrap_or_else(|| "ok".into())
            )),
        }
    }
    let report = format!(
        "# Meowbyte differential\n\n{} examples: {} load the same scene, {} differ, {} panicked.\n\n## Different ({})\n\n{}\n\n## Panicked ({})\n\n{}\n\n## Same ({})\n\n{}\n",
        files.len(),
        same.len(),
        different.len(),
        failed.len(),
        different.len(),
        different.join("\n"),
        failed.len(),
        failed.join("\n"),
        same.len(),
        same.iter().map(|file| format!("- `{file}`")).collect::<Vec<_>>().join("\n"),
    );
    let out = root.join("target/vm-differential.md");
    std::fs::create_dir_all(out.parent().unwrap()).unwrap();
    std::fs::write(&out, report).unwrap();
    println!(
        "{} examples: {} same, {} different, {} panicked; report: {}",
        files.len(),
        same.len(),
        different.len(),
        failed.len(),
        out.display()
    );
}
