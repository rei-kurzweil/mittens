//! Which combined meshes need work: every batch is settled (its output is
//! current), dirty (to be looked at when it next draws) or unpacked by
//! damage, and only a noted change moves a settled one to dirty. A frame in
//! which nothing changed visits no batch; one in which only their frames
//! moved updates those batches' place.
//!
//! The changes: the world's topology log (parts added, removed, reparented),
//! `BatchWatch` (writes to parts, frames and what hangs on them), meshes
//! imported, and materials bound or rebound.
use super::*;

/// The inputs of a batch when its output was last found current.
#[derive(Debug, Default)]
pub(super) struct SettledBatch {
    /// Empty for one whose sources were removed once baked.
    pub sources: Vec<(ComponentId, CpuMeshHandle, MaterialHandle)>,
    /// Every transform between a source and the root, with its local model.
    pub transforms: Vec<(ComponentId, [[f32; 4]; 4])>,
    /// A source's mesh is an imported one, which can be replaced under its key.
    pub imported: bool,
}

impl SettledBatch {
    /// `None` for a batch whose sources follow more than their own transforms
    /// (operators, layout): that one is checked every time it draws.
    pub fn of(
        world: &World,
        assets: &RenderAssets,
        root: ComponentId,
        sources: &[ComponentId],
    ) -> Option<Self> {
        let mut settled = Self::default();
        let mut seen = HashSet::new();
        for &source in sources {
            if !structural_source_path(world, root, source) {
                return None;
            }
            settled.imported |= world
                .children_of(source)
                .iter()
                .any(|&child| world.get_component_by_id_as::<MeshComponent>(child).is_some());
            let mesh = source_mesh(world, assets, source)?;
            let renderable = &world.get_component_by_id_as::<RenderableComponent>(source)?.renderable;
            settled.sources.push((source, mesh, renderable.material));
            let mut node = Some(source);
            while let Some(id) = node.filter(|&id| id != root && seen.insert(id)) {
                if let Some(transform) = world.get_component_by_id_as::<TransformComponent>(id) {
                    settled.transforms.push((id, transform.transform.model));
                }
                node = world.parent_of(id);
            }
        }
        Some(settled)
    }

    fn unchanged(&self, world: &World, assets: &RenderAssets) -> bool {
        self.sources.iter().all(|&(id, mesh, material)| {
            world
                .get_component_by_id_as::<RenderableComponent>(id)
                .is_some_and(|r| r.renderable.material == material)
                && source_mesh(world, assets, id) == Some(mesh)
        }) && self.transforms.iter().all(|(id, model)| {
            world
                .get_component_by_id_as::<TransformComponent>(*id)
                .is_some_and(|t| t.transform.model == *model)
        })
    }

    fn parts(&self) -> impl Iterator<Item = ComponentId> + '_ {
        let sources = self.sources.iter().map(|&(id, ..)| id);
        sources.chain(self.transforms.iter().map(|&(id, _)| id))
    }
}

/// What the batches were last brought up to date with.
#[derive(Debug, Default)]
pub(super) struct Seen {
    /// In the world's topology log; `None` until the first pass.
    topology: Option<u64>,
    imports: u64,
    materials: u64,
}

impl CombineMeshSystem {
    pub(super) fn settle(&mut self, world: &mut World, root: ComponentId, batch: SettledBatch) {
        for part in batch.parts() {
            self.part_of.insert(part, root);
            world.batch_watch.watch_part(part, true);
        }
        self.settled.insert(root, batch);
    }

    pub(super) fn unsettle(&mut self, world: &mut World, root: ComponentId) -> bool {
        let Some(batch) = self.settled.remove(&root) else {
            return false;
        };
        for part in batch.parts() {
            self.part_of.remove(&part);
            world.batch_watch.watch_part(part, false);
        }
        true
    }

    fn disturb(&mut self, world: &mut World, root: ComponentId) {
        if self.unsettle(world, root) {
            self.dirty.insert(root);
        }
    }

    /// Note what `root` hangs from, up to its nearest transform: that one's
    /// moves are its moves.
    pub(super) fn watch_above(&mut self, world: &mut World, root: ComponentId) {
        let mut above = Vec::new();
        let mut node = world.parent_of(root);
        while let Some(id) = node {
            above.push(id);
            if world.get_component_by_id_as::<TransformComponent>(id).is_some() {
                break;
            }
            node = world.parent_of(id);
        }
        if self.above.get(&root) == Some(&above) {
            return;
        }
        self.unwatch_above(world, root);
        for &id in &above {
            self.below.entry(id).or_default().push(root);
            world.batch_watch.watch_frame(id, true);
        }
        self.above.insert(root, above);
    }

    pub(super) fn unwatch_above(&mut self, world: &mut World, root: ComponentId) {
        for id in self.above.remove(&root).unwrap_or_default() {
            if let Some(roots) = self.below.get_mut(&id) {
                roots.retain(|&other| other != root);
                if roots.is_empty() {
                    self.below.remove(&id);
                    world.batch_watch.watch_frame(id, false);
                }
            }
        }
    }

    /// Put `root`'s output where the batch is now.
    pub(super) fn place(
        &mut self,
        world: &World,
        visuals: &mut VisualWorld,
        mesh_bounds: &mut MeshBoundsSystem,
        root: ComponentId,
    ) {
        if let Some(output) = self.outputs.get_mut(&root)
            && let Some(root_model) = TransformSystem::world_model(world, root)
            && output.root_model != root_model
        {
            let _ = visuals.update_model(output.handle, root_model);
            output.root_model = root_model;
            mesh_bounds.update_model(root, root_model);
        }
    }

    /// Bind a settled batch's material again; false if it has yet to be made.
    fn rebind(&self, world: &World, visuals: &mut VisualWorld, root: ComponentId) -> bool {
        let first = self.settled.get(&root).and_then(|batch| batch.sources.first());
        let source = super::super::material_system::MaterialSystem::resolve_source(
            world,
            first.map_or(root, |source| source.0),
        );
        if source.is_some_and(|source| visuals.materials.source_instance(source).is_none()) {
            return false;
        }
        if let Some(output) = self.outputs.get(&root) {
            Self::bind_material(visuals, output, source);
        }
        true
    }

    fn forget(
        &mut self,
        world: &mut World,
        visuals: &mut VisualWorld,
        assets: &mut RenderAssets,
        uploader: &mut dyn MeshUploader,
        mesh_bounds: &mut MeshBoundsSystem,
        root: ComponentId,
    ) {
        self.unsettle(world, root);
        self.unwatch_above(world, root);
        self.dirty.remove(&root);
        self.unpacked.remove(&root);
        self.cut_batches.remove(&root);
        if let Some(output) = self.outputs.remove(&root) {
            output.retire(visuals, assets, uploader);
            mesh_bounds.remove(root);
        }
    }

    /// Take in what changed since the last pass.
    pub(super) fn note_changes(
        &mut self,
        world: &mut World,
        visuals: &mut VisualWorld,
        assets: &mut RenderAssets,
        uploader: &mut dyn MeshUploader,
        renderables: &mut RenderableSystem,
        mesh_bounds: &mut MeshBoundsSystem,
    ) {
        let log: Option<HashSet<_>> = self
            .seen
            .topology
            .and_then(|cursor| world.topology_changes_since(cursor))
            .map(|changes| changes.iter().copied().collect());
        self.seen.topology = Some(world.topology_cursor());
        let noted = world.batch_watch.take();
        // Nodes whose batch, the nearest above them, has to look again.
        let mut touched: Vec<_> = noted.inputs.into_iter().collect();
        let mut moved: HashSet<ComponentId> = HashSet::new();
        if let Some(log) = log {
            for &id in &log {
                if world.get_component_record(id).is_none() {
                    self.forget(world, visuals, assets, uploader, mesh_bounds, id);
                } else if world.get_component_by_id_as::<CombineMeshComponent>(id).is_some()
                    && !self.settled.contains_key(&id)
                    && !self.unpacked.contains(&id)
                {
                    self.dirty.insert(id);
                }
                // An operator or a transform may have come between a batch
                // and what it hung from.
                for root in self.below.get(&id).cloned().unwrap_or_default() {
                    if world.get_component_record(root).is_none() {
                        continue;
                    }
                    self.watch_above(world, root);
                    moved.insert(root);
                    let ordinary = std::iter::once(&root)
                        .chain(self.above.get(&root).into_iter().flatten())
                        .all(|&node| ordinary_transform_node(world, node));
                    if !ordinary && self.settled.get(&root).is_some_and(|b| !b.sources.is_empty()) {
                        self.disturb(world, root);
                    }
                }
                if self.above.contains_key(&id) {
                    self.watch_above(world, id);
                    moved.insert(id);
                }
            }
            touched.extend(log);
        } else {
            // First pass, or too much changed to tell what.
            let live: HashSet<_> = world.ids_of::<CombineMeshComponent>().collect();
            let known: HashSet<_> = self
                .outputs
                .keys()
                .chain(self.settled.keys())
                .chain(&self.unpacked)
                .chain(&self.cut_batches)
                .copied()
                .collect();
            for &root in known.difference(&live) {
                self.forget(world, visuals, assets, uploader, mesh_bounds, root);
            }
            for &root in &live {
                self.unsettle(world, root);
                if self.outputs.contains_key(&root) {
                    self.watch_above(world, root);
                    moved.insert(root);
                }
            }
            self.dirty = live.difference(&self.unpacked).copied().collect();
        }
        let mut climbed = HashSet::new();
        while let Some(node) = touched.pop() {
            if climbed.insert(node) {
                self.disturb(world, node);
                touched.extend(world.parents_of(node));
            }
        }

        for frame in noted.moved {
            moved.extend(self.below.get(&frame).into_iter().flatten().copied());
        }
        for root in moved {
            self.place(world, visuals, mesh_bounds, root);
        }

        let mut rebind: HashSet<_> = renderables.take_shaded_batches();
        // One registered again still isn't drawn beside the batch.
        let mut check: HashSet<_> = HashSet::new();
        let registered: Vec<_> = renderables
            .pending_ids()
            .chain(noted.edited)
            .filter(|id| self.part_of.contains_key(id))
            .collect();
        for part in registered {
            renderables.suppress_renderable(world, visuals, part);
            check.insert(self.part_of[&part]);
        }
        rebind.extend(&check);
        if std::mem::replace(&mut self.seen.imports, assets.imports_revision())
            != assets.imports_revision()
        {
            check.extend(
                self.settled.iter().filter(|(_, batch)| batch.imported).map(|(&root, _)| root),
            );
        }
        for root in check {
            if self.settled.get(&root).is_some_and(|batch| !batch.unchanged(world, assets)) {
                self.disturb(world, root);
            }
        }
        let materials = visuals.materials.bindings_revision();
        if std::mem::replace(&mut self.seen.materials, materials) != materials {
            rebind = self.settled.keys().copied().collect();
        }
        for root in rebind {
            if self.settled.contains_key(&root) && !self.rebind(world, visuals, root) {
                self.disturb(world, root);
            }
        }
    }
}
