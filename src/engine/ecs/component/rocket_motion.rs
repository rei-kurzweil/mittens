//! Native motion providers and opt-in projectile impact observation.
use super::Component;
use crate::engine::ecs::ComponentId;

#[derive(Debug, Clone, Copy)]
pub(crate) struct DriveWheel {
    pub steering: ComponentId,
    pub spin: ComponentId,
    pub radius: f32,
    pub front: bool,
    pub steer_angle: f32,
    pub roll_angle: f32,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct DriveAcceleration {
    pub throttle: f32,
    pub steering: f32,
    pub braking: bool,
    /// 0 to 1: how much of the chassis drags on the ground (a lost wheel's
    /// corner). Slows it along the ground and weakens its acceleration and
    /// top speed; it can still be pushed.
    pub drag: f32,
    /// `Acceleration.drive().reach_in(seconds)`: how long an unlimited
    /// `set_drive` takes to its top speed, whatever the ground's friction.
    /// 0: the full push at once.
    pub reach_seconds: f32,
    /// The last command's own top speed (m/s). A limited command pushes in
    /// proportion to its throttle, without `reach_seconds`.
    pub speed_limit: Option<f32>,
    /// The speed aimed for at the last paced step, so what friction took off
    /// since is put back; its sign is the throttle's.
    pub paced: Option<f32>,
    pub wheels: [Option<DriveWheel>; 4],
}

#[derive(Debug, Clone)]
pub struct AccelerationComponent {
    pub local: [f32; 3],
    pub max_speed: f32,
    pub(crate) drive: Option<DriveAcceleration>,
}
impl Default for AccelerationComponent {
    fn default() -> Self {
        Self {
            local: [0.0; 3],
            max_speed: f32::MAX,
            drive: None,
        }
    }
}
impl AccelerationComponent {
    pub(crate) fn configure_drive(&mut self) {
        self.max_speed = 5.0;
        self.drive = Some(DriveAcceleration::default());
    }

    pub(crate) fn set_drive(
        &mut self,
        throttle: f32,
        steering: f32,
        braking: bool,
        speed_limit: Option<f32>,
    ) -> Result<(), String> {
        if !(-1.0..=1.0).contains(&throttle) || !(-1.0..=1.0).contains(&steering) {
            return Err("Acceleration.set_drive expects throttle and steering in [-1, 1]".into());
        }
        if speed_limit.is_some_and(|limit| !limit.is_finite() || limit < 0.0) {
            return Err("Acceleration.set_drive expects a nonnegative speed limit".into());
        }
        let drive = self
            .drive
            .as_mut()
            .ok_or("set_drive requires Acceleration.drive()")?;
        drive.throttle = throttle;
        drive.steering = steering;
        drive.braking = braking;
        drive.speed_limit = speed_limit;
        Ok(())
    }

    pub(crate) fn set_reach_seconds(&mut self, seconds: f32) -> Result<(), String> {
        if !seconds.is_finite() || seconds < 0.0 {
            return Err("Acceleration.reach_in expects nonnegative seconds".into());
        }
        let drive = self
            .drive
            .as_mut()
            .ok_or("reach_in requires Acceleration.drive()")?;
        drive.reach_seconds = seconds;
        Ok(())
    }

    pub(crate) fn set_drive_drag(&mut self, drag: f32) -> Result<(), String> {
        if !drag.is_finite() {
            return Err("Acceleration.set_drag expects a number from 0 to 1".into());
        }
        let drive = self
            .drive
            .as_mut()
            .ok_or("set_drag requires Acceleration.drive()")?;
        drive.drag = drag.clamp(0.0, 1.0);
        Ok(())
    }

    pub(crate) fn bind_drive_wheel(
        &mut self,
        steering: ComponentId,
        spin: ComponentId,
        radius: f32,
        front: bool,
    ) -> Result<(), String> {
        if !radius.is_finite() || radius <= 0.0 {
            return Err("Acceleration.bind_wheel expects a positive wheel radius".into());
        }
        let drive = self
            .drive
            .as_mut()
            .ok_or("bind_wheel requires Acceleration.drive()")?;
        let slot = drive
            .wheels
            .iter_mut()
            .find(|slot| slot.is_none_or(|wheel| wheel.spin == spin))
            .ok_or("Acceleration.drive supports four wheel bindings")?;
        *slot = Some(DriveWheel {
            steering,
            spin,
            radius,
            front,
            steer_angle: 0.0,
            roll_angle: 0.0,
        });
        Ok(())
    }
}
/// Under a projectile's sphere zone: its Velocity stops at the first contact
/// and reports it (`ProjectileHit`).
#[derive(Debug, Clone, Default)]
pub struct ProjectileImpactComponent {
    /// `ProjectileImpact.target(radius)`: other projectiles hit this one
    /// within this radius (metres) of its zone's centre. 0: they pass by.
    pub target_radius: f32,
}
impl Component for AccelerationComponent {
    fn name(&self) -> &'static str {
        "acceleration"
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
        if let Some(drive) = &self.drive {
            let expression = ce_call("Acceleration", "drive", vec![])
                .with_call("max_speed", vec![num(self.max_speed as f64)]);
            return if drive.reach_seconds > 0.0 {
                expression.with_call("reach_in", vec![num(drive.reach_seconds as f64)])
            } else {
                expression
            };
        }
        ce_call(
            "Acceleration",
            "local",
            vec![crate::scripting::ast::Expression::Array(nums(
                self.local.into_iter().map(f64::from),
            ))],
        )
        .with_call("max_speed", vec![num(self.max_speed as f64)])
    }
}
impl Component for ProjectileImpactComponent {
    fn name(&self) -> &'static str {
        "projectile_impact"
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
        if self.target_radius > 0.0 {
            return ce_call("ProjectileImpact", "target", vec![num(self.target_radius as f64)]);
        }
        ce("ProjectileImpact")
    }
}
