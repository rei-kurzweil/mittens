use super::Component;
use crate::engine::ecs::system::triangle_collision::TriangleMesh;
use std::sync::Arc;

/// Opts sibling cube/box pairs, descendant section pieces, or a parent imported
/// rigid Renderable into runtime destruction. A retained CombineMesh batch stops
/// drawing the piece a cut reached and keeps the rest. Damage state is per instance and never
/// enters authored serialization. Imported collision is a separate opt-in.
#[derive(Debug, Clone, Copy)]
pub struct DestroyableComponent {
    pub threshold: f32,
    pub cell_size: f32,
    pub chunk_size: f32,
    /// Retire a cut cell below this fraction of its initial solid volume.
    pub remove_below: f32,
    /// Remove the fixture when impacts on its zones reach the threshold.
    pub breakaway: bool,
    pub(crate) breakaway_damage: f32,
    pub(crate) exhausted: bool,
}
impl Default for DestroyableComponent {
    fn default() -> Self {
        Self {
            threshold: 3.,
            cell_size: 0.12,
            chunk_size: 1.0,
            remove_below: 0.0,
            breakaway: false,
            breakaway_damage: 0.0,
            exhausted: false,
        }
    }
}
#[derive(Debug, Clone, Copy)]
pub struct DamageComponent {
    pub position: [f32; 3],
    pub radius: f32,
    pub amount: f32,
    /// The push that comes with the hit (a rocket's, not a pistol's).
    pub blast: Option<Blast>,
    /// Cut a flattened sphere instead of a round one (a plasma bolt's).
    pub dent: Option<Dent>,
    /// A local velocity kick for nearby ragdoll particles, in world m/s.
    pub ragdoll_push: Option<[f32; 3]>,
    /// Counts toward a Destroyable's threshold instead of `amount` (a weapon
    /// that cuts walls more easily than it hurts things); Integrity still
    /// takes `amount`.
    pub carve: Option<f32>,
}
impl DamageComponent {
    /// The damage a Destroyable counts.
    pub fn carving(&self) -> f32 {
        self.carve.unwrap_or(self.amount)
    }
}
/// A shallow cut: the sphere squashed to `depth` along `normal` (the hit
/// surface's, either way round), keeping `radius` across the surface, so a
/// hit gouges a dish rather than a hole. The damage counted toward a
/// Destroyable's threshold is unchanged.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dent {
    pub normal: [f32; 3],
    pub depth: f32,
}
impl Dent {
    pub fn new(normal: [f32; 3], depth: f32) -> Result<Self, String> {
        let length = normal.iter().map(|v| v * v).sum::<f32>().sqrt();
        if !(normal.iter().all(|v| v.is_finite()) && depth.is_finite()) || length < 1e-6 || depth <= 0. {
            return Err("dent(nx, ny, nz, depth) needs a non-zero normal and a positive depth".into());
        }
        Ok(Self { normal: normal.map(|v| v / length), depth })
    }
}
/// A damage impact's push, out to `radius` from its centre (usually well
/// beyond the cut radius): debris flies off at up to `speed` m/s spinning at
/// up to `spin` rad/s, and Blastable bodies take the same push scaled by their
/// mass. Strength falls off linearly to zero at `radius`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Blast {
    pub radius: f32,
    pub speed: f32,
    pub spin: f32,
}
impl Blast {
    pub fn new(radius: f32, speed: f32, spin: f32) -> Result<Self, String> {
        if !(radius.is_finite() && speed.is_finite() && spin.is_finite())
            || radius <= 0.
            || speed < 0.
            || spin < 0.
        {
            return Err("blast(radius, speed, spin) needs a positive radius and non-negative speed and spin".into());
        }
        Ok(Self { radius, speed, spin })
    }
    /// Push strength at `distance` from the centre: 1 at the centre, 0 at
    /// and beyond `radius`.
    pub fn falloff(&self, distance: f32) -> f32 {
        (1. - distance / self.radius).clamp(0., 1.)
    }
}
/// Runtime precise geometry shared by a renderable and its zone.
#[derive(Debug, Clone)]
pub struct CutGeometryComponent {
    pub mesh: Arc<TriangleMesh>,
}
macro_rules! component {
    ($ty:ty, $name:literal, $body:expr) => {
        impl Component for $ty {
            fn name(&self) -> &'static str {
                $name
            }
            fn as_any(&self) -> &dyn std::any::Any {
                self
            }
            fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
                self
            }
            fn to_mms_ast(
                &self,
                _world: &crate::engine::ecs::World,
            ) -> crate::scripting::ast::ComponentExpression {
                ($body)(self)
            }
        }
    };
}
component!(
    DestroyableComponent,
    "destroyable",
    |s: &DestroyableComponent| {
        use super::ce_helpers::{CeBuilder, ce, nums};
        let expression = ce("Destroyable")
            .with_call("threshold", nums([s.threshold as f64]))
            .with_call("cell_size", nums([s.cell_size as f64]))
            .with_call("chunk_size", nums([s.chunk_size as f64]));
        let expression = if s.remove_below > 0.0 {
            expression.with_call("remove_below", nums([f64::from(s.remove_below)]))
        } else {
            expression
        };
        if s.breakaway {
            expression.with_call("breakaway", vec![])
        } else {
            expression
        }
    }
);
component!(DamageComponent, "damage", |s: &DamageComponent| {
    use super::ce_helpers::{CeBuilder, ce_call, nums};
    let expression = ce_call(
        "Damage",
        "at",
        nums(
            s.position
                .into_iter()
                .chain([s.radius, s.amount])
                .map(f64::from),
        ),
    );
    let expression = match s.blast {
        Some(b) => expression.with_call("blast", nums([b.radius, b.speed, b.spin].map(f64::from))),
        None => expression,
    };
    let expression = match s.dent {
        Some(d) => expression.with_call(
            "dent",
            nums([d.normal[0], d.normal[1], d.normal[2], d.depth].map(f64::from)),
        ),
        None => expression,
    };
    let expression = match s.ragdoll_push {
        Some(delta) => expression.with_call("ragdoll_push", nums(delta.map(f64::from))),
        None => expression,
    };
    match s.carve {
        Some(carve) => expression.with_call("carve", nums([f64::from(carve)])),
        None => expression,
    }
});
component!(
    CutGeometryComponent,
    "cut_geometry",
    |_: &CutGeometryComponent| { super::ce_helpers::ce("RuntimeCutGeometry") }
);

/// Runtime suppression keeps the original zone's authored enabled state intact.
#[derive(Debug, Clone, Copy, Default)]
pub struct DestroyedSourceComponent {
    pub(crate) cut_committed: bool,
}
component!(
    DestroyedSourceComponent,
    "destroyed_source",
    |_: &DestroyedSourceComponent| { super::ce_helpers::ce("RuntimeDestroyedSource") }
);
pub(crate) fn zone_suppressed(
    world: &crate::engine::ecs::World,
    id: crate::engine::ecs::ComponentId,
) -> bool {
    world.children_of(id).iter().any(|&child| {
        world
            .get_component_by_id_as::<DestroyedSourceComponent>(child)
            .is_some()
    })
}

/// Identifies derived grid frames so retained batches only bake authored sources.
#[derive(Debug, Clone, Copy)]
pub(crate) struct DestructionCellComponent;
component!(
    DestructionCellComponent,
    "destruction_cell",
    |_: &DestructionCellComponent| { super::ce_helpers::ce("RuntimeDestructionCell") }
);
