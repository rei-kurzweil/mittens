use super::Component;

/// Lets whatever walks or drives into a Velocity's body push it along. A
/// child of the Velocity, like Gravity. The body blocks with its own
/// `Collidable.static()` zones; what they hold back pushes, with `1 / mass` of
/// the speed it came with each frame. Level pushes only, and no turning.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PushableComponent {
    pub mass: f32,
    /// Runtime: something pushed it in the last frame, also while its
    /// Velocity is off because another machine moves it.
    pub(crate) pushed: bool,
}

impl Default for PushableComponent {
    fn default() -> Self {
        Self {
            mass: 1.0,
            pushed: false,
        }
    }
}

impl Component for PushableComponent {
    fn name(&self) -> &'static str {
        "pushable"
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
        ce("Pushable").with_call("mass", vec![num(self.mass as f64)])
    }
}
