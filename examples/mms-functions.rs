/// mms-functions: visual demo + test harness for MMS Phases 2–4 (arithmetic, if/else, functions).
///
/// Evaluates mms-functions.mms, asserts on the intent count, then spawns the scene
/// into a live window. Use WASD/RF/QE + right-drag to navigate.
///
///   cargo run --example mms-functions
use mittens_engine::{engine, utils};

#[path = "example_util/mod.rs"]
mod example_util;

fn main() {
    mittens_engine::example_support::ensure_model_assets();
    utils::logger::init();

    let world = engine::ecs::World::default();
    let mut universe = engine::Universe::new(world);

    if let Err(error) = universe.load_mms_source_at_path(
        include_str!("mms-functions.mms"),
        "examples/mms-functions.mms",
    ) {
        eprintln!("[mms] error: {error}");
        panic!("MMS evaluation produced errors: {error}");
    }
    // The four function-built roots spawn straight into the world.
    let roots = universe
        .world
        .all_components()
        .filter(|&id| universe.world.parent_of(id).is_none())
        .count();
    assert!(roots >= 4, "expected 4 spawned roots (got {roots})");
    println!("[mms] {roots} root(s) — opening window");

    example_util::spawn_mms_demo_rig(&mut universe, [0.0, 1.0, 5.0]);

    universe.systems.process_commands(
        &mut universe.world,
        &mut universe.visuals,
        &mut universe.render_assets,
        &mut universe.command_queue,
    );

    engine::Windowing::run_app(universe).expect("Windowing failed");
}
