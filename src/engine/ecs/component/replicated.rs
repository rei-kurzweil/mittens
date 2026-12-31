//! Shared objects (docs/task/replicated-transforms.md). `Replicated` sits
//! directly under the transform it shares; `ReplicationScope` wraps the part
//! of the scene that is shared and is where its events arrive.
//! `ReplicationSystem` does the work.
use super::Component;
use crate::engine::ecs::{ComponentId, IntentValue, SignalEmitter};

#[derive(Debug, Clone, Default)]
pub struct ReplicationScopeComponent {
    /// The objects registered in this scope, as (id, transform); kept by the
    /// system.
    pub objects: Vec<(String, ComponentId)>,
    component: Option<ComponentId>,
}

impl Component for ReplicationScopeComponent {
    fn name(&self) -> &'static str {
        "replication_scope"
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

    fn to_mms_ast(
        &self,
        _world: &crate::engine::ecs::World,
    ) -> crate::scripting::ast::ComponentExpression {
        super::ce_helpers::ce("ReplicationScope")
    }
}

/// Who stops the object's own physics while another machine moves it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReplicatedPhysics {
    /// The system turns its `Velocity` off, and back on afterwards.
    #[default]
    Engine,
    /// The scene's script does, on `ReplicatedOwnerChanged`.
    Script,
}

impl ReplicatedPhysics {
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "engine" => Some(Self::Engine),
            "script" => Some(Self::Script),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ReplicatedComponent {
    /// The same on every machine.
    pub id: String,
    pub physics: ReplicatedPhysics,
    /// Off: this machine neither sends nor follows it.
    pub enabled: bool,
    /// While this machine owns it: whether others can take it.
    pub claimable: bool,
    /// Stored by `claim()`; handled on the system's next pass.
    pub claim_requested: bool,
    /// The owner's peer id; `None` while it isn't shared with anyone.
    pub owner: Option<u32>,
    pub is_mine: bool,
    component: Option<ComponentId>,
}

impl ReplicatedComponent {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            physics: ReplicatedPhysics::Engine,
            enabled: true,
            claimable: true,
            claim_requested: false,
            owner: None,
            is_mine: true,
            component: None,
        }
    }
}

impl Component for ReplicatedComponent {
    fn name(&self) -> &'static str {
        "replicated"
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

    fn init(&mut self, emit: &mut dyn SignalEmitter, component: ComponentId) {
        emit.push_intent_now(
            component,
            IntentValue::RegisterReplicated {
                component_id: component,
            },
        );
    }

    fn to_mms_ast(
        &self,
        _world: &crate::engine::ecs::World,
    ) -> crate::scripting::ast::ComponentExpression {
        use super::ce_helpers::*;
        let mut ce = ce_call("Replicated", "id", vec![s(&self.id)]);
        if self.physics == ReplicatedPhysics::Script {
            ce = ce.with_call("physics", vec![s("script")]);
        }
        if !self.enabled {
            ce = ce.with_call("enabled", vec![b(false)]);
        }
        if !self.claimable {
            ce = ce.with_call("claimable", vec![b(false)]);
        }
        ce
    }
}
