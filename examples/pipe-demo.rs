use mittens_engine::{engine, utils};

// pipe-demo: demonstrates |> forward pipe operator in MMS.
//
// Run:  cargo run --example pipe-demo
//
// What to look for in the scene:
//   - two horizontal strips of greyscale cubes (gamma-encoded and inverted)
//   - a sphere whose colour is driven by a computed pipe chain
//
// Console output (from MMS print() — requires print() builtin to be implemented):
//   [mms] double(2) = 4
//   [mms] clamp01(double(0.3)) = 0.6
//   ...
//   [mms] pipe-demo: all assertions passed
//
// NOTE: output.prints is not yet on EvalOutput — add it alongside the
//       print() and assert() evaluator builtins when implementing |>.

fn main() {
    mittens_engine::example_support::ensure_model_assets();
    utils::logger::init();

    let world = engine::ecs::World::default();
    let mut universe = engine::Universe::new(world);

    let output = match universe
        .load_mms_source_at_path(include_str!("pipe-demo.mms"), "examples/pipe-demo.mms")
    {
        Ok(output) => output,
        Err(error) => {
            eprintln!("[mms error] {error}");
            eprintln!("[pipe-demo] FAIL — 1 error(s)");
            std::process::exit(1);
        }
    };
    println!("[pipe-demo] {} intent(s)", output.intents.len());

    universe.systems.process_commands(
        &mut universe.world,
        &mut universe.visuals,
        &mut universe.render_assets,
        &mut universe.command_queue,
    );

    engine::Windowing::run_app(universe).expect("Windowing failed");
}
