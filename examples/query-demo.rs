/// MMS query demo — clickable buttons exercising query()/query_all() forms.
///
/// Loads query-demo.mms, which builds a scene of four labeled buttons. Each
/// button's Click handler runs a different query shape and mutates a target
/// Text component via set_text(...).
///
/// Run: cargo run --release --example query-demo
use mittens_engine::{engine, utils};

fn main() {
    mittens_engine::example_support::ensure_model_assets();
    utils::logger::init();

    let world = engine::ecs::World::default();
    let mut universe = engine::Universe::new(world);

    let source = include_str!("query-demo.mms");
    if let Err(error) = universe.load_mms_source_at_path(source, "examples/query-demo.mms") {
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
