//! CPU-only cost of text by how it's built; does not open a window or
//! initialize OpenXR. For docs/task/instanced-text-glyphs.md.
//!
//! Run from the repository root, one case per process, in release mode:
//! cargo run --release --example profile-text -- combined 480 100 10
//!
//! Cases:
//!   separate   one renderable per glyph (Text.separate_glyphs(true))
//!   combined   one shared mesh per text (the default)
//! Arguments: case, frames (480), text blocks (100), blocks whose text
//! changes every frame (10). The blocks cycle through a few labels the way a
//! scene's guns, monitors and HUD repeat theirs; the changing ones show a
//! counter, as ammo counts and the fps number do. A CPU uploader publishes
//! real mesh/texture bindings without GPU work. Draw calls need the GPU
//! harness or the in-headset draw census; this reports the update and render
//! preparation cost and how many components and renderer instances text makes.

use mittens_engine::engine::{
    Universe,
    ecs::World,
    frame_timings,
    graphics::{CpuMesh, MeshHandle, MeshUploader, TextureHandle, TextureUploader},
};
use std::{
    error::Error,
    time::{Duration, Instant},
};

#[derive(Default)]
struct CpuUploader {
    meshes: u32,
    textures: u32,
}
impl MeshUploader for CpuUploader {
    fn upload_mesh(&mut self, _: &CpuMesh) -> Result<MeshHandle, Box<dyn Error>> {
        self.meshes += 1;
        Ok(MeshHandle(1000 + self.meshes))
    }
}
impl TextureUploader for CpuUploader {
    fn upload_texture_rgba8(
        &mut self,
        _: &[u8],
        _: u32,
        _: u32,
    ) -> Result<TextureHandle, Box<dyn Error>> {
        self.textures += 1;
        Ok(TextureHandle(1000 + self.textures))
    }
    fn upload_texture_bc7(
        &mut self,
        _: &[u8],
        _: u32,
        _: u32,
        _: bool,
    ) -> Result<TextureHandle, Box<dyn Error>> {
        self.textures += 1;
        Ok(TextureHandle(1000 + self.textures))
    }
}
fn prepare(scene: &mut Universe, uploader: &mut CpuUploader) {
    scene.systems.prepare_render(
        &mut scene.world,
        &mut scene.visuals,
        &mut scene.render_assets,
        uploader,
        &mut scene.command_queue,
    );
}
fn ms(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

fn scene_source(separate: bool, blocks: usize, changing: usize) -> String {
    format!(
        r#"
let BLOCKS = {blocks}
let CHANGING = {changing}
let SEPARATE = {separate}
let LABELS = ["Semi-auto", "AMMO 128", "Security", "No signal", "Door A-3", "Raiders", "Map key", "Safe"]
let root = T {{ name = "profile_text_root" }}
root
let changing = []
for i in range(BLOCKS) {{
    let x = (i % 10) * 1.2
    let y = Math.floor(i / 10) * 0.3
    let text = Text.separate_glyphs(SEPARATE) {{ font_size(0.1) LABELS[i % len(LABELS)] }}
    let spot = T.position(x, y, -3.0) {{ text }}
    root.attach(spot)
    if i < CHANGING {{ changing.push(text) }}
}}
let state = {{ frame = 0 }}
on_global("FrameTick", fn(event) {{
    state.frame = state.frame + 1
    for i in range(len(changing)) {{ changing[i].set_text("" + ((state.frame * 7 + i * 13) % 1000)) }}
}})
"#
    )
}

fn main() -> Result<(), Box<dyn Error>> {
    let case = std::env::args().nth(1).unwrap_or("combined".into());
    let frames: usize = std::env::args().nth(2).unwrap_or("480".into()).parse()?;
    let blocks: usize = std::env::args().nth(3).unwrap_or("100".into()).parse()?;
    let changing: usize = std::env::args().nth(4).unwrap_or("10".into()).parse()?;
    let separate = match case.as_str() {
        "separate" => true,
        "combined" => false,
        _ => return Err(format!("unknown case: {case} (separate or combined)").into()),
    };
    if frames < 120 {
        return Err("sample at least 120 frames".into());
    }
    let mut scene = Universe::new(World::default());
    scene.load_mms_source_at_path(
        &scene_source(separate, blocks, changing.min(blocks)),
        "examples/profile_text.mms",
    )?;
    let mut uploader = CpuUploader::default();
    let input = Default::default();
    let dt = 1.0 / 75.0;
    for _ in 0..120 {
        scene.update(dt, &input);
        prepare(&mut scene, &mut uploader);
    }
    let counts = scene.visuals.world_counts(&scene.world);
    eprintln!(
        "PROFILE_BEGIN case={case} blocks={blocks} changing={changing} components={} renderables={} meshes={}",
        counts.components,
        counts.renderables,
        scene.render_assets.cpu_mesh_count()
    );
    let _ = frame_timings::drain(1);
    let mut updates = Vec::with_capacity(frames);
    let mut preparations = Vec::with_capacity(frames);
    for _ in 0..frames {
        let started = Instant::now();
        scene.update(dt, &input);
        updates.push(ms(started.elapsed()));
        let started = Instant::now();
        prepare(&mut scene, &mut uploader);
        preparations.push(ms(started.elapsed()));
    }
    let timings = frame_timings::drain(frames as u32);
    let counts = scene.visuals.world_counts(&scene.world);
    let update_avg = updates.iter().sum::<f64>() / frames as f64;
    let prepare_avg = preparations.iter().sum::<f64>() / frames as f64;
    updates.sort_by(f64::total_cmp);
    preparations.sort_by(f64::total_cmp);
    println!(
        "RESULT case={case} blocks={blocks} changing={changing} frames={frames} update_avg_ms={update_avg:.4} update_p95_ms={:.4} prepare_avg_ms={prepare_avg:.4} prepare_p95_ms={:.4} script_ms={:.4} components={} renderables={} meshes={} meshes_uploaded={}",
        updates[frames * 95 / 100],
        preparations[frames * 95 / 100],
        timings.script_ms,
        counts.components,
        counts.renderables,
        scene.render_assets.cpu_mesh_count(),
        uploader.meshes,
    );
    let top: Vec<String> = timings
        .top_phases(8)
        .iter()
        .map(|(name, ms)| format!("{name} {ms:.3}"))
        .collect();
    println!("PHASES case={case} {}", top.join(" | "));
    Ok(())
}
