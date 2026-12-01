use mittens_engine::{engine, utils};

fn main() {
    mittens_engine::example_support::ensure_model_assets();
    utils::logger::init();

    let world = engine::ecs::World::default();
    let mut universe = engine::Universe::new(world);

    if let Err(error) = universe.load_mms_source_at_path(
        include_str!("http-server-example.mms"),
        "examples/http-server-example.mms",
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

    println!(
        "[http-server-example] listening on 127.0.0.1:7000; send POST / with curl -X POST http://127.0.0.1:7000/ -d 'hello'"
    );

    engine::Windowing::run_app(universe).expect("Windowing failed");
}
