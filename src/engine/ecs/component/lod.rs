use super::Component;

/// Level of detail. `LOD { ... }` draws its children (level 0, the full
/// detail) near the viewer and, from each `LOD.level(d)` child's distance
/// on, that level instead: the simpler versions live inside the LOD as
/// those children, nearest first. Past the last level's distance its own
/// body is drawn, so an empty `LOD.level(d) {}` draws nothing from d on.
///
/// Levels are switched by drawing (World::set_subtree_rendered), never
/// rebuilt; collision under a hidden level still collides, so collision
/// belongs outside the LOD. An LOD inside another's level counts only
/// while that level is drawn (LodSystem).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LodComponent {
    /// `Some(d)`: a level drawn from d metres. `None`: the LOD itself.
    pub level: Option<f32>,
    /// Metres the viewer must pass a boundary by before the level changes
    /// (both ways). `None`: 5% of that boundary's distance.
    pub hysteresis: Option<f32>,
    /// Distances are measured to a sphere of this radius round the LOD's
    /// origin (for long things, e.g. a stretch of track), not to its origin.
    pub radius: f32,
}

impl LodComponent {
    pub fn new() -> Self {
        Self { level: None, hysteresis: None, radius: 0.0 }
    }
    pub fn level(distance: f32) -> Self {
        Self { level: Some(distance), ..Self::new() }
    }
    /// The margin at a boundary `distance` metres out.
    pub fn margin(&self, distance: f32) -> f32 {
        self.hysteresis.unwrap_or(distance * 0.05)
    }
    pub fn apply_builder(&mut self, method: &str, value: f32) -> Result<(), String> {
        if !value.is_finite() || value < 0.0 {
            return Err(format!("LOD.{method} expects a finite number, 0 or more"));
        }
        match method {
            "level" => self.level = Some(value),
            "hysteresis" => self.hysteresis = Some(value),
            "radius" => self.radius = value,
            _ => return Err(format!("LOD: unknown builder '{method}'")),
        }
        Ok(())
    }
}

impl Default for LodComponent {
    fn default() -> Self {
        Self::new()
    }
}

impl Component for LodComponent {
    fn name(&self) -> &'static str {
        "lod"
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
        use super::ce_helpers::*;
        let mut expression = match self.level {
            Some(distance) => ce_call("LOD", "level", nums([distance as f64])),
            None => ce("LOD"),
        };
        if let Some(margin) = self.hysteresis {
            expression = expression.with_call("hysteresis", nums([margin as f64]));
        }
        if self.radius > 0.0 {
            expression = expression.with_call("radius", nums([self.radius as f64]));
        }
        expression
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ecs::{CommandQueue, RxWorld, World};
    use crate::scripting::{runner::RuntimeSpecSession, unparser::unparse_component};

    #[test]
    fn lods_and_levels_round_trip_through_mms() {
        let mut tuned = LodComponent::new();
        tuned.hysteresis = Some(3.0);
        tuned.radius = 20.0;
        for lod in [LodComponent::new(), LodComponent::level(40.0), tuned] {
            let text = unparse_component(&lod.to_mms_ast(&World::default()));
            let mut world = World::default();
            let mut rx = RxWorld::default();
            let mut queue = CommandQueue::new();
            RuntimeSpecSession::start_at_path(
                &text,
                "examples/lod-test.mms",
                &mut world,
                &mut rx,
                None,
                &mut queue,
            )
            .unwrap();
            let restored = world
                .all_components()
                .find_map(|id| world.get_component_by_id_as::<LodComponent>(id))
                .unwrap();
            assert_eq!(*restored, lod, "{text}");
        }
    }
}
