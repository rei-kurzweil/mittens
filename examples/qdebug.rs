use mittens_engine::{engine, utils};
fn main() {
    mittens_engine::example_support::ensure_model_assets();
    utils::logger::init();
    let world = engine::ecs::World::default();
    let mut universe = engine::Universe::new(world);
    let src = include_str!("qdebug.mms");
    let out = match universe.load_mms_source_at_path(src, "examples/qdebug.mms") {
        Ok(out) => out,
        Err(e) => {
            eprintln!("[mms-err] {e}");
            Default::default()
        }
    };
    println!("intents: {}", out.intents.len());
    for c in universe.world.all_components() {
        if let Some(label) = universe.world.component_label(c) {
            {
                println!(
                    "  comp {:?} type={:?} name={:?}",
                    c,
                    universe.world.component_name(c),
                    label
                );
            }
        }
    }
}
