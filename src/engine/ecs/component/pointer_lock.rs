use super::Component;
use crate::engine::ecs::ComponentId;

/// Asks the desktop window to lock the mouse pointer: hidden, held in the
/// window, with raw motion as mouse look (no button held) and pointing from
/// the window's centre.
///
/// Only a winit window (desktop, Camera3D) can lock; elsewhere, Android
/// included, it stays unlocked. Escape or losing focus releases the lock; a
/// left click in the window takes it again while any enabled PointerLock
/// exists. `locked` is what the window is doing, written by the
/// PointerLockSystem.
#[derive(Debug, Clone, Copy)]
pub struct PointerLockComponent {
    pub enabled: bool,
    pub locked: bool,
    component: Option<ComponentId>,
}

impl PointerLockComponent {
    pub fn new() -> Self {
        Self {
            enabled: true,
            locked: false,
            component: None,
        }
    }

    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn id(&self) -> Option<ComponentId> {
        self.component
    }
}

impl Default for PointerLockComponent {
    fn default() -> Self {
        Self::new()
    }
}

impl Component for PointerLockComponent {
    fn set_id(&mut self, component: ComponentId) {
        self.component = Some(component);
    }

    fn name(&self) -> &'static str {
        "pointer_lock"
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
        use crate::engine::ecs::component::ce_helpers::*;
        ce_call("PointerLock", "enabled", vec![b(self.enabled)])
    }
}
