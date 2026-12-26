//! CPU-only cost of NPC Mittens by how they're hidden; does not open a window
//! or initialize OpenXR. For the bone palette work in
//! docs/task/npc-skinning-profile.md.
//!
//! Run from the repository root, one case per process, in release mode:
//! cargo run --release --example profile-npc-skinning -- visible 480 4
//!
//! Cases:
//!   none           the same scene with no NPCs (the floor)
//!   visible        NPCs in a loaded room
//!   room_hidden    NPCs in an unloaded room (RoomGraph)
//!   script_hidden  NPCs in a loaded room, each root set_rendered(false)
//!   unpresented    room_hidden, and each NPC's set_presented(false) (its
//!                  body follows the aim in coarse steps, springs paused)
//! Each NPC strafes in place (npc_mitten without physics) and aims and fires
//! at a target in the middle, so its skeleton moves every frame. A CPU
//! uploader publishes real mesh/texture bindings without GPU work, so the
//! skinning, IK and script costs are real; GPU deformation isn't run, and
//! "deforming" counts the instances that would get a deformation job.
//! Warmup is 240 frames at 75 Hz.
//!
//! MITTENS_DEFER_IK_VISUALS=1 defers the IK phase's visual side (without
//! it, each bone write re-propagates renderables, skinning marks and BVH
//! refits under it): run both to compare. SPLIT shows the IK parts either
//! way, and with it on the IK phase's transform writes and distinct
//! transforms per frame.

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

const CASES: [&str; 5] = ["none", "visible", "room_hidden", "script_hidden", "unpresented"];

fn scene_source(case: &str, npcs: usize) -> String {
    let npcs = if case == "none" { 0 } else { npcs };
    format!(
        r#"
import {{ npc_mitten }} from "../assets/components/characters/npc_mitten/npc_mitten.mms"

let CASE = "{case}"
let NPCS = {npcs}
let target = T.position(0.0, 1.5, 0.0) {{ name = "profile_target" }}
target
// Two rooms whose regions no viewer stands in, so only set_current picks.
let zones = T.position(500.0, 0.0, 500.0) {{}}
zones
fn zone(x) {{
    let one = Zone.cube([1.0, 1.0, 1.0]) {{}}
    let spot = T.position(x, 0.0, 0.0) {{ one }}
    zones.attach(spot)
    return one
}}
let crowd = Room.region(zone(0.0)) {{ name = "profile_crowd" }}
crowd
let away = Room.region(zone(10.0)) {{ name = "profile_away" }}
away
let graph = RoomGraph.load_distance(0) {{ name = "profile_graph" }}
graph
graph.link(crowd, away)
let npcs = []
for i in range(NPCS) {{
    let angle = 2.0 * Math.pi * i / Math.max(NPCS, 1)
    let npc = npc_mitten({{
        prefix = "profile_npc_" + i avatar = "mitten" use_xr = false use_desktop = false
        position = [Math.cos(angle) * 6.0, 0.0, Math.sin(angle) * 6.0] yaw = Math.pi / 2.0 - angle
        player = target
    }})
    crowd.attach(npc.root)
    npcs.push(npc)
}}
if CASE == "visible" || CASE == "script_hidden" || CASE == "none" {{ graph.set_current(crowd) }}
else {{ graph.set_current(away) }}
if CASE == "script_hidden" {{ for npc in npcs {{ npc.root.set_rendered(false) }} }}
if CASE == "unpresented" {{ for npc in npcs {{ npc.set_presented(false) }} }}
"#
    )
}

fn main() -> Result<(), Box<dyn Error>> {
    let case = std::env::args().nth(1).unwrap_or("visible".into());
    let frames: usize = std::env::args().nth(2).unwrap_or("480".into()).parse()?;
    let npcs: usize = std::env::args().nth(3).unwrap_or("4".into()).parse()?;
    if !CASES.contains(&case.as_str()) {
        return Err(format!("unknown case: {case} (one of {CASES:?})").into());
    }
    if frames < 120 {
        return Err("sample at least 120 frames".into());
    }
    if npcs > 16 {
        return Err("at most 16 NPCs".into());
    }
    let source = scene_source(&case, npcs);
    let mut scene = Universe::new(World::default());
    scene.load_mms_source_at_path(&source, "examples/profile_npc_skinning.mms")?;
    let mut uploader = CpuUploader::default();
    let input = Default::default();
    let dt = 1.0 / 75.0;
    // Resources, then warmup (rigs load, NPCs settle into their sweep).
    for _ in 0..244 {
        scene.update(dt, &input);
        prepare(&mut scene, &mut uploader);
        scene.visuals.mark_deformations_clean();
    }
    let counts = scene.visuals.world_counts(&scene.world);
    eprintln!(
        "PROFILE_BEGIN case={case} frames={frames} npcs={npcs} components={} renderables={} drawn={} skinned={} drawn_skinned={}",
        counts.components, counts.renderables, counts.drawn, counts.skinned, counts.drawn_skinned
    );
    let _ = frame_timings::drain(1);
    let mut updates = Vec::with_capacity(frames);
    let mut preparations = Vec::with_capacity(frames);
    let mut deforming = 0usize;
    for _ in 0..frames {
        let started = Instant::now();
        scene.update(dt, &input);
        updates.push(ms(started.elapsed()));
        let started = Instant::now();
        prepare(&mut scene, &mut uploader);
        preparations.push(ms(started.elapsed()));
        // What the renderer would deform this frame, then clear as it does.
        deforming += scene
            .visuals
            .instances()
            .iter()
            .filter(|instance| scene.visuals.deforms_now(instance))
            .count();
        scene.visuals.mark_deformations_clean();
    }
    let timings = frame_timings::drain(frames as u32);
    let update_avg = updates.iter().sum::<f64>() / frames as f64;
    let prepare_avg = preparations.iter().sum::<f64>() / frames as f64;
    updates.sort_by(f64::total_cmp);
    preparations.sort_by(f64::total_cmp);
    let phase = |name: &str| timings.phase_ms(name);
    println!(
        "RESULT case={case} npcs={npcs} frames={frames} update_avg_ms={update_avg:.4} update_p50_ms={:.4} update_p95_ms={:.4} prepare_avg_ms={prepare_avg:.4} prepare_p95_ms={:.4} skinning_ms={:.4} post_spring_skinning_ms={:.4} avatar_ik_ms={:.4} secondary_motion_ms={:.4} transform_tick_ms={:.4} animation_ms={:.4} frame_tick_ms={:.4} callbacks_ms={:.4} rigs_posed={:.2} palette_matrices={:.1} deforming={:.2}",
        updates[frames / 2],
        updates[frames * 95 / 100],
        preparations[frames * 95 / 100],
        phase("initial_skinning"),
        phase("spring_visuals_and_skinning"),
        phase("avatar_ik_and_flush"),
        phase("secondary_motion"),
        phase("transform_tick"),
        phase("animation"),
        phase("frame_tick_dispatch"),
        phase("callback_invoke"),
        timings.skins_updated,
        timings.joints_updated,
        deforming as f64 / frames as f64,
    );
    // Where the update goes: scripts (runtime callbacks, outside the
    // system phases), the IK phase's parts (each includes the flush that
    // applies and propagates its transforms), and what no phase covers.
    // Render preparation is outside the update this is taken from.
    let phases_total: f64 = timings
        .top_phases(usize::MAX)
        .iter()
        .filter(|(name, _)| !name.starts_with("prep_") && !name.starts_with("record_"))
        .map(|(_, ms)| ms)
        .sum();
    println!(
        "SPLIT case={case} npcs={npcs} script_ms={:.4} ik_avatar_control_ms={:.4} ik_body_and_torso_ms={:.4} ik_head_neck_ms={:.4} ik_legs_ms={:.4} ik_hand_targets_ms={:.4} ik_arms_and_flush_ms={:.4} ik_deferred_visuals_ms={:.4} ik_writes={:.1} ik_transforms={:.1} ik_deferral={} phases_total_ms={phases_total:.4} unphased_ms={:.4}",
        timings.script_ms,
        phase("ik_avatar_control"),
        phase("ik_body_and_torso"),
        phase("ik_head_neck"),
        phase("ik_legs"),
        phase("ik_hand_targets"),
        phase("avatar_ik_and_flush"),
        phase("ik_deferred_visuals"),
        timings.ik_transform_writes,
        timings.ik_transforms_written,
        std::env::var("MITTENS_DEFER_IK_VISUALS").is_ok_and(|v| v == "1"),
        update_avg - phases_total,
    );
    let top: Vec<String> = timings
        .top_phases(10)
        .iter()
        .map(|(name, ms)| format!("{name} {ms:.3}"))
        .collect();
    println!("PHASES case={case} {}", top.join(" | "));
    Ok(())
}
