use mittens_engine::{engine, utils};

fn main() {
    mittens_engine::example_support::ensure_model_assets();
    utils::logger::init();

    let world = engine::ecs::World::default();
    let mut universe = engine::Universe::new(world);

    if let Err(error) = universe.load_mms_source_at_path(
        include_str!("rotate-look-at-example.mms"),
        "examples/rotate-look-at-example.mms",
    ) {
        eprintln!("[mms] {error}");
        panic!("MMS evaluation produced errors: {error}");
    }

    universe.systems.process_commands(
        &mut universe.world,
        &mut universe.visuals,
        &mut universe.render_assets,
        &mut universe.command_queue,
    );

    engine::Windowing::run_app(universe).expect("Windowing failed");
}
