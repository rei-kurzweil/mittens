/// MMS signal handler demo.
///
/// Loads signal-handler.mms, which authors the scene and registers Click
/// handlers via `on()`. Clicking a cube prints its name to stdout.
///
/// Run: cargo run --release --example signal-handler
use mittens_engine::{engine, utils};

fn main() {
    mittens_engine::example_support::ensure_model_assets();
    utils::logger::init();

    let world = engine::ecs::World::default();
    let mut universe = engine::Universe::new(world);

    // Evaluate the MMS script with live world access.
    // on() calls inside the script register Click handlers into universe.systems.rx.
    let source = include_str!("signal-handler.mms");
    if let Err(error) = universe.load_mms_source_at_path(source, "examples/signal-handler.mms") {
        eprintln!("[mms] {error}");
        std::process::exit(1);
    }

    universe.systems.process_commands(
        &mut universe.world,
        &mut universe.visuals,
        &mut universe.render_assets,
        &mut universe.command_queue,
    );

    universe.enable_repl();
    engine::Windowing::run_app(universe).expect("Windowing failed");
}
