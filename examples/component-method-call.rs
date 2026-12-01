/// Component method call demo.
///
/// Loads component-method-call.mms, which authors the scene and wires signal
/// handlers that call `anim.pause()` and `anim.play()` on a live AnimationComponent.
///
/// Click the blue cube  → pause the spinning animation.
/// Click the green cube → resume the spinning animation.
///
/// Run: cargo run --release --example component-method-call
use mittens_engine::{engine, utils};

fn main() {
    mittens_engine::example_support::ensure_model_assets();
    utils::logger::init();

    let world = engine::ecs::World::default();
    let mut universe = engine::Universe::new(world);

    let source = include_str!("component-method-call.mms");
    if let Err(error) = universe.load_mms_source_at_path(
        source,
        "examples/component-method-call.mms",
    ) {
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
