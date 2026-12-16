//! Text blocks drawn as one mesh: TextComponent's default (`separate_glyphs`
//! keeps one renderable per glyph). The text system lays a block out into
//! glyph quads and names the mesh by its content (`text_run:<hash>` of the
//! atlas and quads); the renderable system builds that mesh the first time a
//! renderable asks for the key, every block with the same content shares it
//! (each its own instance, with its own transform, colour and visibility, so
//! equal texts can draw as one instanced batch), and it's freed once no
//! renderable uses it, so changing text (counters, the fps number) doesn't
//! pile up meshes. A built mesh remembers which RenderAssets it lives in and
//! is rebuilt for another (a scene reload, or each test's own registry).
//! Quads are in the block's unit space (font size 1): the run's transform
//! scales them, so one string at different sizes shares a mesh too. The update runs on one thread, so the registry is thread-local.
use std::cell::RefCell;
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use super::MeshUploader;
use super::mesh::{CpuMesh, CpuVertex};
use super::primitives::CpuMeshHandle;
use super::render_assets::{RenderAssets, RenderAssetsInstance};

pub(crate) const KEY_PREFIX: &str = "text_run:";

/// One glyph: its quad's centre in the block's unit space, and its atlas UVs
/// in `MeshFactory::quad_2d`'s vertex order (bottom-left, bottom-right,
/// top-right, top-left).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct GlyphQuad {
    pub center: [f32; 2],
    pub uvs: [[f32; 2]; 4],
}

#[derive(Default)]
struct Run {
    /// Kept after building, to rebuild in another RenderAssets.
    quads: Vec<GlyphQuad>,
    mesh: Option<(RenderAssetsInstance, CpuMeshHandle)>,
    users: u32,
}

impl Run {
    fn mesh_in(&self, render_assets: &RenderAssets) -> Option<CpuMeshHandle> {
        self.mesh
            .filter(|(instance, _)| *instance == render_assets.instance())
            .map(|(_, mesh)| mesh)
    }
}

#[derive(Default)]
struct Registry {
    runs: HashMap<String, Run>,
    /// Keys whose last user went, to free at the next flush (unless used again).
    unused: Vec<String>,
}

thread_local! {
    static REGISTRY: RefCell<Registry> = RefCell::new(Registry::default());
}

pub(crate) fn is_key(key: &str) -> bool {
    key.starts_with(KEY_PREFIX)
}

/// The mesh key for a block's glyphs on `atlas`.
pub(crate) fn key_for(atlas: &str, quads: &[GlyphQuad]) -> String {
    let mut hasher = DefaultHasher::new();
    atlas.hash(&mut hasher);
    for quad in quads {
        for value in quad.center.into_iter().chain(quad.uvs.into_iter().flatten()) {
            value.to_bits().hash(&mut hasher);
        }
    }
    format!("{KEY_PREFIX}{:016x}", hasher.finish())
}

/// Offer a run's glyphs, kept until a renderable needs the mesh.
pub(crate) fn submit(key: String, quads: Vec<GlyphQuad>) {
    REGISTRY.with_borrow_mut(|registry| {
        let run = registry.runs.entry(key).or_default();
        if run.quads.is_empty() {
            run.quads = quads;
        }
    });
}

/// A renderable started drawing `key`.
pub(crate) fn acquire(key: &str) {
    REGISTRY.with_borrow_mut(|registry| {
        registry.runs.entry(key.to_string()).or_default().users += 1;
    });
}

/// A renderable drawing `key` went.
pub(crate) fn release(key: &str) {
    REGISTRY.with_borrow_mut(|registry| {
        if let Some(run) = registry.runs.get_mut(key) {
            run.users = run.users.saturating_sub(1);
            if run.users == 0 {
                registry.unused.push(key.to_string());
            }
        }
    });
}

/// The run's mesh, built on first use; `None` while it has no glyphs.
pub(crate) fn mesh(render_assets: &mut RenderAssets, key: &str) -> Option<CpuMeshHandle> {
    REGISTRY.with_borrow_mut(|registry| {
        let run = registry.runs.get_mut(key)?;
        if let Some(mesh) = run.mesh_in(render_assets) {
            return Some(mesh);
        }
        if run.quads.is_empty() {
            return None;
        }
        let mesh = render_assets.register_transient_mesh(build(&run.quads));
        run.mesh = Some((render_assets.instance(), mesh));
        Some(mesh)
    })
}

/// The run's mesh if it's built in `render_assets` (bounds and other
/// readers that can't build).
pub(crate) fn built(render_assets: &RenderAssets, key: &str) -> Option<CpuMeshHandle> {
    REGISTRY.with_borrow(|registry| registry.runs.get(key).and_then(|run| run.mesh_in(render_assets)))
}

/// Free the meshes no renderable uses any more.
pub(crate) fn free_unused(render_assets: &mut RenderAssets, uploader: &mut dyn MeshUploader) {
    let freed: Vec<CpuMeshHandle> = REGISTRY.with_borrow_mut(|registry| {
        let keys = std::mem::take(&mut registry.unused);
        keys.into_iter()
            .filter_map(|key| {
                let unused = registry.runs.get(&key).is_some_and(|run| run.users == 0);
                if !unused {
                    return None;
                }
                registry.runs.remove(&key).and_then(|run| run.mesh_in(render_assets))
            })
            .collect()
    });
    for mesh in freed {
        render_assets.release_transient_mesh(uploader, mesh);
    }
}

/// One quad per glyph, unit-sized around its centre, facing +Z.
fn build(quads: &[GlyphQuad]) -> CpuMesh {
    const CORNERS: [[f32; 2]; 4] = [[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]];
    let mut vertices = Vec::with_capacity(quads.len() * 4);
    let mut indices = Vec::with_capacity(quads.len() * 6);
    for quad in quads {
        let base = vertices.len() as u32;
        for (corner, uv) in CORNERS.iter().zip(quad.uvs) {
            vertices.push(CpuVertex {
                pos: [quad.center[0] + corner[0], quad.center[1] + corner[1], 0.0],
                uv,
                normal: [0.0, 0.0, 1.0],
            });
        }
        indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    CpuMesh::new(vertices, indices)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad(x: f32) -> GlyphQuad {
        GlyphQuad { center: [x, 0.0], uvs: [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]] }
    }

    #[test]
    fn a_run_is_one_mesh_shared_by_its_users_and_freed_after_the_last() {
        let quads = vec![quad(0.0), quad(1.0)];
        let key = key_for("atlas", &quads);
        assert_eq!(key, key_for("atlas", &quads));
        assert_ne!(key, key_for("other", &quads));
        submit(key.clone(), quads);
        acquire(&key);
        acquire(&key);
        let mut assets = RenderAssets::default();
        let mesh = mesh(&mut assets, &key).expect("built on first use");
        assert_eq!(super::mesh(&mut assets, &key), Some(mesh));
        let cpu = assets.cpu_mesh(mesh).unwrap();
        assert_eq!(cpu.vertices.len(), 8);
        assert_eq!(cpu.indices_u32.len(), 12);
        assert_eq!(cpu.vertices[4].pos, [0.5, -0.5, 0.0]);
        release(&key);
        assert_eq!(built(&assets, &key), Some(mesh), "one user left");
        // Another registry (a reloaded scene) gets its own mesh.
        let mut other = RenderAssets::default();
        assert_eq!(built(&other, &key), None);
        assert!(super::mesh(&mut other, &key).is_some());
        release(&key);
        // Test threads are reused, so other tests' keys may be listed too.
        REGISTRY.with_borrow(|registry| assert!(registry.unused.contains(&key)));
    }

    #[test]
    fn a_run_used_again_before_the_flush_is_kept() {
        let quads = vec![quad(3.0)];
        let key = key_for("atlas_kept", &quads);
        submit(key.clone(), quads);
        acquire(&key);
        release(&key);
        acquire(&key);
        REGISTRY.with_borrow(|registry| {
            assert!(registry.runs.get(&key).is_some_and(|run| run.users == 1));
        });
    }
}
