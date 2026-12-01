/// mms-module-example: visual demo for MMS Phase 6 (module import / export).
///
/// Loads mms-module-example.mms which in turn imports cat.mms via
/// `import { 0 as cat } from "cat.mms"`. Demonstrates cross-file CE import
/// and Positional(ComponentExpr) → Child promotion inside a parent CE body.
///
/// Run from the repo root so relative paths resolve correctly:
///   cargo run --example mms-module-example
///
/// Use WASD/RF/QE + right-mouse drag to navigate.
use mittens_engine::{engine, utils};

#[path = "example_util/mod.rs"]
mod example_util;

fn main() {
    mittens_engine::example_support::ensure_model_assets();
    utils::logger::init();

    let world = engine::ecs::World::default();
    let mut universe = engine::Universe::new(world);

    // The source path is passed so `import "cat.mms"` resolves relative to
    // examples/.
    let mms_path = "examples/mms-module-example.mms";
    let output = std::fs::read_to_string(mms_path)
        .map_err(|error| format!("cannot read file '{mms_path}': {error}"))
        .and_then(|source| universe.load_mms_source_at_path(&source, mms_path));
    let output = match output {
        Ok(output) => output,
        Err(error) => {
            eprintln!("[mms] error: {error}");
            panic!("MMS evaluation produced errors: {error}");
        }
    };

    println!("[mms] {} intent(s):", output.intents.len());
    for intent in &output.intents {
        if let engine::ecs::IntentValue::SpawnComponentTree { root, .. } = intent {
            println!("  spawn {}", root.component_type);
        }
    }

    // Camera placed to see the cat from slightly above and in front.
    example_util::spawn_mms_demo_rig(&mut universe, [0.0, 1.2, 4.5]);

    universe.systems.process_commands(
        &mut universe.world,
        &mut universe.visuals,
        &mut universe.render_assets,
        &mut universe.command_queue,
    );

    engine::Windowing::run_app(universe).expect("Windowing failed");
}
