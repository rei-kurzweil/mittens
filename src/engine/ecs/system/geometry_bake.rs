use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, mpsc};

use crate::engine::ecs::component::{
    CollidableComponent, ColorComponent, RenderableComponent, TextureComponent,
    TextureFilteringComponent, TransformComponent, ZoneComponent,
};
use crate::engine::ecs::{CommandQueue, ComponentId, EventSignal, SignalEmitter, World};
use crate::engine::graphics::box_shell::{BoxShell, BoxVolume, Opening, Surface};
use crate::engine::graphics::primitives::{CpuMeshHandle, MaterialHandle};
use crate::engine::graphics::{CpuMesh, MeshUploader, RenderAssets, VisualWorld};

use super::SystemWorld;

pub(crate) struct SurfaceBinding {
    pub name: String,
    pub material: Option<ComponentId>,
    pub texture: Option<String>,
    pub color: [f32; 4],
    pub shape: Surface,
}

enum Pass {
    Shell {
        boxes: Vec<BoxVolume>,
        openings: Vec<Opening>,
        surfaces: Vec<Surface>,
    },
    VertexAo {
        shell: Arc<BoxShell>,
        width: f64,
    },
}

struct Job {
    owner: ComponentId,
    revision: u64,
    pass: Pass,
}

type RenderMeshes = Vec<(usize, CpuMesh)>;

enum Output {
    Shell(Arc<BoxShell>, RenderMeshes),
    VertexAo(RenderMeshes),
}

struct Finished {
    owner: ComponentId,
    revision: u64,
    result: Result<Output, String>,
}

struct Worker {
    jobs: mpsc::SyncSender<Job>,
    finished: mpsc::Receiver<Finished>,
}

impl Worker {
    fn start() -> Result<Self, String> {
        let (jobs, pending) = mpsc::sync_channel::<Job>(8);
        let (done, finished) = mpsc::channel();
        std::thread::Builder::new()
            .name("mittens-geometry-bake".into())
            .spawn(move || {
                while let Ok(Job {
                    owner,
                    revision,
                    pass,
                }) = pending.recv()
                {
                    let result = match pass {
                        Pass::Shell {
                            boxes,
                            openings,
                            surfaces,
                        } => BoxShell::build(&boxes, &openings, surfaces).and_then(|shell| {
                            let meshes = shell.meshes(None)?;
                            Ok(Output::Shell(Arc::new(shell), meshes))
                        }),
                        Pass::VertexAo { shell, width } => {
                            shell.meshes(Some(width)).map(Output::VertexAo)
                        }
                    };
                    if done
                        .send(Finished {
                            owner,
                            revision,
                            result,
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .map_err(|err| format!("starting geometry bake worker: {err}"))?;
        Ok(Self { jobs, finished })
    }
}

struct Group {
    root: ComponentId,
    draw: ComponentId,
    mesh: CpuMeshHandle,
}

struct BuiltShell {
    root: ComponentId,
    shell: Arc<BoxShell>,
    bindings: Vec<SurfaceBinding>,
    groups: BTreeMap<usize, Group>,
}

#[derive(Default)]
struct Owner {
    revision: u64,
    pending_shell: Option<Vec<SurfaceBinding>>,
    built: Option<BuiltShell>,
}

pub(crate) struct GeometryBakes {
    worker: Worker,
    revision: u64,
    owners: HashMap<ComponentId, Owner>,
    retired: Vec<CpuMeshHandle>,
}

impl GeometryBakes {
    pub fn new() -> Result<Self, String> {
        Ok(Self {
            worker: Worker::start()?,
            revision: 0,
            owners: HashMap::new(),
            retired: Vec::new(),
        })
    }

    fn submit(&mut self, owner: ComponentId, pass: Pass) -> Result<u64, String> {
        let revision = self
            .revision
            .checked_add(1)
            .ok_or("geometry bake revision exhausted")?;
        self.worker
            .jobs
            .try_send(Job {
                owner,
                revision,
                pass,
            })
            .map_err(|err| match err {
                mpsc::TrySendError::Full(_) => "geometry bake queue is full",
                mpsc::TrySendError::Disconnected(_) => "geometry bake worker is unavailable",
            })?;
        self.revision = revision;
        Ok(revision)
    }

    pub fn box_shell(
        &mut self,
        owner: ComponentId,
        boxes: Vec<BoxVolume>,
        openings: Vec<Opening>,
        bindings: Vec<SurfaceBinding>,
    ) -> Result<(), String> {
        let surfaces = bindings.iter().map(|binding| binding.shape).collect();
        let revision = self.submit(
            owner,
            Pass::Shell {
                boxes,
                openings,
                surfaces,
            },
        )?;
        let state = self.owners.entry(owner).or_default();
        state.revision = revision;
        state.pending_shell = Some(bindings);
        Ok(())
    }

    pub fn vertex_ao(&mut self, owner: ComponentId, width: f64) -> Result<(), String> {
        let shell = self
            .owners
            .get(&owner)
            .filter(|state| state.pending_shell.is_none())
            .and_then(|state| state.built.as_ref())
            .ok_or("vertex AO requires a completed box shell")?
            .shell
            .clone();
        if !shell.supports_ao() {
            return Err("all exposed surfaces must reserve uv_x for vertex AO".into());
        }
        let revision = self.submit(owner, Pass::VertexAo { shell, width })?;
        self.owners.get_mut(&owner).unwrap().revision = revision;
        Ok(())
    }

    pub fn publish(
        &mut self,
        systems: &mut SystemWorld,
        world: &mut World,
        visuals: &mut VisualWorld,
        assets: &mut RenderAssets,
        queue: &mut CommandQueue,
    ) {
        self.owners.retain(|&id, state| {
            let live = world.get_component_record(id).is_some();
            if !live {
                if let Some(built) = &state.built {
                    self.retired
                        .extend(built.groups.values().map(|group| group.mesh));
                }
            }
            live
        });

        while let Ok(finished) = self.worker.finished.try_recv() {
            let Some(state) = self.owners.get_mut(&finished.owner) else {
                continue;
            };
            if finished.revision != state.revision {
                continue;
            }
            let result = finished.result.and_then(|output| match output {
                Output::Shell(shell, meshes) => {
                    let bindings = state
                        .pending_shell
                        .take()
                        .expect("shell bindings for current job");
                    validate_materials(world, &bindings)?;
                    let built = make_shell(
                        world,
                        assets,
                        queue,
                        finished.owner,
                        shell,
                        bindings,
                        meshes,
                    );
                    if let Some(old) = state.built.replace(built) {
                        systems.remove_subtree_immediate(world, visuals, old.root);
                        self.retired
                            .extend(old.groups.into_values().map(|group| group.mesh));
                    }
                    Ok("BoxShellReady")
                }
                Output::VertexAo(meshes) => {
                    let built = state.built.as_mut().expect("shell for current AO job");
                    validate_materials(world, &built.bindings)?;
                    if built
                        .groups
                        .values()
                        .any(|group| world.get_component_record(group.root).is_none())
                    {
                        return Err("a shell surface was removed during the vertex AO bake".into());
                    }
                    for (surface, mesh) in meshes {
                        let group = built
                            .groups
                            .get_mut(&surface)
                            .expect("same surface groups after vertex AO");
                        let (draw, mesh) = add_mesh(
                            world,
                            assets,
                            queue,
                            group.root,
                            &built.bindings[surface],
                            mesh,
                        );
                        systems.remove_subtree_immediate(world, visuals, group.draw);
                        self.retired.push(group.mesh);
                        group.draw = draw;
                        group.mesh = mesh;
                    }
                    Ok("VertexAoReady")
                }
            });
            let name = match result {
                Ok(name) => name.to_string(),
                Err(error) => {
                    state.pending_shell = None;
                    eprintln!("[Geometry] {error}");
                    format!("GeometryBakeFailed: {error}")
                }
            };
            queue.push_event(
                finished.owner,
                EventSignal::DataEvent {
                    name,
                    payload: None,
                },
            );
        }
    }

    pub fn release_retired(&mut self, assets: &mut RenderAssets, uploader: &mut dyn MeshUploader) {
        for mesh in self.retired.drain(..) {
            assets.release_transient_mesh(uploader, mesh);
        }
    }
}

fn validate_materials(world: &World, bindings: &[SurfaceBinding]) -> Result<(), String> {
    if bindings
        .iter()
        .filter_map(|binding| binding.material)
        .any(|id| world.get_component_record(id).is_none())
    {
        return Err("a surface material was removed during the geometry bake".into());
    }
    if bindings
        .iter()
        .filter_map(|binding| binding.material)
        .any(|id| !world.children_of(id).is_empty())
    {
        return Err("geometry bake surface materials must be shareable leaves".into());
    }
    Ok(())
}

fn make_shell(
    world: &mut World,
    assets: &mut RenderAssets,
    queue: &mut CommandQueue,
    owner: ComponentId,
    shell: Arc<BoxShell>,
    bindings: Vec<SurfaceBinding>,
    meshes: RenderMeshes,
) -> BuiltShell {
    let root = world.add_component(TransformComponent::new());
    world
        .add_child(owner, root)
        .expect("new shell root under live owner");
    // Keep an unattached authored material alive across renderable replacement.
    for material in bindings.iter().filter_map(|binding| binding.material) {
        if world.parents_of(material).next().is_none() {
            world
                .add_child(owner, material)
                .expect("material under live shell owner");
        }
    }
    let mut groups = BTreeMap::new();
    for (id, mesh) in meshes {
        let binding = &bindings[id];
        let surface =
            world.add_component_boxed_named(&binding.name, Box::new(TransformComponent::new()));
        world
            .add_child(root, surface)
            .expect("new surface under shell root");
        let (draw, mesh) = add_mesh(world, assets, queue, surface, binding, mesh);
        groups.insert(
            id,
            Group {
                root: surface,
                draw,
                mesh,
            },
        );
    }
    for (center, half) in shell.collision_panels() {
        let panel = world.add_component(
            TransformComponent::new().with_position(center[0], center[1], center[2]),
        );
        let zone = world.add_component(ZoneComponent::cube(half));
        let collider =
            world.add_component(CollidableComponent::static_().with_friction(0.85).unwrap());
        world
            .add_child(root, panel)
            .expect("new collision panel under shell root");
        world.add_child(panel, zone).expect("zone under its panel");
        world
            .add_child(zone, collider)
            .expect("collider under its zone");
    }
    world.init_component_tree(root, queue);
    BuiltShell {
        root,
        shell,
        bindings,
        groups,
    }
}

fn add_mesh(
    world: &mut World,
    assets: &mut RenderAssets,
    queue: &mut CommandQueue,
    parent: ComponentId,
    binding: &SurfaceBinding,
    mesh: CpuMesh,
) -> (ComponentId, CpuMeshHandle) {
    let mesh = assets.register_transient_mesh(mesh);
    let draw = world.add_component(RenderableComponent::from_cpu_mesh_handle(
        mesh,
        MaterialHandle::TOON_MESH,
    ));
    world
        .add_child(parent, draw)
        .expect("new renderable under surface");
    let [r, g, b, a] = binding.color;
    let color = world.add_component(ColorComponent::rgba(r, g, b, a));
    world
        .add_child(draw, color)
        .expect("color under renderable");
    if let Some(material) = binding.material {
        world
            .add_child(draw, material)
            .expect("shared material under renderable");
    }
    if let Some(texture) = &binding.texture {
        let texture = world.add_component(TextureComponent::new(texture.as_str()));
        let filter = world.add_component(TextureFilteringComponent::linear());
        world
            .add_child(draw, texture)
            .expect("texture under renderable");
        world
            .add_child(draw, filter)
            .expect("filter under renderable");
    }
    world.init_component_tree(draw, queue);
    (draw, mesh)
}
