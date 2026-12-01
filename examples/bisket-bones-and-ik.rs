use mittens_engine::{engine, utils};

fn main() {
    mittens_engine::example_support::ensure_model_assets();
    utils::logger::init();

    let world = engine::ecs::World::default();
    let mut universe = engine::Universe::new(world);

    let source = include_str!("bisket-bones-and-ik.mms");
    let output = match universe.load_mms_source_at_path(
        source,
        "examples/bisket-bones-and-ik.mms",
    ) {
        Ok(output) => output,
        Err(error) => {
            eprintln!("[mms] {error}");
            Default::default()
        }
    };

    println!(
        "[mms] {} intent(s) from bisket-bones-and-ik.mms",
        output.intents.len()
    );

    universe.systems.process_commands(
        &mut universe.world,
        &mut universe.visuals,
        &mut universe.render_assets,
        &mut universe.command_queue,
    );

    universe.enable_repl();
    engine::Windowing::run_app(universe).expect("Windowing failed");
}
