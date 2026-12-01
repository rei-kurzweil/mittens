//! Select the appearance of generated cut meshes and debris at commit time.
use super::material_system::MaterialSystem;
use crate::engine::ecs::component::{DestroyableComponent, material::MaterialComponent};
use crate::engine::ecs::{ComponentId, World};
use crate::engine::graphics::{VisualWorld, visual_world::VisualInstance};

fn cut_material_source(world: &World, owner: ComponentId) -> Option<ComponentId> {
    let material = |marker| {
        world.children_of(marker).iter().copied().find(|&child| {
            world
                .get_component_by_id_as::<MaterialComponent>(child)
                .is_some()
        })
    };
    material(owner).or_else(|| {
        let mut ancestor = world.parent_of(owner);
        while let Some(node) = ancestor {
            if let Some(source) = world.children_of(node).iter().copied().find_map(|child| {
                if child != owner
                    && world
                        .get_component_by_id_as::<DestroyableComponent>(child)
                        .is_some()
                {
                    material(child)
                } else {
                    None
                }
            }) {
                return Some(source);
            }
            ancestor = world.parent_of(node);
        }
        None
    })
}

pub(super) fn cut_appearance(
    world: &World,
    visuals: &mut VisualWorld,
    owner: ComponentId,
    mut original: VisualInstance,
) -> (VisualInstance, Option<ComponentId>) {
    let Some(source) = cut_material_source(world, owner) else {
        return (original, None);
    };
    let instance = match MaterialSystem::ensure_source(world, visuals, source) {
        Ok(instance) => instance,
        Err(error) => {
            eprintln!("[Destroyable] cut material {source:?}: {error}");
            return (original, None);
        }
    };
    let Some(program) = MaterialSystem::program(visuals, instance, original.renderable.material)
    else {
        return (original, None);
    };
    original.material_instance = Some(instance);
    original.renderable.material = program;
    original.texture = None;
    (original, Some(source))
}
