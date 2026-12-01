use mittens_engine::{engine, utils};

fn main() {
    mittens_engine::example_support::ensure_model_assets();
    utils::logger::init();

    let mut universe = engine::Universe::new(engine::ecs::World::default());
    let source = include_str!("gltf-pose-animation.mms");
    if let Err(error) =
        universe.load_mms_source_at_path(source, "examples/gltf-pose-animation.mms")
    {
        eprintln!("[mms] {error}");
        panic!("MMS evaluation produced errors. Capture the three documented pose assets first.");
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
