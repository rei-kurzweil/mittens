//! Minimal Town plasma benchmark: offscreen stereo CPU/GPU timing of
//! examples/minimal-town.mms in play. Test-only.
//!
//! The local player is Miku holding a plasma rifle; three NPC Mittens join
//! (the squad's first three slots: one on the base roof with a machine
//! pistol, the driver of the Mittens' truck with a plasma rifle, and its
//! gunner with a machine pistol). After the warmup the run cycles through
//! four segments of TOWN_PROFILE_SEGMENT_SECONDS each, repeated:
//!   look       standing on the main roof, facing the Mitten base
//!   walk       walking a small circle, the view sweeping a little
//!   fire       standing, firing the rifle (1.2 s bursts, 0.6 s apart,
//!              under the overheat limit)
//!   walk_fire  both
//! The NPCs fight throughout; the player takes no damage.
//!
//! Each frame times the MMS/ECS update (with its phase breakdown), render
//! preparation, command recording and both eyes' GPU work, at
//! TOWN_PROFILE_WIDTH x TOWN_PROFILE_HEIGHT per eye (1920 x 1920) with 4x MSAA.
//! CPU and GPU are measured serially (the harness waits for each frame), so
//! a pipelined frame takes about max(cpu, gpu); fps estimates use that. The
//! headset compositor and its reprojection are not included.
//!
//! SHIP_PROFILE_GPU_PASSES=1 TOWN_PROFILE_OUTPUT=/tmp/town.json \
//!   cargo test --release --lib profile_minimal_town_plasma -- --ignored --nocapture
use super::*;
use crate::engine::ecs::system::TransformSystem;

const SEGMENTS: [&str; 4] = ["look", "walk", "fire", "walk_fire"];
const FRAME_SEC: f64 = 1. / 75.;

fn env_or<T: std::str::FromStr>(name: &str, default: T) -> T {
    std::env::var(name)
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(default)
}

/// The scenario, appended to the scene: spawns the squad, puts the rifle in
/// the player's right hand and drives the segments from the same clock the
/// harness uses to label frames.
fn scenario(warmup_sec: f64, segment_sec: f64) -> String {
    r#"
// Benchmark scenario (src/engine/graphics/vulkano_town_profile.rs).
squad.press(true)
squad.press(true)
squad.press(true)
let bench_rifle = rifles[0]
let bench_rifle_root = bench_rifle.root
local.right.attach(bench_rifle_root)
bench_rifle_root.update_transform([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0])
// Facing the Mitten base from the main roof.
let BENCH_LOOK_YAW = Math.atan2(roof_x - 0.5 - mitten_base[0], 2.6 - mitten_base[2])
let bench = { t = 0.0 firing = false }
on_global("FrameTick", fn(event) {
    bench.t = bench.t + event.dt_sec
    let s = bench.t - BENCH_WARMUP
    if s < 0.0 { return }
    let segment = Math.floor(s / BENCH_SEGMENT) % 4
    let walking = segment == 1 || segment == 3
    let shooting = segment == 2 || segment == 3
    let x = roof_x - 0.5
    let z = 2.6
    let yaw = BENCH_LOOK_YAW
    if walking {
        let angle = bench.t * 0.9
        x = x + 1.5 * Math.cos(angle)
        z = z + 1.5 * Math.sin(angle)
        yaw = yaw + 0.35 * Math.sin(bench.t * 0.6)
    }
    local.root.update_transform([x, roof_height, z], [0.0, yaw, 0.0], [1.0, 1.0, 1.0])
    let want = shooting && s % 1.8 < 1.2
    if want != bench.firing {
        bench.firing = want
        if want { bench_rifle.use_start(local.root) } else { bench_rifle.use_end() }
    }
})
"#
    .replace("BENCH_WARMUP", &format!("{warmup_sec:.4}"))
    .replace("BENCH_SEGMENT", &format!("{segment_sec:.4}"))
}

fn count_labeled(scene: &Universe, prefix: &str) -> usize {
    scene
        .world
        .all_components()
        .filter(|&id| scene.world.component_label(id).is_some_and(|l| l.starts_with(prefix)))
        .count()
}

fn count_models(scene: &Universe, uri: &str) -> usize {
    scene
        .world
        .all_components()
        .filter(|&id| {
            scene
                .world
                .get_component_by_id_as::<GLTFComponent>(id)
                .is_some_and(|gltf| gltf.uri == uri)
        })
        .count()
}

/// Both eyes from the player's head: its world position and heading, pitched
/// a little down, 64 mm apart.
fn head_cameras(scene: &Universe, head: ComponentId, projection: [[f32; 4]; 4]) -> Vec<CameraData> {
    let model = TransformSystem::world_model(&scene.world, head).expect("head transform");
    let position = [model[3][0], model[3][1], model[3][2]];
    // The head target looks down its -Z; keep the heading, add a slight pitch.
    let mut forward = [-model[2][0], 0., -model[2][2]];
    let flat = (forward[0] * forward[0] + forward[2] * forward[2]).sqrt().max(1e-6);
    forward = [forward[0] / flat, -0.17, forward[2] / flat];
    let target = std::array::from_fn(|i| position[i] + forward[i]);
    let rotation = TransformComponent::look_at_world_rotation(position, target).unwrap();
    let camera = TransformComponent::new()
        .with_position(position[0], position[1], position[2])
        .with_rotation_quat(quat_mul(rotation, quat_rotation_y(std::f32::consts::PI)));
    (0..2)
        .map(|eye| {
            let mut model = camera.transform.model;
            for axis in 0..3 {
                model[3][axis] += model[0][axis] * if eye == 0 { -0.032 } else { 0.032 };
            }
            CameraData {
                view: mat4_inverse(model).unwrap(),
                proj: projection,
                transform: Default::default(),
            }
        })
        .collect()
}

fn summarize_rows(rows: &[serde_json::Value]) -> serde_json::Value {
    let mut timing = serde_json::Map::new();
    for key in [
        "update_ms",
        "prepare_ms",
        "record_submit_ms",
        "cpu_ms",
        "gpu_deform_ms",
        "gpu_graphics_ms",
        "gpu_ms",
        "frame_ms",
        "wait_ms",
    ] {
        let values: Vec<_> = rows.iter().filter_map(|row| row[key].as_f64()).collect();
        if !values.is_empty() {
            timing.insert(key.into(), summary(&values));
        }
    }
    let mut groups = serde_json::Map::new();
    for group in ["update_stages_ms", "gpu_pass_ms", "cpu_record_stages_ms"] {
        let names: std::collections::BTreeSet<String> = rows
            .iter()
            .filter_map(|row| row[group].as_object())
            .flat_map(|map| map.keys().cloned())
            .collect();
        let mut means: Vec<(String, f64)> = names
            .into_iter()
            .map(|name| {
                let total: f64 = rows.iter().filter_map(|row| row[group][&name].as_f64()).sum();
                (name, total / rows.len().max(1) as f64)
            })
            .collect();
        // Largest first: where the time goes.
        means.sort_by(|a, b| b.1.total_cmp(&a.1));
        groups.insert(
            group.into(),
            means
                .into_iter()
                .filter(|(_, ms)| *ms >= 0.005)
                .map(|(name, ms)| serde_json::json!({ "stage": name, "mean_ms": ms }))
                .collect::<Vec<_>>()
                .into(),
        );
    }
    let mean = |key: &str| timing.get(key).and_then(|t| t["mean_ms"].as_f64());
    let frame_ms = mean("frame_ms").unwrap_or(0.);
    let cpu_ms = mean("cpu_ms").unwrap_or(0.);
    let gpu_ms = mean("gpu_ms");
    serde_json::json!({
        "frames": rows.len(),
        "timing": timing,
        "estimated_fps": if frame_ms > 0. { 1000. / frame_ms } else { 0. },
        "bound_by": match gpu_ms { Some(gpu) if gpu > cpu_ms => "gpu", Some(_) => "cpu", None => "unknown" },
        "budget_45fps_ms": 1000. / 45.,
        "budget_75fps_ms": 1000. / 75.,
        "where_time_goes": groups,
    })
}

#[test]
#[ignore = "requires Vulkan; Minimal Town plasma stereo CPU/GPU benchmark"]
fn profile_minimal_town_plasma() -> Result<(), Box<dyn Error>> {
    let extent = [
        env_or("TOWN_PROFILE_WIDTH", 1920u32),
        env_or("TOWN_PROFILE_HEIGHT", 1920u32),
    ];
    let msaa_mode = match std::env::var("TOWN_PROFILE_MSAA").as_deref() {
        Err(_) | Ok("4x") => MsaaMode::Msaa4x,
        Ok("2x") => MsaaMode::Msaa2x,
        Ok("off") => MsaaMode::Off,
        Ok(other) => return Err(format!("TOWN_PROFILE_MSAA={other}: choose off, 2x or 4x").into()),
    };
    // Vertical and horizontal field of view per eye, degrees (a Focus 3 is
    // about 100 x 100).
    let fov: f32 = env_or("TOWN_PROFILE_FOV", 100.);
    let warmup_sec: f64 = env_or("TOWN_PROFILE_WARMUP_SECONDS", 8.);
    let segment_sec: f64 = env_or("TOWN_PROFILE_SEGMENT_SECONDS", 6.);
    let cycles: usize = env_or("TOWN_PROFILE_CYCLES", 2);
    let warmup = (warmup_sec / FRAME_SEC).round() as usize;
    let frames = (segment_sec * SEGMENTS.len() as f64 * cycles as f64 / FRAME_SEC).round() as usize;
    assert!(frames > 0 && warmup >= 4);

    let context = RendererContext::new(None, None, None)?;
    let mut renderer = VulkanoState::new(
        context.clone(),
        RendererOutput::Xr(Format::B8G8R8A8_UNORM),
        msaa_mode,
    )?;
    let mut scene = Universe::new(Default::default());
    scene.systems.set_vr_perf_enabled(true);
    crate::engine::update_cpu_profile::enable(true);
    let clock = Arc::new(ProfileClock(std::sync::atomic::AtomicU64::new(0f64.to_bits())));
    scene.systems.clock.set_driver(clock.clone());

    let source_path = "examples/minimal-town.mms";
    let mut source = std::fs::read_to_string(source_path)?;
    for (from, to) in [
        // Offscreen: no headset or window; the harness supplies the cameras.
        ("let use_xr = true", "let use_xr = false"),
        ("let host_avatar = \"mitten\"", "let host_avatar = \"miku\""),
        ("let client_avatar = \"mitten\"", "let client_avatar = \"miku\""),
        (
            "let microphone = AudioInput {",
            "let microphone = AudioOscillator.square() { enabled(false) amplitude(0.0)",
        ),
        // The player can't go down mid-run: the NPCs' hits land on nothing.
        (
            "alive = combat_health.alive hit = combat_health.local_hit }",
            "alive = combat_health.alive hit = fn(points) {} }",
        ),
    ] {
        assert!(source.contains(from), "minimal-town.mms no longer contains `{from}`");
        source = source.replace(from, to);
    }
    source.push_str(&scenario(warmup_sec, segment_sec));
    scene.load_mms_source_at_path(&source, source_path)?;

    let mut uploader = Uploader {
        renderer: &mut renderer,
        mesh: 1000,
        texture: 1000,
    };
    let prepare = |scene: &mut Universe, uploader: &mut Uploader<'_>| {
        scene.systems.prepare_render(
            &mut scene.world,
            &mut scene.visuals,
            &mut scene.render_assets,
            uploader,
            &mut scene.command_queue,
        );
    };
    for _ in 0..4 {
        scene.update(FRAME_SEC as f32, &Default::default());
        prepare(&mut scene, &mut uploader);
    }
    for (_, instance) in scene.visuals.materials.instances() {
        if let Some(custom) = scene
            .visuals
            .materials
            .definition(instance.definition)
            .and_then(|d| d.custom.as_ref())
        {
            let started = Instant::now();
            while custom.compiled.get().is_none() && started.elapsed() < Duration::from_secs(30) {
                std::thread::sleep(Duration::from_millis(5));
            }
            custom
                .compiled
                .get()
                .ok_or("shader compile timeout")?
                .as_ref()
                .map_err(Clone::clone)?;
        }
    }
    scene.systems.audio = crate::engine::ecs::system::AudioSystem::new();
    scene.systems.clock.set_driver(clock.clone());
    let head = named(&scene, "local_head_target");

    uploader.renderer.profile = Some(ProfileState::new(&context)?);
    let output = Image::new(
        context.memory_allocator().clone(),
        ImageCreateInfo {
            image_type: ImageType::Dim2d,
            format: Format::B8G8R8A8_UNORM,
            extent: [extent[0], extent[1], 1],
            array_layers: 2,
            usage: ImageUsage::COLOR_ATTACHMENT | ImageUsage::TRANSFER_SRC,
            ..Default::default()
        },
        Default::default(),
    )?;
    let eyes = (0..2)
        .map(|eye| {
            ImageView::new(
                output.clone(),
                ImageViewCreateInfo {
                    view_type: vulkano::image::view::ImageViewType::Dim2d,
                    subresource_range: ImageSubresourceRange {
                        array_layers: eye..eye + 1,
                        ..output.subresource_range()
                    },
                    ..ImageViewCreateInfo::from_image(&output)
                },
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut projection = scene.visuals.camera_proj_for(CameraTarget::Window);
    // Keep the engine projection's Y sign (the renderer handles Vulkan's
    // viewport orientation).
    projection[1][1] = projection[1][1].signum() * (0.5 * fov.to_radians()).tan().recip();
    projection[0][0] =
        (0.5 * fov.to_radians()).tan().recip() * extent[1] as f32 / extent[0] as f32;

    let mut rows = Vec::with_capacity(frames);
    let mut census = Vec::new();
    for frame in 0..warmup + frames {
        // The clock the scenario reads: elapsed scene time at this update.
        clock.0.store(
            (frame as f64 * FRAME_SEC).to_bits(),
            std::sync::atomic::Ordering::Relaxed,
        );
        uploader.renderer.profile.as_mut().unwrap().reset_frame();
        let started = Instant::now();
        scene.update(FRAME_SEC as f32, &Default::default());
        let update_ms = started.elapsed().as_secs_f64() * 1000.;
        let update_profile = crate::engine::update_cpu_profile::snapshot();
        let prep = Instant::now();
        prepare(&mut scene, &mut uploader);
        scene.visuals.set_xr_camera(head_cameras(&scene, head, projection));
        let prepare_ms = prep.elapsed().as_secs_f64() * 1000.;
        let record = Instant::now();
        for eye in 0..2 {
            uploader.renderer.submit_xr_eye_to_view(
                &mut scene.visuals,
                eye,
                extent,
                2,
                eyes[eye].clone(),
            )?;
        }
        let record_ms = record.elapsed().as_secs_f64() * 1000.;
        let wait = Instant::now();
        uploader
            .renderer
            .profile
            .as_mut()
            .unwrap()
            .completion
            .take()
            .ok_or("missing stereo completion")?()?;
        if let Some(future) = uploader.renderer.submission_future.as_mut() {
            future.cleanup_finished();
        }
        let wait_ms = wait.elapsed().as_secs_f64() * 1000.;
        // What's on stage, now and then (outside the timed work).
        if frame % 75 == 0 {
            census.push(serde_json::json!({
                "frame": frame,
                "mitten_models": count_models(&scene, "assets/models/mitten.glb"),
                "plasma_bolts": count_labeled(&scene, "plasma_bolt_head"),
            }));
        }
        if frame < warmup {
            continue;
        }
        let p = uploader.renderer.profile.as_ref().unwrap();
        let gpu = p.gpu_ms()?;
        let gpu_ms = gpu.map(|g| g[0] + g[1]);
        let cpu_ms = update_ms + prepare_ms + record_ms;
        let frame_ms = gpu_ms.map_or(cpu_ms, |gpu| gpu.max(cpu_ms));
        let elapsed = frame as f64 * FRAME_SEC - warmup_sec;
        let segment = SEGMENTS[((elapsed.max(0.) / segment_sec) as usize) % SEGMENTS.len()];
        rows.push(serde_json::json!({
            "frame": frame - warmup, "segment": segment,
            "update_ms": update_ms, "prepare_ms": prepare_ms, "record_submit_ms": record_ms,
            "wait_ms": wait_ms, "cpu_ms": cpu_ms,
            "gpu_deform_ms": gpu.map(|g| g[0]), "gpu_graphics_ms": gpu.map(|g| g[1]), "gpu_ms": gpu_ms,
            "frame_ms": frame_ms,
            "update_stages_ms": update_profile["stages_ms"],
            "gpu_pass_ms": p.gpu_pass_ms()?,
            "cpu_record_stages_ms": p.cpu_stages.milliseconds(),
            "draws": p.draws,
        }));
    }
    crate::engine::update_cpu_profile::enable(false);

    let mitten_models = count_models(&scene, "assets/models/mitten.glb");
    if mitten_models < 3 {
        eprintln!("WARNING: expected 3 NPC Mittens, found {mitten_models} Mitten models");
    }
    let peak_bolts = census.iter().filter_map(|c| c["plasma_bolts"].as_u64()).max().unwrap_or(0);
    if peak_bolts == 0 {
        eprintln!("WARNING: no plasma bolts seen; the rifle may not have fired");
    }
    let mut segments = serde_json::Map::new();
    for name in SEGMENTS {
        let selected: Vec<_> = rows.iter().filter(|row| row["segment"] == name).cloned().collect();
        segments.insert(name.into(), summarize_rows(&selected));
    }
    let result = serde_json::json!({
        "scene": source_path, "extent_per_eye": extent, "msaa": uploader.renderer.msaa_description(),
        "fov_degrees": fov, "gpu": uploader.renderer.gpu_device_name(),
        "warmup_seconds": warmup_sec, "segment_seconds": segment_sec, "cycles": cycles,
        "mitten_models": mitten_models, "census": census,
        "gpu_pass_timing": std::env::var("SHIP_PROFILE_GPU_PASSES").as_deref() == Ok("1"),
        "overall": summarize_rows(&rows),
        "segments": segments,
        "sample_draws": rows.last().map(|row| row["draws"].clone()),
        "components": scene.world.all_components().count(),
        "instances": scene.visuals.instances().len(),
    });
    println!("TOWN_PROFILE_RESULT {result}");
    if let Some(path) = std::env::var_os("TOWN_PROFILE_OUTPUT") {
        let path = PathBuf::from(path);
        std::fs::write(path.with_extension("frames.json"), serde_json::to_vec(&rows)?)?;
        std::fs::write(path, serde_json::to_vec_pretty(&result)?)?;
    }
    Ok(())
}
