/// render-graph-diagram: visual scene exercising all render phases.
///
/// Loads render-graph-diagram.mms and places it in a navigable scene.
/// The MMS file documents the future PostProcessing / Bloom / Bokeh API
/// in comments — see render-graph-diagram.mms for the annotated source.
///
/// Run from the repo root:
///   cargo run --example render-graph-diagram
///
/// Controls: WASD/RF to move, right-mouse-drag to look (desktop).
///
/// See also:
///   docs/spec/render-graph-post-processing.md
///   docs/spec/render-graph-pipeline.svg
///   docs/spec/render-graph-pipeline-post-processing.svg
use mittens_engine::{engine, utils};

#[path = "example_util/mod.rs"]
mod example_util;

fn main() {
    mittens_engine::example_support::ensure_model_assets();
    utils::logger::init();

    let world = engine::ecs::World::default();
    let mut universe = engine::Universe::new(world);

    let mms_path = "examples/render-graph-diagram.mms";
    let output = std::fs::read_to_string(mms_path)
        .map_err(|error| format!("cannot read file '{mms_path}': {error}"))
        .and_then(|source| universe.load_mms_source_at_path(&source, mms_path));
    let output = match output {
        Ok(output) => output,
        Err(error) => {
            eprintln!("[mms] error: {error}");
            eprintln!("[mms] 1 error(s) — scene may be incomplete");
            Default::default()
        }
    };

    println!("[mms] {} intent(s) emitted:", output.intents.len());
    for intent in &output.intents {
        if let engine::ecs::IntentValue::SpawnComponentTree { root, .. } = intent {
            println!("  spawn {}", root.component_type);
        }
    }

    // Camera: pulled back and slightly elevated so the full scene is in view.
    // The emissive orbs above the pedestals are the focal point.
    example_util::spawn_mms_demo_rig(&mut universe, [0.0, 2.2, 7.0]);

    universe.systems.process_commands(
        &mut universe.world,
        &mut universe.visuals,
        &mut universe.render_assets,
        &mut universe.command_queue,
    );

    engine::Windowing::run_app(universe).expect("Windowing failed");
}
