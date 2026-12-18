use super::SystemWorld;
use crate::engine::ecs::SignalEmitter;
use crate::engine::ecs::{EventSignal, World};
use crate::engine::graphics::{RenderAssets, RenderUploader, VisualWorld};

impl SystemWorld {
    /// Switched-off subtrees (World::set_subtree_rendered): every component
    /// under a hidden root, recomputed only when the switches or the world's
    /// topology changed, so renderables added later under a hidden root (a
    /// lazy build, a model loading) start hidden too.
    fn sync_render_visibility(&mut self, world: &World, visuals: &mut VisualWorld) {
        let key = (world.render_hidden_revision(), world.query_revision());
        if visuals.hidden_set_current(key) {
            return;
        }
        let mut hidden = std::collections::HashSet::new();
        let mut stack: Vec<_> = world.render_hidden_roots().collect();
        while let Some(id) = stack.pop() {
            if !hidden.insert(id) {
                continue;
            }
            stack.extend(world.children_of(id).iter().copied());
        }
        visuals.set_hidden_components(hidden);
    }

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
        self.rigging.flush_retired(render_assets, uploader);
        self.sync_render_visibility(world, visuals);
        let mut destruction = std::mem::take(&mut self.destroyable);
        destruction.prepare(self, world, visuals, render_assets, uploader);
        // The same impacts lower Integrity on any part they reach, cut or not.
        let impacts = destruction.take_impacts();
        crate::engine::ecs::system::integrity_system::apply_damage(world, &impacts, queue);
        // Their blasts push Blastable bodies (vehicles).
        self.blast.apply(world, &impacts, queue);
        self.ragdoll.record_impacts(&impacts);
        self.destroyable = destruction;

        // MMS callbacks are serviced after simulation tick. Publish their
        // coalesced material updates before this frame's draw preparation.
        self.material.tick(world, visuals);
        self.renderable.refresh_material_topology(world, visuals);
        self.particles.prepare(world, visuals, render_assets, uploader);
        self.tube_trails.prepare(world, visuals, render_assets, uploader);
        // Ensure any imported assets are registered before renderables try to resolve meshes/textures.
        self.gltf
            .flush_imports(render_assets, &mut self.texture, uploader);

        self.implicit_surface.reconcile_and_build(
            world,
            visuals,
            render_assets,
            uploader,
            &mut self.mesh_bounds,
        );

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
