//! Bounded worker; no boolean or triangulation executes in the render loop.
use crate::engine::ecs::ComponentId;
use crate::engine::graphics::{csg_mesh::Solid, mesh::CpuMesh};
use std::sync::{
    Arc,
    mpsc::{self, Receiver, SyncSender, TrySendError},
};

/// Geometry is already resolved by the caller (for example from a GLB mesh).
/// Mesh and cutter use the same local coordinate frame. Import and validation
/// run on the CSG worker; the source asset remains immutable and shareable.
#[derive(Debug)]
pub struct MeshCutJob {
    pub owner: ComponentId,
    pub revision: u64,
    pub mesh: Arc<CpuMesh>,
    pub cutter: Solid,
    pub remove_below: f64,
    pub detailed_debris: Option<[f32; 3]>,
}

#[derive(Debug)]
enum WorkerJob {
    Cells(CutJob),
    Mesh(MeshCutJob),
}

#[derive(Debug)]
pub struct CutJob {
    pub owner: ComponentId,
    pub revision: u64,
    pub cells: Vec<(usize, Solid, Solid, [[f32; 4]; 4])>,
    pub render_cells: Vec<(usize, Solid, [[f32; 4]; 4])>,
    /// Cells per axis when the cells are a regular grid of unit cubes (index
    /// `(x * ny + y) * nz + z`): faces two live neighbours share are dropped
    /// from the batched draw mesh.
    pub grid: Option<[usize; 3]>,
    /// Per grid cell, whether it was intact (never cut) before this job:
    /// intact cells this job leaves uncut are drawn as `intact_blocks`.
    pub intact: Vec<bool>,
    pub min_volume: f64,
    pub detailed_debris: Option<[f32; 3]>,
}
#[derive(Debug)]
pub struct CutCell {
    pub index: usize,
    pub solid: Solid,
    pub mesh: CpuMesh,
}
#[derive(Debug)]
pub struct CutBatch {
    pub cells: Vec<CutCell>,
    pub debris: Vec<CpuMesh>,
    pub render_mesh: Option<CpuMesh>,
    pub min_volume: f64,
}
#[derive(Debug)]
pub struct CutResult {
    pub owner: ComponentId,
    pub revision: u64,
    pub result: Result<CutBatch, String>,
    pub elapsed: std::time::Duration,
}
#[derive(Debug)]
pub struct CsgSystem {
    sender: SyncSender<WorkerJob>,
    receiver: Receiver<CutResult>,
}
impl Default for CsgSystem {
    fn default() -> Self {
        let (sender, jobs) = mpsc::sync_channel::<WorkerJob>(8);
        let (results, receiver) = mpsc::sync_channel(8);
        std::thread::Builder::new()
            .name("mittens-csg".into())
            .spawn(move || {
                while let Ok(job) = jobs.recv() {
                    let (owner, revision) = match &job {
                        WorkerJob::Cells(job) => (job.owner, job.revision),
                        WorkerJob::Mesh(job) => (job.owner, job.revision),
                    };
                    let started = std::time::Instant::now();
                    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        use crate::engine::graphics::csg_mesh::Operation;
                        let job = match job {
                            WorkerJob::Cells(job) => job,
                            WorkerJob::Mesh(job) => {
                                let solid = Solid::from_mesh(&job.mesh)?;
                                let min_volume = solid.volume() * job.remove_below;
                                let identity = crate::utils::math::mat4_identity();
                                CutJob {
                                    owner: job.owner,
                                    revision: job.revision,
                                    cells: vec![(0, solid.clone(), job.cutter, identity)],
                                    render_cells: vec![(0, solid, identity)],
                                    grid: None,
                                    intact: Vec::new(),
                                    min_volume,
                                    detailed_debris: job.detailed_debris,
                                }
                            }
                        };
                        let mut cells = Vec::new();
                        let mut removed: Option<Solid> = None;
                        for (index, solid, cutter, to_owner) in job.cells {
                            let piece = solid.boolean(&cutter, Operation::Intersect)?;
                            if piece.empty() {
                                continue;
                            }
                            let remainder = solid.boolean(&cutter, Operation::Subtract)?;
                            let (remainder, piece) =
                                if job.min_volume > 0.0 && remainder.volume() < job.min_volume {
                                    (Solid::vacant(), solid)
                                } else {
                                    (remainder, piece)
                                };
                            let mesh = remainder.mesh();
                            cells.push(CutCell {
                                index,
                                solid: remainder,
                                mesh,
                            });
                            let piece = piece.transformed(to_owner);
                            removed = Some(match removed {
                                Some(previous) => previous.boolean(&piece, Operation::Union)?,
                                None => piece,
                            });
                        }
                        let mut debris = Vec::new();
                        if let Some(solid) = removed {
                            let scale = job.detailed_debris.unwrap_or([1.; 3]);
                            for fragment in solid.fragments_at_scale(scale)? {
                                if job.detailed_debris.is_some()
                                    && let Ok(shards) = fragment.fragments_at_scale(scale)
                                    && shards.len() > 1
                                {
                                    debris.extend(shards.iter().map(Solid::mesh));
                                } else {
                                    debris.push(fragment.mesh());
                                }
                            }
                        }
                        let render_mesh = (!cells.is_empty()).then(|| {
                            batch_render_mesh(job.render_cells, &cells, job.grid, &job.intact)
                        });
                        Ok(CutBatch {
                            cells,
                            debris,
                            render_mesh,
                            min_volume: job.min_volume,
                        })
                    }))
                    .unwrap_or_else(|_| {
                        Err("CSG backend panicked; previous geometry retained".into())
                    });
                    if results
                        .send(CutResult {
                            owner,
                            revision,
                            result,
                            elapsed: started.elapsed(),
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .expect("start CSG worker");
        Self { sender, receiver }
    }
}
/// Batch the surviving chunks for drawing without performing a whole-source
/// boolean. Spatial queries keep their individual precise cell meshes.
///
/// On a grid, intact cells are drawn as few large boxes (the blocks their
/// colliders use) and cut cells as their own meshes, and a face two live
/// cells share is left out: it lies inside the surface. A cut that opens one
/// side of a cell boundary crosses it and cuts the other side too, so a
/// shared face shows only once its neighbour is gone, and then the
/// neighbour isn't live.
fn batch_render_mesh(
    sources: Vec<(usize, Solid, [[f32; 4]; 4])>,
    changes: &[CutCell],
    grid: Option<[usize; 3]>,
    intact: &[bool],
) -> CpuMesh {
    let changes: std::collections::HashMap<_, _> = changes.iter().map(|c| (c.index, c)).collect();
    let cells: Vec<(usize, Solid, [[f32; 4]; 4])> = sources
        .into_iter()
        .map(|(index, old, model)| {
            let solid = changes.get(&index).map_or(old, |c| c.solid.clone());
            (index, solid, model)
        })
        .collect();
    let live: std::collections::HashSet<usize> = cells
        .iter()
        .filter(|(_, solid, _)| !solid.empty())
        .map(|(index, _, _)| *index)
        .collect();
    // Still intact after this cut: in a block, not drawn on its own.
    let whole: Vec<bool> = (0..intact.len())
        .map(|i| intact[i] && live.contains(&i) && !changes.contains_key(&i))
        .collect();
    let mut batch = Batch::default();
    for (index, solid, model) in &cells {
        if solid.empty() || whole.get(*index) == Some(&true) {
            continue;
        }
        let mesh = solid.mesh();
        let indices: Vec<u32> = match grid {
            Some(grid) => mesh
                .indices_u32
                .chunks_exact(3)
                .filter(|tri| {
                    let corners = [0, 1, 2].map(|k| mesh.vertices[tri[k] as usize].pos);
                    !shared_with_live_neighbour(grid, *index, corners, &live)
                })
                .flatten()
                .copied()
                .collect(),
            None => mesh.indices_u32,
        };
        batch.push(*model, mesh.vertices, indices);
    }
    if let Some(grid) = grid {
        let models: std::collections::HashMap<usize, [[f32; 4]; 4]> =
            cells.iter().map(|(index, _, model)| (*index, *model)).collect();
        for (lo, hi) in intact_blocks(grid, &whole) {
            if let Some(&model) = models.get(&grid_index(grid, lo)) {
                block_faces(&mut batch, model, grid, lo, hi, &live);
            }
        }
    }
    CpuMesh::new(batch.vertices, batch.indices)
}

/// Draw geometry gathered in the owner's frame.
#[derive(Default)]
struct Batch {
    vertices: Vec<crate::engine::graphics::mesh::CpuVertex>,
    indices: Vec<u32>,
}

impl Batch {
    /// Add a cell-frame mesh, carried into the owner's frame by `model`.
    fn push(
        &mut self,
        model: [[f32; 4]; 4],
        vertices: Vec<crate::engine::graphics::mesh::CpuVertex>,
        indices: Vec<u32>,
    ) {
        use crate::utils::math::{mat4_inverse, mat4_mul_vec4, vec3_normalize};
        let inverse = mat4_inverse(model).expect("valid retained grid frame");
        let base = self.vertices.len() as u32;
        self.vertices.extend(vertices.into_iter().map(|mut v| {
            let p = mat4_mul_vec4(model, [v.pos[0], v.pos[1], v.pos[2], 1.]);
            v.pos = [p[0], p[1], p[2]];
            v.normal = vec3_normalize(std::array::from_fn(|i| {
                (0..3).map(|j| inverse[i][j] * v.normal[j]).sum()
            }));
            v
        }));
        self.indices.extend(indices.into_iter().map(|i| base + i));
    }
}

fn grid_index(grid: [usize; 3], key: [usize; 3]) -> usize {
    (key[0] * grid[1] + key[1]) * grid[2] + key[2]
}

/// The outside of an intact block [lo, hi], in the frame of its `lo` cell
/// (`model`; the grid's cells are equal, so the block spans -0.5 to
/// hi - lo + 0.5 there). A face whose every neighbour across is live is
/// inside the surface and left out; one with none is one quad; a face with
/// some live neighbours keeps a cell-sized quad wherever its neighbour isn't.
fn block_faces(
    batch: &mut Batch,
    model: [[f32; 4]; 4],
    grid: [usize; 3],
    lo: [usize; 3],
    hi: [usize; 3],
    live: &std::collections::HashSet<usize>,
) {
    use crate::engine::graphics::mesh::CpuVertex;
    for axis in 0..3 {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        for side in [-1i64, 1] {
            let across = if side < 0 { lo[axis] as i64 - 1 } else { hi[axis] as i64 + 1 };
            let open_at = |a: usize, b: usize| {
                if across < 0 || across >= grid[axis] as i64 {
                    return true;
                }
                let mut key = [0; 3];
                key[axis] = across as usize;
                key[u] = a;
                key[v] = b;
                !live.contains(&grid_index(grid, key))
            };
            let patches: Vec<(usize, usize)> = (lo[u]..=hi[u])
                .flat_map(|a| (lo[v]..=hi[v]).map(move |b| (a, b)))
                .filter(|&(a, b)| open_at(a, b))
                .collect();
            if patches.is_empty() {
                continue;
            }
            let all = patches.len() == (hi[u] - lo[u] + 1) * (hi[v] - lo[v] + 1);
            let rects: Vec<[usize; 4]> = if all {
                vec![[lo[u], hi[u], lo[v], hi[v]]]
            } else {
                patches.iter().map(|&(a, b)| [a, a, b, b]).collect()
            };
            let plane = if side < 0 { -0.5 } else { (hi[axis] - lo[axis]) as f32 + 0.5 };
            let mut normal = [0.0; 3];
            normal[axis] = side as f32;
            for [a0, a1, b0, b1] in rects {
                let u0 = a0 as f32 - lo[u] as f32 - 0.5;
                let u1 = a1 as f32 - lo[u] as f32 + 0.5;
                let v0 = b0 as f32 - lo[v] as f32 - 0.5;
                let v1 = b1 as f32 - lo[v] as f32 + 0.5;
                // Counter-clockwise seen from outside: u x v is +axis.
                let mut corners = [[u0, v0], [u1, v0], [u1, v1], [u0, v1]];
                if side < 0 {
                    corners.reverse();
                }
                let vertices = corners
                    .map(|[cu, cv]| {
                        let mut pos = [0.0; 3];
                        pos[axis] = plane;
                        pos[u] = cu;
                        pos[v] = cv;
                        // The cells' own planar mapping, continued across the block.
                        let uv = [pos[u] + 0.5, 0.5 - pos[v]];
                        CpuVertex { pos, normal, uv }
                    })
                    .to_vec();
                batch.push(model, vertices, vec![0, 1, 2, 0, 2, 3]);
            }
        }
    }
}

/// Inclusive [lo, hi] cell ranges covering every `whole` cell of a grid
/// exactly once, each grown as far as it goes along z, then y, then x: the
/// few large boxes an undamaged stretch is drawn and collides as.
pub(crate) fn intact_blocks(grid: [usize; 3], whole: &[bool]) -> Vec<([usize; 3], [usize; 3])> {
    let [nx, ny, nz] = grid;
    if whole.len() != nx * ny * nz {
        return Vec::new();
    }
    let index = |x: usize, y: usize, z: usize| grid_index(grid, [x, y, z]);
    let mut taken = vec![false; whole.len()];
    let mut blocks = Vec::new();
    for x in 0..nx {
        for y in 0..ny {
            for z in 0..nz {
                let free = |taken: &[bool], x, y, z| {
                    whole[index(x, y, z)] && !taken[index(x, y, z)]
                };
                if !free(&taken, x, y, z) {
                    continue;
                }
                let mut z1 = z;
                while z1 + 1 < nz && free(&taken, x, y, z1 + 1) {
                    z1 += 1;
                }
                let mut y1 = y;
                while y1 + 1 < ny && (z..=z1).all(|zz| free(&taken, x, y1 + 1, zz)) {
                    y1 += 1;
                }
                let mut x1 = x;
                while x1 + 1 < nx
                    && (y..=y1).all(|yy| (z..=z1).all(|zz| free(&taken, x1 + 1, yy, zz)))
                {
                    x1 += 1;
                }
                for bx in x..=x1 {
                    for by in y..=y1 {
                        for bz in z..=z1 {
                            taken[index(bx, by, bz)] = true;
                        }
                    }
                }
                blocks.push(([x, y, z], [x1, y1, z1]));
            }
        }
    }
    blocks
}

/// How close (in a cell's unit frame) a triangle's corners must be to a
/// cell face to lie on it.
const FACE_EPSILON: f32 = 1e-4;

/// Whether a triangle of grid cell `index` (corners in the cell's unit frame,
/// faces at ±0.5) lies on a face the cell shares with a live neighbour.
fn shared_with_live_neighbour(
    grid: [usize; 3],
    index: usize,
    corners: [[f32; 3]; 3],
    live: &std::collections::HashSet<usize>,
) -> bool {
    let key = [index / (grid[1] * grid[2]), (index / grid[2]) % grid[1], index % grid[2]];
    for axis in 0..3 {
        for side in [-1i64, 1] {
            let plane = 0.5 * side as f32;
            if !corners.iter().all(|p| (p[axis] - plane).abs() < FACE_EPSILON) {
                continue;
            }
            let next = key[axis] as i64 + side;
            if next < 0 || next >= grid[axis] as i64 {
                return false;
            }
            let mut neighbour = key;
            neighbour[axis] = next as usize;
            return live.contains(&grid_index(grid, neighbour));
        }
    }
    false
}
impl CsgSystem {
    pub fn submit(&self, job: CutJob) -> Result<(), CutJob> {
        self.sender
            .try_send(WorkerJob::Cells(job))
            .map_err(|e| match e {
                TrySendError::Full(WorkerJob::Cells(job))
                | TrySendError::Disconnected(WorkerJob::Cells(job)) => job,
                _ => unreachable!("try_send returns the submitted job variant"),
            })
    }
    /// Submit a small rigid mesh/chunk for subtraction with authored UVs. The
    /// returned cell's Solid can be retained for later cuts via `submit`.
    /// Rejected imports return an error result; no render/collision state is
    /// changed here. As with cell jobs, the caller owns publication/rollback.
    pub fn submit_mesh(&self, job: MeshCutJob) -> Result<(), MeshCutJob> {
        self.sender
            .try_send(WorkerJob::Mesh(job))
            .map_err(|e| match e {
                TrySendError::Full(WorkerJob::Mesh(job))
                | TrySendError::Disconnected(WorkerJob::Mesh(job)) => job,
                _ => unreachable!("try_send returns the submitted job variant"),
            })
    }
    pub fn poll(&self) -> Option<CutResult> {
        self.receiver.try_recv().ok()
    }
}

#[cfg(test)]
#[path = "csg_system_tests.rs"]
mod tests;
