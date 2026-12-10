use super::*;
use crate::engine::{
    ecs::{World, component::TransformComponent},
    graphics::csg_mesh::Operation,
};
use crate::utils::math::mat4_identity;

fn wait(system: &CsgSystem) -> CutResult {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        if let Some(result) = system.poll() {
            return result;
        }
        assert!(std::time::Instant::now() < deadline, "CSG worker timed out");
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[test]
fn high_destruction_detail_partitions_the_offcut_without_adding_volume() {
    let system = CsgSystem::default();
    let mut world = World::default();
    let owner = world.add_component(TransformComponent::new());
    let solid = Solid::box_between([-1.; 3], [1.; 3]);
    let cutter = Solid::box_between([0., -2., -2.], [2.; 3]);
    system.submit_mesh(MeshCutJob {
        owner,
        revision: 1,
        mesh: Arc::new(solid.mesh()),
        cutter,
        remove_below: 0.,
        detailed_debris: Some([1.; 3]),
    }).unwrap();
    let cut = wait(&system).result.unwrap();
    assert_eq!(cut.debris.len(), 9);
    let volume: f64 = cut.debris.iter().map(|mesh| Solid::from_mesh(mesh).unwrap().volume()).sum();
    assert!((volume + cut.cells[0].solid.volume() - solid.volume()).abs() < 1e-4);
}

#[test]
fn worker_imports_rigid_mesh_cuts_and_retains_solid_for_repeated_damage() {
    let system = CsgSystem::default();
    let mut world = World::default();
    let owner = world.add_component(TransformComponent::new());
    let other = world.add_component(TransformComponent::new());
    let solid = Solid::box_between([0., 0., 0.], [2., 1., 1.])
        .boolean(
            &Solid::box_between([0., 0., 0.], [1., 2., 1.]),
            Operation::Union,
        )
        .unwrap();
    let source = Arc::new(solid.mesh());
    let positions: Vec<_> = source.vertices.iter().map(|v| v.pos).collect();
    let cutter = Solid::box_between([0.2, 0.2, -0.1], [0.6, 0.6, 1.1]);
    system
        .submit_mesh(MeshCutJob {
            owner,
            revision: 7,
            mesh: source.clone(),
            remove_below: 0.0,
            detailed_debris: None,
            cutter: cutter.clone(),
        })
        .unwrap();
    let result = wait(&system);
    assert_eq!((result.owner, result.revision), (owner, 7));
    let batch = result.result.unwrap();
    assert_eq!(batch.cells.len(), 1);
    let cell = &batch.cells[0];
    assert!((cell.solid.volume() - 2.84).abs() < 1e-6);
    assert!(Solid::from_mesh(&cell.mesh).is_ok());
    assert!(Solid::from_mesh(batch.render_mesh.as_ref().unwrap()).is_ok());
    let removed: f64 = batch
        .debris
        .iter()
        .map(|mesh| Solid::from_mesh(mesh).unwrap().volume())
        .sum();
    assert!((removed - 0.16).abs() < 1e-6);
    system
        .submit(CutJob {
            owner,
            revision: 8,
            cells: vec![(0, cell.solid.clone(), cutter, mat4_identity())],
            render_cells: vec![(0, cell.solid.clone(), mat4_identity())],
            grid: None,
            intact: Vec::new(),
            min_volume: 0.0,
            detailed_debris: None,
        })
        .unwrap();
    let repeated = wait(&system);
    assert_eq!(repeated.revision, 8);
    let repeated = repeated.result.unwrap();
    // The kernel can return a numerically tiny boundary intersection. The
    // retained volume must stay unchanged and no meaningful debris may appear.
    assert!(
        repeated
            .cells
            .iter()
            .all(|cell| (cell.solid.volume() - 2.84).abs() < 1e-6)
    );
    let repeated_removed: f64 = repeated
        .debris
        .iter()
        .map(|mesh| Solid::from_mesh(mesh).unwrap().volume())
        .sum();
    assert!(repeated_removed.abs() < 1e-8);

    // Another instance uses the immutable source, not the first instance's cut.
    system
        .submit_mesh(MeshCutJob {
            owner: other,
            revision: 1,
            mesh: source.clone(),
            remove_below: 0.0,
            detailed_debris: None,
            cutter: Solid::box_between([0.2, 0.2, -0.1], [0.6, 0.6, 1.1]),
        })
        .unwrap();
    let other_result = wait(&system);
    assert_eq!(other_result.owner, other);
    assert!((other_result.result.unwrap().cells[0].solid.volume() - 2.84).abs() < 1e-6);
    assert_eq!(
        positions,
        source.vertices.iter().map(|v| v.pos).collect::<Vec<_>>()
    );
    eprintln!("rigid-mesh import/cut worker time: {:?}", result.elapsed);
}

#[test]
fn worker_rejects_open_mesh_then_continues_with_valid_jobs() {
    let system = CsgSystem::default();
    let owner = ComponentId::default();
    let solid = Solid::box_between([-0.5; 3], [0.5; 3]);
    let mut open = solid.mesh();
    open.indices_u32.truncate(open.indices_u32.len() - 3);
    system
        .submit_mesh(MeshCutJob {
            owner,
            revision: 1,
            mesh: Arc::new(open),
            remove_below: 0.0,
            detailed_debris: None,
            cutter: solid.clone(),
        })
        .unwrap();
    let result = wait(&system);
    assert_eq!(result.revision, 1);
    assert!(result.result.unwrap_err().contains("open boundary"));
    system
        .submit_mesh(MeshCutJob {
            owner,
            revision: 2,
            mesh: Arc::new(solid.mesh()),
            remove_below: 0.0,
            detailed_debris: None,
            cutter: solid,
        })
        .unwrap();
    let result = wait(&system);
    assert_eq!(result.revision, 2);
    let batch = result.result.unwrap();
    assert!(batch.cells[0].solid.empty());
    assert!(batch.render_mesh.unwrap().vertices.is_empty());
}

fn unit_cell_at(x: f32) -> (Solid, [[f32; 4]; 4]) {
    let mut model = mat4_identity();
    model[3][0] = x;
    (Solid::box_between([-0.5; 3], [0.5; 3]), model)
}

#[test]
fn intact_neighbours_draw_as_one_box() {
    let (a, a_model) = unit_cell_at(0.0);
    let (b, b_model) = unit_cell_at(1.0);
    let mesh = batch_render_mesh(
        vec![(0, a, a_model), (1, b, b_model)],
        &[],
        Some([2, 1, 1]),
        &[true, true],
    );
    assert_eq!(mesh.indices_u32.len(), 6 * 2 * 3, "one box: six quads");
    let on_boundary = |i: &u32| (mesh.vertices[*i as usize].pos[0] - 0.5).abs() < 1e-5;
    assert!(
        mesh.indices_u32.chunks_exact(3).all(|tri| !tri.iter().all(on_boundary)),
        "nothing on the inner boundary at x = 0.5"
    );
}

#[test]
fn cut_neighbours_drop_the_face_they_share() {
    let (a, a_model) = unit_cell_at(0.0);
    let (b, b_model) = unit_cell_at(1.0);
    let whole = |solid: &Solid| solid.mesh().indices_u32.len();
    let full = whole(&a) + whole(&b);
    // Neither intact (both cut before): each draws its own mesh.
    let mesh = batch_render_mesh(
        vec![(0, a, a_model), (1, b, b_model)],
        &[],
        Some([2, 1, 1]),
        &[false, false],
    );
    assert!(mesh.indices_u32.len() < full);
    let on_boundary = |i: &u32| (mesh.vertices[*i as usize].pos[0] - 0.5).abs() < 1e-5;
    let inner = mesh.indices_u32.chunks_exact(3).filter(|tri| tri.iter().all(on_boundary));
    assert_eq!(inner.count(), 0);
}

#[test]
fn intact_blocks_cover_every_whole_cell_once() {
    // 3 x 1 x 3 with the centre gone.
    let mut whole = vec![true; 9];
    whole[grid_index([3, 1, 3], [1, 0, 1])] = false;
    let blocks = intact_blocks([3, 1, 3], &whole);
    let mut covered = vec![0; 9];
    for (lo, hi) in &blocks {
        for x in lo[0]..=hi[0] {
            for z in lo[2]..=hi[2] {
                covered[grid_index([3, 1, 3], [x, 0, z])] += 1;
            }
        }
    }
    for i in 0..9 {
        assert_eq!(covered[i], usize::from(whole[i]));
    }
    assert!(blocks.len() <= 4);
}

#[test]
fn cull_only_the_chunks_below_the_remaining_volume_limit() {
    let system = CsgSystem::default();
    let (a, a_model) = unit_cell_at(0.0);
    let (b, b_model) = unit_cell_at(1.0);
    let cutter = Solid::box_between([-0.6, -0.6, -0.6], [-0.1, 0.6, 0.6]);
    system
        .submit(CutJob {
            owner: ComponentId::default(),
            revision: 1,
            cells: vec![(0, a.clone(), cutter, a_model)],
            render_cells: vec![(0, a, a_model), (1, b, b_model)],
            grid: Some([2, 1, 1]),
            intact: vec![true, true],
            min_volume: 0.67,
            detailed_debris: None,
        })
        .unwrap();
    let batch = wait(&system).result.unwrap();
    assert_eq!(batch.cells.len(), 1);
    assert!(batch.cells[0].solid.empty());
    assert!(batch.cells[0].mesh.vertices.is_empty());
    let remaining = Solid::from_mesh(&batch.render_mesh.unwrap()).unwrap();
    assert!((remaining.volume() - 1.0).abs() < 1e-6);
    let debris_volume: f64 = batch
        .debris
        .iter()
        .map(|mesh| Solid::from_mesh(mesh).unwrap().volume())
        .sum();
    assert!((debris_volume - 1.0).abs() < 1e-6);
}
