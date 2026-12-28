use crate::engine::ecs::SignalEmitter;
use crate::engine::startup_trace::{StartupCheckpoint, log_startup_progress};
use crate::engine::user_input::{HidProviders, InputState};
use crate::engine::{ecs, graphics};
use std::collections::HashSet;
#[cfg(feature = "desktop")]
use std::sync::Arc;
use std::sync::mpsc;
use std::time::Instant;
#[cfg(feature = "desktop")]
use winit::window::Window;

pub struct Universe {
    pub world: ecs::World,
    pub command_queue: ecs::CommandQueue,
    pub systems: ecs::SystemWorld,

    pub visuals: graphics::VisualWorld,
    pub render_assets: graphics::RenderAssets,
    pub input_providers: HidProviders,

    repl: Option<crate::engine::repl::Repl>,
    repl_backend: Option<crate::engine::repl::ReplBackend>,
    runtime_spec_session: Option<crate::scripting::runner::RuntimeSpecSession>,
    /// Scenes start from the user's saved preferences (input settings) and
    /// save changes; off for tests and tools (see `use_user_preferences`).
    user_preferences: bool,

    renderer: graphics::VulkanoRenderer,
}

impl Universe {
    pub fn new(world: ecs::World) -> Self {
        Self {
            world,
            command_queue: ecs::CommandQueue::new(),
            systems: ecs::SystemWorld::new(),

            visuals: graphics::VisualWorld::new(),
            render_assets: graphics::RenderAssets::new(),
            renderer: graphics::VulkanoRenderer::new(),
            input_providers: HidProviders::new(),

            repl: None,
            repl_backend: None,
            runtime_spec_session: None,
            user_preferences: false,
        }
    }

    /// Start every scene from the user's saved preferences and save their
    /// changes (the interactive app; tests and tools stay in memory).
    pub fn use_user_preferences(&mut self) {
        self.user_preferences = true;
        self.systems.input_settings = self.fresh_input_settings();
    }

    fn fresh_input_settings(&self) -> crate::engine::ecs::system::InputSettingsSystem {
        if self.user_preferences {
            crate::engine::ecs::system::InputSettingsSystem::from_user_config()
        } else {
            Default::default()
        }
    }

    pub fn set_msaa_mode(&mut self, mode: graphics::MsaaMode) -> Result<(), &'static str> {
        self.renderer.set_msaa_mode(mode)
    }

    pub fn preferred_window_size(&self) -> Option<[u32; 2]> {
        self.visuals.preferred_window_size().or_else(|| {
            self.world.all_components().find_map(|cid| {
                self.world
                    .get_component_by_id_as::<ecs::component::RendererSettingsComponent>(cid)
                    .and_then(|s| s.window_size)
            })
        })
    }

    pub fn take_preferred_window_size(&mut self) -> Option<[u32; 2]> {
        self.visuals.take_preferred_window_size()
    }

    pub fn enable_repl(&mut self) {
        if self.repl.is_none() {
            match crate::engine::repl::Repl::try_new() {
                Ok(repl) => {
                    self.repl = Some(repl);
                    self.repl_backend = Some(crate::engine::repl::ReplBackend::new());
                    println!("[REPL] Ready. Commands: ls, cd <name>, cd .., cd /, pwd, help");
                }
                Err(error) => eprintln!("[REPL] {error}"),
            }
        }
    }

    fn mittens_host<'a>(
        &'a mut self,
        intents: &'a mut Vec<ecs::IntentValue>,
    ) -> crate::scripting::host::MittensHost<'a, 'a> {
        crate::scripting::host::MittensHost::runtime_lease(
            &mut self.world,
            &mut self.systems.rx,
            &mut self.render_assets,
            &mut self.command_queue,
            intents,
        )
        .with_benchmarks(&mut self.systems.benchmarks)
        .with_graphics_settings(&mut self.systems.graphics_settings)
        .with_xr_settings(&mut self.systems.xr_settings)
        .with_avatar_settings(&mut self.systems.avatar_settings)
        .with_input_settings(&mut self.systems.input_settings)
    }

    /// Load and retain one MMS source file through the engine-owned scripting
    /// facade. Live ECS services are assembled only for the evaluation lease.
    pub fn load_mms_source_at_path(
        &mut self,
        source: &str,
        path: &str,
    ) -> Result<crate::scripting::runner::EvalOutput, String> {
        let previous_benchmarks = self.systems.benchmarks.clone();
        self.systems.benchmarks.reset();
        let previous_settings = self.systems.graphics_settings.clone();
        let previous_xr_settings = self.systems.xr_settings.clone();
        let previous_avatar_settings = std::mem::take(&mut self.systems.avatar_settings);
        let fresh_input_settings = self.fresh_input_settings();
        let previous_input_settings =
            std::mem::replace(&mut self.systems.input_settings, fresh_input_settings);
        self.systems.graphics_settings.reset();
        self.systems.xr_settings.reset();
        let mut intents = Vec::new();
        let session = {
            let host = self.mittens_host(&mut intents);
            match crate::scripting::runner::RuntimeSpecSession::start_at_path_with_host(
                source, path, host,
            ) {
                Ok(session) => session,
                Err(error) => {
                    self.systems.benchmarks = previous_benchmarks;
                    self.systems.graphics_settings = previous_settings;
                    self.systems.xr_settings = previous_xr_settings;
                    self.systems.avatar_settings = previous_avatar_settings;
                    self.systems.input_settings = previous_input_settings;
                    return Err(error);
                }
            }
        };

        if let Some(mut previous) = self.runtime_spec_session.take() {
            previous.close();
        }
        self.runtime_spec_session = Some(session);

        let output = crate::scripting::runner::EvalOutput {
            intents: intents.clone(),
            errors: Vec::new(),
        };
        for intent in intents {
            self.command_queue
                .push_intent_now(ecs::ComponentId::default(), intent);
        }
        self.drain_pending_signals();
        Ok(output)
    }

    /// Stop the retained MMS session and make all of its callback routes inert.
    pub fn close_mms_session(&mut self) {
        self.systems.benchmarks.reset();
        if let Some(mut session) = self.runtime_spec_session.take() {
            session.close();
        }
        self.systems.graphics_settings.reset();
        self.systems.xr_settings.reset();
        self.systems.avatar_settings = Default::default();
        self.systems.input_settings = self.fresh_input_settings();
        self.drain_pending_signals();
    }

    /// Explicitly retry OpenXR initialization after launching without a runtime.
    pub fn retry_xr_runtime(&mut self) -> Result<(), String> {
        self.systems.xr.retry_runtime()
    }

    pub fn configure_vr_perf(&mut self, config: crate::engine::vr_perf::VrPerfConfig) {
        self.systems.set_vr_perf_enabled(true);
        self.systems.xr.configure_vr_perf(config);
    }

    pub fn cancel_vr_perf(&mut self) {
        self.systems.set_vr_perf_enabled(false);
        self.systems.xr.cancel_vr_perf();
    }

    pub fn exit_requested(&self) -> bool {
        self.systems.xr.vr_perf_exit_requested()
    }

    /// Add a component subtree to the "live" universe by initializing it.
    ///
    /// This runs `Component::init` for `root` and any not-yet-initialized descendants.
    pub fn add(&mut self, root: ecs::ComponentId) {
        self.world
            .init_component_tree(root, &mut self.command_queue);
    }

    fn drain_pending_signals(&mut self) {
        // Universe helpers are synchronous convenience APIs.
        // They emit intents and then drain them immediately so the caller sees the effect.
        self.systems.process_commands(
            &mut self.world,
            &mut self.visuals,
            &mut self.render_assets,
            &mut self.command_queue,
        );
    }

    // --- Query helpers (read-only World access) ---
    pub fn parent_of(&self, c: ecs::ComponentId) -> Option<ecs::ComponentId> {
        self.world.parent_of(c)
    }

    pub fn children_of(&self, c: ecs::ComponentId) -> &[ecs::ComponentId] {
        self.world.children_of(c)
    }

    pub fn get_component_by_id_as<T: 'static>(&self, c: ecs::ComponentId) -> Option<&T> {
        self.world.get_component_by_id_as::<T>(c)
    }

    pub fn component_name(&self, c: ecs::ComponentId) -> Option<&str> {
        self.world.component_name(c)
    }

    pub fn find_component(
        &mut self,
        root: ecs::ComponentId,
        selector: &str,
    ) -> Option<ecs::ComponentId> {
        let (tx, rx) = mpsc::channel();
        self.command_queue.push_intent_now(
            root,
            ecs::IntentValue::QueryFindComponent {
                root,
                selector: selector.to_string(),
                reply: tx,
            },
        );
        self.drain_pending_signals();
        rx.recv().ok().flatten()
    }

    pub fn find_all_components(
        &mut self,
        root: ecs::ComponentId,
        selector: &str,
    ) -> Vec<ecs::ComponentId> {
        let (tx, rx) = mpsc::channel();
        self.command_queue.push_intent_now(
            root,
            ecs::IntentValue::QueryFindAllComponents {
                root,
                selector: selector.to_string(),
                reply: tx,
            },
        );
        self.drain_pending_signals();
        rx.recv().unwrap_or_default()
    }

    /// Add a signal handler rooted at `scope_root`.
    ///
    /// The handler runs when a matching signal occurs within the `scope_root` subtree.
    ///
    /// Note: handlers are function pointers (not closures) for now.
    pub fn add_signal_handler(
        &mut self,
        kind: ecs::SignalKind,
        scope_root: ecs::ComponentId,
        handler: ecs::SignalHandler,
    ) {
        self.systems.rx.add_handler(kind, scope_root, handler);
    }

    pub fn remove_signal_handler(
        &mut self,
        kind: ecs::SignalKind,
        scope_root: ecs::ComponentId,
        handler: ecs::SignalHandler,
    ) -> bool {
        self.systems.rx.remove_handler(kind, scope_root, handler)
    }

    /// Attach `child` under `parent`.
    ///
    /// If `parent` is already initialized, the newly-attached subtree rooted at `child`
    /// is initialized automatically.
    pub fn attach(
        &mut self,
        parent: ecs::ComponentId,
        child: ecs::ComponentId,
    ) -> Result<(), &'static str> {
        if self.world.get_component_record(parent).is_none() {
            return Err("parent does not exist");
        }
        if self.world.get_component_record(child).is_none() {
            return Err("child does not exist");
        }

        self.command_queue.push_intent_now(
            child,
            ecs::IntentValue::Attach {
                parent: parent,
                child,
            },
        );
        self.drain_pending_signals();
        Ok(())
    }

    /// Remove the child at `index` from `parent` by deleting its subtree.
    ///
    /// This preserves the `parent` component and only deletes the selected child subtree.
    /// The deletion is applied when the command queue is processed.
    ///
    /// Returns the removed root child's `ComponentId`.
    pub fn remove_child(
        &mut self,
        parent: ecs::ComponentId,
        index: usize,
    ) -> Result<ecs::ComponentId, &'static str> {
        if self.world.get_component_record(parent).is_none() {
            return Err("parent does not exist");
        }
        let child = *self
            .world
            .children_of(parent)
            .get(index)
            .ok_or("child index out of range")?;

        self.command_queue.push_intent_now(
            parent,
            ecs::IntentValue::RemoveChild {
                parent: parent,
                index,
            },
        );
        self.drain_pending_signals();
        Ok(child)
    }

    /// Remove all children from `parent` by deleting each child subtree.
    ///
    /// This preserves the `parent` component and deletes each direct child and its descendants.
    /// The deletions are applied when the command queue is processed.
    ///
    /// Returns the removed child subtree root `ComponentId`s in the previous child order.
    pub fn remove_children(
        &mut self,
        parent: ecs::ComponentId,
    ) -> Result<Vec<ecs::ComponentId>, &'static str> {
        if self.world.get_component_record(parent).is_none() {
            return Err("parent does not exist");
        }

        // Snapshot child list for the return value.
        let children: Vec<ecs::ComponentId> = self.world.children_of(parent).to_vec();

        self.command_queue
            .push_intent_now(parent, ecs::IntentValue::RemoveChildren { parent: parent });
        self.drain_pending_signals();
        Ok(children)
    }

    /// Clone a prefab subtree rooted at `prefab_root` and attach the cloned instance under `parent`.
    ///
    /// The cloned instance receives fresh `ComponentId`s and fresh GUIDs.
    ///
    /// Note: this is a structural/data clone via component `encode`/`decode`. If any components
    /// contain references to other components (for example IK targets), those references are
    /// currently copied as-is and may require a future fixup pass.
    pub fn attach_clone(
        &mut self,
        parent: ecs::ComponentId,
        prefab_root: ecs::ComponentId,
    ) -> Result<ecs::ComponentId, String> {
        if self.world.get_component_record(parent).is_none() {
            return Err("attach_clone: parent does not exist".to_string());
        }
        if self.world.get_component_record(prefab_root).is_none() {
            return Err("attach_clone: prefab_root does not exist".to_string());
        }

        let before: HashSet<ecs::ComponentId> =
            self.world.children_of(parent).iter().copied().collect();

        self.command_queue.push_intent_now(
            parent,
            ecs::IntentValue::AttachClone {
                parent: parent,
                prefab_root,
            },
        );
        self.drain_pending_signals();

        let after_children = self.world.children_of(parent);
        let mut new_children = after_children
            .iter()
            .copied()
            .filter(|c| !before.contains(c))
            .collect::<Vec<_>>();

        if new_children.len() != 1 {
            new_children.sort();
            return Err(format!(
                "attach_clone: expected exactly 1 new child under parent; got {} ({new_children:?})",
                new_children.len()
            ));
        }

        Ok(new_children[0])
    }

    fn sync_repl(&mut self) {
        // Always drain queued system-driven REPL commands so they don't grow unbounded
        // when REPL is disabled.
        let scripted = self.systems.take_repl_commands();

        if let (Some(repl), Some(backend)) = (&self.repl, self.repl_backend.as_mut()) {
            backend.exec_all(&self.world, repl.try_recv_all());
            backend.exec_all(&self.world, scripted);
        }
    }

    fn service_runtime_spec_callbacks(&mut self) {
        let Some(mut session) = self.runtime_spec_session.take() else {
            return;
        };
        let _script_timing = crate::engine::frame_timings::scope(crate::engine::frame_timings::Part::Script);
        let mut intents = Vec::new();
        let errors = {
            let host = self.mittens_host(&mut intents);
            session.service_callbacks_with_host(host)
        };
        self.runtime_spec_session = Some(session);

        for error in errors {
            eprintln!("[mms] callback error: {error}");
        }
        for intent in intents {
            self.command_queue
                .push_intent_now(ecs::ComponentId::default(), intent);
        }
    }

    /// Initialize the renderer for a window.
    /// This must be called before rendering.
    #[cfg(feature = "desktop")]
    pub fn init_renderer_for_window(
        &mut self,
        window: &Arc<Window>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let size = window.inner_size();
        self.visuals
            .set_viewport([size.width as f32, size.height as f32]);

        self.systems.xr.prepare_for_renderer_init(&self.world);

        self.apply_renderer_settings();

        let xr_required = self.systems.xr.required_vulkan_extensions();
        if let Some((ref instance_exts, ref device_exts)) = xr_required {
            println!(
                "[OpenXR] Required Vulkan extensions: instance={} device={}",
                instance_exts.len(),
                device_exts.len()
            );
            println!(
                "[OpenXR] Required Vulkan instance extensions: {}",
                instance_exts.join(" ")
            );
            println!(
                "[OpenXR] Required Vulkan device extensions: {}",
                device_exts.join(" ")
            );
        }

        self.renderer.init_for_window(
            window,
            xr_required
                .as_ref()
                .map(|(i, d)| (i.as_slice(), d.as_slice())),
        )?;

        if let Some(fmt) = self.renderer.window_vk_format_raw() {
            self.systems.xr.set_preferred_swapchain_format(fmt);
        }

        if let Some(gfx) = self.renderer.xr_vulkan_graphics() {
            self.systems.xr.set_vulkan_graphics(gfx);
        }

        Ok(())
    }

    fn apply_renderer_settings(&mut self) {
        // Apply renderer settings from the component graph if the caller didn't explicitly
        // override them (e.g. via CLI).
        if self.renderer.msaa_mode_override().is_none() {
            for cid in self.world.all_components() {
                if let Some(s) = self
                    .world
                    .get_component_by_id_as::<ecs::component::RendererSettingsComponent>(cid)
                {
                    let _ = self.renderer.set_msaa_mode(s.msaa_mode());
                }
            }
        }
    }

    /// Initialize an XR-only renderer without a Winit event loop, window,
    /// Vulkan surface, or desktop swapchain. Requires an available XR runtime.
    pub fn init_renderer_for_xr(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.apply_renderer_settings();
        self.systems.xr.initialize_runtime()?;
        let (instance, system) = self
            .systems
            .xr
            .vulkan_runtime()
            .ok_or("OpenXR runtime not initialized")?;
        self.renderer.init_xr_graphics(&instance, system)?;
        let graphics = self
            .renderer
            .xr_vulkan_graphics()
            .ok_or("XR graphics not initialized")?;
        self.systems.xr.set_vulkan_graphics(graphics);
        self.systems.xr.retry_runtime()?;
        let format = self
            .systems
            .xr
            .swapchain_format()
            .ok_or("OpenXR swapchain not initialized")?;
        self.renderer.init_xr_scene(format)?;
        Ok(())
    }

    /// Resize the renderer when the window is resized.
    #[cfg(feature = "desktop")]
    pub fn resize_renderer(&mut self, size: winit::dpi::PhysicalSize<u32>) {
        self.visuals
            .set_viewport([size.width as f32, size.height as f32]);
        self.renderer.resize(size);
    }

    /// Poll zero or more host HID providers, then update the engine. With no
    /// providers, desktop input is neutral; XR and simulation remain active.
    pub fn update_with_input_providers(&mut self, dt_sec: f32) {
        let input = self.input_providers.poll();
        self.update(dt_sec, &input);
    }

    /// Game/update step using an explicitly supplied snapshot. Hosts normally
    /// use `update_with_input_providers`; this also supports replay and tests.
    pub fn update(&mut self, dt_sec: f32, input: &InputState) {
        let _update_timing = crate::engine::frame_timings::scope(crate::engine::frame_timings::Part::Update);
        #[cfg(test)]
        let mut cpu_profile = crate::engine::update_cpu_profile::Timer::begin_frame();
        let benchmark_ticket = self.systems.benchmarks.frame_ticket();
        let benchmark_started = self.systems.benchmarks.has_active().then(Instant::now);
        let vr_update_started = self.systems.vr_perf_enabled().then(Instant::now);
        self.sync_repl();
        // 1. Process input events (handled inside systems for now).
        // 2. Let systems call methods on components,
        //      for example, to update transforms or renderables, which
        //      will update VisualWorld can update draw_batches and give Renderer a snapshot
        #[cfg(test)]
        cpu_profile.mark(crate::engine::update_cpu_profile::Phase::UniverseStart);
        let mut runtime_session = self.runtime_spec_session.take();
        self.systems.tick_with_runtime_session(
            &mut self.world,
            &mut self.visuals,
            &mut self.render_assets,
            input,
            &mut self.command_queue,
            runtime_session.as_mut(),
            dt_sec,
        );
        #[cfg(test)]
        cpu_profile.mark(crate::engine::update_cpu_profile::Phase::SystemsTick);
        self.runtime_spec_session = runtime_session;

        // Systems dispatch Rx events during tick. Run queued MMS callbacks
        // before the command drain so their intents take effect this frame.
        let vr_callbacks_started = vr_update_started.map(|_| Instant::now());
        self.service_runtime_spec_callbacks();

        #[cfg(test)]
        cpu_profile.mark(crate::engine::update_cpu_profile::Phase::RuntimeCallbacks);
        // Process commands after tick so any commands queued during tick are processed in the same frame
        let vr_commands_started = self.systems.vr_perf_enabled().then(Instant::now);
        self.systems.process_commands(
            &mut self.world,
            &mut self.visuals,
            &mut self.render_assets,
            &mut self.command_queue,
        );
        #[cfg(test)]
        cpu_profile.mark(crate::engine::update_cpu_profile::Phase::FinalCommands);
        if let Some(update_started) = vr_update_started {
            self.systems.set_vr_perf_update_timings(
                update_started.elapsed(),
                vr_callbacks_started
                    .zip(vr_commands_started)
                    .map(|(start, end)| end.duration_since(start))
                    .unwrap_or_default(),
                vr_commands_started
                    .map(|started| started.elapsed())
                    .unwrap_or_default(),
            );
        }
        log_startup_progress(StartupCheckpoint::FirstUpdateCompleted);

        // Editor systems may enqueue REPL navigation commands during this update.
        // Sync once more so the REPL reflects the just-applied world topology.
        self.sync_repl();
        if let Some(started) = benchmark_started {
            self.systems
                .benchmarks
                .record_cpu_update(benchmark_ticket, started.elapsed().as_secs_f64() * 1000.0);
        }
        #[cfg(test)]
        cpu_profile.mark(crate::engine::update_cpu_profile::Phase::UniverseTail);
    }

    /// Wait for GPU work left from the last frame (frame overlap). Hosts call
    /// it before they exit, so teardown starts with nothing in flight.
    pub fn finish_frame_in_flight(&mut self) {
        self.systems.xr.finish_pending_batch(&mut self.renderer);
    }

    pub fn render(&mut self) {
        // Before the first change to anything the GPU may still be reading.
        self.finish_frame_in_flight();
        let vr_prepare_started = self.systems.vr_perf_enabled().then(Instant::now);
        // Prepare render (mesh uploads) - cast renderer to trait
        {
            let _prep_timing = crate::engine::frame_timings::scope(crate::engine::frame_timings::Part::Prep);
            self.systems.prepare_render(
                &mut self.world,
                &mut self.visuals,
                &mut self.render_assets,
                &mut self.renderer as &mut dyn graphics::RenderUploader,
                &mut self.command_queue,
            );
        }
        if let Some(started) = vr_prepare_started {
            self.systems.set_vr_perf_prepare_render(started.elapsed());
        }
        let vr_perf_pre_xr = self.systems.vr_perf_pre_xr();
        self.systems.xr.set_vr_perf_pre_xr(vr_perf_pre_xr);
        log_startup_progress(StartupCheckpoint::RenderPrepared);

        // XR-only startup has no window output. Windowed startup also skips
        // presentation when there is no active Camera3D/Camera2D.
        let draw_window =
            self.renderer.has_window_output() && self.systems.camera.has_active_window_camera();

        // Render XR (if enabled) before the window present.
        {
            let _xr_timing = crate::engine::frame_timings::scope(crate::engine::frame_timings::Part::Xr);
            self.systems
                .xr
                .render_xr(&self.world, &mut self.visuals, &mut self.renderer, draw_window);
        }
        log_startup_progress(StartupCheckpoint::XrRenderCompleted);

        #[cfg(feature = "desktop")]
        if draw_window {
            // TODO: rebuild inspector around component graph instead of entities.
            let _window_timing = crate::engine::frame_timings::scope(crate::engine::frame_timings::Part::Window);
            self.renderer
                .render_visual_world(&mut self.visuals)
                .expect("render failed");
        }
        log_startup_progress(StartupCheckpoint::WindowRenderCompleted);
        let (world, visuals) = (&self.world, &self.visuals);
        crate::engine::frame_timings::end_frame(|| visuals.world_counts(world));
    }
}

#[cfg(test)]
#[path = "universe_tests.rs"]
mod tests;
