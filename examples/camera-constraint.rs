use mittens_engine::{engine, utils};

fn main() {
    mittens_engine::example_support::ensure_model_assets();
    utils::logger::init();

    let world = engine::ecs::World::default();
    let mut universe = engine::Universe::new(world);

    let mms_path = "examples/camera-constraint.mms";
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

    println!(
        "[mms] {} intent(s) from camera-constraint.mms",
        output.intents.len()
    );

    universe.systems.process_commands(
        &mut universe.world,
        &mut universe.visuals,
        &mut universe.render_assets,
        &mut universe.command_queue,
    );

    engine::Windowing::run_app(universe).expect("Windowing failed");
}
