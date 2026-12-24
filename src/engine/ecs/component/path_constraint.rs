use super::{Component, ComponentRef};

/// What a constrained body is told to do along its path.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathCommand {
    /// Brake to a stop and stay.
    Hold,
    /// Go to this distance along the path and stop on it, accelerating up
    /// to `max_speed` and braking in time (the braking curve runs here).
    GoTo(f64),
    /// Run at this speed (negative: backwards along the path), reached at
    /// `accel` and `brake`; a driver's throttle.
    Run(f32),
}

/// Keeps its nearest transform on a Path: a train car on its track
/// (docs/task/path-and-path-constraint.md). The body has one degree of
/// freedom, its distance `s` along the path (where its origin is); each
/// physics step, before the carry, the rail system moves `s` by the command
/// and places the body so its `contacts` lie on the path. A contact is an
/// offset along the body's local +Z where it meets the path; the body knows
/// what they are (a car's bogie centres), the path system only puts them on
/// the line. None: the origin at `s`, facing along the path; one: that point
/// on the path, facing along it there; two or more: the first and last on the
/// path, the body facing from one to the other (a chord on curves).
/// A follower keeps `offset` metres from a lead constraint (coupled cars:
/// spacing can't drift). Scripts decide (go_to, run, hold) and read `s`,
/// `speed` and `arrived`; the motion is the engine's.
#[derive(Debug, Clone, PartialEq)]
pub struct PathConstraintComponent {
    pub enabled: bool,
    pub path: Option<ComponentRef>,
    pub s: f64,
    /// Current speed (never negative) and its sign along the path.
    pub speed: f32,
    pub direction: f32,
    pub max_speed: f32,
    pub accel: f32,
    pub brake: f32,
    pub contacts: Vec<f32>,
    pub command: PathCommand,
    /// Set when a GoTo lands on its target; cleared by a new command.
    pub arrived: bool,
    pub follow: Option<(ComponentRef, f64)>,
}

impl Default for PathConstraintComponent {
    fn default() -> Self {
        Self::new()
    }
}

impl PathConstraintComponent {
    pub fn new() -> Self {
        Self {
            enabled: true,
            path: None,
            s: 0.0,
            speed: 0.0,
            direction: 1.0,
            max_speed: 20.0,
            accel: 1.0,
            brake: 1.2,
            contacts: Vec::new(),
            command: PathCommand::Hold,
            arrived: false,
            follow: None,
        }
    }

    /// A new command; going to the target already being gone to keeps its
    /// progress (and its arrival).
    pub fn command(&mut self, command: PathCommand) {
        if self.command == command {
            return;
        }
        if let (PathCommand::GoTo(_), PathCommand::Hold) = (command, self.command)
            && self.arrived
            && command == PathCommand::GoTo(self.s)
        {
            return;
        }
        self.command = command;
        self.arrived = false;
    }

    /// One fixed step of a lead body: move `s` by the command, within
    /// `0..=length`.
    pub fn advance(&mut self, dt: f32, length: f64) {
        if !self.enabled || !(dt > 0.0) {
            return;
        }
        let max = self.max_speed.max(0.0);
        let accel = self.accel.max(0.0);
        let brake = self.brake.max(1e-3);
        let mut step = 0.0f64;
        match self.command {
            PathCommand::Hold => {
                self.speed = (self.speed - brake * dt).max(0.0);
                step = (self.speed * dt) as f64;
            }
            PathCommand::Run(wanted) => {
                let wanted_direction = if wanted < 0.0 { -1.0 } else if wanted > 0.0 { 1.0 } else { self.direction };
                let target = if wanted_direction == self.direction { wanted.abs().min(max) } else { 0.0 };
                if self.speed <= target {
                    self.speed = (self.speed + accel * dt).min(target);
                } else {
                    self.speed = (self.speed - brake * dt).max(target);
                }
                if self.speed == 0.0 {
                    self.direction = wanted_direction;
                }
                step = (self.speed * dt) as f64;
            }
            PathCommand::GoTo(target) => {
                let remaining = target - self.s;
                let needed = if remaining < 0.0 { -1.0 } else { 1.0 };
                if self.speed > 0.0 && needed != self.direction {
                    // Overshot or turned round: stop first.
                    self.speed = (self.speed - brake * dt).max(0.0);
                    step = (self.speed * dt) as f64;
                } else {
                    self.direction = needed;
                    let limit = max.min((2.0 * brake * remaining.abs() as f32).sqrt());
                    self.speed = (self.speed + accel * dt).min(limit);
                    let moved = ((self.speed * dt) as f64).min(remaining.abs());
                    if remaining.abs() - moved <= 0.005 {
                        self.s = target;
                        self.speed = 0.0;
                        self.arrived = true;
                        self.command = PathCommand::Hold;
                        self.s = self.s.clamp(0.0, length.max(0.0));
                        return;
                    }
                    step = moved;
                }
            }
        }
        self.s = (self.s + step * self.direction as f64).clamp(0.0, length.max(0.0));
        if self.s <= 0.0 || self.s >= length {
            if (self.s <= 0.0 && self.direction < 0.0) || (self.s >= length && self.direction > 0.0) {
                self.speed = 0.0;
            }
        }
    }
}

impl Component for PathConstraintComponent {
    fn name(&self) -> &'static str {
        "path_constraint"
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
        let reference = |value: &ComponentRef| match value {
            ComponentRef::Guid(guid) => s(&format!("@uuid:{guid}")),
            ComponentRef::Query(query) => s(query),
        };
        let mut expression = ce("PathConstraint");
        if let Some(path) = &self.path {
            expression = expression.with_call("path", vec![reference(path)]);
        }
        expression = expression
            .with_call("at", vec![num(self.s)])
            .with_call("max_speed", vec![num(self.max_speed as f64)])
            .with_call("accel", vec![num(self.accel as f64)])
            .with_call("brake", vec![num(self.brake as f64)]);
        if !self.contacts.is_empty() {
            let contacts = self.contacts.iter().map(|z| num(*z as f64)).collect();
            expression = expression.with_call("contacts", vec![array(contacts)]);
        }
        if let Some((lead, offset)) = &self.follow {
            expression = expression.with_call("follow", vec![reference(lead), num(*offset)]);
        }
        if !self.enabled {
            expression = expression.with_call("enabled", vec![b(false)]);
        }
        expression
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_to(constraint: &mut PathConstraintComponent, steps: usize) {
        for _ in 0..steps {
            constraint.advance(1.0 / 90.0, 1000.0);
        }
    }

    #[test]
    fn go_to_accelerates_cruises_and_stops_on_the_target() {
        let mut c = PathConstraintComponent::new();
        c.max_speed = 20.0;
        c.accel = 0.9;
        c.brake = 1.35;
        c.command(PathCommand::GoTo(600.0));
        let mut top = 0.0f32;
        for _ in 0..90 * 120 {
            c.advance(1.0 / 90.0, 1000.0);
            top = top.max(c.speed);
            assert!(c.speed <= 20.0 + 1e-4);
            if c.arrived {
                break;
            }
        }
        assert!(c.arrived, "s {} speed {}", c.s, c.speed);
        assert_eq!(c.s, 600.0);
        assert_eq!(c.speed, 0.0);
        assert!((top - 20.0).abs() < 0.05, "{top}");
        // The same target again keeps its arrival.
        c.command(PathCommand::GoTo(600.0));
        assert!(c.arrived);
    }

    #[test]
    fn going_back_stops_and_reverses_and_run_follows_the_throttle() {
        let mut c = PathConstraintComponent::new();
        c.s = 500.0;
        c.command(PathCommand::GoTo(450.0));
        run_to(&mut c, 90 * 60);
        assert!(c.arrived && c.s == 450.0, "{}", c.s);
        c.command(PathCommand::Run(5.0));
        run_to(&mut c, 90 * 10);
        assert!((c.speed - 5.0).abs() < 1e-4 && c.direction > 0.0);
        let at = c.s;
        c.command(PathCommand::Hold);
        run_to(&mut c, 90 * 10);
        assert_eq!(c.speed, 0.0);
        assert!(c.s > at);
    }
}
