//! Participants in a scene: people, software agents and copies of other
//! peers' actors. See docs/task/actors-and-agents.md.
use super::Component;
use crate::engine::ecs::{ComponentId, EventSignal, SignalEmitter};

/// Who drives an actor on this machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActorKind {
    /// Takes part in the scene but decides nothing.
    Actor,
    /// A person at this machine.
    Player,
    /// Decisions come from software on this machine.
    Agent(AgentBrain),
    /// Owned by another peer and driven by replication script here.
    Replica { peer: u32, represents: ActorRole },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentBrain {
    Script,
}

/// What a replica stands for on its owner's machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActorRole {
    Actor,
    Player,
    Agent,
}

impl ActorRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Actor => "actor",
            Self::Player => "player",
            Self::Agent => "agent",
        }
    }
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "actor" => Some(Self::Actor),
            "player" => Some(Self::Player),
            "agent" => Some(Self::Agent),
            _ => None,
        }
    }
}

/// An actor's identity and roster entry. `Player`, `Agent` and `Actor` in
/// MMS all create this component; `query_all("actor")` finds every kind.
#[derive(Debug, Clone, PartialEq)]
pub struct ActorComponent {
    pub kind: ActorKind,
    pub label: String,
    pub avatar: String,
    /// Position among actors on panels, lowest first.
    pub order: u32,
    /// The character currently driven, set by scripts when it changes.
    pub body: Option<ComponentId>,
    /// Key under which avatar changes are saved and restored
    /// (`engine::actor_avatars`).
    pub remember: Option<String>,
}

/// Name of the `DataEvent` pushed on an actor when its label or avatar changes.
pub const ACTOR_CHANGED: &str = "ActorChanged";
/// Name of the unscoped `DataEvent` (global handlers only) pushed when an
/// actor is added to or removed from the world.
pub const ACTORS_CHANGED: &str = "ActorsChanged";

fn roster_changed(emit: &mut dyn SignalEmitter) {
    emit.push_event(
        ComponentId::default(),
        EventSignal::DataEvent {
            name: ACTORS_CHANGED.into(),
            payload: None,
        },
    );
}

impl ActorComponent {
    pub fn new(kind: ActorKind) -> Self {
        Self {
            kind,
            label: String::new(),
            avatar: String::new(),
            order: 0,
            body: None,
            remember: None,
        }
    }
    pub fn player() -> Self {
        Self::new(ActorKind::Player)
    }
    pub fn script_agent() -> Self {
        Self::new(ActorKind::Agent(AgentBrain::Script))
    }
    pub fn replica(peer: u32) -> Self {
        Self::new(ActorKind::Replica {
            peer,
            represents: ActorRole::Actor,
        })
    }

    pub fn kind_name(&self) -> &'static str {
        match self.kind {
            ActorKind::Actor => "actor",
            ActorKind::Player => "player",
            ActorKind::Agent(_) => "agent",
            ActorKind::Replica { .. } => "replica",
        }
    }

    /// The role this actor stands for: its own for local actors, the
    /// owner's for replicas.
    pub fn role(&self) -> ActorRole {
        match self.kind {
            ActorKind::Actor => ActorRole::Actor,
            ActorKind::Player => ActorRole::Player,
            ActorKind::Agent(_) => ActorRole::Agent,
            ActorKind::Replica { represents, .. } => represents,
        }
    }

    pub fn peer(&self) -> Option<u32> {
        match self.kind {
            ActorKind::Replica { peer, .. } => Some(peer),
            _ => None,
        }
    }

    pub fn set_represents(&mut self, role: ActorRole) -> Result<(), String> {
        match &mut self.kind {
            ActorKind::Replica { represents, .. } => {
                *represents = role;
                Ok(())
            }
            _ => Err("represents() applies to Actor.replica only".into()),
        }
    }

    /// Set the avatar; true when it changed.
    pub fn set_avatar(&mut self, avatar: &str) -> bool {
        if self.avatar == avatar {
            return false;
        }
        self.avatar = avatar.to_string();
        true
    }

    /// Set the label; true when it changed.
    pub fn set_label(&mut self, label: &str) -> bool {
        if self.label == label {
            return false;
        }
        self.label = label.to_string();
        true
    }
}

impl Component for ActorComponent {
    fn name(&self) -> &'static str {
        "actor"
    }
    fn set_id(&mut self, _: ComponentId) {}
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
    fn init(&mut self, emit: &mut dyn SignalEmitter, _: ComponentId) {
        roster_changed(emit);
    }
    fn cleanup(&mut self, emit: &mut dyn SignalEmitter, _: ComponentId) {
        roster_changed(emit);
    }
    fn to_mms_ast(
        &self,
        _: &crate::engine::ecs::World,
    ) -> crate::scripting::ast::ComponentExpression {
        use super::ce_helpers::{CeBuilder, ce, ce_call, num, s};
        let mut expression = match self.kind {
            ActorKind::Actor => ce("Actor"),
            ActorKind::Player => ce_call("Player", "local", vec![]),
            ActorKind::Agent(AgentBrain::Script) => ce_call("Agent", "script", vec![]),
            ActorKind::Replica { peer, represents } => {
                let replica = ce_call("Actor", "replica", vec![num(peer as f64)]);
                if represents == ActorRole::Actor {
                    replica
                } else {
                    replica.with_call("represents", vec![s(represents.as_str())])
                }
            }
        };
        if !self.label.is_empty() {
            expression = expression.with_call("label", vec![s(&self.label)]);
        }
        if !self.avatar.is_empty() {
            expression = expression.with_call("avatar", vec![s(&self.avatar)]);
        }
        if self.order != 0 {
            expression = expression.with_call("order", vec![num(self.order as f64)]);
        }
        if let Some(key) = &self.remember {
            expression = expression.with_call("remember", vec![s(key)]);
        }
        expression
    }
}
