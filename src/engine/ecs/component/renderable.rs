use crate::engine::ecs::ComponentId;
use crate::engine::ecs::component::Component;
use crate::engine::ecs::component::ce_helpers::{array, b, ce, ce_call, num, s};
use crate::engine::graphics::mesh::MeshFactory;
use crate::engine::graphics::primitives::{
    CpuMeshHandle, InstanceHandle, MaterialHandle, Renderable,
};
use crate::engine::graphics::render_assets::RenderAssets;

#[derive(Debug, Clone, PartialEq)]
pub enum AuthoredRenderableShape {
    Builtin(&'static str),
    Polygon {
        mesh_key: String,
        points: Vec<[f32; 2]>,
    },
    Cone {
        segments: u32,
    },
    Icosahedron {
        tessellations: u32,
        sphericalness: f32,
    },
    PartialAnnulus2d {
        inner_radius: f32,
        outer_radius: f32,
        start_angle_radians: f32,
        sweep_angle_radians: f32,
        segments: u32,
    },
    Torus {
        radius: f32,
        tube_radius: f32,
        segments: u32,
        sides: u32,
    },
    PartialTorus {
        radius: f32,
        tube_radius: f32,
        start: f32,
        sweep: f32,
        segments: u32,
        sides: u32,
    },
    Cylinder {
        radius: f32,
        height: f32,
        sides: u32,
    },
    PerforatedTube(crate::engine::graphics::csg_mesh::PerforatedTube),
    CapsuleY {
        radius: f32,
        half_segment: f32,
    },
    Lathe {
        profile: Vec<[f32; 2]>,
        segments: u32,
    },
    Grid {
        cells_x: u32,
        cells_z: u32,
    },
    Helix {
        inner: f32,
        outer: f32,
        height: f32,
        start: f32,
        sweep: f32,
        segments: u32,
        wall_height: f32,
    },
    HelixTube {
        radius: f32,
        tube_radius: f32,
        height: f32,
        start: f32,
        sweep: f32,
        segments: u32,
        sides: u32,
        inward: bool,
    },
    Star {
        points: u32,
        inner_radius_fraction: f32,
        outer_bevel_segments: u32,
        inner_bevel_segments: u32,
    },
    Heart {
        segments: u32,
    },
    WireframeBox {
        thickness: f32,
    },
    WireframeSquare {
        thickness: f32,
    },
    WireframeSphere {
        latitude_segments: u32,
        longitude_segments: u32,
        thickness: f32,
    },
    WireframeIcosahedron {
        tessellations: u32,
        sphericalness: f32,
        thickness: f32,
    },
}

/// Renderable component.
#[derive(Debug, Clone)]
pub struct RenderableComponent {
    pub renderable: Renderable,
    pub authored_shape: Option<AuthoredRenderableShape>,

    /// VisualWorld instance handle created for this renderable.
    pub handle: Option<InstanceHandle>,

    /// Imported geometry resolves scene material declarations through its GLTF owner.
    pub(crate) material_scope: Option<ComponentId>,

    component: Option<ComponentId>,
}

impl RenderableComponent {
    pub fn new(renderable: Renderable) -> Self {
        Self {
            renderable,
            authored_shape: None,
            handle: None,
            material_scope: None,
            component: None,
        }
    }

    pub fn from_cpu_mesh_handle(h: CpuMeshHandle, material: MaterialHandle) -> Self {
        Self::new(Renderable::new(h, material))
    }

    /// Named authored, filled polygon in the XY plane.
    pub fn polygon(
        render_assets: &mut RenderAssets,
        mesh_key: impl Into<String>,
        points: Vec<[f32; 2]>,
    ) -> Result<Self, String> {
        let mesh_key = mesh_key.into();
        let handle = render_assets.polygon_mesh(&mesh_key, &points)?;
        let points = render_assets
            .polygon_mesh_points(&mesh_key)
            .expect("polygon_mesh registered the key")
            .to_vec();
        let mut component = Self::new(Renderable::new(handle, MaterialHandle::TOON_MESH));
        component.authored_shape = Some(AuthoredRenderableShape::Polygon { mesh_key, points });
        Ok(component)
    }

    pub fn get_handle(&self) -> Option<InstanceHandle> {
        self.handle
    }

    /// Predefined renderable: 2D triangle (shared built-in mesh handle).
    pub fn triangle() -> Self {
        let mut s =
            Self::from_cpu_mesh_handle(CpuMeshHandle::TRIANGLE_2D, MaterialHandle::TOON_MESH);
        s.authored_shape = Some(AuthoredRenderableShape::Builtin("triangle"));
        s
    }

    /// Predefined renderable: 2D triangle (unique CPU mesh registered into `render_assets`).
    pub fn triangle_dynamic(render_assets: &mut RenderAssets) -> Self {
        let h = render_assets.register_mesh(MeshFactory::triangle_2d());
        Self::new(
            Renderable::new(h, MaterialHandle::TOON_MESH)
                .with_base_mesh(CpuMeshHandle::TRIANGLE_2D),
        )
    }

    /// Predefined renderable: 2D square/quad (shared built-in mesh handle).
    pub fn square() -> Self {
        let mut s = Self::from_cpu_mesh_handle(CpuMeshHandle::QUAD_2D, MaterialHandle::TOON_MESH);
        s.authored_shape = Some(AuthoredRenderableShape::Builtin("square"));
        s
    }

    /// Predefined renderable: 2D plane/quad (alias of `square`).
    pub fn plane() -> Self {
        Self::square()
    }

    /// Predefined renderable: 2D square/quad (unique CPU mesh registered into `render_assets`).
    pub fn square_dynamic(render_assets: &mut RenderAssets) -> Self {
        let h = render_assets.register_mesh(MeshFactory::quad_2d());
        Self::new(
            Renderable::new(h, MaterialHandle::TOON_MESH).with_base_mesh(CpuMeshHandle::QUAD_2D),
        )
    }

    /// Predefined renderable: cube primitive (shared built-in mesh handle).
    pub fn cube() -> Self {
        let mut s = Self::from_cpu_mesh_handle(CpuMeshHandle::CUBE, MaterialHandle::TOON_MESH);
        s.authored_shape = Some(AuthoredRenderableShape::Builtin("cube"));
        s
    }

    /// Predefined renderable: cube primitive (unique CPU mesh registered into `render_assets`).
    pub fn cube_dynamic(render_assets: &mut RenderAssets) -> Self {
        let h = render_assets.register_mesh(MeshFactory::cube());
        Self::new(Renderable::new(h, MaterialHandle::TOON_MESH).with_base_mesh(CpuMeshHandle::CUBE))
    }

    /// Unit wireframe box with twelve solid edges of configurable relative thickness.
    pub fn wireframe_box(render_assets: &mut RenderAssets, thickness: f32) -> Self {
        let thickness = thickness.clamp(1.0e-4, 1.0);
        let handle = render_assets.wireframe_box_mesh(thickness);
        let mut component = Self::new(
            Renderable::new(handle, MaterialHandle::TOON_MESH).with_base_mesh(CpuMeshHandle::CUBE),
        );
        component.authored_shape = Some(AuthoredRenderableShape::WireframeBox { thickness });
        component
    }

    /// Unit wireframe square in the XY plane with configurable relative edge thickness.
    pub fn wireframe_square(render_assets: &mut RenderAssets, thickness: f32) -> Self {
        let thickness = thickness.clamp(1.0e-4, 0.5);
        let handle = render_assets.wireframe_square_mesh(thickness);
        let mut component = Self::new(
            Renderable::new(handle, MaterialHandle::TOON_MESH)
                .with_base_mesh(CpuMeshHandle::QUAD_2D),
        );
        component.authored_shape = Some(AuthoredRenderableShape::WireframeSquare { thickness });
        component
    }

    pub fn wireframe_sphere(
        render_assets: &mut RenderAssets,
        latitude_segments: u32,
        longitude_segments: u32,
        thickness: f32,
    ) -> Self {
        let latitude_segments = latitude_segments.max(2);
        let longitude_segments = longitude_segments.max(3);
        let thickness = thickness.clamp(1.0e-4, 0.5);
        let handle =
            render_assets.wireframe_sphere_mesh(latitude_segments, longitude_segments, thickness);
        let mut component = Self::new(Renderable::new(handle, MaterialHandle::TOON_MESH));
        component.authored_shape = Some(AuthoredRenderableShape::WireframeSphere {
            latitude_segments,
            longitude_segments,
            thickness,
        });
        component
    }

    pub fn wireframe_icosahedron(
        render_assets: &mut RenderAssets,
        tessellations: u32,
        sphericalness: f32,
        thickness: f32,
    ) -> Self {
        let sphericalness = sphericalness.clamp(0.0, 1.0);
        let thickness = thickness.clamp(1.0e-4, 0.5);
        let handle =
            render_assets.wireframe_icosahedron_mesh(tessellations, sphericalness, thickness);
        let mut component = Self::new(Renderable::new(handle, MaterialHandle::TOON_MESH));
        component.authored_shape = Some(AuthoredRenderableShape::WireframeIcosahedron {
            tessellations,
            sphericalness,
            thickness,
        });
        component
    }

    /// Predefined renderable: sphere primitive (shared built-in mesh handle).
    pub fn sphere() -> Self {
        let mut s = Self::from_cpu_mesh_handle(CpuMeshHandle::SPHERE, MaterialHandle::TOON_MESH);
        s.authored_shape = Some(AuthoredRenderableShape::Builtin("sphere"));
        s
    }

    /// Predefined renderable: sphere primitive (unique CPU mesh registered into `render_assets`).
    pub fn sphere_dynamic(render_assets: &mut RenderAssets) -> Self {
        let h = render_assets.register_mesh(MeshFactory::sphere());
        Self::new(
            Renderable::new(h, MaterialHandle::TOON_MESH).with_base_mesh(CpuMeshHandle::SPHERE),
        )
    }

    /// Predefined renderable: cone primitive (shared built-in mesh handle).
    pub fn cone() -> Self {
        let mut s = Self::from_cpu_mesh_handle(CpuMeshHandle::CONE, MaterialHandle::TOON_MESH);
        s.authored_shape = Some(AuthoredRenderableShape::Builtin("cone"));
        s
    }

    /// Predefined renderable: cone primitive (unique CPU mesh registered into `render_assets`).
    pub fn cone_dynamic(render_assets: &mut RenderAssets, segments: u32) -> Self {
        let h = render_assets.register_mesh(MeshFactory::cone(segments));
        let mut s = Self::new(
            Renderable::new(h, MaterialHandle::TOON_MESH).with_base_mesh(CpuMeshHandle::CONE),
        );
        s.authored_shape = Some(AuthoredRenderableShape::Cone { segments });
        s
    }

    pub fn icosahedron(
        render_assets: &mut RenderAssets,
        tessellations: u32,
        sphericalness: f32,
    ) -> Self {
        let h = render_assets.register_mesh(MeshFactory::icosahedron(tessellations, sphericalness));
        let mut s = Self::new(Renderable::new(h, MaterialHandle::TOON_MESH));
        s.authored_shape = Some(AuthoredRenderableShape::Icosahedron {
            tessellations,
            sphericalness,
        });
        s
    }

    /// Predefined renderable: tetrahedron primitive (shared built-in mesh handle).
    pub fn tetrahedron() -> Self {
        let mut s =
            Self::from_cpu_mesh_handle(CpuMeshHandle::TETRAHEDRON, MaterialHandle::TOON_MESH);
        s.authored_shape = Some(AuthoredRenderableShape::Builtin("tetrahedron"));
        s
    }

    /// Predefined renderable: tetrahedron primitive (unique CPU mesh registered into `render_assets`).
    pub fn tetrahedron_dynamic(render_assets: &mut RenderAssets) -> Self {
        let h = render_assets.register_mesh(MeshFactory::tetrahedron());
        Self::new(
            Renderable::new(h, MaterialHandle::TOON_MESH)
                .with_base_mesh(CpuMeshHandle::TETRAHEDRON),
        )
    }

    /// Predefined renderable: tetrahedron (alias of `tetrahedron`).
    pub fn color_tetrahedron() -> Self {
        Self::tetrahedron()
    }

    /// Predefined renderable: 2D annulus (shared built-in mesh handle).
    pub fn annulus_2d() -> Self {
        let mut s =
            Self::from_cpu_mesh_handle(CpuMeshHandle::ANNULUS_2D, MaterialHandle::TOON_MESH);
        s.authored_shape = Some(AuthoredRenderableShape::Builtin("annulus_2d"));
        s
    }

    /// Predefined renderable: filled 2D circle (shared built-in mesh handle).
    pub fn circle_2d() -> Self {
        let mut s = Self::from_cpu_mesh_handle(CpuMeshHandle::CIRCLE_2D, MaterialHandle::TOON_MESH);
        s.authored_shape = Some(AuthoredRenderableShape::Builtin("circle_2d"));
        s
    }

    /// Predefined renderable: 2D octagon, the unit square less its corners
    /// (shared built-in mesh handle). Cheaper than `square` for round fragments.
    pub fn octagon() -> Self {
        let mut s =
            Self::from_cpu_mesh_handle(CpuMeshHandle::OCTAGON_2D, MaterialHandle::TOON_MESH);
        s.authored_shape = Some(AuthoredRenderableShape::Builtin("octagon"));
        s
    }

    pub fn torus(
        assets: &mut RenderAssets,
        radius: f32,
        tube_radius: f32,
        segments: u32,
        sides: u32,
    ) -> Result<Self, String> {
        let mesh = MeshFactory::torus(radius, tube_radius, segments, sides)?;
        let mut component = Self::new(Renderable::new(
            assets.register_mesh(mesh),
            MaterialHandle::TOON_MESH,
        ));
        component.authored_shape = Some(AuthoredRenderableShape::Torus {
            radius,
            tube_radius,
            segments,
            sides,
        });
        Ok(component)
    }

    pub fn partial_torus(
        assets: &mut RenderAssets,
        radius: f32,
        tube_radius: f32,
        start: f32,
        sweep: f32,
        segments: u32,
        sides: u32,
    ) -> Result<Self, String> {
        let mesh = MeshFactory::partial_torus(radius, tube_radius, start, sweep, segments, sides)?;
        let mut component = Self::new(Renderable::new(
            assets.register_mesh(mesh),
            MaterialHandle::TOON_MESH,
        ));
        component.authored_shape = Some(AuthoredRenderableShape::PartialTorus {
            radius,
            tube_radius,
            start,
            sweep,
            segments,
            sides,
        });
        Ok(component)
    }

    pub fn cylinder(
        assets: &mut RenderAssets,
        radius: f32,
        height: f32,
        sides: u32,
    ) -> Result<Self, String> {
        let mesh = MeshFactory::cylinder(radius, height, sides)?;
        let mut component = Self::new(Renderable::new(
            assets.register_mesh(mesh),
            MaterialHandle::TOON_MESH,
        ));
        component.authored_shape = Some(AuthoredRenderableShape::Cylinder {
            radius,
            height,
            sides,
        });
        Ok(component)
    }

    /// A hollow tube with rings of holes through its wall (a heat sink's
    /// shroud), along +Y from its origin; one shared mesh per spec.
    pub fn perforated_tube(
        assets: &mut RenderAssets,
        spec: crate::engine::graphics::csg_mesh::PerforatedTube,
    ) -> Result<Self, String> {
        let mut component = Self::new(Renderable::new(
            assets.perforated_tube_mesh(&spec)?,
            MaterialHandle::TOON_MESH,
        ));
        component.authored_shape = Some(AuthoredRenderableShape::PerforatedTube(spec));
        Ok(component)
    }

    pub fn capsule_y(
        assets: &mut RenderAssets,
        radius: f32,
        half_segment: f32,
    ) -> Result<Self, String> {
        if !radius.is_finite() || radius <= 0.0 || !half_segment.is_finite() || half_segment < 0.0 {
            return Err(
                "capsule_y requires a positive radius and a nonnegative half segment".into(),
            );
        }
        let mut component = Self::from_cpu_mesh_handle(
            assets.capsule_y_mesh(radius, half_segment),
            MaterialHandle::TOON_MESH,
        );
        component.authored_shape = Some(AuthoredRenderableShape::CapsuleY {
            radius,
            half_segment,
        });
        Ok(component)
    }

    /// A tessellated unit plane in XZ facing +Y (`MeshFactory::grid`),
    /// shared between components with the same cell counts.
    pub fn grid(assets: &mut RenderAssets, cells_x: u32, cells_z: u32) -> Result<Self, String> {
        let mut component = Self::from_cpu_mesh_handle(
            assets.grid_mesh(cells_x, cells_z)?,
            MaterialHandle::TOON_MESH,
        );
        component.authored_shape = Some(AuthoredRenderableShape::Grid { cells_x, cells_z });
        Ok(component)
    }

    /// A surface of revolution about +Y (`MeshFactory::lathe`), shared
    /// between components with the same profile.
    pub fn lathe(
        assets: &mut RenderAssets,
        profile: Vec<[f32; 2]>,
        segments: u32,
    ) -> Result<Self, String> {
        let mut component = Self::from_cpu_mesh_handle(
            assets.lathe_mesh(&profile, segments)?,
            MaterialHandle::TOON_MESH,
        );
        component.authored_shape = Some(AuthoredRenderableShape::Lathe { profile, segments });
        Ok(component)
    }

    pub fn helix(
        assets: &mut RenderAssets,
        inner: f32,
        outer: f32,
        height: f32,
        start: f32,
        sweep: f32,
        segments: u32,
        wall_height: f32,
    ) -> Result<Self, String> {
        let mesh = MeshFactory::helix(inner, outer, height, start, sweep, segments, wall_height)?;
        let mut component = Self::new(Renderable::new(
            assets.register_mesh(mesh),
            MaterialHandle::TOON_MESH,
        ));
        component.authored_shape = Some(AuthoredRenderableShape::Helix {
            inner,
            outer,
            height,
            start,
            sweep,
            segments,
            wall_height,
        });
        Ok(component)
    }
    pub fn helix_tube(
        assets: &mut RenderAssets,
        radius: f32,
        tube_radius: f32,
        height: f32,
        start: f32,
        sweep: f32,
        segments: u32,
        sides: u32,
    ) -> Result<Self, String> {
        Self::helix_tube_with_facing(
            assets,
            radius,
            tube_radius,
            height,
            start,
            sweep,
            segments,
            sides,
            false,
        )
    }

    pub(crate) fn helix_tube_with_facing(
        assets: &mut RenderAssets,
        radius: f32,
        tube_radius: f32,
        height: f32,
        start: f32,
        sweep: f32,
        segments: u32,
        sides: u32,
        inward: bool,
    ) -> Result<Self, String> {
        let mut mesh =
            MeshFactory::helix_tube(radius, tube_radius, height, start, sweep, segments, sides)?;
        if inward {
            for triangle in mesh.indices_u32.chunks_exact_mut(3) {
                triangle.swap(1, 2);
            }
            for vertex in &mut mesh.vertices {
                vertex.normal = vertex.normal.map(|component| -component);
            }
        }
        let mut component = Self::new(Renderable::new(
            assets.register_mesh(mesh),
            MaterialHandle::TOON_MESH,
        ));
        component.authored_shape = Some(AuthoredRenderableShape::HelixTube {
            radius,
            tube_radius,
            height,
            start,
            sweep,
            segments,
            sides,
            inward,
        });
        Ok(component)
    }

    pub fn partial_annulus_2d(
        render_assets: &mut RenderAssets,
        inner_radius: f32,
        outer_radius: f32,
        start_angle_radians: f32,
        sweep_angle_radians: f32,
        segments: u32,
    ) -> Self {
        let mesh = MeshFactory::partial_annulus_2d(
            inner_radius,
            outer_radius,
            start_angle_radians,
            sweep_angle_radians,
            segments,
        );
        let h = render_assets.register_mesh(mesh);
        let mut s = Self::new(Renderable::new(h, MaterialHandle::TOON_MESH));
        s.authored_shape = Some(AuthoredRenderableShape::PartialAnnulus2d {
            inner_radius,
            outer_radius,
            start_angle_radians,
            sweep_angle_radians,
            segments,
        });
        s
    }

    pub fn star(
        render_assets: &mut RenderAssets,
        points: u32,
        inner_radius_fraction: f32,
        outer_bevel_segments: u32,
        inner_bevel_segments: u32,
    ) -> Self {
        let h = render_assets.register_mesh(MeshFactory::star(
            points,
            inner_radius_fraction,
            outer_bevel_segments,
            inner_bevel_segments,
        ));
        let mut s = Self::new(Renderable::new(h, MaterialHandle::TOON_MESH));
        s.authored_shape = Some(AuthoredRenderableShape::Star {
            points,
            inner_radius_fraction,
            outer_bevel_segments,
            inner_bevel_segments,
        });
        s
    }

    pub fn heart(render_assets: &mut RenderAssets, segments: u32) -> Self {
        let h = render_assets.register_mesh(MeshFactory::heart(segments));
        let mut s = Self::new(Renderable::new(h, MaterialHandle::TOON_MESH));
        s.authored_shape = Some(AuthoredRenderableShape::Heart { segments });
        s
    }
}

impl Component for RenderableComponent {
    fn name(&self) -> &'static str {
        "renderable"
    }

    fn set_id(&mut self, component: ComponentId) {
        self.component = Some(component);
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn init(&mut self, emit: &mut dyn crate::engine::ecs::SignalEmitter, component: ComponentId) {
        emit.push_intent_now(
            component,
            crate::engine::ecs::IntentValue::RegisterRenderable {
                component_id: component,
            },
        );
    }

    fn cleanup(
        &mut self,
        emit: &mut dyn crate::engine::ecs::SignalEmitter,
        component: ComponentId,
    ) {
        emit.push_intent_now(
            component,
            crate::engine::ecs::IntentValue::RemoveRenderable {
                component_id: component,
            },
        );
    }

    fn to_mms_ast(
        &self,
        _world: &crate::engine::ecs::World,
    ) -> crate::scripting::ast::ComponentExpression {
        match &self.authored_shape {
            Some(AuthoredRenderableShape::Builtin(name)) => ce_call("Renderable", name, vec![]),
            Some(AuthoredRenderableShape::Polygon { mesh_key, points }) => ce_call(
                "Renderable",
                "polygon",
                vec![
                    s(mesh_key),
                    array(
                        points
                            .iter()
                            .map(|point| array(vec![num(point[0] as f64), num(point[1] as f64)]))
                            .collect(),
                    ),
                ],
            ),
            Some(AuthoredRenderableShape::Cone { segments }) => {
                ce_call("Renderable", "cone", vec![num(*segments as f64)])
            }
            Some(AuthoredRenderableShape::Icosahedron {
                tessellations,
                sphericalness,
            }) => ce_call(
                "Renderable",
                "icosahedron",
                vec![num(*tessellations as f64), num(*sphericalness as f64)],
            ),
            Some(AuthoredRenderableShape::CapsuleY {
                radius,
                half_segment,
            }) => ce_call(
                "Renderable",
                "capsule_y",
                vec![num(*radius as f64), num(*half_segment as f64)],
            ),
            Some(AuthoredRenderableShape::PartialAnnulus2d {
                inner_radius,
                outer_radius,
                start_angle_radians,
                sweep_angle_radians,
                segments,
            }) => ce_call(
                "Renderable",
                "partial_annulus_2d",
                vec![
                    num(*inner_radius as f64),
                    num(*outer_radius as f64),
                    num(*start_angle_radians as f64),
                    num(*sweep_angle_radians as f64),
                    num(*segments as f64),
                ],
            ),
            Some(AuthoredRenderableShape::Torus {
                radius,
                tube_radius,
                segments,
                sides,
            }) => ce_call(
                "Renderable",
                "torus",
                vec![
                    num(*radius as f64),
                    num(*tube_radius as f64),
                    num(*segments as f64),
                    num(*sides as f64),
                ],
            ),
            Some(AuthoredRenderableShape::PartialTorus {
                radius,
                tube_radius,
                start,
                sweep,
                segments,
                sides,
            }) => ce_call(
                "Renderable",
                "partial_torus",
                vec![
                    num(*radius as f64),
                    num(*tube_radius as f64),
                    num(*start as f64),
                    num(*sweep as f64),
                    num(*segments as f64),
                    num(*sides as f64),
                ],
            ),
            Some(AuthoredRenderableShape::Cylinder {
                radius,
                height,
                sides,
            }) => ce_call(
                "Renderable",
                "cylinder",
                vec![num(*radius as f64), num(*height as f64), num(*sides as f64)],
            ),
            Some(AuthoredRenderableShape::PerforatedTube(spec)) => ce_call(
                "Renderable",
                "perforated_tube",
                vec![
                    num(spec.radius as f64),
                    num(spec.wall as f64),
                    num(spec.length as f64),
                    num(spec.rows as f64),
                    num(spec.holes as f64),
                    num(spec.hole_radius as f64),
                ],
            ),
            Some(AuthoredRenderableShape::Grid { cells_x, cells_z }) => ce_call(
                "Renderable",
                "grid",
                vec![num(*cells_x as f64), num(*cells_z as f64)],
            ),
            Some(AuthoredRenderableShape::Lathe { profile, segments }) => ce_call(
                "Renderable",
                "lathe",
                vec![
                    array(
                        profile
                            .iter()
                            .map(|point| array(vec![num(point[0] as f64), num(point[1] as f64)]))
                            .collect(),
                    ),
                    num(*segments as f64),
                ],
            ),
            Some(AuthoredRenderableShape::Helix {
                inner,
                outer,
                height,
                start,
                sweep,
                segments,
                wall_height,
            }) => ce_call(
                "Renderable",
                "helix",
                vec![
                    num(*inner as f64),
                    num(*outer as f64),
                    num(*height as f64),
                    num(*start as f64),
                    num(*sweep as f64),
                    num(*segments as f64),
                    num(*wall_height as f64),
                ],
            ),
            Some(AuthoredRenderableShape::HelixTube {
                radius,
                tube_radius,
                height,
                start,
                sweep,
                segments,
                sides,
                inward,
            }) => {
                let mut args = vec![
                    num(*radius as f64),
                    num(*tube_radius as f64),
                    num(*height as f64),
                    num(*start as f64),
                    num(*sweep as f64),
                    num(*segments as f64),
                    num(*sides as f64),
                ];
                if *inward {
                    args.push(b(true));
                }
                ce_call("Renderable", "helix_tube", args)
            }
            Some(AuthoredRenderableShape::Star {
                points,
                inner_radius_fraction,
                outer_bevel_segments,
                inner_bevel_segments,
            }) => ce_call(
                "Renderable",
                "star",
                vec![
                    num(*points as f64),
                    num(*inner_radius_fraction as f64),
                    num(*outer_bevel_segments as f64),
                    num(*inner_bevel_segments as f64),
                ],
            ),
            Some(AuthoredRenderableShape::Heart { segments }) => {
                ce_call("Renderable", "heart", vec![num(*segments as f64)])
            }
            Some(AuthoredRenderableShape::WireframeBox { thickness }) => {
                ce_call("Renderable", "wireframe_box", vec![num(*thickness as f64)])
            }
            Some(AuthoredRenderableShape::WireframeSquare { thickness }) => ce_call(
                "Renderable",
                "wireframe_square",
                vec![num(*thickness as f64)],
            ),
            Some(AuthoredRenderableShape::WireframeSphere {
                latitude_segments,
                longitude_segments,
                thickness,
            }) => ce_call(
                "Renderable",
                "wireframe_sphere",
                vec![
                    num(*latitude_segments as f64),
                    num(*longitude_segments as f64),
                    num(*thickness as f64),
                ],
            ),
            Some(AuthoredRenderableShape::WireframeIcosahedron {
                tessellations,
                sphericalness,
                thickness,
            }) => ce_call(
                "Renderable",
                "wireframe_icosahedron",
                vec![
                    num(*tessellations as f64),
                    num(*sphericalness as f64),
                    num(*thickness as f64),
                ],
            ),
            None => ce("Renderable"),
        }
    }
}
