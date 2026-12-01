macro_rules! mms_live_example {
    ($scene:literal) => {
        fn main() {
            mittens_engine::example_support::ensure_model_assets();
            mittens_engine::utils::logger::init();

            let world = mittens_engine::engine::ecs::World::default();
            let mut universe = mittens_engine::engine::Universe::new(world);
            if let Err(error) = universe
                .load_mms_source_at_path(include_str!($scene), concat!("examples/", $scene))
            {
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
            mittens_engine::engine::Windowing::run_app(universe).expect("Windowing failed");
        }
    };
}
