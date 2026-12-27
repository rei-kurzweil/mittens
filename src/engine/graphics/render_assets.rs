use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use crate::engine::graphics::MeshUploader;
use crate::engine::graphics::mesh::CpuMesh;
use crate::engine::graphics::mesh::MeshFactory;
use crate::engine::graphics::primitives::{CpuMeshHandle, MeshHandle};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BuiltinMeshType {
    Triangle2D,
    Quad2D,
    Cube,
    Tetrahedron,
    Sphere,
    Cone,
    Annulus2D,
    Circle2D,
    Octagon2D,
}

/// Renderer-side asset registry used by ECS systems.
///
/// Design:
/// - ECS and gameplay code refer to geometry by `CpuMeshHandle` (CPU asset identity).
/// - The renderer owns GPU resources and returns `MeshHandle`.
/// - `RenderAssets` bridges the two and caches uploads.
#[derive(Debug, Default)]
pub struct RenderAssets {
    cpu_meshes: Vec<CpuMesh>,
    transient_free: Vec<CpuMeshHandle>,
    transient_live: std::collections::HashSet<CpuMeshHandle>,
    gpu_meshes: HashMap<CpuMeshHandle, MeshHandle>,
    combined_meshes: HashMap<u64, Vec<CpuMeshHandle>>,

    /// Imported CPU meshes keyed by a stable string (e.g. "{gltf_name}:{mesh_name_or_index}:{prim_index}").
    imported_meshes: HashMap<String, CpuMeshHandle>,
    /// Moves with every import: a key's mesh may be new or replaced.
    imports_revision: u64,

    /// Built-in CPU mesh handles (stable ids) keyed by mesh kind.
    ///
    /// These are pre-registered in `RenderAssets::new()` so scenes that refer to built-in
    /// meshes by numeric id can load without any explicit setup.
    builtin_meshes: HashMap<BuiltinMeshType, CpuMeshHandle>,

    /// Procedural unit wireframe boxes keyed by the exact authored thickness bits.
    wireframe_box_meshes: HashMap<u32, CpuMeshHandle>,
    /// Procedural unit wireframe squares keyed by the exact authored thickness bits.
    wireframe_square_meshes: HashMap<u32, CpuMeshHandle>,
    wireframe_sphere_meshes: HashMap<(u32, u32, u32), CpuMeshHandle>,
    wireframe_icosahedron_meshes: HashMap<(u32, u32, u32), CpuMeshHandle>,
    capsule_y_meshes: HashMap<(u32, u32), CpuMeshHandle>,
    /// Lathe meshes by profile and segment count (as bits), so repeated
    /// fixtures share one mesh.
    lathe_meshes: HashMap<(Vec<u32>, u32), CpuMeshHandle>,
    /// Grid meshes by cell counts.
    grid_meshes: HashMap<(u32, u32), CpuMeshHandle>,
    /// Perforated tubes by their sizes (as bits) and counts: each is cut by
    /// the solid kernel once, then shared.
    perforated_tube_meshes: HashMap<[u32; 6], CpuMeshHandle>,

    /// Authored polygons have globally unique keys within this asset registry.
    /// Keep keys namespaced and versioned (for example `ui/accordion/chevron/v1`).
    polygon_meshes: HashMap<String, (Vec<[f32; 2]>, CpuMeshHandle)>,
    /// Tells this registry's mesh handles apart from another's (a scene
    /// reload or a test gets a new one), for caches kept outside it.
    instance: RenderAssetsInstance,
}

/// A process-unique id for each `RenderAssets`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RenderAssetsInstance(u64);

impl Default for RenderAssetsInstance {
    fn default() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        Self(NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
    }
}

impl RenderAssets {
    pub(crate) fn instance(&self) -> RenderAssetsInstance {
        self.instance
    }

    pub fn new() -> Self {
        let mut s = Self::default();
        s.register_builtin_meshes();
        s
    }

    /// Return the CPU mesh handle for a built-in mesh.
    ///
    /// Builtins are pre-registered, but this is also safe to call if a `RenderAssets` was
    /// constructed via `Default`.
    pub fn get_mesh(&mut self, mesh: BuiltinMeshType) -> CpuMeshHandle {
        self.ensure_builtin_mesh(mesh)
    }

    fn register_builtin_meshes(&mut self) {
        // Keep this order stable so serialized scenes that refer to built-in meshes by id
        // stay valid across runs.
        let _ = self.ensure_builtin_mesh(BuiltinMeshType::Triangle2D);
        let _ = self.ensure_builtin_mesh(BuiltinMeshType::Quad2D);
        let _ = self.ensure_builtin_mesh(BuiltinMeshType::Cube);
        let _ = self.ensure_builtin_mesh(BuiltinMeshType::Tetrahedron);
        // Appended to preserve existing numeric ids.
        let _ = self.ensure_builtin_mesh(BuiltinMeshType::Sphere);
        let _ = self.ensure_builtin_mesh(BuiltinMeshType::Cone);
        let _ = self.ensure_builtin_mesh(BuiltinMeshType::Annulus2D);
        let _ = self.ensure_builtin_mesh(BuiltinMeshType::Circle2D);
        let _ = self.ensure_builtin_mesh(BuiltinMeshType::Octagon2D);
    }

    fn ensure_builtin_mesh(&mut self, mesh: BuiltinMeshType) -> CpuMeshHandle {
        if let Some(h) = self.builtin_meshes.get(&mesh).copied() {
            return h;
        }

        let cpu_mesh = match mesh {
            BuiltinMeshType::Triangle2D => MeshFactory::triangle_2d(),
            BuiltinMeshType::Quad2D => MeshFactory::quad_2d(),
            BuiltinMeshType::Cube => MeshFactory::cube(),
            BuiltinMeshType::Tetrahedron => MeshFactory::tetrahedron(),
            BuiltinMeshType::Sphere => MeshFactory::sphere(),
            BuiltinMeshType::Cone => MeshFactory::cone(32),
            BuiltinMeshType::Annulus2D => MeshFactory::annulus_2d(0.45, 0.5, 64),
            BuiltinMeshType::Circle2D => MeshFactory::circle_2d(0.5, 64),
            BuiltinMeshType::Octagon2D => MeshFactory::octagon_2d(),
        };

        let h = self.register_mesh(cpu_mesh);
        self.builtin_meshes.insert(mesh, h);
        h
    }

    /// Register CPU mesh data and get a stable CPU-side handle.
    ///
    /// If callers want reuse, they should keep and share this handle.
    pub fn register_mesh(&mut self, mesh: CpuMesh) -> CpuMeshHandle {
        let h = CpuMeshHandle(self.cpu_meshes.len() as u32);
        self.cpu_meshes.push(mesh);
        h
    }

    /// Exclusive runtime meshes may recycle CPU slots; shared authored assets cannot.
    pub fn register_transient_mesh(&mut self, mesh: CpuMesh) -> CpuMeshHandle {
        let handle = if let Some(handle) = self.transient_free.pop() {
            self.cpu_meshes[handle.0 as usize] = mesh;
            handle
        } else {
            self.register_mesh(mesh)
        };
        self.transient_live.insert(handle);
        handle
    }

    pub fn release_transient_mesh(
        &mut self,
        uploader: &mut dyn MeshUploader,
        handle: CpuMeshHandle,
    ) {
        if !self.transient_live.remove(&handle) {
            return;
        }
        if let Some(gpu) = self.gpu_meshes.remove(&handle) {
            uploader.release_mesh(gpu);
        }
        self.cpu_meshes[handle.0 as usize] = CpuMesh::new(Vec::new(), Vec::new());
        self.transient_free.push(handle);
    }

    /// A transient copy of `base` with other indices; the GPU shares the
    /// vertices where it can.
    pub fn copy_mesh_with_indices(
        &mut self,
        uploader: &mut dyn MeshUploader,
        base: CpuMeshHandle,
        indices: Vec<u32>,
    ) -> Result<(CpuMeshHandle, MeshHandle), Box<dyn std::error::Error>> {
        let source = self.cpu_mesh(base).ok_or("invalid CpuMeshHandle")?;
        let mut mesh = CpuMesh::new(source.vertices.clone(), indices);
        mesh.primitive_topology = source.primitive_topology;
        let shared = self.gpu_meshes.get(&base).and_then(|&base| {
            uploader.upload_mesh_indices(base, &mesh.indices_u32).ok()
        });
        let copy = self.register_transient_mesh(mesh);
        if let Some(gpu) = shared {
            self.gpu_meshes.insert(copy, gpu);
        }
        match self.gpu_mesh_handle(uploader, copy) {
            Ok(gpu) => Ok((copy, gpu)),
            Err(error) => {
                self.release_transient_mesh(uploader, copy);
                Err(error)
            }
        }
    }

    /// Overwrite some of a transient mesh's indices, from `first` on. Returns
    /// its GPU mesh: another one if the renderer had to upload it again.
    pub fn write_mesh_indices(
        &mut self,
        uploader: &mut dyn MeshUploader,
        handle: CpuMeshHandle,
        first: usize,
        indices: &[u32],
    ) -> Result<MeshHandle, Box<dyn std::error::Error>> {
        if !self.transient_live.contains(&handle) {
            return Err("only a transient mesh can be overwritten".into());
        }
        let gpu = self.gpu_mesh_handle(uploader, handle)?;
        let range = first..first + indices.len();
        let mesh = &mut self.cpu_meshes[handle.0 as usize];
        let written = mesh
            .indices_u32
            .get_mut(range.clone())
            .ok_or("indices do not fit the mesh")?;
        let before = written.to_vec();
        written.copy_from_slice(indices);
        if uploader.write_mesh_indices(gpu, first, indices).is_ok() {
            return Ok(gpu);
        }
        match uploader.upload_mesh(mesh) {
            Ok(new) => {
                uploader.release_mesh(gpu);
                self.gpu_meshes.insert(handle, new);
                Ok(new)
            }
            Err(error) => {
                mesh.indices_u32[range].copy_from_slice(&before);
                Err(error)
            }
        }
    }

    /// Reuse immutable static geometry when a scene regenerates the same building.
    pub(crate) fn register_combined_mesh(&mut self, mesh: CpuMesh) -> CpuMeshHandle {
        debug_assert!(
            mesh.joints0.is_none() && mesh.weights0.is_none() && mesh.morph_targets.is_empty()
        );
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        mesh.indices_u32.hash(&mut hasher);
        for vertex in &mesh.vertices {
            for value in vertex.pos.into_iter().chain(vertex.normal).chain(vertex.uv) {
                value.to_bits().hash(&mut hasher);
            }
        }
        let key = hasher.finish();
        if let Some(bucket) = self.combined_meshes.get(&key) {
            for &id in bucket {
                let cached = &self.cpu_meshes[id.0 as usize];
                if cached.primitive_topology == mesh.primitive_topology
                    && cached.indices_u32 == mesh.indices_u32
                    && cached.vertices.len() == mesh.vertices.len()
                    && cached
                        .vertices
                        .iter()
                        .zip(&mesh.vertices)
                        .all(|(a, b)| a.pos == b.pos && a.normal == b.normal && a.uv == b.uv)
                {
                    return id;
                }
            }
        }
        let id = self.register_mesh(mesh);
        self.combined_meshes.entry(key).or_default().push(id);
        id
    }

    /// Return the mesh registered under `mesh_key`, defining it from `points` on first use.
    ///
    /// The key is authoritative: after first registration, callers must use a new key to
    /// define different geometry. Existing keys return without inspecting `points`.
    pub fn polygon_mesh(
        &mut self,
        mesh_key: &str,
        points: &[[f32; 2]],
    ) -> Result<CpuMeshHandle, String> {
        if mesh_key.trim().is_empty() {
            return Err("polygon mesh_key must not be empty".to_string());
        }
        if let Some((_, handle)) = self.polygon_meshes.get(mesh_key) {
            return Ok(*handle);
        }
        let canonical = MeshFactory::canonical_polygon_2d(points)?;
        let mesh = MeshFactory::polygon_2d(&canonical)?;
        let handle = self.register_mesh(mesh);
        self.polygon_meshes
            .insert(mesh_key.to_string(), (canonical, handle));
        Ok(handle)
    }

    pub(crate) fn polygon_mesh_points(&self, mesh_key: &str) -> Option<&[[f32; 2]]> {
        self.polygon_meshes
            .get(mesh_key)
            .map(|(points, _)| points.as_slice())
    }

    /// Return a shared unit wireframe-box mesh for the requested relative edge thickness.
    pub fn wireframe_box_mesh(&mut self, thickness: f32) -> CpuMeshHandle {
        let thickness = thickness.clamp(1.0e-4, 1.0);
        let key = thickness.to_bits();
        if let Some(handle) = self.wireframe_box_meshes.get(&key).copied() {
            return handle;
        }
        let handle = self.register_mesh(MeshFactory::wireframe_box(thickness));
        self.wireframe_box_meshes.insert(key, handle);
        handle
    }

    /// Return a shared unit wireframe-square mesh for the requested relative edge thickness.
    pub fn wireframe_square_mesh(&mut self, thickness: f32) -> CpuMeshHandle {
        let thickness = thickness.clamp(1.0e-4, 0.5);
        let key = thickness.to_bits();
        if let Some(handle) = self.wireframe_square_meshes.get(&key).copied() {
            return handle;
        }
        let handle = self.register_mesh(MeshFactory::wireframe_square(thickness));
        self.wireframe_square_meshes.insert(key, handle);
        handle
    }

    pub fn wireframe_sphere_mesh(
        &mut self,
        latitude_segments: u32,
        longitude_segments: u32,
        thickness: f32,
    ) -> CpuMeshHandle {
        let latitude_segments = latitude_segments.max(2);
        let longitude_segments = longitude_segments.max(3);
        let thickness = thickness.clamp(1.0e-4, 0.5);
        let key = (latitude_segments, longitude_segments, thickness.to_bits());
        if let Some(handle) = self.wireframe_sphere_meshes.get(&key).copied() {
            return handle;
        }
        let handle = self.register_mesh(MeshFactory::wireframe_sphere(
            latitude_segments,
            longitude_segments,
            thickness,
        ));
        self.wireframe_sphere_meshes.insert(key, handle);
        handle
    }

    pub fn wireframe_icosahedron_mesh(
        &mut self,
        tessellations: u32,
        sphericalness: f32,
        thickness: f32,
    ) -> CpuMeshHandle {
        let sphericalness = sphericalness.clamp(0.0, 1.0);
        let thickness = thickness.clamp(1.0e-4, 0.5);
        let key = (tessellations, sphericalness.to_bits(), thickness.to_bits());
        if let Some(handle) = self.wireframe_icosahedron_meshes.get(&key).copied() {
            return handle;
        }
        let handle = self.register_mesh(MeshFactory::wireframe_icosahedron(
            tessellations,
            sphericalness,
            thickness,
        ));
        self.wireframe_icosahedron_meshes.insert(key, handle);
        handle
    }

    /// Shared exact upright capsule mesh, keyed by normalized shape dimensions.
    pub fn capsule_y_mesh(&mut self, radius: f32, half_segment: f32) -> CpuMeshHandle {
        let radius = radius.max(0.0);
        let half_segment = half_segment.max(0.0);
        let key = (radius.to_bits(), half_segment.to_bits());
        if let Some(handle) = self.capsule_y_meshes.get(&key).copied() {
            return handle;
        }
        let handle = self.register_mesh(MeshFactory::capsule_y(radius, half_segment, 32, 12));
        self.capsule_y_meshes.insert(key, handle);
        handle
    }

    /// A shared lathe mesh (`MeshFactory::lathe`) for this profile and
    /// segment count.
    pub fn lathe_mesh(
        &mut self,
        profile: &[[f32; 2]],
        segments: u32,
    ) -> Result<CpuMeshHandle, String> {
        let key = (
            profile.iter().flat_map(|p| [p[0].to_bits(), p[1].to_bits()]).collect(),
            segments,
        );
        if let Some(handle) = self.lathe_meshes.get(&key).copied() {
            return Ok(handle);
        }
        let handle = self.register_mesh(MeshFactory::lathe(profile, segments)?);
        self.lathe_meshes.insert(key, handle);
        Ok(handle)
    }

    /// A shared perforated tube (`csg_mesh::PerforatedTube`): the boolean
    /// runs the first time a spec is asked for, later ones reuse its mesh.
    pub fn perforated_tube_mesh(
        &mut self,
        spec: &crate::engine::graphics::csg_mesh::PerforatedTube,
    ) -> Result<CpuMeshHandle, String> {
        let key = [
            spec.radius.to_bits(),
            spec.wall.to_bits(),
            spec.length.to_bits(),
            spec.rows,
            spec.holes,
            spec.hole_radius.to_bits(),
        ];
        if let Some(handle) = self.perforated_tube_meshes.get(&key).copied() {
            return Ok(handle);
        }
        let handle = self.register_mesh(spec.mesh()?);
        self.perforated_tube_meshes.insert(key, handle);
        Ok(handle)
    }

    /// A shared grid mesh (`MeshFactory::grid`) of these cell counts.
    pub fn grid_mesh(&mut self, cells_x: u32, cells_z: u32) -> Result<CpuMeshHandle, String> {
        if let Some(handle) = self.grid_meshes.get(&(cells_x, cells_z)).copied() {
            return Ok(handle);
        }
        let handle = self.register_mesh(MeshFactory::grid(cells_x, cells_z)?);
        self.grid_meshes.insert((cells_x, cells_z), handle);
        Ok(handle)
    }

    /// Register an imported mesh and index it by `key` for later lookup.
    pub fn register_imported_mesh(
        &mut self,
        key: impl Into<String>,
        mesh: CpuMesh,
    ) -> CpuMeshHandle {
        let key = key.into();
        let h = self.register_mesh(mesh);
        self.imported_meshes.insert(key, h);
        self.imports_revision += 1;
        h
    }

    pub(crate) fn imports_revision(&self) -> u64 {
        self.imports_revision
    }

    /// Look up an imported mesh handle by key.
    pub fn imported_mesh(&self, key: &str) -> Option<CpuMeshHandle> {
        self.imported_meshes.get(key).copied()
    }

    pub fn cpu_mesh(&self, h: CpuMeshHandle) -> Option<&CpuMesh> {
        self.cpu_meshes.get(h.0 as usize)
    }

    #[cfg(test)]
    pub(crate) fn combined_mesh_count(&self) -> usize {
        self.combined_meshes.values().map(Vec::len).sum()
    }

    pub fn cpu_mesh_count(&self) -> usize {
        self.cpu_meshes.len()
    }

    pub fn imported_mesh_count(&self) -> usize {
        self.imported_meshes.len()
    }

    /// Get (or upload) a mesh into the renderer and return a renderer-owned `MeshHandle`.
    pub fn gpu_mesh_handle(
        &mut self,
        uploader: &mut dyn MeshUploader,
        cpu_mesh: CpuMeshHandle,
    ) -> Result<MeshHandle, Box<dyn std::error::Error>> {
        if let Some(h) = self.gpu_meshes.get(&cpu_mesh).copied() {
            return Ok(h);
        }

        let mesh = self
            .cpu_mesh(cpu_mesh)
            .ok_or("RenderAssets: invalid CpuMeshHandle")?;
        let h = uploader.upload_mesh(mesh)?;
        self.gpu_meshes.insert(cpu_mesh, h);
        Ok(h)
    }
}

#[cfg(test)]
mod tests {
    use super::{BuiltinMeshType, RenderAssets};
    use crate::engine::graphics::primitives::CpuMeshHandle;

    const CHEVRON: &[[f32; 2]] = &[
        [-0.5, 0.25],
        [0.0, -0.25],
        [0.5, 0.25],
        [0.35, 0.4],
        [0.0, 0.05],
        [-0.35, 0.4],
    ];

    #[test]
    fn renamed_annulus_keeps_its_handle_and_circle_appends_a_new_mesh() {
        let mut assets = RenderAssets::new();
        assert_eq!(
            assets.get_mesh(BuiltinMeshType::Annulus2D),
            CpuMeshHandle::ANNULUS_2D
        );
        assert_eq!(
            assets.get_mesh(BuiltinMeshType::Circle2D),
            CpuMeshHandle::CIRCLE_2D
        );
        assert_eq!(
            assets
                .cpu_mesh(CpuMeshHandle::ANNULUS_2D)
                .unwrap()
                .vertices
                .len(),
            128
        );
        assert_eq!(
            assets
                .cpu_mesh(CpuMeshHandle::CIRCLE_2D)
                .unwrap()
                .vertices
                .len(),
            65
        );
        assert_eq!(
            assets.get_mesh(BuiltinMeshType::Octagon2D),
            CpuMeshHandle::OCTAGON_2D
        );
    }

    #[test]
    fn named_polygons_use_first_registration_as_authoritative_identity() {
        let mut assets = RenderAssets::new();
        let initial_count = assets.cpu_mesh_count();
        let first = assets.polygon_mesh("ui/chevron/v1", CHEVRON).unwrap();
        let reused = assets.polygon_mesh("ui/chevron/v1", &[]).unwrap();
        assert_eq!(first, reused);
        assert_eq!(assets.cpu_mesh_count(), initial_count + 1);

        let mut changed = CHEVRON.to_vec();
        changed[0][0] = -0.45;
        let still_reused = assets.polygon_mesh("ui/chevron/v1", &changed).unwrap();
        assert_eq!(first, still_reused);
        assert_eq!(assets.cpu_mesh_count(), initial_count + 1);

        let second = assets.polygon_mesh("ui/chevron/v2", CHEVRON).unwrap();
        assert_ne!(first, second);
        assert_eq!(assets.cpu_mesh_count(), initial_count + 2);
        assert_eq!(assets.polygon_mesh_points("ui/chevron/v1"), Some(CHEVRON));
    }

    #[test]
    fn named_polygon_rejects_empty_keys() {
        let error = RenderAssets::new().polygon_mesh("  ", CHEVRON).unwrap_err();
        assert!(error.contains("must not be empty"), "{error}");
    }
}
