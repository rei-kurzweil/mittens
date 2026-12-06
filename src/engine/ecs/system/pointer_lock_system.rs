//! Desktop pointer lock: whether the window should hold the mouse pointer.
//!
//! The window host (windowing.rs) asks `wanted()` after each update and
//! applies it, then reports the outcome through `InputState::pointer_locked`
//! on the next frame. Escape and focus loss call `release()`: the lock stays
//! off until a left click in the window, or until every PointerLock is gone
//! and one comes back.
use crate::engine::ecs::World;
use crate::engine::ecs::component::PointerLockComponent;
use crate::engine::user_input::{InputState, MouseButton};

#[derive(Debug, Default)]
pub struct PointerLockSystem {
    wanted: bool,
    released: bool,
    locked: bool,
}

impl PointerLockSystem {
    pub fn tick(&mut self, world: &mut World, input: &InputState) {
        let mut requested = false;
        let mut changed = Vec::new();
        for id in world.ids_of::<PointerLockComponent>() {
            let Some(lock) = world.get_component_by_id_as::<PointerLockComponent>(id) else {
                continue;
            };
            requested |= lock.enabled;
            if lock.locked != input.pointer_locked {
                changed.push(id);
            }
        }
        for id in changed {
            if let Some(lock) = world.get_component_by_id_as_mut::<PointerLockComponent>(id) {
                lock.locked = input.pointer_locked;
            }
        }
        self.locked = input.pointer_locked;
        if !requested {
            self.released = false;
        } else if self.released && !self.locked && input.mouse_pressed.contains(&MouseButton::Left) {
            self.released = false;
        }
        self.wanted = requested && !self.released;
    }

    /// Whether the window should lock the pointer now.
    pub fn wanted(&self) -> bool {
        self.wanted
    }

    /// Whether the window reported the pointer locked this frame.
    pub fn locked(&self) -> bool {
        self.locked
    }

    /// The user let go (Escape, focus lost) or the window couldn't lock:
    /// stay unlocked until a left click.
    pub fn release(&mut self) {
        self.released = true;
        self.wanted = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clicked() -> InputState {
        let mut input = InputState::default();
        input.mouse_pressed.insert(MouseButton::Left);
        input
    }

    #[test]
    fn an_enabled_lock_is_wanted_until_released_then_a_click_takes_it_again() {
        let mut world = World::default();
        let mut system = PointerLockSystem::default();
        system.tick(&mut world, &InputState::default());
        assert!(!system.wanted());

        let id = world.add_component(PointerLockComponent::new());
        system.tick(&mut world, &InputState::default());
        assert!(system.wanted());

        let mut locked = InputState::default();
        locked.pointer_locked = true;
        system.tick(&mut world, &locked);
        assert!(world.get_component_by_id_as::<PointerLockComponent>(id).unwrap().locked);

        system.release();
        system.tick(&mut world, &InputState::default());
        assert!(!system.wanted());
        assert!(!world.get_component_by_id_as::<PointerLockComponent>(id).unwrap().locked);

        system.tick(&mut world, &clicked());
        assert!(system.wanted());
    }

    #[test]
    fn a_disabled_lock_is_not_wanted() {
        let mut world = World::default();
        let mut system = PointerLockSystem::default();
        world.add_component(PointerLockComponent::new().with_enabled(false));
        system.tick(&mut world, &clicked());
        assert!(!system.wanted());
    }
}
