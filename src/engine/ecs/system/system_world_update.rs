use super::*;
use crate::engine::update_cpu_profile::{Phase, Timer};

impl SystemWorld {
    pub fn tick(
        &mut self,
        world: &mut World,
        visuals: &mut VisualWorld,
        render_assets: &mut crate::engine::graphics::RenderAssets,
        input: &InputState,
        queue: &mut crate::engine::ecs::CommandQueue,
        dt_sec: f32,
    ) {
        self.tick_with_runtime_session(world, visuals, render_assets, input, queue, None, dt_sec);
    }

    pub(crate) fn tick_with_runtime_session(
        &mut self,
        world: &mut World,
        visuals: &mut VisualWorld,
        render_assets: &mut crate::engine::graphics::RenderAssets,
        input: &InputState,
        queue: &mut crate::engine::ecs::CommandQueue,
        runtime_session: Option<&mut crate::scripting::runner::RuntimeSpecSession>,
        dt_sec: f32,
    ) {
        if self.vr_perf_enabled {
            self.vr_perf_pre_xr = VrPerfPreXrCpu::default();
        }
        let mut cpu_profile = Timer::new();
        visuals.set_window_frame_dt_sec(dt_sec);

        // Drain-point signal graph setup.
        // Per-frame caches are reset here; global handlers are installed idempotently.
        // (Per-gizmo scoped handlers are installed when the gizmo is registered.)
        self.rx.begin_frame();
        if let Some(mut bakes) = world.geometry_bakes.take() {
            bakes.publish(self, world, visuals, render_assets, queue);
            world.geometry_bakes = Some(bakes);
        }
        self.light.begin_frame();
        self.skinned_mesh.begin_frame();
        self.transform.begin_frame();
        SecondaryMotionSystem::install_handlers(&mut self.rx);
        crate::engine::ecs::system::JointBasisRetargetingSystem::install_handlers(&mut self.rx);
        crate::engine::ecs::system::HumanoidBoneMapSystem::install_handlers(&mut self.rx);
        self.gesture.install_handlers(&mut self.rx);
        self.gesture.begin_frame();
        self.text_input.install_handlers(&mut self.rx);
        self.selection.install_handlers(&mut self.rx);
        self.toggle.install_handlers(&mut self.rx);
        self.slider.install_handlers(&mut self.rx);
        self.grabbable.install_handlers(&mut self.rx);
        self.draggable.install_handlers(&mut self.rx);
        self.hand_pose_simulation.install_handlers(&mut self.rx);

        // Gameplay keyboard callbacks are delivered in platform order before held-state
        // movement and FrameTick. Text input owns the keyboard while it has focus.
        self.pointer_lock.tick(world, input);
        self.keyboard_input
            .process_input(input, self.text_input.has_focus(), &mut self.rx);
        let _ = self.process_signals(world, visuals, render_assets, queue, 100_000);
        queue.flush(world, self, visuals, render_assets);

        cpu_profile.mark(Phase::SystemInput);
        // Process input first - it may queue commands
        let arrows_captured_by_ui =
            self.text_input.has_focus() || self.slider.has_keyboard_focus(world);
        self.input
            .process_input_with_capture(world, input, queue, dt_sec, arrows_captured_by_ui);

        // Spawn any GLTF component trees. This may queue component registrations.
        self.gltf.tick_with_queue(
            world,
            visuals,
            &mut self.skinned_mesh,
            &mut self.renderable,
            queue,
            dt_sec,
        );

        // Bounds, collision inference, and other simulation systems need imported
        // CPU geometry independently of renderer/GPU readiness. Register it as soon
        // as GLTF loading has produced it; prepare_render still owns texture upload,
        // GPU mesh upload, and VisualWorld insertion.
        self.gltf.flush_mesh_imports_only(render_assets);

        cpu_profile.mark(Phase::GltfImports);
        // Flush queued registrations/transform updates *before* systems that need current
        // world matrices / acceleration structures (e.g. raycasting). Whatever
        // scripts built last frame (rockets, effects, pools) registers here.
        queue.flush(world, self, visuals, render_assets);
        cpu_profile.mark(Phase::SpawnFlush);

        // Capture authored bind poses before FrameTick/animation can pose joints.
        self.rigging.reconcile(
            world,
            visuals,
            render_assets,
            &mut self.renderable,
            &mut self.skinned_mesh,
        );
        for owner in self.rigging.take_initialized() {
            self.secondary_motion.armature_initialized(world, owner);
        }

        cpu_profile.mark(Phase::RiggingReconcile);
        // Grid hit surfaces participate in raycasting only while Paint owns scene input.
        // Run this every frame so mode transitions and grid create/delete/visibility changes
        // are reflected before the BVH is built and the next pointer activation is sampled.
        let paint_mode = self
            .editor_context
            .shared_state()
            .lock()
            .expect("editor context state mutex poisoned")
            .interaction_mode
            == crate::engine::ecs::component::EditorInteractionMode::Paint;
        self.grid
            .sync_paint_raycast_targets(world, queue, paint_mode);
        queue.flush(world, self, visuals, render_assets);

        cpu_profile.mark(Phase::PreFrameFlush);
        // Movement observers see input-driven local transforms from this frame, and run
        // before animation sampling. Avoid allocating/dispatching a per-frame event when
        // no script or system asked for it.
        if self.rx.has_global_handlers(SignalKind::FrameTick) {
            self.rx.push_event(
                ComponentId::default(),
                crate::engine::ecs::EventSignal::FrameTick { dt_sec },
            );
            let _ = self.process_signals(world, visuals, render_assets, queue, 100_000);
            queue.flush(world, self, visuals, render_assets);
        }

        cpu_profile.mark(Phase::FrameDispatch);
        self.armature_visualization
            .tick_with_queue(world, &self.gltf, visuals, queue, dt_sec);
        let (
            mesh_bounds_visible,
            body_support_enabled,
            walking_gait_enabled,
            paw_capture_enabled,
            debug_avatar_selection,
            paths_visible,
        ) = {
            let state = self.editor_context.shared_state();
            let state = state.lock().expect("editor context state mutex poisoned");
            (
                state.bounds_visible,
                state.active_editor.is_some() && state.body_support_visible,
                state.active_editor.is_some() && state.walking_gait_visible,
                state.paw_capture_visible,
                state.selected_component,
                state.active_editor.is_some() && state.paths_visible,
            )
        };
        self.bounds_visualization.tick_with_queue(
            world,
            &mut self.gltf_bounds_visualization,
            &self.gltf,
            &self.mesh_bounds,
            mesh_bounds_visible,
            visuals,
            render_assets,
            queue,
        );
        self.zone_visualization
            .tick_with_queue(world, render_assets, queue);
        self.path_visualization
            .tick_with_queue(world, render_assets, queue, paths_visible);
        self.camera_visualization
            .tick_with_queue(world, &self.camera, queue);
        queue.flush(world, self, visuals, render_assets);
        cpu_profile.mark(Phase::DebugVisualizations);

        // Audio clock takeover: once audio output is active, it replaces the
        // default ClockDriver. One set on purpose (a test's) stays.
        if let Some(driver) = self.audio.driver() {
            if self.clock.driver_name() == "system" {
                self.clock.set_driver(driver);
            }
        }

        self.clock.tick(world, visuals, input, dt_sec);

        // Provide tempo + transport to the audio thread scheduler.
        // ClockSystem may be using AudioClockDriver, so this keeps both timelines aligned.
        self.audio
            .update_transport_from_clock(self.clock.beat_now(), self.clock.bpm());
        self.audio_input.tick(world, &mut self.amplitude);
        #[cfg(feature = "voice")]
        self.voice.tick(
            world,
            &mut self.audio,
            &mut self.audio_input,
            &self.multiplayer,
        );

        cpu_profile.mark(Phase::VisualsAudioClock);
        let profile_systems = Self::profile_systems_enabled();
        let phase_started = profile_systems.then(Instant::now);
        if let Some(session) = runtime_session {
            let mut executor =
                crate::engine::ecs::system::animation_keyframe_evaluator::SessionCallbackExecutor::new(
                    session,
                    render_assets,
                    queue,
                    &mut self.benchmarks,
                    &mut self.graphics_settings,
                );
            self.animation.tick_with_beat_and_executor(
                world,
                self.clock.beat_now(),
                self.clock.bpm(),
                &mut self.rx,
                Some(&mut executor),
            );
        } else {
            self.animation.tick_with_beat(
                world,
                self.clock.beat_now(),
                self.clock.bpm(),
                &mut self.rx,
            );
        }
        if let Some(started) = phase_started {
            self.phase_profile.animation += started.elapsed();
        }

        cpu_profile.mark(Phase::Animation);
        // Execute/dispatch any signals emitted by AnimationSystem before downstream systems run.
        let _ = self.process_signals(world, visuals, render_assets, queue, 100_000);
        cpu_profile.mark(Phase::AnimationSignals);
        queue.flush(world, self, visuals, render_assets);
        cpu_profile.mark(Phase::AnimationCommands);
        self.tick_transition_runtime(world, visuals);

        cpu_profile.mark(Phase::Transitions);
        self.transform_operator.tick(world, visuals, input, dt_sec);
        // TOP.fit: measure fits whose content changed (render assets needed).
        self.transform_operator.refresh_fits(world, render_assets, queue);
        queue.flush(world, self, visuals, render_assets);

        cpu_profile.mark(Phase::TransformOperators);
        // Ensure transforms are propagated before any camera systems consume world matrices.
        let phase_started = profile_systems.then(Instant::now);
        self.transform.tick(world, visuals, input, dt_sec);
        if let Some(started) = phase_started {
            self.phase_profile.transform += started.elapsed();
        }

        cpu_profile.mark(Phase::TransformTick);
        // Compute joint palettes from cached world transforms.
        let phase_started = profile_systems.then(Instant::now);
        self.skinned_mesh.tick(world, visuals, input, dt_sec);
        if let Some(started) = phase_started {
            self.phase_profile.skinning += started.elapsed();
        }

        cpu_profile.mark(Phase::Skinning);
        // Spatial acceleration structure built from latest world transforms.
        self.bvh.tick(world, visuals, input, dt_sec);

        cpu_profile.mark(Phase::Bvh);
        // Integrate outer motion before camera/OpenXR publish this frame's eye
        // poses. Click commands capture the previous published eye at dispatch
        // and become motion on the next fixed substep.
        // Seed sweep history before the first proposed fixed-step pose.
        self.prepare_avatar_capsule_contact(world, visuals);
        cpu_profile.mark(Phase::CapsulePrepare);
        let targets = self.static_contact.tick_excluding(world, &self.attachment);
        cpu_profile.mark(Phase::StaticContact);
        self.transform_changed_batch(world, visuals, targets);
        cpu_profile.mark(Phase::ContactPropagation);
        self.grabbable.prepare_climbing_velocity(world);
        cpu_profile.mark(Phase::ContactBeforeVelocity);
        // In XR, the display time step (whole display periods) rather than
        // the wall clock's, so a steady frame rate runs the same number of
        // fixed steps every frame (no uneven motion); the wall clock without.
        let velocity_steps = self.velocity.take_steps(self.xr.display_dt_sec().unwrap_or(dt_sec));
        self.velocity.set_swept_zone_listeners(
            self.rx
                .listener_gate(crate::engine::ecs::SignalKind::ZoneContact),
        );
        #[cfg(test)]
        crate::engine::update_cpu_profile::velocity_steps(velocity_steps);
        // The steps move bodies' world matrices only (contacts, sweeps and
        // carry decks read them); renderables, cameras, lights, skinning and
        // BVH refits follow once, after the last step (transform_deferral.rs).
        // What's inside a moving train car waits for the last step too, unless
        // a rocket is flying: its sweeps read the car's walls in the world.
        let hold = velocity_steps > 0
            && crate::engine::ecs::system::transform_deferral::barriers_enabled()
            && !self.velocity.sweeps_world(world);
        crate::engine::ecs::system::transform_deferral::defer_visuals();
        crate::engine::ecs::system::transform_deferral::hold_barriers(hold);
        for _ in 0..velocity_steps {
            self.velocity.sense_springs(world, &mut self.static_contact, queue);
            self.velocity.step(world, queue);
            cpu_profile.mark(Phase::VelocityIntegrate);
            queue.flush(world, self, visuals, render_assets);
            cpu_profile.mark(Phase::VelocityFlush);
            let step_sec = crate::engine::ecs::system::velocity_system::step_sec() as f32;
            // Bodies on paths (train cars) move this step, before the carry
            // reads their decks (path_constraint_system.rs).
            let railed = crate::engine::ecs::system::path_constraint_system::step(world, step_sec);
            cpu_profile.mark(Phase::PathStep);
            self.transform_changed_batch(world, visuals, railed);
            cpu_profile.mark(Phase::PathPropagation);
            // Riders on a moving deck follow this step's deck motion before
            // contacts resolve against the deck (see attachment_carry.rs).
            let roots = self.attachment.step_carries(world, queue, step_sec);
            self.transform_changed_batch(world, visuals, roots);
            for change in self.attachment.take_carry_contacts() {
                self.static_contact.apply_carry(change);
            }
            cpu_profile.mark(Phase::CarryRiders);
            self.prepare_avatar_capsule_contact(world, visuals);
            cpu_profile.mark(Phase::StepCapsules);
            // The contact pass syncs too, then with nothing left to take in:
            // done here only so it is timed apart.
            self.static_contact.sync_index(world);
            cpu_profile.mark(Phase::ContactIndexSync);
            let targets = self.static_contact.tick_substep(world, &self.attachment);
            self.transform_changed_batch(world, visuals, targets);
            cpu_profile.mark(Phase::VelocityContact);
        }
        let moved: Vec<_> = crate::engine::ecs::system::transform_deferral::finish()
            .into_iter()
            .filter(|&id| world.get_component_record(id).is_some())
            .collect();
        self.transform_changed_batch(world, visuals, moved);
        crate::engine::ecs::system::transform_deferral::settled();

        cpu_profile.mark(Phase::DeferredTransformVisuals);
        // Publish post-physics owned poses; apply received ones before cameras.
        let packets_before = self
            .vr_perf_enabled
            .then(|| self.udp_channels.received_datagrams());
        let phase_started = (profile_systems || self.vr_perf_enabled).then(Instant::now);
        // Probes measure this frame's post-physics motion before it is sent.
        self.multiplayer_blending.tick_probes(world, dt_sec);
        self.multiplayer.tick(world, queue, dt_sec);
        self.udp_channels.tick_with_udp(world, queue, &self.udp);
        // Webcam body pose for this frame, ahead of avatar control and IK.
        self.mediapipe_tracking.tick_with_udp(world, queue, &self.udp);
        queue.flush(world, self, visuals, render_assets);
        cpu_profile.mark(Phase::CameraXr);
        // Shared objects: claims, this frame's poses out, received ones to
        // their blends.
        self.replication.tick(
            world,
            &mut self.multiplayer,
            &mut self.grabbable,
            queue,
            dt_sec,
        );
        queue.flush(world, self, visuals, render_assets);
        cpu_profile.mark(Phase::Replication);
        // Blends take the corrections received so far and move their
        // transforms one frame, ahead of cameras and avatar solving.
        self.multiplayer_blending
            .tick_blends(world, &self.transform_operator, queue, dt_sec);
        queue.flush(world, self, visuals, render_assets);
        // Riders standing on what a blend just moved go with it.
        let roots = self.attachment.follow_blended_decks(world);
        self.transform_changed_batch(world, visuals, roots);
        // Peers riding a vehicle are shown on it where it is now.
        if self
            .multiplayer_blending
            .tick_carried_blends(world, &self.transform_operator, queue, dt_sec)
        {
            queue.flush(world, self, visuals, render_assets);
        }
        if let Some(started) = phase_started {
            let elapsed = started.elapsed();
            if profile_systems {
                self.phase_profile.network += elapsed;
            }
            if let Some(before) = packets_before {
                self.vr_perf_pre_xr.network = elapsed;
                self.vr_perf_pre_xr.typed_datagrams =
                    self.udp_channels.received_datagrams().saturating_sub(before);
            }
        }
        // Update window camera + select active XR camera rig before OpenXR consumes it.
        self.camera.tick(world, visuals, input, dt_sec);
        // Locate one presentation sample before head/hand poses and avatar solving.
        // Rendering consumes the prepared frame rather than locating a second sample.
        self.xr
            .prepare_frame(
                world,
                visuals,
                self.xr_settings.floor_correction_meters() + self.locomotion_contact.offset(),
            );
        let phase_started = profile_systems.then(Instant::now);
        self.xr
            .tick_with_queue(world, visuals, input, queue, dt_sec);
        self.xr.publish_resolution_info(&mut self.graphics_settings, queue);
        if let Some(started) = phase_started {
            self.phase_profile.xr += started.elapsed();
        }
        cpu_profile.mark(Phase::CameraXr);
        // Controller pose updates should be visible to raycasting/gestures this frame.
        queue.flush(world, self, visuals, render_assets);
        self.tick_transition_runtime(world, visuals);
        let xr_locomotion_started = self.vr_perf_enabled.then(Instant::now);
        let emote_stick_owner = self.xr_emotes.tick(
            self.xr.xr_gamepad_state(),
            self.input_settings.expression_stick(),
            super::super::xr_emote_system::Scene {
                world,
                visuals,
                render_assets,
                queue,
                rx: &mut self.rx,
            },
        );
        // A press that gets in or out of a seat is that and nothing else.
        let mut gamepad = *self.xr.xr_gamepad_state();
        let seat_button = match self.input_settings.seat_button() {
            crate::engine::ecs::system::SeatButton::A => &mut gamepad.hands[1].button_a,
            crate::engine::ecs::system::SeatButton::B => &mut gamepad.hands[1].button_b,
        };
        let seat_down = gamepad.active && seat_button.is_some_and(|button| button.0);
        if self.attachment.tick_seat_button(world, seat_down, dt_sec, queue) {
            *seat_button = Some((false, 0.0));
        }
        self.input_xr_gamepad.tick_with_settings(
            world,
            visuals,
            gamepad,
            self.input_settings.xr_stick_mode(),
            emote_stick_owner,
            queue,
            dt_sec,
        );
        queue.flush(world, self, visuals, render_assets);
        if let Some(started) = xr_locomotion_started {
            self.vr_perf_pre_xr.xr_locomotion = started.elapsed();
        }
        self.tick_transition_runtime(world, visuals);
        self.prepare_avatar_capsule_contact(world, visuals);
        let targets = if self.input_xr_gamepad.moved() {
            self.static_contact.tick_locomotion(world, &self.attachment)
        } else {
            self.static_contact.tick_excluding(world, &self.attachment)
        };
        self.transform_changed_batch(world, visuals, targets);
        self.static_contact.apply_pushes(world, dt_sec);

        cpu_profile.mark(Phase::XrInputContact);
        // Camera-dependent gizmo transforms must settle before pointer rays query the BVH.
        self.xr.publish_eye_cameras(world, visuals);
        // XR wins whenever an active rig has published at least one eye.
        let stereo_active = visuals.active_xr_camera().is_some()
            && visuals
                .visual_camera(crate::engine::graphics::CameraTarget::Xr)
                .is_some_and(|c| !c.eyes.is_empty());
        self.transform_operator
            .set_stereoscopic_active(stereo_active);
        let gizmo_anchors = self.transform_gizmo.update_camera_scales(
            world,
            visuals,
            self.camera.has_active_window_camera(),
        );
        self.transform_changed_batch(world, visuals, gizmo_anchors);
        self.bvh.tick(world, visuals, input, dt_sec);

        let activations = self
            .pointer
            .build_activations(world, input, self.xr.xr_input_state());

        self.raycast.tick_with_queue(
            world,
            visuals,
            input,
            &mut self.rx,
            &self.bvh,
            &activations,
            &self.pointer,
            dt_sec,
        );

        // Execute/dispatch any signals produced by raycast immediately (e.g. RayIntersected).
        let _ = self.process_signals(world, visuals, render_assets, queue, 100_000);

        // Gestures interpret ray hits + input into drag events.
        self.attachment.begin_frame();
        self.gesture.grab_toggle = crate::engine::ecs::system::GrabToggle {
            tools: self.input_settings.grab_mode(true) == crate::engine::ecs::system::GrabMode::Toggle,
            objects: self.input_settings.grab_mode(false) == crate::engine::ecs::system::GrabMode::Toggle,
        };
        self.gesture.tick_with_rx_and_attachments(
            world,
            input,
            &activations,
            &self.pointer,
            &self.raycast,
            &mut self.attachment,
            &mut self.rx,
        );

        // Execute/dispatch gesture-produced signals immediately (e.g. DragStart/DragMove/DragEnd).
        let _ = self.process_signals(world, visuals, render_assets, queue, 100_000);

        self.tick_grip_motion(
            world,
            visuals,
            render_assets,
            queue,
            input.wheel_delta.1,
            dt_sec,
        );

        // Gizmos consume drag events and apply transform changes.
        self.transform_gizmo
            .tick_with_queue(world, input, queue, &mut self.rx);

        // Execute/dispatch gizmo-produced signals immediately (if any).
        let _ = self.process_signals(world, visuals, render_assets, queue, 100_000);

        // Bridge buffered platform text input after gesture-driven focus changes have landed.
        self.text_input.tick_with_queue(world, input, queue);
        let _ = self.process_signals(world, visuals, render_assets, queue, 100_000);

        // Apply gizmo transform updates immediately so visuals reflect the drag this frame.
        queue.flush(world, self, visuals, render_assets);
        self.tick_transition_runtime(world, visuals);

        self.xr_eye_tracking.set_native_eyes(self.xr.native_eyes());
        self.xr_eye_tracking
            .tick_with_udp(world, &mut self.rx, &self.udp);
        let _ = self.process_signals(world, visuals, render_assets, queue, 100_000);

        cpu_profile.mark(Phase::RayGestureInput);
        // Avatar body yaw: smoothly rotate body to follow head when yaw diverges.
        // Runs after OpenXR + raycasts + gestures so avatar_driven_t.matrix_world is current.
        let phase_started = profile_systems.then(Instant::now);
        self.avatar_body_yaw.tick(world, queue, dt_sec);
        self.avatar_control.tick(
            world,
            input,
            render_assets,
            &mut self.joint_basis_retargeting,
            &mut self.humanoid_bone_map,
            queue,
            dt_sec,
            &self.transform_operator,
        );
        // AVC can queue head-restoration and first-tick splice transforms. Commit
        // them before body-follow samples the displaced head: body-follow must
        // never consume queued/stale AVC transforms.
        self.lower_body_ik
            .prepare_bindings(world, &self.humanoid_bone_map, queue);
        self.upper_body_ik
            .prepare_bindings(world, &self.humanoid_bone_map, queue);
        queue.flush(world, self, visuals, render_assets);
        cpu_profile.mark(Phase::IkAvatarControl);
        // The solvers below write bones one after another and read only world
        // matrices: their renderables, cameras, lights, skinning marks and BVH
        // refits follow once, batched, after the arm chains
        // (transform_deferral.rs). Opt-in while measured.
        let defer_ik = crate::engine::ecs::system::transform_deferral::ik_deferral_enabled();
        if defer_ik {
            crate::engine::ecs::system::transform_deferral::defer_visuals();
        }
        // Avatar swaps and reparenting can change membership between mount events.
        self.attachment.sync_mounted_avatars(world);
        // The body solver picks each avatar's mode and torso pitch; the upper
        // body solver writes the torso before head/neck placement reads it.
        let (support_debug, walking_debug) = self.body_solver.prepare_debug(
            world,
            &self.camera,
            body_support_enabled,
            walking_gait_enabled,
            paw_capture_enabled,
            debug_avatar_selection,
        );
        self.lower_body_ik.set_debug_targets(support_debug, walking_debug);
        self.body_solver.tick(
            world,
            queue,
            &self.upper_body_ik,
            &self.lower_body_ik,
            &self.attachment,
            dt_sec,
        );
        self.body_solver.draw_debug(world, visuals, queue, dt_sec);
        self.body_solver.apply_body_yaw(world);
        self.body_solver.apply_posture_colliders(world);
        self.upper_body_ik.release_seats(world, queue);
        self.upper_body_ik.tick(world, queue, &self.body_solver);
        self.lower_body_ik.sync_modes(&self.body_solver);
        queue.flush(world, self, visuals, render_assets);
        self.tick_transition_runtime(world, visuals);
        cpu_profile.mark(Phase::IkBodyAndTorso);
        // Native head/neck/body geometry replaces legacy follow for eligible
        // rigs. Publish the coordinated root/neck/head pose before arm IK reads
        // shoulder worlds; unsupported rigs use the mutually exclusive fallback.
        self.head_neck_body_constraint
            .tick(world, queue, &self.attachment);
        queue.flush(world, self, visuals, render_assets);
        cpu_profile.mark(Phase::IkHeadNeck);
        self.lower_body_ik
            .sync_tracking(world, &self.mediapipe_tracking);
        self.lower_body_ik.tick(
            world,
            queue,
            &mut self.static_contact,
            &self.attachment,
            &self.humanoid_bone_map,
            dt_sec,
        );
        if self.upper_body_ik.tick_seated(world, queue) {
            // Hand targets and arms start from the shoulders this placed.
            queue.flush(world, self, visuals, render_assets);
        }
        // Locomotion contact: what gap the legs left between the posture's
        // contacts and their support shifts the tracked world (applied at
        // the next frame's XR prepare).
        let (tracked, gap) = self.lower_body_ik.xr_contact_gap();
        self.locomotion_contact.update(tracked, gap, dt_sec);
        if self.locomotion_contact.debug_due(dt_sec) {
            crate::engine::ecs::system::locomotion_contact::print_debug(
                world,
                &self.lower_body_ik,
                self.xr_settings.floor_correction_meters(),
                &self.locomotion_contact,
                tracked,
                gap,
            );
        }
        self.lower_body_ik.draw_walking_debug(world, visuals, queue, dt_sec);
        cpu_profile.mark(Phase::IkLegs);
        // Untracked hands' targets (shoulders are placed by now), then arm IK.
        self.hand_pose_simulation.tick(
            world,
            queue,
            &self.avatar_control,
            &self.pointer,
            &self.grabbable,
            &self.raycast,
            input,
            dt_sec,
        );
        queue.flush(world, self, visuals, render_assets);
        cpu_profile.mark(Phase::IkHandTargets);
        self.ik.tick(world, queue, dt_sec);
        if let Some(started) = phase_started {
            self.phase_profile.avatar_ik += started.elapsed();
        }
        queue.flush(world, self, visuals, render_assets);
        self.tick_transition_runtime(world, visuals);

        cpu_profile.mark(Phase::AvatarIk);
        if defer_ik {
            let (written, writes) =
                crate::engine::ecs::system::transform_deferral::finish_counted();
            let written: Vec<_> = written
                .into_iter()
                .filter(|&id| world.get_component_record(id).is_some())
                .collect();
            crate::engine::frame_timings::add_ik_transforms(writes, written.len());
            self.transform_changed_batch(world, visuals, written);
            queue.flush(world, self, visuals, render_assets);
        }
        cpu_profile.mark(Phase::IkDeferredVisuals);
        self.hand_tracking
            .set_openxr_frame(self.xr.hand_tracking_frame());
        self.hand_tracking.tick(
            world,
            &mut self.humanoid_bone_map,
            &self.joint_basis_retargeting,
            queue,
            dt_sec,
        );
        queue.flush(world, self, visuals, render_assets);

        cpu_profile.mark(Phase::HandTracking);
        // Post-pose stage: propagate primary pose, solve tails, explicitly propagate
        // the affected spring subtrees, then refresh skin palettes for the frame that
        // will actually be rendered. TransformSystem::tick is event-driven/no-op, so
        // secondary-motion writes must identify the roots that need propagation.
        self.transform.tick(world, visuals, input, dt_sec);
        // Ragdolls take the primary pose over before secondary motion, and
        // propagate first, so hair and clothing follow the fallen body.
        let ragdoll_roots = self.ragdoll.tick(world, &mut self.humanoid_bone_map, dt_sec);
        if !ragdoll_roots.is_empty() {
            self.transform_changed_batch(world, visuals, ragdoll_roots);
        }
        cpu_profile.mark(Phase::Ragdoll);
        let vr_stage_started = self.vr_perf_enabled.then(Instant::now);
        let secondary_motion_enabled = self.graphics_settings.secondary_motion_enabled();
        let secondary_motion_paused = self.graphics_settings.secondary_motion_paused();
        if secondary_motion_enabled && !secondary_motion_paused {
            self.secondary_motion_constraint
                .tick(world, &self.secondary_motion, dt_sec);
        } else if !secondary_motion_enabled {
            self.secondary_motion_constraint.reset_motion_history();
        }
        // Hair aboard an enclosed vehicle moves with its air, not the world's.
        self.secondary_motion
            .set_air_frames(self.attachment.air_frames(world));
        let surfaces = self.static_contact.support_index(world);
        let dirty_chain_transform_roots = self.secondary_motion.tick_with_collisions(
            world,
            dt_sec,
            self.secondary_motion_constraint.directives(),
            secondary_motion_enabled,
            secondary_motion_paused,
            Some(surfaces),
        );
        if let Some(started) = vr_stage_started {
            self.vr_perf_pre_xr.secondary_motion = started.elapsed();
        }
        cpu_profile.mark(Phase::SecondaryMotion);
        let vr_stage_started = self.vr_perf_enabled.then(Instant::now);
        self.transform_changed_batch(world, visuals, dirty_chain_transform_roots);
        if let Some(started) = vr_stage_started {
            self.vr_perf_pre_xr.spring_transform_propagation = started.elapsed();
        }
        cpu_profile.mark(Phase::SpringPropagation);
        let vr_stage_started = self.vr_perf_enabled.then(Instant::now);
        if secondary_motion_enabled {
            self.spring_bone_visualization.tick_with_queue(
                world,
                &self.secondary_motion,
                render_assets,
                queue,
            );
        } else {
            self.spring_bone_visualization.suspend(queue);
        }
        if let Some(started) = vr_stage_started {
            self.vr_perf_pre_xr.spring_visualization = started.elapsed();
        }
        let vr_stage_started = self.vr_perf_enabled.then(Instant::now);
        self.skinned_mesh.tick(world, visuals, input, dt_sec);
        if let Some(started) = vr_stage_started {
            self.vr_perf_pre_xr.post_secondary_skinning = started.elapsed();
        }

        if profile_systems {
            self.finish_phase_profile_frame();
        }

        cpu_profile.mark(Phase::SpringVisualsSkin);
        // Flex-column position pass: emit UpdateTransform for dirty LayoutComponent subtrees.
        // Runs after transforms are propagated so initial world matrices are valid.
        self.layout.tick(world, queue);
        // Things shown where their source is as seen (XR third person's
        // controllers), from the last rendered frame's view offset; the
        // flush below applies them.
        let view_offset = self.xr.third_person_view_offset();
        self.view_follow.tick(world, queue, view_offset);
        let vr_stage_started = self.vr_perf_enabled.then(Instant::now);
        queue.flush(world, self, visuals, render_assets);
        cpu_profile.mark(Phase::Layout);
        if crate::engine::ecs::system::selection_system::refresh_all_existing_selection_overlays(
            world, queue,
        ) {
            queue.flush(world, self, visuals, render_assets);
        }
        if let Some(started) = vr_stage_started {
            self.vr_perf_pre_xr.post_pose_command_flush = started.elapsed();
        }
        cpu_profile.mark(Phase::SelectionOverlays);

        self.fit_bounds.tick(world, render_assets, queue);

        // Remeasure any pending preview shells whose styled content now has
        // layout-generated background quads (RenderableComponents) available.
        self.asset_system
            .remeasure_pending_previews(world, render_assets, queue);
        // Flush immediately so the UpdateTransform intent (centering + scale)
        // takes effect on this frame, not the next.
        queue.flush(world, self, visuals, render_assets);

        cpu_profile.mark(Phase::LayoutTail);
        // Levels of detail for where the viewer is this frame: the XR camera,
        // else the window's.
        let viewer = self
            .camera
            .active_xr_camera_component()
            .or_else(|| self.camera.active_window_camera_component())
            .and_then(|camera| TransformSystem::world_position(world, camera));
        self.lod.set_distance_scale(self.graphics_settings.lod_distance_scale());
        self.lod.tick(world, viewer);
        cpu_profile.mark(Phase::Lod);
        self.renderable.tick(world, visuals, input, dt_sec);
        self.particles.tick(world, visuals, dt_sec);
        self.tube_trails.tick(world, visuals, dt_sec);

        self.renderer_stats
            .tick_with_queue(world, visuals, queue, dt_sec);

        self.text.tick(world, visuals, input, dt_sec);
        cpu_profile.mark(Phase::RenderablesAndText);

        self.zone_observation
            .tick(world, &self.attachment, &mut self.rx);
        cpu_profile.mark(Phase::ZoneObservation);
        // Rooms follow the same viewer as levels of detail.
        self.rooms.set_load_offset(self.graphics_settings.room_load_offset());
        self.rooms.tick(world, viewer, dt_sec, &mut self.rx);
        cpu_profile.mark(Phase::Rooms);
        // Parts below their burn line lose integrity over time.
        crate::engine::ecs::system::integrity_system::burn(world, dt_sec, &mut self.rx);
        cpu_profile.mark(Phase::Burning);
        // Deliver observer events before the runtime services this frame's callbacks.
        let _ = self.process_signals(world, visuals, render_assets, queue, 100_000);
        // After the signals, so a vibration asked for by now starts this frame.
        self.haptics.tick(world, dt_sec, &mut [&mut self.xr]);
        cpu_profile.mark(Phase::PublishSignals);

        self.light.tick(world, visuals, input, dt_sec);
        self.graphics_settings.publish(visuals);
        // Mount/AVC/ancestor changes above are reflected before mirror captures.
        self.camera.refresh_window_avatar_view(world, visuals);
        self.xr.publish_eye_cameras(world, visuals);
        cpu_profile.mark(Phase::LightsAndCameras);
        if self
            .body_solver
            .sync_paw_capture(world, visuals, render_assets, &mut self.rx, queue)
        {
            queue.flush(world, self, visuals, render_assets);
        }
        self.mirror.tick(world, visuals, input, dt_sec);
        for texture_component in self.mirror.take_pending_texture_registrations() {
            self.register_texture(world, visuals, texture_component);
        }
        // Capture-target cameras: finished captures report CaptureReady, and
        // this frame's capture() requests go to the renderer.
        self.camera.publish_camera_captures(world, visuals, queue);
        cpu_profile.mark(Phase::VisualPublication);
    }
}
