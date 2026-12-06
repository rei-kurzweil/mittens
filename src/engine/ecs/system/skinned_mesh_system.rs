use crate::engine::ecs::ComponentId;
use crate::engine::ecs::World;
use crate::engine::ecs::component::RenderableComponent;
use crate::engine::ecs::system::ancestor_index::AncestorIndex;
use crate::engine::ecs::system::{System, TransformSystem};
use crate::engine::graphics::SkinId;
use crate::engine::graphics::VisualWorld;
use crate::engine::graphics::primitives::{InstanceHandle, TransformMatrix};
use crate::engine::user_input::InputState;
use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BindingKey {
    mesh_transform: ComponentId,
    armature_owner: ComponentId,
    skin_id: SkinId,
}

#[derive(Debug, Clone)]
struct SkinBinding {
    key: BindingKey,
    renderables: Vec<ComponentId>,
}

/// One skeleton (armature owner, skin) and its bindings (one per skinned mesh
/// node), posed together: the joint matrices are computed once per mesh
/// transform, not once per mesh node.
#[derive(Debug, Clone)]
struct SkeletonGroup {
    armature_owner: ComponentId,
    skin_id: SkinId,
    bindings: Vec<usize>,
}

/// One palette computed in a tick: the mesh world it is relative to, its
/// matrices and the instances that read it. Kept across ticks for capacity.
#[derive(Debug, Default)]
struct PaletteScratch {
    mesh_world: TransformMatrix,
    mats: Vec<TransformMatrix>,
    handles: Vec<InstanceHandle>,
}

/// Computes per-joint skinning matrices for skinned meshes.
///
/// This system defers to `TransformSystem` for cached world matrices.
///
/// For each skeleton, it computes (mesh-local) skin matrices once per distinct mesh world:
///
/// $$ SkinMat_j = inverse(M_meshWorld) * M_jointWorld(j) * IBM(j) $$
///
/// so the GPU can skin in mesh-local space, then apply the instance model matrix as usual.
/// Every primitive of the skeleton's mesh nodes that share a mesh world reads one shared
/// palette (`VisualWorld::set_shared_skin_matrices`).
#[derive(Debug, Default)]
pub struct SkinnedMeshSystem {
    // Reverse index so we can mark bindings dirty when a joint transform (or its ancestor) changes.
    joint_to_bindings: HashMap<ComponentId, Vec<usize>>,
    // Reverse index so we can mark bindings dirty when the mesh transform (or its ancestor) changes.
    mesh_transform_to_bindings: HashMap<ComponentId, Vec<usize>>,
    // Node → bindings with a joint or mesh transform at or below it, built from the two
    // reverse indexes above so a transform change marks bindings without walking its subtree.
    affected_by: AncestorIndex<usize>,
    // Bindings that need recomputation + palette update.
    dirty_bindings: Vec<bool>,
    // Importer- or authored-rig-owned records. Normal frame iteration is over this compact list;
    // hash maps above are only reverse indexes for transform invalidation.
    bindings: Vec<Option<SkinBinding>>,
    // Bindings grouped by skeleton; a dirty binding poses its whole group.
    skeletons: Vec<SkeletonGroup>,
    // Per-tick scratch, kept for its capacity.
    joint_worlds: Vec<TransformMatrix>,
    palettes: Vec<PaletteScratch>,

    // Per-instance joint resolution for a given (armature owner, SkinId).
    // Stored as Option so we can keep alignment with the skin's joint order even
    // if a joint node wasn't spawned.
    instance_joints: HashMap<(ComponentId, SkinId), Vec<Option<ComponentId>>>,
    binding_profile: SkinBindingProfile,
    #[cfg(test)]
    pub(crate) profile_tick_ns: u64,
    #[cfg(test)]
    pub(crate) profile_bindings_updated: u64,
}

#[derive(Debug, Default)]
struct SkinBindingProfile {
    frames: u64,
    elapsed: Duration,
    bindings: u64,
    renderables: u64,
}

impl SkinBindingProfile {
    fn record(&mut self, elapsed: Duration, bindings: usize, renderables: usize) {
        self.frames += 1;
        self.elapsed += elapsed;
        self.bindings += bindings as u64;
        self.renderables += renderables as u64;
        if self.frames < 360 {
            return;
        }
        let frames = self.frames as f64;
        eprintln!(
            "[ImportedBindingProfile][skin] frames={} cpu_ms_per_frame={:.4} bindings_per_frame={:.1} renderables_per_frame={:.1}",
            self.frames,
            self.elapsed.as_secs_f64() * 1000.0 / frames,
            self.bindings as f64 / frames,
            self.renderables as f64 / frames,
        );
        *self = Self::default();
    }
}

fn imported_binding_profile_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| {
        std::env::var("CAT_PROFILE_IMPORTED_BINDINGS")
            .ok()
            .is_some_and(|value| {
                matches!(
                    value.trim().to_ascii_lowercase().as_str(),
                    "1" | "true" | "on" | "yes"
                )
            })
    })
}

impl SkinnedMeshSystem {
    /// Dispose one authored binding and its cold-path reverse indexes.
    pub fn unregister_skin(&mut self, owner: ComponentId, skin: SkinId) {
        let mut removed = Vec::new();
        for (index, binding) in self.bindings.iter_mut().enumerate() {
            if binding
                .as_ref()
                .is_some_and(|b| b.key.armature_owner == owner && b.key.skin_id == skin)
            {
                *binding = None;
                self.dirty_bindings[index] = false;
                removed.push(index);
            }
        }
        for map in [
            &mut self.joint_to_bindings,
            &mut self.mesh_transform_to_bindings,
        ] {
            map.retain(|_, indices| {
                indices.retain(|index| !removed.contains(index));
                !indices.is_empty()
            });
        }
        self.instance_joints.remove(&(owner, skin));
        self.skeletons
            .retain(|group| !(group.armature_owner == owner && group.skin_id == skin));
        self.affected_by.invalidate();
    }

    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_skin_instance_joints(
        &mut self,
        armature_owner: ComponentId,
        skin_id: SkinId,
        joints: Vec<Option<ComponentId>>,
    ) {
        self.instance_joints
            .insert((armature_owner, skin_id), joints);

        // This normally precedes binding registration. Keep the re-registration
        // path correct for asset replacement as well.
        for (index, binding) in self.bindings.iter().enumerate() {
            if binding.as_ref().is_some_and(|binding| {
                binding.key.armature_owner == armature_owner && binding.key.skin_id == skin_id
            }) {
                self.dirty_bindings[index] = true;
            }
        }
    }

    /// Read-only access to the resolved joint transform ComponentIds for a particular
    /// (armature owner, SkinId) pair.
    ///
    /// The returned slice is in the same order as `VisualWorld::skin(skin_id).joint_node_indices`.
    pub fn instance_joints_for_skin(
        &self,
        armature_owner: ComponentId,
        skin_id: SkinId,
    ) -> Option<&[Option<ComponentId>]> {
        self.instance_joints
            .get(&(armature_owner, skin_id))
            .map(|v| v.as_slice())
    }

    /// Register one renderable relationship discovered during glTF import.
    pub fn register_binding(
        &mut self,
        renderable: ComponentId,
        mesh_transform: ComponentId,
        armature_owner: ComponentId,
        skin_id: SkinId,
    ) {
        let key = BindingKey {
            mesh_transform,
            armature_owner,
            skin_id,
        };
        for index in 0..self.bindings.len() {
            if let Some(binding) = self.bindings[index].as_mut() {
                if binding.key == key {
                    binding.renderables.push(renderable);
                    self.dirty_bindings[index] = true;
                    return;
                }
            }
        }

        let index = self.bindings.len();
        self.bindings.push(Some(SkinBinding {
            key,
            renderables: vec![renderable],
        }));
        self.dirty_bindings.push(true);
        match self.skeletons.iter_mut().find(|group| {
            group.armature_owner == armature_owner && group.skin_id == skin_id
        }) {
            Some(group) => group.bindings.push(index),
            None => self.skeletons.push(SkeletonGroup {
                armature_owner,
                skin_id,
                bindings: vec![index],
            }),
        }
        self.mesh_transform_to_bindings
            .entry(mesh_transform)
            .or_default()
            .push(index);
        if let Some(joints) = self.instance_joints.get(&(armature_owner, skin_id)) {
            for &joint in joints.iter().flatten() {
                self.joint_to_bindings.entry(joint).or_default().push(index);
            }
        }
        self.affected_by.invalidate();
    }

    /// Drop bindings as their renderables are removed. Reverse-index entries are
    /// intentionally tombstoned and ignored; their vectors are cold-path only.
    pub fn remove_renderable(&mut self, renderable: ComponentId) {
        for (index, binding) in self.bindings.iter_mut().enumerate() {
            let remove_group = if let Some(binding) = binding {
                binding
                    .renderables
                    .retain(|&candidate| candidate != renderable);
                binding.renderables.is_empty()
            } else {
                false
            };
            if remove_group {
                *binding = None;
                self.dirty_bindings[index] = false;
            }
        }
        let bindings = &self.bindings;
        self.skeletons.retain(|group| {
            group
                .bindings
                .iter()
                .any(|&index| bindings[index].is_some())
        });
    }

    pub fn skin_id_for_renderable(&self, renderable: ComponentId) -> Option<SkinId> {
        self.bindings.iter().flatten().find_map(|binding| {
            binding
                .renderables
                .contains(&renderable)
                .then_some(binding.key.skin_id)
        })
    }

    fn mat4_identity() -> TransformMatrix {
        [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ]
    }

    fn mat4_mul(a: TransformMatrix, b: TransformMatrix) -> TransformMatrix {
        // Column-major mat4 multiplication: out = a * b.
        let mut out = [[0.0f32; 4]; 4];
        for c in 0..4 {
            for r in 0..4 {
                out[c][r] =
                    a[0][r] * b[c][0] + a[1][r] * b[c][1] + a[2][r] * b[c][2] + a[3][r] * b[c][3];
            }
        }
        out
    }

    fn mat4_inverse_or_identity(m: TransformMatrix) -> TransformMatrix {
        crate::utils::math::mat4_inverse(m).unwrap_or_else(Self::mat4_identity)
    }

    /// Notify the system that a transform subtree changed.
    ///
    /// Marks dirty every skin with a joint or mesh transform in `root`'s subtree, through the
    /// ancestor index instead of walking the subtree.
    pub fn transform_subtree_changed(&mut self, world: &World, root: ComponentId) {
        // Fast path: if we haven't indexed anything yet, the next tick will compute new bindings.
        if self.joint_to_bindings.is_empty() && self.mesh_transform_to_bindings.is_empty() {
            return;
        }
        let joint_to_bindings = &self.joint_to_bindings;
        let mesh_transform_to_bindings = &self.mesh_transform_to_bindings;
        let current = self.affected_by.refresh(
            world,
            || {
                let mut nodes_by_binding: HashMap<usize, Vec<ComponentId>> = HashMap::new();
                for (&node, indices) in joint_to_bindings
                    .iter()
                    .chain(mesh_transform_to_bindings.iter())
                {
                    for &index in indices {
                        nodes_by_binding.entry(index).or_default().push(node);
                    }
                }
                nodes_by_binding
            },
            true,
        );
        if current {
            for &index in self.affected_by.keys_below(root) {
                if self.bindings.get(index).is_some_and(Option::is_some) {
                    self.dirty_bindings[index] = true;
                }
            }
            return;
        }
        // Stale index after this frame's rebuild: walk the subtree.
        let mut stack: Vec<ComponentId> = vec![root];
        while let Some(node) = stack.pop() {
            for map in [&self.joint_to_bindings, &self.mesh_transform_to_bindings] {
                for &index in map.get(&node).into_iter().flatten() {
                    if self.bindings.get(index).is_some_and(Option::is_some) {
                        self.dirty_bindings[index] = true;
                    }
                }
            }
            stack.extend_from_slice(world.children_of(node));
        }
    }

    /// Allow the transform-invalidation index one rebuild this frame.
    pub fn begin_frame(&mut self) {
        self.affected_by.begin_frame();
    }
}

impl System for SkinnedMeshSystem {
    fn tick(
        &mut self,
        world: &mut World,
        visuals: &mut VisualWorld,
        _input: &InputState,
        _dt_sec: f32,
    ) {
        #[cfg(test)]
        let profile_tick_started = Instant::now();
        let profile = imported_binding_profile_enabled();
        static DEBUG_SKIN_APPLY: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let debug_skin_apply = *DEBUG_SKIN_APPLY.get_or_init(|| {
            std::env::var("CAT_DEBUG_SKIN_APPLY").is_ok_and(|s| {
                let s = s.trim().to_ascii_lowercase();
                s == "1" || s == "true" || s == "on" || s == "yes"
            })
        });
        // Skeletons posed and joint matrices computed this tick (one palette's
        // worth per distinct mesh world), for the frame timings.
        let mut skins_updated = 0u32;
        let mut joints_updated = 0u32;

        static APPLY_LOG_COUNT: AtomicUsize = AtomicUsize::new(0);

        let started = profile.then(Instant::now);
        let binding_count = self.bindings.iter().flatten().count();
        let renderable_count = self
            .bindings
            .iter()
            .flatten()
            .map(|binding| binding.renderables.len())
            .sum();

        let world: &World = world;
        let mut joint_worlds = std::mem::take(&mut self.joint_worlds);
        let mut palettes = std::mem::take(&mut self.palettes);
        for group in &self.skeletons {
            if !group
                .bindings
                .iter()
                .any(|&index| self.dirty_bindings[index])
            {
                continue;
            }
            for &index in &group.bindings {
                if self.dirty_bindings[index] {
                    self.dirty_bindings[index] = false;
                    #[cfg(test)]
                    {
                        self.profile_bindings_updated += 1;
                    }
                }
            }

            // Joint world matrices, once for the skeleton.
            let joints = self
                .instance_joints
                .get(&(group.armature_owner, group.skin_id));
            let skin = visuals.skin(group.skin_id);
            let Some((joints, skin)) = joints.zip(skin) else {
                if debug_skin_apply {
                    let n = APPLY_LOG_COUNT.fetch_add(1, Ordering::Relaxed);
                    if n < 16 {
                        println!(
                            "[SkinnedMeshSystem] skeleton skipped: reason=missing_data has_skin={} has_instance_joints={} armature_owner={:?}",
                            skin.is_some(),
                            joints.is_some(),
                            group.armature_owner,
                        );
                    }
                }
                // If prerequisite data isn't ready yet, retry next tick.
                for &index in &group.bindings {
                    if self.bindings[index].is_some() {
                        self.dirty_bindings[index] = true;
                    }
                }
                continue;
            };
            let joint_count = skin.joint_count().min(joints.len());
            joint_worlds.clear();
            joint_worlds.extend(joints[..joint_count].iter().map(|joint| match *joint {
                Some(joint_cid) => TransformSystem::world_model(world, joint_cid)
                    .unwrap_or_else(Self::mat4_identity),
                None => Self::mat4_identity(),
            }));
            skins_updated += 1;

            // One palette per distinct mesh world; mesh nodes usually share one.
            let mut used = 0usize;
            let mut missing_handle = false;
            for &index in &group.bindings {
                let Some(binding) = self.bindings[index].as_ref() else {
                    continue;
                };
                let mesh_world = TransformSystem::world_model(world, binding.key.mesh_transform)
                    .unwrap_or_else(Self::mat4_identity);
                let slot = match palettes[..used]
                    .iter()
                    .position(|palette| palette.mesh_world == mesh_world)
                {
                    Some(slot) => slot,
                    None => {
                        if used == palettes.len() {
                            palettes.push(PaletteScratch::default());
                        }
                        let palette = &mut palettes[used];
                        palette.mesh_world = mesh_world;
                        palette.handles.clear();
                        palette.mats.clear();
                        let inv_mesh_world = Self::mat4_inverse_or_identity(mesh_world);
                        palette.mats.extend(
                            joint_worlds.iter().zip(&skin.inverse_bind_matrices).map(
                                |(&joint_world, &ibm)| {
                                    Self::mat4_mul(Self::mat4_mul(inv_mesh_world, joint_world), ibm)
                                },
                            ),
                        );
                        joints_updated += joint_count as u32;
                        used += 1;
                        used - 1
                    }
                };
                for &renderable_cid in &binding.renderables {
                    let Some(renderable) =
                        world.get_component_by_id_as::<RenderableComponent>(renderable_cid)
                    else {
                        continue;
                    };
                    match renderable.get_handle() {
                        Some(handle) => palettes[slot].handles.push(handle),
                        None => missing_handle = true,
                    }
                }
            }

            let mut applied = 0usize;
            for palette in &palettes[..used] {
                applied += visuals.set_shared_skin_matrices(&palette.handles, &palette.mats);
            }

            if debug_skin_apply {
                // Log a few times per run so we can see the pipeline come online.
                let n = APPLY_LOG_COUNT.fetch_add(1, Ordering::Relaxed);
                if n < 16 {
                    println!(
                        "[SkinnedMeshSystem] skeleton posed: joints={} palettes={} applied={} missing_handle={} armature_owner={:?}",
                        joint_count, used, applied, missing_handle, group.armature_owner,
                    );
                }
            }

            // If renderable instances aren't flushed yet, their handles will be missing here.
            // Keep the skeleton dirty so we retry next tick and get an initial palette upload.
            if missing_handle {
                for &index in &group.bindings {
                    if self.bindings[index].is_some() {
                        self.dirty_bindings[index] = true;
                    }
                }
            }
        }
        self.joint_worlds = joint_worlds;
        self.palettes = palettes;

        crate::engine::frame_timings::add_skinning(skins_updated, joints_updated);
        #[cfg(test)]
        {
            self.profile_tick_ns += profile_tick_started.elapsed().as_nanos() as u64;
        }
        if let Some(started) = started {
            self.binding_profile
                .record(started.elapsed(), binding_count, renderable_count);
        }
    }
}
