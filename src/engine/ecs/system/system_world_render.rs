use super::SystemWorld;
use crate::engine::ecs::SignalEmitter;
use crate::engine::ecs::{EventSignal, World};
use crate::engine::graphics::{RenderAssets, RenderUploader, VisualWorld};

impl SystemWorld {
    /// Prepare render state before issuing a frame.
    ///
    /// This flushes any pending renderables by uploading meshes and inserting GPU-ready
    /// instances into `VisualWorld`.
    pub fn prepare_render(
        &mut self,
        world: &mut World,
        visuals: &mut VisualWorld,
        render_assets: &mut RenderAssets,
        uploader: &mut dyn RenderUploader,
        queue: &mut crate::engine::ecs::CommandQueue,
    ) {
        use crate::engine::update_phases::Phase;
        let mut laps = crate::engine::frame_timings::PhaseLaps::new(Phase::PrepUploads);
        self.rigging.flush_retired(render_assets, uploader);
        // Switched-off subtrees, renderables added later under one included.
        visuals.sync_hidden_components(world);
        laps.mark(Phase::PrepHiddenRooms);
        let mut destruction = std::mem::take(&mut self.destroyable);
        destruction.prepare(self, world, visuals, render_assets, uploader);
        // The same impacts lower Integrity on any part they reach, cut or not.
        let impacts = destruction.take_impacts();
        crate::engine::ecs::system::integrity_system::apply_damage(world, &impacts, queue);
        // Their blasts push Blastable bodies (vehicles).
        self.blast.apply(world, &impacts, queue);
        self.ragdoll.record_impacts(&impacts);
        self.destroyable = destruction;
        laps.mark(Phase::PrepDamage);

        // MMS callbacks are serviced after simulation tick. Publish their
        // coalesced material updates before this frame's draw preparation.
        self.material.tick(world, visuals);
        self.renderable.refresh_material_topology(world, visuals);
        self.particles.prepare(world, visuals, render_assets, uploader);
        self.tube_trails.prepare(world, visuals, render_assets, uploader);
        laps.mark(Phase::PrepMaterialsParticles);
        // Ensure any imported assets are registered before renderables try to resolve meshes/textures.
        self.gltf
            .flush_imports(render_assets, &mut self.texture, uploader);
        laps.mark(Phase::PrepUploads);

        self.implicit_surface.reconcile_and_build(
            world,
            visuals,
            render_assets,
            uploader,
            &mut self.mesh_bounds,
        );

        laps.mark(Phase::PrepImplicitSurfaces);
        let collapse_roots = self.combine_mesh.reconcile_and_build(
            world,
            visuals,
            render_assets,
            uploader,
            &mut self.renderable,
            &mut self.mesh_bounds,
        );
        self.combine_mesh.flush_occlusion_textures(visuals, uploader);
        for source_root in collapse_roots {
            if let Some(old_parent) = world.parent_of(source_root) {
                queue.push_event(
                    source_root,
                    EventSignal::ParentChanged {
                        child: source_root,
                        old_parent: Some(old_parent),
                        new_parent: None,
                    },
                );
            }
            self.remove_subtree_immediate(world, visuals, source_root);
        }

        laps.mark(Phase::PrepCombinedMeshes);

        let flushed_renderables =
            self.renderable
                .flush_pending(world, visuals, render_assets, uploader, queue);
        if let Some(bakes) = &mut world.geometry_bakes {
            bakes.release_retired(render_assets, uploader);
        }
        if flushed_renderables {
            self.clipping.resync_after_renderable_flush(world, visuals);
            // Material-base capture requests need the just-published surface
            // handles before allocating this frame's per-view runtime textures.
            self.mirror.refresh_captures(world, visuals);
            for texture in self.mirror.take_pending_texture_registrations() {
                self.register_texture(world, visuals, texture);
            }
        }

        self.bounds_visualization.bvh.prepare(
            world,
            visuals,
            render_assets,
            uploader,
            &mut self.bvh,
            &mut self.static_contact,
        );

        self.render_to_texture.reconcile_consumers(world);
        self.render_to_texture.flush_pending(visuals, uploader);

        // Must run after renderables are flushed so instance handles exist.
        self.texture.flush_pending(world, visuals, uploader);

        // Asked for from MMS (Performance.request_draw_census): this frame's
        // draws, once.
        if crate::engine::graphics::draw_census::take_request() {
            match crate::engine::graphics::draw_census::write(world, visuals) {
                Ok(path) => eprintln!("[perf] draw census saved to {path}"),
                Err(error) => eprintln!("[perf] draw census failed: {error}"),
            }
        }
    }
}
