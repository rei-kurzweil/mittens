use super::{Component, ComponentRef};
use crate::engine::ecs::ComponentId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollidableMode {
    Static,
    Slide,
    Sensor,
    /// Blocks movers but never moves or observes, and isn't walkable: moving
    /// obstacles such as an avatar's limbs (in an overlay CollisionContext).
    Obstacle,
}

/// What a static surface is for. Stairs can collide two ways: fine rises
/// the capsule glides up (`MovementOnly`), and the drawn steps the feet
/// stand on (`SupportOnly`), so neither has to compromise for the other.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CollidableRole {
    /// Moves bodies, stops projectiles, and feet stand on it.
    #[default]
    Both,
    /// Everything but foot support: the leg IK never plants a foot on it.
    MovementOnly,
    /// Only foot support: invisible to movers, sweeps and projectiles.
    SupportOnly,
    /// Only what shots and zone sweeps hit: never moves, blocks or holds up
    /// anything (a player's hitbox).
    HitOnly,
}

/// Collision participation is independent of permission to correct movement.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CollisionResponse {
    #[default]
    Slide,
    ReadOnly,
}
impl CollisionResponse {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "slide" => Ok(Self::Slide),
            "read_only" => Ok(Self::ReadOnly),
            _ => Err("collision response must be 'slide' or 'read_only'".into()),
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Slide => "slide",
            Self::ReadOnly => "read_only",
        }
    }
}

/// Opts a parent zone into contact or overlap observation. A slide collider
/// constrains a pose supplied by another system and owns no integration state.
#[derive(Debug, Clone, PartialEq)]
pub struct CollidableComponent {
    pub mode: CollidableMode,
    pub response: CollisionResponse,
    pub enabled: bool,
    /// Runtime self-filtering owner, independent of any response target.
    pub query_owner: Option<ComponentId>,
    /// Runtime only: drop the vertical part of this mover's contact
    /// corrections. Generated torso spheres use it so floor support stays
    /// with the capsule and a low body never pushes the player up or down.
    pub horizontal_correction: bool,
    /// Coulomb friction coefficient supplied by a static surface; zero is frictionless.
    pub friction: f32,
    pub movement_target_source: Option<ComponentRef>,
    pub movement_target_id: Option<ComponentId>,
    pub movement_target_required: bool,
    /// Overrides which `Velocity` moves this collidable's zone for
    /// `ZoneContact` sweeps. Unset, every Velocity driving a transform above
    /// the zone carries it.
    pub velocity_source: Option<ComponentRef>,
    /// Runtime: a read-only mover that is not also indexed as an obstacle.
    /// An avatar with limb obstacles sets it on its capsule, so others can
    /// pass between its legs while the capsule still moves the avatar; its
    /// torso spheres always have it.
    pub mover_only: bool,
    /// Movement, foot support or both (`.movement_only()`, `.support_only()`),
    /// or neither (`.hit_only()`).
    pub role: CollidableRole,
}

impl CollidableComponent {
    pub fn static_() -> Self {
        Self::new(CollidableMode::Static)
    }

    pub fn slide() -> Self {
        Self::new(CollidableMode::Slide)
    }

    pub fn sensor() -> Self {
        Self::new(CollidableMode::Sensor)
    }

    pub fn obstacle() -> Self {
        Self::new(CollidableMode::Obstacle)
    }

    fn new(mode: CollidableMode) -> Self {
        Self {
            mode,
            response: if mode == CollidableMode::Slide {
                CollisionResponse::Slide
            } else {
                CollisionResponse::ReadOnly
            },
            enabled: true,
            query_owner: None,
            horizontal_correction: false,
            friction: 0.0,
            movement_target_source: None,
            movement_target_id: None,
            movement_target_required: false,
            velocity_source: None,
            mover_only: false,
            role: CollidableRole::Both,
        }
    }

    pub fn with_response(mut self, response: CollisionResponse) -> Result<Self, String> {
        if self.mode == CollidableMode::Sensor {
            return Err("sensor collidables do not have a contact response".into());
        }
        if matches!(self.mode, CollidableMode::Static | CollidableMode::Obstacle)
            && response != CollisionResponse::ReadOnly
        {
            return Err("static geometry and obstacles cannot have slide response".into());
        }
        self.response = response;
        Ok(self)
    }

    pub fn with_friction(mut self, friction: f32) -> Result<Self, String> {
        if self.mode != CollidableMode::Static {
            return Err("friction belongs to Collidable.static() surfaces".into());
        }
        if !friction.is_finite() || friction < 0.0 {
            return Err("friction must be finite and nonnegative".into());
        }
        self.friction = friction;
        Ok(self)
    }

    pub fn movement_target(mut self, target: ComponentRef) -> Self {
        self.movement_target_source = Some(target);
        self
    }

    pub fn with_runtime_movement_target(mut self, target: Option<ComponentId>) -> Self {
        self.movement_target_id = target;
        self.movement_target_required = true;
        self
    }

    pub fn velocity(mut self, velocity: ComponentRef) -> Self {
        self.velocity_source = Some(velocity);
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

impl Component for CollidableComponent {
    fn name(&self) -> &'static str {
        "collidable"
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
        let ctor = match self.mode {
            CollidableMode::Static => "static",
            CollidableMode::Slide => "slide",
            CollidableMode::Sensor => "sensor",
            CollidableMode::Obstacle => "obstacle",
        };
        let mut ce = ce_call("Collidable", ctor, vec![]);
        if self.mode == CollidableMode::Slide && self.response != CollisionResponse::Slide {
            ce = ce.with_call("response", vec![s(self.response.as_str())]);
        }
        if self.friction != 0.0 {
            ce = ce.with_call("friction", vec![num(self.friction as f64)]);
        }
        match self.role {
            CollidableRole::Both => {}
            CollidableRole::MovementOnly => ce = ce.with_call("movement_only", vec![]),
            CollidableRole::SupportOnly => ce = ce.with_call("support_only", vec![]),
            CollidableRole::HitOnly => ce = ce.with_call("hit_only", vec![]),
        }
        if !self.enabled {
            ce = ce.with_call("enabled", vec![b(false)]);
        }
        if let Some(target) = &self.movement_target_source {
            let reference = match target {
                ComponentRef::Guid(guid) => format!("@uuid:{guid}"),
                ComponentRef::Query(query) => query.clone(),
            };
            ce = ce.with_call("movement_target", vec![s(&reference)]);
        }
        if let Some(velocity) = &self.velocity_source {
            let reference = match velocity {
                ComponentRef::Guid(guid) => format!("@uuid:{guid}"),
                ComponentRef::Query(query) => query.clone(),
            };
            ce = ce.with_call("velocity", vec![s(&reference)]);
        }
        ce
    }
}
