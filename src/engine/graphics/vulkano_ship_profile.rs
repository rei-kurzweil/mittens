//! Controlled offscreen stereo timing of the actual ship scene. Test-only hooks.
//! SHIP_PROFILE_CASE=full SHIP_PROFILE_ROOM=bridge cargo test --release --lib profile_ship_stereo -- --ignored --nocapture
use super::*;
use crate::engine::ecs::system::external_xr_frame::ExternalXrFrame;

#[test]
#[ignore = "requires Vulkan; ship stereo CPU/GPU timing without live headset pacing"]
fn profile_ship_stereo() -> Result<(), Box<dyn Error>> {
    let case = std::env::var("SHIP_PROFILE_CASE").unwrap_or("full".into());
    let room = std::env::var("SHIP_PROFILE_ROOM").unwrap_or("bridge".into());
    let motion = std::env::var("SHIP_PROFILE_MOTION").unwrap_or("stationary".into());
    assert!(matches!(
        motion.as_str(),
        "stationary" | "head" | "walking" | "driving" | "interceptor_play" | "vantage"
    ));
    let mut frames: usize = std::env::var("SHIP_PROFILE_FRAMES")
        .unwrap_or("120".into())
        .parse()?;
    let warmup: usize = std::env::var("SHIP_PROFILE_WARMUP")
        .unwrap_or("120".into())
        .parse()?;
    assert!(frames > 0 && warmup >= 4);
    assert!(matches!(
        case.as_str(),
        "full"
            | "no_bloom"
            | "avatar_hidden"
            | "environment_hidden"
            | "no_callbacks"
            | "paired_bloom"
    ));
    let (position, mut yaw) = match room.as_str() {
        "bridge" => ([0., 1., -3.], 0f32),
        "cafeteria" => ([0., 1., 10.], std::f32::consts::PI),
        "orchard" => ([18., 6.2, 7.5], -2.1112158),
        "interceptor" => ([-2.5, 29.6, 7.6], 0f32),
        // Any other scene through SHIP_PROFILE_SOURCE, from its own spawn.
        "scene" => ([0., 0., 0.], 0f32),
        _ => return Err("choose bridge, cafeteria, orchard, interceptor or scene".into()),
    };
    if motion == "driving" {
        yaw = 0.;
    }
    // Per-eye target; override to match the runtime's reported swapchain extent.
    let extent = [
        std::env::var("SHIP_PROFILE_WIDTH")
            .unwrap_or("1712".into())
            .parse::<u32>()?,
        std::env::var("SHIP_PROFILE_HEIGHT")
            .unwrap_or("1712".into())
            .parse::<u32>()?,
    ];
    assert!(extent.iter().all(|&value| value > 0));
    // Sample count is fixed per renderer, so each MSAA mode is its own run.
    let msaa_mode = match std::env::var("SHIP_PROFILE_MSAA").as_deref() {
        Err(_) | Ok("4x") => MsaaMode::Msaa4x,
        Ok("2x") => MsaaMode::Msaa2x,
        Ok("off") => MsaaMode::Off,
        Ok(other) => return Err(format!("SHIP_PROFILE_MSAA={other}: choose off, 2x or 4x").into()),
    };
    // Overrides the scene's bloom setting (the interceptor starts with it off).
    let bloom_setting = match std::env::var("SHIP_PROFILE_BLOOM").as_deref() {
        Err(_) => None,
        Ok("on") => Some(true),
        Ok("off") => Some(false),
        Ok(other) => return Err(format!("SHIP_PROFILE_BLOOM={other}: choose on or off").into()),
    };
    let context = RendererContext::new(None, None, None)?;
    let mut renderer = VulkanoState::new(
        context.clone(),
        RendererOutput::Xr(Format::B8G8R8A8_UNORM),
        msaa_mode,
    )?;
    let mut scene = Universe::new(Default::default());
    scene.systems.set_vr_perf_enabled(true);
    let update_timings = std::env::var("SHIP_PROFILE_UPDATE_TIMINGS").as_deref() == Ok("1");
    crate::engine::update_cpu_profile::enable(update_timings);
    scene.visuals.enable_draw_cache_profile();
    let clock = Arc::new(ProfileClock(std::sync::atomic::AtomicU64::new(
        0f64.to_bits(),
    )));
    scene.systems.clock.set_driver(clock.clone());
    let view = openxr::View {
        pose: openxr::Posef {
            orientation: openxr::Quaternionf {
                x: 0.,
                y: (yaw / 2.).sin(),
                z: 0.,
                w: (yaw / 2.).cos(),
            },
            position: openxr::Vector3f {
                x: 0.,
                y: 1.65,
                z: 0.,
            },
        },
        fov: openxr::Fovf {
            angle_left: -0.7,
            angle_right: 0.7,
            angle_up: 0.7,
            angle_down: -0.7,
        },
    };
    scene.systems.xr.set_external_frame(Some(ExternalXrFrame {
        views: Some([view, view]),
        ..Default::default()
    }));
    let source_path = std::env::var("SHIP_PROFILE_SOURCE")
        .unwrap_or_else(|_| "examples/ship_interior.mms".into());
    let mut source = std::fs::read_to_string(&source_path)?
        .replace(
            "T.position(0.0, 1.0, -3.0)",
            &format!(
                "T.position({},{},{})",
                position[0], position[1], position[2]
            ),
        )
        .replace(
            "let microphone = AudioInput {",
            "let microphone = AudioOscillator.square() { enabled(false) amplitude(0.0)",
        );
    if case == "no_bloom" {
        source = source.replace("let bloom_enabled = true", "let bloom_enabled = false");
    }
    let interceptor_npcs: usize = std::env::var("SHIP_PROFILE_INTERCEPTOR_NPCS")
        .ok()
        .and_then(|count| count.parse().ok())
        .unwrap_or(0);
    if room == "interceptor" {
        // Unharmed player, click-proof pedestals: the captured scene stays as set up.
        source.push_str("\nrange_gear.set_benchmark_mode(true)\n");
    }
    if room == "interceptor"
        && std::env::var("SHIP_PROFILE_INTERCEPTOR_CONNECT").as_deref() == Ok("1")
    {
        // A peer that never answers: the range's network links run as on a
        // host with a client (NPC poses go to an unused loopback port).
        source.push_str(
            "\nlet profile_peer = T { name = \"profile_peer\" }\nprofile_peer\n\
             range_gear.connect(profile_peer, \"127.0.0.1:7019\", 2)\n",
        );
    }
    if room == "interceptor" && interceptor_npcs > 0 {
        if std::env::var("SHIP_PROFILE_INTERCEPTOR_SECONDARY_MOTION").as_deref() == Ok("off") {
            source.push_str("\nrange_gear.set_secondary_motion(false)\n");
        }
        source.push_str(&r#"
            let profile_spawn = { elapsed = 0.0 done = false }
            on_global("FrameTick", fn(event) {
                if profile_spawn.done { return }
                profile_spawn.elapsed = profile_spawn.elapsed + event.dt_sec
                if profile_spawn.elapsed >= 1.0 {
                    profile_spawn.done = true
                    range_gear.spawn_npcs(INTERCEPTOR_NPCS)
                }
            })
        "#.replace("INTERCEPTOR_NPCS", &interceptor_npcs.to_string()));
    }
    if motion == "interceptor_play" {
        // The play fixture holds the launcher; this chambers a round before each shot.
        source.push_str(
            r#"
            let profile_bench_events = T { name = "profile_bench_events" }
            profile_bench_events
            on(profile_bench_events, "DataEvent", fn(event) {
                if event == "LoadLauncher" { range_gear.launcher.load() }
            })
        "#,
        );
    }
    if let Some(enabled) = bloom_setting {
        source.push_str(&format!("\nGraphicsSettings.bloom.toggle({enabled})\n"));
    }
    scene.load_mms_source_at_path(&source, &source_path)?;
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
        scene.update(1. / 75., &Default::default());
        prepare(&mut scene, &mut uploader);
    }
    for id in scene.world.all_components() {
        if let Some(gltf) = scene.world.get_component_by_id_as::<GLTFComponent>(id) {
            assert!(gltf.spawned, "unloaded {}", gltf.uri);
        }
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
    let physical_motion = if matches!(motion.as_str(), "walking" | "driving") {
        assert_eq!(room, "cafeteria");
        assert!(matches!(case.as_str(), "full" | "no_bloom"));
        Some(ship_motion::ShipMotion::setup(&mut scene, &motion)?)
    } else {
        None
    };
    let interceptor_play = if motion == "interceptor_play" {
        assert_eq!(room, "interceptor");
        Some(ship_motion::InterceptorPlay::setup(&scene))
    } else {
        None
    };
    // The sweep sets the sample length: every vantage gets the same frames.
    let vantage_sweep = if motion == "vantage" {
        assert_eq!(room, "interceptor");
        let sweep = ship_motion::VantageSweep::new(28.0 + 1.65)?;
        frames = sweep.total_frames();
        Some(sweep)
    } else {
        None
    };
    // Diagnostic gates only: retain scene objects, mounting and native physics.
    let bypassed_callbacks: Vec<u64> = std::env::var("SHIP_PROFILE_BYPASS_CALLBACKS")
        .unwrap_or_default()
        .split(',')
        .filter(|part| !part.is_empty())
        .map(str::parse)
        .collect::<Result<_, _>>()?;
    for &id in &bypassed_callbacks {
        assert!(
            scene.systems.rx.bypass_event_binding(id, true),
            "unknown callback binding {id}"
        );
    }
    let camera_replay = ship_motion::CameraReplay::from_env()?;
    let mut profile = ProfileState::new(&context)?;
    profile.material_diagnostic.select_truck(&scene);
    if matches!(case.as_str(), "avatar_hidden" | "environment_hidden") {
        profile.suppressed_meshes = scene
            .visuals
            .instances()
            .iter()
            .filter(|i| {
                let mut current = Some(i.component);
                let mut avatar = false;
                while let Some(id) = current {
                    avatar |= scene.world.component_label(id) == Some("ship_xr_mitten");
                    current = scene.world.parent_of(id);
                }
                if case == "avatar_hidden" {
                    avatar
                } else {
                    !avatar
                }
            })
            .map(|i| i.renderable.mesh)
            .collect();
    }
    let hidden_subtree = std::env::var("SHIP_PROFILE_HIDE_SUBTREE").ok();
    if let Some(label) = hidden_subtree.as_deref() {
        // AVC can move imported nodes outside their original GLTF component.
        let mut roots: HashSet<_> = scene
            .world
            .all_components()
            .filter(|&id| scene.world.component_label(id) == Some(label))
            .collect();
        for id in roots.clone() {
            if let Some(gltf) = scene.world.get_component_by_id_as::<GLTFComponent>(id) {
                roots.extend(gltf.spawned_node_transforms.iter().copied());
            }
        }
        let selected: HashSet<_> = scene
            .visuals
            .instances()
            .iter()
            .filter(|instance| {
                let mut current = Some(instance.component);
                while let Some(id) = current {
                    if roots.contains(&id) {
                        return true;
                    }
                    current = scene.world.parent_of(id);
                }
                false
            })
            .map(|i| i.renderable.mesh)
            .collect();
        assert!(
            !selected.is_empty(),
            "diagnostic subtree selected no meshes: {label}"
        );
        eprintln!(
            "SHIP_PROFILE_HIDE_SUBTREE {label}: {} meshes",
            selected.len()
        );
        profile.suppressed_meshes.extend(selected);
    }
    uploader.renderer.profile = Some(profile);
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
    let paired = case == "paired_bloom";
    assert!(!paired || (warmup % 2 == 0 && frames % 2 == 0));
    let authored_graph = scene.visuals.post_processing().clone();
    assert!(!paired || (authored_graph.enabled && authored_graph.bloom.is_some()));
    // ABBA blocks keep geometry/material IDs fixed and balance ordering. Each
    // state receives the requested warmup/sample count, split across two blocks.
    let block_span = (warmup + frames) / 2;
    let total_frames = if paired {
        2 * (warmup + frames)
    } else {
        warmup + frames
    };
    let mut rows = Vec::new();
    let mut counters_start = None;
    for frame in 0..total_frames {
        let block = if paired { frame / block_span } else { 0 };
        let bloom_on = if paired {
            matches!(block, 0 | 3)
        } else {
            case != "no_bloom"
        };
        let sampling = if paired {
            frame % block_span >= warmup / 2
        } else {
            frame >= warmup
        };
        if paired && frame % block_span == 0 {
            eprintln!("SHIP_BLOOM_BLOCK room={room} block={block} bloom={bloom_on}");
        }
        if frame == if paired { warmup / 2 } else { warmup } {
            if case == "no_callbacks" {
                scene.close_mms_session();
            }
            counters_start = Some(uploader.renderer.perf_counters());
            eprintln!("SHIP_PROFILE_BEGIN case={case} room={room} frames={frames}");
            avatar_subtree_census(&scene.world);
        }
        clock.0.store(
            (frame as f64 / 75.).to_bits(),
            std::sync::atomic::Ordering::Relaxed,
        );
        uploader.renderer.profile.as_mut().unwrap().reset_frame();
        scene.visuals.reset_draw_cache_profile();
        let material_before = material_cache_totals(uploader.renderer);
        let uploads_before = uploader.renderer.retained_uploads.borrow().stats;
        let commands_before = uploader.renderer.command_reuse.stats;
        if let Some(pilot) = physical_motion.as_ref() {
            pilot.input(&mut scene, view, frame);
        }
        if let Some(play) = interceptor_play.as_ref() {
            play.input(&mut scene, view, frame);
            play.report_grab(&scene, frame);
        }
        // NPCs spawn after 1 s: list them just after, when sampling starts and
        // on the last frame, to see when any goes missing.
        if interceptor_npcs > 0 && [90, warmup, total_frames - 1].contains(&frame) {
            eprintln!("INTERCEPTOR_NPCS frame={frame} present={:?}", npc_frames(&scene));
        }
        if motion == "head" {
            let mut moving = view;
            moving.pose.position.x = (frame as f32 / 75.).sin() * 0.35;
            scene.systems.xr.set_external_frame(Some(ExternalXrFrame {
                views: Some([moving, moving]),
                ..Default::default()
            }));
        }
        let start = Instant::now();
        let query_revision = scene.world.query_revision();
        scene.update(1. / 75., &Default::default());
        let update_ms = start.elapsed().as_secs_f64() * 1000.;
        let query_revision_changes = scene.world.query_revision().wrapping_sub(query_revision);
        let prep = Instant::now();
        prepare(&mut scene, &mut uploader);
        if paired {
            scene.visuals.set_post_processing(if bloom_on {
                authored_graph.clone()
            } else {
                Default::default()
            });
        }
        if let Some(replay) = &camera_replay {
            replay.apply(&mut scene, frame, warmup);
        }
        let vantage = vantage_sweep
            .as_ref()
            .map(|sweep| sweep.apply(&mut scene, frame.saturating_sub(warmup)));
        let prepare_ms = prep.elapsed().as_secs_f64() * 1000.;
        let record = Instant::now();
        // Mirror remains frozen as in the actual bridge/cafeteria view.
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
        let motion_state = physical_motion.as_ref().map(|pilot| pilot.sample(&scene));
        let p = uploader.renderer.profile.as_ref().unwrap();
        let gpu = p.gpu_ms()?;
        if sampling {
            let paused_motion_roots = scene.world.all_components().filter(|&id| {
                scene.world.get_component_by_id_as::<crate::engine::ecs::component::SecondaryMotionComponent>(id)
                    .is_some_and(|motion| motion.paused)
            }).count();
            let material_after = material_cache_totals(uploader.renderer);
            let material_delta: std::collections::BTreeMap<_, _> = [
                "immutable_hits",
                "immutable_misses",
                "mutable_allocations",
                "mutable_uploads",
                "mutable_snapshot_reuses",
                "mutable_binding_misses",
                "mutable_binding_evictions",
            ]
            .into_iter()
            .enumerate()
            .map(|(i, name)| (name, material_after[i].saturating_sub(material_before[i])))
            .collect();
            let weapon_held = interceptor_play.as_ref().map(|play| play.holding(&scene));
            let launcher_loaded = interceptor_play.as_ref().map(|play| play.loaded(&scene));
            rows.push(serde_json::json!({"frame":frame,"vantage":vantage,"weapon_held":weapon_held,"launcher_loaded":launcher_loaded,"paused_motion_roots":paused_motion_roots,"bloom_enabled":bloom_on,"block":block,"update_ms":update_ms,"query_revision_changes":query_revision_changes,"prepare_ms":prepare_ms,
                "record_submit_ms":record_ms,"wait_ms":wait_ms,"total_ms":start.elapsed().as_secs_f64()*1000.,
                "gpu_deform_ms":gpu.map(|g|g[0]),"gpu_graphics_ms":gpu.map(|g|g[1]),"draws":p.draws,
                "cpu_record_stages_ms":p.cpu_stages.milliseconds(),
                "visual_cache_counts":scene.visuals.draw_cache_profile_snapshot(),
                "view_cache_decisions":p.view_cache_decisions,
                "eye0_view":scene.visuals.visual_camera(crate::engine::graphics::CameraTarget::Xr).unwrap().eyes[0].view,
                "instance_buffer_uploads":p.instance_buffer_uploads.get(),
                "world_component_count":scene.world.component_count(),"motion_state":motion_state,"update_profile":if update_timings {Some(crate::engine::update_cpu_profile::snapshot())} else {None},"gpu_pass_ms":p.gpu_pass_ms()?,
                "opaque_statistics":p.material_diagnostic.statistics()?,
                "retained_uploads":uploader.renderer.retained_uploads.borrow().stats.delta(uploads_before),
                "command_reuse":uploader.renderer.command_reuse.stats.delta(commands_before),
                "material_cache_counts":material_delta,
                "dirty_jobs":p.dirty_components.len(),"deformation_cpu_ms":p.deformation_cpu_ns as f64/1e6}));
        }
    }
    if let Some(pilot) = physical_motion.as_ref() {
        pilot.validate(&rows);
    }
    if motion == "head" {
        assert_ne!(
            rows.first().unwrap()["eye0_view"],
            rows.last().unwrap()["eye0_view"],
            "moving-head fixture must change the rendered camera, not only its input pose"
        );
    }
    // NPC frames actually present at the end, to confirm the requested count.
    let npcs_present = npc_frames(&scene).len();
    let weapon_held_fraction = interceptor_play.as_ref().map(|_| {
        let held = rows.iter().filter(|r| r["weapon_held"].as_bool() == Some(true)).count();
        held as f64 / rows.len() as f64
    });
    // Launches are loaded-to-empty changes between sampled frames.
    let rockets = interceptor_play.as_ref().map(|_| {
        let fired = rows
            .windows(2)
            .filter(|w| w[0]["launcher_loaded"].as_bool() == Some(true) && w[1]["launcher_loaded"].as_bool() == Some(false))
            .count();
        let due = rows
            .iter()
            .filter(|r| ship_motion::InterceptorPlay::shot_due(r["frame"].as_u64().unwrap() as usize))
            .count();
        if fired < due {
            eprintln!("WARNING: {fired} of {due} scheduled rockets fired (player down, or the launcher not held?)");
        }
        serde_json::json!({"fired":fired,"due":due})
    });
    if npcs_present < interceptor_npcs {
        eprintln!("WARNING: {interceptor_npcs} NPCs requested but {npcs_present} present at the end");
    }
    if weapon_held_fraction.is_some_and(|fraction| fraction < 0.9) {
        eprintln!(
            "WARNING: the launcher was held in only {:.0}% of sampled frames; the grab fixture missed",
            weapon_held_fraction.unwrap() * 100.
        );
    }
    let mut timing = serde_json::Map::new();
    for key in [
        "update_ms",
        "prepare_ms",
        "record_submit_ms",
        "wait_ms",
        "total_ms",
        "gpu_deform_ms",
        "gpu_graphics_ms",
        "deformation_cpu_ms",
    ] {
        let values: Vec<_> = rows.iter().filter_map(|r| r[key].as_f64()).collect();
        if !values.is_empty() {
            timing.insert(key.into(), summary(&values));
        }
    }
    let mut gpu_passes = serde_json::Map::new();
    for name in rows[0]["gpu_pass_ms"].as_object().unwrap().keys() {
        let values: Vec<_> = rows
            .iter()
            .map(|r| r["gpu_pass_ms"][name].as_f64().unwrap())
            .collect();
        gpu_passes.insert(name.clone(), summary(&values));
    }
    let mut update_stages = serde_json::Map::new();
    if update_timings {
        for name in rows[0]["update_profile"]["stages_ms"]
            .as_object()
            .unwrap()
            .keys()
        {
            let values: Vec<_> = rows
                .iter()
                .map(|r| r["update_profile"]["stages_ms"][name].as_f64().unwrap())
                .collect();
            update_stages.insert(name.clone(), summary(&values));
        }
    }
    let mut cpu_record_stages = serde_json::Map::new();
    for name in rows[0]["cpu_record_stages_ms"].as_object().unwrap().keys() {
        let values: Vec<_> = rows
            .iter()
            .filter_map(|row| row["cpu_record_stages_ms"][name].as_f64())
            .collect();
        cpu_record_stages.insert(name.clone(), summary(&values));
    }
    let summarize_counts = |values: &[f64]| {
        let timing = summary(values);
        serde_json::json!({"mean":timing["mean_ms"], "median":timing["median_ms"], "p95":timing["p95_ms"]})
    };
    let mut cache_counts = serde_json::Map::new();
    for field in ["visual_cache_counts", "material_cache_counts"] {
        let names: std::collections::BTreeSet<_> = rows
            .iter()
            .flat_map(|row| row[field].as_object().unwrap().keys().cloned())
            .collect();
        let values: serde_json::Map<_, _> = names
            .into_iter()
            .map(|name| {
                let counts: Vec<_> = rows
                    .iter()
                    .map(|row| row[field][&name].as_f64().unwrap_or(0.))
                    .collect();
                (name, summarize_counts(&counts))
            })
            .collect();
        cache_counts.insert(field.into(), values.into());
    }
    let allocations: Vec<_> = rows
        .iter()
        .map(|r| r["instance_buffer_uploads"][0].as_f64().unwrap())
        .collect();
    let writes: Vec<_> = rows
        .iter()
        .map(|r| r["instance_buffer_uploads"][1].as_f64().unwrap())
        .collect();
    cache_counts.insert(
        "instance_buffer_allocations".into(),
        summarize_counts(&allocations),
    );
    cache_counts.insert(
        "instance_buffer_instances_written".into(),
        summarize_counts(&writes),
    );
    for field in ["allocations", "reuses", "busy_replacements"] {
        let values: Vec<_> = rows
            .iter()
            .map(|r| r["retained_uploads"][field].as_f64().unwrap())
            .collect();
        cache_counts.insert(
            format!("retained_upload_{field}"),
            summarize_counts(&values),
        );
    }
    for field in [
        "hits",
        "rebuilds",
        "invalidations",
        "blocked_disabled",
        "blocked_mirror",
        "blocked_scene_color",
        "blocked_runtime_texture",
        "blocked_stencil_debug",
        "blocked_sorted_transparency",
        "blocked_post_output",
    ] {
        let values: Vec<_> = rows
            .iter()
            .map(|r| r["command_reuse"][field].as_f64().unwrap())
            .collect();
        cache_counts.insert(format!("command_reuse_{field}"), summarize_counts(&values));
    }
    let paired_gpu = if paired {
        let summarize = |enabled: bool| {
            let values: Vec<_> = rows
                .iter()
                .filter(|r| r["bloom_enabled"].as_bool() == Some(enabled))
                .filter_map(|r| r["gpu_graphics_ms"].as_f64())
                .collect();
            assert_eq!(values.len(), frames);
            let blocks: Vec<_> = (0..4)
                .filter(|&block| matches!(block, 0 | 3) == enabled)
                .map(|block| {
                    let values: Vec<_> = rows
                        .iter()
                        .filter(|r| r["block"].as_u64() == Some(block))
                        .filter_map(|r| r["gpu_graphics_ms"].as_f64())
                        .collect();
                    serde_json::json!({"block":block,"timing":summary(&values)})
                })
                .collect();
            serde_json::json!({"gpu_graphics_ms":summary(&values),"blocks":blocks})
        };
        serde_json::json!({"on":summarize(true),"off":summarize(false),"samples_per_state":frames})
    } else {
        serde_json::Value::Null
    };
    let result = serde_json::json!({"bypassed_callbacks":bypassed_callbacks,"update_stages_ms":update_stages,"hidden_subtree":hidden_subtree,"camera_reference":camera_replay.as_ref().map(|r|&r.path),"gpu_pass_ms":gpu_passes,"source":source_path,"paired_gpu":paired_gpu,"case":case,"room":room,"motion":motion,"cache_counts":cache_counts,"material_binding_limit":material_binding_limit(),"frames":frames,"warmup":warmup,"extent":extent,"msaa":uploader.renderer.msaa_description(),
        "bloom_setting":bloom_setting,"bloom_active":scene.visuals.effective_post_processing().is_active(),
        "interceptor_npcs":interceptor_npcs,"npcs_present":npcs_present,"weapon_held_fraction":weapon_held_fraction,"rockets":rockets,
        "opaque_policy":std::env::var("SHIP_PROFILE_OPAQUE_POLICY").unwrap_or("buckets".into()),
        "gpu":uploader.renderer.gpu_device_name(),"components":scene.world.all_components().count(),
        "instances":scene.visuals.instances().len(),"timing":timing,"cpu_record_stages_ms":cpu_record_stages,"sample_draws":rows.last().unwrap()["draws"],
        "material_diagnostic":uploader.renderer.profile.as_ref().unwrap().material_diagnostic.description(),
        "counters":uploader.renderer.perf_counters().saturating_delta(counters_start.unwrap())});
    println!("SHIP_PROFILE_RESULT {result}");
    if let Some(path) = std::env::var_os("SHIP_PROFILE_OUTPUT") {
        let path = PathBuf::from(path);
        std::fs::write(
            path.with_extension("frames.json"),
            serde_json::to_vec(&rows)?,
        )?;
        std::fs::write(path, serde_json::to_vec_pretty(&result)?)?;
    }
    Ok(())
}

/// Labels of the interceptor NPCs' frames in the scene.
fn npc_frames(scene: &Universe) -> Vec<&str> {
    scene
        .world
        .all_components()
        .filter_map(|id| scene.world.component_label(id))
        .filter(|label| label.starts_with("interceptor_mitten_") && label.ends_with("_frame"))
        .collect()
}

// Test-only aggregation happens outside the timed recording path.
fn material_cache_totals(renderer: &VulkanoState) -> [u64; 7] {
    let (misses, evictions) = renderer
        .material_instances
        .values()
        .fold((0, 0), |(m, e), entry| {
            (m + entry.bindings.misses, e + entry.bindings.evictions)
        });
    [
        renderer.cached_material_sets.hits,
        renderer.cached_material_sets.misses,
        renderer.material_upload_stats.allocations,
        renderer.material_upload_stats.uploads,
        renderer.material_upload_stats.snapshot_reuses,
        misses,
        evictions,
    ]
}

/// One line per avatar subtree (each avatar's model root, the transform above
/// its avatar component, and its head target): node count and the most common
/// component types, to size what a body-space boundary has to keep in world
/// space (docs/bugs/transform-change-fan-out.md, step 3). Transform-parent
/// followers outside the subtree are not included.
fn avatar_subtree_census(world: &crate::engine::ecs::World) {
    use crate::engine::ecs::component::AvatarControlComponent;
    let census = |what: &str, root: crate::engine::ecs::ComponentId| {
        let subtree = |root| {
            let mut nodes = Vec::new();
            let mut stack = vec![root];
            while let Some(node) = stack.pop() {
                nodes.push(node);
                stack.extend_from_slice(world.children_of(node));
            }
            nodes
        };
        let nodes = subtree(root);
        let total = nodes.len();
        let mut types = std::collections::BTreeMap::<&str, usize>::new();
        for &node in &nodes {
            *types.entry(world.component_name(node).unwrap_or("?")).or_default() += 1;
        }
        // Transform-parent followers elsewhere whose target is in this subtree:
        // propagation from `root` walks them too.
        let inside: std::collections::HashSet<_> = nodes.iter().copied().collect();
        let (mut followers, mut follower_nodes) = (0, 0);
        for id in world.all_components() {
            if inside.contains(&id) {
                continue;
            }
            let target = world
                .get_component_by_id_as::<crate::engine::ecs::component::TransformOperatorComponent>(id)
                .and_then(|operator| operator.parent_settings())
                .and_then(|settings| settings.resolve_target_component(world));
            if target.is_some_and(|target| inside.contains(&target)) {
                followers += 1;
                follower_nodes += subtree(id).len();
            }
        }
        let mut types: Vec<_> = types.into_iter().collect();
        types.sort_by(|a, b| b.1.cmp(&a.1));
        let top: Vec<String> = types.iter().take(14).map(|(t, n)| format!("{t}={n}")).collect();
        eprintln!(
            "AVATAR_SUBTREE {what} label={:?} nodes={total} followers={followers} follower_nodes={follower_nodes} {}",
            world.component_label(root).unwrap_or(""),
            top.join(" ")
        );
    };
    for avc_id in world.all_components() {
        let Some(avc) = world.get_component_by_id_as::<AvatarControlComponent>(avc_id) else {
            continue;
        };
        eprintln!("AVATAR_SUBTREE avc label={:?}", world.component_label(avc_id).unwrap_or(""));
        if let Some(model_root) = avc.model_root_id {
            census("model_root", model_root);
        }
        let mut above = world.parent_of(avc_id);
        while let Some(id) = above {
            if world.component_name(id) == Some("transform") {
                census("avatar_root", id);
                break;
            }
            above = world.parent_of(id);
        }
    }
    for id in world.all_components() {
        if world.component_label(id).is_some_and(|label| label.ends_with("head_target")) {
            census("head_target", id);
        }
    }
}
