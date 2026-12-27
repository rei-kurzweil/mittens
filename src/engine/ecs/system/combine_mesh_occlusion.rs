//! Ambient occlusion for `CombineMesh` outputs.
//!
//! An `AmbientOcclusionComponent` directly under a `CombineMesh` root bakes
//! the combined mesh: into its vertices, or into an atlas-UV copy plus an AO
//! texture. Bakes are keyed by mesh content and settings, so identical
//! batches (several trucks) share one mesh and one uploaded texture.
//!
//! Bakes run on worker threads (seconds for a truck's texture): the batch
//! draws without AO meanwhile, and `CombineMeshSystem` swaps in the baked
//! mesh, and its texture if it has one, once its bake finishes
//! (`take_finished`). Batches with the
//! same mesh wait on one job. The disk cache is a later slice of
//! `docs/task/ambient-occlusion-baking.md`.

use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::mpsc::{Receiver, TryRecvError};

use crate::engine::ecs::component::{AmbientOcclusionComponent, AoStorage, TextureComponent};
use crate::engine::ecs::{ComponentId, World};
use crate::engine::graphics::ao_bake::{self, AoBakeSettings, BuiltinUvGenerator};
use crate::engine::graphics::composed_mesh::ComposedMesh;
use crate::engine::graphics::primitives::InstanceHandle;
use crate::engine::graphics::{TextureHandle, TextureUploader, VisualWorld};

#[derive(Debug, Default)]
pub(super) struct CombinedOcclusion {
    bakes: HashMap<u64, Baked>,
    /// Published instances waiting for their bake's texture.
    pending: Vec<(InstanceHandle, u64)>,
    /// Bakes running on worker threads, by key.
    jobs: HashMap<u64, Receiver<Result<Baked, String>>>,
    /// Roots whose configuration error has been reported once.
    reported: HashSet<ComponentId>,
}

/// What `apply` did with a batch's AO.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Occlusion {
    /// No AO (none asked for, or it can't be baked).
    None,
    /// The returned mesh is the baked one; bind this key's texture, if any.
    Ready(u64),
    /// Baking: the returned mesh is the plain one; swap when finished.
    Baking(u64),
}

#[derive(Debug)]
struct Baked {
    mesh: ComposedMesh,
    /// None for AO in the vertices. Released after upload.
    image: Option<(u32, u32, Vec<u8>)>,
    texture: Option<TextureHandle>,
}

fn component(world: &World, root: ComponentId) -> Option<AmbientOcclusionComponent> {
    world
        .children_of(root)
        .iter()
        .find_map(|&child| world.get_component_by_id_as::<AmbientOcclusionComponent>(child))
        .copied()
}

fn bake(
    mesh: ComposedMesh,
    storage: AoStorage,
    settings: &AoBakeSettings,
) -> Result<Baked, String> {
    if storage == AoStorage::Vertices {
        return Ok(Baked {
            mesh: ao_bake::bake_vertices(mesh, settings),
            image: None,
            texture: None,
        });
    }
    // The atlas renumbers vertices and leaves the triangles in order.
    let parts = mesh.parts().to_vec();
    let output =
        ao_bake::bake_texcoord0(&mesh.into_mesh(), settings, &BuiltinUvGenerator::default())
            .map_err(|error| error.to_string())?;
    Ok(Baked {
        mesh: ComposedMesh::from_parts(output.mesh.vertices, output.mesh.indices_u32, parts),
        image: Some((output.width, output.height, output.rgba)),
        texture: None,
    })
}

fn hash_settings(storage: AoStorage, settings: &AoBakeSettings, hasher: &mut impl Hasher) {
    storage.hash(hasher);
    settings.resolution.hash(hasher);
    settings.padding.hash(hasher);
    for value in [
        settings.strength,
        settings.proximity_radius,
        settings.cavity_radius,
        settings.cavity_angle_deg,
    ] {
        value.to_bits().hash(hasher);
    }
    settings.two_sided.hash(hasher);
    settings.debug.hash(hasher);
}

impl CombinedOcclusion {
    pub(super) fn texture(&self, key: u64) -> Option<TextureHandle> {
        self.bakes.get(&key)?.texture
    }

    pub fn is_occlusion_component(world: &World, id: ComponentId) -> bool {
        world
            .get_component_by_id_as::<AmbientOcclusionComponent>(id)
            .is_some()
    }

    /// Folds the root's AO settings into its rebuild fingerprint, so editing
    /// them rebakes.
    pub fn fingerprint(world: &World, root: ComponentId, fingerprint: u64) -> u64 {
        let Some(ao) = component(world, root) else {
            return fingerprint;
        };
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        fingerprint.hash(&mut hasher);
        hash_settings(ao.storage, &ao.settings, &mut hasher);
        hasher.finish()
    }

    /// Returns the mesh to publish for `root` and its AO state. A first
    /// bake of this mesh starts on a worker thread and the plain mesh is
    /// published meanwhile.
    pub fn apply(
        &mut self,
        world: &World,
        root: ComponentId,
        mesh: ComposedMesh,
    ) -> (ComposedMesh, Occlusion) {
        let Some(ao) = component(world, root) else {
            self.reported.remove(&root);
            return (mesh, Occlusion::None);
        };
        if ao.storage == AoStorage::Texcoord0
            && world
                .children_of(root)
                .iter()
                .any(|&child| world.get_component_by_id_as::<TextureComponent>(child).is_some())
        {
            if self.reported.insert(root) {
                eprintln!(
                    "[AmbientOcclusion] texcoord0 can't share a batch with its own texture; \
                     use AmbientOcclusion.vertices(). Drawing without AO"
                );
            }
            return (mesh, Occlusion::None);
        }

        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        mesh.indices().hash(&mut hasher);
        mesh.parts().hash(&mut hasher);
        for vertex in mesh.vertices() {
            for value in vertex.pos.into_iter().chain(vertex.normal).chain(vertex.uv) {
                value.to_bits().hash(&mut hasher);
            }
        }
        hash_settings(ao.storage, &ao.settings, &mut hasher);
        let key = hasher.finish();

        if let Some(baked) = self.bakes.get(&key) {
            return (baked.mesh.clone(), Occlusion::Ready(key));
        }
        if !self.jobs.contains_key(&key) {
            let (sender, receiver) = std::sync::mpsc::channel();
            let source = mesh.clone();
            let AmbientOcclusionComponent { storage, settings } = ao;
            let spawned = std::thread::Builder::new()
                .name("ao-bake".into())
                .spawn(move || {
                    let started = std::time::Instant::now();
                    let triangles = source.indices().len() / 3;
                    let result = bake(source, storage, &settings);
                    if let Ok(baked) = &result {
                        let into = match &baked.image {
                            Some((width, height, _)) => format!("a {width}x{height} texture"),
                            None => format!("{} vertices", baked.mesh.vertices().len()),
                        };
                        eprintln!(
                            "[AmbientOcclusion] baked {triangles} triangles (now {}) into {into} in {:.1} ms (worker)",
                            baked.mesh.indices().len() / 3,
                            started.elapsed().as_secs_f64() * 1000.0
                        );
                    }
                    let _ = sender.send(result);
                });
            if let Err(error) = spawned {
                if self.reported.insert(root) {
                    eprintln!("[AmbientOcclusion] cannot start a bake: {error}; drawing without AO");
                }
                return (mesh, Occlusion::None);
            }
            self.jobs.insert(key, receiver);
        }
        (mesh, Occlusion::Baking(key))
    }

    /// Collects finished bakes; returns the keys now baked (failures are
    /// reported and dropped: those batches stay without AO).
    pub fn take_finished(&mut self) -> Vec<u64> {
        if self.jobs.is_empty() {
            return Vec::new();
        }
        let mut finished = Vec::new();
        let mut failed = Vec::new();
        for (&key, receiver) in &self.jobs {
            match receiver.try_recv() {
                Ok(Ok(baked)) => {
                    self.bakes.insert(key, baked);
                    finished.push(key);
                }
                Ok(Err(error)) => {
                    eprintln!("[AmbientOcclusion] bake failed: {error}; drawing without AO");
                    failed.push(key);
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    eprintln!("[AmbientOcclusion] bake worker stopped; drawing without AO");
                    failed.push(key);
                }
            }
        }
        for key in finished.iter().chain(&failed) {
            self.jobs.remove(key);
        }
        finished
    }

    /// The baked mesh for `key`, once finished.
    pub(super) fn baked_mesh(&self, key: u64) -> Option<&ComposedMesh> {
        self.bakes.get(&key).map(|baked| &baked.mesh)
    }

    pub fn bind_when_uploaded(&mut self, handle: InstanceHandle, key: u64) {
        self.pending.push((handle, key));
    }

    /// Uploads newly baked images and binds them to their published instances.
    pub fn flush_textures(&mut self, visuals: &mut VisualWorld, uploader: &mut dyn TextureUploader) {
        for (handle, key) in std::mem::take(&mut self.pending) {
            let Some(baked) = self.bakes.get_mut(&key) else {
                continue;
            };
            if baked.texture.is_none() {
                let Some((width, height, rgba)) = baked.image.take() else {
                    continue;
                };
                match uploader.upload_texture_rgba8(&rgba, width, height) {
                    Ok(texture) => baked.texture = Some(texture),
                    Err(error) => {
                        eprintln!("[AmbientOcclusion] texture upload failed: {error}");
                        continue;
                    }
                }
            }
            let _ = visuals.update_texture(handle, baked.texture);
        }
    }
}
