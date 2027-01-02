//! Procedural surface, runtime damage and blast-response authoring bindings.
use super::{ComponentId, Value, World, arg_f32};
use crate::engine::ecs::component::{
    DamageComponent, DestroyableComponent, ImplicitSphereComponent, ImplicitSurfaceComponent,
    BlastableComponent, PushableComponent,
};
pub(super) fn create(
    world: &mut World,
    ty: &str,
    ctor: Option<&str>,
    args: &[Value],
) -> Result<ComponentId, String> {
    let id = match ty {
        "Destroyable" => world.add_component(DestroyableComponent::default()),
        "Damage" => world.add_component(DamageComponent {
            position: [0.; 3],
            radius: 0.28,
            amount: 1.,
            blast: None,
            dent: None,
            ragdoll_push: None,
            carve: None,
        }),
        "ImplicitSurface" => world.add_component(ImplicitSurfaceComponent::default()),
        "ImplicitSphere" => world.add_component(ImplicitSphereComponent::default()),
        "Blastable" => world.add_component(BlastableComponent::default()),
        "Pushable" => world.add_component(PushableComponent::default()),
        _ => unreachable!(),
    };
    if let Some(method) = ctor {
        if let Err(e) = apply(world, id, method, args) {
            let _ = world.remove_component_subtree(id);
            return Err(e);
        }
    } else if ty == "Damage" {
        let _ = world.remove_component_subtree(id);
        return Err("Damage requires .at(x,y,z,radius,amount)".into());
    }
    Ok(id)
}
pub(super) fn apply(
    world: &mut World,
    id: ComponentId,
    method: &str,
    args: &[Value],
) -> Result<(), String> {
    if let Some(pushable) = world.get_component_by_id_as_mut::<PushableComponent>(id) {
        let value = arg_f32(args, 0)?;
        return match method {
            "mass" if value.is_finite() && value >= 1. => {
                pushable.mass = value;
                Ok(())
            }
            "mass" => Err("Pushable.mass expects a finite number of at least 1".into()),
            _ => Err(format!("Pushable: unknown builder '{method}'")),
        };
    }
    if let Some(k) = world.get_component_by_id_as_mut::<BlastableComponent>(id) {
        if method == "tumble" {
            k.tumble = true;
            return Ok(());
        }
        let value = arg_f32(args, 0)?;
        match method {
            "mass" if value.is_finite() && value > 0. => k.mass = value,
            "spin" if value.is_finite() && value >= 0. => k.spin = value,
            "mass" | "spin" => {
                return Err(format!("Blastable.{method} expects a positive finite number"));
            }
            _ => return Err(format!("Blastable: unknown builder '{method}'")),
        }
        return Ok(());
    }
    if let Some(s) = world.get_component_by_id_as_mut::<DestroyableComponent>(id) {
        if method == "breakaway" {
            s.breakaway = true;
            return Ok(());
        }
        let value = arg_f32(args, 0)?;
        if !value.is_finite() || value <= 0. {
            return Err("Destroyable values must be finite and positive".into());
        }
        match method {
            "threshold" => s.threshold = value,
            "cell_size" => s.cell_size = value,
            "chunk_size" => s.chunk_size = value,
            "remove_below" if value <= 1.0 => s.remove_below = value,
            "remove_below" => return Err("Destroyable.remove_below expects a fraction in (0, 1]".into()),
            _ => return Err(format!("Destroyable: unknown builder '{method}'")),
        };
        return Ok(());
    }
    if let Some(d) = world.get_component_by_id_as_mut::<DamageComponent>(id) {
        if method == "ragdoll_push" {
            let delta = [arg_f32(args, 0)?, arg_f32(args, 1)?, arg_f32(args, 2)?];
            if args.len() != 3 || !delta.into_iter().all(f32::is_finite) {
                return Err("Damage.ragdoll_push expects three finite numbers".into());
            }
            d.ragdoll_push = Some(delta);
            return Ok(());
        }
        if method == "carve" {
            let carve = arg_f32(args, 0)?;
            if !carve.is_finite() || carve <= 0. {
                return Err("Damage.carve expects a positive finite amount".into());
            }
            d.carve = Some(carve);
            return Ok(());
        }
        if method == "blast" {
            d.blast = Some(crate::engine::ecs::component::Blast::new(
                arg_f32(args, 0)?,
                arg_f32(args, 1)?,
                arg_f32(args, 2)?,
            )?);
            return Ok(());
        }
        if method == "dent" {
            d.dent = Some(crate::engine::ecs::component::Dent::new(
                [arg_f32(args, 0)?, arg_f32(args, 1)?, arg_f32(args, 2)?],
                arg_f32(args, 3)?,
            )?);
            return Ok(());
        }
        if method != "at" {
            return Err(format!("Damage: unknown builder '{method}'"));
        }
        let position = [arg_f32(args, 0)?, arg_f32(args, 1)?, arg_f32(args, 2)?];
        let radius = arg_f32(args, 3)?;
        let amount = arg_f32(args, 4)?;
        if !position
            .into_iter()
            .chain([radius, amount])
            .all(f32::is_finite)
            || radius <= 0.
            || amount < 0.
        {
            return Err("Damage requires finite coordinates, a positive radius and a non-negative amount".into());
        }
        *d = DamageComponent {
            position,
            radius,
            amount,
            blast: d.blast,
            dent: d.dent,
            ragdoll_push: d.ragdoll_push,
            carve: d.carve,
        };
        return Ok(());
    }
    if let Some(s) = world.get_component_by_id_as_mut::<ImplicitSurfaceComponent>(id) {
        match method {
            "bounds" => {
                s.bounds_min = [arg_f32(args, 0)?, arg_f32(args, 1)?, arg_f32(args, 2)?];
                s.bounds_max = [arg_f32(args, 3)?, arg_f32(args, 4)?, arg_f32(args, 5)?];
            }
            "voxel_size" => s.voxel_size = arg_f32(args, 0)?,
            "iso_level" => s.iso_level = arg_f32(args, 0)?,
            "smooth_min_radius" => s.smooth_min_radius = arg_f32(args, 0)?,
            "clip_floor" => s.clip_floor = Some(arg_f32(args, 0)?),
            "uv_scale" => s.uv_scale = arg_f32(args, 0)?,
            _ => return Err(format!("ImplicitSurface: unknown builder '{method}'")),
        };
        return Ok(());
    }
    if let Some(s) = world.get_component_by_id_as_mut::<ImplicitSphereComponent>(id) {
        if method != "radius" {
            return Err(format!("ImplicitSphere: unknown builder '{method}'"));
        }
        s.radius = arg_f32(args, 0)?;
        return Ok(());
    }
    unreachable!()
}
