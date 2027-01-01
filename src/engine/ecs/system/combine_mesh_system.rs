use std::collections::{BTreeSet, HashMap, HashSet};
use std::hash::{Hash, Hasher};

use crate::engine::ecs::ComponentId;
use crate::engine::ecs::World;
use crate::engine::ecs::component::destroyable::DestroyedSourceComponent;
use crate::engine::ecs::component::{
    ColorComponent, CombineMeshComponent, EmissiveComponent, MeshComponent, RenderableComponent,
    TransformComponent, TransformGizmoComponent, UVComponent,
};
use crate::engine::ecs::system::{
    MeshBoundsSystem, MeshOutputKind, RenderableSystem, TransformSystem,
};
use crate::engine::graphics::bounds::Aabb;
use crate::engine::graphics::composed_mesh::ComposedMesh;
use crate::engine::graphics::mesh::{CpuMesh, CpuVertex};
use crate::engine::graphics::part_table::PartTable;
use crate::engine::graphics::primitives::{
    CpuMeshHandle, GpuRenderable, InstanceHandle, MaterialHandle, Transform,
};
use crate::engine::graphics::{MeshUploader, RenderAssets, VisualWorld};
use crate::utils::math::{mat4_identity, mat4_inverse, mat4_mul};

#[path = "combine_mesh_occlusion.rs"]
mod occlusion;
use occlusion::{CombinedOcclusion, Occlusion};
#[path = "combine_mesh_tracking.rs"]
mod tracking;
use tracking::{Seen, SettledBatch};

#[derive(Debug, Default)]
pub struct CombineMeshSystem {
    outputs: HashMap<ComponentId, CombinedOutput>,
    /// Batches with a cut source: their meshes are their own, freed when
    /// replaced.
    cut_batches: HashSet<ComponentId>,
    occlusion: CombinedOcclusion,
    /// Batches whose output is current, with what it was baked from.
    settled: HashMap<ComponentId, SettledBatch>,
    /// Batches to look at once they draw: new, changed, or of a kind that
    /// can't settle.
    dirty: BTreeSet<ComponentId>,
    /// The settled batch each source and inner transform is baked into.
    part_of: HashMap<ComponentId, ComponentId>,
    /// What each drawn batch hangs from, up to its nearest transform, and
    /// the other way round.
    above: HashMap<ComponentId, Vec<ComponentId>>,
    below: HashMap<ComponentId, Vec<ComponentId>>,
    seen: Seen,
}

#[derive(Debug)]
struct CombinedOutput {
    handle: InstanceHandle,
    mesh: CpuMeshHandle,
    /// `mesh` is this batch's own, not shared with identical ones.
    transient: bool,
    parts: PartTable,
    fingerprint: u64,
    root_model: [[f32; 4]; 4],
    collapsed: bool,
    fallback_material: MaterialHandle,
    occlusion: Option<u64>,
    /// Its AO bake, while it runs on a worker (drawn without AO meanwhile).
    baking: Option<u64>,
}

impl CombinedOutput {
    fn retire(
        self,
        visuals: &mut VisualWorld,
        assets: &mut RenderAssets,
        uploader: &mut dyn MeshUploader,
    ) {
        visuals.remove(self.handle);
        if self.transient {
            assets.release_transient_mesh(uploader, self.mesh);
        }
    }

    /// Draw `mesh` from now on, in the same instance.
    fn swap_mesh(
        &mut self,
        visuals: &mut VisualWorld,
        assets: &mut RenderAssets,
        uploader: &mut dyn MeshUploader,
        mesh: CpuMesh,
    ) -> bool {
        let cpu_mesh = if self.transient {
            assets.register_transient_mesh(mesh)
        } else {
            assets.register_combined_mesh(mesh)
        };
        let instance = visuals.instance(self.handle).copied();
        let (Some(instance), Ok(gpu_mesh)) =
            (instance, assets.gpu_mesh_handle(uploader, cpu_mesh))
        else {
            if self.transient {
                assets.release_transient_mesh(uploader, cpu_mesh);
            }
            return false;
        };
        let mut renderable = instance.renderable;
        renderable.mesh = gpu_mesh;
        visuals.update(self.handle, renderable, instance.transform);
        if self.transient {
            assets.release_transient_mesh(uploader, self.mesh);
        }
        self.mesh = cpu_mesh;
        true
    }

    /// Collapse the triangles of `indices` to a point: a write to this batch's
    /// own mesh, which it gets here if it was drawing a shared one.
    fn collapse(
        &mut self,
        visuals: &mut VisualWorld,
        assets: &mut RenderAssets,
        uploader: &mut dyn MeshUploader,
        indices: std::ops::Range<usize>,
    ) -> bool {
        if indices.is_empty() {
            return true;
        }
        let Some(instance) = visuals.instance(self.handle).copied() else {
            return false;
        };
        let Some(mesh) = assets.cpu_mesh(self.mesh) else {
            return false;
        };
        let Some(&point) = mesh.indices_u32.get(indices.start) else {
            return false;
        };
        let result = if self.transient {
            let points = vec![point; indices.len()];
            assets
                .write_mesh_indices(uploader, self.mesh, indices.start, &points)
                .map(|gpu| (self.mesh, gpu))
        } else {
            let mut all = mesh.indices_u32.clone();
            all[indices].fill(point);
            assets.copy_mesh_with_indices(uploader, self.mesh, all)
        };
        let Ok((mesh, gpu_mesh)) = result else {
            return false;
        };
        self.mesh = mesh;
        self.transient = true;
        if instance.renderable.mesh != gpu_mesh {
            let mut renderable = instance.renderable;
            renderable.mesh = gpu_mesh;
            visuals.update(self.handle, renderable, instance.transform);
        }
        true
    }
}

impl CombineMeshSystem {
    /// Returns the nearest owning CombineMesh ancestor, if any.
    pub fn owner_of(&self, world: &World, component: ComponentId) -> Option<ComponentId> {
        let mut current = world.parent_of(component);
        while let Some(node) = current {
            // Editor gizmos are dynamically attached below their selected
            // transform. They are not authored truss geometry and must retain
            // their individual material/color renderables.
            if world
                .get_component_by_id_as::<TransformGizmoComponent>(node)
                .is_some()
            {
                return None;
            }
            if world
                .get_component_by_id_as::<CombineMeshComponent>(node)
                .is_some()
            {
                return Some(node);
            }
            current = world.parent_of(node);
        }
        None
    }

    pub fn reconcile_and_build(
        &mut self,
        world: &mut World,
        visuals: &mut VisualWorld,
        assets: &mut RenderAssets,
        uploader: &mut dyn MeshUploader,
        renderables: &mut RenderableSystem,
        mesh_bounds: &mut MeshBoundsSystem,
    ) -> Vec<ComponentId> {
        self.swap_in_finished_occlusion(visuals, assets, uploader);
        self.note_changes(world, visuals, assets, uploader, renderables, mesh_bounds);
        let mut collapse_roots = Vec::new();
        for root in std::mem::take(&mut self.dirty) {
            // In a room that isn't loaded (or anything else switched off):
            // leave it until it is drawn again, which this pass sees before
            // that frame is recorded.
            let waits = visuals.is_component_hidden(root) && self.outputs.contains_key(&root);
            if waits
                || !self.build(
                    world,
                    visuals,
                    assets,
                    uploader,
                    renderables,
                    mesh_bounds,
                    root,
                    &mut collapse_roots,
                )
            {
                self.dirty.insert(root);
            }
        }
        collapse_roots
    }

    /// Bring one batch's output up to date with its sources. True once it is
    /// settled: nothing to do until something it depends on changes.
    #[allow(clippy::too_many_arguments)]
    fn build(
        &mut self,
        world: &mut World,
        visuals: &mut VisualWorld,
        assets: &mut RenderAssets,
        uploader: &mut dyn MeshUploader,
        renderables: &mut RenderableSystem,
        mesh_bounds: &mut MeshBoundsSystem,
        root: ComponentId,
        collapse_roots: &mut Vec<ComponentId>,
    ) -> bool {
        let sources = self.sources_for_root(world, root);
        let keep_transforms = world
            .get_component_by_id_as::<CombineMeshComponent>(root)
            .is_some_and(|component| component.keep_transforms);
        let material_source = super::material_system::MaterialSystem::resolve_source(
            world,
            sources.first().copied().unwrap_or(root),
        );
        if let Some(source) = material_source {
            if visuals.materials.source_instance(source).is_none() {
                if let Err(error) = super::material_system::MaterialSystem::ensure_source(
                    world, visuals, source,
                ) {
                    eprintln!("[CombineMesh] cannot resolve material: {error}");
                }
            }
        }
        if !keep_transforms {
            if let Some(source) = material_source {
                // Preserve the first source's shared material when the source
                // geometry is discarded. Its retained values keep updating.
                let mut ancestor = world.parent_of(source);
                let mut source_inside_batch = false;
                while let Some(parent) = ancestor {
                    if parent == root {
                        source_inside_batch = true;
                        break;
                    }
                    ancestor = world.parent_of(parent);
                }
                if source_inside_batch && !world.children_of(root).contains(&source) {
                    if let Err(error) = world.add_child(root, source) {
                        eprintln!("[CombineMesh] cannot retain material: {error}");
                        return false;
                    }
                }
            }
        }
        if let Some(output) = self.outputs.get(&root) {
            Self::bind_material(visuals, output, material_source);
        }
        for &source in &sources {
            renderables.suppress_renderable(world, visuals, source);
        }
        let material_ready =
            material_source.is_none_or(|source| visuals.materials.source_instance(source).is_some());
        if sources.is_empty() {
            if !self.outputs.get(&root).is_some_and(|output| output.collapsed) {
                if let Some(old) = self.outputs.remove(&root) {
                    old.retire(visuals, assets, uploader);
                }
                self.unwatch_above(world, root);
                mesh_bounds.remove(root);
            }
            if material_ready {
                self.settle(world, root, SettledBatch::default());
            }
            return material_ready;
        }
        let Some(root_model) = TransformSystem::world_model(world, root) else {
            return false;
        };
        let Some(root_inverse) = mat4_inverse(root_model) else {
            return false;
        };
        let fingerprint = CombinedOcclusion::fingerprint(
            world,
            root,
            fingerprint(world, assets, root, &sources, keep_transforms),
        );
        if self.outputs.get(&root).is_some_and(|old| old.fingerprint == fingerprint) {
            if keep_transforms
                && material_ready
                && let Some(batch) = SettledBatch::of(world, assets, root, &sources)
            {
                self.settle(world, root, batch);
                return true;
            }
            return false;
        }

        let Some((composed, material, composed_of)) =
            bake(world, assets, root, root_inverse, &sources)
        else {
            return false;
        };
        let (composed, ao) = self.occlusion.apply(world, root, composed);
        let parts = PartTable::new(&composed, &composed_of);
        let mesh = composed.into_mesh();
        let (occlusion, baking) = match ao {
            Occlusion::None => (None, None),
            Occlusion::Ready(key) => (Some(key), None),
            Occlusion::Baking(key) => (None, Some(key)),
        };
        let Some(local_bounds) = local_bounds(&mesh) else {
            return false;
        };
        let transient = self.cut_batches.contains(&root);
        let cpu_mesh = if transient {
            assets.register_transient_mesh(mesh)
        } else {
            assets.register_combined_mesh(mesh)
        };
        let Ok(gpu_mesh) = assets.gpu_mesh_handle(uploader, cpu_mesh) else {
            if transient {
                assets.release_transient_mesh(uploader, cpu_mesh);
            }
            return false;
        };
        if let Some(old) = self.outputs.remove(&root) {
            old.retire(visuals, assets, uploader);
        }
        mesh_bounds.register_or_update(
            root,
            local_bounds,
            root_model,
            MeshOutputKind::CombineMesh,
        );
        let (color, emissive) = first_source_appearance(world, sources[0]);
        let material = match (material, emissive > 0.0) {
            (MaterialHandle::TOON_MESH, true) => MaterialHandle::EMISSIVE_TOON_MESH,
            (MaterialHandle::EMISSIVE_TOON_MESH, false) => MaterialHandle::TOON_MESH,
            _ => material,
        };
        let handle = visuals.register(
            root,
            GpuRenderable::new(gpu_mesh, material),
            Transform::from_model(root_model),
            color,
            1.0,
            false,
            world.children_of(root).iter().any(|&id| world.get_component_by_id_as::<crate::engine::ecs::component::TransparentCutoutComponent>(id).is_some_and(|c| c.enabled)),
            false,
            false,
            false,
            emissive,
            None,
            3.0,
        );
        let output = CombinedOutput {
            handle,
            mesh: cpu_mesh,
            transient,
            parts,
            fingerprint,
            root_model,
            collapsed: !keep_transforms,
            fallback_material: material,
            occlusion,
            baking,
        };
        Self::bind_material(visuals, &output, material_source);
        if let Some(key) = occlusion {
            self.occlusion.bind_when_uploaded(handle, key);
        }
        self.outputs.insert(root, output);
        self.watch_above(world, root);
        if !keep_transforms {
            collapse_roots.extend(
                world
                    .children_of(root)
                    .iter()
                    .copied()
                    .filter(|child| Some(*child) != material_source
                        && world.get_component_by_id_as::<crate::engine::ecs::component::TextureComponent>(*child).is_none()
                        && world.get_component_by_id_as::<crate::engine::ecs::component::TextureFilteringComponent>(*child).is_none()
                        && world.get_component_by_id_as::<crate::engine::ecs::component::TransparentCutoutComponent>(*child).is_none()
                        && !CombinedOcclusion::is_occlusion_component(world, *child)),
            );
        }
        // Settles next time, once the source changes this made are in.
        false
    }

    /// Batches whose AO bake finished on its worker: publish the baked
    /// mesh in place of the plain one and bind its texture, if it has one, once
    /// uploaded (`flush_occlusion_textures`).
    fn swap_in_finished_occlusion(
        &mut self,
        visuals: &mut VisualWorld,
        assets: &mut RenderAssets,
        uploader: &mut dyn MeshUploader,
    ) {
        let finished = self.occlusion.take_finished();
        if finished.is_empty() {
            return;
        }
        let Self { outputs, occlusion, .. } = self;
        for output in outputs.values_mut() {
            let Some(key) = output.baking.filter(|key| finished.contains(key)) else {
                continue;
            };
            output.baking = None;
            let Some(mesh) = occlusion.baked_mesh(key) else {
                continue;
            };
            let mut parts = output.parts.clone();
            parts.move_to(mesh);
            let mut mesh = mesh.clone().into_mesh();
            parts.blank_hidden(&mut mesh);
            if !output.swap_mesh(visuals, assets, uploader, mesh) {
                continue;
            }
            output.parts = parts;
            output.occlusion = Some(key);
            occlusion.bind_when_uploaded(output.handle, key);
        }
    }

    /// Uploads finished AO bakes and binds them to their combined instances.
    /// Runs after `reconcile_and_build`, which publishes those instances.
    pub fn flush_occlusion_textures(
        &mut self,
        visuals: &mut VisualWorld,
        uploader: &mut dyn crate::engine::graphics::TextureUploader,
    ) {
        self.occlusion.flush_textures(visuals, uploader);
    }

    /// Stop drawing `source` as part of its batch, now that something else
    /// draws what a cut left of it. The rest of the batch stays as it is, its
    /// texture and AO included. False if the batch still draws it.
    pub(crate) fn hide_part(
        &mut self,
        world: &World,
        visuals: &mut VisualWorld,
        assets: &mut RenderAssets,
        uploader: &mut dyn MeshUploader,
        source: ComponentId,
    ) -> bool {
        let Some(root) = self.owner_of(world, source) else {
            return true;
        };
        let Some(mut parts) = self.outputs.get(&root).map(|output| output.parts.clone()) else {
            return true;
        };
        let Some(indices) = parts.hide(source) else {
            return true;
        };
        let keep = world
            .get_component_by_id_as::<CombineMeshComponent>(root)
            .is_some_and(|component| component.keep_transforms);
        let mut sources = self.sources_for_root(world, root);
        let print = |assets: &RenderAssets, sources: &[ComponentId]| {
            let sources = fingerprint(world, assets, root, sources, keep);
            CombinedOcclusion::fingerprint(world, root, sources)
        };
        let Some(output) = self.outputs.get_mut(&root) else {
            return true;
        };
        // Otherwise an edit is waiting to be baked: leave it to that.
        let current = print(assets, &sources) == output.fingerprint;
        if !output.collapse(visuals, assets, uploader, indices) {
            return false;
        }
        output.parts = parts;
        if current {
            sources.retain(|&id| id != source);
            output.fingerprint = print(assets, &sources);
        }
        true
    }

    pub(crate) fn note_committed_cut(&mut self, world: &World, source: ComponentId) {
        if let Some(root) = self.owner_of(world, source) {
            self.cut_batches.insert(root);
        }
    }

    /// How a part of this batch looks drawn on its own: the baked texture
    /// only matches the combined mesh's atlas UVs, so without that.
    pub(crate) fn part_appearance(
        &self,
        root: ComponentId,
        visuals: &VisualWorld,
    ) -> Option<crate::engine::graphics::visual_world::VisualInstance> {
        let output = self.outputs.get(&root)?;
        let mut style = *visuals.instance(output.handle)?;
        if let Some(texture) = output.occlusion.and_then(|key| self.occlusion.texture(key))
            && style.texture == Some(texture)
        {
            style.texture = None;
        }
        Some(style)
    }

    fn bind_material(
        visuals: &mut VisualWorld,
        output: &CombinedOutput,
        source: Option<ComponentId>,
    ) {
        let binding = source.and_then(|source| visuals.materials.source_instance(source));
        let program = binding
            .and_then(|id| visuals.materials.instance(id))
            .and_then(|instance| visuals.materials.definition(instance.definition));
        let emissive = visuals
            .instance(output.handle)
            .map_or(0.0, |instance| instance.emissive);
        let program = program.map_or_else(
            || {
                super::material_system::MaterialSystem::fallback_with_emissive(
                    output.fallback_material,
                    emissive,
                )
            },
            |definition| {
                super::material_system::MaterialSystem::with_emissive(
                    definition.static_program,
                    emissive,
                )
            },
        );
        visuals.update_material(output.handle, program);
        visuals.bind_material_instance(output.handle, binding);
    }

    pub(crate) fn sources_for_root(&self, world: &World, root: ComponentId) -> Vec<ComponentId> {
        let mut out = Vec::new();
        let mut stack: Vec<_> = world.children_of(root).iter().rev().copied().collect();
        while let Some(node) = stack.pop() {
            // Derived destruction cells must never be baked alongside their
            // intact authored source while the first boolean is still pending.
            if world.children_of(node).iter().any(|&id| {
                world.get_component_by_id_as::<crate::engine::ecs::component::destroyable::DestructionCellComponent>(id)
                    .is_some()
            }) {
                continue;
            }
            if world
                .get_component_by_id_as::<TransformGizmoComponent>(node)
                .is_some()
            {
                continue;
            }
            if world
                .get_component_by_id_as::<CombineMeshComponent>(node)
                .is_some()
            {
                continue;
            }
            if world
                .get_component_by_id_as::<RenderableComponent>(node)
                .is_some()
                && !world.children_of(node).iter().any(|&id| {
                    world.get_component_by_id_as::<DestroyedSourceComponent>(id)
                        .is_some_and(|source| source.cut_committed)
                })
            {
                out.push(node);
            }
            stack.extend(world.children_of(node).iter().rev().copied());
        }
        out
    }
}

// CombineMesh has one output instance, so its first source supplies the shared
// per-instance appearance as well as the material. The strip factory authors
// the same color and emissive strength on every light cube.
fn first_source_appearance(world: &World, source: ComponentId) -> ([f32; 4], f32) {
    let mut color = [1.0; 4];
    let mut emissive = 0.0;
    for &child in world.children_of(source) {
        if let Some(value) = world.get_component_by_id_as::<ColorComponent>(child) {
            color = value.rgba;
        }
        if let Some(value) = world.get_component_by_id_as::<EmissiveComponent>(child) {
            emissive = value.intensity.max(0.0);
        }
    }
    (color, emissive)
}

// Combined sources are suppressed before RenderableSystem flushes individual
// draws. Resolve their imported mesh overrides here instead of baking the
// placeholder, and defer the batch if any imported source is still pending.
pub(super) fn source_mesh(
    world: &World,
    assets: &RenderAssets,
    source: ComponentId,
) -> Option<crate::engine::graphics::primitives::CpuMeshHandle> {
    if let Some(mesh) = world
        .children_of(source)
        .iter()
        .find_map(|&child| world.get_component_by_id_as::<MeshComponent>(child))
    {
        return assets.imported_mesh(&mesh.key);
    }
    Some(
        world
            .get_component_by_id_as::<RenderableComponent>(source)?
            .renderable
            .mesh,
    )
}

/// Compose the sources' meshes in the root's frame. Also the material, and the
/// source of each part (skinned ones are left out).
fn bake(
    world: &World,
    assets: &RenderAssets,
    root: ComponentId,
    root_inverse: [[f32; 4]; 4],
    sources: &[ComponentId],
) -> Option<(ComposedMesh, MaterialHandle, Vec<ComponentId>)> {
    let first = world.get_component_by_id_as::<RenderableComponent>(*sources.first()?)?;
    let material = first.renderable.material;
    let mut composed = ComposedMesh::default();
    let mut composed_of = Vec::with_capacity(sources.len());
    for &source in sources {
        let mesh = assets.cpu_mesh(source_mesh(world, assets, source)?)?;
        if mesh.joints0.is_some() || mesh.weights0.is_some() {
            continue;
        }
        let model = match model_below(world, root, source) {
            Some(model) => model,
            None => mat4_mul(root_inverse, TransformSystem::world_model(world, source)?),
        };
        let uv = world
            .children_of(source)
            .iter()
            .find_map(|&child| world.get_component_by_id_as::<UVComponent>(child));
        let vertices = mesh.vertices.iter().enumerate().map(|(index, v)| CpuVertex {
            uv: uv.map_or(v.uv, |uv| uv.uvs.get(index).copied().unwrap_or([0.0, 0.0])),
            ..*v
        });
        composed.push(model, vertices, &mesh.indices_u32);
        composed_of.push(source);
    }
    (!composed.is_empty()).then_some((composed, material, composed_of))
}

fn local_bounds(mesh: &CpuMesh) -> Option<Aabb> {
    Aabb::from_points(
        &mesh
            .vertices
            .iter()
            .map(|vertex| vertex.pos)
            .collect::<Vec<_>>(),
    )
}

// A retained batch bakes sources into its own coordinate frame. Ordinary
// structural descendants therefore depend on local transforms below the batch,
// not on a shared vehicle/parent's changing world pose. World-managed transform
// boundaries keep the conservative world-matrix key.
fn ordinary_transform_node(world: &World, node: ComponentId) -> bool {
    use crate::engine::ecs::component::{
        InputXRComponent, LayoutBoundsComponent, LayoutVisualPlacementComponent,
        TransformOperatorComponent,
    };
    let overridden = |id| {
        world
            .get_component_by_id_as::<TransformOperatorComponent>(id)
            .is_some()
            || world
                .get_component_by_id_as::<LayoutVisualPlacementComponent>(id)
                .is_some()
            || world
                .get_component_by_id_as::<LayoutBoundsComponent>(id)
                .is_some()
            || world
                .get_component_by_id_as::<InputXRComponent>(id)
                .is_some()
    };
    !overridden(node)
        && !world
            .children_of(node)
            .iter()
            .any(|&child| overridden(child))
}
fn structural_source_path(world: &World, root: ComponentId, source: ComponentId) -> bool {
    use crate::engine::ecs::component::TransformComponent;
    let mut node = Some(root);
    while let Some(id) = node {
        if !ordinary_transform_node(world, id) {
            return false;
        }
        if world
            .get_component_by_id_as::<TransformComponent>(id)
            .is_some()
        {
            break;
        }
        node = world.parent_of(id);
    }
    let mut node = Some(source);
    while let Some(id) = node {
        if id == root {
            return true;
        }
        if !ordinary_transform_node(world, id) {
            return false;
        }
        node = world.parent_of(id);
    }
    false
}
/// `source`'s model in `root`'s frame, from the transforms between them alone.
/// Going through world matrices rounds differently at every position, and
/// identical batches placed apart then bake meshes a few bits apart, which
/// can't share one upload or draw as instances. None where something else
/// manages a transform on the way.
fn model_below(world: &World, root: ComponentId, source: ComponentId) -> Option<[[f32; 4]; 4]> {
    if !structural_source_path(world, root, source) {
        return None;
    }
    let mut model = mat4_identity();
    let mut node = source;
    while node != root {
        if let Some(transform) = world.get_component_by_id_as::<TransformComponent>(node) {
            model = mat4_mul(transform.transform.model, model);
        }
        node = world.parent_of(node)?;
    }
    Some(model)
}
fn hash_source_transform(
    world: &World,
    root: ComponentId,
    source: ComponentId,
    hasher: &mut impl Hasher,
) {
    use crate::engine::ecs::component::TransformComponent;
    let structural = structural_source_path(world, root, source);
    structural.hash(hasher);
    if structural {
        let mut node = Some(source);
        while let Some(id) = node {
            if id == root {
                break;
            }
            id.hash(hasher);
            if let Some(transform) = world.get_component_by_id_as::<TransformComponent>(id) {
                for column in transform.transform.model {
                    for value in column {
                        value.to_bits().hash(hasher);
                    }
                }
            }
            node = world.parent_of(id);
        }
    } else if let Some(matrix) = TransformSystem::world_model(world, source) {
        for column in matrix {
            for value in column {
                value.to_bits().hash(hasher);
            }
        }
    }
}

fn fingerprint(
    world: &World,
    assets: &RenderAssets,
    root: ComponentId,
    sources: &[ComponentId],
    include_source_transforms: bool,
) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    root.hash(&mut hasher);
    for &id in sources {
        id.hash(&mut hasher);
        if let Some(r) = world.get_component_by_id_as::<RenderableComponent>(id) {
            source_mesh(world, assets, id).hash(&mut hasher);
            r.renderable.material.hash(&mut hasher);
        }
        for &child in world.children_of(id) {
            if let Some(uv) = world.get_component_by_id_as::<UVComponent>(child) {
                for coordinate in &uv.uvs {
                    coordinate[0].to_bits().hash(&mut hasher);
                    coordinate[1].to_bits().hash(&mut hasher);
                }
            }
        }
        if include_source_transforms {
            hash_source_transform(world, root, id, &mut hasher);
        }
    }
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ecs::component::{ColorComponent, EmissiveComponent, TransformComponent};
    use crate::engine::graphics::primitives::{CpuMeshHandle, MeshHandle};

    #[derive(Default)]
    struct TestUploader(u32);

    impl MeshUploader for TestUploader {
        fn upload_mesh(
            &mut self,
            _mesh: &CpuMesh,
        ) -> Result<MeshHandle, Box<dyn std::error::Error>> {
            let handle = MeshHandle(self.0);
            self.0 += 1;
            Ok(handle)
        }
    }

    #[test]
    fn retained_batch_moves_with_parent_without_reuploading_but_internal_edits_rebuild() {
        let mut world = World::default();
        let parent = world.add_component(TransformComponent::new());
        let root = world.add_component(CombineMeshComponent::keep_transforms());
        let local = world.add_component(TransformComponent::new().with_position(1., 2., 3.));
        let source = world.add_component(RenderableComponent::cube());
        for (a, b) in [(parent, root), (root, local), (local, source)] {
            world.add_child(a, b).unwrap();
        }
        let mut visuals = VisualWorld::default();
        let mut assets = RenderAssets::new();
        let mut uploader = TestUploader::default();
        let mut renderables = RenderableSystem::default();
        let mut bounds = MeshBoundsSystem::default();
        let mut combine = CombineMeshSystem::default();
        let mut systems = crate::engine::ecs::SystemWorld::default();
        systems.transform_changed(&mut world, &mut visuals, parent);
        combine.reconcile_and_build(
            &mut world,
            &mut visuals,
            &mut assets,
            &mut uploader,
            &mut renderables,
            &mut bounds,
        );
        let handle = combine.outputs[&root].handle;
        for step in 1..5 {
            let transform = world
                .get_component_by_id_as_mut::<TransformComponent>(parent)
                .unwrap();
            *transform = TransformComponent::new()
                .with_position(40. * step as f32, 0.1 * step as f32, -50.)
                .with_scale(2., 3., 4.)
                .with_rotation_euler(0.1, 0.2 * step as f32, 0.3);
            systems.transform_changed(&mut world, &mut visuals, parent);
            combine.reconcile_and_build(
                &mut world,
                &mut visuals,
                &mut assets,
                &mut uploader,
                &mut renderables,
                &mut bounds,
            );
            assert_eq!(
                uploader.0, 1,
                "shared parent motion must update the instance, not bake geometry"
            );
            assert_eq!(combine.outputs[&root].handle, handle);
            assert_eq!(
                visuals.instance(handle).unwrap().transform.matrix_world(),
                TransformSystem::world_model(&world, root).unwrap()
            );
        }
        *world
            .get_component_by_id_as_mut::<TransformComponent>(local)
            .unwrap() = TransformComponent::new().with_position(4., 2., 3.);
        systems.transform_changed(&mut world, &mut visuals, local);
        combine.reconcile_and_build(
            &mut world,
            &mut visuals,
            &mut assets,
            &mut uploader,
            &mut renderables,
            &mut bounds,
        );
        assert_eq!(
            uploader.0, 2,
            "internal geometry motion still rebuilds the retained batch"
        );
    }

    #[test]
    fn identical_batches_share_one_mesh_wherever_they_stand() {
        let mut world = World::default();
        let scene = world.add_component(TransformComponent::new());
        for (x, yaw) in [(0.0, 0.0), (7.3, 1.1), (-41.7, -2.6)] {
            let place = world.add_component(
                TransformComponent::new().with_position(x, 0.3, -x).with_rotation_euler(0.0, yaw, 0.0),
            );
            let root = world.add_component(CombineMeshComponent::keep_transforms());
            let local = world.add_component(
                TransformComponent::new()
                    .with_position(0.37, 1.1, 0.004)
                    .with_rotation_euler(0.0, 0.0, 0.7)
                    .with_scale(1.3, 0.007, 0.007),
            );
            let source = world.add_component(RenderableComponent::cube());
            for (a, b) in [(scene, place), (place, root), (root, local), (local, source)] {
                world.add_child(a, b).unwrap();
            }
        }
        let mut visuals = VisualWorld::default();
        let mut uploader = TestUploader::default();
        let mut combine = CombineMeshSystem::default();
        let mut systems = crate::engine::ecs::SystemWorld::default();
        systems.transform_changed(&mut world, &mut visuals, scene);
        combine.reconcile_and_build(
            &mut world,
            &mut visuals,
            &mut RenderAssets::new(),
            &mut uploader,
            &mut RenderableSystem::default(),
            &mut MeshBoundsSystem::default(),
        );
        assert_eq!(combine.outputs.len(), 3);
        assert_eq!(uploader.0, 1);
    }

    #[test]
    fn a_settled_batch_is_skipped_until_something_in_it_changes() {
        let mut world = World::default();
        let parent = world.add_component(TransformComponent::new());
        let root = world.add_component(CombineMeshComponent::keep_transforms());
        let local = world.add_component(TransformComponent::new().with_position(1., 2., 3.));
        let source = world.add_component(RenderableComponent::cube());
        for (a, b) in [(parent, root), (root, local), (local, source)] {
            world.add_child(a, b).unwrap();
        }
        let mut visuals = VisualWorld::default();
        let mut assets = RenderAssets::new();
        let mut uploader = TestUploader::default();
        let mut renderables = RenderableSystem::default();
        let mut bounds = MeshBoundsSystem::default();
        let mut combine = CombineMeshSystem::default();
        let mut systems = crate::engine::ecs::SystemWorld::default();
        systems.transform_changed(&mut world, &mut visuals, parent);
        // Whether the batch is settled after a pass, and its fingerprint.
        let mut pass = |world: &mut World, visuals: &mut VisualWorld| {
            combine.reconcile_and_build(
                world,
                visuals,
                &mut assets,
                &mut uploader,
                &mut renderables,
                &mut bounds,
            );
            let output = &combine.outputs[&root];
            (
                combine.settled.contains_key(&root),
                output.fingerprint,
                output.root_model[3][0],
            )
        };
        let (_, built, _) = pass(&mut world, &mut visuals);
        assert_eq!(pass(&mut world, &mut visuals), (true, built, 0.0));
        let mut move_to = |world: &mut World, visuals: &mut VisualWorld, id, x| {
            let transform = world
                .get_component_by_id_as_mut::<TransformComponent>(id)
                .unwrap();
            transform.transform.translation[0] = x;
            transform.transform.recompute_model();
            systems.transform_changed(world, visuals, id);
        };
        // Carried along (a train car): settled, and it follows.
        move_to(&mut world, &mut visuals, parent, 7.0);
        assert_eq!(pass(&mut world, &mut visuals), (true, built, 7.0));
        // Something elsewhere came: still settled.
        world.add_component(TransformComponent::new());
        assert_eq!(pass(&mut world, &mut visuals), (true, built, 7.0));
        // A part moved inside it.
        move_to(&mut world, &mut visuals, local, 5.0);
        let moved = pass(&mut world, &mut visuals).1;
        assert_ne!(moved, built);
        assert!(pass(&mut world, &mut visuals).0);
        // A part added to it.
        let extra = world.add_component(RenderableComponent::cube());
        world.add_child(local, extra).unwrap();
        let grown = pass(&mut world, &mut visuals).1;
        assert_ne!(grown, moved);
        assert!(pass(&mut world, &mut visuals).0);
        // And taken away again.
        world.remove_component_leaf(extra).unwrap();
        assert_eq!(pass(&mut world, &mut visuals).1, moved);
    }

    /// Changes that reach a settled batch from outside its transforms.
    #[test]
    fn settled_batches_hear_of_imports_materials_and_registrations() {
        use crate::engine::ecs::component::{ShadingModel, material::MaterialComponent};
        let mut world = World::default();
        let scene = world.add_component(TransformComponent::new());
        let room = world.add_component(TransformComponent::new());
        let kept = world.add_component(CombineMeshComponent::keep_transforms());
        let source = world.add_component(RenderableComponent::cube());
        let key = world.add_component(MeshComponent::new("body"));
        let baked_away = world.add_component(CombineMeshComponent::default());
        let gone = world.add_component(RenderableComponent::cube());
        for (a, b) in [
            (scene, room),
            (room, kept),
            (kept, source),
            (source, key),
            (room, baked_away),
            (baked_away, gone),
        ] {
            world.add_child(a, b).unwrap();
        }
        let mut visuals = VisualWorld::default();
        let mut assets = RenderAssets::new();
        assets.register_imported_mesh("body", crate::engine::graphics::mesh::MeshFactory::cube());
        let mut uploader = TestUploader::default();
        let mut renderables = RenderableSystem::default();
        let mut bounds = MeshBoundsSystem::default();
        let mut combine = CombineMeshSystem::default();
        let mut systems = crate::engine::ecs::SystemWorld::default();
        systems.transform_changed(&mut world, &mut visuals, scene);
        macro_rules! pass {
            () => {{
                renderables.refresh_material_topology(&mut world, &mut visuals);
                let collapsed = combine.reconcile_and_build(
                    &mut world,
                    &mut visuals,
                    &mut assets,
                    &mut uploader,
                    &mut renderables,
                    &mut bounds,
                );
                for root in collapsed {
                    world.remove_component_subtree(root).unwrap();
                }
            }};
        }
        for _ in 0..3 {
            pass!();
        }
        assert!(combine.dirty.is_empty(), "both kinds settle");
        assert_eq!(combine.settled.len(), 2);

        // The mesh under its key is replaced.
        let built = combine.outputs[&kept].fingerprint;
        assets.register_imported_mesh("body", crate::engine::graphics::mesh::MeshFactory::sphere());
        pass!();
        assert_ne!(combine.outputs[&kept].fingerprint, built);
        pass!();
        assert!(combine.dirty.is_empty());

        // A material arrives well above them: bound, nothing rebuilt.
        let uploads = uploader.0;
        let material = MaterialComponent::spawn_builtin(&mut world, ShadingModel::Anime);
        world.add_child(scene, material).unwrap();
        for _ in 0..3 {
            pass!();
        }
        let binding = visuals.materials.source_instance(material);
        assert!(binding.is_some());
        for root in [kept, baked_away] {
            let instance = visuals.instance(combine.outputs[&root].handle).unwrap();
            assert_eq!(instance.material_instance, binding);
        }
        assert_eq!(uploader.0, uploads);

        // A source registered on its own doesn't draw beside the batch.
        renderables.register_renderable(&mut world, &mut visuals, source);
        pass!();
        assert_eq!(renderables.pending_ids().count(), 0);

        // The room moves away, and then the batch is taken out of it.
        let mut move_to = |world: &mut World, visuals: &mut VisualWorld, id, x| {
            let transform = world.get_component_by_id_as_mut::<TransformComponent>(id).unwrap();
            transform.transform.translation[0] = x;
            transform.transform.recompute_model();
            systems.transform_changed(world, visuals, id);
        };
        move_to(&mut world, &mut visuals, room, 4.0);
        pass!();
        assert_eq!(combine.outputs[&baked_away].root_model[3][0], 4.0);
        assert!(combine.dirty.is_empty(), "moving isn't work");
        world.set_parent(baked_away, Some(scene)).unwrap();
        pass!();
        assert_eq!(combine.outputs[&baked_away].root_model[3][0], 0.0);

        world.remove_component_subtree(kept).unwrap();
        pass!();
        assert!(!combine.outputs.contains_key(&kept));
        assert!(combine.part_of.is_empty());
    }

    #[test]
    fn a_hidden_part_leaves_the_batch_without_a_rebake() {
        let mut world = World::default();
        let parent = world.add_component(TransformComponent::new());
        let root = world.add_component(CombineMeshComponent::keep_transforms());
        let [left, right] = [(); 2].map(|()| world.add_component(RenderableComponent::cube()));
        for (a, b) in [(parent, root), (root, left), (root, right)] {
            world.add_child(a, b).unwrap();
        }
        let mut visuals = VisualWorld::default();
        let mut assets = RenderAssets::new();
        let mut uploader = TestUploader::default();
        let mut renderables = RenderableSystem::default();
        let mut bounds = MeshBoundsSystem::default();
        let mut combine = CombineMeshSystem::default();
        macro_rules! pass {
            () => {
                combine.reconcile_and_build(
                    &mut world,
                    &mut visuals,
                    &mut assets,
                    &mut uploader,
                    &mut renderables,
                    &mut bounds,
                )
            };
        }
        pass!();
        pass!();
        let handle = combine.outputs[&root].handle;
        let whole = assets.cpu_mesh(combine.outputs[&root].mesh).unwrap().clone();
        assert!(combine.hide_part(&world, &mut visuals, &mut assets, &mut uploader, left));
        let marker = world.add_component(DestroyedSourceComponent {
            cut_committed: true,
        });
        world.add_child(left, marker).unwrap();
        combine.note_committed_cut(&world, left);
        let uploads = uploader.0;
        assert!(combine.hide_part(&world, &mut visuals, &mut assets, &mut uploader, left));
        pass!();
        assert_eq!(uploader.0, uploads, "neither a second hit nor the pass uploads");
        assert!(combine.settled.contains_key(&root));
        assert_eq!(combine.outputs[&root].handle, handle);
        let count = whole.indices_u32.len() / 2;
        let cut = assets.cpu_mesh(combine.outputs[&root].mesh).unwrap();
        assert!(cut.indices_u32[..count].iter().all(|&i| i == whole.indices_u32[0]));
        assert_eq!(cut.indices_u32[count..], whole.indices_u32[count..]);

        // Whole again: baked with it.
        world.remove_component_subtree(marker).unwrap();
        pass!();
        let healed = assets.cpu_mesh(combine.outputs[&root].mesh).unwrap();
        assert_eq!(healed.indices_u32, whole.indices_u32);
    }

    /// One that can share vertices and overwrite indices, noting each call.
    #[derive(Default)]
    struct WritingUploader(Vec<(&'static str, usize)>);

    impl MeshUploader for WritingUploader {
        fn upload_mesh(
            &mut self,
            mesh: &CpuMesh,
        ) -> Result<MeshHandle, Box<dyn std::error::Error>> {
            self.0.push(("mesh", mesh.indices_u32.len()));
            Ok(MeshHandle(self.0.len() as u32))
        }
        fn upload_mesh_indices(
            &mut self,
            _base: MeshHandle,
            indices: &[u32],
        ) -> Result<MeshHandle, Box<dyn std::error::Error>> {
            self.0.push(("indices", indices.len()));
            Ok(MeshHandle(self.0.len() as u32))
        }
        fn write_mesh_indices(
            &mut self,
            _mesh: MeshHandle,
            _first: usize,
            indices: &[u32],
        ) -> Result<(), Box<dyn std::error::Error>> {
            self.0.push(("write", indices.len()));
            Ok(())
        }
    }

    #[test]
    fn a_batch_takes_its_own_indices_once_then_only_the_cut_parts_are_sent() {
        let mut world = World::default();
        let parent = world.add_component(TransformComponent::new());
        let root = world.add_component(CombineMeshComponent::keep_transforms());
        let parts = [(); 3].map(|()| world.add_component(RenderableComponent::cube()));
        world.add_child(parent, root).unwrap();
        for part in parts {
            world.add_child(root, part).unwrap();
        }
        let mut visuals = VisualWorld::default();
        let mut assets = RenderAssets::new();
        let mut uploader = WritingUploader::default();
        let mut combine = CombineMeshSystem::default();
        combine.reconcile_and_build(
            &mut world,
            &mut visuals,
            &mut assets,
            &mut uploader,
            &mut RenderableSystem::default(),
            &mut MeshBoundsSystem::default(),
        );
        let shared = combine.outputs[&root].mesh;
        let all = assets.cpu_mesh(shared).unwrap().indices_u32.len();
        uploader.0.clear();
        for part in &parts[..2] {
            assert!(combine.hide_part(&world, &mut visuals, &mut assets, &mut uploader, *part));
        }
        assert_eq!(uploader.0, [("indices", all), ("write", all / 3)]);
        let output = &combine.outputs[&root];
        let own = assets.cpu_mesh(output.mesh).unwrap();
        let whole = assets.cpu_mesh(shared).unwrap();
        assert_ne!(own.indices_u32[..all / 3], whole.indices_u32[..all / 3]);
        assert_eq!(own.indices_u32[all / 3 * 2..], whole.indices_u32[all / 3 * 2..]);
        assert!(own.indices_u32[..all / 3].iter().all(|&index| index == own.indices_u32[0]));
    }

    #[test]
    fn a_hidden_batch_waits_with_its_rebuild_until_it_is_drawn_again() {
        let mut world = World::default();
        let parent = world.add_component(TransformComponent::new());
        let root = world.add_component(CombineMeshComponent::keep_transforms());
        let local = world.add_component(TransformComponent::new().with_position(1., 2., 3.));
        let source = world.add_component(RenderableComponent::cube());
        for (a, b) in [(parent, root), (root, local), (local, source)] {
            world.add_child(a, b).unwrap();
        }
        let mut visuals = VisualWorld::default();
        let mut assets = RenderAssets::new();
        let mut uploader = TestUploader::default();
        let mut renderables = RenderableSystem::default();
        let mut bounds = MeshBoundsSystem::default();
        let mut combine = CombineMeshSystem::default();
        let mut systems = crate::engine::ecs::SystemWorld::default();
        systems.transform_changed(&mut world, &mut visuals, parent);
        let mut run = |world: &mut World, visuals: &mut VisualWorld| {
            visuals.sync_hidden_components(world);
            combine.reconcile_and_build(
                world,
                visuals,
                &mut assets,
                &mut uploader,
                &mut renderables,
                &mut bounds,
            );
            let output = &combine.outputs[&root];
            (output.fingerprint, output.root_model[3][0])
        };
        let (built, _) = run(&mut world, &mut visuals);
        world.set_subtree_rendered(parent, false);
        for (id, x) in [(local, 5.0), (parent, 7.0)] {
            let transform = world
                .get_component_by_id_as_mut::<TransformComponent>(id)
                .unwrap();
            transform.transform.translation[0] = x;
            transform.transform.recompute_model();
            systems.transform_changed(&mut world, &mut visuals, id);
        }
        // Hidden: it follows its parent, but isn't rebuilt.
        assert_eq!(run(&mut world, &mut visuals), (built, 7.0));
        world.set_subtree_rendered(parent, true);
        assert_ne!(run(&mut world, &mut visuals).0, built);
    }

    #[test]
    fn world_managed_operator_boundaries_keep_world_transform_invalidation() {
        use crate::engine::ecs::component::TransformOperatorComponent;
        let mut world = World::default();
        let scene = world.add_component(TransformComponent::new());
        let operator = world.add_component(TransformOperatorComponent::fork_trs());
        let root = world.add_component(CombineMeshComponent::keep_transforms());
        let local = world.add_component(TransformComponent::new());
        let source = world.add_component(RenderableComponent::cube());
        for (a, b) in [
            (scene, operator),
            (operator, root),
            (root, local),
            (local, source),
        ] {
            world.add_child(a, b).unwrap();
        }
        let assets = RenderAssets::new();
        let before = fingerprint(&world, &assets, root, &[source], true);
        // Operator-driven world data can change independently of local TRS.
        world
            .get_component_by_id_as_mut::<TransformComponent>(local)
            .unwrap()
            .transform
            .matrix_world_mut()[3][0] = 3.;
        assert_ne!(before, fingerprint(&world, &assets, root, &[source], true));
        // Also cover an operator nested inside the retained batch.
        world.add_child(scene, root).unwrap();
        world.add_child(root, operator).unwrap();
        world.add_child(operator, local).unwrap();
        let before = fingerprint(&world, &assets, root, &[source], true);
        world
            .get_component_by_id_as_mut::<TransformComponent>(local)
            .unwrap()
            .transform
            .matrix_world_mut()[3][0] = 5.;
        assert_ne!(before, fingerprint(&world, &assets, root, &[source], true));
    }

    #[test]
    fn sibling_batches_keep_their_ancestor_material_in_place() {
        use crate::engine::ecs::component::{ShadingModel, material::MaterialComponent};
        let mut world = World::default();
        let scene = world.add_component(TransformComponent::new());
        let material = MaterialComponent::spawn_builtin(&mut world, ShadingModel::Anime);
        world.add_child(scene, material).unwrap();
        let mut batches = Vec::new();
        for _ in 0..3 {
            let batch = world.add_component(CombineMeshComponent::default());
            let cube = world.add_component(RenderableComponent::cube());
            world.add_child(scene, batch).unwrap();
            world.add_child(batch, cube).unwrap();
            batches.push(batch);
        }
        let mut visuals = VisualWorld::default();
        let mut assets = RenderAssets::new();
        let mut uploader = TestUploader::default();
        let mut renderables = RenderableSystem::default();
        let mut bounds = MeshBoundsSystem::default();
        let mut system = CombineMeshSystem::default();
        system.reconcile_and_build(
            &mut world,
            &mut visuals,
            &mut assets,
            &mut uploader,
            &mut renderables,
            &mut bounds,
        );
        assert_eq!(world.parent_of(material), Some(scene));
        let binding = visuals.materials.source_instance(material).unwrap();
        for batch in batches {
            let instance = visuals.instance(system.outputs[&batch].handle).unwrap();
            assert_eq!(instance.renderable.material, MaterialHandle::ANIME_MESH);
            assert_eq!(instance.material_instance, Some(binding));
        }
    }

    #[derive(Default)]
    struct RecordingMeshUploader(Vec<CpuMesh>);

    impl MeshUploader for RecordingMeshUploader {
        fn upload_mesh(
            &mut self,
            mesh: &CpuMesh,
        ) -> Result<MeshHandle, Box<dyn std::error::Error>> {
            self.0.push(mesh.clone());
            Ok(MeshHandle(self.0.len() as u32 - 1))
        }
    }

    #[derive(Default)]
    struct TestTextureUploader {
        uploads: Vec<(u32, u32)>,
    }

    impl crate::engine::graphics::TextureUploader for TestTextureUploader {
        fn upload_texture_rgba8(
            &mut self,
            rgba: &[u8],
            width: u32,
            height: u32,
        ) -> Result<crate::engine::graphics::TextureHandle, Box<dyn std::error::Error>> {
            assert_eq!(rgba.len(), (width * height * 4) as usize);
            self.uploads.push((width, height));
            Ok(crate::engine::graphics::TextureHandle(40 + self.uploads.len() as u32))
        }

        fn upload_texture_bc7(
            &mut self,
            _bc7_blocks: &[u8],
            _width: u32,
            _height: u32,
            _srgb: bool,
        ) -> Result<crate::engine::graphics::TextureHandle, Box<dyn std::error::Error>> {
            unreachable!("AO bakes upload RGBA8")
        }
    }

    #[test]
    fn occlusion_bakes_once_per_identical_batch_and_binds_its_texture() {
        use crate::engine::ecs::component::AmbientOcclusionComponent;
        let mut world = World::default();
        let scene = world.add_component(TransformComponent::new());
        let mut roots = Vec::new();
        for x in [0.0, 5.0] {
            let place = world.add_component(TransformComponent::new().with_position(x, 0., 0.));
            let root = world.add_component(CombineMeshComponent::keep_transforms());
            let ao = world.add_component(AmbientOcclusionComponent::texcoord0().with_resolution(64));
            let source = world.add_component(RenderableComponent::cube());
            for (a, b) in [(scene, place), (place, root), (root, ao), (root, source)] {
                world.add_child(a, b).unwrap();
            }
            roots.push(root);
        }
        let mut visuals = VisualWorld::default();
        let mut assets = RenderAssets::new();
        let mut uploader = RecordingMeshUploader::default();
        let mut textures = TestTextureUploader::default();
        let mut renderables = RenderableSystem::default();
        let mut bounds = MeshBoundsSystem::default();
        let mut combine = CombineMeshSystem::default();
        let mut systems = crate::engine::ecs::SystemWorld::default();
        systems.transform_changed(&mut world, &mut visuals, scene);
        let mut build = |combine: &mut CombineMeshSystem, visuals: &mut VisualWorld| {
            combine.reconcile_and_build(
                &mut world,
                visuals,
                &mut assets,
                &mut uploader,
                &mut renderables,
                &mut bounds,
            );
            combine.flush_occlusion_textures(visuals, &mut textures);
        };
        // The bake runs on a worker: drawn without AO until it finishes.
        build(&mut combine, &mut visuals);
        for &root in &roots {
            let output = &combine.outputs[&root];
            assert!(output.baking.is_some());
            assert_eq!(visuals.instance(output.handle).unwrap().texture, None);
        }
        let started = std::time::Instant::now();
        while combine.outputs.values().any(|output| output.baking.is_some()) {
            assert!(started.elapsed() < std::time::Duration::from_secs(30), "bake never finished");
            std::thread::sleep(std::time::Duration::from_millis(5));
            build(&mut combine, &mut visuals);
        }
        drop(build);

        assert_eq!(textures.uploads, vec![(64, 64)], "identical batches share one bake");
        // The plain mesh first, then the baked one, each shared by both.
        assert_eq!(uploader.0.len(), 2, "identical meshes share one upload");
        let cube_vertices = assets.cpu_mesh(CpuMeshHandle::CUBE).unwrap().vertices.len();
        for root in roots {
            let instance = visuals.instance(combine.outputs[&root].handle).unwrap();
            assert_eq!(instance.texture, Some(crate::engine::graphics::TextureHandle(41)));
            let baked = &uploader.0[instance.renderable.mesh.0 as usize];
            assert!(baked.vertices.len() >= cube_vertices);
            assert!(baked.vertices.iter().all(|v| v.uv.iter().all(|c| (0.0..=1.0).contains(c))));
        }
    }

    #[test]
    fn vertex_occlusion_needs_no_texture_and_its_parts_can_still_be_hidden() {
        use crate::engine::ecs::component::AmbientOcclusionComponent;
        let mut world = World::default();
        let scene = world.add_component(TransformComponent::new());
        let root = world.add_component(CombineMeshComponent::keep_transforms());
        let ao = world.add_component(AmbientOcclusionComponent::new().with_one_sided());
        let table = world.add_component(RenderableComponent::cube());
        // A small cube 8 cm above the table, over the middle of its top.
        let place = world.add_component(
            TransformComponent::new()
                .with_position(0.0, 0.73, 0.0)
                .with_scale(0.3, 0.3, 0.3),
        );
        let lamp = world.add_component(RenderableComponent::cube());
        for (a, b) in [(scene, root), (root, ao), (root, table), (root, place), (place, lamp)] {
            world.add_child(a, b).unwrap();
        }
        let mut visuals = VisualWorld::default();
        let mut assets = RenderAssets::new();
        let mut uploader = TestUploader::default();
        let mut textures = TestTextureUploader::default();
        let mut renderables = RenderableSystem::default();
        let mut bounds = MeshBoundsSystem::default();
        let mut combine = CombineMeshSystem::default();
        let mut systems = crate::engine::ecs::SystemWorld::default();
        systems.transform_changed(&mut world, &mut visuals, scene);
        let started = std::time::Instant::now();
        loop {
            combine.reconcile_and_build(
                &mut world,
                &mut visuals,
                &mut assets,
                &mut uploader,
                &mut renderables,
                &mut bounds,
            );
            combine.flush_occlusion_textures(&mut visuals, &mut textures);
            if combine.outputs[&root].baking.is_none() {
                break;
            }
            assert!(started.elapsed() < std::time::Duration::from_secs(30), "bake never finished");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(textures.uploads.is_empty());
        let output = &combine.outputs[&root];
        assert_eq!(visuals.instance(output.handle).unwrap().texture, None);
        let cube = assets.cpu_mesh(CpuMeshHandle::CUBE).unwrap().indices_u32.len();
        let baked = assets.cpu_mesh(output.mesh).unwrap().clone();
        let table_indices = output.parts.clone().hide(table).unwrap();
        let lamp_indices = output.parts.clone().hide(lamp).unwrap();
        assert!(table_indices.len() > cube, "split under the lamp");
        assert_eq!(lamp_indices, table_indices.end..baked.indices_u32.len());

        assert!(combine.hide_part(&world, &mut visuals, &mut assets, &mut uploader, table));
        let cut = assets.cpu_mesh(combine.outputs[&root].mesh).unwrap();
        let point = baked.indices_u32[0];
        assert!(cut.indices_u32[table_indices].iter().all(|&i| i == point));
        assert_eq!(cut.indices_u32[lamp_indices.clone()], baked.indices_u32[lamp_indices]);
    }

    #[test]
    fn bakes_descendants_and_uses_first_material() {
        let mut world = World::default();
        let scene = world.add_component(TransformComponent::new());
        let combine = world.add_component(CombineMeshComponent::default());
        world.add_child(scene, combine).unwrap();
        let left_t = world.add_component(TransformComponent::new());
        let left = world.add_component(RenderableComponent::cube());
        world.add_child(combine, left_t).unwrap();
        world.add_child(left_t, left).unwrap();
        let right_t = world.add_component(TransformComponent::new());
        let right = world.add_component(RenderableComponent::cube());
        world.add_child(combine, right_t).unwrap();
        world.add_child(right_t, right).unwrap();
        world
            .get_component_by_id_as_mut::<RenderableComponent>(right)
            .unwrap()
            .renderable
            .material = MaterialHandle::UNLIT_MESH;

        let assets = RenderAssets::new();
        let system = CombineMeshSystem::default();
        let sources = system.sources_for_root(&world, combine);
        let (mesh, material, _) = bake(
            &world,
            &assets,
            combine,
            crate::utils::math::mat4_identity(),
            &sources,
        )
        .unwrap();
        let mesh = mesh.into_mesh();
        assert_eq!(sources, vec![left, right]);
        assert_eq!(material, MaterialHandle::TOON_MESH);
        assert_eq!(
            mesh.vertices.len(),
            assets.cpu_mesh(CpuMeshHandle::CUBE).unwrap().vertices.len() * 2
        );
    }

    #[test]
    fn imported_sources_wait_for_meshes_and_invalidate_cached_placeholders() {
        let mut world = World::default();
        let frame = world.add_component(TransformComponent::new());
        let batch = world.add_component(CombineMeshComponent::keep_transforms());
        let source = world.add_component(RenderableComponent::cube());
        let mesh_ref = world.add_component(MeshComponent::new("imported-body"));
        world.add_child(frame, batch).unwrap();
        world.add_child(batch, source).unwrap();
        world.add_child(source, mesh_ref).unwrap();
        let mut assets = RenderAssets::new();
        let missing = fingerprint(&world, &assets, batch, &[source], true);
        assert!(
            bake(
                &world,
                &assets,
                batch,
                crate::utils::math::mat4_identity(),
                &[source]
            )
            .is_none(),
            "never bake the default mesh while an imported override is pending"
        );
        let mut imported = assets.cpu_mesh(CpuMeshHandle::CUBE).unwrap().clone();
        imported.indices_u32.truncate(3);
        assets.register_imported_mesh("imported-body", imported.clone());
        let ready = fingerprint(&world, &assets, batch, &[source], true);
        assert_ne!(missing, ready);
        let (baked, ..) = bake(
            &world,
            &assets,
            batch,
            crate::utils::math::mat4_identity(),
            &[source],
        )
        .unwrap();
        let baked = baked.into_mesh();
        assert_eq!(
            baked.indices_u32.len(),
            3,
            "use the imported triangle, not the placeholder cube"
        );
        assets.register_imported_mesh("imported-body", imported);
        assert_ne!(
            ready,
            fingerprint(&world, &assets, batch, &[source], true),
            "replacement imported geometry must invalidate the combined output"
        );
    }

    #[test]
    fn combined_output_reads_first_sources_shared_color_and_emission() {
        let mut world = World::default();
        let first = world.add_component(RenderableComponent::cube());
        let second = world.add_component(RenderableComponent::cube());
        let color = world.add_component(ColorComponent::rgba(0.3, 0.7, 1.0, 1.0));
        let emissive = world.add_component(EmissiveComponent::new(3.0));
        world.add_child(first, color).unwrap();
        world.add_child(first, emissive).unwrap();
        let other_color = world.add_component(ColorComponent::rgba(1.0, 0.0, 0.0, 1.0));
        world.add_child(second, other_color).unwrap();

        assert_eq!(
            first_source_appearance(&world, first),
            ([0.3, 0.7, 1.0, 1.0], 3.0)
        );
        assert_eq!(
            first_source_appearance(&world, second),
            ([1.0, 0.0, 0.0, 1.0], 0.0)
        );
    }

    #[test]
    fn combined_visual_keeps_first_sources_color_and_emission() {
        let mut world = World::default();
        let scene = world.add_component(TransformComponent::new());
        let combine = world.add_component(CombineMeshComponent::default());
        world.add_child(scene, combine).unwrap();
        let first = world.add_component(RenderableComponent::cube());
        let second = world.add_component(RenderableComponent::cube());
        world.add_child(combine, first).unwrap();
        world.add_child(combine, second).unwrap();
        let color = world.add_component(ColorComponent::rgba(0.3, 0.7, 1.0, 1.0));
        let glow = world.add_component(EmissiveComponent::new(3.0));
        world.add_child(first, color).unwrap();
        world.add_child(first, glow).unwrap();

        let mut visuals = VisualWorld::default();
        let mut assets = RenderAssets::new();
        let mut uploader = TestUploader::default();
        let mut renderables = RenderableSystem::default();
        let mut bounds = MeshBoundsSystem::default();
        CombineMeshSystem::default().reconcile_and_build(
            &mut world,
            &mut visuals,
            &mut assets,
            &mut uploader,
            &mut renderables,
            &mut bounds,
        );

        let instance = visuals.instances().first().expect("combined visual");
        assert_eq!(visuals.instances().len(), 1);
        assert_eq!(instance.color, [0.3, 0.7, 1.0, 1.0]);
        assert_eq!(instance.emissive, 3.0);
        assert_eq!(
            instance.renderable.material,
            MaterialHandle::EMISSIVE_TOON_MESH
        );
    }

    #[test]
    fn combined_builtin_material_keeps_shared_identity_after_collapse_and_model_changes() {
        use crate::engine::ecs::component::ShadingModel;
        use crate::engine::ecs::component::material::{
            MaterialComponent, MaterialDefinitionComponent,
        };
        use crate::engine::ecs::system::material_system::MaterialSystem;
        let mut world = World::default();
        let scene = world.add_component(TransformComponent::new());
        let combine = world.add_component(CombineMeshComponent::default());
        let cube = world.add_component(RenderableComponent::cube());
        let material = MaterialComponent::spawn_builtin(&mut world, ShadingModel::Anime);
        world.add_child(scene, combine).unwrap();
        world.add_child(combine, cube).unwrap();
        world.add_child(cube, material).unwrap();
        let glow = world.add_component(EmissiveComponent::new(3.0));
        world.add_child(cube, glow).unwrap();
        let mut visuals = VisualWorld::default();
        let mut assets = RenderAssets::new();
        let mut uploader = TestUploader::default();
        let mut renderables = RenderableSystem::default();
        let mut bounds = MeshBoundsSystem::default();
        let mut system = CombineMeshSystem::default();
        let discarded = system.reconcile_and_build(
            &mut world,
            &mut visuals,
            &mut assets,
            &mut uploader,
            &mut renderables,
            &mut bounds,
        );
        let handle = system.outputs[&combine].handle;
        let binding = visuals.materials.source_instance(material).unwrap();
        assert_eq!(
            visuals.instance(handle).unwrap().material_instance,
            Some(binding)
        );
        assert_eq!(
            visuals.instance(handle).unwrap().renderable.material,
            MaterialHandle::ANIME_MESH
        );
        assert!(world.children_of(combine).contains(&material));
        for source in discarded {
            crate::engine::ecs::SystemWorld::default().remove_subtree_immediate(
                &mut world,
                &mut visuals,
                source,
            );
        }
        assert!(system.sources_for_root(&world, combine).is_empty());
        world
            .get_component_by_id_as_mut::<MaterialComponent>(material)
            .unwrap()
            .values
            .insert("shade_strength".into(), vec![0.9]);
        MaterialSystem::publish_source(&mut world, &mut visuals, material).unwrap();
        assert_eq!(
            visuals
                .instance(handle)
                .unwrap()
                .anime_shading(&visuals.materials)
                .shade_color_strength[3],
            0.9
        );
        let toon = world.add_component(MaterialDefinitionComponent::builtin(ShadingModel::Toon));
        let authored = world
            .get_component_by_id_as_mut::<MaterialComponent>(material)
            .unwrap();
        authored.definition = toon;
        authored.values.clear();
        MaterialSystem::publish_source(&mut world, &mut visuals, material).unwrap();
        system.reconcile_and_build(
            &mut world,
            &mut visuals,
            &mut assets,
            &mut uploader,
            &mut renderables,
            &mut bounds,
        );
        assert_eq!(visuals.materials.source_instance(material), Some(binding));
        assert_eq!(
            visuals.instance(handle).unwrap().renderable.material,
            MaterialHandle::EMISSIVE_TOON_MESH
        );
        assert_eq!(
            uploader.0, 1,
            "parameter and model changes must not rebuild the combined mesh"
        );
        MaterialSystem::retire_source(&mut visuals, material);
        assert!(visuals.materials.instance(binding).is_none());
        assert_eq!(visuals.instance(handle).unwrap().material_instance, None);
    }

    #[test]
    fn combined_custom_material_and_uvs_survive_source_collapse_and_value_updates() {
        use crate::engine::ecs::component::material::MaterialComponent;
        use crate::engine::graphics::custom_material::CustomMaterialDefinition;
        use crate::engine::graphics::materials::MaterialBaseKind;
        let mut world = World::default();
        let scene = world.add_component(TransformComponent::new());
        let combine = world.add_component(CombineMeshComponent::default());
        world.add_child(scene, combine).unwrap();
        let first = world.add_component(RenderableComponent::cube());
        let second = world.add_component(RenderableComponent::cube());
        world.add_child(combine, first).unwrap();
        world.add_child(combine, second).unwrap();
        for (source, u) in [(first, 0.25), (second, 0.75)] {
            let uv = world.add_component(UVComponent::from_vec(vec![vec![u, 0.5]; 24]));
            world.add_child(source, uv).unwrap();
        }
        let material = world.add_component(MaterialComponent {
            definition: ComponentId::default(),
            environment: None,
            values: Default::default(),
        });
        // A material nested inside the geometry must survive its source's removal.
        world.add_child(first, material).unwrap();
        let mut visuals = VisualWorld::default();
        let definition = visuals.materials.register_custom_definition(
            material,
            std::sync::Arc::new(CustomMaterialDefinition {
                base: MaterialBaseKind::ExtractedEmissive,
                fields: vec!["gain".into()],
                fragment_uri: String::new(),
                compiled: Default::default(),
            }),
        );
        let binding = visuals
            .materials
            .upsert_source(material, definition, vec![0.5]);
        let mut assets = RenderAssets::new();
        let (mesh, ..) = bake(
            &world,
            &assets,
            combine,
            crate::utils::math::mat4_identity(),
            &[first, second],
        )
        .unwrap();
        let mesh = mesh.into_mesh();
        assert_eq!(mesh.vertices.len(), 48);
        assert!(
            mesh.vertices[..24]
                .iter()
                .all(|vertex| vertex.uv == [0.25, 0.5])
        );
        assert!(
            mesh.vertices[24..]
                .iter()
                .all(|vertex| vertex.uv == [0.75, 0.5])
        );
        let mut uploader = TestUploader::default();
        let mut renderables = RenderableSystem::default();
        let mut bounds = MeshBoundsSystem::default();
        let mut system = CombineMeshSystem::default();
        let discarded = system.reconcile_and_build(
            &mut world,
            &mut visuals,
            &mut assets,
            &mut uploader,
            &mut renderables,
            &mut bounds,
        );
        let handle = system.outputs[&combine].handle;
        assert_eq!(
            visuals.instance(handle).unwrap().material_instance,
            Some(binding)
        );
        assert!(world.children_of(combine).contains(&material));
        assert!(!discarded.contains(&material));
        for source in discarded {
            crate::engine::ecs::SystemWorld::default().remove_subtree_immediate(
                &mut world,
                &mut visuals,
                source,
            );
        }
        assert!(
            world
                .get_component_by_id_as::<MaterialComponent>(material)
                .is_some()
        );
        assert!(system.sources_for_root(&world, combine).is_empty());
        visuals
            .materials
            .upsert_source(material, definition, vec![0.9]);
        system.reconcile_and_build(
            &mut world,
            &mut visuals,
            &mut assets,
            &mut uploader,
            &mut renderables,
            &mut bounds,
        );
        assert_eq!(
            uploader.0, 1,
            "a scalar update must not rebake or reupload geometry"
        );
        assert_eq!(
            visuals.instance(handle).unwrap().material_instance,
            Some(binding)
        );
        assert_eq!(
            visuals.materials.instance(binding).unwrap().values.as_ref(),
            &[0.9]
        );
        visuals.prepare_draw_cache();
        assert_eq!(visuals.emissive_draw_order().len(), 1);
        crate::engine::ecs::SystemWorld::default().remove_subtree_immediate(
            &mut world,
            &mut visuals,
            material,
        );
        system.reconcile_and_build(
            &mut world,
            &mut visuals,
            &mut assets,
            &mut uploader,
            &mut renderables,
            &mut bounds,
        );
        visuals.prepare_draw_cache();
        assert_eq!(visuals.instance(handle).unwrap().material_instance, None);
        assert!(visuals.emissive_draw_order().is_empty());
    }
}
