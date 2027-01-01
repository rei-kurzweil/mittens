//! Springs that hold a moving body off the ground (see `spring_system`).
use super::Component;
use crate::engine::ecs::ComponentId;

/// What a spring moves as its wheel rises and falls: presentation only.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SpringDrawing {
    /// Translated along its own Y by the wheel's travel.
    pub wheel: ComponentId,
    /// Scaled along its own Y so its lower end, `length` below it, stays at
    /// the wheel.
    pub coil: ComponentId,
    pub length: f32,
    /// The travel last written to them.
    pub shown: f32,
}

/// `Spring.ground(radius)`: under a Transform on a body a Velocity moves, a
/// wheel of this radius whose centre rests at that Transform. It follows the
/// ground below it, and its spring carries an equal share of the body's
/// weight: the body is at rest where the Transform sits `radius` above level
/// ground. All of a body's springs together hold, pitch and roll it.
#[derive(Debug, Clone)]
pub struct SpringComponent {
    pub radius: f32,
    /// How far (metres) the wheel can rise and drop from its rest place.
    pub rise: f32,
    pub drop: f32,
    /// Bounces per second of the body on its springs.
    pub frequency: f32,
    /// 0: bounces on and on; 1: returns without a bounce.
    pub damping: f32,
    pub(crate) drawing: Option<SpringDrawing>,
    /// World height of the wheel's centre, while its body is sprung.
    pub(crate) hub: Option<f32>,
}

impl SpringComponent {
    pub fn ground(radius: f32) -> Result<Self, String> {
        if !radius.is_finite() || radius <= 0.0 {
            return Err("Spring.ground expects a positive radius".into());
        }
        Ok(Self {
            radius,
            rise: 0.20,
            drop: 0.12,
            frequency: 1.6,
            damping: 0.4,
            drawing: None,
            hub: None,
        })
    }

    pub(crate) fn set_travel(&mut self, rise: f32, drop: f32) -> Result<(), String> {
        if ![rise, drop].iter().all(|v| v.is_finite() && *v > 0.0) {
            return Err("Spring.travel expects a positive rise and drop".into());
        }
        (self.rise, self.drop) = (rise, drop);
        Ok(())
    }

    pub(crate) fn set_bounce(&mut self, frequency: f32, damping: f32) -> Result<(), String> {
        // Stiffer than this is unstable at the slowest physics step (30 Hz).
        if !(0.1..=4.0).contains(&frequency) || !(0.0..=1.0).contains(&damping) {
            return Err("Spring.bounce expects 0.1 to 4 bounces a second and a damping from 0 to 1".into());
        }
        (self.frequency, self.damping) = (frequency, damping);
        Ok(())
    }

    pub(crate) fn set_drawing(
        &mut self,
        wheel: ComponentId,
        coil: ComponentId,
        length: f32,
    ) -> Result<(), String> {
        if !length.is_finite() || length <= 0.0 {
            return Err("Spring.draw expects a positive coil length".into());
        }
        self.drawing = Some(SpringDrawing { wheel, coil, length, shown: 0.0 });
        Ok(())
    }
}

impl Component for SpringComponent {
    fn name(&self) -> &'static str {
        "spring"
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
    fn to_mms_ast(
        &self,
        _: &crate::engine::ecs::World,
    ) -> crate::scripting::ast::ComponentExpression {
        use super::ce_helpers::*;
        ce_call("Spring", "ground", vec![num(self.radius as f64)])
            .with_call("travel", vec![num(self.rise as f64), num(self.drop as f64)])
            .with_call("bounce", vec![num(self.frequency as f64), num(self.damping as f64)])
    }
}
