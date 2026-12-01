use mittens_engine::{engine, utils};

fn main() {
    mittens_engine::example_support::ensure_model_assets();
    utils::logger::init();

    let mut universe = engine::Universe::new(engine::ecs::World::default());
    let mms_path = "examples/pc-rei-mirror-example.mms";
    let output = std::fs::read_to_string(mms_path)
        .map_err(|error| format!("cannot read file '{mms_path}': {error}"))
        .and_then(|source| universe.load_mms_source_at_path(&source, mms_path));
    if let Err(error) = output {
        eprintln!("[mms] {error}");
        panic!("MMS evaluation produced errors: {error}");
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
