use mittens_engine::{engine, utils};

#[path = "util/mod.rs"]
mod util;

fn main() {
    mittens_engine::example_support::ensure_model_assets();
    utils::logger::init();

    let world = engine::ecs::World::default();
    let mut universe = engine::Universe::new(world);

    let source = include_str!("camera-toggle.mms");
    let output = match universe.load_mms_source_at_path(source, "examples/camera-toggle.mms") {
        Ok(output) => output,
        Err(error) => {
            eprintln!("[mms] {error}");
            Default::default()
        }
    };

    println!(
        "[mms] {} intent(s) from camera-toggle.mms",
        output.intents.len()
    );

    universe.systems.process_commands(
        &mut universe.world,
        &mut universe.visuals,
        &mut universe.render_assets,
        &mut universe.command_queue,
    );

    // let terrain_anchor = universe
    //     .world
    //     .all_components()
    //     .filter(|&id| universe.world.parent_of(id).is_none())
    //     .find_map(|root| universe.world.find_component(root, "#desktop_rig"))
    //     .and_then(|rig| {
    //         universe
    //             .world
    //             .get_component_by_id_as::<engine::ecs::component::TransformComponent>(rig)
    //     })
    //     .map(|transform| {
    //         [
    //             transform.transform.translation[0],
    //             transform.transform.translation[1] - 2.4,
    //             transform.transform.translation[2] - 16.0,
    //         ]
    //     })
    //     .unwrap_or([0.0, -1.2, -10.0]);

    // util::spawn_perlin_cube_patch(&mut universe, terrain_anchor, 128, 128);

    // universe.systems.process_commands(
    //     &mut universe.world,
    //     &mut universe.visuals,
    //     &mut universe.render_assets,
    //     &mut universe.command_queue,
    // );

    universe.enable_repl();
    engine::Windowing::run_app(universe).expect("Windowing failed");
}
